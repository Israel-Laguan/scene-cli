//! Spike for issue #3: CesiumMan walks, stops and stands, as in `docs/spikes/walk-to-stand.scene.json`.

use bevy::math::{EulerRot, Quat, Vec3};
use ragatta_core::{
    AppState, ContactConstraint, CutBeat, Diff, KnownBeat, RenderPassMode, RigTarget, SceneDoc, load_library_file, load_scene_file, reconcile, state_at,
};
use ragatta_runtime::{CaptureEngine, CaptureRequest, RuntimeError};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
/// The first frame of the fade, and the first one of the new pose alone.
const FADE: (u32, u32) = (24, 36);

fn state(edit: impl FnOnce(&mut SceneDoc)) -> AppState {
    let mut state = AppState::default();
    for asset in load_library_file(&Path::new(ROOT).join("assets/test/test-library.json")).unwrap() {
        state = reconcile(&state, Diff::ImportAsset { asset }).unwrap().0;
    }
    let mut scene = load_scene_file(&Path::new(ROOT).join("docs/spikes/walk-to-stand.scene.json")).unwrap();
    edit(&mut scene);
    reconcile(&state, Diff::LoadScene { scene }).unwrap().0
}

#[test]
fn a_frame_of_a_fade_is_the_same_whatever_was_drawn_before() {
    let dir = tempfile::tempdir().unwrap();
    let scene = state(|_| {});
    let shot = |engine: &CaptureEngine, frame: u32| {
        let req = CaptureRequest { width: 200, height: 150, pass: RenderPassMode::PbrLit, out_path: dir.path().join("a.png") };
        engine.capture(state_at(&scene, "STOP", frame).unwrap(), req).map(|r| r.sha256)
    };
    let engine = CaptureEngine::spawn(24);
    if let Err(RuntimeError::EngineUnavailable(m)) = shot(&engine, 0) {
        eprintln!("SKIP: no render engine: {m}");
        return engine.shutdown();
    }
    let frames = [23, 24, 27, 30, 33, 36, 47];
    let forward = frames.map(|f| shot(&engine, f).unwrap());
    let mut mixed = [5, 0, 3, 6, 2, 4, 1].map(|i| (i, shot(&engine, frames[i]).unwrap()));
    engine.shutdown();
    mixed.sort();
    assert_eq!(mixed.map(|(_, hash)| hash), forward);
    // A new renderer that has drawn nothing else.
    let engine = CaptureEngine::spawn(24);
    let middle = shot(&engine, 30).unwrap();
    engine.shutdown();
    assert_eq!(middle, forward[3]);
    assert!(forward[..5].iter().enumerate().all(|(i, hash)| !forward[..i].contains(hash)), "every frame of the fade differs");
}

/// How far the planted left foot gets from where the last step of the walk put it, in metres.
#[test]
fn a_fade_slides_less_than_a_switch_and_contacts_hold_the_foot() {
    let engine = CaptureEngine::spawn(24);
    let slide = |state: AppState| -> Result<f32, RuntimeError> {
        let foot = |frame| {
            let seen = engine.observe(state_at(&state, "STOP", frame).unwrap(), 32, 32)?;
            Ok::<_, RuntimeError>(seen[0].landmarks.as_ref().unwrap()["foot.L"].unwrap())
        };
        let [x, _, z] = foot(FADE.0 - 1)?;
        (FADE.0..=FADE.1).try_fold(0f32, |most, frame| foot(frame).map(|f| most.max((f[0] - x).hypot(f[2] - z))))
    };
    let pose_beat = |scene: &mut SceneDoc, edit: &dyn Fn(&mut u32, &mut Vec<ContactConstraint>)| {
        for beat in &mut scene.cuts[0].beats {
            if let CutBeat::Known(KnownBeat::Pose { fade_frames, contacts: Some(contacts), .. }) = beat {
                edit(fade_frames, contacts);
            }
        }
    };
    let free = |scene: &mut SceneDoc| pose_beat(scene, &|_, contacts| contacts.clear());
    // In a longer cut, so that the fade starts before its middle.
    let held = match slide(state(|scene| scene.cuts[0].duration_frames = 72)) {
        Err(RuntimeError::EngineUnavailable(m)) => {
            eprintln!("SKIP: no render engine: {m}");
            return engine.shutdown();
        }
        held => held.unwrap(),
    };
    let plain = slide(state(free)).unwrap();
    // The body stops with the walk, so there is no way left to go.
    let switch = slide(state(|scene| {
        pose_beat(scene, &|fade, contacts| {
            *fade = 0;
            contacts.clear();
        });
        if let CutBeat::Known(KnownBeat::PlacementPath { waypoints, .. }) = &mut scene.cuts[0].beats[0] {
            waypoints[1][2] = 0.79;
        }
    }))
    .unwrap();
    // A contact without weight says where the foot is, which is how the target of the example was found.
    let asking = state(|scene| pose_beat(scene, &|_, contacts| (contacts[0].weight, contacts[0].target) = (0.0, Some(RigTarget::Point([0.0; 3])))));
    let seen = engine.observe(state_at(&asking, "STOP", FADE.0).unwrap(), 32, 32).unwrap();
    let found = seen[0].contacts.as_ref().unwrap()[0].achieved_pos;
    assert!(found.iter().zip([0.078, -0.005, 1.0106]).all(|(a, b)| (a - b).abs() < 1e-3), "{found:?}");
    engine.shutdown();
    println!("the planted foot slides {switch:.3} m with a switch, {plain:.3} m with a fade, {held:.3} m with contacts");
    assert!(held < 0.01 && held < plain && plain < 0.02 && switch > 0.15);
}

