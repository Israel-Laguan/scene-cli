//! Changing, ordering and photographing cuts through the service, with undo, and after a save and a reload.

use ragatta_api::service::*;
use ragatta_capture::{CaptureRequest, CaptureResult, Capturer, RuntimeError};
use ragatta_core::{AppState, Diff};
use serde_json::{Value, json};
use std::path::Path;

/// Writes a plain picture whose colour comes from the roll of the camera.
struct Painter;
impl Capturer for Painter {
    fn capture(&self, state: AppState, r: CaptureRequest) -> Result<CaptureResult, RuntimeError> {
        std::fs::create_dir_all(r.out_path.parent().unwrap())?;
        let light = state.active_camera.roll_deg.abs() as u8;
        image::RgbaImage::from_pixel(r.width, r.height, image::Rgba([light, 100, 200, 255]))
            .save(&r.out_path)
            .map_err(|e| RuntimeError::Encode(e.to_string()))?;
        let sha256 = ragatta_capture::blob::sha256_hex(&std::fs::read(&r.out_path)?);
        Ok(CaptureResult { path: r.out_path, width: r.width, height: r.height, pass: r.pass, sha256 })
    }
    fn shutdown(&self) {}
}

fn start(d: &Path) -> Service {
    let svc = Service::new(Painter, d.join("out"), d.join("blobs")).unwrap();
    for id in ["TEST-CESIUMMAN", "TEST-RIGGEDFIGURE"] {
        let asset = serde_json::from_value(json!({"id": id, "name": id, "sourceUri": "builtin:box"})).unwrap();
        svc.dispatch(Diff::ImportAsset { asset }).unwrap();
    }
    svc
}

fn service() -> (Service, tempfile::TempDir) {
    let d = tempfile::tempdir().unwrap();
    let svc = start(d.path());
    let scene: Value = serde_json::to_value(ragatta_core::three::parse(include_bytes!("../../../docs/schemas/storyboard.example.json")).unwrap()).unwrap();
    svc.load_scene(LoadSceneReq { path: None, scene: Some(scene) }).unwrap();
    (svc, d)
}

/// Every request comes as JSON, as over MCP.
fn req<T: serde::de::DeserializeOwned>(v: Value) -> T {
    serde_json::from_value(v).unwrap()
}

fn change(svc: &Service, cut: &str, changes: Value) -> Value {
    svc.change_cut(cut.into(), req(json!({"changes": changes}))).unwrap()
}

fn photo(svc: &Service, cut: &str, more: Value) -> ApiResult {
    let mut r = json!({"cut_id": cut, "take": true, "width": 32, "height": 18});
    r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    svc.capture_still(req(r))
}

