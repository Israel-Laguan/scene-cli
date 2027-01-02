//! Pictures that nothing uses any more: list them, move them to a trash folder, and empty that (IT-STAGE-009).
//!
//! Undo does not reach the disk. So nothing happens without a list and its code, and in doubt a file counts as used. Only pictures
//! with a record of the open scene are looked at, and only if they are still as they were written.
use super::capture::{TOOL, record_id};
use super::film::Record;
use super::*;
use ragatta_capture::blob::sha256_hex;
use std::collections::BTreeSet;
use std::fs;
use std::time::SystemTime;

const TRASH: &str = ".trash";

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct CleanFilesReq {
    /// The code from the call before. Without it, nothing is moved.
    pub confirm: Option<String>,
    /// More server-local directories with scene and .otio files that can name pictures. The directory of the scene file and the output
    /// directory always count.
    #[serde(default)]
    pub scene_dirs: Vec<String>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct EmptyTrashReq {
    /// The code from the call before. Without it, nothing is deleted.
    pub confirm: Option<String>,
    /// More server-local directories with scene and .otio files that can name pictures.
    #[serde(default)]
    pub scene_dirs: Vec<String>,
}

type File = (PathBuf, u64, Option<SystemTime>);

/// Pictures with their record. They move and go together.
#[derive(Debug, Clone)]
struct Thing {
    /// The picture, or the folder of a sequence.
    path: PathBuf,
    files: Vec<File>,
    /// Names that a scene or a timeline would use for it.
    titles: Vec<String>,
    sequence: Option<Record>,
}

fn title(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn about(path: &Path) -> Option<File> {
    let about = fs::symlink_metadata(path).ok()?;
    about.is_file().then(|| (path.to_owned(), about.len(), about.modified().ok()))
}

fn unreadable(path: &Path, e: &dyn std::fmt::Display) -> ApiError {
    ApiError::new(409, "unreadable", format!("{} cannot be read, so nothing can be called unused: {e}", path.display()))
}

/// Every file below a folder. With `links`, linked folders count too, each once.
fn walk(root: &Path, links: bool, skip: impl Fn(&Path) -> bool) -> Result<Vec<PathBuf>, ApiError> {
    let (mut files, mut open, mut seen) = (vec![], vec![root.to_owned()], BTreeSet::new());
    while let Some(folder) = open.pop() {
        let real = match fs::canonicalize(&folder) {
            Ok(real) => real,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && folder == root => return Ok(vec![]),
            Err(e) => return Err(unreadable(&folder, &e)),
        };
        if !seen.insert(real) {
            continue;
        }
        for entry in fs::read_dir(&folder).map_err(|e| unreadable(&folder, &e))? {
            let path = entry.map_err(|e| unreadable(&folder, &e))?.path();
            let about = if links { fs::metadata(&path) } else { fs::symlink_metadata(&path) };
            match about {
                Ok(about) if about.is_dir() => {
                    if !skip(&path) {
                        open.push(path);
                    }
                }
                Ok(_) => files.push(path),
                // Gone since the folder was read.
                Err(_) if fs::symlink_metadata(&path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) => {}
                // A link that leads nowhere now can be a folder with scenes on another drive.
                Err(e) => return Err(unreadable(&path, &e)),
            }
        }
    }
    files.sort();
    Ok(files)
}

/// The text of all scenes and timelines, and the folders that paths in them lead to. A picture that one of them names is used.
#[derive(Default)]
struct Mentions {
    texts: Vec<String>,
    folders: BTreeSet<PathBuf>,
    /// Those that a document names as a model. A folder of a picture can have such a name, too.
    models: BTreeSet<PathBuf>,
    /// Models that a document names and that are not there. What pictures they use, nobody can tell.
    missing: Vec<PathBuf>,
}

impl Mentions {
    fn read(dirs: &BTreeSet<PathBuf>) -> Result<Self, ApiError> {
        let mut out = Self::default();
        for dir in dirs {
            let skip = |p: &Path| [".git", "target", "node_modules", TRASH].contains(&title(p).as_str());
            for path in walk(dir, true, skip)? {
                let name = title(&path).to_lowercase();
                // Our own records name their pictures, too.
                if !(name.ends_with(".json") || name.ends_with(".otio")) || name.ends_with(".sample.json") || name.ends_with(".sequence.json") {
                    continue;
                }
                let bytes = fs::read(&path).map_err(|e| unreadable(&path, &e))?;
                out.add(&String::from_utf8_lossy(&bytes), path.parent().unwrap_or(Path::new("")));
            }
        }
        Ok(out)
    }

    /// `dir` is where relative paths in the text start.
    fn add(&mut self, text: &str, dir: &Path) {
        // JSON can write any sign as a number, and links in it can do so in their own way.
        let value = serde_json::from_str::<Value>(text).unwrap_or_default();
        let plain = value.to_string();
        let links = without_percent(&plain);
        self.texts.extend([text, &plain, &links].map(str::to_lowercase));
        self.follow(&value, &fs::canonicalize(dir).unwrap_or_else(|_| dir.to_owned()));
    }

    /// The folder of every path in a document. A timeline beside its frames only calls it `./`.
    fn follow(&mut self, value: &Value, dir: &Path) {
        match value {
            Value::Array(all) => all.iter().for_each(|v| self.follow(v, dir)),
            Value::Object(all) => all.values().for_each(|v| self.follow(v, dir)),
            Value::String(s) if s.contains('/') || s.to_lowercase().ends_with(".png") || is_model(Path::new(s)) => {
                let s = without_percent(s);
                let to = dir.join(s.strip_prefix("file://").unwrap_or(&s));
                let to = real_path(&to, 8);
                // A link can have another name than its model.
                if is_model(Path::new(s.as_str())) && !s.ends_with('/') || is_model(&to) && !to.is_dir() {
                    self.models.insert(to.clone());
                }
                // A picture stands for its folder.
                let folder = if to.extension().is_some() { to.parent().map(Path::to_owned) } else { None };
                self.folders.extend(folder.into_iter().chain([to]));
            }
            _ => {}
        }
    }

    /// A model can use a picture as its texture. No document says that, so ask every model that one names.
    fn add_textures(&mut self) -> Result<(), ApiError> {
        let mut used = vec![];
        for path in &self.models {
            if path.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
                self.missing.push(path.clone());
                continue;
            }
            used.extend(ingest::gltf_dependency_paths(path).map_err(|e| unreadable(path, &e))?);
        }
        self.folders.extend(used.iter().map(|p| real_path(p, 8)));
        Ok(())
    }

    /// Whether one has this name in it. A longer name with it inside counts too.
    fn has(&self, name: &str) -> bool {
        name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) || self.texts.iter().any(|t| t.contains(&name.to_lowercase()))
    }
}