/// Contacts with a range (issue #47): on their target inside it, and nothing at all before and after it.
#[test]
fn a_contact_with_a_range_moves_nothing_outside_of_it() {
    let show = |contacts: serde_json::Value| {
        state(|scene| {
            scene.cuts[0].beats.clear();
            scene.placements.get_mut("man").unwrap().contacts = serde_json::from_value(contacts).unwrap();
        })
    };
    let engine = CaptureEngine::spawn(24);
    let look = |state: &AppState, frame: u32| engine.observe(state_at(state, "STOP", frame).unwrap(), 32, 32).map(|mut seen| seen.remove(0));
    let free = show(serde_json::json!([]));
    let target = match look(&free, 15) {
        Err(RuntimeError::EngineUnavailable(m)) => {
            eprintln!("SKIP: no render engine: {m}");
            return engine.shutdown();
        }
        seen => seen.unwrap().landmarks.unwrap()["hand.L"].unwrap(),
    };
    let target = [target[0], target[1] + 0.15, target[2]];
    let hand = show(serde_json::json!([{"limb": "leftHand", "target": target, "startFrame": 10, "endFrame": 20}]));
    for frame in [10, 15, 20] {
        let contact = &look(&hand, frame).unwrap().contacts.unwrap()[0];
        assert!(contact.residual_m < 1e-3, "frame {frame}: {contact:?}");
    }
    // Half a metre up, so that the shift of the whole body shows.
    let foot = show(serde_json::json!([{"limb": "rightFoot", "target": [0, 0, 0], "floorY": 0.5, "startFrame": 10, "endFrame": 20}]));
    let head = |state: &AppState, frame| look(state, frame).unwrap().landmarks.unwrap()["head"].unwrap()[1];
    assert!(head(&foot, 10) > head(&free, 10) + 0.3);
    for frame in [9, 21] {
        let plain = look(&free, frame).unwrap();
        assert_eq!(look(&hand, frame).unwrap(), plain, "frame {frame}");
        assert_eq!(look(&foot, frame).unwrap(), plain, "frame {frame}");
    }

    // A fade gets there without a jump: no step between two frames is as long as the one of a switch.
    let faded = show(serde_json::json!([{"limb": "leftHand", "target": target, "startFrame": 10, "endFrame": 30, "fadeFrames": 8}]));
    let step = |state: &AppState| {
        let places: Vec<_> = (9..=19).map(|f| look(state, f).unwrap().landmarks.unwrap()["hand.L"].unwrap()).collect();
        places.windows(2).map(|w| (0..3).map(|i| (w[1][i] - w[0][i]).powi(2)).sum::<f32>().sqrt()).fold(0f32, f32::max)
    };
    let (switch, fade) = (step(&hand), step(&faded));
    engine.shutdown();
    println!("the hand moves at most {switch:.3} m in a frame with a switch, {fade:.3} m with a fade");
    assert!(fade < switch / 2.0);
}

