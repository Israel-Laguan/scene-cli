//! Pictures with a record, sequences that stop, and cleaning up what nothing uses (IT-CAPTURE-005 and 007, IT-STAGE-009).

use ragatta_api::service::*;
use ragatta_capture::{CaptureRequest, CaptureResult, Capturer, RuntimeError, blob::sha256_hex};
use ragatta_core::{AppState, Diff, RenderPassMode};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Paints the pass and the roll of the camera, fails after some pictures, and can change a file while it draws.
#[derive(Clone, Default)]
struct Painter {
    left: Arc<Mutex<Option<u32>>>,
    touches: Arc<Mutex<Option<PathBuf>>>,
    /// Files that somebody else brings from one folder to another when the pictures run out.
    brings: Arc<Mutex<Option<[PathBuf; 2]>>>,
}
impl Capturer for Painter {
    fn capture(&self, state: AppState, r: CaptureRequest) -> Result<CaptureResult, RuntimeError> {
        if let Some(left) = &mut *self.left.lock().unwrap() {
            let Some(less) = left.checked_sub(1) else {
                if let Some([from, to]) = &*self.brings.lock().unwrap() {
                    for file in std::fs::read_dir(from)? {
                        let file = file?;
                        std::fs::copy(file.path(), to.join(file.file_name()))?;
                    }
                }
                return Err(RuntimeError::Timeout("a model".into()));
            };
            *left = less;
        }
        if let Some(path) = &*self.touches.lock().unwrap() {
            std::fs::write(path, "another model")?;
        }
        let pass = match r.pass {
            RenderPassMode::PbrLit => 1,
            RenderPassMode::CelOutline => 2,
            RenderPassMode::Depth => 3,
            RenderPassMode::SemanticMask => 4,
        };
        std::fs::create_dir_all(r.out_path.parent().unwrap())?;
        let color = image::Rgba([state.active_camera.roll_deg.abs() as u8, pass, 200, 255]);
        image::RgbaImage::from_pixel(r.width, r.height, color).save(&r.out_path).map_err(|e| RuntimeError::Encode(e.to_string()))?;
        let sha256 = sha256_hex(&std::fs::read(&r.out_path)?);
        Ok(CaptureResult { path: r.out_path, width: r.width, height: r.height, pass: r.pass, sha256 })
    }
    fn shutdown(&self) {}
}

fn req<T: serde::de::DeserializeOwned>(v: Value) -> T {
    serde_json::from_value(v).unwrap()
}

/// The smallest file that is a model.
const MODEL: &str = r#"{"asset": {"version": "2.0"}}"#;

struct Stage {
    svc: Service,
    dir: tempfile::TempDir,
    painter: Painter,
}

impl Stage {
    /// The storyboard with models that are plain files, saved as `scenes/shot.json`.
    fn new() -> Self {
        let (dir, painter) = (tempfile::tempdir().unwrap(), Painter::default());
        let svc = Service::new(painter.clone(), dir.path().join("out"), dir.path().join("blobs")).unwrap();
        for id in ["TEST-CESIUMMAN", "TEST-RIGGEDFIGURE"] {
            let model = dir.path().join(format!("{id}.glb"));
            std::fs::write(&model, MODEL).unwrap();
            svc.dispatch(Diff::ImportAsset { asset: req(json!({"id": id, "name": id, "sourceUri": model})) }).unwrap();
        }
        let scene: Value = serde_json::to_value(ragatta_core::three::parse(include_bytes!("../../../docs/schemas/storyboard.example.json")).unwrap()).unwrap();
        svc.load_scene(LoadSceneReq { path: None, scene: Some(scene) }).unwrap();
        std::fs::create_dir(dir.path().join("scenes")).unwrap();
        svc.save_scene(SaveSceneReq { path: Some(dir.path().join("scenes/shot.json").display().to_string()) }).unwrap();
        Self { svc, dir, painter }
    }
    fn still(&self, more: Value) -> ApiResult {
        let mut r = json!({"cut_id": "wide", "width": 16, "height": 16});
        r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.svc.capture_still(req(r))
    }
    fn render(&self, more: Value) -> ApiResult {
        let mut r = json!({"cut_id": "wide", "passes": ["pbr"], "width": 16, "height": 16, "record": true});
        r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.svc.render_sequence(req(r))
    }
    fn roll(&self, degrees: f32) {
        self.svc.change_cut("wide".into(), req(json!({"changes": {"durationFrames": 3, "both": {"camera": {"rollDeg": degrees}}}}))).unwrap();
    }
    fn out(&self, path: &str) -> PathBuf {
        self.dir.path().join("out").join(path)
    }
    /// Every file below the output directory.
    fn files(&self) -> Vec<String> {
        fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
            for path in std::fs::read_dir(dir).into_iter().flatten().map(|e| e.unwrap().path()) {
                if path.is_dir() { walk(&path, root, out) } else { out.push(path.strip_prefix(root).unwrap().display().to_string()) }
            }
        }
        let mut out = vec![];
        walk(&self.out(""), &self.out(""), &mut out);
        out.sort();
        out
    }
    fn clean(&self) -> Vec<(String, String)> {
        let r = self.svc.clean_files(CleanFilesReq::default()).unwrap();
        let name = |v: &Value| Path::new(v["path"].as_str().unwrap()).file_name().unwrap().to_string_lossy().into_owned();
        r["unused"].as_array().unwrap().iter().map(|v| (name(v), v["why"].as_str().unwrap().to_owned())).collect()
    }
}

