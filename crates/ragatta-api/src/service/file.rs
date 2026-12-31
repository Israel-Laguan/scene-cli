//! The scene file the agent works on. A person may edit it at the same time, so nothing is written until `save_scene`,
//! and a save never replaces a version that was not loaded first.

use super::{ApiError, ApiResult, Service};
use ragatta_core::{SceneDoc, UndoWatch};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The file behind the active scene.
pub(super) struct OpenFile {
    path: PathBuf,
    /// Hash of the bytes last loaded or saved.
    revision: String,
    /// The active scene when it was last loaded or saved.
    saved: SceneDoc,
    /// Undoing the load brings back another scene, which must not be saved over this file.
    load: Option<UndoWatch>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct SaveSceneReq {
    /// Omit to save to the loaded file. Another path must not exist yet, and becomes the scene's file.
    pub path: Option<String>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ReloadSceneReq {
    /// Drop edits that were not saved. Undo brings them back.
    #[serde(default)]
    pub discard: bool,
}

fn io(path: &Path, e: std::io::Error) -> ApiError {
    let (status, kind) = if e.kind() == std::io::ErrorKind::NotFound { (404, "notFound") } else { (500, "io") };
    ApiError::new(status, kind, format!("{}: {e}", path.display()))
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn read(path: &Path) -> Result<(SceneDoc, String), ApiError> {
    let bytes = std::fs::read(path).map_err(|e| io(path, e))?;
    let scene = serde_json::from_slice(&bytes).map_err(|e| ApiError::bad(format!("{}: {e}", path.display())))?;
    Ok((scene, hash(&bytes)))
}

/// The hash of the file now; `None` when it is gone.
fn revision(path: &Path) -> Result<Option<String>, ApiError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(hash(&bytes))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io(path, e)),
    }
}

/// Writes beside the target and renames, so an interrupted save leaves the old file.
fn write(path: &Path, bytes: &[u8], replace: bool) -> Result<(), ApiError> {
    Prepared::new(path, bytes, replace)?.commit()
}

/// A file that is written completely, but not yet in its place. Without `commit`, it goes away again.
pub(super) struct Prepared {
    path: PathBuf,
    file: tempfile::NamedTempFile,
    replace: bool,
}

impl Prepared {
    /// For a file of ours that is there.
    pub fn again(path: &Path, bytes: &[u8]) -> Result<Self, ApiError> {
        Self::new(path, bytes, true)
    }

    fn new(path: &Path, bytes: &[u8], replace: bool) -> Result<Self, ApiError> {
        let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|e| io(path, e))?;
        file.write_all(bytes).and_then(|()| file.as_file().sync_all()).map_err(|e| io(path, e))?;
        // Temporary files are private; a scene keeps its own permissions, or gets those of any new file.
        let permissions =
            if replace { std::fs::metadata(path).map_err(|e| io(path, e))?.permissions() } else { std::os::unix::fs::PermissionsExt::from_mode(0o644) };
        file.as_file().set_permissions(permissions).map_err(|e| io(path, e))?;
        Ok(Self { path: path.to_owned(), file, replace })
    }

    pub fn commit(self) -> Result<(), ApiError> {
        let Self { path, file, replace } = self;
        let path = path.as_path();
        if replace { file.persist(path) } else { file.persist_noclobber(path) }.map(|_| ()).map_err(|e| {
            if e.error.kind() == std::io::ErrorKind::AlreadyExists {
                ApiError::new(409, "exists", format!("{} exists; load it to edit it, or save under another name", path.display()))
            } else {
                io(path, e.error)
            }
        })
    }
}

/// Puts all new files in their places, or none. Each comes with the old one, written before as well, so going back needs no space.
pub(super) fn commit_all(files: Vec<[Prepared; 2]>) -> Result<(), ApiError> {
    let mut back = vec![];
    for [new, old] in files {
        if let Err(e) = new.commit() {
            // The first error is the useful one.
            back.into_iter().for_each(|old: Prepared| _ = old.commit());
            return Err(e);
        }
        back.push(old);
    }
    Ok(())
}

/// Writes a file of ours again, or for the first time.
pub(super) fn replace(path: &Path, bytes: &[u8]) -> Result<(), ApiError> {
    write(path, bytes, path.is_file())
}

impl Service {
    fn active_scene(&self) -> Result<SceneDoc, ApiError> {
        self.bus.state().active_scene().cloned().ok_or_else(|| ApiError::new(409, "noActiveScene", "load a scene first"))
    }

