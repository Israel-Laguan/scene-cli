//! A walk from one file and a talking face from another, on an avatar that has neither. The names of the face shapes differ too.

#[path = "common/world.rs"]
mod world;

use ragatta_capture::canonical::import_canonical_clip;
use ragatta_core::{AppState, CanonicalClip, RenderPassMode, state_at};
use ragatta_runtime::{CaptureEngine, CaptureRequest, RuntimeError};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use world::{ROOT, Stage, asset, avatar, state};

const JAW: &str = "AK_25_JawOpen";
const FPS: f32 = 30.;

fn shared(file: &str, id: &str) -> CanonicalClip {
    import_canonical_clip(&Path::new(ROOT).join(file), id, None, None, true, &BTreeMap::new()).unwrap()
}

fn talk() -> CanonicalClip {
    shared("docs/spikes/talk-face.gltf", "talk")
}

/// The avatar in a cut of three seconds. `placement` and `pose` add to the walk.
fn scene(placement: Value, pose: Value) -> AppState {
    let mut actor = json!({"id": "a", "assetId": "F", "poseOrAnim": "walks"});
    actor.as_object_mut().unwrap().extend(placement.as_object().unwrap().clone());
    let mut walks = json!({"id": "walks", "label": "", "sourceClip": "canonical:clip/walk"});
    walks.as_object_mut().unwrap().extend(pose.as_object().unwrap().clone());
    let camera = json!({"camera": {"pos": [0.5, 1.5, 1.6], "target": [0, 1.35, 0], "focalLengthMm": 35}});
    let scene = json!({"canonicalClips": {"walk": shared("assets/test/CesiumMan.glb", "walk"), "talk": talk()},
        "poseOverrides": {"F": {"walks": walks}}, "placements": {"a": actor},
        "lights": {"key": {"id": "key", "kind": "directional", "colorHex": "#ffffff", "intensity": 2, "pos": [1, 2, 4]}},
        "cuts": [{"id": "c", "name": "c", "order": 1, "durationFrames": 90, "deterministicSeed": 1, "start": camera, "end": camera}]});
    state([asset("F", &avatar())], scene)
}

fn talking() -> Value {
    json!({"faceClip": {"clip": "canonical:clip/talk"}})
}

#[test]
fn the_face_plays_from_one_file_and_the_body_from_another() {
    let (both, walk, clip) = (scene(talking(), json!({})), scene(json!({}), json!({})), talk());
    let mut stage = Stage::new();
    let mut at = |s: &AppState, frame: u32| {
        stage.show(&state_at(s, "c", frame).unwrap());
        let joints = ["Bip01 L Thigh", "Bip01 R UpperArm", "Bip01 Head"].map(|n| {
            let e = stage.node("a", n);
            stage.matrix(e)
        });
        (joints, stage.weights("a"))
    };
    // 55 is after the face has started again, and before the walk has. 25 comes after it, so nothing may stay from there.
    let mut jaws = vec![];
    for frame in [0, 6, 55, 25] {
        let ((joints, weights), (alone, rest)) = (at(&both, frame), at(&walk, frame));
        assert_eq!(joints, alone, "the body does not depend on the face");
        assert!(rest.values().all(|w| *w == 0.));
        let wanted = clip.sample_face(frame as f32 / FPS);
        for (shape, track) in [
            (JAW, "JawOpen"),
            ("AA_VI_01_PP", "PP"),
            ("AK_03_BrowInnerUp", "BrowInnerUp"),
            ("AK_44_MouthSmileLeft", "MouthSmileLeft"),
            ("AK_10_EyeBlinkRight", "EyeBlinkRight"),
        ] {
            assert_eq!(weights[shape], wanted[track], "{shape} at {frame}");
        }
        assert_eq!(weights.values().filter(|w| **w != 0.).count(), wanted.values().filter(|w| **w != 0.).count());
        jaws.push(weights[JAW]);
    }
    assert!(jaws[1] > 0.5 && jaws[0] == 0., "{jaws:?}");
    assert_ne!(at(&both, 0).0, at(&both, 6).0);
}

#[test]
fn keys_then_weights_then_the_score_come_on_top() {
    // 0.2 s into the face, where the jaw is open and the walk has a key.
    let mut stage = Stage::new();
    let mut jaw = |own: Value, pose: Value| {
        let mut placement = talking();
        placement.as_object_mut().unwrap().extend(own.as_object().unwrap().clone());
        stage.show(&state_at(&scene(placement, pose), "c", 6).unwrap());
        stage.weights("a")
    };
    let clip = talk().sample_face(0.2)["JawOpen"];
    let half = json!({"keys": [{"atSec": 0.1, "blendOutSec": 0.2, "face": {JAW: 1.0}}]});
    let keyed = jaw(json!({}), half.clone())[JAW];
    assert!((keyed - (clip + 1.) / 2.).abs() < 1e-3, "a key fades from the face clip: {keyed}");
    let weights = json!({"morphWeights": {JAW: 0.1}});
    assert_eq!(jaw(weights.clone(), half.clone())[JAW], 0.1);
    let mut all = weights;
    all["score"] = json!({"data": {"version": 3, "tracks": {"JawOpen": [[0, 0.3]], "happy": [[0, 1]]}}});
    let scored = jaw(all, half);
    assert_eq!(scored[JAW], 0.3);
    // An expression adds to what the clip gives.
    assert!(scored["AK_44_MouthSmileLeft"] > 0.72, "{scored:?}");
}

