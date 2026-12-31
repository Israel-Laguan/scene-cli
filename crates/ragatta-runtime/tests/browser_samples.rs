//! What the renderer shows for the acting that `browser/test/acting.test.ts` plays in Three.js. The browser has to come to the same joints and
//! weights. `UPDATE_BROWSER_SAMPLES=1` writes the file again.

#[path = "common/world.rs"]
mod world;

use bevy::math::Vec3;
use il_teatrino_model::modules::Options;
use ragatta_core::{AppState, CanonicalBone, state_at};
use ragatta_runtime::bevy;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use world::{ROOT, Stage, asset, avatar, state};

const FILE: &str = "tests/browser/native.json";
/// Metres, parts of a quaternion and weights. The file has 6 digits.
const CLOSE: f64 = 2e-5;

/// Speech has the limits of the face, as `speak` in the browser asks for them.
fn cues() -> Value {
    json!([
        {"startSec": 0.1, "endSec": 0.35, "viseme": "PP", "weight": 0.9},
        {"startSec": 0.35, "endSec": 0.8, "viseme": "aa", "weight": 0.8},
        {"startSec": 0.8, "endSec": 1.2, "viseme": "O", "weight": 0.7},
        {"startSec": 1.2, "endSec": 1.6, "viseme": "SS", "weight": 0.6}
    ])
}

/// The scores by the names of the browser's layers. All of them together are one score here.
fn layers() -> Value {
    json!({
        "hand.L": {"version": 3, "gestures": {"L": [{"frame": 0, "pose": "open"}, {"frame": 30, "pose": "fist"}]}},
        "hand.R": {"version": 3, "gestures": {"R": [{"frame": 0, "pose": "point"}]}},
        "expression": {"version": 3, "tracks": {"happy": [[0, 0.1], [40, 0.6]], "autoBlink": [[0, 1]]}},
        "speech": {"version": 3, "visemes": cues()},
        "gaze": {"version": 3, "look": [{"frame": 0, "at": [0.6, 1.4, 1.2], "head": 0.6}, {"frame": 30, "at": [-0.8, 1.9, 1.5], "head": 0.4}]}
    })
}

fn together() -> Value {
    let layers = layers();
    json!({
        "version": 3,
        "gestures": {"L": layers["hand.L"]["gestures"]["L"], "R": layers["hand.R"]["gestures"]["R"]},
        "tracks": layers["expression"]["tracks"], "visemes": layers["speech"]["visemes"], "look": layers["gaze"]["look"]
    })
}

fn grip() -> Value {
    json!({
        "version": 3, "tracks": {"gripR": [[0, 1]], "closeR": [[0, 0]]},
        "grip": {"path": "box.glb", "half": [0.02, 0.02, 0.1], "R": [0, 0, 0], "position": [-0.2, 1.2, 0.4], "rotation": [0, 90, 0]}
    })
}

fn creature(name: &str) -> PathBuf {
    Path::new(ROOT).join(format!("tests/assets/models/creatures/{name}.glb"))
}

/// The actor that the browser makes of a file.
fn derived(name: &str, dir: &Path) -> PathBuf {
    let path = creature(name);
    let plan = model_tools::modules::inspect(&model_tools::modules::Source::read(&path).unwrap(), &Options::default()).unwrap();
    let made = model_tools::modules::derive(&path, &format!("{name}.glb"), &Options::default(), &plan.plan_id).ok().unwrap();
    made.export.write(dir).unwrap();
    dir.join(format!("{name}.glb"))
}

fn scene(model: ragatta_core::AssetDef, actor: Value) -> AppState {
    let mut placement = json!({"id": "A", "assetId": model.id});
    placement.as_object_mut().unwrap().extend(actor.as_object().unwrap().clone());
    let prop = serde_json::from_value(json!({"id": "BOX", "name": "box", "sourceUri": "builtin:box"})).unwrap();
    let camera = json!({"camera": {"pos": [0, 1.5, 3], "target": [0, 1, 0], "focalLengthMm": 50}});
    state(
        [model, prop],
        json!({"placements": {"A": placement, "Prop": {"id": "Prop", "assetId": "BOX"}},
        "cuts": [{"id": "c", "order": 1, "name": "c", "durationFrames": 121, "deterministicSeed": 0, "start": camera, "end": camera}]}),
    )
}

