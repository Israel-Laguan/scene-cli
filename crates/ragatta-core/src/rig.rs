//! Bone sockets (T-057) and semantic lookAt/aimAt (T-062).
//! A socket on a parent placement drives another placement's root from one of the parent's evaluated joints. `lookAt` turns a
//! head/neck chain and `aimAt` one limb bone toward a world point or another placement's bone. The body transform is never
//! touched. The renderer applies them after pose, variation and clip evaluation, in `order` (targets and parents first); this
//! module only holds the contract and its renderer-free validation.

use crate::beat::{CutBeat, KnownBeat};
use crate::diff::ReconcileError;
use crate::model::{AssetDef, AssetId, CutAnchorMode, CutDef, Placement, PlacementId, PlacementOverride, SceneDoc, Vec3Arr};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How a socket's `offset_m` is interpreted (T-094).
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SocketOffsetMode {
    #[default]
    Metric,
    BoneLength,
    HeadSize,
}

impl SocketOffsetMode {
    pub fn is_default(&self) -> bool {
        *self == Self::Metric
    }
}

/// A place for a prop that a model declares itself, on a joint that the file really has.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelSocket {
    /// Node name.
    pub joint: String,
    /// Along the joint's axes, in metres of the model at scale 1.
    #[serde(default)]
    pub offset_m: Vec3Arr,
    /// Euler XYZ degrees after the joint's rotation.
    #[serde(default)]
    pub rot_deg: Vec3Arr,
    /// Size of a prop here compared with one for an adult.
    #[serde(default = "unscaled")]
    pub scale: Vec3Arr,
}

fn unscaled() -> Vec3Arr {
    [1.0; 3]
}

/// Attach placement `placement_id` to `joint` of the placement holding this socket. `offset_m` is in metres along the joint's
/// axes (independent of the rig's scale) or scaled by canonical bone length / head size; `rot_deg` is Euler XYZ degrees after the joint's rotation.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Socket {
    /// Canonical bone name (mapped through the asset's `boneMap`) or a recorded node name.
    pub joint: String,
    pub placement_id: PlacementId,
    #[serde(default)]
    pub offset_m: Vec3Arr,
    #[serde(default)]
    pub rot_deg: Vec3Arr,
    #[serde(default, skip_serializing_if = "SocketOffsetMode::is_default")]
    pub offset_mode: SocketOffsetMode,
}

/// Limb for analytic 2-bone IK and grounding (F-036).
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum ContactLimb {
    LeftHand,
    RightHand,
    LeftFoot,
    RightFoot,
}

impl ContactLimb {
    /// `(upper_bone, mid_bone, end_bone)` canonical crosswalk names.
    pub fn chain_bones(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::LeftHand => ("upper_arm.L", "forearm.L", "hand.L"),
            Self::RightHand => ("upper_arm.R", "forearm.R", "hand.R"),
            Self::LeftFoot => ("thigh.L", "shin.L", "foot.L"),
            Self::RightFoot => ("thigh.R", "shin.R", "foot.R"),
        }
    }

    pub fn is_foot(self) -> bool {
        matches!(self, Self::LeftFoot | Self::RightFoot)
    }
}

/// Persistent hand/foot contact constraint solved via grounding + analytic 2-bone IK (F-036).
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContactConstraint {
    pub limb: ContactLimb,
    /// Where the hand or foot goes. Without it, it stays where the pose has it, and only the elbow or knee moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<RigTarget>,
    /// Direction in the world to which the elbow or knee bends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pole: Option<Vec3Arr>,
    /// Place to which the elbow or knee points, instead of `pole`. In metres from the position of the placement, along its own axes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pole_at: Option<Vec3Arr>,
    #[serde(default = "one")]
    pub weight: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor_y: Option<f32>,
    /// First frame of the cut where it holds. Omitted is from the start of the cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_frame: Option<u32>,
    /// Last frame of the cut where it holds. Omitted is to the end of the cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_frame: Option<u32>,
    /// `weight` grows over this many frames from `startFrame`, and shrinks over as many up to `endFrame`. 0 switches at once.
    #[serde(default, skip_serializing_if = "no_frames")]
    pub fade_frames: u32,
}

