//! Bodies, garments and sockets by the models' own tags, checked against the joints that were really loaded.

#[path = "common/body.rs"]
mod body;
#[path = "common/world.rs"]
mod world;

use bevy::math::{Quat, Vec3};
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;
use body::{Model, body, garment};
use ragatta_core::{AppState, AssetDef, state_at};
use ragatta_runtime::bevy;
use serde_json::{Value, json};
use std::path::PathBuf;
use tempfile::TempDir;
use world::{Stage, asset, state};

struct Wardrobe {
    dir: TempDir,
}

impl Wardrobe {
    fn new() -> Self {
        Self { dir: tempfile::tempdir().unwrap() }
    }
    fn write(&self, name: &str, model: Model) -> PathBuf {
        model.write(&self.dir.path().join(format!("{name}.gltf")))
    }
    /// A body with a garment to choose in each slot, or none.
    fn body(&self, id: &str, model: Model, garments: &[(&str, &str, &PathBuf)]) -> AssetDef {
        let mut a = asset(id, &self.write(id, model));
        let provenance = json!({"author": "A", "sourceUrl": "u", "version": "1", "license": "CC0-1.0"});
        let mut slots = json!({"hands": {"variants": {"any": {"kind": "node", "node": "none", "provenance": provenance}}}});
        for (slot, variant, file) in garments {
            slots[slot]["variants"][variant] = json!({"kind": "skin", "sourceUri": file, "provenance": provenance});
        }
        a.assembly = Some(serde_json::from_value(json!({"skeleton": "il_teatrino_humanoid_v1", "slots": slots})).unwrap());
        a
    }
}

fn worn(asset: &str, choices: Value) -> Value {
    json!({"placements": {"a": {"id": "a", "assetId": asset, "assemblyChoices": choices}}})
}

fn seen(stage: &mut Stage) -> Vec<&'static str> {
    let names = ["body_torso", "body_head", "body_upper_legs", "body_hands", "body_hands_fingers"];
    names
        .into_iter()
        .filter(|n| {
            let e = stage.node("a", n);
            stage.shown(e)
        })
        .collect()
}

/// Every joint that a mesh follows is alive and belongs to the body, not to the garment's own file.
fn bound(stage: &mut Stage) -> usize {
    let (root, spine) = (stage.root("a"), stage.node("a", "spine"));
    let world = stage.app.world();
    let skins: Vec<_> = stage.under(root).into_iter().filter_map(|e| world.get::<SkinnedMesh>(e)).collect();
    for skin in &skins {
        assert_eq!(skin.joints[1], spine, "bound to another skeleton");
        assert!(skin.joints.iter().all(|j| world.get_entity(*j).is_ok()), "bound to a joint that is gone");
    }
    skins.len()
}

#[test]
fn a_garment_hides_what_its_tag_names_and_gives_it_back() {
    let w = Wardrobe::new();
    let (jacket, vest) = (w.write("jacket", garment("top", "jacket", &["torso", "wings"])), w.write("vest", garment("top", "vest", &[])));
    let trousers = w.write("trousers", garment("bottom", "trousers", &["upper_legs"]));
    let assets = |clothes: &[(&str, &str, &PathBuf)]| [w.body("B", body(), clothes)];
    let mut stage = Stage::new();
    let naked = state(assets(&[]), worn("B", json!({})));
    let both = [("top", "jacket", &jacket), ("top", "vest", &vest), ("bottom", "trousers", &trousers)];
    let dressed = state(assets(&both), worn("B", json!({"top": "jacket"})));
    let light = state(assets(&both), worn("B", json!({"top": "vest"})));

    stage.show(&naked);
    assert_eq!((seen(&mut stage), bound(&mut stage)), (vec!["body_torso", "body_head", "body_upper_legs", "body_hands"], 5));
    // `wings` is a claim about a region that this body does not have.
    stage.show(&dressed);
    assert_eq!((seen(&mut stage), bound(&mut stage)), (vec!["body_head", "body_hands"], 7));
    stage.show(&light);
    assert_eq!((seen(&mut stage), bound(&mut stage)), (vec!["body_torso", "body_head", "body_hands"], 7));
    stage.show(&naked);
    assert_eq!((seen(&mut stage), bound(&mut stage)), (vec!["body_torso", "body_head", "body_upper_legs", "body_hands"], 5));
}

