//! Feet that a shared pose does not name stay as the model has them at rest (issue #57).

use bevy::mesh::VertexAttributeValues as Attr;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use ragatta_core::{AssetDef, CanonicalBone, CanonicalClip, CanonicalPose, SceneDoc, load_library_file, load_scene_file, state_at};
use ragatta_runtime::bevy;
use serde_json::json;
use std::path::Path;

mod common {
    pub mod world;
}
use common::world::{ROOT, Stage, state};

const FEET: [CanonicalBone; 2] = [CanonicalBone::LeftFoot, CanonicalBone::RightFoot];

/// A model of the test library with its stored rig profile.
fn model(id: &str) -> AssetDef {
    let library = load_library_file(&Path::new(ROOT).join("assets/test/test-library.json")).unwrap();
    library.into_iter().find(|a| a.id == id).unwrap()
}

/// The points of the skin that mostly follow a joint or what hangs on it.
fn skin(stage: &mut Stage, id: &str, joint: &str) -> Vec<Vec3> {
    let top = stage.node(id, joint);
    let foot = stage.under(top);
    let root = stage.root(id);
    let world = stage.app.world();
    let mut out = vec![];
    for e in stage.under(root) {
        let (Some(mesh), Some(skin)) = (world.get::<Mesh3d>(e), world.get::<SkinnedMesh>(e)) else { continue };
        let mesh = world.resource::<Assets<Mesh>>().get(&mesh.0).unwrap();
        let binds = world.resource::<Assets<SkinnedMeshInverseBindposes>>().get(&skin.inverse_bindposes).unwrap();
        let joints: Vec<Mat4> = skin.joints.iter().zip(binds.iter()).map(|(&j, bind)| stage.matrix(j) * *bind).collect();
        let (Some(Attr::Float32x3(places)), Some(Attr::Uint16x4(by)), Some(Attr::Float32x4(weights))) =
            (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX), mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT))
        else {
            panic!("{id}: the skin has other attributes")
        };
        for ((place, by), weights) in places.iter().zip(by).zip(weights) {
            let pulls = || by.iter().map(|j| usize::from(*j)).zip(*weights);
            if pulls().filter(|(j, _)| foot.contains(&skin.joints[*j])).map(|(_, w)| w).sum::<f32>() > 0.5 {
                out.push(pulls().map(|(j, w)| joints[j].transform_point3(Vec3::from(*place)) * w).sum());
            }
        }
    }
    out
}

/// The lowest points of the heel and of the toes: the back and the front third of a foot.
fn sole(points: &[Vec3]) -> [f32; 2] {
    let (back, front) = points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.z), b.max(p.z)));
    let third = (front - back) / 3.0;
    let low = |part: &dyn Fn(f32) -> bool| points.iter().filter(|p| part(p.z)).map(|p| p.y).fold(f32::MAX, f32::min);
    [low(&|z| z < back + third), low(&|z| z > front - third)]
}

#[test]
fn soles_are_flat_on_the_floor_in_a_pose_without_feet() {
    let file = std::fs::read_to_string(Path::new(ROOT).join("assets/poses/stand_idle.json")).unwrap();
    let pose = CanonicalPose::from_s013_json("idle", "idle", &serde_json::from_str(&file).unwrap()).unwrap();
    assert!(FEET.iter().all(|foot| !pose.rotations.contains_key(foot)));
    let mut stage = Stage::new();
    for id in ["TEST-CESIUMMAN", "TEST-RIGGEDFIGURE"] {
        let asset = model(id);
        let feet = FEET.map(|foot| asset.rig_profile.as_ref().unwrap().bones[&foot].node_name.clone());
        let man = json!({"id": "man", "assetId": id, "name": "man", "poseOrAnim": "canonical:pose/idle"});
        stage.show(&state([asset], json!({"canonicalPoses": {"idle": &pose}, "placements": {"man": man}})));
        for foot in feet {
            let [heel, toes] = sole(&skin(&mut stage, "man", &foot));
            println!("{id} {foot}: heel {heel:.4} m, toes {toes:.4} m");
            assert!((heel - toes).abs() < 0.01 && heel.min(toes).abs() < 0.02, "{id} {foot}: heel {heel}, toes {toes}");
        }
    }
}

/// The walk names its feet and the pose does not.
#[test]
fn a_fade_from_a_walk_ends_without_a_jump_of_the_feet() {
    let scene: SceneDoc = load_scene_file(&Path::new(ROOT).join("docs/spikes/walk-to-stand.scene.json")).unwrap();
    let man = model("TEST-CESIUMMAN");
    let rig = man.rig_profile.clone().unwrap();
    let walk: &CanonicalClip = &scene.canonical_clips["walk"];
    for &sec in &walk.sample_times_sec {
        let mut pose = walk.sample(sec);
        rig.rest_feet(&mut pose);
        assert_eq!(pose, walk.sample(sec), "the walk keeps its own feet");
    }

    let state = state([man], serde_json::to_value(&scene).unwrap());
    let mut stage = Stage::new();
    for foot in FEET.map(|foot| rig.bones[&foot].node_name.clone()) {
        // The last frames of the fade, and the first one of the pose alone.
        let turns = [33, 34, 35, 36].map(|frame| {
            stage.show(&state_at(&state, "STOP", frame).unwrap());
            let node = stage.node("man", &foot);
            stage.matrix(node).to_scale_rotation_translation().1
        });
        let steps: Vec<f32> = turns.windows(2).map(|t| t[0].angle_between(t[1]).to_degrees()).collect();
        println!("{foot} turns by {steps:?} degrees in the last frames");
        assert!(steps[2] < 3.0 && steps[2] <= steps[0], "{foot}: {steps:?}");
    }
}
