//! T-057 sockets and T-062 lookAt/aimAt, applied once per projection after every pose, variation and clip has been evaluated.
//! Placements are solved in `ragatta_core::rig::order` (targets and socket parents first). The places of nodes in the scene are
//! composed from the trees each time, so an edit earlier in this pass is seen by the ones after it.

use super::stage::{Stage, Stand};
use super::util::euler_deg;
use super::{BoneTarget, Placed, Placement, RuntimeError};
use bevy::math::{Quat, Vec3};
use ragatta_capture::frame::ContactObservation;
use ragatta_core::rig::{RigTarget, SocketOffsetMode, axis_vec, order, solve_two_bone_ik};
use ragatta_core::{AimAt, CanonicalBone, ContactConstraint, LookAt, Socket};
use std::collections::{HashMap, HashSet};

/// Below this distance (metres) a target gives no direction.
const DEGENERATE_M: f32 = 1e-4;
/// lookAt passes: each re-aims from where the previous one left the last joint (a neck turn moves the head).
const LOOK_PASSES: usize = 8;

/// The gaze of a placement with a lookAt, in the space of its last joint, taken at rest (before poses and clips land): the
/// direction that maps to the asset's forward axis when the rig stands in its rest pose. lookAt turns this, so a posed head turn
/// is corrected too. A missing joint is left for the rig pass to report.
pub(super) fn rest_gaze(stand: &Stand) -> Option<Vec3> {
    let last = joint(stand, stand.placed.placement.look_at.as_ref()?.joints.last()?).ok()?;
    Some(ahead(stand, last))
}

/// The forward axis of a placement in the space of one of its nodes.
fn ahead(stand: &Stand, node: usize) -> Vec3 {
    let forward = stand.tree.world(0).transform_vector3(stand.placed.forward);
    stand.tree.world(node).inverse().transform_vector3(forward)
}

/// The node behind canonical `joint` of a placement (unmapped names are node names, as for landmarks).
pub(super) fn joint(stand: &Stand, joint: &str) -> Result<usize, RuntimeError> {
    let placed = &stand.placed;
    let node = placed
        .bone_map
        .get(joint)
        .map(BoneTarget::node)
        .or_else(|| placed.sockets.get(joint).map(|s| s.joint.as_str()))
        .or_else(|| {
            placed.rig_profile.as_ref().and_then(|rp| CanonicalBone::from_str_any(joint).and_then(|b| rp.bones.get(&b).map(|bp| bp.node_name.as_str())))
        })
        .unwrap_or(joint);
    stand.tree.model.find(node).ok_or_else(|| RuntimeError::Asset(format!("placement `{}`: the model has no node `{node}` for joint `{joint}`", placed.id)))
}

/// Turns a node about its own origin so world direction `from`, carried by it or a node below, points along `to`. Solved in the
/// parent's space, so a non-uniformly scaled parent still ends up with the world directions aligned.
fn turn(stand: &mut Stand, node: usize, from: Vec3, to: Vec3) {
    let inv = stand.tree.world_above(node).inverse();
    let (a, b) = (inv.transform_vector3(from).normalize_or_zero(), inv.transform_vector3(to).normalize_or_zero());
    if a != Vec3::ZERO && b != Vec3::ZERO {
        let t = &mut stand.tree.places[node];
        t.rotation = (Quat::from_rotation_arc(a, b) * t.rotation).normalize();
    }
}

fn target_pos(stage: &Stage, who: &str, what: &str, t: &RigTarget) -> Result<Vec3, RuntimeError> {
    match t {
        RigTarget::Point(p) => Ok(Vec3::from(*p)),
        RigTarget::Bone(s) => {
            let unresolved = || RuntimeError::Asset(format!("placement `{who}`: {what} target `{s}` is not in the frame"));
            let (pid, bone) = t.bone().ok_or_else(unresolved)?;
            let stand = stage.stands.get(pid).ok_or_else(unresolved)?;
            Ok(stand.at(joint(stand, bone)?))
        }
    }
}

/// Unit direction from `from` to `to`, or an error naming the placement when they coincide.
fn direction(who: &str, what: &str, from: Vec3, to: Vec3) -> Result<Vec3, RuntimeError> {
    let d = to - from;
    if !d.is_finite() || d.length() < DEGENERATE_M {
        return Err(RuntimeError::Asset(format!("placement `{who}`: degenerate {what} target (it sits on the joint)")));
    }
    Ok(d.normalize())
}