const SET: [&str; 5] = ["a.png", "a.png.cel.png", "a.png.depth.png", "a.png.sample.json", "a.png.semantic.png"];

#[test]
fn a_set_has_four_passes_and_a_record_that_describes_them() {
    let s = Stage::new();
    let r = s.still(json!({"set": true, "out_path": "a.png", "frame": 1})).unwrap();
    assert_eq!(s.files(), SET);
    let record: Value = serde_json::from_slice(&std::fs::read(s.out("a.png.sample.json")).unwrap()).unwrap();
    assert_eq!(r["set"], record);
    assert_eq!((&record["cutId"], &record["frame"], &record["sceneId"]), (&json!("wide"), &json!(1), &json!(s.svc.bus.state().active_scene_id)));
    for (key, end, pass) in [("picture", "", 1), ("depth", ".depth.png", 3), ("mask", ".semantic.png", 4), ("cel", ".cel.png", 2)] {
        let bytes = std::fs::read(s.out(&format!("a.png{end}"))).unwrap();
        assert_eq!(record["pictures"][key]["sha256"], sha256_hex(&bytes));
        assert_eq!(image::load_from_memory(&bytes).unwrap().to_rgba8().get_pixel(0, 0)[1], pass, "{key}");
    }
    let [red, green, blue] = ragatta_capture::frame::mask_rgb("actor");
    assert_eq!(record["labels"]["actor"], format!("#{red:02x}{green:02x}{blue:02x}"));
    assert_eq!((&r["sha256"], &r["path"]), (&record["pictures"]["picture"]["sha256"], &json!(s.out("a.png"))));
    // Nothing is replaced without asking, and a single photo cannot take a part of the set away.
    for more in [json!({"set": true}), json!({}), json!({"out_path": "a.png.depth.png"})] {
        let mut more = more;
        more.as_object_mut().unwrap().entry("out_path").or_insert(json!("a.png"));
        assert_eq!(s.still(more.clone()).unwrap_err().status, 409, "{more}");
    }
    assert_eq!(std::fs::read(s.out("a.png.sample.json")).unwrap(), record.to_string().into_bytes());
    s.roll(5.0);
    s.still(json!({"set": true, "out_path": "a.png", "replace": true})).unwrap();
    assert_eq!(s.files(), SET);
    for bad in [
        json!({"set": true, "pass": "cel"}),
        json!({"set": true, "overlay": true}),
        json!({"replace": true}),
        json!({"set": true, "replace": true, "take": true}),
    ] {
        assert_eq!(s.still(bad.clone()).unwrap_err().status, 400, "{bad}");
    }
    // Without a name, each set gets a new one, and none that a part of it has already.
    s.still(json!({"out_path": "sets/wide-set-1.png.depth.png"})).unwrap();
    assert_eq!(s.still(json!({"set": true})).unwrap()["path"], json!(s.out("sets/wide-set-2.png")));
    std::fs::remove_file(s.out("sets/wide-set-1.png.depth.png")).unwrap();
    assert_eq!(s.still(json!({"set": true})).unwrap()["path"], json!(s.out("sets/wide-set-1.png")));
    assert_eq!(s.still(json!({"set": true})).unwrap()["path"], json!(s.out("sets/wide-set-3.png")));
}

#[test]
fn a_set_that_fails_or_whose_files_change_leaves_the_old_one() {
    let s = Stage::new();
    s.still(json!({"set": true, "out_path": "a.png"})).unwrap();
    let read = || SET.map(|f| std::fs::read(s.out(f)).unwrap());
    let old = read();
    s.roll(7.0);
    let again = || s.still(json!({"set": true, "out_path": "a.png", "replace": true})).unwrap_err();
    // The renderer stops after two of the four passes.
    *s.painter.left.lock().unwrap() = Some(2);
    assert_eq!(again().body["error"], "capture");
    *s.painter.left.lock().unwrap() = None;
    let model = s.dir.path().join("TEST-CESIUMMAN.glb");
    *s.painter.touches.lock().unwrap() = Some(model.clone());
    assert_eq!(again().body["error"], "filesChanged");
    *s.painter.touches.lock().unwrap() = None;
    std::fs::remove_file(&model).unwrap();
    let gone = again();
    assert_eq!((gone.status, gone.body["error"].as_str()), (422, Some("missingFiles")));
    assert!(gone.body["detail"].as_str().unwrap().contains("TEST-CESIUMMAN.glb"), "{:?}", gone.body);
    assert_eq!((s.files(), read()), (SET.map(String::from).to_vec(), old));
}