fn is_model(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("gltf") || e.eq_ignore_ascii_case("glb"))
}

/// Where a path leads. After a link, `..` is somewhere else than the text says. A file that is gone still has its folder, and a link to
/// one still says where it was.
fn real_path(path: &Path, links: u32) -> PathBuf {
    if let Ok(real) = fs::canonicalize(path) {
        return real;
    }
    if let (Some(folder), Ok(to), 1..) = (path.parent(), fs::read_link(path), links) {
        return real_path(&folder.join(to), links - 1);
    }
    let beside = || Some(fs::canonicalize(path.parent()?).ok()?.join(path.file_name()?));
    beside().unwrap_or_else(|| plain_path(path))
}

/// The path without `.` and `..`. The files do not have to be there.
fn plain_path(path: &Path) -> PathBuf {
    path.components().fold(PathBuf::new(), |mut out, part| {
        match part {
            Component::CurDir => {}
            Component::ParentDir => _ = out.pop(),
            _ => out.push(part),
        }
        out
    })
}

fn without_percent(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(bytes.len()), 0);
    while i < bytes.len() {
        let number = bytes.get(i + 1..i + 3).filter(|n| bytes[i] == b'%' && n.iter().all(u8::is_ascii_hexdigit)).and_then(|n| std::str::from_utf8(n).ok());
        let byte = number.and_then(|n| u8::from_str_radix(n, 16).ok());
        out.push(byte.unwrap_or(bytes[i]));
        i += if byte.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A photo or a set whose record is ours, about this scene, and still true.
fn picture(record: &Path, scene: &str) -> Option<Thing> {
    let value: Value = serde_json::from_slice(&fs::read(record).ok()?).ok()?;
    let ours = value["tool"].as_str().is_some_and(|t| t.split(' ').next() == TOOL.split(' ').next());
    if !ours || value["sceneId"] != scene || value["sampleId"] != record_id(&value).as_str() {
        return None;
    }
    let path = record.with_file_name(title(record).strip_suffix(".sample.json")?);
    let (mut files, mut titles) = (vec![], vec![]);
    let pictures = value["pictures"].as_object().filter(|p| p.contains_key("picture"))?;
    for (key, end) in publish::PARTS {
        let Some(part) = pictures.get(key) else { continue };
        let file = publish::part_path(&path, end);
        files.push(about(&file)?);
        titles.push(title(&file));
        if part["sha256"] != sha256_hex(&fs::read(&file).ok()?).as_str() {
            return None;
        }
    }
    files.push(about(record)?);
    // One that is just being written has a journal beside it.
    let busy = publish::part_path(&path, ".publish.json").symlink_metadata().is_ok();
    (!busy && files.len() == pictures.len() + 1).then_some(Thing { path, files, titles, sequence: None })
}

/// A recorded sequence, if all pictures in its record are still the same.
fn sequence(record: &Path, scene: &str) -> Option<Thing> {
    let found: Record = serde_json::from_slice(&fs::read(record).ok()?).ok()?;
    if found.scene_id.as_deref() != Some(scene) || title(record) != Record::file(&found.cut_id, found.pass) {
        return None;
    }
    let dir = record.parent()?;
    let mut files = vec![];
    for (frame, sum) in &found.frames {
        let file = dir.join(Record::frame_file(&found.cut_id, *frame, found.pass));
        files.push(about(&file)?);
        if sha256_hex(&fs::read(&file).ok()?) != *sum {
            return None;
        }
    }
    files.push(about(record)?);
    Some(Thing { path: dir.to_owned(), files, titles: vec![title(dir)], sequence: Some(found) })
}

fn things(files: &[PathBuf], scene: &str) -> Vec<Thing> {
    let of = |path: &PathBuf| {
        let name = title(path);
        if name.ends_with(".png.sample.json") {
            picture(path, scene)
        } else if name.ends_with(".sequence.json") {
            sequence(path, scene)
        } else {
            None
        }
    };
    files.iter().filter_map(of).collect()
}

/// While this lives, no sequence in the folder is unused. A call takes frames out of a record before it draws them.
pub(super) struct Drawing<'a>(&'a Service, PathBuf);

