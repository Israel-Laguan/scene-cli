//! How a score joins the rest of a frame: the pose and its keys, constraints, sockets, other actors and the camera.

#[path = "common/world.rs"]
mod world;

use bevy::math::{Quat, Vec3};
use ragatta_core::{AppState, Diff, reconcile, state_at};
use ragatta_runtime::bevy;
use serde_json::{Value, json};
use world::{Stage, asset, avatar, state};

const SMILE: &str = "AK_44_MouthSmileLeft";
const JAW: &str = "AK_25_JawOpen";

fn scene(placements: Value) -> AppState {
    let cube = serde_json::from_value(json!({"id": "BOX", "name": "box", "sourceUri": "builtin:box", "pivot": [0, 0.5, 0]})).unwrap();
    let camera = json!({"pos": [0, 1.6, 3], "target": [0, 1.6, 0], "focalLengthMm": 50});
    let cut = json!({"id": "c", "order": 1, "name": "c", "durationFrames": 91, "deterministicSeed": 0, "start": {"camera": camera}, "end": {"camera": camera}});
    let mut state = state([asset("F", &avatar()), cube], json!({"placements": placements, "cuts": [cut]}));
    state.active_camera.pos = [0., 1.6, 3.];
    state
}

fn actor(score: Value) -> Value {
    json!({"a": {"id": "a", "assetId": "F", "score": {"data": score}}})
}

/// Where the +Z of a head points.
fn ahead(stage: &mut Stage, id: &str) -> (Vec3, Vec3) {
    let head = stage.node(id, "head");
    let (_, turn, at) = stage.matrix(head).to_scale_rotation_translation();
    (at, turn * Vec3::Z)
}

#[test]
fn a_score_adds_to_a_keyed_pose_and_leaves_its_keys_alone() {
    let mut stage = Stage::new();
    let clip = asset("F", &avatar()).clips[0].clone();
    let run = |stage: &mut Stage, score: Option<Value>, frame: u32| {
        let mut placement = json!({"id": "a", "assetId": "F", "poseOrAnim": "keyed"});
        if let Some(data) = score {
            placement["score"] = json!({"data": data});
        }
        let mut s = scene(json!({"a": placement}));
        let pose = json!({"id": "keyed", "label": "keyed", "sourceClip": clip, "playOnce": true, "keys": [
            {"atSec": 0.5, "blendInSec": 0.3, "blendOutSec": 0.3, "joints": {"upper_arm.L": [0, 0, 40], "head": [0, 30, 0]}, "face": {SMILE: 0.5, JAW: 0.4}}]});
        s = reconcile(&s, Diff::UpsertPose { asset_id: "F".into(), pose: serde_json::from_value(pose).unwrap() }).unwrap().0;
        stage.show(&state_at(&s, "c", frame).unwrap());
        let (arm, head) = (stage.node("a", "upper_arm.L"), stage.node("a", "head"));
        let turn = |e| stage.app.world().get::<bevy::prelude::Transform>(e).unwrap().rotation;
        (turn(arm), turn(head), stage.weights("a"))
    };
    let plain = run(&mut stage, None, 15);
    assert!((plain.2[SMILE] - 0.5).abs() < 1e-6 && plain.0.angle_between(run(&mut stage, None, 0).0) > 0.5);
    let score = json!({"tracks": {"happy": [[0, 0.5]], "JawOpen": [[0, 0.1]]}});
    let (arm, head, weights) = run(&mut stage, Some(score.clone()), 15);
    // Joints that the score does not name are exactly those of the pose.
    assert_eq!((arm, head), (plain.0, plain.1));
    // An expression adds to a key. A track of the same shape wins over it.
    assert!((weights[SMILE] - 0.5 - 0.5 * 0.72).abs() < 1e-6 && weights[JAW] == 0.1, "{} {}", weights[SMILE], weights[JAW]);
    // Without the score, the picture is the old one again, also after other frames.
    run(&mut stage, Some(score), 60);
    assert_eq!(run(&mut stage, None, 15), plain);
}