/// A plain photo may replace that of a take, as before, and then the record goes. If the photo fails, both stay.
#[test]
fn a_photo_that_replaces_another_takes_its_record_away() {
    let s = Stage::new();
    s.still(json!({"take": true, "out_path": "t.png"})).unwrap();
    let before = ["t.png", "t.png.sample.json"].map(|f| std::fs::read(s.out(f)).unwrap());
    s.roll(4.0);
    *s.painter.left.lock().unwrap() = Some(0);
    s.still(json!({"out_path": "t.png"})).unwrap_err();
    assert_eq!(["t.png", "t.png.sample.json"].map(|f| std::fs::read(s.out(f)).unwrap()), before);
    *s.painter.left.lock().unwrap() = None;
    s.still(json!({"out_path": "t.png"})).unwrap();
    assert_eq!(s.files(), ["t.png"]);
}

/// The frames before a failure stay, and the record never describes others.
#[test]
fn a_sequence_that_stops_can_go_on_and_never_lies() {
    let s = Stage::new();
    s.roll(1.0);
    *s.painter.left.lock().unwrap() = Some(2);
    let e = s.render(json!({})).unwrap_err();
    assert_eq!((&e.body["framesWritten"], &e.body["records"]), (&json!(2), &json!([{"pass": "PbrLit", "missingFrames": 1}])));
    *s.painter.left.lock().unwrap() = None;
    assert_eq!(s.render(json!({"from": 2})).unwrap()["records"][0]["missingFrames"], 0);
    let record = || -> Value { serde_json::from_slice(&std::fs::read(s.out("sequence-wide/wide-pbr.sequence.json")).unwrap()).unwrap() };
    let whole = record();
    // The same frames again without a record change nothing.
    s.render(json!({"record": false})).unwrap();
    assert_eq!(record(), whole);
    // Other frames in the same place go out of the record before they are drawn.
    s.roll(9.0);
    *s.painter.left.lock().unwrap() = Some(1);
    s.render(json!({"record": false})).unwrap_err();
    let frames = |of: &Value| of["frames"].as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(frames(&record()), ["1", "2"], "the others are as they were");
    *s.painter.left.lock().unwrap() = None;
    *s.painter.touches.lock().unwrap() = Some(s.dir.path().join("TEST-CESIUMMAN.glb"));
    assert_eq!(s.render(json!({})).unwrap_err().body["error"], "filesChanged");
    assert_eq!(record()["frames"], json!({}));
    // Also if a later frame fails, which is what the error says then.
    std::fs::write(s.dir.path().join("TEST-CESIUMMAN.glb"), MODEL).unwrap();
    *s.painter.left.lock().unwrap() = Some(1);
    let e = s.render(json!({})).unwrap_err();
    assert_eq!((&e.body["error"], &e.body["records"]), (&json!("capture"), &json!([])));
    assert_eq!(record()["frames"], json!({}));
}

/// Two calls can draw into one folder. The one that fails must not take away what the other one finished.
#[test]
fn a_sequence_that_stops_leaves_the_record_of_another_call() {
    let s = Stage::new();
    s.roll(1.0);
    s.render(json!({"out_dir": "other", "width": 32})).unwrap();
    *s.painter.left.lock().unwrap() = Some(1);
    *s.painter.brings.lock().unwrap() = Some([s.out("other"), s.out("x")]);
    let e = s.render(json!({"out_dir": "x"})).unwrap_err();
    assert_eq!((&e.body["framesWritten"], &e.body["records"]), (&json!(1), &json!([])));
    let name = "wide-pbr.sequence.json";
    assert_eq!(std::fs::read(s.out("x").join(name)).unwrap(), std::fs::read(s.out("other").join(name)).unwrap());
    // Also if a frame of the first one is still there.
    std::fs::remove_file(s.out("other/wide-00000-pbr.png")).unwrap();
    *s.painter.left.lock().unwrap() = Some(1);
    *s.painter.brings.lock().unwrap() = Some([s.out("other"), s.out("y")]);
    assert_eq!(s.render(json!({"out_dir": "y"})).unwrap_err().body["records"], json!([]));
    let left: Value = serde_json::from_slice(&std::fs::read(s.out("y").join(name)).unwrap()).unwrap();
    assert_eq!((&left["width"], left["frames"].as_object().unwrap().keys().collect::<Vec<_>>()), (&json!(32), vec![&"1".to_owned(), &"2".to_owned()]));
    // With the same size and another picture, only frames that are still ours get into a record.
    let same = Stage::new();
    same.roll(1.0);
    std::fs::create_dir_all(same.out("other")).unwrap();
    std::fs::write(same.out("other/wide-00000-pbr.png"), "another picture").unwrap();
    *same.painter.left.lock().unwrap() = Some(2);
    *same.painter.brings.lock().unwrap() = Some([same.out("other"), same.out("x")]);
    let e = same.render(json!({"out_dir": "x"})).unwrap_err();
    assert_eq!(e.body["records"], json!([{"pass": "PbrLit", "missingFrames": 2}]));
}

