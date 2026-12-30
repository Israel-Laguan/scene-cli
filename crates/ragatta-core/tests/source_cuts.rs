//! Plays staged cuts of Il Teatrino as cuts of a scene and compares cameras, ways and clip times with what its own editor code showed
//! for them, and object clips with its sampler. See the head of `fixtures/cuts/source_cuts.json`.

use ragatta_core::{AppState, Diff, edit, reconcile, state_at};
use serde_json::{Value, json};

const EXPECTED: &str = include_str!("fixtures/cuts/source_cuts.json");
/// Metres of a camera and an actor, degrees of a field of view and a roll, and seconds of a clip.
const PLACE: f64 = 2e-6;
const ANGLE: f64 = 5e-5;
const SECONDS: f64 = 1e-6;
/// Degrees between two turns.
const TURN: f64 = 1e-3;

fn far(a: &Value, b: &Value) -> f64 {
    let v = |v: &Value| v.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    v(a).iter().zip(v(b)).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max)
}

/// A scene with an actor whose clip plays, and one cut without anything in it yet.
fn stage(frames: u32, clips: Value) -> AppState {
    let anchor = json!({"camera": {"pos": [0, 1, 4], "target": [0, 1, 0], "focalLengthMm": 50}});
    let asset = serde_json::from_value(json!({"id": "A", "name": "A", "sourceUri": "a.glb", "clips": ["walk"]})).unwrap();
    let scene = json!({"schemaVersion": 2, "id": "s", "name": "s", "fps": 30, "objectClips": clips,
        "placements": {"p1": {"id": "p1", "name": "Actor0", "assetId": "A", "poseOrAnim": "walk"}},
        "cuts": [{"id": "c", "order": 1, "name": "c", "durationFrames": frames, "deterministicSeed": 42, "start": anchor, "end": anchor}]});
    let state = reconcile(&AppState::default(), Diff::ImportAsset { asset }).unwrap().0;
    reconcile(&state, Diff::LoadScene { scene: serde_json::from_value(scene).unwrap() }).unwrap().0
}

fn with(state: &AppState, changes: &Value) -> AppState {
    let scene = state.active_scene().unwrap();
    let cut = edit::change(scene, &scene.cuts[0], changes).unwrap();
    reconcile(state, Diff::UpsertCut { cut }).unwrap().0
}