#[test]
fn a_frame_is_the_same_from_either_side_and_in_another_world() {
    let score = json!({"version": 3, "faceLimits": true, "eyes": {"up": 15},
        "look": [{"frame": 0, "at": "camera"}, {"frame": 30, "at": [1, 1, 1], "head": 0.8}],
        "gestures": {"R": [{"frame": 0, "pose": "open"}, {"frame": 40, "pose": "fist", "ease": 20}], "L": "mirror"},
        "tracks": {"autoBlink": [[0, 1]], "saccade": [[0, 1]], "happy": [[0, 0], [60, 1]]},
        "visemes": [{"startSec": 0.5, "endSec": 1.0, "viseme": "PP", "weight": 1}, {"startSec": 1.0, "endSec": 1.6, "viseme": "aa", "weight": 0.8}]});
    let state = scene(actor(score));
    let play = |stage: &mut Stage, frame: u32| {
        stage.show(&state_at(&state, "c", frame).unwrap());
        let joints = ["neck", "head", "Bip01 LEye", "Bip01 R Finger11", "Bip01 L Finger0", "Bip01 MJaw"];
        (stage.weights("a"), joints.map(|j| stage.node("a", j)).map(|e| stage.matrix(e)))
    };
    let (mut one, mut two) = (Stage::new(), Stage::new());
    let frames = [0, 9, 15, 24, 30, 31, 40, 49, 77];
    let forward: Vec<_> = frames.iter().map(|f| play(&mut one, *f)).collect();
    for (f, before) in frames.iter().zip(&forward).rev() {
        assert_eq!(play(&mut one, *f), *before, "back at frame {f}");
    }
    assert_eq!(play(&mut two, 31), forward[5]);
    assert!(forward[0] != forward[1] && forward[6] != forward[7]);
    // Closed lips: nothing opens the jaw further than PP needs, and the smile almost goes.
    let closed = &play(&mut one, 24).0;
    assert!(closed["AA_VI_01_PP"] == 1. && closed[JAW] < 0.26 && closed[SMILE] < 1e-6, "{closed:?}");
}

#[test]
fn two_actors_look_each_other_in_the_eye_and_a_hat_stays_on() {
    let look = |at: Value| json!({"version": 3, "look": [{"frame": 0, "at": at, "head": 1}]});
    let place = |id: &str, name: &str, x: f32, yaw: f32| json!({"id": id, "name": name, "assetId": "F", "transform": {"pos": [x, 0, 0], "rot": [0, yaw, 0], "scale": [1, 1, 1]}});
    let hat = json!({"id": "hat", "assetId": "BOX", "transform": {"pos": [9, 9, 9], "rot": [0, 0, 0], "scale": [0.1, 0.1, 0.1]}});
    let (mut a, mut b) = (place("a", "Ann", 0., 0.5), place("b", "Bob", 1.2, -0.5));
    a["score"] = json!({"data": look(json!({"eyes": "Bob"}))});
    a["sockets"] = json!([{"joint": "head", "placementId": "hat", "offsetM": [0, 0.3, 0]}]);
    b["score"] = json!({"data": look(json!({"object": "a"}))});
    let mut stage = Stage::new();
    stage.show(&scene(json!({"a": a, "b": b, "hat": hat})));
    let ((from, ann), (to, bob)) = (ahead(&mut stage, "a"), ahead(&mut stage, "b"));
    let seen = [stage.node("b", "Bip01 LEye"), stage.node("b", "Bip01 REye")].map(|e| stage.matrix(e).w_axis.truncate());
    // Heads turn at most 60 degrees and leave the first 8 to the eyes. Bob's own turn moves his eyes a little after that.
    let to_eyes = (seen[0] + seen[1]) / 2. - from;
    assert!(ann.angle_between(to_eyes).to_degrees() < 13. && bob.angle_between(from - to).to_degrees() < 13., "{ann} {bob}");
    // The head turned after the constraints, and the hat went with it.
    let (head, root) = (stage.node("a", "head"), stage.root("hat"));
    let (head, root) = (stage.matrix(head), stage.matrix(root));
    let middle = root.transform_point3(Vec3::Y * 0.5);
    assert!(middle.distance(head.transform_point3(Vec3::Y * 0.3)) < 1e-4, "{middle}");
    assert!(head.to_scale_rotation_translation().1.angle_between(Quat::from_rotation_y(0.5)) > 0.3);
}

