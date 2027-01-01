//! Content-addressed SHA-256 blob store for imported glTF/GLB files.
//! Adapted from Create3D `c3d-asset-db` `BlobStore`/`ContentHash` (MIT OR Apache-2.0,
//! Create3D Contributors): BLAKE3 swapped for SHA-256, layout `<root>/<hh>/<hash>` kept.

use sha2::{Digest, Sha256};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Debug, Clone)]
pub struct BlobStore {
    root: PathBuf,
}

impl BlobStore {
    pub fn open(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)?;
        Ok(Self { root: root.canonicalize()? })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Store bytes when absent; returns `(hash, path)`.
    pub fn put_bytes(&self, bytes: &[u8], ext: &str) -> io::Result<(String, PathBuf)> {
        let hash = sha256_hex(bytes);
        let path = self.path_for(&hash, ext);
        if !fs::read(&path).is_ok_and(|old| old == bytes) {
            fs::create_dir_all(path.parent().expect("blob path has a parent"))?;
            let tmp = path.with_extension("tmp");
            fs::write(&tmp, bytes)?;
            fs::rename(&tmp, &path)?;
        }
        Ok((hash, path))
    }

    pub fn path_for(&self, hash: &str, ext: &str) -> PathBuf {
        self.root.join(&hash[..2]).join(format!("{hash}.{ext}"))
    }
}

/// The licence files of a model: those next to it, and those that `keep_licences` stored for it. Links are not followed: they
/// could lead outside the folder.
pub fn licences(model: &Path) -> io::Result<Vec<PathBuf>> {
    let beside = model.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let kept = model.with_extension("licences");
    let kept = fs::symlink_metadata(&kept).is_ok_and(|m| m.is_dir()).then_some(kept);
    let mut found = Vec::new();
    for folder in [Some(beside.to_path_buf()), kept].into_iter().flatten() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if entry.file_type()?.is_file() && (name.starts_with("license") || name.starts_with("licence")) {
                found.push(entry.path());
            }
        }
    }
    Ok(found)
}

static LICENCE_TEMP_ID: AtomicU64 = AtomicU64::new(0);

/// Stores the licence files of `model` for a copy that was made of it. Copies of several models share a folder, so each has its own
/// `<copy>.licences`. A file that is there already is replaced whole or not at all.
pub fn keep_licences(model: &Path, copy: &Path) -> io::Result<()> {
    let folder = copy.with_extension("licences");
    for file in licences(model)? {
        fs::create_dir_all(&folder)?;
        // Not named like a licence, so one that a crash leaves behind is never exported.
        let tmp = folder.join(format!(".{}.{}.tmp", std::process::id(), LICENCE_TEMP_ID.fetch_add(1, Ordering::Relaxed)));
        let kept = folder.join(file.file_name().expect("a listed file has a name"));
        fs::write(&tmp, fs::read(&file)?).and_then(|()| fs::rename(&tmp, kept)).inspect_err(|_| _ = fs::remove_file(&tmp))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn put_is_content_addressed_and_idempotent() {
        let d = tempfile::tempdir().unwrap();
        let store = BlobStore::open(d.path()).unwrap();
        let (h1, p1) = store.put_bytes(b"mesh-data", "glb").unwrap();
        let (h2, p2) = store.put_bytes(b"mesh-data", "glb").unwrap();
        assert_eq!((&h1, &p1), (&h2, &p2));
        assert_eq!(h1, sha256_hex(b"mesh-data"));
        assert_eq!(fs::read(p1).unwrap(), b"mesh-data");
    }

    #[test]
    fn a_kept_licence_is_replaced_whole_and_a_failure_leaves_nothing() {
        let d = tempfile::tempdir().unwrap();
        let (model, copy) = (d.path().join("m.glb"), d.path().join("store/c.glb"));
        let kept = copy.with_extension("licences");
        let names = || fs::read_dir(&kept).unwrap().map(|e| e.unwrap().file_name()).collect::<Vec<_>>();
        for text in ["old terms", "new"] {
            fs::write(d.path().join("LICENSE"), text).unwrap();
            keep_licences(&model, &copy).unwrap();
            assert_eq!((fs::read_to_string(kept.join("LICENSE")).unwrap().as_str(), names().len()), (text, 1));
        }
        // A folder in the place of the licence cannot be replaced by a file.
        fs::remove_file(kept.join("LICENSE")).unwrap();
        fs::create_dir(kept.join("LICENSE")).unwrap();
        assert!(keep_licences(&model, &copy).is_err());
        assert_eq!(names(), ["LICENSE"], "no temporary file is left");
    }
}