fn no_frames(n: &u32) -> bool {
    *n == 0
}

impl ContactConstraint {
    fn has_range(&self) -> bool {
        self.start_frame.is_some() || self.end_frame.is_some()
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.pole.is_some() && self.pole_at.is_some() {
            return Err("a contact takes either pole or poleAt".into());
        }
        if !self.pole.iter().chain(&self.pole_at).flatten().all(|v| v.is_finite()) {
            return Err("contact pole and poleAt must be finite".into());
        }
        if self.target.is_none() {
            if self.pole.is_none() && self.pole_at.is_none() {
                return Err("a contact needs a target, a pole or a poleAt".into());
            }
            if self.floor_y.is_some() {
                return Err("a contact with floorY needs a target".into());
            }
        }
        let fade = self.fade_frames;
        if let (Some(start), Some(end)) = (self.start_frame, self.end_frame) {
            if start > end {
                return Err(format!("contact startFrame {start} is after endFrame {end}"));
            }
            if u64::from(end - start) < 2 * u64::from(fade) {
                return Err(format!("contact frames {start} to {end} are too few to fade in and out over {fade}"));
            }
        }
        if fade > 0 && !self.has_range() {
            return Err("contact fadeFrames needs a startFrame or an endFrame".into());
        }
        if fade > 0 && self.floor_y.is_some() {
            return Err("a contact with floorY cannot fade, because its shift to the floor has no weight".into());
        }
        Ok(())
    }
}

/// Keeps the contacts that hold at `frame` of a cut, with the weight that they have there and without their range. Outside of
/// a cut there are no frames, so only contacts without a range hold.
pub(crate) fn hold(contacts: &mut Vec<ContactConstraint>, frame: Option<(u32, f32)>) {
    contacts.retain_mut(|c| {
        if !c.has_range() {
            return true;
        }
        let (start, end, fade) = (c.start_frame.take(), c.end_frame.take(), std::mem::take(&mut c.fade_frames));
        let Some((frame, part)) = frame.filter(|(f, _)| (start.unwrap_or(0)..=end.unwrap_or(u32::MAX)).contains(f)) else { return false };
        // Frames to the nearer edge. An edge that is not given does not fade.
        let edges = start.map(|s| (frame - s) as f32 + part).into_iter().chain(end.map(|e| (e - frame) as f32 - part));
        let inside = edges.fold(f32::INFINITY, f32::min).max(0.0);
        if inside < fade as f32 {
            c.weight = c.weight.clamp(0.0, 1.0) * crate::playback::smooth((inside + 1.0) / (fade as f32 + 1.0));
        }
        true
    });
}

/// Analytic 2-bone IK solver. Returns `(upper_world_delta, mid_world_delta, clamped, degenerate)`.
pub fn solve_two_bone_ik(
    root_pos: glam::Vec3,
    mid_pos: glam::Vec3,
    end_pos: glam::Vec3,
    target_pos: glam::Vec3,
    pole_dir: glam::Vec3,
) -> (glam::Quat, glam::Quat, bool, bool) {
    use glam::Quat;
    let u = mid_pos - root_pos;
    let l = end_pos - mid_pos;
    let l1 = u.length();
    let l2 = l.length();
    if l1 < 1e-4 || l2 < 1e-4 {
        return (Quat::IDENTITY, Quat::IDENTITY, false, true);
    }
    let to_target = target_pos - root_pos;
    let raw_dist = to_target.length();
    if raw_dist < 1e-4 {
        return (Quat::IDENTITY, Quat::IDENTITY, true, true);
    }
    let min_reach = (l1 - l2).abs() + 1e-4;
    let max_reach = l1 + l2 - 1e-4;
    let (dist, clamped) = if raw_dist < min_reach {
        (min_reach, true)
    } else if raw_dist > max_reach {
        (max_reach, true)
    } else {
        (raw_dist, false)
    };

    let dir = to_target / raw_dist;
    let pole = (pole_dir - dir * pole_dir.dot(dir)).normalize_or_zero();
    let bend_normal = if pole.length_squared() > 1e-6 { dir.cross(pole).normalize() } else { dir.any_orthonormal_vector() };

    let cos_a = ((l1 * l1 + dist * dist - l2 * l2) / (2.0 * l1 * dist)).clamp(-1.0, 1.0);
    let sin_a = (1.0 - cos_a * cos_a).max(0.0).sqrt();
    let bend_perp = bend_normal.cross(dir).normalize();
    let desired_mid = root_pos + dir * (l1 * cos_a) + bend_perp * (l1 * sin_a);
    let desired_end = root_pos + dir * dist;

    let upper_delta = Quat::from_rotation_arc(u.normalize(), (desired_mid - root_pos).normalize()).normalize();
    let rotated_l = upper_delta * l;
    let mid_delta = Quat::from_rotation_arc(rotated_l.normalize(), (desired_end - desired_mid).normalize()).normalize();
    (upper_delta, mid_delta, clamped, false)
}