#[test]
fn a_garment_for_another_body_is_refused_whatever_its_tag_says() {
    let w = Wardrobe::new();
    let large = w.write("large", Model { size: 1.1, ..garment("top", "large", &["torso"]) });
    let alien = w.write("alien", Model { spine: "spine_01", ..garment("top", "alien", &["torso"]) });
    // Within a thousandth it is the same skeleton.
    let close = w.write("close", Model { size: 1.0005, ..garment("top", "close", &["torso"]) });
    let a = w.body("B", body(), &[("top", "large", &large), ("top", "alien", &alien), ("top", "close", &close)]);
    let mut stage = Stage::new();
    for (choice, reason) in [("large", "inverse bind pose mismatch"), ("alien", "missing base joint `spine_01`")] {
        stage.project(&state([a.clone()], worn("B", json!({"top": choice}))));
        let error = stage.settle().unwrap_err().to_string();
        assert!(error.contains(reason), "{error}");
        assert_eq!((seen(&mut stage).contains(&"body_torso"), bound(&mut stage)), (true, 5), "nothing of it stays, and it hides nothing");
    }
    stage.show(&state([a], worn("B", json!({"top": "close"}))));
    assert_eq!((seen(&mut stage).contains(&"body_torso"), bound(&mut stage)), (false, 6));
}

#[test]
fn a_body_can_be_replaced_at_any_step_while_its_parts_load() {
    let w = Wardrobe::new();
    let (small, tall) = (w.write("small", garment("top", "x", &["torso"])), w.write("tall", Model { size: 1.2, ..garment("top", "x", &["head"]) }));
    let assets = || [w.body("B", body(), &[("top", "x", &small)]), w.body("C", Model { size: 1.2, ..body() }, &[("top", "x", &tall)])];
    let (first, second) = (state(assets(), worn("B", json!({}))), state(assets(), worn("C", json!({}))));
    let mut whole = 0;
    for steps in 0..60 {
        // Nothing is resident in a new world, so the parts arrive in any order.
        let mut stage = Stage::new();
        stage.project(&first);
        for _ in 0..steps {
            whole += usize::from(stage.step().unwrap());
        }
        stage.show(&second);
        assert_eq!((seen(&mut stage), bound(&mut stage)), (vec!["body_torso", "body_upper_legs", "body_hands"], 6), "after {steps} steps");
        let head = stage.node("a", "head");
        assert!((stage.matrix(head).w_axis.y - 1.92).abs() < 1e-4, "the new body stands there");
        let roots = stage.app.world_mut().query::<&ragatta_runtime::live::Placed>().iter(stage.app.world()).count();
        assert_eq!(roots, 1);
    }
    assert!(whole > 0, "some of them were replaced after they were complete");
}

#[test]
fn a_reloaded_file_gets_its_pose_and_garments_again() {
    let w = Wardrobe::new();
    let jacket = w.write("jacket", garment("top", "jacket", &["torso"]));
    let mut a = w.body("B", body(), &[("top", "jacket", &jacket)]);
    a.poses.insert(
        "bow".into(),
        serde_json::from_value(json!({"id": "bow", "label": "bow", "nodeRotations": {"spine": Quat::from_rotation_x(0.5).to_array()}})).unwrap(),
    );
    let mut scene = worn("B", json!({}));
    scene["placements"]["a"]["poseOrAnim"] = json!("bow");
    scene["placements"]["a"]["aimAt"] = json!({"joint": "forearm.L", "target": [0.7, 3, 0], "axis": "+X"});
    let s = state([a], scene);
    let mut stage = Stage::new();
    stage.show(&s);
    let bent = |stage: &mut Stage| {
        let (e, arm) = (stage.node("a", "spine"), stage.node("a", "forearm.L"));
        let turn = |e| stage.app.world().get::<Transform>(e).unwrap().rotation;
        (e, [turn(e), turn(arm)])
    };
    let before = bent(&mut stage);
    assert!(before.1[1].angle_between(Quat::IDENTITY) > 0.5, "the constraint turns the arm");
    // Bevy ignores changes in the first updates after a file was loaded.
    for _ in 0..5 {
        stage.app.update();
    }
    // What the asset server reports after it loaded a file again: Bevy spawns the scene anew under the same root.
    let root = stage.root("a");
    let id = stage.app.world().get::<bevy::world_serialization::WorldAssetRoot>(root).unwrap().0.id();
    let mut scenes = stage.app.world_mut().resource_mut::<Assets<bevy::world_serialization::WorldAsset>>();
    scenes.get_mut(id).unwrap().into_inner();
    for _ in 0..5 {
        stage.app.update();
    }
    assert!(stage.app.world().get_entity(before.0).is_err(), "the scene was not spawned again");
    stage.settle().unwrap();
    let after = bent(&mut stage);
    assert!(after.0 != before.0 && after.1 == before.1, "{after:?}");
    assert_eq!((bound(&mut stage), seen(&mut stage).contains(&"body_torso")), (6, false));
}