/// Joints as place and turn from the root of the model, and every weight above 0.
fn samples(stage: &mut Stage, state: &AppState, frames: &[u32], joints: &[String]) -> Value {
    let round = |v: f32| (f64::from(v) * 1e6).round() / 1e6;
    let one = |&frame: &u32| {
        stage.show(&state_at(state, "c", frame).unwrap());
        // A clip without anything on top of it moves the joints in the frames that a picture waits for.
        (0..4).for_each(|_| stage.app.update());
        let of = |name: &String| {
            let node = stage.node("A", name);
            let (_, turn, at) = stage.matrix(node).to_scale_rotation_translation();
            let turn = if turn.w < 0. { -turn } else { turn };
            (name.clone(), json!(Vec3::to_array(&at).into_iter().chain(turn.to_array()).map(round).collect::<Vec<_>>()))
        };
        let joints: serde_json::Map<_, _> = joints.iter().map(of).collect();
        let weights: serde_json::Map<_, _> = stage.weights("A").into_iter().filter(|(_, w)| *w > 1e-6).map(|(n, w)| (n, json!(round(w)))).collect();
        json!({"seconds": f64::from(frame) / 30., "joints": joints, "weights": weights})
    };
    frames.iter().map(one).collect()
}

fn controls() -> Vec<String> {
    CanonicalBone::CORE_BONES.iter().map(|b| b.crosswalk_name().to_owned()).collect()
}

fn made() -> Value {
    let dir = tempfile::tempdir().unwrap();
    let mut stage = Stage::new();
    let avatar = asset("F", &avatar());
    let bind = avatar.clips[0].clone();
    let fingers = ["R Finger1", "R Finger2", "L Finger0", "L Finger1", "L Finger4"].iter().flat_map(|f| ["", "1", "2"].map(|s| format!("Bip01 {f}{s}")));
    let mut face = controls();
    face.extend(fingers.chain(["Bip01 LEye".into(), "Bip01 REye".into()]));
    let known = |stage: &mut Stage, name: &String| {
        let root = stage.root("A");
        stage.under(root).into_iter().any(|e| stage.app.world().get::<bevy::prelude::Name>(e).is_some_and(|n| n.as_str() == name))
    };
    let frames = [0, 8, 15, 22, 30, 41, 60];

    let acting = scene(avatar.clone(), json!({"poseOrAnim": bind, "score": {"data": together(), "seed": 7}}));
    stage.show(&state_at(&acting, "c", 0).unwrap());
    face.retain(|n| known(&mut stage, n));
    let acting = samples(&mut stage, &acting, &frames, &face);

    let arm: Vec<String> = ["upper_arm.R", "forearm.R", "hand.R"].map(String::from).into();
    let holding = scene(avatar, json!({"poseOrAnim": bind, "score": {"data": grip(), "prop": "Prop"}}));
    let holding = samples(&mut stage, &holding, &[0], &arm);

    let file = derived("winged", dir.path());
    let winged = asset("W", &file);
    let mut parts = controls();
    parts.extend(["Wing_L_1", "Wing_L_2", "Wing_L_3", "Wing_R_1", "Wing_R_2", "Wing_R_3"].map(String::from));
    let clip = winged.clips[0].clone();
    let flying = scene(winged, json!({"poseOrAnim": clip}));
    let flying = samples(&mut stage, &flying, &[0, 7, 15, 31, 44, 59], &parts);

    json!({
        "about": "Written by crates/ragatta-runtime/tests/browser_samples.rs. Joints are x, y, z and the quaternion x, y, z, w from the root of the model.",
        "layers": layers(), "seed": 7, "acting": acting, "holding": holding, "winged": flying
    })
}

fn compare(path: &str, got: &Value, want: &Value) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => assert!((a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < CLOSE, "{path}: {a} instead of {b}"),
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a.iter().zip(b).enumerate().for_each(|(i, (a, b))| compare(&format!("{path}.{i}"), a, b)),
        (Value::Object(a), Value::Object(b)) => {
            // A weight just above 0 can be missing on the other side.
            for key in a.keys().chain(b.keys()) {
                let none = json!(0.);
                compare(&format!("{path}.{key}"), a.get(key).unwrap_or(&none), b.get(key).unwrap_or(&none));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

#[test]
fn the_samples_for_the_browser_are_what_the_renderer_shows() {
    let made = made();
    let file = Path::new(ROOT).join(FILE);
    if std::env::var_os("UPDATE_BROWSER_SAMPLES").is_some() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, made.to_string() + "\n").unwrap();
    }
    let want: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    compare("samples", &made, &want);
}