/// A world point `[x, y, z]`, or `"placement:bone"`: a bone of another placement, evaluated at the rendered frame.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum RigTarget {
    Point(Vec3Arr),
    Bone(String),
}

impl RigTarget {
    /// `(placement, bone)` of a bone target.
    pub fn bone(&self) -> Option<(&str, &str)> {
        match self {
            Self::Point(_) => None,
            Self::Bone(s) => s.split_once(':'),
        }
    }
}

/// Turn `joints` (root first) so the placement's forward axis points at `target`; each joint takes an equal share of the turn,
/// scaled by `weight` (0 leaves the pose, 1 looks straight at the target).
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LookAt {
    pub target: RigTarget,
    #[serde(default = "look_joints")]
    pub joints: Vec<String>,
    #[serde(default = "one")]
    pub weight: f32,
}

/// Rotate one bone so its local `axis` (`+X`, `-X`, `+Y`, `-Y`, `+Z`, `-Z`) points at `target`. One bone, no IK.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AimAt {
    pub joint: String,
    pub target: RigTarget,
    #[serde(default = "plus_y")]
    pub axis: String,
}

fn look_joints() -> Vec<String> {
    vec!["neck".into(), "head".into()]
}
fn one() -> f32 {
    1.0
}
fn plus_y() -> String {
    "+Y".into()
}

/// Unit vector of an axis name.
pub fn axis_vec(axis: &str) -> Option<Vec3Arr> {
    let (sign, i) = match axis.as_bytes() {
        [s @ (b'+' | b'-'), a] => (if *s == b'+' { 1.0 } else { -1.0 }, b"XYZ".iter().position(|c| c == a)?),
        _ => return None,
    };
    let mut v = [0.0; 3];
    v[i] = sign;
    Some(v)
}

/// Keeps an explicit `null` apart from an omitted field: omitted is `None`, `null` is `Some(None)`.
pub(crate) fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

impl PlacementOverride {
    /// Applies this override's rig fields to `p` (an anchor's `null` clears the base value).
    pub fn apply_rig(&self, p: &mut Placement) {
        if let Some(s) = &self.sockets {
            p.sockets = s.clone();
        }
        if let Some(l) = &self.look_at {
            p.look_at = l.clone();
        }
        if let Some(a) = &self.aim_at {
            p.aim_at = a.clone();
        }
        if let Some(c) = &self.contacts {
            p.contacts = c.clone();
        }
        if let Some(s) = &self.score {
            p.score = s.clone();
        }
    }

    /// Applies what the placement wears, its face clip and how its pose varies.
    pub fn apply_look(&self, p: &mut Placement) {
        if let Some(f) = &self.face_clip {
            p.face_clip = f.clone();
        }
        if let Some(v) = &self.pose_variation {
            p.pose_variation = v.clone();
        }
        p.material_overrides.extend(self.material_overrides.clone().unwrap_or_default());
        p.assembly_choices.extend(self.assembly_choices.clone().unwrap_or_default());
    }
}