fn look(stage: &mut Stage, id: &str, l: &LookAt) -> Result<(), RuntimeError> {
    let to = target_pos(stage, id, "lookAt", &l.target);
    let stand = &mut stage[id];
    let joints = l.joints.iter().map(|j| joint(stand, j)).collect::<Result<Vec<_>, _>>()?;
    let last = *joints.last().expect("validated: at least one joint");
    // Without a rest capture, the evaluated head is taken to face the body's forward axis.
    let local = stand.gaze.unwrap_or_else(|| ahead(stand, last));
    let gaze = |stand: &Stand| stand.tree.world(last).transform_vector3(local).normalize_or_zero();
    let start = gaze(stand);
    if start == Vec3::ZERO {
        return Err(RuntimeError::Asset(format!("placement `{}`: lookAt has no forward axis", id)));
    }
    let to = to?;
    for _ in 0..LOOK_PASSES {
        let d = direction(id, "lookAt", stand.at(last), to)?;
        // `weight` of the way from the evaluated gaze to the target, seen from where the last joint is now.
        let goal = Quat::IDENTITY.slerp(Quat::from_rotation_arc(start, d), l.weight) * start;
        // Each joint takes an equal share of what remains; the last one closes the gap.
        for (i, &node) in joints.iter().enumerate() {
            let g = gaze(stand);
            let step = Quat::IDENTITY.slerp(Quat::from_rotation_arc(g, goal), 1.0 / (joints.len() - i) as f32);
            turn(stand, node, g, step * g);
        }
    }
    Ok(())
}

fn aim(stage: &mut Stage, id: &str, a: &AimAt) -> Result<(), RuntimeError> {
    let node = joint(&stage[id], &a.joint)?;
    let axis = axis_vec(&a.axis).ok_or_else(|| RuntimeError::Asset(format!("placement `{}`: aimAt axis `{}`", id, a.axis)))?;
    let g = stage[id].tree.world(node);
    let current = g.transform_vector3(Vec3::from(axis)).normalize_or_zero();
    if current == Vec3::ZERO {
        return Err(RuntimeError::Asset(format!("placement `{}`: degenerate aimAt axis", id)));
    }
    let to = target_pos(stage, id, "aimAt", &a.target)?;
    let d = direction(id, "aimAt", g.w_axis.truncate(), to)?;
    turn(&mut stage[id], node, current, d);
    Ok(())
}

/// The scale of a placement's lengths: what one metre of its model is in the scene.
fn average_scale(stand: &Stand) -> f32 {
    let scale = Vec3::from(stand.placed.placement.transform.scale) * stand.socket_size();
    ((scale.x.abs() + scale.y.abs() + scale.z.abs()) / 3.0).max(1e-4) * stand.placed.unit_scale
}