/// A later call adds its frames to a record, and does not confirm older ones that somebody changed.
#[test]
fn a_record_that_goes_on_loses_frames_that_changed() {
    let s = Stage::new();
    s.roll(1.0);
    s.render(json!({"to": 1})).unwrap();
    std::fs::write(s.out("sequence-wide/wide-00000-pbr.png"), "another picture").unwrap();
    assert_eq!(s.render(json!({"from": 2})).unwrap()["records"][0]["missingFrames"], 1);
    let record: Value = serde_json::from_slice(&std::fs::read(s.out("sequence-wide/wide-pbr.sequence.json")).unwrap()).unwrap();
    assert_eq!(record["frames"].as_object().unwrap().keys().collect::<Vec<_>>(), ["1", "2"]);
}

/// A call that draws nothing changes nothing, with a record and without.
#[test]
fn a_sequence_that_never_starts_leaves_its_record() {
    let s = Stage::new();
    s.roll(1.0);
    s.render(json!({})).unwrap();
    let before = std::fs::read(s.out("sequence-wide/wide-pbr.sequence.json")).unwrap();
    *s.painter.left.lock().unwrap() = Some(0);
    for more in [json!({}), json!({"record": false}), json!({"width": 32})] {
        s.render(more.clone()).unwrap_err();
        assert_eq!(std::fs::read(s.out("sequence-wide/wide-pbr.sequence.json")).unwrap(), before, "{more}");
    }
    // One that stops later only loses what it drew over.
    *s.painter.left.lock().unwrap() = Some(1);
    let e = s.render(json!({})).unwrap_err();
    assert_eq!(e.body["records"][0]["missingFrames"], 0, "the same picture again");
}

/// Records did not always say their scene. They go on like others.
#[test]
fn a_record_without_a_scene_goes_on_after_a_stop() {
    let s = Stage::new();
    s.roll(1.0);
    s.render(json!({"to": 0})).unwrap();
    let path = s.out("sequence-wide/wide-pbr.sequence.json");
    let mut old: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("sceneId").unwrap();
    std::fs::write(&path, old.to_string()).unwrap();
    *s.painter.left.lock().unwrap() = Some(1);
    let e = s.render(json!({"from": 1})).unwrap_err();
    assert_eq!(e.body["records"], json!([{"pass": "PbrLit", "missingFrames": 1}]));
}

/// Its record can have more frames than the cut has now.
#[test]
fn a_cut_that_got_shorter_keeps_its_record_and_goes_on() {
    let s = Stage::new();
    s.roll(1.0);
    s.render(json!({})).unwrap();
    let path = s.out("sequence-wide/wide-pbr.sequence.json");
    let before = std::fs::read(&path).unwrap();
    s.svc.change_cut("wide".into(), req(json!({"changes": {"durationFrames": 1}}))).unwrap();
    s.render(json!({"record": false})).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before);
    *s.painter.left.lock().unwrap() = Some(0);
    assert_eq!(s.render(json!({})).unwrap_err().body["error"], "capture");
    *s.painter.left.lock().unwrap() = None;
    s.still(json!({"out_path": "a.png"})).unwrap();
}

/// A record that does not say its scene stays that way if it is about something else.
#[test]
fn a_foreign_record_without_a_scene_is_not_taken_over() {
    let s = Stage::new();
    s.roll(1.0);
    s.render(json!({})).unwrap();
    let path = s.out("sequence-wide/wide-pbr.sequence.json");
    let mut old: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("sceneId").unwrap();
    std::fs::write(&path, old.to_string()).unwrap();
    s.roll(2.0);
    *s.painter.left.lock().unwrap() = Some(1);
    s.render(json!({"to": 1})).unwrap_err();
    let left: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert!(left["frames"]["2"].is_string() && left.get("sceneId").is_none(), "{left}");
}