/// Placement ids with targets and socket parents before their dependents. Errors on a dependency cycle. Contacts with a range
/// do not count: they hold nothing until `hold` has settled them for a frame.
pub fn order<'a>(placements: impl IntoIterator<Item = &'a Placement>) -> Result<Vec<&'a str>, String> {
    let all: BTreeMap<&str, &Placement> = placements.into_iter().map(|p| (p.id.as_str(), p)).collect();
    // id -> what must be evaluated before it.
    let mut needs: BTreeMap<&str, BTreeSet<&str>> = all.keys().map(|&id| (id, BTreeSet::new())).collect();
    for (&id, p) in &all {
        for s in &p.sockets {
            if let Some(n) = needs.get_mut(s.placement_id.as_str()) {
                n.insert(id);
            }
        }
        // A grip moves its prop, as a socket does.
        if let Some(n) = p.score.as_ref().and_then(|s| needs.get_mut(s.prop.as_deref()?)) {
            n.insert(id);
        }
        let targets = p
            .look_at
            .iter()
            .map(|l| &l.target)
            .chain(p.aim_at.iter().map(|a| &a.target))
            .chain(p.contacts.iter().filter(|c| !c.has_range()).filter_map(|c| c.target.as_ref()));
        for (target, _) in targets.filter_map(RigTarget::bone) {
            if all.contains_key(target) {
                needs.get_mut(id).expect("every id").insert(target);
            }
        }
    }
    let mut out = Vec::with_capacity(all.len());
    while !needs.is_empty() {
        let ready: Vec<&str> = needs.iter().filter(|(_, n)| n.is_empty()).map(|(&id, _)| id).collect();
        if ready.is_empty() {
            let stuck: Vec<&str> = needs.keys().copied().collect();
            return Err(format!("rig dependency cycle among placements {}", stuck.join(", ")));
        }
        for id in ready {
            needs.remove(id);
            needs.values_mut().for_each(|n| {
                n.remove(id);
            });
            out.push(all[id].id.as_str());
        }
    }
    Ok(out)
}

fn has_joint(asset: &AssetDef, joint: &str) -> bool {
    asset.legacy_map.contains_key(joint)
        || asset.model_sockets.contains_key(joint)
        || asset.nodes.iter().any(|n| n.name == joint)
        || asset.rig_profile.as_ref().is_some_and(|rp| {
            crate::canonical::CanonicalBone::from_str_any(joint).is_some_and(|b| rp.bones.contains_key(&b)) || rp.bones.values().any(|b| b.node_name == joint)
        })
}

