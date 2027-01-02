//! Scores through `Service`, without a renderer.

#[path = "../../ragatta-runtime/tests/common/body.rs"]
mod body;

use ragatta_api::service::{LoadSceneReq, Service};
use ragatta_capture::{CaptureRequest, CaptureResult, Capturer, RuntimeError};
use ragatta_core::AppState;
use serde_json::{Value, json};
use std::path::Path;

struct NoFile;

impl Capturer for NoFile {
    fn capture(&self, _: AppState, r: CaptureRequest) -> Result<CaptureResult, RuntimeError> {
        Ok(CaptureResult { path: r.out_path, width: r.width, height: r.height, pass: r.pass, sha256: "fake".into() })
    }
    fn shutdown(&self) {}
}

fn service(dir: &Path) -> Service {
    let svc = Service::new(NoFile, dir.join("out"), dir.join("blobs")).unwrap();
    let camera = json!({"pos": [0, 1, 3], "target": [0, 1, 0], "focalLengthMm": 50});
    let cut = json!({"id": "c", "order": 1, "name": "c", "durationFrames": 9, "deterministicSeed": 0, "start": {"camera": camera}, "end": {"camera": camera}});
    svc.load_scene(LoadSceneReq { path: None, scene: Some(json!({"schemaVersion": 2, "id": "s", "name": "s", "cuts": [cut]})) }).unwrap();
    svc
}

fn import(svc: &Service, id: &str, path: &Path) -> Value {
    svc.import_asset(serde_json::from_value(json!({"path": path, "id": id})).unwrap()).unwrap()
}

fn add(svc: &Service, v: Value) {
    svc.add_placement(serde_json::from_value(v).unwrap()).unwrap();
}

fn update(svc: &Service, id: &str, v: Value) -> Result<Value, Value> {
    svc.update_placement(id.into(), serde_json::from_value(v).unwrap()).map_err(|e| e.body)
}

fn warnings(svc: &Service) -> Vec<String> {
    let still = svc.capture_still(serde_json::from_value(json!({"cut_id": "c", "width": 32, "height": 32})).unwrap()).unwrap();
    still["warnings"].as_array().unwrap().iter().map(|w| format!("{} {}", w["reason"].as_str().unwrap(), w["value"].as_str().unwrap())).collect()
}

#[test]
fn a_score_is_set_kept_saved_and_cleared() {
    let d = tempfile::tempdir().unwrap();
    let svc = service(d.path());
    import(&svc, "BODY", &body::body().write(&d.path().join("body.gltf")));
    add(&svc, json!({"id": "a", "asset_id": "BODY", "score": {"data": {"version": 1, "tracks": {"happy": [[0, 1]]}}}}));
    // An old document with a redundant path stays exactly as it is.
    let data = json!({"version": 1, "tracks": {"happy": [[0, 0], [30, 1]]}, "grip": {"path": "models//props/./mug.glb", "R": [0, 0, 0], "half": [0.1, 0.1, 0.1], "position": [0, 1, 0]}});
    let set = update(&svc, "a", json!({"score": {"data": data, "timeSec": 0.5, "seed": 3}})).unwrap();
    assert_eq!(set["placement"]["score"], json!({"data": data, "timeSec": 0.5, "seed": 3}));
    update(&svc, "a", json!({"visible": true})).unwrap();
    let saved = d.path().join("shot.json").display().to_string();
    svc.save_scene(serde_json::from_value(json!({"path": saved})).unwrap()).unwrap();
    let file = serde_json::to_value(ragatta_core::load_scene_file(saved.as_ref()).unwrap()).unwrap();
    assert_eq!(file["placements"]["a"]["score"]["data"], data);
    let error = update(&svc, "a", json!({"score": {"data": {"version": 3, "look": []}}})).unwrap_err().to_string();
    assert!(error.contains("score: look is not a list"), "{error}");
    let cleared = update(&svc, "a", json!({"score": null})).unwrap();
    assert!(cleared["placement"].get("score").is_none());
    svc.undo().unwrap();
    assert_eq!(svc.get_scene().unwrap()["scene"]["placements"]["a"]["score"]["seed"], 3);
}