/// A link has another name than the picture that the scene shows with it.
#[cfg(unix)]
#[test]
fn a_picture_that_the_scene_shows_through_a_link_is_used() {
    let s = Stage::new();
    for name in ["source", "other"] {
        s.still(json!({"set": true, "out_path": format!("sets/{name}.png")})).unwrap();
    }
    let alias = s.dir.path().join("cloth.png");
    std::os::unix::fs::symlink(s.out("sets/source.png"), &alias).unwrap();
    let wear = |path: Value| s.svc.update_placement("actor".into(), req(json!({"material_overrides": path}))).unwrap();
    wear(json!({"color": alias}));
    assert_eq!(s.clean().iter().map(|u| u.0.as_str()).collect::<Vec<_>>(), ["other.png"]);
    // In the trash, the link leads nowhere, and still says what it needs.
    wear(json!({"color": "#ffffff"}));
    let code = s.svc.clean_files(CleanFilesReq::default()).unwrap()["confirm"].clone();
    s.svc.clean_files(req(json!({"confirm": code}))).unwrap();
    wear(json!({"color": alias}));
    let trash = s.svc.empty_trash(EmptyTrashReq::default()).unwrap();
    assert_eq!((trash["trash"].as_array().unwrap().len(), trash["usedAgain"].as_array().unwrap().len()), (1, 1));
}

/// A take that is not saved yet still has the texture that it was taken with.
#[test]
fn a_texture_that_only_a_take_shows_is_used() {
    let s = Stage::new();
    s.still(json!({"set": true, "out_path": "sets/source.png"})).unwrap();
    let wear = |color: Value| s.svc.update_placement("actor".into(), req(json!({"material_overrides": {"color": color}}))).unwrap();
    wear(json!(s.out("sets/source.png")));
    s.still(json!({"take": true})).unwrap();
    wear(json!("#ffffff"));
    assert!(s.clean().is_empty(), "{:?}", s.clean());
}