/// Checks one placement set: every reference resolves, values are in range, and there is no cycle.
fn check(placements: &BTreeMap<&str, Placement>, library: &BTreeMap<AssetId, AssetDef>, at: &str) -> Result<(), String> {
    let joint = |p: &Placement, j: &str, what: &str| -> Result<(), String> {
        if j.trim().is_empty() {
            return Err(format!("placement `{}`{at}: {what} joint name is empty", p.id));
        }
        // An unknown asset is already reported elsewhere (or may come back): only a known rig can reject a joint.
        match library.get(&p.asset_id) {
            Some(a) if !has_joint(a, j) => Err(format!("placement `{}`{at}: {what} joint `{j}` is not in asset `{}`'s boneMap or nodes", p.id, a.id)),
            _ => Ok(()),
        }
    };
    let target = |p: &Placement, t: &RigTarget, what: &str| -> Result<(), String> {
        match t {
            RigTarget::Point(v) if v.iter().all(|x| x.is_finite()) => Ok(()),
            RigTarget::Point(_) => Err(format!("placement `{}`{at}: {what} target must be finite", p.id)),
            RigTarget::Bone(s) => {
                let (pid, bone) = t.bone().ok_or_else(|| format!("placement `{}`{at}: {what} target `{s}` must be [x,y,z] or \"placement:bone\"", p.id))?;
                if pid == p.id {
                    return Err(format!("placement `{}`{at}: {what} cannot target its own bone", p.id));
                }
                let other = placements.get(pid).ok_or_else(|| format!("placement `{}`{at}: {what} target placement `{pid}` is not in the scene", p.id))?;
                joint(other, bone, &format!("{what} target"))
            }
        }
    };
    let mut parent_of: BTreeMap<&str, &str> = BTreeMap::new();
    for p in placements.values() {
        for s in &p.sockets {
            joint(p, &s.joint, "socket")?;
            if s.placement_id == p.id {
                return Err(format!("placement `{}`{at}: a socket cannot hold its own placement", p.id));
            }
            if !placements.contains_key(s.placement_id.as_str()) {
                return Err(format!("placement `{}`{at}: socket placement `{}` is not in the scene", p.id, s.placement_id));
            }
            if !s.offset_m.iter().chain(&s.rot_deg).all(|v| v.is_finite()) {
                return Err(format!("placement `{}`{at}: socket offset and rotation must be finite", p.id));
            }
            if let Some(other) = parent_of.insert(&s.placement_id, &p.id) {
                return Err(format!("placement `{}`{at} is socketed to both `{other}` and `{}`", s.placement_id, p.id));
            }
        }
        if let Some(prop) = p.score.as_ref().and_then(|s| s.prop.as_deref()) {
            if prop == p.id {
                return Err(format!("placement `{}`{at}: a score cannot grip its own placement", p.id));
            }
            if !placements.contains_key(prop) {
                return Err(format!("placement `{}`{at}: score prop `{prop}` is not in the scene", p.id));
            }
            if let Some(other) = parent_of.insert(prop, &p.id) {
                return Err(format!("placement `{prop}`{at} is held by both `{other}` and `{}`", p.id));
            }
        }
        if let Some(l) = &p.look_at {
            if l.joints.is_empty() {
                return Err(format!("placement `{}`{at}: lookAt needs at least one joint", p.id));
            }
            l.joints.iter().try_for_each(|j| joint(p, j, "lookAt"))?;
            if !l.weight.is_finite() || !(0.0..=1.0).contains(&l.weight) {
                return Err(format!("placement `{}`{at}: lookAt weight must be in 0..=1", p.id));
            }
            target(p, &l.target, "lookAt")?;
        }
        if let Some(a) = &p.aim_at {
            joint(p, &a.joint, "aimAt")?;
            if axis_vec(&a.axis).is_none() {
                return Err(format!("placement `{}`{at}: aimAt axis `{}` must be one of +X -X +Y -Y +Z -Z", p.id, a.axis));
            }
            target(p, &a.target, "aimAt")?;
        }
        for contact in &p.contacts {
            contact.target.iter().try_for_each(|t| target(p, t, "contact"))?;
            contact.validate().map_err(|e| format!("placement `{}`{at}: {e}", p.id))?;
        }
    }
    order(placements.values()).map(drop).map_err(|e| format!("{e}{at}"))
}

/// Checks the contacts of `pose` beats and those with a range together with what else holds while they are active.
fn check_frames(cut: &CutDef, base: &BTreeMap<&str, Placement>, library: &BTreeMap<AssetId, AssetDef>) -> Result<(), String> {
    let held: Vec<_> = cut
        .beats
        .iter()
        .filter_map(|b| match b {
            CutBeat::Known(b @ KnownBeat::Pose { placement_id, contacts: Some(contacts), .. }) => Some((b.range(), placement_id.as_str(), contacts)),
            _ => None,
        })
        .collect();
    let anchored = [&cut.start, &cut.end].into_iter().flat_map(|a| a.placements.values()).filter_map(|o| o.contacts.as_ref());
    let lists = base.values().map(|p| &p.contacts).chain(anchored).chain(held.iter().map(|(.., contacts)| *contacts));
    let ranges: Vec<_> = lists.flatten().filter(|c| c.has_range()).map(|c| (c.start_frame.unwrap_or(0), c.end_frame.unwrap_or(u32::MAX))).collect();
    if held.is_empty() && ranges.is_empty() {
        return Ok(());
    }
    let merge = |anchor| {
        let mut merged = base.clone();
        for (id, o) in &cut.anchor(anchor).placements {
            merged.entry(id.as_str()).and_modify(|p| o.apply_rig(p));
        }
        merged
    };
    let settled = |mut merged: BTreeMap<&str, Placement>, frame, at: &str| {
        merged.values_mut().for_each(|p| hold(&mut p.contacts, Some((frame, 0.0))));
        order(merged.values()).map(drop).map_err(|e| format!("{e}{at}"))
    };
    // A selected anchor shows without its beats, so they cannot hide a cycle there.
    settled(merge(CutAnchorMode::Start), 0, &format!(" (cut `{}` start)", cut.id))?;
    settled(merge(CutAnchorMode::End), cut.duration_frames.max(1) - 1, &format!(" (cut `{}` end)", cut.id))?;
    // Frames where something changes: a beat or a contact starts or has ended, or the end anchor takes over.
    let middle = cut.duration_frames / 2;
    let changes: BTreeSet<u32> =
        held.iter().map(|(range, ..)| *range).chain(ranges).flat_map(|(start, end)| [start, end.saturating_add(1)]).chain([0, middle]).collect();
    for frame in changes.into_iter().filter(|f| *f < cut.duration_frames.max(1)) {
        let mut merged = merge(if crate::sequence::late(cut, frame) { CutAnchorMode::End } else { CutAnchorMode::Start });
        for (_, id, contacts) in held.iter().filter(|((start, end), ..)| (*start..=*end).contains(&frame)) {
            merged.entry(id).and_modify(|p| p.contacts.clone_from(contacts));
        }
        let at = format!(" (cut `{}`, frame {frame})", cut.id);
        check(&merged, library, &at)?;
        settled(merged, frame, &at)?;
    }
    Ok(())
}

