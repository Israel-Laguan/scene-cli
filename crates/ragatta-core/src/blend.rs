//! `pose` beats: another pose or clip from a frame of a cut on, with a fade from what the placement showed until then.
//! Only shared poses and clips can fade, because they name their joints the same way for every model.
//!
//! The mixed pose becomes a shared pose of the evaluated frame, which the renderer shows like any other. What comes after a pose
//! (variation, scores, lookAt, contacts, face weights) therefore comes after the mix, and nothing is kept from frame to frame.

use crate::beat::KnownBeat;
use crate::canonical::{CANONICAL_POSE_PREFIX, CanonicalPose, parse_canonical_clip_id, parse_canonical_pose_id};
use crate::diff::ReconcileError;
use crate::model::{AssetDef, AssetId, SceneDoc};
use crate::playback::smooth;
use glam::{Quat, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// `weight` of the way from `a` to `b`. Each joint takes the short way. A joint that one of them does not name is straight there,
/// as the renderer has it.
pub fn mix(a: &CanonicalPose, b: &CanonicalPose, weight: f32) -> CanonicalPose {
    let turn = |p: &CanonicalPose, bone| p.rotations.get(bone).map_or(Quat::IDENTITY, |q| Quat::from_array(*q).normalize());
    let bones: BTreeSet<_> = a.rotations.keys().chain(b.rotations.keys()).collect();
    let root = Vec3::from(a.root_translation_hip_units).lerp(Vec3::from(b.root_translation_hip_units), weight);
    CanonicalPose {
        rotations: bones.into_iter().map(|bone| (*bone, turn(a, bone).slerp(turn(b, bone), weight).normalize().to_array())).collect(),
        root_translation_hip_units: root.to_array(),
        ..Default::default()
    }
}

/// The joints of a shared selection after `sec` seconds, or why it cannot fade.
fn joints(scene: &SceneDoc, asset: &AssetDef, selection: Option<&str>, sec: f32) -> Result<CanonicalPose, String> {
    let name = selection.ok_or("a placement without a pose cannot fade")?;
    let named = scene.pose(asset, name);
    if named.is_some_and(|p| {
        let own = p.legacy_euler.is_empty() && p.rotations.is_empty() && p.node_rotations.is_empty() && p.keys.is_empty();
        !own || p.root_offset != [0.0; 3]
    }) {
        return Err(format!("`{name}` has keys, bone overrides or a rootOffset, which cannot fade yet"));
    }
    let source = named.map_or(Some(name), |p| p.source_clip.as_deref()).unwrap_or_default();
    if let Some(id) = parse_canonical_clip_id(source) {
        let clip = scene.canonical_clips.get(id).ok_or_else(|| format!("the scene has no shared clip `{id}`"))?;
        return Ok(clip.sample(named.map_or(sec, |p| p.clip_sec(sec, clip.duration_sec))));
    }
    let id = parse_canonical_pose_id(source).ok_or_else(|| format!("`{name}` is not a shared pose or clip, and only those can fade"))?;
    scene.canonical_poses.get(id).cloned().ok_or_else(|| format!("the scene has no shared pose `{id}`"))
}

/// Shows an active `pose` beat. Does nothing for other beats, or when the placement or its model is missing.
pub(crate) fn play(scene: &mut SceneDoc, library: &BTreeMap<AssetId, AssetDef>, beat: &KnownBeat, frame: u32, fps: f32) -> Result<(), ReconcileError> {
    let KnownBeat::Pose { id, start_frame, end_frame, placement_id, pose_or_anim, start_sec, fade_frames, contacts, .. } = beat else { return Ok(()) };
    let Some(p) = scene.placements.get(placement_id).filter(|_| (*start_frame..=*end_frame).contains(&frame)) else { return Ok(()) };
    let Some(asset) = library.get(&p.asset_id) else { return Ok(()) };
    let played = frame - start_frame;
    let sec = start_sec + played as f32 / fps;
    let (mut shown, mut time) = (Some(pose_or_anim.clone()), Some(sec));
    if played < *fade_frames {
        let side = |selection, sec| joints(scene, asset, selection, sec).map_err(|e| ReconcileError::Invalid(format!("beat `{id}`: {e}")));
        let (from, to) = (side(p.pose_or_anim.as_deref(), p.anim_time_sec.unwrap_or(0.0))?, side(Some(pose_or_anim.as_str()), sec)?);
        if played == 0 {
            (shown, time) = (p.pose_or_anim.clone(), p.anim_time_sec); // Still the old pose, to the bit.
        } else {
            // NUL, so that it is no pose of the scene.
            let name = format!("\0{placement_id}");
            (shown, time) = (Some(format!("{CANONICAL_POSE_PREFIX}{name}")), None);
            scene.canonical_poses.insert(name, mix(&from, &to, smooth(played as f32 / *fade_frames as f32)));
        }
    }
    if let Some(p) = scene.placements.get_mut(placement_id) {
        (p.pose_or_anim, p.anim_time_sec) = (shown, time);
        if let Some(contacts) = contacts {
            p.contacts.clone_from(contacts);
        }
    }
    Ok(())
}
