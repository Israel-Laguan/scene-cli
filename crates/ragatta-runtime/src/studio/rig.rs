//! T-057 sockets and T-062 lookAt/aimAt, applied once per projection after every pose, variation and clip has been evaluated.
//! Placements are solved in `ragatta_core::rig::order` (targets and socket parents first). World matrices are composed from
//! local `Transform`s, never the cached `GlobalTransform`, so an edit earlier in this pass is seen by the ones after it.

use super::util::{descendants, euler_deg};
use super::*;
use ragatta_capture::frame::ContactObservation;
use ragatta_core::rig::{RigTarget, SocketOffsetMode, axis_vec, order, solve_two_bone_ik};
use ragatta_core::{AimAt, CanonicalBone, ContactConstraint, LookAt, Socket};

/// Set by `spawn_content` when a projected placement has a socket, lookAt, aimAt or contacts; taken by the rig pass.
#[derive(Resource)]
pub(super) struct RigPending;

/// Achieved contact positions and residuals recorded by `apply()` (F-036).
#[derive(Component, Clone, Default)]
pub(super) struct SolvedContacts(pub Vec<ContactObservation>);

/// How much larger than its own size a socket of the model makes a placement.
#[derive(Component)]
pub(super) struct SocketSize(pub(super) Vec3);

/// The joints that a placement's lookAt, aimAt, contacts and grip move, before and after, to solve those again.
#[derive(Component)]
struct Solved(Vec<(Entity, Transform, Quat)>);

/// Below this distance (metres) a target gives no direction.
const DEGENERATE_M: f32 = 1e-4;
/// lookAt passes: each re-aims from where the previous one left the last joint (a neck turn moves the head).
const LOOK_PASSES: usize = 8;

/// The last lookAt joint's gaze in its own space, captured at rest (before poses and clips land): the direction that maps to
/// the asset's forward axis when the rig stands in its rest pose. lookAt turns this, so a posed head turn is corrected too.
#[derive(Component)]
pub(super) struct RestGaze(Vec3);

/// Records `RestGaze` for a placement with a lookAt. A missing joint is left for the rig pass to report.
pub(super) fn capture_rest_gaze(world: &mut World, root: Entity) {
    let Some(placed) = world.get::<Placed>(root).cloned() else { return };
    let Some(last) = placed.placement.look_at.as_ref().and_then(|l| l.joints.last()).and_then(|j| joint(world, root, &placed, j).ok()) else { return };
    let forward = global(world, root).transform_vector3(placed.forward);
    let local = global(world, last).inverse().transform_vector3(forward);
    world.entity_mut(root).insert(RestGaze(local));
}

pub(super) fn global(world: &World, e: Entity) -> Mat4 {
    let local = world.get::<Transform>(e).map_or(Mat4::IDENTITY, |t| t.to_matrix());
    world.get::<ChildOf>(e).map_or(local, |c| global(world, c.parent()) * local)
}

/// The node behind canonical `joint` of the placement rooted at `root` (unmapped names are node names, as for landmarks).
pub(super) fn joint(world: &World, root: Entity, placed: &Placed, joint: &str) -> Result<Entity, RuntimeError> {
    let node = placed
        .bone_map
        .get(joint)
        .map(BoneTarget::node)
        .or_else(|| placed.sockets.get(joint).map(|s| s.joint.as_str()))
        .or_else(|| {
            placed.rig_profile.as_ref().and_then(|rp| CanonicalBone::from_str_any(joint).and_then(|b| rp.bones.get(&b).map(|bp| bp.node_name.as_str())))
        })
        .unwrap_or(joint);
    descendants(world, root)
        .into_iter()
        .find(|&e| world.get::<Name>(e).is_some_and(|n| n.as_str() == node))
        .ok_or_else(|| RuntimeError::Asset(format!("placement `{}`: the model has no node `{node}` for joint `{joint}`", placed.id)))
}

/// Every root of the projection by its placement's id.
pub(super) fn roots(world: &mut World) -> HashMap<String, (Entity, Placed)> {
    world.query::<(Entity, &Placed)>().iter(world).map(|(e, p)| (p.id.clone(), (e, p.clone()))).collect()
}

