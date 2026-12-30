//! What the tag of a loaded model says about it, and what the loaded rig really does. A tag is a claim: nothing here acts on a
//! name that the spawned scene does not have.

use super::*;
use bevy::gltf::{GltfExtras, GltfSceneExtras};
use il_teatrino_model::tag::{self, IlTeatrinoTag};
use ragatta_core::{CanonicalPose, FkCheckReport, RigProfile};

/// Largest error between a bone and the shared pose that still counts as the same pose, in degrees.
const POSE_THRESHOLD_DEG: f32 = 1.0;

/// How well a placement's rig takes the shared pose or clip that it plays.
#[derive(Component)]
pub(super) struct PoseAccuracy(pub(super) FkCheckReport);

fn extras<'a>(world: &'a World, entities: &'a [Entity]) -> (impl Iterator<Item = &'a str>, impl Iterator<Item = &'a str>) {
    let scenes = entities.iter().filter_map(|&e| Some(world.get::<GltfSceneExtras>(e)?.value.as_str()));
    let nodes = entities.iter().filter_map(|&e| Some(world.get::<GltfExtras>(e)?.value.as_str()));
    (scenes, nodes)
}

/// What the tag of the body among `entities` calls its joints and shapes. None without the tag of a humanoid.
pub(super) fn body(world: &World, entities: &[Entity]) -> Option<il_teatrino_model::rig::RigProfile> {
    let (scenes, nodes) = extras(world, entities);
    let (found, _, value) = tag::actor_tag(scenes, nodes)?;
    matches!(found, IlTeatrinoTag::CanonicalHumanoid { .. }).then(|| il_teatrino_model::rig::RigProfile::from_tag(&value).unwrap_or_default())
}

/// The regions of a body that a garment covers.
pub(super) fn covered(world: &World, entities: &[Entity]) -> Vec<String> {
    let (scenes, nodes) = extras(world, entities);
    let found = scenes.chain(nodes).find_map(|raw| match tag::parse_extras_json(raw) {
        Some(IlTeatrinoTag::Garment { hide_body_regions, .. }) => Some(hide_body_regions),
        _ => None,
    });
    found.unwrap_or_default()
}

/// Compare the joints with the shared pose that was just put on them, before anything else turns them.
pub(super) fn measure_pose(world: &mut World, root: Entity, entities: &[Entity], pose: &CanonicalPose, profile: &RigProfile) {
    let from_root = world_matrix(world, root).inverse();
    let report = profile.fk_report(pose, POSE_THRESHOLD_DEG, |bone| {
        let e = entities.iter().copied().find(|&e| world.get::<Name>(e).is_some_and(|n| n.as_str() == bone.node_name))?;
        Some((from_root * world_matrix(world, e)).to_scale_rotation_translation().1)
    });
    world.entity_mut(root).insert(PoseAccuracy(report));
}