impl<'a> Drawing<'a> {
    pub fn start(service: &'a Service, dir: &Path) -> Self {
        let dir = real_path(dir, 0);
        service.drawing.lock().unwrap().push(dir.clone());
        Self(service, dir)
    }
}

impl Drop for Drawing<'_> {
    fn drop(&mut self) {
        let mut all = self.0.drawing.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = all.iter().position(|d| *d == self.1) {
            all.remove(i);
        }
    }
}

/// Everything that tells whether a picture is used.
struct Uses {
    scene: String,
    /// Names of the photos of all takes, in small letters.
    photos: BTreeSet<String>,
    /// What the cuts and their takes show now.
    prints: BTreeSet<String>,
    mentions: Mentions,
    /// The output directory, without links.
    out: PathBuf,
    /// Folders whose records are not complete now.
    drawing: Vec<PathBuf>,
}

impl Uses {
    fn named(&self, thing: &Thing) -> bool {
        // A thing in the trash is looked for where it was.
        let home = |path: &Path| {
            let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
            path.strip_prefix(self.out.join(TRASH)).ok().map(|p| self.out.join(p.components().skip(1).collect::<PathBuf>())).unwrap_or(path)
        };
        // A path to a picture has the folder in it, too, which only says something about sequences.
        thing.sequence.is_some() && self.mentions.folders.contains(&home(&thing.path))
            || thing.files.iter().any(|f| self.mentions.folders.contains(&home(&f.0)))
            || thing.titles.iter().any(|t| self.mentions.has(t))
            // A photo of a take can be a frame of a sequence.
            || thing.files.iter().any(|f| self.photos.contains(&title(&f.0).to_lowercase()))
    }