#[test]
fn a_cut_stops_the_face_and_starts_it_again() {
    let mut s = scene(talking(), json!({}));
    let cut = &mut s.scenes.values_mut().next().unwrap().cuts[0];
    for (anchor, face) in [(&mut cut.start, json!({"faceClip": null})), (&mut cut.end, json!({"faceClip": {"clip": "canonical:clip/talk", "timeSec": -1.8}}))] {
        anchor.placements.insert("a".into(), serde_json::from_value(face).unwrap());
    }
    let mut stage = Stage::new();
    let mut jaw = |frame: u32| {
        stage.show(&state_at(&s, "c", frame).unwrap());
        stage.weights("a")[JAW]
    };
    // 60 frames are 2 s, so the line is at 0.2 s there.
    let wanted = talk().sample_face(0.2)["JawOpen"];
    assert!(wanted > 0.5 && (jaw(60) - wanted).abs() < 1e-3);
    assert_eq!(jaw(6), 0.);
}

/// Two models in one file. The one that is not selected has the shape that the selected one lacks, or the exact name of its channel.
#[test]
fn a_hidden_model_of_the_same_file_does_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let mesh = |shape: &str| json!({"primitives": [{"attributes": {"POSITION": 0}, "targets": [{"POSITION": 0}]}], "extras": {"targetNames": [shape]}});
    let doc = json!({"asset": {"version": "2.0"}, "scenes": [{"nodes": [0, 1, 2]}],
        "nodes": [{"name": "exact", "mesh": 0}, {"name": "small", "mesh": 1}, {"name": "other", "mesh": 2}],
        "meshes": [mesh("JawOpen"), mesh("jawOpen"), mesh("Tail")],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [0, 0, 0]}],
        "bufferViews": [{"buffer": 0, "byteLength": 36}],
        "buffers": [{"uri": format!("data:application/octet-stream;base64,{}", "A".repeat(48)), "byteLength": 36}]});
    let file = dir.path().join("models.gltf");
    std::fs::write(&file, doc.to_string()).unwrap();
    let select = |node: &str| {
        let mut model = asset("M", &file);
        model.source_node = Some(node.into());
        let camera = json!({"camera": {"pos": [0, 1, 3], "target": [0, 1, 0], "focalLengthMm": 35}});
        let mut actor = talking();
        actor.as_object_mut().unwrap().extend(json!({"id": "a", "assetId": "M"}).as_object().unwrap().clone());
        let cut = json!({"id": "c", "name": "c", "order": 1, "durationFrames": 90, "deterministicSeed": 1, "start": camera, "end": camera});
        state([model], json!({"canonicalClips": {"talk": talk()}, "placements": {"a": actor}, "cuts": [cut]}))
    };
    let problems = |s: &AppState| {
        let scene = s.active_scene().unwrap();
        ragatta_capture::acting::face_problems(&scene.placements["a"], scene, &s.library["M"])
    };
    let small = select("small");
    let mut stage = Stage::new();
    stage.show(&state_at(&small, "c", 6).unwrap());
    assert_eq!(stage.weights("a")["jawOpen"], talk().sample_face(0.2)["JawOpen"]);
    let shown = ["exact", "small", "other"].map(|name| {
        let node = stage.node("a", name);
        stage.shown(node)
    });
    assert_eq!(shown, [false, true, false]);
    assert!(!problems(&small).contains(&"JawOpen".into()));
    assert!(problems(&select("other")).contains(&"JawOpen".into()));
}

#[test]
fn a_clip_without_a_face_is_named() {
    for clip in ["canonical:clip/walk", "canonical:clip/gone", "talk"] {
        // A scene like this is refused before, so it is changed after that.
        let mut s = scene(talking(), json!({}));
        let actor = s.scenes.values_mut().next().unwrap().placements.get_mut("a").unwrap();
        actor.face_clip.as_mut().unwrap().clip = clip.into();
        let error = ragatta_runtime::live::project(Stage::new().app.world_mut(), &mut Default::default(), &s).unwrap_err().to_string();
        assert!(error.contains(clip) && error.contains("faceTracks"), "{error}");
    }
}

#[test]
fn a_frame_is_the_same_picture_after_any_other() {
    let keep = std::env::var_os("KEEP_PICTURES").map(std::path::PathBuf::from);
    let dir = tempfile::tempdir().unwrap();
    let dir = keep.as_deref().unwrap_or(dir.path());
    let engine = CaptureEngine::spawn(30);
    let shot = |engine: &CaptureEngine, s: &AppState, frame: u32, name: &str| {
        let req = CaptureRequest { width: 320, height: 320, pass: RenderPassMode::PbrLit, out_path: dir.join(format!("{name}{frame:02}.png")) };
        engine.capture(state_at(s, "c", frame).unwrap(), req).map(|r| r.sha256)
    };
    let (both, walk) = (scene(talking(), json!({})), scene(json!({}), json!({})));
    let first = shot(&engine, &both, 6, "both");
    if let Err(RuntimeError::EngineUnavailable(m)) = &first {
        eprintln!("SKIP: no render engine: {m}");
        return engine.shutdown();
    }
    let first = first.unwrap();
    assert_ne!(shot(&engine, &walk, 6, "walk").unwrap(), first);
    let other = shot(&engine, &both, 23, "both").unwrap();
    assert_eq!(shot(&engine, &both, 6, "both").unwrap(), first);
    engine.shutdown();
    let engine = CaptureEngine::spawn(30);
    assert_eq!([shot(&engine, &both, 23, "both").unwrap(), shot(&engine, &both, 6, "both").unwrap()], [other, first]);
    engine.shutdown();
}