#[test]
fn a_capture_names_what_a_score_asks_for_in_vain() {
    let d = tempfile::tempdir().unwrap();
    let svc = service(d.path());
    let avatar = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb");
    import(&svc, "WOMAN", &avatar);
    import(&svc, "BODY", &body::body().write(&d.path().join("body.gltf")));
    let talk: Value = serde_json::from_str(include_str!("../../ragatta-core/tests/fixtures/performance/talk.json")).unwrap();
    add(&svc, json!({"id": "w", "asset_id": "WOMAN", "score": {"data": talk["scores"][0]}}));
    assert_eq!(warnings(&svc), Vec::<String>::new(), "this avatar plays everything");
    let look = json!({"version": 3, "look": [{"frame": 0, "at": {"object": "lamp"}}], "tracks": {"Wink": [[0, 1]]},
        "grip": {"path": "a.glb", "half": [1, 1, 1], "L": [0, 0, 0], "position": [0, 1, 0]}});
    update(&svc, "w", json!({"score": {"data": look}})).unwrap();
    assert_eq!(
        warnings(&svc),
        [
            "scoreNotPlayed Wink: Wink",
            "scoreNotPlayed grip: score.prop names no placement, so the hands hold nothing",
            "scoreNotPlayed gaze target: no single placement is `lamp`"
        ]
    );
    add(&svc, json!({"id": "b", "name": "lamp", "asset_id": "BODY", "score": {"data": talk["scores"][0]}}));
    let found = warnings(&svc);
    assert!(!found.iter().any(|w| w.contains("lamp")) && found.contains(&"scoreNotPlayed right gestures: finger joints".into()), "{found:?}");
    // Targets that the renderer cannot use, although their names exist.
    let look = |at: Value| json!({"score": {"data": {"version": 3, "look": [{"frame": 0, "at": at}]}}});
    let only = |at: Value| {
        update(&svc, "w", look(at)).unwrap();
        warnings(&svc).into_iter().filter(|w| w.contains("gaze target") && !w.contains("joints")).collect::<Vec<_>>()
    };
    update(&svc, "b", json!({"score": null})).unwrap();
    assert_eq!(only(json!("prop")), ["scoreNotPlayed gaze target: `w` holds nothing"]);
    assert_eq!(only(json!({"prop": "b"})), ["scoreNotPlayed gaze target: `b` holds nothing"]);
    assert_eq!(only(json!({"eyes": "w"})), ["scoreNotPlayed gaze target: `w` cannot look at itself"]);
    add(&svc, json!({"id": "cup", "asset_id": "BODY"}));
    update(&svc, "b", json!({"sockets": [{"joint": "hand_r", "placementId": "cup"}]})).unwrap();
    assert!(only(json!({"prop": "b"})).is_empty() && only(json!({"object": "b"})).is_empty());
    // A hidden prop is still where the hand is, and the renderer finds it.
    update(&svc, "cup", json!({"visible": false})).unwrap();
    assert!(only(json!({"prop": "b"})).is_empty());
    // What only the model can refuse has its reason here, before anything is drawn.
    update(&svc, "b", json!({"visible": false})).unwrap();
    update(&svc, "w", json!({"score": {"data": {"tracks": {"AK_25_JawOpen": [[0, 1]], "JawOpen": [[0, 1]]}}}})).unwrap();
    assert!(warnings(&svc)[0].contains("another track plays the same channel"));
}

#[test]
fn a_face_clip_is_saved_and_a_capture_names_what_it_has_in_vain() {
    let d = tempfile::tempdir().unwrap();
    let svc = service(d.path());
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    import(&svc, "WOMAN", &root.join("tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb"));
    import(&svc, "MAN", &root.join("assets/test/CesiumMan.glb"));
    let clip = json!({"path": root.join("docs/spikes/talk-face.gltf"), "clip_id": "talk"});
    svc.import_canonical_clip(serde_json::from_value(clip).unwrap()).unwrap();
    let mut scene = svc.get_scene().unwrap()["scene"].clone();
    let face = json!({"clip": "canonical:clip/talk", "timeSec": 0.5});
    for (id, asset) in [("w", "WOMAN"), ("m", "MAN")] {
        scene["placements"][id] = json!({"id": id, "assetId": asset, "faceClip": face, "visible": id == "w"});
    }
    scene["canonicalClips"]["talk"]["faceTracks"]["Wink"] = scene["canonicalClips"]["talk"]["faceTracks"]["JawOpen"].clone();
    svc.load_scene(LoadSceneReq { path: None, scene: Some(scene) }).unwrap();
    assert_eq!(svc.get_scene().unwrap()["scene"]["placements"]["w"]["faceClip"], face);
    assert_eq!(warnings(&svc), ["faceNotPlayed Wink"]);
    update(&svc, "m", json!({"visible": true})).unwrap();
    assert_eq!(warnings(&svc).iter().filter(|w| w.starts_with("faceNotPlayed")).count(), 1 + 9, "this man has no face");
}

