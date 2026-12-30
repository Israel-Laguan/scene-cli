//! Plays scores on a real avatar and compares every face weight, and the joints of head, eyes and fingers, with what Il Teatrino's own player
//! wrote for the same scene. See the head of `fixtures/source_scores.json`.

#[path = "common/world.rs"]
mod world;

use bevy::math::Quat;
use ragatta_core::{AppState, state_at};
use ragatta_runtime::bevy;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::f32::consts::PI;
use world::{Stage, asset, avatar, state};

const EXPECTED: &str = include_str!("fixtures/source_scores.json");
const OLD: &str = include_str!("../../ragatta-core/tests/fixtures/performance/old_scores.json");
const TALK: &str = include_str!("../../ragatta-core/tests/fixtures/performance/talk.json");
/// The fixture has 5 digits.
const WEIGHT: f32 = 2e-5;
const TURN: f32 = 2e-5;
/// `v3 look` has a target exactly at eye level. Whether the shape for up or for down takes the rest is the sign of a rounding error.
const LEVEL: f32 = 4e-3;

/// The scene of the source's player: two actors, a lamp, a moving camera, and an actor that slides.
fn scene(score: &Value) -> AppState {
    let model = asset("F", &avatar());
    let clip = model.clips[0].clone();
    let lamp = serde_json::from_value(json!({"id": "BOX", "name": "box", "sourceUri": "builtin:box"})).unwrap();
    let at = |pos: [f32; 3], yaw: f32| json!({"pos": pos, "rot": [0, yaw, 0], "scale": [1, 1, 1]});
    let camera = |pos: [f32; 3]| json!({"pos": pos, "target": [0, 1, 0], "focalLengthMm": 50});
    let cut = json!({
        "id": "c", "order": 1, "name": "c", "durationFrames": 121, "deterministicSeed": 0,
        "start": {"camera": camera([1., 1.7, 3.])},
        "end": {"camera": camera([-2., 1.2, 3.]), "placements": {"Actor0": {"transform": at([-0.2, 0., 0.3], 0.4)}}}
    });
    state(
        [model, lamp],
        json!({"placements": {
            "Actor0": {"id": "Actor0", "assetId": "F", "transform": at([0.2, 0., 0.], 0.4), "poseOrAnim": clip, "score": {"data": score, "seed": 7}},
            "Actor1": {"id": "Actor1", "assetId": "F", "transform": at([0.3, 0., 1.6], PI), "poseOrAnim": clip},
            "Lamp": {"id": "Lamp", "assetId": "BOX", "transform": at([-1.5, 2., 1.], 0.)}
        }, "cuts": [cut]}),
    )
}

fn frames(v: &Value) -> Vec<u32> {
    v.as_array().unwrap().iter().map(|f| f.as_u64().unwrap() as u32).collect()
}

#[test]
fn every_portable_score_plays_as_in_the_source() {
    let mut scores: BTreeMap<String, Value> = serde_json::from_str(OLD).unwrap();
    scores.insert("talk".into(), serde_json::from_str::<Value>(TALK).unwrap()["scores"][0].clone());
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let expected = expected["scores"].as_object().unwrap();
    assert_eq!(expected.len(), 11);
    let mut stage = Stage::new();
    for (name, want) in expected {
        let state = scene(&scores[name]);
        let (all, jointed) = (frames(&want["frames"]), frames(&want["jointFrames"]));
        let mut moving = 0;
        // Backwards, because the source went forwards.
        for (i, &frame) in all.iter().enumerate().rev() {
            stage.show(&state_at(&state, "c", frame).unwrap());
            for (shape, got) in stage.weights("Actor0") {
                let want = want["weights"].get(&shape).map_or(0., |v| v[i].as_f64().unwrap() as f32);
                let most = if name == "v3 look" && shape.contains("EyeLook") { LEVEL } else { WEIGHT };
                assert!((got - want).abs() < most, "{name}, frame {frame}, {shape}: {got} instead of {want}");
                moving += usize::from(want > 0.);
            }
            let Some(i) = jointed.iter().position(|f| *f == frame) else { continue };
            for (joint, turns) in want["joints"].as_object().unwrap() {
                let want = Quat::from_array(std::array::from_fn(|k| turns[i][k].as_f64().unwrap() as f32));
                let node = stage.node("Actor0", joint);
                let got = stage.matrix(node).to_scale_rotation_translation().1;
                let got = if got.dot(want) < 0. { -got } else { got };
                assert!(got.abs_diff_eq(want, TURN), "{name}, frame {frame}, {joint}: {got} instead of {want}");
            }
        }
        assert!(moving > 0 || matches!(name.as_str(), "v1 hands" | "v3 gestures"), "{name} moves the face");
    }
}