/// Puts the child's root on the joint: offsets in metres (or scaled by canonical bone length / head size), the child keeping its own scale and pivot.
/// A socket of the model itself adds its own place, and gives the child the size of that part of the body.
fn attach(stage: &mut Stage, id: &str, s: &Socket) -> Result<(), RuntimeError> {
    let stand = &stage[id];
    let placed = stand.placed.clone();
    let node = joint(stand, &s.joint)?;
    let (js, jr, jt) = stand.tree.world(node).to_scale_rotation_translation();
    let own = placed.sockets.get(&s.joint).filter(|_| !placed.bone_map.contains_key(&s.joint));
    let (jr, jt) = own.map_or((jr, jt), |own| (jr * euler_deg(own.rot_deg), jt + jr * (js * Vec3::from(own.offset_m))));
    let (frame_rot, offset_vec) = match s.offset_mode {
        SocketOffsetMode::Metric => (jr, Vec3::from(s.offset_m)),
        SocketOffsetMode::BoneLength | SocketOffsetMode::HeadSize => {
            let avg_scale = average_scale(stand);
            let bone = CanonicalBone::from_str_any(&s.joint);
            let prof_bone = placed.rig_profile.as_ref().and_then(|profile| {
                bone.and_then(|canonical| profile.bones.get(&canonical))
                    .or_else(|| profile.bones.values().find(|entry| entry.node_name == stand.tree.model.nodes[node].name))
            });
            let (canon_rot, dim) = if let Some(prof) = &placed.rig_profile {
                let r_bone = prof_bone.map(|bp| Quat::from_array(bp.corrected_rest_frame).normalize()).unwrap_or(Quat::IDENTITY);
                let canon_q = (jr * r_bone.inverse()).normalize();
                let d = match s.offset_mode {
                    SocketOffsetMode::HeadSize => prof.head_size_m,
                    SocketOffsetMode::BoneLength => prof_bone.map(|bp| bp.length_m).unwrap_or(prof.head_size_m),
                    SocketOffsetMode::Metric => 1.0,
                };
                (canon_q, d * avg_scale)
            } else {
                (jr, avg_scale)
            };
            (canon_rot, Vec3::from(s.offset_m) * dim)
        }
    };
    // T-066: the socket places a sprite; the camera still turns it.
    let child = &mut stage[&s.placement_id];
    let rotation = child.facing.unwrap_or(frame_rot * euler_deg(s.rot_deg));
    // Sockets can be placed again after a gaze, so the size counts from the placement and not from what is there.
    let size = own.map_or(Vec3::ONE, |own| js * Vec3::from(own.scale));
    let t = &mut child.tree.places[0];
    if own.is_some() {
        t.scale = Vec3::from(child.placed.placement.transform.scale) * child.placed.unit_scale * size;
        child.size = Some(size);
    }
    t.rotation = rotation;
    t.translation = jt + frame_rot * offset_vec - rotation * (child.placed.pivot * size);
    Ok(())
}

/// Moves a placement so its lowest active foot sole reaches its floor before world-space rig targets are solved.
fn ground(stand: &mut Stand, contacts: &[ContactConstraint]) {
    let (placed, avg_scale) = (&stand.placed, average_scale(stand));
    let sole_l = placed.rig_profile.as_ref().map_or(0.06, |p| p.sole_offset_l_m) * avg_scale;
    let sole_r = placed.rig_profile.as_ref().map_or(0.06, |p| p.sole_offset_r_m) * avg_scale;
    let mut shift = None;
    for contact in contacts {
        if contact.limb.is_foot()
            && let Some(floor_y) = contact.floor_y
            && let Ok(end) = joint(stand, contact.limb.chain_bones().2)
        {
            let sole_offset = if matches!(contact.limb, ragatta_core::ContactLimb::LeftFoot) { sole_l } else { sole_r };
            let required_shift = floor_y - (stand.at(end).y - sole_offset);
            shift = Some(shift.map_or(required_shift, |current: f32| current.max(required_shift)));
        }
    }
    if let Some(dy) = shift {
        stand.tree.places[0].translation.y += dy;
    }
}

/// Turns a node about its own origin by a rotation of the world.
fn turn_by(stand: &mut Stand, node: usize, delta: Quat) {
    let parent_inv = stand.tree.world_above(node).to_scale_rotation_translation().1.inverse();
    let local = (parent_inv * delta * parent_inv.inverse()).normalize();
    let t = &mut stand.tree.places[node];
    t.rotation = (local * t.rotation).normalize();
}

/// The turn about the line to `end` that brings `mid` to the side of `pole`, or `weight` of it. All start at the shoulder or hip.
/// None if the limb is straight or the pole lies along that line, because then there is no side.
fn swing(mid: Vec3, end: Vec3, pole: Vec3, weight: f32) -> Option<Quat> {
    let axis = end.try_normalize()?;
    let side = |v: Vec3| Some(v.try_normalize()?.reject_from_normalized(axis)).filter(|v| v.length() > 1e-3);
    let (from, to) = (side(mid)?, side(pole)?);
    Some(Quat::from_axis_angle(axis, axis.dot(from.cross(to)).atan2(from.dot(to)) * weight))
}