#[test]
fn what_hangs_on_a_turned_head_is_where_eyes_and_its_own_aim_expect_it() {
    let mut stage = Stage::new();
    let place = |id: &str, x: f32, z: f32, yaw: f32| json!({"id": id, "assetId": "F", "transform": {"pos": [x, 0, z], "rot": [0, yaw, 0], "scale": [1, 1, 1]}});
    let cube = |id: &str| json!({"id": id, "assetId": "BOX", "transform": {"pos": [0, 0, 0], "rot": [0, 0, 0], "scale": [0.1, 0.1, 0.1]}});
    let look = |at: Value, head: f32| json!({"data": {"version": 3, "look": [{"frame": 0, "at": at, "head": head}]}});
    let (mut a, mut b, mut rider) = (place("a", 0., 0., 0.), place("b", 0.4, 2., std::f32::consts::PI), place("rider", 0., 0., 0.));
    a["score"] = look(json!([3, 1.6, 0.5]), 1.);
    a["sockets"] = json!([{"joint": "head", "placementId": "lamp", "offsetM": [0, 0, 0.5]}, {"joint": "neck", "placementId": "rider", "offsetM": [0, 0.5, 0]}]);
    rider["aimAt"] = json!({"joint": "upper_arm.L", "target": [2, 5, 1], "axis": "+X"});
    rider["sockets"] = json!([{"joint": "hand.L", "placementId": "cup"}]);
    b["score"] = look(json!({"object": "lamp"}), 0.);
    let all = json!({"a": a, "b": b, "rider": rider, "lamp": cube("lamp"), "cup": cube("cup")});
    stage.show(&scene(all.clone()));
    // B sees the lamp where it ends up. A second scene with that fixed point gives the same eyes.
    let lamp = stage.root("lamp");
    let at = stage.matrix(lamp).w_axis.truncate();
    let seen = stage.weights("b");
    let (arm, hand, cup) = (stage.node("rider", "upper_arm.L"), stage.node("rider", "hand.L"), stage.root("cup"));
    let (arm, hand, cup) = (stage.matrix(arm), stage.matrix(hand).w_axis.truncate(), stage.matrix(cup));
    let aimed = arm.transform_vector3(Vec3::X).normalize();
    assert!(aimed.distance((Vec3::new(2., 5., 1.) - arm.w_axis.truncate()).normalize()) < 1e-3, "the rider still aims at its target: {aimed}");
    assert!(cup.transform_point3(Vec3::Y * 0.5).distance(hand) < 1e-4, "and holds its cup");
    // A rider with a score keeps both: its constraints and what the score does.
    let mut scored = all.clone();
    scored["rider"]["score"] = json!({"data": {"version": 3, "tracks": {JAW: [[0, 0.6]]}, "look": [{"frame": 0, "at": "camera", "head": 1}]}});
    // The gaze shares its neck with a constraint here.
    scored["rider"]["lookAt"] = json!({"target": [2, 1.6, 4], "joints": ["neck", "head"], "weight": 0.5});
    let mut alone = scored.clone();
    alone["rider"]["score"] = Value::Null;
    stage.show(&scene(scored));
    let (arm, hand, cup) = (stage.node("rider", "upper_arm.L"), stage.node("rider", "hand.L"), stage.root("cup"));
    let (arm, hand, cup) = (stage.matrix(arm), stage.matrix(hand).w_axis.truncate(), stage.matrix(cup));
    let aimed = arm.transform_vector3(Vec3::X).normalize();
    assert!(aimed.distance((Vec3::new(2., 5., 1.) - arm.w_axis.truncate()).normalize()) < 1e-3, "a rider with a score aims too: {aimed}");
    assert!(cup.transform_point3(Vec3::Y * 0.5).distance(hand) < 1e-4, "and holds its cup");
    assert_eq!(stage.weights("rider")[JAW], 0.6);
    let gaze = ahead(&mut stage, "rider").1;
    stage.show(&scene(alone));
    assert!(gaze.angle_between(ahead(&mut stage, "rider").1) > 0.05, "its score still turns the head");
    let mut fixed = all;
    fixed["b"]["score"] = look(json!(at.to_array()), 0.);
    stage.show(&scene(fixed));
    for (shape, weight) in stage.weights("b") {
        assert!((weight - seen[&shape]).abs() < 1e-4, "{shape}: {weight} {}", seen[&shape]);
    }
}