    /// Why nothing needs a thing, among all of them. None if something does, or could.
    fn why_unused(&self, thing: &Thing, all: &[Thing]) -> Option<String> {
        if self.named(thing) {
            return None;
        }
        let Some(own) = &thing.sequence else { return Some("no take has this picture".into()) };
        if self.drawing.contains(&real_path(&thing.path, 0)) {
            return None;
        }
        let good = self.prints.contains(&own.print);
        if own.frames.len() < own.duration_frames.max(1) as usize && !good {
            return Some("frames are missing, and the cut shows something else by now".into());
        }
        let written = |t: &Thing| t.files.last().and_then(|f| f.2);
        let newer = all.iter().find(|other| {
            let Some(o) = &other.sequence else { return false };
            let same = (&o.cut_id, o.pass, o.width, o.height) == (&own.cut_id, own.pass, own.width, own.height);
            let covers = own.frames.keys().all(|f| o.frames.contains_key(f));
            same && covers && written(other) > written(thing) && (!good || (&o.print, &o.files) == (&own.print, &own.files))
        })?;
        Some(format!("{} has a newer sequence with the same frames", title(&newer.path)))
    }
}

fn row(thing: &Thing, why: Option<String>) -> Value {
    json!({"path": thing.path, "cutId": thing.sequence.as_ref().map(|s| &s.cut_id), "why": why, "files": thing.files.len(), "bytes": bytes(thing)})
}

fn bytes(thing: &Thing) -> u64 {
    thing.files.iter().map(|f| f.1).sum()
}

/// Changes with every file of the list: its name, its length and its date.
fn code(what: &str, things: &[Thing]) -> String {
    let files: Vec<_> = things.iter().flat_map(|t| &t.files).map(|f| format!("{f:?}")).collect();
    take::short(&json!([what, files]))
}

fn changed() -> ApiError {
    ApiError::new(409, "filesChanged", "something changed since the list, or the code is for another one. Make the list again and use its code")
}

impl Service {
    fn uses(&self, more: &[String]) -> Result<Uses, ApiError> {
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        let status = self.file_status()?;
        let file = status["path"].as_str().ok_or_else(|| ApiError::new(409, "noFile", "save the scene first, because its file can name pictures"))?;
        let mut dirs: BTreeSet<PathBuf> = more.iter().map(PathBuf::from).chain([self.out_dir.clone()]).collect();
        dirs.extend(Path::new(file).parent().map(Path::to_owned));
        if let Some(gone) = more.iter().find(|d| !Path::new(d).is_dir()) {
            return Err(ApiError::new(404, "notFound", format!("{gone} is not a directory")));
        }
        let (mut photos, mut prints) = (BTreeSet::new(), BTreeSet::new());
        for take in scene.takes.values().flat_map(|t| t.takes.values()) {
            prints.insert(take.print.clone());
            photos.extend(take.photos.iter().map(|p| title(Path::new(&p.path)).to_lowercase()));
        }
        for cut in &scene.cuts {
            prints.insert(take::freeze(&state, &cut.id).map_err(rejected)?.print);
        }
        let mut mentions = Mentions::read(&dirs)?;
        // What is not saved yet counts as well.
        let live = json!({"scene": scene, "library": state.library});
        mentions.add(&live.to_string(), Path::new(file).parent().unwrap_or(Path::new("")));
        mentions.add_textures()?;
        let out = fs::canonicalize(&self.out_dir).unwrap_or_else(|_| self.out_dir.clone());
        let drawing = self.drawing.lock().unwrap().clone();
        Ok(Uses { scene: scene.id.clone(), photos, prints, mentions, out, drawing })
    }