#[test]
fn a_prop_sits_in_the_models_own_socket_after_every_pose() {
    let w = Wardrobe::new();
    let mut a = asset("B", &w.write("B", Model { size: 0.5, ..body() }));
    assert_eq!(a.model_sockets.keys().collect::<Vec<_>>(), ["hand_r", "head_top"], "`tail` has no joint in this file");
    a.poses.insert("up".into(), serde_json::from_value(json!({"id": "up", "label": "up", "boneOverrides": {"forearm.R": [0, 0, -90]}})).unwrap());
    let cube: AssetDef = serde_json::from_value(json!({"id": "BOX", "name": "box", "sourceUri": "builtin:box"})).unwrap();
    let mut stage = Stage::new();
    let mut held = |pose: Value, scale: f32, offset: Value| {
        let scene = json!({"placements": {
            "a": {"id": "a", "assetId": "B", "poseOrAnim": pose, "transform": {"pos": [1, 0, 0], "rot": [0, 0, 0], "scale": [scale, scale, scale]},
                "sockets": [{"joint": "hand_r", "placementId": "prop", "offsetM": offset}]},
            "prop": {"id": "prop", "assetId": "BOX", "transform": {"pos": [0, 0, 0], "rot": [0, 0, 0], "scale": [0.2, 0.2, 0.2]}}}});
        stage.show(&state([a.clone(), cube.clone()], scene));
        let (hand, prop) = (stage.node("a", "hand.R"), stage.root("prop"));
        let (size, turn, at) = stage.matrix(prop).to_scale_rotation_translation();
        let expected = stage.matrix(hand).transform_point3(Vec3::new(-0.05, 0., 0.02));
        (at, expected, size.x, turn)
    };
    let (at, expected, size, _) = held(Value::Null, 1., json!([0, 0, 0]));
    assert!(at.distance(expected) < 1e-5 && at.distance(Vec3::new(1. - 0.35 - 0.05, 0.725, 0.02)) < 1e-5, "{at}");
    assert!((size - 0.1).abs() < 1e-6, "half the size, as the tag says for these hands");
    let (up, expected, _, turn) = held(json!("up"), 1., json!([0, 0, 0]));
    assert!(up.distance(expected) < 1e-5 && up.y > 0.8 && turn.angle_between(Quat::from_rotation_z(-90f32.to_radians())) < 1e-3, "{up}");
    // A larger actor has a larger hand. The placement's own offset stays in metres.
    let (large, expected, size, _) = held(Value::Null, 2., json!([0, 0.1, 0]));
    assert!(large.distance(expected + Vec3::Y * 0.1) < 1e-5 && (size - 0.2).abs() < 1e-6, "{large} {size}");
}