/// Turns `e` about its own origin so world direction `from`, carried by `e` or a descendant, points along `to`. Solved in the
/// parent's space, so a non-uniformly scaled parent still ends up with the world directions aligned.
fn turn(world: &mut World, e: Entity, from: Vec3, to: Vec3) {
    let inv = world.get::<ChildOf>(e).map_or(Mat4::IDENTITY, |c| global(world, c.parent()).inverse());
    let (a, b) = (inv.transform_vector3(from).normalize_or_zero(), inv.transform_vector3(to).normalize_or_zero());
    if let (false, false, Some(mut t)) = (a == Vec3::ZERO, b == Vec3::ZERO, world.get_mut::<Transform>(e)) {
        t.rotation = (Quat::from_rotation_arc(a, b) * t.rotation).normalize();
    }
}

fn target_pos(world: &World, roots: &HashMap<String, (Entity, Placed)>, who: &str, what: &str, t: &RigTarget) -> Result<Vec3, RuntimeError> {
    match t {
        RigTarget::Point(p) => Ok(Vec3::from(*p)),
        RigTarget::Bone(s) => {
            let unresolved = || RuntimeError::Asset(format!("placement `{who}`: {what} target `{s}` is not in the frame"));
            let (pid, bone) = t.bone().ok_or_else(unresolved)?;
            let (root, placed) = roots.get(pid).ok_or_else(unresolved)?;
            Ok(global(world, joint(world, *root, placed, bone)?).w_axis.truncate())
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

fn look(world: &mut World, roots: &HashMap<String, (Entity, Placed)>, root: Entity, placed: &Placed, l: &LookAt) -> Result<(), RuntimeError> {
    let joints = l.joints.iter().map(|j| joint(world, root, placed, j)).collect::<Result<Vec<_>, _>>()?;
    let last = *joints.last().expect("validated: at least one joint");
    // Without a rest capture (a root not spawned by the glTF pass), the evaluated head is taken to face the body's forward axis.
    let local = match world.get::<RestGaze>(root) {
        Some(g) => g.0,
        None => global(world, last).inverse().transform_vector3(global(world, root).transform_vector3(placed.forward)),
    };
    let gaze = |world: &World| global(world, last).transform_vector3(local).normalize_or_zero();
    let start = gaze(world);
    if start == Vec3::ZERO {
        return Err(RuntimeError::Asset(format!("placement `{}`: lookAt has no forward axis", placed.id)));
    }
    let to = target_pos(world, roots, &placed.id, "lookAt", &l.target)?;
    for _ in 0..LOOK_PASSES {
        let d = direction(&placed.id, "lookAt", global(world, last).w_axis.truncate(), to)?;
        // `weight` of the way from the evaluated gaze to the target, seen from where the last joint is now.
        let goal = Quat::IDENTITY.slerp(Quat::from_rotation_arc(start, d), l.weight) * start;
        // Each joint takes an equal share of what remains; the last one closes the gap.
        for (i, &e) in joints.iter().enumerate() {
            let g = gaze(world);
            let step = Quat::IDENTITY.slerp(Quat::from_rotation_arc(g, goal), 1.0 / (joints.len() - i) as f32);
            turn(world, e, g, step * g);
        }
    }
    Ok(())
}

fn aim(world: &mut World, roots: &HashMap<String, (Entity, Placed)>, root: Entity, placed: &Placed, a: &AimAt) -> Result<(), RuntimeError> {
    let e = joint(world, root, placed, &a.joint)?;
    let axis = axis_vec(&a.axis).ok_or_else(|| RuntimeError::Asset(format!("placement `{}`: aimAt axis `{}`", placed.id, a.axis)))?;
    let g = global(world, e);
    let current = g.transform_vector3(Vec3::from(axis)).normalize_or_zero();
    if current == Vec3::ZERO {
        return Err(RuntimeError::Asset(format!("placement `{}`: degenerate aimAt axis", placed.id)));
    }
    let to = target_pos(world, roots, &placed.id, "aimAt", &a.target)?;
    let d = direction(&placed.id, "aimAt", g.w_axis.truncate(), to)?;
    turn(world, e, current, d);
    Ok(())
}

/// Puts the child's root on the joint: offsets in metres (or scaled by canonical bone length / head size), the child keeping its own scale and pivot.
/// A socket of the model itself adds its own place, and gives the child the size of that part of the body.
fn attach(world: &mut World, root: Entity, placed: &Placed, s: &Socket, child: (Entity, &Placed)) -> Result<(), RuntimeError> {
    let joint_entity = joint(world, root, placed, &s.joint)?;
    let selected_node_name = world.get::<Name>(joint_entity).map(|name| name.as_str());
    let (js, jr, jt) = global(world, joint_entity).to_scale_rotation_translation();
    let own = placed.sockets.get(&s.joint).filter(|_| !placed.bone_map.contains_key(&s.joint));
    let (jr, jt) = own.map_or((jr, jt), |own| (jr * euler_deg(own.rot_deg), jt + jr * (js * Vec3::from(own.offset_m))));
    let (frame_rot, offset_vec) = match s.offset_mode {
        SocketOffsetMode::Metric => (jr, Vec3::from(s.offset_m)),
        SocketOffsetMode::BoneLength | SocketOffsetMode::HeadSize => {
            let placement_scale = Vec3::from(placed.placement.transform.scale) * world.get::<SocketSize>(root).map_or(Vec3::ONE, |s| s.0);
            let avg_scale = ((placement_scale.x.abs() + placement_scale.y.abs() + placement_scale.z.abs()) / 3.0).max(1e-4) * placed.unit_scale;
            let bone = CanonicalBone::from_str_any(&s.joint);
            let prof_bone = placed.rig_profile.as_ref().and_then(|profile| {
                bone.and_then(|canonical| profile.bones.get(&canonical))
                    .or_else(|| profile.bones.values().find(|entry| Some(entry.node_name.as_str()) == selected_node_name))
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
    let rotation = world.get::<super::sprite::Billboard>(child.0).map_or(frame_rot * euler_deg(s.rot_deg), |b| b.0);
    if let Some(mut t) = world.get_mut::<Transform>(child.0) {
        // Sockets can be placed again after a gaze, so the size counts from the placement and not from what is there.
        let size = own.map_or(Vec3::ONE, |own| js * Vec3::from(own.scale));
        if own.is_some() {
            t.scale = Vec3::from(child.1.placement.transform.scale) * child.1.unit_scale * size;
        }
        t.rotation = rotation;
        t.translation = jt + frame_rot * offset_vec - rotation * (child.1.pivot * size);
        if own.is_some() {
            world.entity_mut(child.0).insert(SocketSize(size));
        }
    }
    Ok(())
}

/// Moves a placement so its lowest active foot sole reaches its floor before world-space rig targets are solved.
fn ground(world: &mut World, root: Entity, placed: &Placed, contacts: &[ContactConstraint]) {
    let placement_scale = Vec3::from(placed.placement.transform.scale) * world.get::<SocketSize>(root).map_or(Vec3::ONE, |s| s.0);
    let avg_scale = ((placement_scale.x.abs() + placement_scale.y.abs() + placement_scale.z.abs()) / 3.0).max(1e-4) * placed.unit_scale;
    let sole_l = placed.rig_profile.as_ref().map_or(0.06, |p| p.sole_offset_l_m) * avg_scale;
    let sole_r = placed.rig_profile.as_ref().map_or(0.06, |p| p.sole_offset_r_m) * avg_scale;
    let mut shift = None;
    for contact in contacts {
        if contact.limb.is_foot()
            && let Some(floor_y) = contact.floor_y
            && let Ok(end) = joint(world, root, placed, contact.limb.chain_bones().2)
        {
            let sole_offset = if matches!(contact.limb, ragatta_core::ContactLimb::LeftFoot) { sole_l } else { sole_r };
            let required_shift = floor_y - (global(world, end).w_axis.y - sole_offset);
            shift = Some(shift.map_or(required_shift, |current: f32| current.max(required_shift)));
        }
    }
    if let Some(dy) = shift
        && let Some(mut transform) = world.get_mut::<Transform>(root)
    {
        transform.translation.y += dy;
    }
}

/// Turns `e` about its own origin by a rotation of the world.
fn turn_by(world: &mut World, e: Entity, delta: Quat) {
    let parent_inv = world.get::<ChildOf>(e).map_or(Quat::IDENTITY, |c| global(world, c.parent()).to_scale_rotation_translation().1.inverse());
    let local = (parent_inv * delta * parent_inv.inverse()).normalize();
    if let Some(mut t) = world.get_mut::<Transform>(e) {
        t.rotation = (local * t.rotation).normalize();
    }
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
fn solve_contacts(
    world: &mut World,
    roots: &HashMap<String, (Entity, Placed)>,
    root: Entity,
    placed: &Placed,
    contacts: &[ContactConstraint],
) -> Result<Vec<ContactObservation>, RuntimeError> {
    if contacts.is_empty() {
        return Ok(Vec::new());
    }
    let placement_scale = Vec3::from(placed.placement.transform.scale) * world.get::<SocketSize>(root).map_or(Vec3::ONE, |s| s.0);
    let avg_scale = ((placement_scale.x.abs() + placement_scale.y.abs() + placement_scale.z.abs()) / 3.0).max(1e-4) * placed.unit_scale;
    let sole_l = placed.rig_profile.as_ref().map_or(0.06, |p| p.sole_offset_l_m) * avg_scale;
    let sole_r = placed.rig_profile.as_ref().map_or(0.06, |p| p.sole_offset_r_m) * avg_scale;

    // Solve every constraint, then report achieved positions from the final pose.
    let mut solved = Vec::with_capacity(contacts.len());
    for c in contacts {
        let (u_name, m_name, e_name) = c.limb.chain_bones();
        let u_e = joint(world, root, placed, u_name)?;
        let m_e = joint(world, root, placed, m_name)?;
        let e_e = joint(world, root, placed, e_name)?;

        let sole_off = if c.limb.is_foot() { if matches!(c.limb, ragatta_core::ContactLimb::LeftFoot) { sole_l } else { sole_r } } else { 0.0 };
        let [u_pos, m_pos, e_pos] = [u_e, m_e, e_e].map(|e| global(world, e).w_axis.truncate());
        let root_rot = global(world, root).to_scale_rotation_translation().1;
        let default_pole = if c.limb.is_foot() { root_rot * Vec3::Z } else { root_rot * Vec3::NEG_Z };
        let pole_at = c.pole_at.map(|at| super::performance::stands(world, root, placed).point(at.into()) - u_pos);
        let pole_dir = c.pole.map(Vec3::from).or(pole_at).unwrap_or(default_pole);
        let w = c.weight.clamp(0.0, 1.0);

        let Some(target) = &c.target else {
            let held = super::grip::rigid(global(world, e_e));
            // In the space of the parent, so that a scale that is not uniform does not move the hand or foot.
            let inv = world.get::<ChildOf>(u_e).map_or(Mat4::IDENTITY, |p| global(world, p.parent()).inverse());
            let [upper, mid, end] = [u_pos, m_pos, e_pos].map(|p| inv.transform_point3(p));
            let swing = swing(mid - upper, end - upper, inv.transform_vector3(pole_dir), w);
            if let (Some(delta), Some(mut t)) = (swing, world.get_mut::<Transform>(u_e)) {
                t.rotation = (delta * t.rotation).normalize();
                // The hand or foot keeps its turn too.
                super::grip::put(world, e_e, held, false);
            }
            solved.push((c.limb, e_e, e_pos - Vec3::Y * sole_off, sole_off, false, swing.is_none()));
            continue;
        };
        let mut target_pos = target_pos(world, roots, &placed.id, "contact", target)?;
        if let Some(fy) = c.floor_y
            && c.limb.is_foot()
        {
            target_pos.y = fy;
        }
        let joint_target = target_pos + Vec3::Y * sole_off;

        let (upper_delta, mid_delta, clamped, degenerate) = solve_two_bone_ik(u_pos, m_pos, e_pos, joint_target, pole_dir);
        if !degenerate && w > 0.0 {
            turn_by(world, u_e, Quat::IDENTITY.slerp(upper_delta, w));
            turn_by(world, m_e, Quat::IDENTITY.slerp(mid_delta, w));
        }
        solved.push((c.limb, e_e, target_pos, sole_off, clamped, degenerate));
    }
    Ok(solved
        .into_iter()
        .map(|(limb, end, target_pos, sole_off, clamped, degenerate)| {
            let achieved_pos = global(world, end).w_axis.truncate() - Vec3::Y * sole_off;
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
fn solve(world: &mut World, roots: &HashMap<String, (Entity, Placed)>, root: Entity, placed: &Placed) -> Result<(), RuntimeError> {
    let p = &placed.placement;
    let limbs = p.contacts.iter().flat_map(|c| <[&str; 3]>::from(c.limb.chain_bones()));
    let names = p
        .look_at
        .iter()
        .flat_map(|l| &l.joints)
        .chain(p.aim_at.iter().map(|a| &a.joint))
        .map(String::as_str)
        .chain(limbs)
        .chain(super::grip::arms(world, root));
    let before: Vec<_> = names.filter_map(|n| joint(world, root, placed, n).ok()).filter_map(|e| Some((e, *world.get::<Transform>(e)?))).collect();
    if !placed.placement.contacts.is_empty() {
        ground(world, root, placed, &placed.placement.contacts);
    }
    if let Some(l) = &placed.placement.look_at {
        look(world, roots, root, placed, l)?;
    }
    if let Some(a) = &placed.placement.aim_at {
        aim(world, roots, root, placed, a)?;
    }
    let mut solved = solve_contacts(world, roots, root, placed, &placed.placement.contacts)?;
    let gripped = super::grip::reach(world, roots, root, placed);
    // A hand that has gone to a prop is not at its contact any more.
    solved.retain(|c| gripped.iter().all(|g| g.limb != c.limb));
    solved.extend(gripped);
    if !solved.is_empty() {
        world.entity_mut(root).insert(SolvedContacts(solved));
    }
    // A grip can move a prop without any joint of the actor.
    if !before.is_empty() || world.get::<super::grip::Holding>(root).is_some() {
        let turns = before.into_iter().map(|(e, before)| (e, before, turn_at(world, e))).collect();
        world.entity_mut(root).insert(Solved(turns));
    }
    Ok(())
}

fn turn_at(world: &World, e: Entity) -> Quat {
    world.get::<Transform>(e).map_or(Quat::IDENTITY, |t| t.rotation)
}

fn set_turn(world: &mut World, e: Entity, turn: Quat) {
    if let Some(mut t) = world.get_mut::<Transform>(e) {
        t.rotation = turn;
    }
}

/// Solves a placement's constraints again from where it is now. What its score turned since the last time stays on top, and the
/// joints in `kept` stay as they are.
fn solve_again(
    world: &mut World,
    roots: &HashMap<String, (Entity, Placed)>,
    root: Entity,
    placed: &Placed,
    kept: &std::collections::HashSet<Entity>,
) -> Result<(), RuntimeError> {
    let Some(last) = world.entity_mut(root).take::<Solved>() else { return Ok(()) };
    let now: Vec<_> = last.0.iter().map(|(e, _, solved)| (*e, *solved, turn_at(world, *e))).collect();
    for (e, before, _) in last.0 {
        if let Some(mut t) = world.get_mut::<Transform>(e) {
            *t = before;
        }
    }
    solve(world, roots, root, placed)?;
    // Read all first: a joint can be in the list twice.
    let turns: Vec<_> = now
        .into_iter()
        .filter(|(e, solved, now)| solved != now || kept.contains(e))
        .map(|(e, solved, now)| (e, if kept.contains(&e) { now } else { (now * solved.inverse() * turn_at(world, e)).normalize() }))
        .collect();
    turns.into_iter().for_each(|(e, turn)| set_turn(world, e, turn));
    Ok(())
}

/// Solves every projected placement's lookAt, then aimAt, then moves its socketed children, in dependency order.
/// A socket whose child is not projected (hidden, or outside a silhouette pass) is skipped.
pub(super) fn apply(world: &mut World) -> Result<(), RuntimeError> {
    let roots = roots(world);
    let placements: Vec<&Placement> = roots.values().map(|(_, p)| &p.placement).collect();
    let ids: Vec<String> = order(placements).map_err(RuntimeError::Asset)?.into_iter().map(str::to_string).collect();
    let subset = world.remove_resource::<super::effects::RigSubset>();
    for id in ids {
        if subset.as_ref().is_some_and(|s| !s.0.contains(&id)) {
            continue;
        }
        let (root, placed) = &roots[&id];
        solve(world, &roots, *root, placed)?;
        for s in &placed.placement.sockets {
            if let Some((child, cp)) = roots.get(&s.placement_id) {
                attach(world, *root, placed, s, (*child, cp))?;
            }
        }
    }
    Ok(())
}

/// How much larger the sockets that carry a placement will make it. 1 once they have.
pub(super) fn seat(world: &World, roots: &HashMap<String, (Entity, Placed)>, id: &str) -> f32 {
    if roots.get(id).is_none_or(|(root, _)| world.get::<SocketSize>(*root).is_some()) {
        return 1.;
    }
    let held = |(root, placed): &(Entity, Placed)| Some((*root, placed.clone(), placed.placement.sockets.iter().find(|s| s.placement_id == id)?.clone()));
    let Some((root, placed, socket)) = roots.values().find_map(held) else { return 1. };
    // Only a socket of the model itself has a size.
    let Some(own) = placed.sockets.get(&socket.joint).filter(|_| !placed.bone_map.contains_key(&socket.joint)) else { return 1. };
    let Ok(joint) = joint(world, root, &placed, &socket.joint) else { return 1. };
    let size = global(world, joint).to_scale_rotation_translation().0 * Vec3::from(own.scale);
    size.abs().element_sum() / 3. * seat(world, roots, &placed.id)
}

/// Puts the socketed children where the joints of `moved` are now, and solves again whatever hangs on or aims at something that is not
/// where it was: the children, what targets a bone of `turned` or of those, and the props that their arms take along. The joints in
/// `kept` belong to scores alone.
pub(super) fn follow(
    world: &mut World,
    mut moved: std::collections::HashSet<String>,
    mut turned: std::collections::HashSet<String>,
    kept: &std::collections::HashSet<Entity>,
) -> Result<(), RuntimeError> {
    let roots = roots(world);
    let placements: Vec<&Placement> = roots.values().map(|(_, p)| &p.placement).collect();
    let ids: Vec<String> = order(placements).map_err(RuntimeError::Asset)?.into_iter().map(str::to_string).collect();
    let mut again = std::collections::HashSet::new();
    // In this order, whatever a placement hangs on or aims at is done before it.
    for id in &ids {
        let (root, placed) = &roots[id];
        let p = &placed.placement;
        let targets = p.look_at.iter().map(|l| &l.target).chain(p.aim_at.iter().map(|a| &a.target)).chain(p.contacts.iter().filter_map(|c| c.target.as_ref()));
        if again.contains(id) || targets.filter_map(RigTarget::bone).any(|(target, _)| turned.contains(target)) {
            solve_again(world, &roots, *root, placed, kept)?;
            moved.insert(id.clone());
            turned.insert(id.clone());
            again.extend(p.score.as_ref().and_then(|s| s.prop.clone()));
        }
        for s in p.sockets.iter().filter(|_| moved.contains(id)) {
            if let Some((child, cp)) = roots.get(&s.placement_id) {
                attach(world, *root, placed, s, (*child, cp))?;
                again.insert(s.placement_id.clone());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn rotation_of(m: Mat4) -> Quat {
        m.to_scale_rotation_translation().1
    }

    fn pos(world: &World, e: Entity) -> Vec3 {
        global(world, e).w_axis.truncate()
    }

    fn placed(id: &str, placement: Placement, bones: &[(&str, &str)]) -> Placed {
        Placed {
            id: id.into(),
            landmarks: vec![],
            pivot: Vec3::ZERO,
            forward: Vec3::Z,
            bone_map: bones.iter().map(|(b, n)| (b.to_string(), BoneTarget::Node(n.to_string()))).collect(),
            rig_profile: None,
            sockets: Default::default(),
            unit_scale: 1.0,
            placement,
        }
    }

    fn placement(id: &str, v: serde_json::Value) -> Placement {
        let mut v = v;
        v["id"] = id.into();
        v["assetId"] = "A".into();
        serde_json::from_value(v).unwrap()
    }

    /// Root (turned 90 degrees about Y) -> Arm at (0,1,0) pointing +Y -> Hand at the arm's +Y 0.5.
    fn rig(world: &mut World, root_rot: Quat, p: Placement) -> (Entity, Entity, Entity) {
        let root = world.spawn((Transform::from_rotation(root_rot), placed("a", p, &[("arm", "Arm"), ("hand", "Hand")]))).id();
        let arm = world.spawn((Name::new("Arm"), Transform::from_xyz(0.0, 1.0, 0.0), ChildOf(root))).id();
        let hand = world.spawn((Name::new("Hand"), Transform::from_xyz(0.0, 0.5, 0.0), ChildOf(arm))).id();
        world.flush();
        (root, arm, hand)
    }

    #[test]
    fn aim_points_the_axis_and_sockets_follow_the_solved_joint() {
        let mut world = World::new();
        let p = placement(
            "a",
            serde_json::json!({
                "aimAt": { "joint": "arm", "target": [3.0, 1.0, 0.0], "axis": "+Y" },
                "sockets": [{ "joint": "hand", "placementId": "gun", "offsetM": [0.0, 0.1, 0.0] }]
            }),
        );
        let (root, _, hand) = rig(&mut world, Quat::from_rotation_y(1.0), p);
        let gun = world.spawn((Transform::from_scale(Vec3::splat(2.0)), placed("gun", placement("gun", serde_json::json!({})), &[]))).id();
        world.flush();
        apply(&mut world).unwrap();
        let hand_at = global(&world, hand).w_axis.truncate();
        assert!((hand_at - Vec3::new(0.5, 1.0, 0.0)).length() < 1e-4, "the arm points at +X: {hand_at}");
        let g = world.get::<Transform>(gun).unwrap();
        assert!((g.translation - Vec3::new(0.6, 1.0, 0.0)).length() < 1e-4, "the gun sits 0.1 m further along the hand: {}", g.translation);
        assert_eq!(g.scale, Vec3::splat(2.0), "the prop keeps its own scale");
        assert_eq!(world.get::<Transform>(root).unwrap().rotation, Quat::from_rotation_y(1.0), "the body is not turned");
    }

    #[test]
    fn a_socketed_sprite_follows_the_joint_but_keeps_facing_the_camera() {
        let mut world = World::new();
        let p = placement("a", serde_json::json!({ "sockets": [{ "joint": "hand", "placementId": "fx", "rotDeg": [0.0, 90.0, 0.0] }] }));
        rig(&mut world, Quat::from_rotation_y(1.0), p);
        let facing = Quat::from_rotation_x(0.3);
        let fx = world.spawn((Transform::default(), super::super::sprite::Billboard(facing), placed("fx", placement("fx", serde_json::json!({})), &[]))).id();
        world.flush();
        apply(&mut world).unwrap();
        let t = world.get::<Transform>(fx).unwrap();
        assert!((t.translation - Vec3::new(0.0, 1.5, 0.0)).length() < 1e-4, "on the hand: {}", t.translation);
        assert_eq!(t.rotation, facing, "the socket's rotation does not turn a sprite");
    }

    #[test]
    fn look_turns_the_chain_toward_the_target_and_rejects_a_target_on_the_joint() {
        let mut world = World::new();
        let p = placement("a", serde_json::json!({ "lookAt": { "target": [-5.0, 1.5, 0.0], "joints": ["arm", "hand"] } }));
        let (_, arm, hand) = rig(&mut world, Quat::IDENTITY, p);
        apply(&mut world).unwrap();
        // Forward +Z turned to -X: R is a quarter turn about +Y, split over two joints.
        let r = rotation_of(global(&world, hand));
        assert!((r * Vec3::Z - Vec3::NEG_X).length() < 1e-3, "the last joint faces the target: {}", r * Vec3::Z);
        assert!((rotation_of(global(&world, arm)) * Vec3::Z - Vec3::new(-1.0, 0.0, 1.0).normalize()).length() < 1e-3);

        let mut world = World::new();
        let p = placement("a", serde_json::json!({ "lookAt": { "target": [0.0, 1.5, 0.0], "joints": ["hand"] } }));
        rig(&mut world, Quat::IDENTITY, p);
        assert!(matches!(apply(&mut world), Err(RuntimeError::Asset(m)) if m.contains("degenerate")));
    }

    #[test]
    fn look_aims_from_the_moved_head_and_corrects_a_posed_head_turn() {
        // The neck tilt moves the head, so the direction must be re-solved from the head's new position.
        let mut world = World::new();
        let p = placement("a", serde_json::json!({ "lookAt": { "target": [0.0, 2.5, 1.0], "joints": ["arm", "hand"] } }));
        let (_, _, hand) = rig(&mut world, Quat::IDENTITY, p);
        apply(&mut world).unwrap();
        let gaze = rotation_of(global(&world, hand)) * Vec3::Z;
        let want = (Vec3::new(0.0, 2.5, 1.0) - pos(&world, hand)).normalize();
        assert!(gaze.dot(want) > 0.9999, "gaze {gaze} vs direction to the target {want}");

        // A pose turned the head a quarter turn after the rest capture; weight 1 still looks straight ahead at the target.
        let look = |weight: f32| {
            let mut world = World::new();
            let p = placement("a", serde_json::json!({ "lookAt": { "target": [0.0, 1.5, 5.0], "joints": ["hand"], "weight": weight } }));
            let (root, _, hand) = rig(&mut world, Quat::IDENTITY, p);
            capture_rest_gaze(&mut world, root);
            world.get_mut::<Transform>(hand).unwrap().rotation = Quat::from_rotation_y(FRAC_PI_2);
            apply(&mut world).unwrap();
            rotation_of(global(&world, hand)) * Vec3::Z
        };
        assert!(look(1.0).dot(Vec3::Z) > 0.9999, "the posed head is turned back to the target: {}", look(1.0));
        assert!(look(0.0).dot(Vec3::X) > 0.9999, "weight 0 keeps the posed head: {}", look(0.0));
    }

    /// An elbow that swings to a place, on an actor that is turned, moved and larger.
    #[test]
    fn an_elbow_swings_without_its_hand_unless_the_arm_is_straight() {
        let swing = |elbow: Vec3| {
            let mut world = World::new();
            let p = placement("a", serde_json::json!({ "contacts": [{ "limb": "leftHand", "poleAt": [0.0, 3.0, 5.0] }] }));
            let at = Transform::from_xyz(4.0, 1.0, 0.0).with_rotation(Quat::from_rotation_y(1.0)).with_scale(Vec3::splat(2.0));
            let root = world.spawn((at, placed("a", p, &[]))).id();
            let upper = world.spawn((Name::new("upper_arm.L"), Transform::from_xyz(0.0, 1.0, 0.0), ChildOf(root))).id();
            let mid = world.spawn((Name::new("forearm.L"), Transform::from_translation(elbow), ChildOf(upper))).id();
            let hand = world.spawn((Name::new("hand.L"), Transform::from_translation(Vec3::X - elbow), ChildOf(mid))).id();
            world.flush();
            let before = global(&world, hand);
            apply(&mut world).unwrap();
            assert!(global(&world, hand).abs_diff_eq(before, 1e-5), "the hand keeps its place and its turn");
            let solved = world.get::<SolvedContacts>(root).unwrap().0[0].clone();
            (at.to_matrix().inverse().transform_point3(pos(&world, mid)) - Vec3::Y, solved.degenerate)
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
            let mut world = World::new();
            let p = placement("a", serde_json::json!({ "contacts": [{ "limb": "leftHand", "pole": [0, 0, 1], "weight": weight }] }));
            let root = world.spawn((Transform::from_scale(Vec3::new(2.0, 1.0, 1.0)), placed("a", p, &[]))).id();
            let upper = world.spawn((Name::new("upper_arm.L"), Transform::default(), ChildOf(root))).id();
            let mid = world.spawn((Name::new("forearm.L"), Transform::from_xyz(0.5, 0.0, 0.5), ChildOf(upper))).id();
            let hand = world.spawn((Name::new("hand.L"), Transform::from_xyz(0.5, 1.0, -0.5), ChildOf(mid))).id();
            world.flush();
            let (elbow, before) = (pos(&world, mid), pos(&world, hand));
            apply(&mut world).unwrap();
            assert!((pos(&world, hand) - before).length() < 1e-5, "weight {weight}: {} vs {before}", pos(&world, hand));
            assert!((pos(&world, mid) - elbow).length() > 0.05);
            if weight == 1.0 {
                let side = pos(&world, mid).reject_from(before).normalize();
                assert!(side.dot(Vec3::Z) > 0.999, "{side}");
            }
        }
    }

    #[test]
    fn aim_keeps_world_alignment_under_a_non_uniformly_scaled_parent() {
        let mut world = World::new();
        let p = placement("a", serde_json::json!({ "aimAt": { "joint": "arm", "target": [1.0, 2.0, 0.0], "axis": "+Y" } }));
        let (root, arm, hand) = rig(&mut world, Quat::IDENTITY, p);
        world.get_mut::<Transform>(root).unwrap().scale = Vec3::new(2.0, 1.0, 1.0);
        apply(&mut world).unwrap();
        let along = (pos(&world, hand) - pos(&world, arm)).normalize();
        assert!(along.dot(Vec3::new(1.0, 1.0, 0.0).normalize()) > 0.9999, "the arm points at the target: {along}");
    }
}