    /// Pictures of the open scene that nothing uses. First a list with a code. With the code, they move to `.trash`.
    pub fn clean_files(&self, r: CleanFilesReq) -> ApiResult {
        let _guard = self.capture_write.lock().unwrap();
        // A redo could bring a take back that names one of the pictures.
        let _transition = self.transition.lock().unwrap();
        let uses = self.uses(&r.scene_dirs)?;
        let files = walk(&self.out_dir, false, |p| title(p).starts_with('.'))?;
        let all = things(&files, &uses.scene);
        let found: Vec<_> = all.iter().filter_map(|t| Some((t, uses.why_unused(t, &all)?))).collect();
        let list: Vec<_> = found.iter().map(|(t, _)| (*t).clone()).collect();
        let code = code("clean", &list);
        let mut out = json!({"unused": found.iter().map(|(t, why)| row(t, Some(why.clone()))).collect::<Vec<_>>(), "bytes": list.iter().map(bytes).sum::<u64>(), "missingModels": uses.mentions.missing, "done": false});
        let Some(confirm) = r.confirm else {
            out["confirm"] = json!((!list.is_empty()).then_some(code));
            return Ok(out);
        };
        if list.is_empty() || confirm != code {
            return Err(changed());
        }
        let mut moved = vec![];
        for thing in &list {
            let to = self.throw_away(thing).map_err(|mut e| {
                e.body["moved"] = json!(moved);
                e
            })?;
            moved.push(to);
        }
        (out["moved"], out["done"]) = (json!(moved), json!(true));
        Ok(out)
    }