/// Applies analytic 2-bone IK for `contacts` (F-036) after root grounding and look/aim solving.
fn solve_contacts(stage: &mut Stage, id: &str, contacts: &[ContactConstraint]) -> Result<Vec<ContactObservation>, RuntimeError> {
    if contacts.is_empty() {
        return Ok(Vec::new());
    }
    let (placed, avg_scale) = (stage[id].placed.clone(), average_scale(&stage[id]));
    let sole_l = placed.rig_profile.as_ref().map_or(0.06, |p| p.sole_offset_l_m) * avg_scale;
    let sole_r = placed.rig_profile.as_ref().map_or(0.06, |p| p.sole_offset_r_m) * avg_scale;

    // Solve every constraint, then report achieved positions from the final pose.
    let mut solved = Vec::with_capacity(contacts.len());
    for c in contacts {
        let (u_name, m_name, e_name) = c.limb.chain_bones();
        let stand = &stage[id];
        let u_e = joint(stand, u_name)?;
        let m_e = joint(stand, m_name)?;
        let e_e = joint(stand, e_name)?;

        let sole_off = if c.limb.is_foot() { if matches!(c.limb, ragatta_core::ContactLimb::LeftFoot) { sole_l } else { sole_r } } else { 0.0 };
        let [u_pos, m_pos, e_pos] = [u_e, m_e, e_e].map(|e| stand.at(e));
        let root_rot = stand.tree.world(0).to_scale_rotation_translation().1;
        let default_pole = if c.limb.is_foot() { root_rot * Vec3::Z } else { root_rot * Vec3::NEG_Z };
        let pole_at = c.pole_at.map(|at| super::performance::stands(stand).point(at.into()) - u_pos);
        let pole_dir = c.pole.map(Vec3::from).or(pole_at).unwrap_or(default_pole);
        let w = c.weight.clamp(0.0, 1.0);

        let Some(target) = &c.target else {
            let held = super::grip::rigid(stand.tree.world(e_e));
            // In the space of the parent, so that a scale that is not uniform does not move the hand or foot.
            let inv = stand.tree.world_above(u_e).inverse();
            let [upper, mid, end] = [u_pos, m_pos, e_pos].map(|p| inv.transform_point3(p));
            let swing = swing(mid - upper, end - upper, inv.transform_vector3(pole_dir), w);
            if let Some(delta) = swing {
                let stand = &mut stage[id];
                let t = &mut stand.tree.places[u_e];
                t.rotation = (delta * t.rotation).normalize();
                // The hand or foot keeps its turn too.
                super::grip::put(stand, e_e, held, false);
            }
            solved.push((c.limb, e_e, e_pos - Vec3::Y * sole_off, sole_off, false, swing.is_none()));
            continue;
        };
        let mut target_pos = target_pos(stage, id, "contact", target)?;
        if let Some(fy) = c.floor_y
            && c.limb.is_foot()
        {
            target_pos.y = fy;
        }
        let joint_target = target_pos + Vec3::Y * sole_off;

        let (upper_delta, mid_delta, clamped, degenerate) = solve_two_bone_ik(u_pos, m_pos, e_pos, joint_target, pole_dir);
        if !degenerate && w > 0.0 {
            turn_by(&mut stage[id], u_e, Quat::IDENTITY.slerp(upper_delta, w));
            turn_by(&mut stage[id], m_e, Quat::IDENTITY.slerp(mid_delta, w));
        }
        solved.push((c.limb, e_e, target_pos, sole_off, clamped, degenerate));
    }
    Ok(solved
        .into_iter()
        .map(|(limb, end, target_pos, sole_off, clamped, degenerate)| {
            let achieved_pos = stage[id].at(end) - Vec3::Y * sole_off;
            ContactObservation {
                limb,
                target_pos: target_pos.to_array(),
                achieved_pos: achieved_pos.to_array(),
                residual_m: (achieved_pos - target_pos).length(),
                clamped,
                degenerate,
            }
        })
        .collect())
}