    pub(super) fn load_file(&self, path: &Path) -> ApiResult {
        // The real path, so a save goes through a link instead of replacing it.
        let path = path.canonicalize().map_err(|e| io(path, e))?;
        let (scene, revision) = read(&path)?;
        let _transition = self.transition.lock().unwrap();
        let mut loaded = self.load_scene_doc_locked(scene)?;
        loaded["path"] = json!(path);
        *self.file.lock().unwrap() = Some(OpenFile { path, revision, saved: self.active_scene()?, load: self.bus.watch_undo() });
        Ok(loaded)
    }

    /// Where the scene is saved, and what differs from the file.
    pub fn file_status(&self) -> ApiResult {
        let mut file = self.file.lock().unwrap();
        detach_if_undone(&mut file);
        let state = self.bus.state();
        Ok(match file.as_ref() {
            Some(f) => json!({
                "path": f.path,
                "unsavedChanges": state.active_scene() != Some(&f.saved),
                "changedOnDisk": revision(&f.path)?.as_ref() != Some(&f.revision),
            }),
            None => json!({ "path": null, "unsavedChanges": state.active_scene().is_some() }),
        })
    }

    pub fn reload_scene(&self, r: ReloadSceneReq) -> ApiResult {
        let _transition = self.transition.lock().unwrap();
        let mut guard = self.file.lock().unwrap();
        detach_if_undone(&mut guard);
        let file = guard.as_mut().ok_or_else(no_file)?;
        if !r.discard && self.bus.state().active_scene() != Some(&file.saved) {
            return Err(ApiError::new(
                409,
                "unsavedChanges",
                "the scene has edits that are not saved; pass discard=true to drop them, or save under another name",
            ));
        }
        let (scene, revision) = read(&file.path)?;
        let mut loaded = self.load_scene_doc_locked(scene)?;
        // `load` still watches the first load: undoing a reload stays on the same file.
        file.revision = revision;
        file.saved = self.active_scene()?;
        loaded["path"] = json!(file.path);
        Ok(loaded)
    }

    pub fn save_scene(&self, r: SaveSceneReq) -> ApiResult {
        let _transition = self.transition.lock().unwrap();
        let mut guard = self.file.lock().unwrap();
        detach_if_undone(&mut guard);
        let scene = self.active_scene()?;
        let mut bytes = serde_json::to_vec_pretty(&scene).map_err(|e| ApiError::new(500, "internal", e.to_string()))?;
        bytes.push(b'\n');
        let target = r.path.map(PathBuf::from).map(|p| p.canonicalize().unwrap_or(p));
        match guard.as_mut().filter(|f| target.as_ref().is_none_or(|t| *t == f.path)) {
            Some(file) => {
                // shortcut: a person's save between this check and the rename is lost; lock the file if editors ever do.
                if revision(&file.path)?.as_ref() != Some(&file.revision) {
                    return Err(ApiError::new(
                        409,
                        "changedOnDisk",
                        format!("{} changed after it was loaded; reload it, or save under another name", file.path.display()),
                    ));
                }
                write(&file.path, &bytes, true)?;
                file.revision = hash(&bytes);
                file.saved = scene;
            }
            None => {
                let path = target.ok_or_else(no_file)?;
                write(&path, &bytes, false)?;
                let path = path.canonicalize().map_err(|e| io(&path, e))?;
                let load = guard.take().and_then(|f| f.load);
                *guard = Some(OpenFile { path, revision: hash(&bytes), saved: scene, load });
            }
        }
        let path: Value = json!(guard.as_ref().map(|f| &f.path));
        self.bus.announce_saved(path.as_str().unwrap_or_default().to_owned());
        Ok(json!({ "path": path }))
    }
}

fn detach_if_undone(file: &mut Option<OpenFile>) {
    if file.as_ref().and_then(|f| f.load.as_ref()).is_some_and(UndoWatch::was_undone) {
        *file = None;
    }
}

fn no_file() -> ApiError {
    ApiError::new(409, "noFile", "this scene has no file yet; pass a path to save_scene")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_files_change_or_none() {
        let d = tempfile::tempdir().unwrap();
        let paths = ["a", "b"].map(|n| d.path().join(n));
        let prepare = || {
            paths.each_ref().map(|p| {
                std::fs::write(p, "old").unwrap();
                [b"new", b"old"].map(|bytes| Prepared::again(p, bytes).unwrap())
            })
        };
        let files = prepare();
        // Nothing can take the place of a folder.
        std::fs::remove_file(&paths[1]).unwrap();
        std::fs::create_dir(&paths[1]).unwrap();
        commit_all(files.into()).unwrap_err();
        assert_eq!(std::fs::read(&paths[0]).unwrap(), b"old");
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 2, "nothing else is left");
        std::fs::remove_dir(&paths[1]).unwrap();
        commit_all(prepare().into()).unwrap();
        assert!(paths.iter().all(|p| std::fs::read(p).unwrap() == b"new"));
    }
}