/// Validates the base placements and every cut anchor's merged placements of `scene`.
pub(crate) fn validate(scene: &SceneDoc, library: &BTreeMap<AssetId, AssetDef>) -> Result<(), ReconcileError> {
    let base: BTreeMap<&str, Placement> = scene.placements.iter().map(|(id, p)| (id.as_str(), p.clone())).collect();
    check(&base, library, "").map_err(ReconcileError::Invalid)?;
    for cut in &scene.cuts {
        for (name, anchor) in [("start", &cut.start), ("end", &cut.end)] {
            if !anchor.placements.values().any(PlacementOverride::has_rig) {
                continue;
            }
            let mut merged = base.clone();
            for (id, o) in &anchor.placements {
                if let Some(p) = merged.get_mut(id.as_str()) {
                    o.apply_rig(p);
                }
            }
            check(&merged, library, &format!(" (cut `{}` {name})", cut.id)).map_err(ReconcileError::Invalid)?;
        }
        check_frames(cut, &base, library).map_err(ReconcileError::Invalid)?;
    }
    Ok(())
}

impl PlacementOverride {
    pub fn has_rig(&self) -> bool {
        self.sockets.is_some() || self.look_at.is_some() || self.aim_at.is_some() || self.contacts.is_some() || self.score.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CameraDef, CutAnchor, CutDef};
    use serde_json::json;

    fn lib() -> BTreeMap<AssetId, AssetDef> {
        let rig: AssetDef = serde_json::from_value(json!({
            "id": "RIG", "name": "rig", "sourceUri": "rig.glb",
            "boneMap": { "hand.R": "Hand_R", "neck": "Neck", "head": "Head", "upper_arm.R": "Arm_R" }
        }))
        .unwrap();
        let prop: AssetDef = serde_json::from_value(json!({ "id": "BOX", "name": "box", "sourceUri": "builtin:box" })).unwrap();
        [("RIG".to_string(), rig), ("BOX".to_string(), prop)].into()
    }

    fn scene(placements: serde_json::Value) -> SceneDoc {
        serde_json::from_value(json!({ "schemaVersion": 1, "id": "s", "name": "s", "placements": placements })).unwrap()
    }

    fn cast() -> serde_json::Value {
        json!({
            "a": { "id": "a", "assetId": "RIG", "sockets": [{ "joint": "hand.R", "placementId": "gun" }] },
            "b": { "id": "b", "assetId": "RIG" },
            "gun": { "id": "gun", "assetId": "BOX" }
        })
    }

    fn err(s: &SceneDoc) -> String {
        match validate(s, &lib()) {
            Err(ReconcileError::Invalid(m)) => m,
            other => panic!("expected an invalid scene, got {other:?}"),
        }
    }

