//! What the tag of a loaded model says about it, and what the loaded rig really does. A tag is a claim: nothing here acts on a
//! name that the spawned scene does not have.

use super::*;
use bevy::gltf::{GltfExtras, GltfSceneExtras};
use il_teatrino_model::tag::{self, IlTeatrinoTag};
use ragatta_capture::tree::{Model, Tree};
use ragatta_core::{CanonicalPose, FkCheckReport, RigProfile};

/// Largest error between a bone and the shared pose that still counts as the same pose, in degrees.
const POSE_THRESHOLD_DEG: f32 = 1.0;

/// What the tag of a model calls its joints and shapes. None without the tag of a humanoid.
pub(super) fn body(model: &Model) -> Option<il_teatrino_model::rig::RigProfile> {
    let (found, _, value) = tag::actor_tag(model.extras.as_deref(), model.nodes.iter().filter_map(|n| n.extras.as_deref()))?;
    matches!(found, IlTeatrinoTag::CanonicalHumanoid { .. }).then(|| il_teatrino_model::rig::RigProfile::from_tag(&value).unwrap_or_default())
}

/// The regions of a body that a garment covers.
pub(super) fn covered(world: &World, entities: &[Entity]) -> Vec<String> {
    let scenes = entities.iter().filter_map(|&e| Some(world.get::<GltfSceneExtras>(e)?.value.as_str()));
    let nodes = entities.iter().filter_map(|&e| Some(world.get::<GltfExtras>(e)?.value.as_str()));
    let found = scenes.chain(nodes).find_map(|raw| match tag::parse_extras_json(raw) {
        Some(IlTeatrinoTag::Garment { hide_body_regions, .. }) => Some(hide_body_regions),
        _ => None,
    });
    found.unwrap_or_default()
}

/// Compare the joints with the shared pose that was just put on them, before anything else turns them.
pub(super) fn measure_pose(tree: &Tree, pose: &CanonicalPose, profile: &RigProfile) -> FkCheckReport {
    let from_root = tree.world(0).inverse();
    profile.fk_report(pose, POSE_THRESHOLD_DEG, |bone| {
        let node = tree.model.find(&bone.node_name)?;
        Some((from_root * tree.world(node)).to_scale_rotation_translation().1)
    })
}