#[test]
fn only_the_scene_that_is_drawn_counts() {
    let d = tempfile::tempdir().unwrap();
    let svc = service(d.path());
    let file = body::body().write(&d.path().join("body.gltf"));
    let mut doc: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    doc["nodes"].as_array_mut().unwrap().push(json!({"name": "tail"}));
    let last = doc["nodes"].as_array().unwrap().len() - 1;
    doc["scenes"].as_array_mut().unwrap().push(json!({"nodes": [last]}));
    std::fs::write(&file, doc.to_string()).unwrap();
    let imported = import(&svc, "BODY", &file);
    assert!(imported["asset"]["modelSockets"].get("tail").is_none(), "that joint is in the second scene");
    // So is a tag there.
    let tag = doc["scenes"][0].as_object_mut().unwrap().remove("extras").unwrap();
    doc["scenes"][1]["extras"] = tag;
    std::fs::write(&file, doc.to_string()).unwrap();
    let untagged = import(&svc, "PLAIN", &file);
    assert!(untagged["asset"].get("modelSockets").is_none(), "{}", untagged["asset"]["modelSockets"]);
}

#[test]
fn a_face_clip_is_set_for_a_placement_and_for_a_cut() {
    let d = tempfile::tempdir().unwrap();
    let svc = service(d.path());
    import(&svc, "BODY", &body::body().write(&d.path().join("body.gltf")));
    let talk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spikes/talk-face.gltf");
    svc.import_canonical_clip(serde_json::from_value(json!({"path": talk, "clip_id": "talk"})).unwrap()).unwrap();
    let face = |t: f32| json!({"clip": "canonical:clip/talk", "timeSec": t});
    add(&svc, json!({"id": "a", "asset_id": "BODY", "face_clip": face(0.5)}));
    let own = || svc.get_scene().unwrap()["scene"]["placements"]["a"]["faceClip"].clone();
    assert_eq!(own(), face(0.5));
    update(&svc, "a", json!({"visible": true})).unwrap();
    assert_eq!(own(), face(0.5), "what is left out stays");
    update(&svc, "a", json!({"face_clip": null})).unwrap();
    assert!(own().is_null());
    svc.undo().unwrap();
    assert_eq!(own(), face(0.5));
    let error = update(&svc, "a", json!({"face_clip": {"clip": "canonical:clip/gone"}})).unwrap_err().to_string();
    assert!(error.contains("gone") && error.contains("faceTracks"), "{error}");

    let cut = |v: Value| svc.set_cut_override("c".into(), "a".into(), serde_json::from_value(v).unwrap()).map_err(|e| e.body);
    assert_eq!(cut(json!({"face_clip": face(1.0)})).unwrap()["override"], json!({"faceClip": face(1.0)}));
    assert_eq!(cut(json!({"visible": true})).unwrap()["override"]["faceClip"], face(1.0));
    let none = cut(json!({"face_clip": null})).unwrap();
    assert!(none["override"].as_object().unwrap().contains_key("faceClip") && none["override"]["faceClip"].is_null());
    assert!(cut(json!({"unset": ["face_clip"]})).unwrap()["override"].get("faceClip").is_none());
    assert!(cut(json!({"face_clip": face(0.0), "unset": ["face_clip"]})).is_err());
    assert!(cut(json!({"face_clip": {"clip": "canonical:clip/gone"}})).unwrap_err().to_string().contains("faceTracks"));
}
