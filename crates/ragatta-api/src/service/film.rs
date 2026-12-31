//! The cuts as a film: order, labels, notes, search and the timeline for a video editor (IT-STAGE-010 to 014).
use super::*;
use ragatta_core::film::{Search, check_label};
use ragatta_core::otio::{self, Media};

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ListCutsReq {
    /// Only cuts with this label.
    pub label: Option<String>,
    /// Only cuts with this in their id, name, notes or labels. Big and small letters are the same.
    pub text: Option<String>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct SearchScenesReq {
    /// Server-local directory. Scene files in it and below are read, and none is opened or changed.
    pub dir: String,
    #[serde(flatten)]
    pub search: ListCutsReq,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct MoveCutReq {
    /// Its new place, from 1.
    pub to: Option<usize>,
    /// Or how many places later. Below 0 for earlier.
    pub by: Option<i64>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct LabelCutReq {
    /// New labels: ASCII letters, digits, `_`, `-` and `.`.
    #[serde(default)]
    pub add: Vec<String>,
    #[serde(default)]
    pub remove: Vec<String>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct NoteCutReq {
    /// The words of a new line that can be ticked.
    pub add: Option<String>,
    /// With add: the frame that it is about.
    pub frame: Option<u32>,
    /// Number of a line to tick, from 1. A line that is done is opened again.
    pub tick: Option<usize>,
    /// Number of a line to remove.
    pub remove: Option<usize>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ExportOtioReq {
    /// New relative .otio file below the output directory. Omit it for the id of the scene with a number.
    pub out_path: Option<String>,
    /// Pass of the frames (default: the active render pass).
    #[schemars(with = "Option<PhotoPass>")]
    pub pass: Option<String>,
    /// Relative directories with recorded sequences, beside `sequence-<cut_id>` of each cut.
    #[serde(default)]
    pub sequence_dirs: Vec<String>,
}

/// What `render_sequence` with `record` writes beside the frames, one for each pass. Frames can come from several calls.
#[derive(Debug, Clone, serde::Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Record {
    pub cut_id: String,
    /// The scene of the cut. Records from before do not have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene_id: Option<String>,
    pub print: String,
    pub pass: RenderPassMode,
    pub fps: u32,
    pub duration_frames: u32,
    pub width: u32,
    pub height: u32,
    /// Checksum of the files of each asset in the cut.
    pub files: BTreeMap<String, String>,
    /// Checksum of each frame.
    pub frames: BTreeMap<u32, String>,
}

impl Record {
    pub fn file(cut: &str, pass: RenderPassMode) -> String {
        format!("{cut}-{}.sequence.json", pass.tag())
    }
    pub fn frame_file(cut: &str, frame: u32, pass: RenderPassMode) -> String {
        format!("{cut}-{frame:0width$}-{}.png", pass.tag(), width = otio::DIGITS)
    }
    /// The one with the same name in this folder. If it does not say its scene, it is that of this one.
    fn there(&self, dir: &Path) -> Option<Self> {
        let mut there = self.as_written(dir)?;
        there.scene_id = there.scene_id.or_else(|| self.scene_id.clone());
        Some(there)
    }
    fn as_written(&self, dir: &Path) -> Option<Self> {
        serde_json::from_slice(&std::fs::read(dir.join(Self::file(&self.cut_id, self.pass))).ok()?).ok()
    }
    /// The one in this folder with its frames, or this new one if that shows something else.
    pub fn open(self, dir: &Path) -> Self {
        if self.is_in(dir) { self.there(dir).unwrap_or(self) } else { self }
    }
    /// Whether the record in this folder is about the same as this one. Its frames do not count.
    pub fn is_in(&self, dir: &Path) -> bool {
        self.there(dir).is_some_and(|t| self.same_scene(&t) && Self { frames: self.frames.clone(), scene_id: self.scene_id.clone(), ..t } == *self)
    }
    /// Whether nothing says that they are of different scenes. Another call can have added the scene meanwhile.
    fn same_scene(&self, other: &Self) -> bool {
        self.scene_id.is_none() || other.scene_id.is_none() || self.scene_id == other.scene_id
    }
    /// Takes frames that are about to change out of the records in this folder, so that they never describe other pictures. Returns the
    /// records as they were. Either all of them change or none.
    pub fn withdraw(dir: &Path, cut: &str, passes: &[RenderPassMode], frames: &std::ops::RangeInclusive<u32>) -> Result<Vec<Self>, ApiError> {
        let (mut before, mut ready) = (vec![], vec![]);
        for &pass in passes {
            let path = dir.join(Self::file(cut, pass));
            let Some(old) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Self>(&b).ok()) else { continue };
            let mut new = old.clone();
            new.frames.retain(|f, _| !frames.contains(f));
            if new != old {
                ready.push([&new, &old].map(|r| file::Prepared::again(&path, &r.bytes()?)));
            }
            before.push(old);
        }
        let ready = ready.into_iter().map(|[new, old]| Ok([new?, old?])).collect::<Result<_, ApiError>>()?;
        file::commit_all(ready)?;
        Ok(before)
    }
    /// Leaves out frames whose files somebody changed since.
    pub fn keep_true(&mut self, dir: &Path) {
        let (cut, pass) = (&self.cut_id, self.pass);
        self.frames.retain(|f, sum| std::fs::read(dir.join(Self::frame_file(cut, *f, pass))).is_ok_and(|b| ragatta_capture::blob::sha256_hex(&b) == *sum));
    }
    /// The record in this folder with the frames that are still true, if it is about something else and has any.
    pub fn another(&self, dir: &Path) -> Option<Self> {
        let mut there = self.as_written(dir)?;
        there.keep_true(dir);
        (!there.frames.is_empty() && !self.is_in(dir)).then_some(there)
    }
    pub fn write(&self, path: &Path) -> Result<(), ApiError> {
        file::replace(path, &self.bytes()?)
    }
    fn bytes(&self) -> Result<Vec<u8>, ApiError> {
        serde_json::to_vec_pretty(self).map_err(|e| ApiError::new(500, "internal", e.to_string()))
    }
}

/// The way from one folder to another as a URL, both below the output directory. It ends in `/`.
pub(super) fn way(from: &Path, to: &Path) -> String {
    let parts =
        |p: &Path| p.components().filter_map(|c| if let Component::Normal(n) = c { Some(n.to_string_lossy().into_owned()) } else { None }).collect::<Vec<_>>();
    let (from, to) = (parts(from), parts(to));
    let same = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let up = std::iter::repeat_n("..".to_owned(), from.len() - same);
    let way: Vec<_> = up.chain(to[same..].iter().map(|p| otio::escape(p))).collect();
    if way.is_empty() { "./".into() } else { format!("{}/", way.join("/")) }
}

/// Scene files below a folder, and what cannot be read. Links to folders are not followed.
fn scene_files(dir: &Path, out: &mut Vec<PathBuf>, problems: &mut Vec<Value>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => return problems.push(json!({"file": dir, "problem": e.to_string()})),
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() && !name.starts_with('.') && !["target", "node_modules"].contains(&name.as_str()) {
            scene_files(&path, out, problems);
        } else if path.is_file() && path.extension().is_some_and(|e| e == "json") {
            out.push(path);
        }
    }
}

impl Service {
    pub(super) fn one_cut(&self, id: &str, change: impl FnOnce(&SceneDoc, &mut CutDef) -> Result<(), ApiError>) -> Result<CutDef, ApiError> {
        let _transition = self.transition.lock().unwrap();
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        let old = scene.cut_named(id).map_err(rejected)?;
        let mut new = old.clone();
        change(scene, &mut new)?;
        if new != *old {
            self.dispatch_locked(Diff::UpsertCut { cut: new.clone() })?;
        }
        Ok(new)
    }

    /// The cuts in the order of the film. Their first frames are those in the whole film, also if a search leaves some out.
    pub fn find_cuts(&self, r: ListCutsReq) -> ApiResult {
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        let search = Search { label: r.label, text: r.text };
        let (mut cuts, mut start) = (vec![], 0);
        for cut in scene.film() {
            let first = start;
            start += u64::from(cut.duration_frames.max(1));
            if !search.finds(cut) {
                continue;
            }
            let takes = scene.takes.get(&cut.id);
            cuts.push(json!({
                "id": cut.id,
                "name": cut.name,
                "order": cut.order,
                "durationFrames": cut.duration_frames,
                "startsAtFrame": first,
                "deterministicSeed": cut.deterministic_seed,
                "startPlacementOverrides": cut.start.placements.len(),
                "endPlacementOverrides": cut.end.placements.len(),
                "beats": cut.beats.len(),
                "labels": cut.labels,
                "ticks": notes::ticks(&cut.notes),
                "takes": takes.map_or(0, |t| t.takes.len()),
                "chosenTake": takes.and_then(|t| t.chosen),
                "selected": state.active_cut_id.as_deref() == Some(cut.id.as_str()),
            }));
        }
        Ok(json!({"cuts": cuts, "frames": start, "seconds": start as f64 / f64::from(scene.fps.max(1))}))
    }

    /// The cuts of all scene files below a directory, as they are saved.
    pub fn search_scenes(&self, r: SearchScenesReq) -> ApiResult {
        let dir = Path::new(&r.dir);
        if !dir.is_dir() {
            return Err(ApiError::new(404, "notFound", format!("{} is not a directory", dir.display())));
        }
        let search = Search { label: r.search.label, text: r.search.text };
        let (mut files, mut scenes, mut problems) = (vec![], vec![], vec![]);
        scene_files(dir, &mut files, &mut problems);
        let mut read = 0;
        for file in files {
            let value = std::fs::read(&file).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string()));
            let scene = match value {
                // Another kind of JSON, such as a library.
                Ok(v) if v.get("schemaVersion").is_none() || v.get("id").is_none() => continue,
                Ok(v) => serde_json::from_value::<SceneDoc>(v).map_err(|e| e.to_string()),
                Err(e) => Err(e),
            };
            match scene {
                Ok(scene) => {
                    read += 1;
                    let found = scene.film().into_iter().zip(1..).filter(|(c, _)| search.finds(c));
                    let cuts: Vec<_> = found.map(|(c, place)| json!({"id": c.id, "name": c.name, "place": place, "durationFrames": c.duration_frames, "labels": c.labels, "ticks": notes::ticks(&c.notes)})).collect();
                    if !cuts.is_empty() {
                        scenes.push(json!({"file": file, "sceneId": scene.id, "name": scene.name, "cuts": cuts}));
                    }
                }
                Err(e) => problems.push(json!({"file": file, "problem": e})),
            }
        }
        Ok(json!({"scenes": scenes, "scenesRead": read, "problems": problems}))
    }

    /// Changes the place of a cut in the film as one undo step.
    pub fn move_cut(&self, id: String, r: MoveCutReq) -> ApiResult {
        {
            let _transition = self.transition.lock().unwrap();
            let state = self.bus.state();
            let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
            let id = &scene.cut_named(&id).map_err(rejected)?.id;
            let mut wanted: Vec<_> = scene.film().iter().map(|c| c.id.clone()).collect();
            let now = wanted.iter().position(|c| c == id).expect("found above");
            let to = match (r.to, r.by) {
                (Some(to), None) => to.checked_sub(1),
                (None, Some(by)) => i64::try_from(now).ok().and_then(|n| n.checked_add(by)).and_then(|n| usize::try_from(n).ok()),
                _ => return Err(ApiError::bad("give its new place with to, or a number of places with by")),
            };
            let to = to.filter(|to| *to < wanted.len());
            let to = to.ok_or_else(|| ApiError::bad(format!("the cut is number {} of {}, and cannot go there", now + 1, wanted.len())))?;
            let id = wanted.remove(now);
            wanted.insert(to, id);
            self.arrange_locked(scene, &wanted, vec![])?;
        }
        self.list_cuts()
    }

    /// Brings the cuts into this order together with other edits, as one undo step. The caller holds the transition lock.
    pub(super) fn arrange_locked(&self, scene: &SceneDoc, wanted: &[String], mut diffs: Vec<Diff>) -> Result<(), ApiError> {
        for (id, order) in scene.arrange(wanted) {
            let cut = scene.cuts.iter().find(|c| c.id == id).cloned().ok_or_else(|| rejected(ReconcileError::UnknownCut(id)))?;
            diffs.push(Diff::UpsertCut { cut: CutDef { order, ..cut } });
        }
        if !diffs.is_empty() {
            self.dispatch_locked(Diff::Batch { diffs })?;
        }
        Ok(())
    }

    pub fn label_cut(&self, id: String, r: LabelCutReq) -> ApiResult {
        if r.add.is_empty() && r.remove.is_empty() {
            return Err(ApiError::bad("name a label with add or remove"));
        }
        let cut = self.one_cut(&id, |_, cut| {
            for label in &r.remove {
                let at = cut.labels.iter().position(|l| l == label).ok_or_else(|| ApiError::bad(format!("the cut has no label `{label}`")))?;
                cut.labels.remove(at);
            }
            for label in &r.add {
                check_label(label).map_err(ApiError::bad)?;
                if cut.labels.contains(label) {
                    return Err(ApiError::bad(format!("the cut has the label `{label}` already")));
                }
                cut.labels.push(label.clone());
            }
            Ok(())
        })?;
        Ok(json!({"cutId": cut.id, "labels": cut.labels}))
    }

    /// Adds, ticks or removes one line in the notes of a cut. The others stay as they are.
    pub fn note_cut(&self, id: String, r: NoteCutReq) -> ApiResult {
        if r.frame.is_some() && r.add.is_none() {
            return Err(ApiError::bad("frame needs add"));
        }
        let cut = self.one_cut(&id, |_, cut| {
            cut.notes = match (&r.add, r.tick, r.remove) {
                (Some(words), None, None) => notes::add(&cut.notes, words, r.frame, cut.duration_frames),
                (None, Some(line), None) => notes::tick(&cut.notes, line),
                (None, None, Some(line)) => notes::remove(&cut.notes, line),
                _ => Err("use one of add, tick and remove".into()),
            }
            .map_err(ApiError::bad)?;
            Ok(())
        })?;
        Ok(json!({"cutId": cut.id, "notes": cut.notes, "ticks": notes::ticks(&cut.notes)}))
    }

    /// Why there are no frames that show a cut as it is now, or where they are.
    fn sequence_of(&self, state: &AppState, cut: &CutDef, pass: RenderPassMode, dirs: &[PathBuf]) -> Result<Result<(PathBuf, Record), &'static str>, ApiError> {
        if !Self::valid_cut_filename(&cut.id) {
            return Ok(Err("its id cannot be a file name"));
        }
        let own = PathBuf::from(format!("sequence-{}", cut.id));
        let mut found = vec![];
        for rel in dirs.iter().chain([&own]) {
            let path = self.output_directory(rel)?.join(Record::file(&cut.id, pass));
            let record = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Record>(&b).ok());
            if let Some(record) = record.filter(|r| r.cut_id == cut.id && r.pass == pass) {
                let written = std::fs::metadata(&path).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                found.push((written, rel.clone(), record));
            }
        }
        if found.is_empty() {
            return Ok(Err("it has no recorded sequence. Use render_sequence with record"));
        }
        let print = take::freeze(state, &cut.id).map_err(rejected)?.print;
        found.retain(|(.., r)| r.print == print);
        if found.is_empty() {
            return Ok(Err("it was changed since its last sequence"));
        }
        let frames = cut.duration_frames.max(1);
        found.retain(|(.., r)| r.frames.keys().copied().eq(0..frames));
        if found.is_empty() {
            return Ok(Err("frames of its sequence are missing"));
        }
        let files = self.cut_files(state, &cut.id)?;
        found.retain(|(.., r)| r.files == files);
        if found.is_empty() {
            return Ok(Err("a file of its models was changed since its last sequence"));
        }
        // The newest first.
        found.sort_by_key(|f| std::cmp::Reverse(f.0));
        for (_, rel, record) in found {
            let dir = self.output_directory(&rel)?;
            let whole = |(frame, sha): (&u32, &String)| {
                std::fs::read(dir.join(Record::frame_file(&cut.id, *frame, pass))).is_ok_and(|b| ragatta_capture::blob::sha256_hex(&b) == *sha)
            };
            if record.frames.iter().all(whole) {
                return Ok(Ok((rel, record)));
            }
        }
        Ok(Err("pictures of its sequence were changed or removed"))
    }

    /// Writes the film as OpenTimelineIO, with the newest recorded sequence of each cut that shows it as it is now.
    pub fn export_otio(&self, r: ExportOtioReq) -> ApiResult {
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        if scene.cuts.is_empty() {
            return Err(ApiError::bad("the scene has no cuts"));
        }
        let pass = r.pass.as_deref().map(|p| parse_enum("pass", p)).transpose()?.unwrap_or(state.render_pass);
        let _guard = self.capture_write.lock().unwrap();
        let rel = match r.out_path {
            Some(path) if Path::new(&path).extension().is_some_and(|e| e == "otio") => PathBuf::from(path),
            Some(_) => return Err(ApiError::bad("out_path must end in .otio")),
            None => self.free_name("", &scene.id, "otio")?,
        };
        let parent = rel.parent().unwrap_or(Path::new("")).to_owned();
        let path = self.output_directory(&parent)?.join(rel.file_name().ok_or_else(|| ApiError::bad("missing file name"))?);
        let dirs: Vec<PathBuf> = r.sequence_dirs.iter().map(PathBuf::from).collect();
        let (mut media, mut without) = (BTreeMap::new(), vec![]);
        for cut in scene.film() {
            match self.sequence_of(&state, cut, pass, &dirs)? {
                Ok((dir, record)) => {
                    let (prefix, suffix) = (format!("{}-", cut.id), format!("-{}.png", pass.tag()));
                    media.insert(cut.id.clone(), Media { folder: way(&parent, &dir), prefix, suffix, width: record.width, height: record.height });
                }
                Err(reason) => without.push(json!({"cutId": cut.id, "reason": reason})),
            }
        }
        let text = serde_json::to_vec_pretty(&otio::timeline(scene, &media)).map_err(|e| ApiError::new(500, "internal", e.to_string()))?;
        self.write_output(&path, &text)?;
        let frames: u64 = scene.cuts.iter().map(|c| u64::from(c.duration_frames.max(1))).sum();
        Ok(json!({"path": path, "cuts": scene.cuts.len(), "frames": frames, "withoutFrames": without}))
    }

    /// `<dir>/<name>-<number>.<ending>`, which no file has yet.
    pub(super) fn free_name(&self, dir: &str, name: &str, ending: &str) -> Result<PathBuf, ApiError> {
        let clean: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || "-_".contains(c) { c } else { '_' }).collect();
        let parent = self.output_directory(Path::new(dir))?;
        // One that is in the trash can still be named by a take that undo brings back.
        let trashed = self.trashed(Path::new(dir))?;
        // A picture can come with others and a record, whose names are its own.
        let ends = publish::PARTS.iter().map(|p| p.1).chain([".sample.json", ".publish.json"]).skip(if ending == "png" { 0 } else { usize::MAX });
        let ends: Vec<_> = std::iter::once("").chain(ends).collect();
        let taken =
            |f: &String| ends.iter().map(|end| format!("{f}{end}")).any(|f| parent.join(&f).symlink_metadata().is_ok() || trashed.contains(&f.to_lowercase()));
        let free = (1..100_000).map(|n| format!("{clean}-{n}.{ending}")).find(|f| !taken(f));
        Ok(Path::new(dir).join(free.ok_or_else(|| ApiError::new(409, "exists", "there is no free name left"))?))
    }

    /// Writes a new file below the output directory. An existing one is never replaced.
    pub(super) fn write_output(&self, path: &Path, bytes: &[u8]) -> Result<(), ApiError> {
        use std::io::Write;
        let failed = |e: std::io::Error| match e.kind() {
            std::io::ErrorKind::AlreadyExists => ApiError::new(409, "exists", format!("{} exists and is never replaced", path.display())),
            _ => ApiError::new(500, "io", format!("{}: {e}", path.display())),
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(failed)?;
        }
        std::fs::File::create_new(path).and_then(|mut f| f.write_all(bytes)).map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Another call can add the scene to a record while this one still has it without.
    #[test]
    fn a_record_without_a_scene_goes_back_to_one_that_has_it() {
        let d = tempfile::tempdir().unwrap();
        let v = json!({"cutId": "wide", "print": "p", "pass": RenderPassMode::PbrLit, "fps": 24, "durationFrames": 3, "width": 8, "height": 8, "files": {}, "frames": {"0": "a"}});
        let pass = RenderPassMode::PbrLit;
        let old: Record = serde_json::from_value(v).unwrap();
        let there = Record { scene_id: Some("duet".into()), frames: BTreeMap::from([(1, "b".into())]), ..old.clone() };
        there.write(&d.path().join(Record::file("wide", pass))).unwrap();
        assert!(old.is_in(d.path()));
        assert_eq!(old.clone().open(d.path()), there);
        // A record of something else stays apart.
        let other = Record { print: "q".into(), ..old };
        assert!(!other.is_in(d.path()));
        assert_eq!(other.clone().open(d.path()), other);
    }

    #[test]
    fn ways_lead_from_the_file_to_the_frames() {
        let way = |a: &str, b: &str| way(Path::new(a), Path::new(b));
        assert_eq!(
            (way("", "a-1"), way("films", "my s/a#1%"), way("a/b", "a/b"), way("a", "")),
            ("a-1/".into(), "../my%20s/a%231%25/".into(), "./".into(), "../".into())
        );
    }
}