    /// The numbered folders of the trash. A link would take files somewhere else.
    fn trash_folders(&self) -> Result<Vec<PathBuf>, ApiError> {
        let root = self.output_directory(Path::new(TRASH))?;
        let entries = match fs::read_dir(&root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(unreadable(&root, &e)),
        };
        let entries = entries.collect::<Result<Vec<_>, _>>().map_err(|e| unreadable(&root, &e))?;
        let names = entries.iter().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.parse::<u32>().is_ok());
        let mut names: Vec<_> = names.collect();
        names.sort();
        names.iter().map(|n| self.output_directory(&Path::new(TRASH).join(n))).collect()
    }

    /// Names in the trash that a folder below the output directory had, in small letters.
    pub(super) fn trashed(&self, dir: &Path) -> Result<BTreeSet<String>, ApiError> {
        let mut out = BTreeSet::new();
        for folder in self.trash_folders()? {
            let folder = folder.join(dir);
            match fs::read_dir(&folder).and_then(Iterator::collect::<Result<Vec<_>, _>>) {
                Ok(entries) => out.extend(entries.iter().map(|e| e.file_name().to_string_lossy().to_lowercase())),
                Err(e) if [std::io::ErrorKind::NotFound, std::io::ErrorKind::NotADirectory].contains(&e.kind()) => {}
                Err(e) => return Err(unreadable(&folder, &e)),
            }
        }
        Ok(out)
    }

    /// Moves all files of a thing, or none, to a folder of the trash where their names are free.
    fn throw_away(&self, thing: &Thing) -> Result<PathBuf, ApiError> {
        let rel = |path: &Path| path.strip_prefix(&self.out_dir).map(Path::to_owned).unwrap_or_default();
        for n in 1..10_000 {
            let root = Path::new(TRASH).join(n.to_string());
            let places: Vec<_> = thing.files.iter().map(|(p, ..)| (p, self.out_dir.join(&root).join(rel(p)))).collect();
            if places.iter().any(|(_, to)| to.symlink_metadata().is_ok()) {
                continue;
            }
            let failed = |path: &Path, e: std::io::Error| ApiError::new(500, "io", format!("{} cannot be moved: {e}", path.display()));
            for (i, (from, to)) in places.iter().enumerate() {
                let folder = self.output_directory(&rel(to.parent().expect("in the trash")))?;
                if let Err(e) = fs::create_dir_all(folder).and_then(|()| fs::rename(from, to)) {
                    let back = places[..i].iter().all(|(from, to)| fs::rename(to, from).is_ok());
                    let mut e = failed(from, e);
                    e.body["allBack"] = json!(back);
                    return Err(e);
                }
            }
            if thing.sequence.is_some() {
                // Only if nothing else is in it.
                let _ = fs::remove_dir(&thing.path);
            }
            return Ok(self.out_dir.join(root).join(rel(&thing.path)));
        }
        Err(ApiError::new(409, "exists", "the trash has no free place"))
    }

    /// Deletes what is in the trash for good. First a list with a code. What a take or a file names again stays.
    pub fn empty_trash(&self, r: EmptyTrashReq) -> ApiResult {
        let _guard = self.capture_write.lock().unwrap();
        // A redo could bring a take back that names one of the pictures.
        let _transition = self.transition.lock().unwrap();
        let uses = self.uses(&r.scene_dirs)?;
        let mut files = vec![];
        for folder in self.trash_folders()? {
            files.extend(walk(&folder, false, |_| false)?);
        }
        let (again, list): (Vec<_>, Vec<_>) = things(&files, &uses.scene).into_iter().partition(|t| uses.named(t));
        let code = code("empty", &list);
        let rows = |all: &[Thing]| all.iter().map(|t| row(t, None)).collect::<Vec<_>>();
        let known: usize = list.iter().chain(&again).map(|t| t.files.len()).sum();
        let mut out = json!({"trash": rows(&list), "usedAgain": rows(&again), "otherFiles": files.len() - known, "missingModels": uses.mentions.missing, "bytes": list.iter().map(bytes).sum::<u64>(), "done": false});
        let Some(confirm) = r.confirm else {
            out["confirm"] = json!((!list.is_empty()).then_some(code));
            return Ok(out);
        };
        if list.is_empty() || confirm != code {
            return Err(changed());
        }
        for (path, ..) in list.iter().flat_map(|t| &t.files) {
            fs::remove_file(path).map_err(|e| ApiError::new(500, "io", format!("{} cannot be deleted: {e}", path.display())))?;
        }
        let root = self.out_dir.join(TRASH);
        let mut folders: BTreeSet<&Path> = list.iter().flat_map(|t| &t.files).flat_map(|f| f.0.ancestors()).filter(|p| p.starts_with(&root)).collect();
        // The deepest ones first. One with something else in it stays.
        while let Some(folder) = folders.pop_last() {
            let _ = fs::remove_dir(folder);
        }
        out["done"] = json!(true);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoRenderer;
    impl Capturer for NoRenderer {
        fn capture(&self, _: AppState, _: CaptureRequest) -> Result<ragatta_capture::CaptureResult, ragatta_capture::RuntimeError> {
            Err(ragatta_capture::RuntimeError::EngineUnavailable("no renderer".into()))
        }
        fn shutdown(&self) {}
    }

    /// Between two frames, the record of a sequence lacks those that will be drawn.
    #[test]
    fn a_sequence_that_is_being_drawn_is_not_unused() {
        let d = tempfile::tempdir().unwrap();
        let svc = Service::new(NoRenderer, d.path().join("out"), d.path().join("blobs")).unwrap();
        let scene = serde_json::to_value(ragatta_core::three::parse(include_bytes!("../../../../docs/schemas/storyboard.example.json")).unwrap()).unwrap();
        svc.load_scene(LoadSceneReq { path: None, scene: Some(scene) }).unwrap();
        svc.save_scene(SaveSceneReq { path: Some(d.path().join("shot.json").display().to_string()) }).unwrap();
        let dir = d.path().join("out/archive");
        fs::create_dir_all(&dir).unwrap();
        let pass = RenderPassMode::PbrLit;
        fs::write(dir.join(Record::frame_file("wide", 1, pass)), "picture").unwrap();
        let scene_id = svc.bus.state().active_scene().map(|s| s.id.clone());
        let frames = BTreeMap::from([(1, sha256_hex(b"picture"))]);
        let record = Record {
            cut_id: "wide".into(),
            scene_id,
            print: "old".into(),
            pass,
            fps: 24,
            duration_frames: 3,
            width: 8,
            height: 8,
            files: BTreeMap::new(),
            frames,
        };
        record.write(&dir.join(Record::file("wide", pass))).unwrap();
        let unused = || svc.clean_files(CleanFilesReq::default()).unwrap()["unused"].as_array().unwrap().len();
        assert_eq!(unused(), 1);
        {
            let _one = Drawing::start(&svc, &dir);
            drop(Drawing::start(&svc, &dir));
            assert_eq!(unused(), 0, "the first call goes on");
        }
        assert_eq!(unused(), 1);
    }
}