#[test]
fn sizes_and_chains_of_sockets_survive_a_reload() {
    let w = Wardrobe::new();
    let mut a = asset("B", &w.write("B", body()));
    a.poses.insert("up".into(), serde_json::from_value(json!({"id": "up", "label": "up", "boneOverrides": {"forearm.R": [0, 0, -90]}})).unwrap());
    // The same body from another file, so that only one of them loads again.
    let doll = asset("D", &w.write("D", body()));
    let head = doll.rig_profile.as_ref().unwrap().head_size_m;
    let cube: AssetDef = serde_json::from_value(json!({"id": "BOX", "name": "box", "sourceUri": "builtin:box"})).unwrap();
    let s = state(
        [a, doll, cube],
        json!({"placements": {
        "a": {"id": "a", "assetId": "B", "poseOrAnim": "up", "sockets": [{"joint": "hand_r", "placementId": "doll"}]},
        "doll": {"id": "doll", "assetId": "D", "sockets": [{"joint": "head", "placementId": "hat", "offsetMode": "headSize", "offsetM": [0, 1, 0]}]},
        "hat": {"id": "hat", "assetId": "BOX"}}}),
    );
    let mut stage = Stage::new();
    stage.show(&s);
    let hat = |stage: &mut Stage| {
        let (joint, hat) = (stage.node("doll", "head"), stage.root("hat"));
        let (joint, hat) = (stage.matrix(joint).w_axis.truncate(), stage.matrix(hat).w_axis.truncate());
        (hat, (hat.distance(joint) - head * 0.5).abs())
    };
    let (at, away) = hat(&mut stage);
    assert!(away < 1e-4, "the doll has half its size, and so has its head: {away}");
    // The first body comes back without its pose for a moment, and everything on it has to follow twice.
    for _ in 0..5 {
        stage.app.update();
    }
    let (root, doll) = (stage.root("a"), stage.root("doll"));
    stage.app.world_mut().get_mut::<Transform>(doll).unwrap().translation = Vec3::ZERO;
    let id = stage.app.world().get::<bevy::world_serialization::WorldAssetRoot>(root).unwrap().0.id();
    stage.app.world_mut().resource_mut::<Assets<bevy::world_serialization::WorldAsset>>().get_mut(id).unwrap().into_inner();
    let hats = stage.root("hat");
    stage.app.world_mut().get_mut::<Transform>(hats).unwrap().translation = Vec3::ZERO;
    for _ in 0..5 {
        stage.app.update();
    }
    stage.settle().unwrap();
    let (again, away) = hat(&mut stage);
    assert!(again.distance(at) < 1e-4 && away < 1e-4, "{again} instead of {at}");
}

#[test]
fn one_pair_of_hands_shows_and_a_slot_can_choose_the_other() {
    let w = Wardrobe::new();
    let gloves = w.write("gloves", garment("top", "gloves", &["hands"]));
    let mut a = w.body("B", body(), &[]);
    let hands = |stage: &mut Stage, a: &AssetDef, choices: Value| {
        stage.show(&state([a.clone()], worn("B", choices)));
        seen(stage).into_iter().filter(|n| n.contains("hands")).collect::<Vec<_>>()
    };
    let mut stage = Stage::new();
    assert_eq!(hands(&mut stage, &a, json!({})), ["body_hands"]);
    let provenance = json!({"author": "A", "sourceUrl": "u", "version": "1", "license": "CC0-1.0"});
    let node = |name: &str| json!({"kind": "node", "node": name, "provenance": provenance});
    let slots =
        json!({"skeleton": "il_teatrino_humanoid_v1", "slots": {"hands": {"variants": {"fingers": node("body_hands_fingers"), "simple": node("body_hands")}}}});
    a.assembly = Some(serde_json::from_value(slots).unwrap());
    assert_eq!(hands(&mut stage, &a, json!({})), ["body_hands_fingers"]);
    assert_eq!(hands(&mut stage, &a, json!({"hands": "simple"})), ["body_hands"]);
    let covered = w.body("B", body(), &[("top", "gloves", &gloves)]);
    assert!(hands(&mut stage, &covered, json!({})).is_empty());
    // A model without the tag keeps both, as before.
    let plain = Model { tag: json!({}), ..body() };
    let mut plain = w.body("P", plain, &[]);
    plain.id = "B".into();
    assert_eq!(hands(&mut stage, &plain, json!({})), ["body_hands", "body_hands_fingers"]);
}