    #[test]
    fn contract_defaults_and_round_trips() {
        let mut v = cast();
        v["b"]["lookAt"] = json!({ "target": "a:head" });
        v["b"]["aimAt"] = json!({ "joint": "upper_arm.R", "target": [1, 2, 3] });
        let s = scene(v);
        let b = &s.placements["b"];
        assert_eq!(b.look_at.as_ref().unwrap().joints, ["neck", "head"]);
        assert_eq!(b.look_at.as_ref().unwrap().weight, 1.0);
        assert_eq!(b.aim_at.as_ref().unwrap().axis, "+Y");
        assert_eq!(b.aim_at.as_ref().unwrap().target, RigTarget::Point([1.0, 2.0, 3.0]));
        assert_eq!(s.placements["a"].sockets[0].offset_m, [0.0; 3]);
        let back: SceneDoc = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        // A placement without rig fields writes none of them.
        let gun = serde_json::to_value(&s.placements["gun"]).unwrap();
        assert!(gun.get("sockets").is_none() && gun.get("lookAt").is_none() && gun.get("aimAt").is_none());
        validate(&s, &lib()).unwrap();
        assert_eq!(axis_vec("-Z"), Some([0.0, 0.0, -1.0]));
        assert_eq!(axis_vec("Z"), None);
    }

    #[test]
    fn rejects_unresolved_references_and_bad_values() {
        // `path` is a JSON pointer into `cast()`; the field it names is replaced (or added) with `value`.
        let bad = |path: &str, value: serde_json::Value| {
            let mut v = cast();
            let (parent, key) = path.rsplit_once('/').unwrap();
            match v.pointer_mut(parent).unwrap() {
                serde_json::Value::Array(a) => a[key.parse::<usize>().unwrap()] = value,
                o => o[key] = value,
            }
            err(&scene(v))
        };
        assert!(bad("/a/sockets/0/placementId", json!("nope")).contains("socket placement `nope`"));
        assert!(bad("/a/sockets", json!([{ "joint": "hand.R", "placementId": "gun" }, { "joint": "neck", "placementId": "gun" }])).contains("both"));
        assert!(bad("/a/sockets/0/joint", json!("tail")).contains("joint `tail`"));
        assert!(bad("/a/sockets/0/placementId", json!("a")).contains("its own"));
        assert!(bad("/b/sockets", json!([{ "joint": "hand.R", "placementId": "gun" }])).contains("both"));
        assert!(bad("/b/lookAt", json!({ "target": "b:head" })).contains("own bone"));
        assert!(bad("/b/lookAt", json!({ "target": "zz:head" })).contains("`zz`"));
        assert!(bad("/b/lookAt", json!({ "target": "a:tail" })).contains("joint `tail`"));
        assert!(bad("/b/lookAt", json!({ "target": "a" })).contains("placement:bone"));
        assert!(bad("/b/lookAt", json!({ "target": [0, 1, 0], "weight": 1.5 })).contains("weight"));
        assert!(bad("/b/lookAt", json!({ "target": [0, 1, 0], "joints": [] })).contains("at least one"));
        assert!(bad("/b/aimAt", json!({ "joint": "upper_arm.R", "target": [0, 1, 0], "axis": "+W" })).contains("axis"));
        assert!(bad("/b/contacts", json!([{ "limb":"leftFoot", "target":"missing:head" }])).contains("missing"));
        // A rig field on a placement of an unknown asset is not judged by joints.
        let mut v = cast();
        v["b"]["assetId"] = json!("GONE");
        v["b"]["aimAt"] = json!({ "joint": "anything", "target": [0, 1, 0] });
        validate(&scene(v), &lib()).unwrap();
    }

    #[test]
    fn profile_node_names_are_valid_joints() {
        let mut asset = lib().remove("RIG").unwrap();
        let mut profile: crate::RigProfile = serde_json::from_value(
            json!({"version":1,"modelToCanonicalRot":[0,0,0,1],"hipHeightM":1,"headSizeM":1,"soleOffsetLM":0,"soleOffsetRM":0,"bones":{}}),
        )
        .unwrap();
        let bone: crate::BoneProfile = serde_json::from_value(json!({"nodeName":"arm_joint_L_3","nodeIndex":0,"restWorldRot":[0,0,0,1],"correctedRestFrame":[0,0,0,1],"correctedParentFrame":[0,0,0,1],"tposeCorrectionWorld":[0,0,0,1],"lengthM":1,"restDirectionLocal":[0,1,0]})).unwrap();
        profile.bones.insert(crate::CanonicalBone::LeftUpperArm, bone);
        asset.rig_profile = Some(profile);
        assert!(has_joint(&asset, "arm_joint_L_3"));
        assert!(!has_joint(&asset, "not_a_joint"));
    }

