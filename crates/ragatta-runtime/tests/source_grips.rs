//! Plays grips on a real avatar and compares both arms, the digits and the prop with what Il Teatrino's own player wrote for the same scene:
//! its old scores, and its scenes with a baton, a handoff and a phone. See the head of `fixtures/source_grips.json`.

#[path = "common/world.rs"]
mod world;

use bevy::math::{Quat, Vec3};
use ragatta_core::{AppState, state_at};
use ragatta_runtime::bevy;
use serde_json::{Value, json};
use std::f32::consts::PI;
use world::{Stage, asset, avatar, state};

const EXPECTED: &str = include_str!("fixtures/source_grips.json");
const OLD: &str = include_str!("../../ragatta-core/tests/fixtures/performance/old_scores.json");
/// Metres and parts of a quaternion. Where an arm is straight, this solver stops 0.1 mm before its full length and the source 1 µm before.
/// Everything else is as close as the 5 digits of the fixture.
const CLOSE: (f32, f32) = (1.1e-4, 2e-5);
/// The elbow of a straight arm is up to 12 mm aside for that, and an upper arm that comes from far away turns up to 9 degrees more.
const STRAIGHT: (f32, f32) = (0.012, 0.08);
/// How much of its length an arm has to use to count as straight.
const FULL: f32 = 0.9999;

fn scene(score: &Value) -> AppState {
    let model = asset("F", &avatar());
    let clip = model.clips[0].clone();
    let prop = serde_json::from_value(json!({"id": "BOX", "name": "box", "sourceUri": "builtin:box"})).unwrap();
    let at = |pos: [f32; 3], yaw: f32| json!({"pos": pos, "rot": [0, yaw, 0], "scale": [1, 1, 1]});
    let camera = |pos: [f32; 3]| json!({"pos": pos, "target": [0, 1, 0], "focalLengthMm": 50});
    // The actor slides, and what lies in the scene does not go along.
    let cut = json!({
        "id": "c", "order": 1, "name": "c", "durationFrames": 121, "deterministicSeed": 0,
        "start": {"camera": camera([1., 1.7, 3.])},
        "end": {"camera": camera([-2., 1.2, 3.]), "placements": {"Actor0": {"transform": at([-0.2, 0., 0.3], 0.4)}}}
    });
    state(
        [model, prop],
        json!({"placements": {
            "Actor0": {"id": "Actor0", "assetId": "F", "transform": at([0.2, 0., 0.], 0.4), "poseOrAnim": clip, "score": {"data": score, "seed": 7, "prop": "Prop"}},
            "Actor1": {"id": "Actor1", "assetId": "F", "transform": at([0.3, 0., 1.6], PI), "poseOrAnim": clip},
            "Prop": {"id": "Prop", "assetId": "BOX"}
        }, "cuts": [cut]}),
    )
}

#[test]
fn every_grip_plays_as_in_the_source() {
    let old: Value = serde_json::from_str(OLD).unwrap();
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let frames: Vec<u32> = serde_json::from_value(expected["frames"].clone()).unwrap();
    let grips = expected["grips"].as_object().unwrap();
    assert_eq!(grips.len(), 12);
    let mut stage = Stage::new();
    let (mut wrong, mut straight) = (vec![], 0);
    for (name, want) in grips {
        let state = scene(want.get("score").unwrap_or(&old[name]));
        // Backwards, because the source went forwards.
        for (i, &frame) in frames.iter().enumerate().rev() {
            stage.show(&state_at(&state, "c", frame).unwrap());
            let place = |joint: &str| {
                let v: [f32; 7] = serde_json::from_value(want["joints"][joint][i].clone()).unwrap();
                (Vec3::new(v[0], v[1], v[2]), Quat::from_xyzw(v[3], v[4], v[5], v[6]))
            };
            let full = |side: &str| {
                let [a, b, c] = ["upper_arm", "forearm", "hand"].map(|part| place(&format!("{part}.{side}")).0);
                a.distance(c) > FULL * (a.distance(b) + b.distance(c))
            };
            for joint in want["joints"].as_object().unwrap().keys() {
                // The source closes digits by `closeL` with what it fitted before, so its first frame and its last ones differ.
                if name == "v2 grip both" && joint.contains(" L Finger") && !(12..=100).contains(&frame) {
                    continue;
                }
                let (at, turn) = place(joint);
                let e = if joint == "prop" { stage.root("Prop") } else { stage.node("Actor0", joint) };
                let (_, found, to) = stage.matrix(e).to_scale_rotation_translation();
                let found = if found.dot(turn) < 0. { -found } else { found };
                let (far, off) = (to.distance(at), Vec3::new(found.x - turn.x, found.y - turn.y, found.z - turn.z).length().max((found.w - turn.w).abs()));
                assert!(to.is_finite() && found.is_finite(), "{name}, frame {frame}, {joint}: {to} {found}");
                let elbow = joint.rsplit_once('.').is_some_and(|(part, side)| part.ends_with("arm") && full(side));
                straight += usize::from(elbow);
                let (most, most_off) = if elbow { STRAIGHT } else { CLOSE };
                if far > most || off > most_off {
                    wrong.push(format!("{name}, frame {frame}, {joint}: {far} m and {off} off"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} values\n{}", wrong.len(), wrong.join("\n"));
    assert!(straight > 0, "no arm is straight, so that exception is not needed");
}