/// Where an elbow or knee points (issue #48): in a direction or at a place, with a target for the hand or without one.
#[test]
fn an_elbow_and_a_knee_point_where_they_should() {
    type Joints = BTreeMap<String, Vec3>;
    let engine = CaptureEngine::spawn(24);
    let look = |contacts: serde_json::Value, turn: Quat, at: Vec3| -> Result<(Joints, Vec<f32>), RuntimeError> {
        let state = state(|scene| {
            scene.cuts.clear();
            let man = scene.placements.get_mut("man").unwrap();
            man.contacts = serde_json::from_value(contacts).unwrap();
            (man.transform.pos, man.transform.rot) = (at.into(), turn.to_euler(EulerRot::XYZ).into());
        });
        let seen = engine.observe(state, 32, 32)?.remove(0);
        let joints = seen.landmarks.unwrap().into_iter().filter_map(|(name, at)| Some((name, at?.into()))).collect();
        Ok((joints, seen.contacts.iter().flatten().map(|c| c.residual_m).collect()))
    };
    let here = |contacts| look(contacts, Quat::IDENTITY, Vec3::ZERO);
    let free = match here(json!([])) {
        Err(RuntimeError::EngineUnavailable(m)) => {
            eprintln!("SKIP: no render engine: {m}");
            return engine.shutdown();
        }
        seen => seen.unwrap().0,
    };
    // How much of the way from the middle of the limb to its elbow or knee goes towards a place, from -1 to 1.
    let towards = |joints: &Joints, [upper, mid, end]: [&str; 3], place: Vec3| {
        let axis = (joints[end] - joints[upper]).normalize();
        let [is, should] = [joints[mid], place].map(|p| (p - joints[upper]).reject_from_normalized(axis).normalize());
        is.dot(should)
    };
    let arm = ["upper_arm.L", "forearm.L", "hand.L"];
    let leg = ["thigh.L", "shin.L", "foot.L"];

    // The hand 25 cm from the shoulder, so that the arm bends a lot.
    let shoulder = free["upper_arm.L"];
    let target = shoulder + (free["hand.L"] - shoulder).normalize() * 0.25;
    for side in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
        let (joints, missed) = here(json!([{"limb": "leftHand", "target": target.to_array(), "pole": side.to_array()}])).unwrap();
        assert!(missed[0] < 1e-3 && joints["hand.L"].distance(target) < 1e-3, "{side}: {missed:?}");
        assert!(towards(&joints, arm, joints["upper_arm.L"] + side) > 0.999, "{side}: {joints:?}");

        // A place goes along when the actor turns and moves, and the target stays in the world.
        let place = shoulder + side;
        let (turn, at) = (Quat::from_rotation_y(1.0), Vec3::new(2.0, 0.5, -1.0));
        let moved = at + turn * target;
        let (joints, missed) = look(json!([{"limb": "leftHand", "target": moved.to_array(), "poleAt": place.to_array()}]), turn, at).unwrap();
        assert!(missed[0] < 1e-3 && joints["hand.L"].distance(moved) < 1e-3, "{side}: {missed:?}");
        assert!(towards(&joints, arm, at + turn * place) > 0.999, "{side}: {joints:?}");
    }

    // Without a target, nothing else moves, also halfway.
    for (limb, names) in [("leftHand", arm), ("leftFoot", leg)] {
        for side in [Vec3::new(1.0, 1.0, 0.5), Vec3::new(-1.0, 1.0, -0.5)] {
            let bend = |weight: f32| here(json!([{"limb": limb, "poleAt": side.to_array(), "weight": weight}])).unwrap();
            let (whole, missed) = bend(1.0);
            assert!(towards(&whole, names, side) > 0.999, "{limb} {side}");
            assert!(whole[names[1]].distance(free[names[1]]) > 0.01, "{limb} {side}: it moves");
            let (half, _) = bend(0.5);
            assert!(half[names[1]].distance(whole[names[1]]) > 0.005, "{limb} {side}: halfway");
            for joints in [&whole, &half] {
                for (name, at) in joints.iter().filter(|(name, _)| *name != names[1] && !name.starts_with("mesh.")) {
                    assert!(at.distance(free[name]) < 1e-4, "{limb} {side}: {name} moved");
                }
            }
            assert!(missed[0] < 1e-4);
        }
    }
    engine.shutdown();
}