fn order(svc: &Service) -> Vec<String> {
    svc.list_cuts().unwrap()["cuts"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_change_is_one_undo_step_and_a_stale_one_is_refused() {
    let (svc, _d) = service();
    let before = svc.bus.state();
    let seen = svc.inspect_cut("wide").unwrap();
    let changes = json!({"name": "Hall", "both": {"camera": {"verticalFovDeg": 40}, "placements": {"actor": {"visible": false}}}});
    let r = svc.change_cut("wide".into(), req(json!({"changes": changes, "expect": seen["fingerprint"]}))).unwrap();
    assert!((r["verticalFovDeg"]["end"].as_f64().unwrap() - 40.0).abs() < 1e-4);
    assert_ne!(r["fingerprint"], seen["fingerprint"]);
    let stale = svc.change_cut("Hall".into(), req(json!({"changes": {"zoom": "angle"}, "expect": seen["fingerprint"]}))).unwrap_err();
    assert_eq!((stale.status, stale.body["error"].as_str()), (409, Some("cutChanged")));
    // Notes are about the cut and not in it.
    let noted = svc.note_cut("wide".into(), req(json!({"add": "look", "frame": 2}))).unwrap();
    assert_eq!(noted["ticks"][0], json!({"line": 1, "done": false, "text": "look", "frame": 2}));
    assert_eq!(svc.inspect_cut("wide").unwrap()["fingerprint"], r["fingerprint"]);
    svc.undo().unwrap();
    svc.undo().unwrap();
    assert_eq!(svc.bus.state(), before);
    // Nothing changes, so redo stays.
    change(&svc, "wide", json!({"name": before.active_scene().unwrap().cuts[0].name}));
    assert_eq!(svc.redo().unwrap()["changed"], true);
}

#[test]
fn the_order_is_saved_and_a_clone_can_stand_behind_its_original() {
    let (svc, d) = service();
    assert_eq!(order(&svc), ["wide", "close"]);
    change(&svc, "wide", json!({"labels": ["day"], "notes": "mine"}));
    let clone = svc.clone_cut("wide".into(), req(json!({"behind": true}))).unwrap();
    assert_eq!((clone["cutId"].as_str(), order(&svc)), (Some("wide_1"), vec!["wide".into(), "wide_1".into(), "close".into()]));
    let copy = svc.inspect_cut("wide_1").unwrap();
    assert_eq!((&copy["cut"]["labels"], &copy["cut"]["notes"]), (&json!(["day"]), &Value::Null));
    svc.undo().unwrap();
    assert_eq!(order(&svc), ["wide", "close"], "one step");
    svc.redo().unwrap();
    let moved = svc.move_cut("close".into(), req(json!({"to": 1}))).unwrap();
    let starts: Vec<_> = moved["cuts"].as_array().unwrap().iter().map(|c| (c["id"].clone(), c["startsAtFrame"].clone())).collect();
    let frames = |i: usize| moved["cuts"][i]["durationFrames"].as_u64().unwrap();
    assert_eq!(starts, [(json!("close"), json!(0)), (json!("wide"), json!(frames(0))), (json!("wide_1"), json!(frames(0) + frames(1)))]);
    for wrong in [json!({"to": 0}), json!({"to": 4}), json!({"by": -1}), json!({}), json!({"to": 1, "by": 1})] {
        assert_eq!(svc.move_cut("close".into(), req(wrong.clone())).unwrap_err().status, 400, "{wrong}");
    }
    svc.move_cut("close".into(), req(json!({"by": 1}))).unwrap();
    assert_eq!(order(&svc), ["wide", "close", "wide_1"]);

    // The first frames count cuts that the search leaves out.
    let found = svc.find_cuts(req(json!({"label": "day", "text": "WIDE_1"}))).unwrap();
    assert_eq!((found["cuts"].as_array().unwrap().len(), &found["cuts"][0]["startsAtFrame"]), (1, &json!(frames(0) + frames(1))));

    let file = d.path().join("s.json");
    svc.save_scene(req(json!({"path": file}))).unwrap();
    let again = start(d.path());
    again.load_scene(req(json!({"path": file}))).unwrap();
    assert_eq!(order(&again), ["wide", "close", "wide_1"]);
    assert_eq!(again.bus.state().active_scene(), svc.bus.state().active_scene());

    // All scene files of a folder, without opening one.
    std::fs::write(d.path().join("broken.json"), "{").unwrap();
    std::fs::write(d.path().join("library.json"), "[]").unwrap();
    std::fs::create_dir(d.path().join("node_modules")).unwrap();
    std::fs::copy(&file, d.path().join("node_modules/s.json")).unwrap();
    let found = svc.search_scenes(req(json!({"dir": d.path(), "text": "close"}))).unwrap();
    assert_eq!((&found["scenes"][0]["cuts"][0]["id"], &found["scenes"][0]["cuts"][0]["place"], &found["scenesRead"]), (&json!("close"), &json!(2), &json!(1)));
    assert!(found["problems"][0]["file"].as_str().unwrap().ends_with("broken.json"), "{found}");
}

#[test]
fn labels_and_notes_change_one_thing() {
    let (svc, _d) = service();
    let label = |v: Value| svc.label_cut("wide".into(), req(v));
    assert_eq!(label(json!({"add": ["a", "b"]})).unwrap()["labels"], json!(["a", "b"]));
    assert_eq!(label(json!({"remove": ["a"], "add": ["c"]})).unwrap()["labels"], json!(["b", "c"]));
    for wrong in [json!({}), json!({"add": ["b"]}), json!({"remove": ["x"]}), json!({"add": ["a b"]}), json!({"remove": ["b"], "add": ["é"]})] {
        assert!(label(wrong.clone()).is_err(), "{wrong}");
    }
    assert_eq!(svc.inspect_cut("wide").unwrap()["cut"]["labels"], json!(["b", "c"]), "all or nothing");
    let note = |v: Value| svc.note_cut("wide".into(), req(v));
    note(json!({"add": "one"})).unwrap();
    assert_eq!(note(json!({"add": "two @1"})).unwrap()["notes"], "[ ] one\n[ ] two @1");
    assert_eq!(note(json!({"tick": 1})).unwrap()["notes"], "[x] one\n[ ] two @1");
    assert_eq!(note(json!({"remove": 1})).unwrap()["notes"], "[ ] two @1");
    for wrong in [json!({}), json!({"frame": 1}), json!({"add": "x", "tick": 1}), json!({"add": "x", "frame": 9999}), json!({"tick": 5})] {
        assert!(note(wrong.clone()).is_err(), "{wrong}");
    }
}

#[test]
fn settings_spread_only_with_the_code_of_the_list() {
    let (svc, _d) = service();
    change(&svc, "wide", json!({"both": {"camera": {"rollDeg": 9}}}));
    let ask = |more: Value| {
        let mut r = json!({"settings": {"camera": ["rollDeg"]}});
        r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        svc.spread_cut("wide".into(), req(r))
    };
    let before = svc.bus.state();
    let list = ask(json!({})).unwrap();
    assert_eq!((&list["done"], &list["cutIds"], list["changes"].as_array().unwrap().len()), (&json!(false), &json!(["close"]), 2));
    assert_eq!(svc.bus.state(), before);
    // Something else changed in between.
    change(&svc, "close", json!({"end": {"camera": {"rollDeg": 1}}}));
    assert_eq!(ask(json!({"confirm": list["confirm"]})).unwrap_err().status, 409);
    let list = ask(json!({"to": ["close"]})).unwrap();
    assert_eq!(ask(json!({"to": ["close"], "confirm": list["confirm"]})).unwrap()["done"], true);
    assert_eq!(svc.inspect_cut("close").unwrap()["cut"]["end"]["camera"]["rollDeg"], 9.0);
    svc.undo().unwrap();
    assert_eq!(svc.inspect_cut("close").unwrap()["cut"]["end"]["camera"]["rollDeg"], 1.0);
    assert!(ask(json!({"to": ["wide"]})).is_err() && ask(json!({"to": ["nobody"]})).is_err());
}

/// The whole life of a take: photo, change, reload from the file, back to it, and undo.
#[test]
fn takes_survive_a_save_and_bring_the_cut_back() {
    let (svc, d) = service();
    let first = photo(&svc, "wide", json!({})).unwrap();
    assert_eq!(first["take"], 1);
    assert!(first["path"].as_str().unwrap().ends_with("takes/wide-1.png"), "{first}");
    // The same picture goes to the same take, at another frame too.
    assert_eq!(photo(&svc, "wide", json!({"anchor": "end", "out_path": "mine.png"})).unwrap()["take"], 1);
    assert_eq!(photo(&svc, "wide", json!({"out_path": "mine.png"})).unwrap_err().status, 409, "never replaced");
    assert_eq!(photo(&svc, "wide", json!({"overlay": true})).unwrap_err().status, 400);
    change(&svc, "wide", json!({"both": {"camera": {"rollDeg": 50}}}));
    assert_eq!(svc.inspect_cut("wide").unwrap()["savedAs"], Value::Null);
    assert_eq!(photo(&svc, "wide", json!({})).unwrap()["take"], 2);
    svc.mark_take("wide".into(), req(json!({"take": 1, "chosen": true}))).unwrap();
    let file = d.path().join("s.json");
    svc.save_scene(req(json!({"path": file}))).unwrap();

    let svc = start(d.path());
    svc.load_scene(req(json!({"path": file}))).unwrap();
    let state = svc.bus.state();
    let seen = svc.inspect_cut("wide").unwrap();
    assert_eq!((&seen["savedAs"], seen["takes"].as_array().unwrap().len(), &seen["takes"][0]["chosen"]), (&json!(2), 2, &json!(true)));
    // The scene moves on.
    let id = state.active_scene_id.clone().unwrap();
    let there = state.active_scene().unwrap().placements["actor"].transform.clone();
    let transform = ragatta_core::Transform3D { pos: [there.pos[0] + 5.0, there.pos[1], there.pos[2]], ..there.clone() };
    svc.dispatch(Diff::UpdateTransform { scene_id: id, placement_id: "actor".into(), transform }).unwrap();
    let back = svc.load_take("wide".into(), req(json!({"keep": true}))).unwrap();
    assert_eq!(
        (&back["loaded"]["take"], &back["loaded"]["keptAs"], &back["loaded"]["problems"], &back["savedAs"]),
        (&json!(1), &json!(3), &json!([]), &json!(1))
    );
    assert_eq!(back["cut"]["start"]["camera"]["rollDeg"], 0.0);
    let shown = ragatta_core::state_at(&svc.bus.state(), "wide", 0).unwrap();
    assert_eq!(shown.active_scene().unwrap().placements["actor"].transform, there);
    svc.undo().unwrap();
    let undone = svc.inspect_cut("wide").unwrap();
    assert_eq!((undone["cut"]["start"]["camera"]["rollDeg"].as_f64(), undone["takes"].as_array().unwrap().len()), (Some(50.0), 2));
    // Number 3 was given out, also after undo.
    assert_eq!(photo(&svc, "wide", json!({})).unwrap()["take"], 4);
    let removed = svc.remove_cut("wide".into()).unwrap();
    assert_eq!((&removed["takes"], removed["photosKept"].as_array().unwrap().len()), (&json!(3), 4));
    assert!(d.path().join("out/mine.png").is_file());
}

#[test]
fn going_back_without_keep_says_what_undo_brings_back() {
    let (svc, _d) = service();
    assert_eq!(svc.load_take("wide".into(), req(json!({}))).unwrap_err().body["error"], "unknownTake");
    photo(&svc, "wide", json!({})).unwrap();
    change(&svc, "wide", json!({"start": {"placements": {"actor": {"transform": {"pos": [3, 0, 0]}, "visible": true}}}, "both": {"camera": {"rollDeg": 5}}}));
    assert_eq!(svc.load_take("wide".into(), req(json!({"take": 7}))).unwrap_err().status, 404);
    let bare = svc.load_take("wide".into(), req(json!({"from_scene": true}))).unwrap();
    assert_eq!((&bare["cut"]["start"]["placements"]["actor"], &bare["cut"]["start"]["camera"]["rollDeg"]), (&json!({"visible": true}), &json!(5.0)));
    assert!(bare["loaded"]["replaced"].as_str().unwrap().contains("Undo"));
    let back = svc.load_take("wide".into(), req(json!({"take": 1}))).unwrap();
    assert_eq!((&back["savedAs"], &back["loaded"]["keptAs"]), (&json!(1), &Value::Null));
}

#[test]
fn two_takes_side_by_side_and_a_sheet_of_the_film() {
    let (svc, d) = service();
    photo(&svc, "wide", json!({"frame": 1})).unwrap();
    change(&svc, "wide", json!({"both": {"camera": {"rollDeg": 80}}}));
    photo(&svc, "wide", json!({})).unwrap();
    photo(&svc, "wide", json!({"frame": 1})).unwrap();
    svc.mark_take("wide".into(), req(json!({"take": 1, "chosen": true}))).unwrap();
    let r = svc.compare_takes("wide".into(), req(json!({"out_path": "both.png"}))).unwrap();
    assert_eq!((&r["a"]["take"], &r["b"]["take"], &r["sameFrame"], &r["b"]["frame"]), (&json!(1), &json!(2), &json!(true), &json!(1)));
    assert_eq!(r["differences"].as_array().unwrap().len(), 1, "{r}");
    let both = image::open(d.path().join("out/both.png")).unwrap().to_rgba8();
    assert_eq!((both.dimensions(), both.get_pixel(0, 0).0[0], both.get_pixel(45, 0).0[0]), ((72, 18), 0, 80));
    assert_eq!(svc.compare_takes("wide".into(), req(json!({"out_path": "both.png"}))).unwrap_err().status, 409);
    assert!(svc.compare_takes("wide".into(), req(json!({"a": 2, "b": 2}))).is_err());

    let sheet = svc.export_contact_sheet(req(json!({"from_takes": true}))).unwrap();
    let tiles: Vec<_> = sheet["tiles"].as_array().unwrap().iter().map(|t| (t["cutId"].clone(), t["take"].clone())).collect();
    assert_eq!(tiles, [(json!("wide"), json!(1)), (json!("close"), Value::Null)]);
    let html = std::fs::read_to_string(d.path().join("out/take-sheet/contact-sheet.html")).unwrap();
    assert!(html.contains("src=\"../takes/wide-1.png\"") && html.contains("chosen take 1"), "{html}");
    svc.mark_take("wide".into(), req(json!({"take": 1, "chosen": false, "hidden": true}))).unwrap();
    assert_eq!(svc.export_contact_sheet(req(json!({"from_takes": true}))).unwrap()["tiles"][0]["take"], 2);
    // Hidden counts more than chosen.
    svc.mark_take("wide".into(), req(json!({"take": 1, "chosen": true}))).unwrap();
    assert_eq!(svc.export_contact_sheet(req(json!({"from_takes": true}))).unwrap()["tiles"][0]["take"], 2);
    // A sheet never lands on a photo.
    let shot = photo(&svc, "close", json!({"out_path": "sheets/contact-sheet.png"})).unwrap();
    assert_eq!(svc.export_contact_sheet(req(json!({"from_takes": true, "out_dir": "sheets"}))).unwrap_err().status, 409);
    let bytes = std::fs::read(d.path().join("out/sheets/contact-sheet.png")).unwrap();
    assert_eq!(shot["sha256"], ragatta_capture::blob::sha256_hex(&bytes));
}

/// Another call can record its frames while this one renders. Both stay.
#[test]
fn ranges_that_render_at_the_same_time_share_a_record() {
    type File = Option<(std::path::PathBuf, Vec<u8>)>;
    /// Writes this file while it takes a picture, as the other call would.
    #[derive(Clone, Default)]
    struct Meanwhile(std::sync::Arc<std::sync::Mutex<File>>);
    impl Capturer for Meanwhile {
        fn capture(&self, state: AppState, r: CaptureRequest) -> Result<CaptureResult, RuntimeError> {
            if let Some((path, bytes)) = self.0.lock().unwrap().take() {
                std::fs::write(path, bytes)?;
            }
            Painter.capture(state, r)
        }
        fn shutdown(&self) {}
    }
    let (d, other) = (tempfile::tempdir().unwrap(), Meanwhile::default());
    let svc = Service::new(other.clone(), d.path().join("out"), d.path().join("blobs")).unwrap();
    let scene: Value = serde_json::to_value(ragatta_core::three::parse(include_bytes!("../../../docs/schemas/storyboard.example.json")).unwrap()).unwrap();
    svc.load_scene(LoadSceneReq { path: None, scene: Some(scene) }).unwrap();
    let render = |from: u32| {
        let r = json!({"cut_id": "wide", "from": from, "to": from + 11, "passes": ["pbr"], "width": 16, "height": 16, "record": true});
        svc.render_sequence(req(r)).unwrap()["records"][0]["missingFrames"].clone()
    };
    assert_eq!(render(12), 12);
    let path = d.path().join("out/sequence-wide/wide-pbr.sequence.json");
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    *other.0.lock().unwrap() = Some((path, bytes));
    assert_eq!(render(0), 0);
}

#[test]
fn a_check_names_photos_and_models_that_are_other_ones() {
    let (svc, d) = service();
    let model = d.path().join("m.bin");
    std::fs::write(&model, "one").unwrap();
    let asset = json!({"id": "TEST-CESIUMMAN", "name": "m", "sourceUri": model});
    svc.dispatch(Diff::ImportAsset { asset: req(asset) }).unwrap();
    photo(&svc, "wide", json!({})).unwrap();
    let changed = || svc.inspect_take("wide".into(), req(json!({"check_files": true}))).unwrap()["files"]["changed"].clone();
    assert_eq!(changed(), json!([]));
    std::fs::write(&model, "two").unwrap();
    assert!(changed()[0].as_str().unwrap().contains("asset `TEST-CESIUMMAN`"));
    std::fs::write(&model, "one").unwrap();
    std::fs::write(d.path().join("out/takes/wide-1.png"), "x").unwrap();
    assert_eq!(changed(), json!(["the photo takes/wide-1.png is another picture now"]));
    std::fs::remove_file(d.path().join("out/takes/wide-1.png")).unwrap();
    assert_eq!(changed(), json!(["the photo takes/wide-1.png is gone"]));
}

/// A path in a scene file can say anything.
#[test]
fn a_photo_outside_of_the_output_directory_is_never_read() {
    let (svc, d) = service();
    photo(&svc, "wide", json!({})).unwrap();
    image::RgbaImage::new(4, 4).save(d.path().join("secret.png")).unwrap();
    let mut scene = json!(svc.bus.state().active_scene().unwrap());
    for path in ["../secret.png".to_owned(), d.path().join("secret.png").display().to_string()] {
        scene["takes"]["wide"]["takes"]["1"]["photos"][0]["path"] = json!(path);
        svc.load_scene(LoadSceneReq { path: None, scene: Some(scene.clone()) }).unwrap();
        assert_eq!(svc.export_contact_sheet(req(json!({"from_takes": true}))).unwrap()["tiles"][0]["photo"], Value::Null, "{path}");
    }
}

/// A clip of the timeline has frames only while they show the cut as it is.
#[test]
fn a_timeline_points_only_to_whole_sequences_of_the_cut_as_it_is_now() {
    let (svc, d) = service();
    change(&svc, "wide", json!({"durationFrames": 4, "notes": "[ ] hand @2"}));
    let export = || {
        let r = svc.export_otio(req(json!({"pass": "pbr"}))).unwrap();
        let file: Value = serde_json::from_slice(&std::fs::read(r["path"].as_str().unwrap()).unwrap()).unwrap();
        let why = r["withoutFrames"].as_array().unwrap().iter().find(|w| w["cutId"] == "wide").map(|w| w["reason"].as_str().unwrap().to_owned());
        (file["tracks"]["children"][0]["children"][0].clone(), why)
    };
    let render = |more: Value| {
        let mut r = json!({"cut_id": "wide", "passes": ["pbr"], "width": 16, "height": 16, "record": true});
        r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        svc.render_sequence(req(r)).unwrap()
    };
    assert!(export().1.unwrap().contains("no recorded sequence"));
    render(json!({"record": false}));
    assert!(export().1.unwrap().contains("no recorded sequence"), "nothing new is written without record");
    assert_eq!(render(json!({"from": 0, "to": 1}))["records"][0]["missingFrames"], 2);
    assert!(export().1.unwrap().contains("missing"));
    assert_eq!(render(json!({"from": 2}))["records"][0]["missingFrames"], 0);
    let (clip, why) = export();
    assert_eq!(why, None);
    let shot = &clip["media_references"]["DEFAULT_MEDIA"];
    assert_eq!(
        (&shot["target_url_base"], &shot["name_prefix"], &shot["name_suffix"], &shot["rate"]),
        (&json!("sequence-wide/"), &json!("wide-"), &json!("-pbr.png"), &json!(24.0))
    );
    for frame in 0..4 {
        assert!(d.path().join(format!("out/sequence-wide/wide-{frame:05}-pbr.png")).is_file());
    }
    assert_eq!(clip["markers"][0]["name"], "hand");
    // A picture that is another one, and back.
    let frame = d.path().join("out/sequence-wide/wide-00001-pbr.png");
    let bytes = std::fs::read(&frame).unwrap();
    std::fs::write(&frame, "x").unwrap();
    assert!(export().1.unwrap().contains("pictures"));
    std::fs::write(&frame, bytes).unwrap();
    // Notes change no picture, and the camera does. A new sequence starts from nothing.
    svc.note_cut("wide".into(), req(json!({"tick": 1}))).unwrap();
    assert_eq!(export().1, None);
    change(&svc, "wide", json!({"end": {"camera": {"rollDeg": 3}}}));
    assert!(export().1.unwrap().contains("changed since"));
    assert_eq!(render(json!({"from": 0, "to": 0}))["records"][0]["missingFrames"], 3);
    assert!(svc.export_otio(req(json!({"out_path": "x.txt"}))).is_err() && svc.export_otio(req(json!({"out_path": "../x.otio"}))).is_err());
    svc.export_otio(req(json!({"out_path": "cut/x.otio"}))).unwrap();
    assert_eq!(svc.export_otio(req(json!({"out_path": "cut/x.otio"}))).unwrap_err().status, 409);
}

#[test]
fn an_object_clip_plays_in_a_cut_until_it_is_removed() {
    let (svc, _d) = service();
    let clip = json!({"durationSec": 2, "pos": {"keys": [{"atSec": 0, "value": [0, 0, 0]}, {"atSec": 2, "value": [4, 0, 0]}]}});
    svc.upsert_object_clip("slide".into(), req(json!({"clip": clip}))).unwrap();
    let beat = json!({"kind": "object_clip", "id": "k", "startFrame": 0, "endFrame": 99, "placementId": "actor", "clipId": "slide", "startSec": 1});
    assert!(!svc.upsert_beat("wide".into(), beat).unwrap()["warnings"].to_string().contains("objectClipMissing"));
    let x = || ragatta_core::state_at(&svc.bus.state(), "wide", 0).unwrap().active_scene().unwrap().placements["actor"].transform.pos[0];
    assert_eq!(x(), 2.0);
    assert_eq!(svc.remove_object_clip("slide".into()).unwrap()["playedBy"], json!([{"cutId": "wide", "beatId": "k"}]));
    assert!(svc.inspect_cut("wide").unwrap()["warnings"].to_string().contains("objectClipMissing"));
    svc.undo().unwrap();
    assert_eq!(x(), 2.0);
}

#[test]
fn an_override_sets_and_unsets_looks_at_one_anchor() {
    let (svc, _d) = service();
    let set = |v: Value| svc.set_cut_override("wide".into(), "actor".into(), req(v));
    let r = set(json!({"material_overrides": {"color": "#ff0000"}, "pose_variation": {"seed": 1, "maxDeg": 2, "joints": ["head"]}, "score": null})).unwrap();
    assert_eq!((&r["override"]["materialOverrides"]["color"], &r["override"]["poseVariation"]["seed"]), (&json!("#ff0000"), &json!(1)));
    assert!(r["override"].as_object().unwrap().contains_key("score"));
    let r = set(json!({"unset": ["material_overrides", "score", "pose_variation"]})).unwrap();
    assert!(r["override"].get("materialOverrides").is_none() && r["override"].get("score").is_none(), "{r}");
    assert!(set(json!({"material_overrides": {}, "clear": true})).is_ok(), "clear ignores the other fields");
    assert!(set(json!({"material_overrides": {}})).is_err() && set(json!({"assembly_choices": {"hat": "red"}})).is_err());
    let copy = svc.clone_placement(req(json!({"id": "actor", "with_cuts": true, "offset": [0, 0, 1]}))).unwrap();
    assert_eq!(copy, json!({"placementId": "actor_1", "notCopied": []}));
}

#[test]
fn a_pose_beat_says_why_it_cannot_show_and_a_take_drops_contacts_with_what_is_gone() {
    let (svc, _d) = service();
    let beat = |more: Value| {
        let mut b = json!({"kind": "pose", "id": "p", "startFrame": 0, "endFrame": 3, "placementId": "actor", "poseOrAnim": "canonical:pose/stand"});
        b.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        svc.upsert_beat("wide".into(), b).unwrap()["warnings"].to_string()
    };
    assert!(beat(json!({"placementId": "nobody"})).contains("posePlacementMissing"));
    assert!(beat(json!({})).contains("poseMissing"));
    let pose = serde_json::from_value(json!({"id": "stand"})).unwrap();
    svc.dispatch(Diff::UpsertCanonicalPose { pose }).unwrap();
    assert!(!beat(json!({})).contains("pose"), "a switch needs nothing else");
    assert!(beat(json!({"fadeFrames": 2})).contains("poseCannotFade"), "the actor has no shared pose to fade from");
    let copy = |svc: &Service| svc.clone_cut("wide".into(), req(json!({}))).unwrap()["warnings"].to_string();
    assert!(copy(&svc).contains("poseCannotFade"));
    beat(json!({}));
    assert!(!copy(&svc).contains("pose"), "a copy is judged like its original");

    let asset = serde_json::from_value(json!({"id": "RAIL", "name": "rail", "sourceUri": "builtin:box", "legacyMap": {"top": "top"}})).unwrap();
    svc.dispatch(Diff::ImportAsset { asset }).unwrap();
    svc.add_placement(req(json!({"id": "rail", "asset_id": "RAIL"}))).unwrap();
    beat(json!({"contacts": [{"limb": "leftHand", "target": "rail:top"}, {"limb": "leftFoot", "target": [0, 0, 1]}]}));
    assert!(svc.remove_placement("rail".into()).is_err(), "the beat still needs it");
    photo(&svc, "wide", json!({})).unwrap();
    beat(json!({}));
    svc.remove_placement("rail".into()).unwrap();
    let back = svc.load_take("wide".into(), req(json!({"take": 1}))).unwrap().to_string();
    assert!(back.contains("contacts of a beat"), "{back}");
    let beats = svc.list_beats("wide").unwrap()["beats"].clone();
    assert_eq!(beats[beats.as_array().unwrap().len() - 1]["contacts"].as_array().unwrap().len(), 1, "the foot still has its place");
}