#[test]
fn eyes_find_a_hidden_prop_in_a_hand() {
    let look = |at: Value| json!({"data": {"version": 3, "look": [{"frame": 0, "at": at, "head": 1}]}});
    // The holder stands to the left of the actor. The cup is far away until the socket takes it.
    let all = |at: Value, visible: bool, holder_visible: bool| {
        let cup = json!({"id": "cup", "assetId": "BOX", "visible": visible, "transform": {"pos": [-9, 9, 9], "rot": [0, 0, 0], "scale": [0.1, 0.1, 0.1]}});
        let holder = json!({"id": "b", "assetId": "F", "visible": holder_visible, "sockets": [{"joint": "hand.L", "placementId": "cup"}],
            "transform": {"pos": [1.5, 0, 1], "rot": [0, 0, 0], "scale": [1, 1, 1]}});
        json!({"a": {"id": "a", "assetId": "F", "score": look(at)}, "b": holder, "cup": cup})
    };
    let mut stage = Stage::new();
    let mut seen = |scene_of: Value| {
        stage.show(&scene(scene_of));
        (ahead(&mut stage, "a"), stage.weights("a"))
    };
    let shown = seen(all(json!({"prop": "b"}), true, true));
    assert!(shown.0.1.x > 0.3, "{}", shown.0.1);
    assert_eq!(seen(all(json!({"prop": "b"}), false, true)), shown, "hidden prop");
    assert_eq!(seen(all(json!({"prop": "b"}), false, false)), shown, "hidden prop of a hidden actor");
    // The same for what the actor itself holds.
    let own = |visible: bool| {
        let mut all = all(json!("prop"), visible, true);
        all["a"]["sockets"] = all["b"].as_object_mut().unwrap().remove("sockets").unwrap();
        all
    };
    let shown = seen(own(true));
    assert!(shown.0.1.x > 0.3, "its arms are out to the sides: {}", shown.0.1);
    assert_eq!(seen(own(false)), shown, "own hidden prop");
}

#[test]
fn a_thing_on_a_mouth_follows_speech() {
    let mut stage = Stage::new();
    let mut s = scene(json!({
        "a": {"id": "a", "assetId": "F", "poseOrAnim": "yawn", "sockets": [{"joint": "Bip01 MJaw", "placementId": "pipe"}],
            "score": {"data": {"visemes": [{"startSec": 0, "endSec": 1, "viseme": "PP", "weight": 1}]}}},
        "pipe": {"id": "pipe", "assetId": "BOX"}
    }));
    let pose = json!({"id": "yawn", "label": "yawn", "nodeRotations": {"Bip01 MJaw": Quat::from_rotation_z(0.6).to_array()}});
    s = reconcile(&s, Diff::UpsertPose { asset_id: "F".into(), pose: serde_json::from_value(pose).unwrap() }).unwrap().0;
    stage.show(&s);
    let (jaw, pipe) = (stage.node("a", "Bip01 MJaw"), stage.root("pipe"));
    let turn = |e| stage.matrix(e).to_scale_rotation_translation().1;
    assert!(turn(jaw).angle_between(turn(pipe)) < 1e-3, "the speech put the jaw back, and the pipe with it");
}