#[test]
fn staged_cuts_have_the_cameras_and_actors_of_the_source() {
    let all: Value = serde_json::from_str(EXPECTED).unwrap();
    let mut worst = [0.0f64; 5];
    for cut in all["cuts"].as_array().unwrap() {
        let frames = cut["frames"].as_u64().unwrap() as u32;
        // The track of the source: start, end, the bend and the seconds of the clip.
        let last = f64::from(frames.max(2) - 1) / 30.0;
        let bend = json!({"bend": {"durationSec": last, "pos": {"keys": [
            {"atSec": 0, "value": [-0.6, 0, 0.2]}, {"atSec": last * 0.25, "value": [0.5, 0, 1]}, {"atSec": last, "value": [1.5, 0, -0.5]}]}}});
        let side = |i: usize, place: [f64; 3], seconds: f64| {
            json!({"camera": {"pos": cut["eye"][i], "target": cut["target"][i], "verticalFovDeg": cut["fov"][i]},
                "placements": {"Actor0": {"transform": {"pos": place}, "animTimeSec": seconds}}})
        };
        let plain = json!({"zoom": "angle", "start": side(0, [-0.6, 0.0, 0.2], 0.4), "end": side(1, [1.5, 0.0, -0.5], 3.1)});
        let plain = with(&stage(frames, bend), &plain);
        let glass = |f: f64, s: f64, r: f64| json!({"camera": {"focalLengthMm": f, "sensorHeightMm": s, "rollDeg": r}});
        let lens = with(&plain, &json!({"zoom": null, "start": glass(28.0, 24.0, -5.0), "end": glass(85.0, 18.0, 10.0)}));
        // The source counts a shake of 3 Hz at 24 frames a second, also in a cut that plays at 30.
        let beats = json!([
            {"kind": "camera_follow", "id": "lens_follow", "startFrame": 0, "endFrame": 999, "placementId": "p1", "offsetM": [1, 1.5, 3], "lookOffsetM": [0, 1.2, 0]},
            {"kind": "camera_shake", "id": "lens_shake", "startFrame": 0, "endFrame": 999, "amplitudeM": 0.05, "amplitudeRollDeg": 2, "frequencyHz": 3.0 * 30.0 / 24.0}
        ]);
        let moving = with(&lens, &json!({ "beats": beats }));
        let bent =
            with(&plain, &json!({"beats": [{"kind": "object_clip", "id": "b", "startFrame": 0, "endFrame": 999, "placementId": "p1", "clipId": "bend"}]}));
        for row in cut["rows"].as_array().unwrap() {
            let frame = row["frame"].as_u64().unwrap() as u32;
            for (name, state) in [("plain", &plain), ("lens", &lens), ("moving", &moving)] {
                let camera = state_at(state, "c", frame).unwrap().active_camera;
                let want = &row[name];
                worst[0] = worst[0].max(far(&json!(camera.pos), &want[0])).max(far(&json!(camera.target), &want[1]));
                let (fov, roll) = (f64::from(camera.vertical_fov_rad().to_degrees()), f64::from(camera.roll_deg));
                worst[1] = worst[1].max((fov - want[2].as_f64().unwrap()).abs()).max((roll - want[3].as_f64().unwrap()).abs());
            }
            let actor = |s: &AppState| state_at(s, "c", frame).unwrap().active_scene().unwrap().placements["p1"].clone();
            worst[2] = worst[2].max(far(&json!(actor(&plain).transform.pos), &row["place"]));
            worst[3] = worst[3].max(far(&json!(actor(&bent).transform.pos), &row["bend"]));
            worst[4] = worst[4].max((f64::from(actor(&plain).anim_time_sec.unwrap()) - row["seconds"].as_f64().unwrap()).abs());
        }
    }
    eprintln!("camera {} m, angles {} degrees, way {} m, bend {} m, clip {} s", worst[0], worst[1], worst[2], worst[3], worst[4]);
    assert!(worst[0] < PLACE && worst[1] < ANGLE && worst[2] < PLACE && worst[3] < PLACE && worst[4] < SECONDS, "{worst:?}");
}

#[test]
fn object_clips_have_the_places_and_turns_of_the_source() {
    let all: Value = serde_json::from_str(EXPECTED).unwrap();
    let keys = |name: &str| all["keys"][name].as_array().unwrap().iter().map(|k| json!({"atSec": k[0], "value": k[1]})).collect::<Value>();
    let (mut place, mut turn) = (0.0f64, 0.0f64);
    for clip in all["clips"].as_array().unwrap() {
        let track = |name: &str| json!({"interpolation": clip["interpolation"], "keys": keys(name)});
        let own = json!({"k": {"durationSec": 2, "speed": clip["speed"], "repeat": clip["repeat"], "pos": track("pos"), "rot": track("rot")}});
        let beat = json!({"kind": "object_clip", "id": "b", "startFrame": 0, "endFrame": 999, "placementId": "p1", "clipId": "k", "startSec": clip["start"]});
        let state = with(&stage(90, own), &json!({"beats": [beat]}));
        for row in clip["rows"].as_array().unwrap() {
            let at = state_at(&state, "c", row[0].as_u64().unwrap() as u32).unwrap().active_scene().unwrap().placements["p1"].transform.clone();
            place = place.max(far(&json!(at.pos), &row[1]));
            let want = glam::Quat::from_array(serde_json::from_value(row[2].clone()).unwrap());
            let found = glam::Quat::from_euler(glam::EulerRot::XYZ, at.rot[0], at.rot[1], at.rot[2]);
            // The angle by its sine: near no turn, the cosine has too few digits.
            let off = found * want.inverse();
            turn = turn.max(f64::from(2.0 * off.xyz().length().min(1.0).asin().to_degrees()));
        }
    }
    eprintln!("places {place} m, turns {turn} degrees");
    assert!(place < PLACE && turn < TURN, "{place} m, {turn} degrees");
}