#[test]
fn a_dressed_body_takes_a_shared_pose_at_every_frame() {
    let w = Wardrobe::new();
    let jacket = w.write("jacket", garment("top", "jacket", &["torso"]));
    let a = w.body("B", body(), &[("top", "jacket", &jacket)]);
    let camera = json!({"pos": [0, 1, 3], "target": [0, 1, 0], "focalLengthMm": 50});
    let mut scene = worn("B", json!({}));
    scene["placements"]["a"]["poseOrAnim"] = json!("canonical:pose/wave");
    scene["canonicalPoses"] = json!({"wave": {"id": "wave", "label": "wave", "rotations": {"upper_arm.L": Quat::from_rotation_z(1.).to_array()}}});
    scene["cuts"] =
        json!([{"id": "c", "order": 1, "name": "c", "durationFrames": 3, "deterministicSeed": 0, "start": {"camera": camera}, "end": {"camera": camera}}]);
    let s: AppState = state([a], scene);
    let mut stage = Stage::new();
    for frame in [2, 0] {
        stage.show(&state_at(&s, "c", frame).unwrap());
        let (arm, hand) = (stage.node("a", "upper_arm.L"), stage.node("a", "hand.L"));
        let way = (stage.matrix(hand).w_axis - stage.matrix(arm).w_axis).truncate().normalize();
        assert!(way.distance(Quat::from_rotation_z(1.) * Vec3::X) < 1e-4, "{way}");
        assert_eq!(bound(&mut stage), 6);
    }
}

#[test]
fn a_character_with_its_own_proportions_keeps_what_the_tag_says() {
    let w = Wardrobe::new();
    let jacket = w.write("jacket", garment("top", "jacket", &["torso"]));
    let a = w.body("B", body(), &[("top", "jacket", &jacket)]);
    let mut scene = worn("B", json!({}));
    scene["placements"]["a"]["characterId"] = json!("tall");
    scene["characterOverrides"] = json!({"tall": {"id": "tall", "assetId": "B", "proportions": {"height": 1.2, "arms": 1.0, "legs": 1.0}}});
    let mut s = state([a], scene);
    let blobs = ragatta_capture::blob::BlobStore::open(w.dir.path().join("blobs")).unwrap();
    ragatta_capture::character::prepare(&mut s, &blobs).unwrap();
    assert!(s.compiled.contains_key("a"), "the model was made anew for this character");
    let mut stage = Stage::new();
    stage.show(&s);
    assert_eq!((seen(&mut stage), bound(&mut stage)), (vec!["body_head", "body_upper_legs", "body_hands"], 6));
    let head = stage.node("a", "head");
    assert!((stage.matrix(head).w_axis.y - 1.92).abs() < 0.01, "{}", stage.matrix(head).w_axis);
}

#[test]
fn a_broken_file_is_reported_while_another_model_waits_for_good() {
    let w = Wardrobe::new();
    let mut lacks = asset("A", &w.write("A", body()));
    lacks.source_node = Some("nobody".into());
    let file = w.write("B", body());
    let broken = asset("B", &file);
    std::fs::remove_file(&file).unwrap();
    let mut stage = Stage::new();
    stage.project(&state([lacks, broken], json!({"placements": {"a": {"id": "a", "assetId": "A"}, "b": {"id": "b", "assetId": "B"}}})));
    let error = stage.settle().unwrap_err().to_string();
    assert!(error.contains("B.gltf"), "{error}");
    assert!(!stage.step().unwrap(), "the other one still waits");
}

#[test]
fn a_sprite_faces_the_live_camera_after_another_model_is_loaded_again() {
    let w = Wardrobe::new();
    let sprite: AssetDef = serde_json::from_value(json!({"id": "FX", "name": "fx", "sourceUri": "builtin:sprite", "pivot": [0, -0.3, 0]})).unwrap();
    let s = state([asset("B", &w.write("B", body())), sprite], json!({"placements": {"a": {"id": "a", "assetId": "B"}, "fx": {"id": "fx", "assetId": "FX"}}}));
    let mut stage = Stage::new();
    stage.show(&s);
    let camera = ragatta_core::CameraDef { pos: [3., 2., 1.], ..s.active_camera.clone() };
    let faced = |stage: &mut Stage| {
        ragatta_runtime::live::face_sprites(stage.app.world_mut(), &camera);
        let fx = stage.root("fx");
        stage.matrix(fx)
    };
    let before = faced(&mut stage);
    for _ in 0..5 {
        stage.app.update();
    }
    let root = stage.root("a");
    let id = stage.app.world().get::<bevy::world_serialization::WorldAssetRoot>(root).unwrap().0.id();
    stage.app.world_mut().resource_mut::<Assets<bevy::world_serialization::WorldAsset>>().get_mut(id).unwrap().into_inner();
    for _ in 0..5 {
        stage.app.update();
    }
    stage.settle().unwrap();
    assert!(faced(&mut stage).abs_diff_eq(before, 1e-5));
}