#[test]
fn a_look_at_constraint_keeps_the_head_and_the_eyes_still_move() {
    let score = json!({"version": 3, "look": [{"frame": 0, "at": [2, 1.6, 2], "head": 1}]});
    let head = |stage: &mut Stage, look: Value, score: Option<&Value>| {
        let mut p = json!({"id": "a", "assetId": "F", "lookAt": look});
        if let Some(score) = score {
            p["score"] = json!({"data": score});
        }
        stage.show(&scene(json!({"a": p})));
        (ahead(stage, "a").1, stage.weights("a"))
    };
    let mut stage = Stage::new();
    let look = json!({"target": [-1, 1.6, 2]});
    let (alone, _) = head(&mut stage, look.clone(), None);
    let (both, eyes) = head(&mut stage, look, Some(&score));
    assert!(alone.distance(both) < 1e-5, "{alone} {both}");
    assert!(eyes["AK_15_EyeLookOutLeft"] > 0.5, "{eyes:?}");
    assert!(head(&mut stage, Value::Null, Some(&score)).0.x > 0.3);
}

#[test]
fn a_score_that_the_model_refuses_names_the_placement_and_the_reason() {
    let mut stage = Stage::new();
    // Both names play the same channel on this avatar, which only the model can tell.
    stage.project(&scene(actor(json!({"tracks": {JAW: [[0, 1]], "JawOpen": [[0, 0.5]]}}))));
    let error = stage.settle().unwrap_err().to_string();
    assert!(error.contains("placement `a`: score: track JawOpen: another track plays the same channel"), "{error}");
    // The next projection is not affected, and a box with a score is only a box.
    stage.show(&scene(json!({"a": {"id": "a", "assetId": "BOX", "score": {"data": {"tracks": {"happy": [[0, 1]]}}}}})));
}

#[test]
fn the_live_view_follows_a_score_its_target_and_the_camera() {
    use ragatta_runtime::live::apply_effects;
    let look = |at: Value| json!({"data": {"version": 3, "look": [{"frame": 0, "at": at, "head": 1}]}});
    let lamp = json!({"id": "lamp", "assetId": "BOX", "transform": {"pos": [1, 1.6, 1], "rot": [0, 0, 0], "scale": [0.1, 0.1, 0.1]}});
    let mut state = scene(json!({"a": {"id": "a", "assetId": "F", "score": look(json!({"object": "lamp"}))}, "lamp": lamp}));
    let mut stage = Stage::new();
    let edit = |stage: &mut Stage, state: &mut AppState, diff: Diff| {
        let (next, effects) = reconcile(state, diff).unwrap();
        *state = next;
        apply_effects(stage.app.world_mut(), &mut stage.resident, state, &effects).unwrap();
        stage.settle().unwrap();
        let live = (ahead(stage, "a"), stage.weights("a"));
        let mut fresh = Stage::new();
        fresh.show(state);
        assert_eq!(live, (ahead(&mut fresh, "a"), fresh.weights("a")), "as if it was drawn from nothing");
        live.0.1
    };
    // The live world starts with its first edit.
    let id = || ("S".to_owned(), "lamp".to_owned());
    let moved = |x: f32| ragatta_core::Transform3D { pos: [x, 1.6, 1.], scale: [0.1; 3], ..Default::default() };
    let left = edit(&mut stage, &mut state, Diff::UpdateTransform { scene_id: id().0, placement_id: id().1, transform: moved(1.5) });
    let right = edit(&mut stage, &mut state, Diff::UpdateTransform { scene_id: id().0, placement_id: id().1, transform: moved(-1.) });
    assert!(left.x > 0.3 && right.x < -0.3, "{left} {right}");
    // A target that goes takes the look with it.
    let away = edit(&mut stage, &mut state, Diff::RemovePlacement { scene_id: id().0, placement_id: id().1 });
    assert!(away.x.abs() < 1e-3, "{away}");
    let score = Some(serde_json::from_value(look(json!("camera"))).unwrap());
    edit(&mut stage, &mut state, Diff::SetScore { scene_id: "S".into(), placement_id: "a".into(), score });
    let camera = ragatta_core::CameraDef { pos: [3., 1.6, 3.], ..state.active_camera.clone() };
    assert!(edit(&mut stage, &mut state, Diff::SetActiveCamera { camera }).x > 0.3, "the actor follows the camera");
}
