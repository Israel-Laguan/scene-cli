//! `pose` beats: another pose or clip from a frame of a cut on, with a fade from what the placement showed until then.
//! Only shared poses and clips can fade, because they name their joints the same way for every model.
//!
//! The mixed pose becomes a shared pose of the evaluated frame, which the renderer shows like any other. What comes after a pose
//! (variation, scores, lookAt, contacts, face weights) therefore comes after the mix, and nothing is kept from frame to frame.

use crate::beat::{CutBeat, KnownBeat};
use crate::canonical::{CANONICAL_POSE_PREFIX, CanonicalPose, parse_canonical_clip_id, parse_canonical_pose_id};
use crate::diff::ReconcileError;
use crate::model::{AssetDef, AssetId, CutDef, Placement, PlacementId, SceneDoc};
use crate::playback::smooth;
use glam::{Quat, Vec3};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// `weight` of the way from `a` to `b`. Each joint takes the short way. A joint that one of them does not name is straight there,
/// as the renderer has it. `joints` has already named the feet.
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

/// The joints of a shared selection after `sec` seconds with both feet, or why it cannot fade.
fn joints(scene: &SceneDoc, asset: &AssetDef, selection: Option<&str>, sec: f32) -> Result<CanonicalPose, String> {
    let mut pose = shared(scene, asset, selection, sec)?;
    if let Some(rig) = &asset.rig_profile {
        rig.rest_feet(&mut pose);
    }
    Ok(pose)
}

fn shared(scene: &SceneDoc, asset: &AssetDef, selection: Option<&str>, sec: f32) -> Result<CanonicalPose, String> {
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

/// What a placement shows.
enum Shown {
    /// A pose or clip, and the time of the clip.
    Pose(Option<String>, Option<f32>),
    Mixed(CanonicalPose),
}

/// One placement of a cut, as the scene has it, with the `pose` beats that change it in their order.
struct Track<'a> {
    scene: &'a SceneDoc,
    asset: &'a AssetDef,
    cut: &'a CutDef,
    base: &'a Placement,
    /// The time that the anchors give its clip at this frame, if they do.
    sampled: Option<f32>,
}

impl Track<'_> {
    /// What the anchor and the beats that count at frame `at` show by `frame`, and `part` of a frame later. So an old clip plays on below a fade, also when
    /// its own beat has ended or the cut has gone to its other anchor.
    fn shown(&self, beats: &[&KnownBeat], at: u32, (frame, part): (u32, f32)) -> Result<Shown, ReconcileError> {
        let fps = self.scene.fps.max(1) as f32;
        let active = beats.iter().rposition(|b| (b.range().0..=b.range().1).contains(&at));
        let Some((i, KnownBeat::Pose { id, start_frame, pose_or_anim, start_sec, fade_frames, .. })) = active.map(|i| (i, beats[i])) else {
            let anchor = if crate::sequence::late(self.cut, at) { &self.cut.end } else { &self.cut.start };
            let own = anchor.placements.get(&self.base.id).and_then(|o| o.pose_or_anim.as_ref());
            let pose = own.or(self.base.pose_or_anim.as_ref());
            let plays = pose.is_some_and(|name| self.scene.plays_clip(self.asset, name));
            let time = self.base.anim_time_sec;
            return Ok(Shown::Pose(pose.cloned(), self.sampled.or(if plays { Some(time.unwrap_or(0.0) + (frame as f32 + part) / fps) } else { time })));
        };
        let played = ((frame - start_frame) as f32 + part).max(0.0);
        let sec = start_sec + played / fps;
        if played >= *fade_frames as f32 {
            return Ok(Shown::Pose(Some(pose_or_anim.clone()), Some(sec)));
        }
        let from = self.shown(&beats[..i], start_frame.saturating_sub(1), (frame, part))?;
        let side = |selection, sec| joints(self.scene, self.asset, selection, sec).map_err(|e| ReconcileError::Invalid(format!("beat `{id}`: {e}")));
        let to = side(Some(pose_or_anim), sec)?;
        let old = match &from {
            Shown::Pose(pose, time) => &side(pose.as_deref(), time.unwrap_or(0.0))?,
            Shown::Mixed(pose) => pose,
        };
        // The first frame is still the old pose, to the bit.
        Ok(if played == 0.0 { from } else { Shown::Mixed(mix(old, &to, smooth(played / *fade_frames as f32))) })
    }
}

/// Shows the `pose` beats of `cut` that are active at `frame` on the placements of `out`, the scene of that frame. `src` is the
/// scene as it is, and `sampled` are the placements whose clip time comes from the anchors.
pub(crate) fn play(
    src: &SceneDoc,
    library: &BTreeMap<AssetId, AssetDef>,
    cut: &CutDef,
    sampled: &HashSet<PlacementId>,
    (frame, part): (u32, f32),
    out: &mut SceneDoc,
) -> Result<(), ReconcileError> {
    let mut tracks = BTreeMap::<&PlacementId, Vec<&KnownBeat>>::new();
    for beat in &cut.beats {
        if let CutBeat::Known(beat @ KnownBeat::Pose { placement_id, .. }) = beat {
            tracks.entry(placement_id).or_default().push(beat);
        }
    }
    for (id, beats) in tracks {
        let active = |b: &&&KnownBeat| (b.range().0..=b.range().1).contains(&frame);
        // A beat can outlive its placement.
        let (Some(base), Some(p), true) = (src.placements.get(id), out.placements.get_mut(id), beats.iter().any(|b| active(&b))) else { continue };
        let Some(asset) = library.get(&base.asset_id) else { continue };
        let track = Track { scene: src, asset, cut, base, sampled: p.anim_time_sec.filter(|_| sampled.contains(id)) };
        (p.pose_or_anim, p.anim_time_sec) = match track.shown(&beats, frame, (frame, part))? {
            Shown::Pose(pose, time) => (pose, time),
            Shown::Mixed(pose) => {
                // NUL, so that it is no pose of the scene.
                let name = format!("\0{id}");
                let selection = format!("{CANONICAL_POSE_PREFIX}{name}");
                out.canonical_poses.insert(name, pose);
                (Some(selection), None)
            }
        };
        let mut contacts = beats.iter().filter(active).filter_map(|b| if let KnownBeat::Pose { contacts, .. } = b { contacts.as_ref() } else { None });
        if let Some(contacts) = contacts.next_back() {
            p.contacts.clone_from(contacts);
        }
    }
    Ok(())
}