/// Solves the placement's own constraints: contacts with the floor, lookAt, aimAt, the other contacts and the grip.
fn solve(stage: &mut Stage, id: &str) -> Result<(), RuntimeError> {
    let stand = &mut stage[id];
    let placed = stand.placed.clone();
    let p = &placed.placement;
    let limbs = p.contacts.iter().flat_map(|c| <[&str; 3]>::from(c.limb.chain_bones()));
    let names =
        p.look_at.iter().flat_map(|l| &l.joints).chain(p.aim_at.iter().map(|a| &a.joint)).map(String::as_str).chain(limbs).chain(super::grip::arms(stand));
    let before: Vec<_> = names.filter_map(|n| joint(stand, n).ok()).map(|node| (node, stand.tree.places[node])).collect();
    if !p.contacts.is_empty() {
        ground(stand, &p.contacts);
    }
    if let Some(l) = &p.look_at {
        look(stage, id, l)?;
    }
    if let Some(a) = &p.aim_at {
        aim(stage, id, a)?;
    }
    let mut solved = solve_contacts(stage, id, &p.contacts)?;
    let gripped = super::grip::reach(stage, id);
    // A hand that has gone to a prop is not at its contact any more.
    solved.retain(|c| gripped.iter().all(|g| g.limb != c.limb));
    solved.extend(gripped);
    let stand = &mut stage[id];
    if !solved.is_empty() {
        stand.contacts = Some(solved);
    }
    // A grip can move a prop without any joint of the actor.
    if !before.is_empty() || stand.holding.is_some() {
        stand.solved = Some(before.into_iter().map(|(node, before)| (node, before, stand.tree.places[node].rotation)).collect());
    }
    Ok(())
}

/// Solves a placement's constraints again from where it is now. What its score turned since the last time stays on top, and the
/// joints in `kept` stay as they are.
fn solve_again(stage: &mut Stage, id: &str, kept: &[usize]) -> Result<(), RuntimeError> {
    let stand = &mut stage[id];
    let Some(last) = stand.solved.take() else { return Ok(()) };
    let now: Vec<_> = last.iter().map(|&(node, _, solved)| (node, solved, stand.tree.places[node].rotation)).collect();
    for (node, before, _) in last {
        stand.tree.places[node] = before;
    }
    solve(stage, id)?;
    let places = &mut stage[id].tree.places;
    // Read all first: a joint can be in the list twice.
    let turns: Vec<_> = now
        .into_iter()
        .filter(|(node, solved, now)| solved != now || kept.contains(node))
        .map(|(node, solved, now)| (node, if kept.contains(&node) { now } else { (now * solved.inverse() * places[node].rotation).normalize() }))
        .collect();
    turns.into_iter().for_each(|(node, turn)| places[node].rotation = turn);
    Ok(())
}

/// The ids of all placements, targets and socket parents first.
fn ids(stage: &Stage) -> Result<Vec<String>, RuntimeError> {
    let placements: Vec<&Placement> = stage.stands.values().map(|s| &s.placed.placement).collect();
    Ok(order(placements).map_err(RuntimeError::Asset)?.into_iter().map(str::to_string).collect())
}

/// Solves the lookAt of every placement in `subset`, or of all, then aimAt, then moves its socketed children, in dependency order.
/// A socket whose child is not projected (hidden, or outside a silhouette pass) is skipped.
pub(super) fn apply(stage: &mut Stage, subset: Option<&HashSet<String>>) -> Result<(), RuntimeError> {
    for id in ids(stage)? {
        if subset.is_some_and(|s| !s.contains(&id)) {
            continue;
        }
        solve(stage, &id)?;
        for s in &stage[&id].placed.clone().placement.sockets {
            if stage.stands.contains_key(&s.placement_id) {
                attach(stage, &id, s)?;
            }
        }
    }
    Ok(())
}

/// How much larger the sockets that carry a placement will make it. 1 once they have.
pub(super) fn seat(stage: &Stage, id: &str) -> f32 {
    if stage.stands.get(id).is_none_or(|s| s.size.is_some()) {
        return 1.;
    }
    let held = |stand: &Stand| stand.placed.placement.sockets.iter().position(|s| s.placement_id == id);
    let Some((stand, socket)) = stage.stands.values().find_map(|s| Some((s, held(s)?))) else { return 1. };
    let placed: &Placed = &stand.placed;
    let socket = &placed.placement.sockets[socket];
    // Only a socket of the model itself has a size.
    let Some(own) = placed.sockets.get(&socket.joint).filter(|_| !placed.bone_map.contains_key(&socket.joint)) else { return 1. };
    let Ok(joint) = joint(stand, &socket.joint) else { return 1. };
    let size = stand.tree.world(joint).to_scale_rotation_translation().0 * Vec3::from(own.scale);
    size.abs().element_sum() / 3. * seat(stage, &placed.id)
}