    #[test]
    fn rejects_dependency_cycles_and_orders_dependencies_first() {
        // a holds the gun and b aims at a's hand: a comes first. a then looking at b closes a loop.
        let mut v = cast();
        v["b"]["aimAt"] = json!({ "joint": "upper_arm.R", "target": "a:hand.R" });
        let ok = scene(v.clone());
        let order = order(ok.placements.values()).unwrap();
        let pos = |id: &str| order.iter().position(|o| *o == id).unwrap();
        assert!(pos("a") < pos("gun") && pos("a") < pos("b"));
        v["a"]["lookAt"] = json!({ "target": "b:head" });
        assert!(err(&scene(v)).contains("cycle"));
        // Socket loop: a holds b, b holds a.
        let mut v = cast();
        v["b"]["sockets"] = json!([{ "joint": "hand.R", "placementId": "a" }]);
        v["a"]["sockets"] = json!([{ "joint": "hand.R", "placementId": "b" }]);
        assert!(err(&scene(v)).contains("cycle"));
    }

    #[test]
    fn cut_anchors_set_clear_and_fall_back() {
        let mut s = scene(cast());
        s.placements.get_mut("b").unwrap().look_at = Some(LookAt { target: RigTarget::Point([0.0, 1.6, 2.0]), joints: look_joints(), weight: 1.0 });
        let anchor = |placements: serde_json::Value| CutAnchor {
            camera: CameraDef::default(),
            placements: serde_json::from_value(placements).unwrap(),
            lights: Default::default(),
        };
        s.cuts.push(CutDef {
            id: "c".into(),
            order: 1,
            name: "c".into(),
            duration_frames: 3,
            deterministic_seed: 0,
            start: anchor(json!({ "a": { "sockets": [] }, "b": { "lookAt": null } })),
            end: anchor(json!({ "b": { "aimAt": { "joint": "upper_arm.R", "target": "a:hand.R" } } })),
            beats: vec![],
            zoom: None,
            post_process: None,
            notes: String::new(),
            labels: vec![],
        });
        validate(&s, &lib()).unwrap();
        // Overrides survive a round trip, an explicit null included.
        let back: SceneDoc = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        assert_eq!(s.cuts[0].start.placements["b"].look_at, Some(None));
        let state =
            crate::model::AppState { active_scene_id: Some("s".into()), scenes: [("s".into(), s.clone())].into(), library: lib(), ..Default::default() };
        let at = |frame| crate::sequence::state_at(&state, "c", frame).unwrap().scenes["s"].placements.clone();
        let (start, end) = (at(0), at(2));
        assert!(start["a"].sockets.is_empty(), "[] clears the socket at the start anchor");
        assert!(start["b"].look_at.is_none(), "null clears the base lookAt at the start anchor");
        assert_eq!(end["a"].sockets, s.placements["a"].sockets, "an anchor without the field falls back to the base");
        assert!(end["b"].look_at.is_some() && end["b"].aim_at.is_some());
        let mut live = state.clone();
        live.active_cut_id = Some("c".into());
        let eff = live.effective_placements();
        assert!(eff.iter().find(|p| p.id == "b").unwrap().look_at.is_none());
        // A cycle that exists only at one anchor is still rejected.
        s.cuts[0].end.placements.insert("a".into(), serde_json::from_value(json!({ "lookAt": { "target": "b:head" } })).unwrap());
        assert!(err(&s).contains("cut `c` end"));
        s.cuts[0].end.placements.insert("a".into(), serde_json::from_value(json!({ "contacts": [{ "limb":"leftFoot", "target":"missing:head" }] })).unwrap());
        assert!(err(&s).contains("missing"));
    }
}
