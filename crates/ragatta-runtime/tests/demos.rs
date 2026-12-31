//! Plays the ten demo scenes of Il Teatrino and compares every joint, face weight and prop at their checkpoints with what its own player
//! wrote. `tools/verification/demos.py` makes the scenes and records the source.
//!
//! The first test needs nothing: one avatar of this repository stands in for all actors. The second plays the real avatars and clips,
//! which are a download, so it only runs when asked: `python3 -m verification.demos models OUT`, and then
//! `DEMO_MODELS=OUT/models.json cargo test --workspace --test demos -- --ignored`.

#[path = "common/world.rs"]
mod world;

use bevy::math::{Quat, Vec3};
use ragatta_core::{AppState, AssetDef, state_at};
use ragatta_runtime::bevy;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use world::{ROOT, Stage, asset, avatar, state};

fn read(path: &str) -> Value {
    let path = Path::new(ROOT).join("tests/migration").join(path);
    serde_json::from_slice(&std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
}

/// The largest distance in metres, turn in parts of a quaternion, and weight, with where that was.
#[derive(Default)]
struct Worst(BTreeMap<&'static str, (f32, String)>);

impl Worst {
    fn see(&mut self, kind: &'static str, by: f32, at: impl FnOnce() -> String) {
        let worst = self.0.entry(kind).or_default();
        if by > worst.0 || by.is_nan() {
            *worst = (by, at());
        }
    }
}

fn floats(v: &Value) -> [f32; 7] {
    serde_json::from_value(v.clone()).unwrap()
}

fn compare(stage: &mut Stage, name: &str, state: &AppState, places: &Value) -> Worst {
    let mut worst = Worst::default();
    let mut seen = 0;
    // Backwards, because the source went forwards.
    for want in places["frames"].as_array().unwrap().iter().rev() {
        let frame = want["frame"].as_u64().unwrap() as u32;
        stage.show(&state_at(state, name, frame).unwrap());
        for (i, want) in want["actors"].as_array().unwrap().iter().enumerate() {
            let who = format!("Actor{i}");
            let nodes = want["joints"].as_object().unwrap().iter().map(|(joint, at)| (who.as_str(), joint.as_str(), at));
            let prop = Some(&want["prop"]).filter(|p| !p.is_null()).map(|at| ("Prop", "", at));
            for (id, joint, at) in nodes.chain(prop) {
                let node = if joint.is_empty() { stage.root(id) } else { stage.node(id, joint) };
                let (_, turn, place) = stage.matrix(node).to_scale_rotation_translation();
                let [x, y, z, a, b, c, d] = floats(at);
                let wanted = Quat::from_xyzw(a, b, c, d);
                let turn = if turn.dot(wanted) < 0. { -turn } else { turn };
                let off = (turn - wanted).to_array().into_iter().fold(0f32, |m, v| m.max(v.abs()));
                worst.see("metres", place.distance(Vec3::new(x, y, z)), || format!("frame {frame}, {id} {joint}: {place} instead of [{x}, {y}, {z}]"));
                worst.see("turn", off, || format!("frame {frame}, {id} {joint}: {turn} instead of {wanted}"));
                seen += 1;
            }
            // The source leaves out weights of 0. A face that is gone has none at all.
            let got = stage.weights(&who);
            let wanted = want["weights"].as_object().unwrap();
            for shape in got.keys().chain(wanted.keys()).collect::<std::collections::BTreeSet<_>>() {
                let want = wanted.get(shape).map_or(0., |v| v.as_f64().unwrap() as f32);
                let got = got.get(shape).copied().unwrap_or(0.);
                worst.see("weight", (got - want).abs(), || format!("frame {frame}, {who} {shape}: {got} instead of {want}"));
            }
        }
    }
    assert!(seen > 200, "{name} compares {seen} joints");
    worst
}

/// How far a demo may be from the source: metres, parts of a quaternion, and weight.
type Most = [f32; 3];

fn check(found: BTreeMap<String, Worst>, most: impl Fn(&str) -> Most) {
    let mut wrong = vec![];
    for (name, worst) in found {
        for (kind, (by, at)) in worst.0 {
            println!("{name:12} {kind:6} {by:.6}  {at}");
            let most = most(&name)[["metres", "turn", "weight"].iter().position(|k| *k == kind).unwrap()];
            if by.is_nan() || by > most {
                wrong.push(format!("{name}: {by} {kind} at {at}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The scene with one avatar and its own clip for every actor, and a box for every prop.
fn stand_in(name: &str, about: &Value, model: &AssetDef) -> Value {
    let mut scene = read(&format!("scenes/{name}.json"));
    let length = model.clip_durations_sec[&model.clips[0]];
    let mut poses = serde_json::Map::new();
    for (_, own) in scene["poseOverrides"].as_object().into_iter().flatten() {
        poses.extend(own.as_object().unwrap().clone());
    }
    for pose in poses.values_mut() {
        pose["sourceClip"] = json!(model.clips[0]);
    }
    for (who, playing) in about["playing"].as_object().unwrap() {
        let placement = &mut scene["placements"][who];
        placement["assetId"] = json!("F");
        if !poses.contains_key(placement["poseOrAnim"].as_str().unwrap()) {
            placement["poseOrAnim"] = json!(model.clips[0]);
        }
        for (i, end) in ["start", "end"].into_iter().enumerate() {
            let at = playing["seconds"][i].as_f64().unwrap() + playing["phase"].as_f64().unwrap() * f64::from(length);
            scene["cuts"][0][end]["placements"][who]["animTimeSec"] = json!(at);
        }
    }
    for prop in ["Prop", "Sign"] {
        if scene["placements"].get(prop).is_some() {
            scene["placements"][prop]["assetId"] = json!("BOX");
        }
    }
    scene["poseOverrides"] = json!({"F": poses});
    scene
}

#[test]
fn every_demo_plays_as_in_the_source() {
    let demos = read("demos.json");
    let demos = demos.as_object().unwrap();
    assert_eq!(demos.len(), 10);
    let model = asset("F", &avatar());
    let prop: AssetDef = serde_json::from_value(json!({"id": "BOX", "name": "box", "sourceUri": "builtin:box"})).unwrap();
    let mut stage = Stage::new();
    let found = demos.iter().map(|(name, about)| {
        let state = state([model.clone(), prop.clone()], stand_in(name, about, &model));
        (name.clone(), compare(&mut stage, name, &state, &read(&format!("places/stand-in/{name}.json"))))
    });
    check(found.collect(), |name| match name {
        // An arm is straight at one checkpoint. This solver stops 0.1 mm before its full length and the source 1 µm before, so the elbow
        // is up to 5 mm aside. See `source_grips.rs`.
        "baton" | "phone-read" => [5e-3, 1.3e-2, 2e-5],
        // Two eyes of the same height look at each other. Whether that is up or down is the sign of a rounding error.
        "eye-contact" => [2e-5, 8e-4, 8e-3],
        // The files have 5 digits.
        _ => [1e-5, 1e-5, 1e-5],
    });
}

#[test]
#[ignore = "needs the avatars that `demos.py models` makes from a download"]
fn every_demo_plays_as_in_the_source_with_its_own_avatars() {
    let list = std::env::var("DEMO_MODELS").expect("DEMO_MODELS is the models.json that `demos.py models` wrote");
    let files: BTreeMap<String, String> = serde_json::from_slice(&std::fs::read(&list).unwrap()).unwrap();
    let assets: Vec<AssetDef> = files.iter().map(|(id, file)| asset(id, Path::new(file))).collect();
    let demos = read("demos.json");
    let mut stage = Stage::new();
    let found = demos.as_object().unwrap().keys().map(|name| {
        let state = state(assets.clone(), read(&format!("scenes/{name}.json")));
        (name.clone(), compare(&mut stage, name, &state, &read(&format!("places/avatars/{name}.json"))))
    });
    check(found.collect(), |name| match name {
        // The source leaves out turns of the head below about half a degree in these clips. It compares the new turn with one from the
        // compressed file that is not quite of length 1, and takes the two for the same. With that comparison corrected in the source,
        // both are as close as the others.
        "news" | "phone-react" => [1.5e-3, 3.5e-3, 3.3e-2],
        "talk" => [1e-4, 2e-4, 1e-3],
        // Turns in a compressed clip are up to 0.00006 longer or shorter than 1, and only the source stretches bones by that.
        _ => [8e-5, 9e-5, 3e-4],
    });
}