/// Puts the socketed children where the joints of `moved` are now, and solves again whatever hangs on or aims at something that is not
/// where it was: the children, what targets a bone of `turned` or of those, and the props that their arms take along. The joints in
/// `kept`, by placement, belong to scores alone.
pub(super) fn follow(
    stage: &mut Stage,
    mut moved: HashSet<String>,
    mut turned: HashSet<String>,
    kept: &HashMap<String, Vec<usize>>,
) -> Result<(), RuntimeError> {
    let mut again = HashSet::new();
    // In this order, whatever a placement hangs on or aims at is done before it.
    for id in &ids(stage)? {
        let placed = stage[id].placed.clone();
        let p = &placed.placement;
        let targets = p.look_at.iter().map(|l| &l.target).chain(p.aim_at.iter().map(|a| &a.target)).chain(p.contacts.iter().filter_map(|c| c.target.as_ref()));
        if again.contains(id) || targets.filter_map(RigTarget::bone).any(|(target, _)| turned.contains(target)) {
            solve_again(stage, id, kept.get(id).map_or(&[], Vec::as_slice))?;
            moved.insert(id.clone());
            turned.insert(id.clone());
            again.extend(p.score.as_ref().and_then(|s| s.prop.clone()));
        }
        for s in p.sockets.iter().filter(|_| moved.contains(id)) {
            if stage.stands.contains_key(&s.placement_id) {
                attach(stage, id, s)?;
                again.insert(s.placement_id.clone());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Mat4;
    use ragatta_capture::tree::{Model, Place, Tree};
    use std::f32::consts::FRAC_PI_2;

    fn rotation_of(m: Mat4) -> Quat {
        m.to_scale_rotation_translation().1
    }

    fn at(translation: Vec3) -> Place {
        Place { translation, ..Place::IDENTITY }
    }

    fn turned(rotation: Quat) -> Place {
        Place { rotation, ..Place::IDENTITY }
    }

    /// Placements that stand at a place, each with a chain of joints.
    fn stage<'a>(stands: impl IntoIterator<Item = (Placement, Place, &'a [(&'a str, Vec3)])>) -> Stage {
        let stand = |(placement, root, joints): (Placement, Place, &[(&str, Vec3)])| {
            let model = Model::of_nodes(joints.iter().enumerate().map(|(above, (name, to))| (name.to_string(), above, at(*to))));
            let placed = Placed {
                id: placement.id.clone(),
                landmarks: vec![],
                pivot: Vec3::ZERO,
                forward: Vec3::Z,
                bone_map: [("arm", "Arm"), ("hand", "Hand")].map(|(b, n)| (b.to_string(), BoneTarget::Node(n.to_string()))).into(),
                rig_profile: None,
                sockets: Default::default(),
                unit_scale: 1.0,
                placement,
            };
            (placed.id.clone(), Stand::new(placed, Tree::new(model.into(), root)))
        };
        Stage { stands: stands.into_iter().map(stand).collect(), camera: None, fitted: Default::default() }
    }

    fn placement(id: &str, v: serde_json::Value) -> Placement {
        let mut v = v;
        v["id"] = id.into();
        v["assetId"] = "A".into();
        serde_json::from_value(v).unwrap()
    }

    /// Root -> Arm at (0,1,0) pointing +Y -> Hand at the arm's +Y 0.5.
    const RIG: [(&str, Vec3); 2] = [("Arm", Vec3::Y), ("Hand", Vec3::new(0.0, 0.5, 0.0))];
    const ARM: usize = 1;
    const HAND: usize = 2;

    #[test]
    fn aim_points_the_axis_and_sockets_follow_the_solved_joint() {
        let p = placement(
            "a",
            serde_json::json!({
                "aimAt": { "joint": "arm", "target": [3.0, 1.0, 0.0], "axis": "+Y" },
                "sockets": [{ "joint": "hand", "placementId": "gun", "offsetM": [0.0, 0.1, 0.0] }]
            }),
        );
        let gun = Place { scale: Vec3::splat(2.0), ..Place::IDENTITY };
        let mut stage = stage([(p, turned(Quat::from_rotation_y(1.0)), &RIG[..]), (placement("gun", serde_json::json!({})), gun, &[])]);
        apply(&mut stage, None).unwrap();
        let hand_at = stage["a"].at(HAND);
        assert!((hand_at - Vec3::new(0.5, 1.0, 0.0)).length() < 1e-4, "the arm points at +X: {hand_at}");
        let g = stage["gun"].tree.places[0];
        assert!((g.translation - Vec3::new(0.6, 1.0, 0.0)).length() < 1e-4, "the gun sits 0.1 m further along the hand: {}", g.translation);
        assert_eq!(g.scale, Vec3::splat(2.0), "the prop keeps its own scale");
        assert_eq!(stage["a"].tree.places[0].rotation, Quat::from_rotation_y(1.0), "the body is not turned");
    }

    #[test]
    fn a_socketed_sprite_follows_the_joint_but_keeps_facing_the_camera() {
        let p = placement("a", serde_json::json!({ "sockets": [{ "joint": "hand", "placementId": "fx", "rotDeg": [0.0, 90.0, 0.0] }] }));
        let facing = Quat::from_rotation_x(0.3);
        let mut stage = stage([(p, turned(Quat::from_rotation_y(1.0)), &RIG[..]), (placement("fx", serde_json::json!({})), Place::IDENTITY, &[])]);
        stage["fx"].facing = Some(facing);
        apply(&mut stage, None).unwrap();
        let t = stage["fx"].tree.places[0];
        assert!((t.translation - Vec3::new(0.0, 1.5, 0.0)).length() < 1e-4, "on the hand: {}", t.translation);
        assert_eq!(t.rotation, facing, "the socket's rotation does not turn a sprite");
    }

    #[test]
    fn look_turns_the_chain_toward_the_target_and_rejects_a_target_on_the_joint() {
        let p = placement("a", serde_json::json!({ "lookAt": { "target": [-5.0, 1.5, 0.0], "joints": ["arm", "hand"] } }));
        let mut turns = stage([(p, Place::IDENTITY, &RIG[..])]);
        apply(&mut turns, None).unwrap();
        // Forward +Z turned to -X: R is a quarter turn about +Y, split over two joints.
        let r = rotation_of(turns["a"].tree.world(HAND));
        assert!((r * Vec3::Z - Vec3::NEG_X).length() < 1e-3, "the last joint faces the target: {}", r * Vec3::Z);
        assert!((rotation_of(turns["a"].tree.world(ARM)) * Vec3::Z - Vec3::new(-1.0, 0.0, 1.0).normalize()).length() < 1e-3);

        let p = placement("a", serde_json::json!({ "lookAt": { "target": [0.0, 1.5, 0.0], "joints": ["hand"] } }));
        assert!(matches!(apply(&mut stage([(p, Place::IDENTITY, &RIG[..])]), None), Err(RuntimeError::Asset(m)) if m.contains("degenerate")));
    }

    #[test]
    fn look_aims_from_the_moved_head_and_corrects_a_posed_head_turn() {
        // The neck tilt moves the head, so the direction must be re-solved from the head's new position.
        let p = placement("a", serde_json::json!({ "lookAt": { "target": [0.0, 2.5, 1.0], "joints": ["arm", "hand"] } }));
        let mut tilted = stage([(p, Place::IDENTITY, &RIG[..])]);
        apply(&mut tilted, None).unwrap();
        let gaze = rotation_of(tilted["a"].tree.world(HAND)) * Vec3::Z;
        let want = (Vec3::new(0.0, 2.5, 1.0) - tilted["a"].at(HAND)).normalize();
        assert!(gaze.dot(want) > 0.9999, "gaze {gaze} vs direction to the target {want}");

        // A pose turned the head a quarter turn after the rest capture; weight 1 still looks straight ahead at the target.
        let look = |weight: f32| {
            let p = placement("a", serde_json::json!({ "lookAt": { "target": [0.0, 1.5, 5.0], "joints": ["hand"], "weight": weight } }));
            let mut stage = stage([(p, Place::IDENTITY, &RIG[..])]);
            let stand = &mut stage["a"];
            stand.gaze = rest_gaze(stand);
            stand.tree.places[HAND].rotation = Quat::from_rotation_y(FRAC_PI_2);
            apply(&mut stage, None).unwrap();
            rotation_of(stage["a"].tree.world(HAND)) * Vec3::Z
        };
        assert!(look(1.0).dot(Vec3::Z) > 0.9999, "the posed head is turned back to the target: {}", look(1.0));
        assert!(look(0.0).dot(Vec3::X) > 0.9999, "weight 0 keeps the posed head: {}", look(0.0));
    }

    /// An elbow that swings to a place, on an actor that is turned, moved and larger.
    #[test]
    fn an_elbow_swings_without_its_hand_unless_the_arm_is_straight() {
        let swing = |elbow: Vec3| {
            let p = placement("a", serde_json::json!({ "contacts": [{ "limb": "leftHand", "poleAt": [0.0, 3.0, 5.0] }] }));
            let root = Place { translation: Vec3::new(4.0, 1.0, 0.0), rotation: Quat::from_rotation_y(1.0), scale: Vec3::splat(2.0) };
            let arm = [("upper_arm.L", Vec3::Y), ("forearm.L", elbow), ("hand.L", Vec3::X - elbow)];
            let mut stage = stage([(p, root, &arm[..])]);
            let before = stage["a"].tree.world(3);
            apply(&mut stage, None).unwrap();
            let stand = &stage["a"];
            assert!(stand.tree.world(3).abs_diff_eq(before, 1e-5), "the hand keeps its place and its turn");
            (root.matrix().inverse().transform_point3(stand.at(2)) - Vec3::Y, stand.contacts.as_ref().unwrap()[0].degenerate)
        };
        // The shoulder is 2 m above the place of the actor, so a place at 3 m and 5 m ahead is 1 m up and 5 m ahead of it.
        let (elbow, degenerate) = swing(Vec3::new(0.5, -0.3, 0.0));
        let want = Vec3::new(0.5, 0.0, 0.0) + Vec3::new(0.0, 1.0, 5.0).normalize() * 0.3;
        assert!((elbow - want).length() < 1e-4 && !degenerate, "{elbow} vs {want}");
        let (elbow, degenerate) = swing(Vec3::new(0.5, 0.0, 0.0));
        assert!((elbow - Vec3::new(0.5, 0.0, 0.0)).length() < 1e-5 && degenerate, "a straight arm has no side: {elbow}");
    }

    #[test]
    fn an_elbow_swings_without_its_hand_on_a_stretched_actor() {
        for weight in [0.5, 1.0] {
            let p = placement("a", serde_json::json!({ "contacts": [{ "limb": "leftHand", "pole": [0, 0, 1], "weight": weight }] }));
            let arm = [("upper_arm.L", Vec3::ZERO), ("forearm.L", Vec3::new(0.5, 0.0, 0.5)), ("hand.L", Vec3::new(0.5, 1.0, -0.5))];
            let mut stage = stage([(p, Place { scale: Vec3::new(2.0, 1.0, 1.0), ..Place::IDENTITY }, &arm[..])]);
            let (elbow, before) = (stage["a"].at(2), stage["a"].at(3));
            apply(&mut stage, None).unwrap();
            let (mid, hand) = (stage["a"].at(2), stage["a"].at(3));
            assert!((hand - before).length() < 1e-5, "weight {weight}: {hand} vs {before}");
            assert!((mid - elbow).length() > 0.05);
            if weight == 1.0 {
                let side = mid.reject_from(before).normalize();
                assert!(side.dot(Vec3::Z) > 0.999, "{side}");
            }
        }
    }

    #[test]
    fn aim_keeps_world_alignment_under_a_non_uniformly_scaled_parent() {
        let p = placement("a", serde_json::json!({ "aimAt": { "joint": "arm", "target": [1.0, 2.0, 0.0], "axis": "+Y" } }));
        let mut stage = stage([(p, Place { scale: Vec3::new(2.0, 1.0, 1.0), ..Place::IDENTITY }, &RIG[..])]);
        apply(&mut stage, None).unwrap();
        let along = (stage["a"].at(HAND) - stage["a"].at(ARM)).normalize();
        assert!(along.dot(Vec3::new(1.0, 1.0, 0.0).normalize()) > 0.9999, "the arm points at the target: {along}");
    }
}