/// A model of the scene can have a picture as its texture, and only the model says so.
#[test]
fn a_texture_of_a_model_is_used() {
    let s = Stage::new();
    for name in ["albedo", "other"] {
        s.still(json!({"set": true, "out_path": format!("assets/{name}.png")})).unwrap();
    }
    let model = s.out("assets/mesh.gltf");
    std::fs::write(&model, r#"{"asset": {"version": "2.0"}, "images": [{"uri": "albedo%2Epng"}]}"#).unwrap();
    s.svc.dispatch(Diff::ImportAsset { asset: req(json!({"id": "MESH", "name": "mesh", "sourceUri": model})) }).unwrap();
    assert_eq!(s.clean().iter().map(|u| u.0.as_str()).collect::<Vec<_>>(), ["other.png"]);
    // Also through a link that does not have the name of a model.
    let link = s.dir.path().join("mesh");
    std::os::unix::fs::symlink(&model, &link).unwrap();
    s.svc.dispatch(Diff::ImportAsset { asset: req(json!({"id": "MESH", "name": "mesh", "sourceUri": link})) }).unwrap();
    assert_eq!(s.clean().iter().map(|u| u.0.as_str()).collect::<Vec<_>>(), ["other.png"]);
    // One that cannot be read could use any of them.
    std::fs::write(&model, "{").unwrap();
    assert_eq!(s.svc.clean_files(CleanFilesReq::default()).unwrap_err().body["error"], "unreadable");
    // One that is gone is named, so that somebody can look for it first.
    std::fs::remove_file(&model).unwrap();
    let list = s.svc.clean_files(CleanFilesReq::default()).unwrap();
    assert_eq!((list["unused"].as_array().unwrap().len(), &list["missingModels"]), (2, &json!([model.canonicalize().unwrap_or(model)])));
}

/// A folder can have the name of a model.
#[test]
fn a_folder_called_like_a_model_is_no_model() {
    let s = Stage::new();
    for name in ["albedo", "other"] {
        s.still(json!({"set": true, "out_path": format!("assets.glb/{name}.png")})).unwrap();
    }
    s.svc.update_placement("actor".into(), req(json!({"material_overrides": {"color": s.out("assets.glb/albedo.png")}}))).unwrap();
    assert_eq!(s.clean().iter().map(|u| u.0.as_str()).collect::<Vec<_>>(), ["other.png"]);
    // If a document says that it is a model, nobody can tell what it uses.
    s.svc.dispatch(Diff::ImportAsset { asset: req(json!({"id": "MESH", "name": "mesh", "sourceUri": s.out("assets.glb")})) }).unwrap();
    assert_eq!(s.svc.clean_files(CleanFilesReq::default()).unwrap_err().body["error"], "unreadable");
}

/// A library beside its models names them without a folder.
#[test]
fn a_texture_of_a_model_beside_another_library_is_used() {
    let s = Stage::new();
    for name in ["albedo", "other"] {
        s.still(json!({"set": true, "out_path": format!("assets/{name}.png")})).unwrap();
    }
    std::fs::write(s.out("assets/mesh.gltf"), r#"{"asset": {"version": "2.0"}, "images": [{"uri": "albedo%2Epng"}]}"#).unwrap();
    let library = s.out("assets/library.json");
    let throw_away = || {
        let code = s.svc.clean_files(CleanFilesReq::default()).unwrap()["confirm"].clone();
        s.svc.clean_files(req(json!({"confirm": code}))).unwrap();
    };
    let write = || std::fs::write(&library, json!({"assets": [{"id": "MESH", "sourceUri": "mesh.gltf"}]}).to_string()).unwrap();
    write();
    assert_eq!(s.clean().iter().map(|u| u.0.as_str()).collect::<Vec<_>>(), ["other.png"]);
    // And in the trash, when the library comes later.
    std::fs::remove_file(&library).unwrap();
    throw_away();
    write();
    let trash = s.svc.empty_trash(EmptyTrashReq::default()).unwrap();
    assert_eq!((trash["trash"].as_array().unwrap().len(), trash["usedAgain"].as_array().unwrap().len()), (1, 1));
}

/// A name in the trash is taken. If the trash cannot be read, no name is free.
#[cfg(unix)]
#[test]
fn a_take_needs_a_trash_that_can_be_read() {
    let s = Stage::new();
    std::fs::create_dir_all(s.out(".trash/1")).unwrap();
    std::os::unix::fs::symlink("takes", s.out(".trash/1/takes")).unwrap();
    assert_eq!(s.still(json!({"take": true})).unwrap_err().body["error"], "unreadable");
}

/// A photo of a take can become a frame, and then the sequence belongs to that take, too.
#[test]
fn a_sequence_with_the_photo_of_a_take_is_used() {
    let s = Stage::new();
    s.roll(1.0);
    s.still(json!({"take": true, "frame": 1, "out_path": "archive/wide-00001-pbr.png"})).unwrap();
    s.render(json!({"out_dir": "archive"})).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(15));
    s.render(json!({"out_dir": "new"})).unwrap();
    assert!(s.clean().is_empty(), "{:?}", s.clean());
    // Without the take, it goes. When the take comes back, the trash keeps it.
    s.svc.undo().unwrap();
    let code = s.svc.clean_files(CleanFilesReq::default()).unwrap()["confirm"].clone();
    assert_eq!(s.clean().len(), 1);
    s.svc.clean_files(req(json!({"confirm": code}))).unwrap();
    s.svc.redo().unwrap();
    let trash = s.svc.empty_trash(EmptyTrashReq::default()).unwrap();
    assert_eq!((trash["trash"].as_array().unwrap().len(), trash["usedAgain"].as_array().unwrap().len()), (0, 1));
}

/// After a link, `..` is the folder above the place where the link leads.
#[cfg(unix)]
#[test]
fn a_timeline_that_goes_back_from_a_link_still_uses_its_frames() {
    let s = Stage::new();
    s.roll(1.0);
    s.render(json!({"out_dir": "archive"})).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(15));
    s.render(json!({"out_dir": "new"})).unwrap();
    assert_eq!(s.clean().len(), 1);
    std::fs::create_dir(s.out("archive/inside")).unwrap();
    std::os::unix::fs::symlink(s.out("archive/inside"), s.dir.path().join("scenes/alias")).unwrap();
    for path in ["alias/../", "alias/../wide-00000-pbr.png", "alias/../gone.png"] {
        std::fs::write(s.dir.path().join("scenes/film.otio"), json!({"url": path}).to_string()).unwrap();
        assert!(s.clean().is_empty(), "{path}");
    }
}

/// A texture that only a worn variant names is one of the files that a set shows.
#[test]
fn a_worn_texture_that_changes_stops_a_set() {
    let s = Stage::new();
    let texture = s.dir.path().join("coat.png");
    std::fs::write(&texture, "one").unwrap();
    let mut asset = s.svc.bus.state().library["TEST-CESIUMMAN"].clone();
    let hat = json!({"kind": "node", "node": "n", "provenance": {"author": "A", "sourceUrl": "u", "version": "1", "license": "CC0-1.0"}});
    asset.assembly = Some(req(json!({"skeleton": "s", "slots": {"hat": {"variants": {"red": hat}}}, "materials": {"coat": {"wool": texture}}})));
    s.svc.dispatch(Diff::ImportAsset { asset }).unwrap();
    *s.painter.touches.lock().unwrap() = Some(texture);
    assert_eq!(s.still(json!({"set": true, "out_path": "a.png"})).unwrap_err().body["error"], "filesChanged");
}

#[test]
fn a_sequence_never_takes_a_picture_out_of_a_set() {
    let s = Stage::new();
    s.roll(1.0);
    s.still(json!({"set": true, "out_path": "sequence-wide/wide-00002-pbr.png"})).unwrap();
    let before = s.files();
    s.roll(2.0);
    assert_eq!(s.render(json!({})).unwrap_err().status, 409);
    assert_eq!(s.files(), before, "it stops before the first frame");
    // The record of a single photo goes when a frame replaces it, and not before.
    let photo = s.still(json!({"take": true, "out_path": "x/wide-00001-pbr.png"})).unwrap();
    let record = s.out("x/wide-00001-pbr.png.sample.json");
    *s.painter.left.lock().unwrap() = Some(1);
    s.render(json!({"out_dir": "x"})).unwrap_err();
    assert!(record.is_file() && photo["take"] == 1);
    *s.painter.left.lock().unwrap() = None;
    s.render(json!({"out_dir": "x"})).unwrap();
    assert!(!record.exists());
}

/// A scene that is not saved can name a picture, and a timeline beside its frames does not say the name of their folder.
#[test]
fn pictures_of_the_open_scene_and_of_a_timeline_beside_them_are_used() {
    let s = Stage::new();
    s.still(json!({"set": true, "out_path": "sets/cloth.png"})).unwrap();
    assert_eq!(s.clean().len(), 1);
    s.svc.update_placement("actor".into(), req(json!({"material_overrides": {"color": s.out("sets/cloth.png")}}))).unwrap();
    assert!(s.clean().is_empty(), "the scene was not saved since");
    s.roll(1.0);
    s.render(json!({"out_dir": "archive"})).unwrap();
    s.svc.export_otio(req(json!({"out_path": "archive/film.otio", "pass": "pbr", "sequence_dirs": ["archive"]}))).unwrap();
    let film = std::fs::read_to_string(s.out("archive/film.otio")).unwrap();
    assert!(film.contains("\"./\"") && !film.contains("archive"), "{film}");
    std::thread::sleep(std::time::Duration::from_millis(15));
    s.roll(2.0);
    s.render(json!({"out_dir": "new"})).unwrap();
    assert!(s.clean().is_empty());
    // One that was thrown away before the timeline came is not deleted either.
    let away = s.dir.path().join("film.otio");
    std::fs::rename(s.out("archive/film.otio"), &away).unwrap();
    let code = s.svc.clean_files(CleanFilesReq::default()).unwrap()["confirm"].clone();
    s.svc.clean_files(req(json!({"confirm": code}))).unwrap();
    std::fs::create_dir_all(s.out("archive")).unwrap();
    std::fs::rename(&away, s.out("archive/film.otio")).unwrap();
    let trash = s.svc.empty_trash(EmptyTrashReq::default()).unwrap();
    assert_eq!((trash["trash"].as_array().unwrap().len(), trash["usedAgain"].as_array().unwrap().len()), (0, 1));
}

#[test]
fn only_pictures_that_nothing_names_are_unused() {
    let s = Stage::new();
    s.still(json!({"take": true})).unwrap();
    assert_eq!(s.files(), ["takes/wide-1.png", "takes/wide-1.png.sample.json"]);
    for name in ["free", "named", "edited", "record", "foreign", "busy", "odd name"] {
        s.still(json!({"set": true, "out_path": format!("sets/{name}.png")})).unwrap();
    }
    s.still(json!({"out_path": "plain.png"})).unwrap();
    // Named by another scene, not as it was written, of another scene, and just being written.
    std::fs::write(s.dir.path().join("scenes/other.json"), r#"{"x": "sets/%6eamed.png"}"#).unwrap();
    std::fs::write(s.out("sets/edited.png.cel.png"), "x").unwrap();
    let change = |name: &str, from: &str, to: &str| {
        let path = s.out(&format!("sets/{name}.png.sample.json"));
        std::fs::write(&path, std::fs::read_to_string(&path).unwrap().replace(from, to)).unwrap();
    };
    change("record", r#""frame":0"#, r#""frame":2"#);
    change("foreign", "scene-cli", "another-tool");
    std::fs::write(s.out("sets/busy.png.publish.json"), "{}").unwrap();
    assert_eq!(s.clean(), [("free.png".into(), "no take has this picture".into())]);
    // Undo takes the take back, and then nothing names its photo.
    s.svc.undo().unwrap();
    assert_eq!(s.clean().iter().map(|u| u.0.as_str()).collect::<Vec<_>>(), ["free.png", "wide-1.png"]);
    s.svc.redo().unwrap();
    // A scene that was never saved, and a folder that cannot be read, stop it.
    #[cfg(unix)]
    {
        let link = s.dir.path().join("scenes/lost");
        std::os::unix::fs::symlink("/nowhere/at/all", &link).unwrap();
        assert_eq!(s.svc.clean_files(CleanFilesReq::default()).unwrap_err().body["error"], "unreadable");
        std::fs::remove_file(link).unwrap();
    }
    let scene = json!(s.svc.bus.state().active_scene());
    s.svc.load_scene(LoadSceneReq { path: None, scene: Some(scene) }).unwrap();
    assert_eq!(s.svc.clean_files(CleanFilesReq::default()).unwrap_err().body["error"], "noFile");
}

#[test]
fn a_newer_sequence_replaces_only_the_same_frames() {
    let s = Stage::new();
    s.roll(1.0);
    let render = |dir: &str, more: Value| {
        let mut r = json!({"out_dir": dir});
        r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        s.render(r).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(15));
    };
    render("old", json!({}));
    render("large", json!({"width": 32}));
    render("cel", json!({"passes": ["cel"]}));
    render("half", json!({"to": 1}));
    // All of them show the cut as it is.
    assert!(s.clean().is_empty());
    s.roll(2.0);
    render("new", json!({}));
    let found = s.clean();
    assert_eq!(
        found,
        [
            ("half".into(), "frames are missing, and the cut shows something else by now".into()),
            ("old".into(), "new has a newer sequence with the same frames".into())
        ]
    );
    // A timeline that names it keeps it.
    std::fs::write(s.dir.path().join("scenes/film.otio"), r#"{"target_url_base": "../out/old/"}"#).unwrap();
    assert_eq!(s.clean().len(), 1);
}

#[test]
fn the_trash_needs_a_code_twice_and_keeps_what_is_used_again() {
    let s = Stage::new();
    s.still(json!({"take": true})).unwrap();
    s.still(json!({"set": true, "out_path": "a.png"})).unwrap();
    s.svc.undo().unwrap();
    let list = s.svc.clean_files(CleanFilesReq::default()).unwrap();
    assert_eq!((list["unused"].as_array().unwrap().len(), &list["done"]), (2, &json!(false)));
    let before = s.files();
    let clean = |code: &Value| s.svc.clean_files(req(json!({"confirm": code})));
    assert_eq!(clean(&json!("x")).unwrap_err().status, 409);
    s.still(json!({"set": true, "out_path": "b.png"})).unwrap();
    assert_eq!(clean(&list["confirm"]).unwrap_err().status, 409, "there is one more by now");
    assert_eq!(s.files().len(), before.len() + 5);
    let code = s.svc.clean_files(CleanFilesReq::default()).unwrap()["confirm"].clone();
    let done = clean(&code).unwrap();
    assert_eq!((&done["done"], done["moved"].as_array().unwrap().len()), (&json!(true), 3));
    assert!(s.files().iter().all(|f| f.starts_with(".trash/1/")), "{:?}", s.files());
    // The take comes back with redo. A new photo does not get the name of the old one, and the old one is not deleted.
    s.svc.redo().unwrap();
    assert_eq!(s.still(json!({"take": true, "frame": 1})).unwrap()["path"], json!(s.out("takes/wide-2.png")));
    // The same name again goes to another number.
    s.still(json!({"set": true, "out_path": "a.png"})).unwrap();
    let code = s.svc.clean_files(CleanFilesReq::default()).unwrap()["confirm"].clone();
    clean(&code).unwrap();
    assert!(s.out(".trash/2/a.png.sample.json").is_file());
    std::fs::write(s.out(".trash/1/mine.txt"), "x").unwrap();
    let list = s.svc.empty_trash(EmptyTrashReq::default()).unwrap();
    assert_eq!((list["trash"].as_array().unwrap().len(), list["usedAgain"].as_array().unwrap().len(), &list["otherFiles"]), (3, 1, &json!(1)));
    assert_eq!(s.svc.empty_trash(req(json!({"confirm": "x"}))).unwrap_err().status, 409);
    s.svc.empty_trash(req(json!({"confirm": list["confirm"]}))).unwrap();
    let left = [".trash/1/mine.txt", ".trash/1/takes/wide-1.png", ".trash/1/takes/wide-1.png.sample.json", "takes/wide-2.png", "takes/wide-2.png.sample.json"];
    assert_eq!(s.files(), left);
}

#[cfg(unix)]
#[test]
fn links_are_never_followed_out_of_the_output_directory() {
    let s = Stage::new();
    s.still(json!({"set": true, "out_path": "a.png"})).unwrap();
    let away = s.dir.path().join("away");
    std::fs::create_dir(&away).unwrap();
    let code = s.svc.clean_files(CleanFilesReq::default()).unwrap()["confirm"].clone();
    std::os::unix::fs::symlink(&away, s.out(".trash")).unwrap();
    assert!(s.svc.clean_files(req(json!({"confirm": code}))).is_err());
    assert!(s.svc.empty_trash(EmptyTrashReq::default()).is_err());
    assert_eq!((s.files().len(), std::fs::read_dir(&away).unwrap().count()), (5, 0));
}
