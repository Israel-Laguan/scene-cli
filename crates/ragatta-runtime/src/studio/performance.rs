//! Plays the scores of placements: hands before the rig pass, so that sockets find them, then faces, heads and eyes, so that
//! every target is where the frame shows it. What a score means is in `ragatta_core::performance`. This reads the loaded model for it
//! and writes the joints and weights.

use super::grip::{Holding, in_metres};
use super::rig::joint;
use super::stage::{Stage, Stand};
use super::{Placed, Placement, RuntimeError};
use bevy::math::{EulerRot, Mat4, Quat, Vec3};
use il_teatrino_model::rig::RigProfile;
use ragatta_capture::tree::{Place, Surface, Tree};
use ragatta_core::HandProfile;
use ragatta_core::hold::Pose;
use ragatta_core::performance::face::{Face, Part};
use ragatta_core::performance::grip::edit::Arms;
use ragatta_core::performance::look::{self, Ball, Target};
use ragatta_core::performance::{HandBends, Hands, Names, Now, Score, held, named};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Ids of the placements that `p`'s score looks at, at any time. For a prop these are the holder and all that its sockets carry,
/// because only the loaded model says which of its sockets are on a hand.
pub(super) fn watched(p: &Placement, all: &[Placement]) -> Vec<String> {
    let mut ids = vec![];
    for target in p.score.as_ref().map(ragatta_core::Acting::looks_at).unwrap_or_default() {
        let Some(q) = (if target == Target::Prop(None) { Some(p) } else { target.name().and_then(|n| named(n, all.iter())) }) else { continue };
        ids.push(q.id.clone());
        if matches!(target, Target::Prop(_)) {
            ids.extend(q.sockets.iter().map(|s| s.placement_id.clone()).chain(q.score.as_ref().and_then(|s| s.prop.clone())));
        }
    }
    ids.retain(|id| *id != p.id);
    ids
}

struct Actor {
    id: String,
    placed: Arc<Placed>,
    score: Score,
    now: Now,
    names: RigProfile,
    /// How much larger the socket that it hangs in will make it.
    seat: f32,
}

impl Actor {
    /// None for a placement without a score, or without a model file.
    fn new(stand: &Stand) -> Result<Option<Self>, RuntimeError> {
        let placed = &stand.placed;
        let (Some(acting), Some(_)) = (&placed.placement.score, &stand.rest) else { return Ok(None) };
        let names = model_names(&stand.tree);
        let score = Score::parse(&acting.data, &names).map_err(|e| RuntimeError::Asset(format!("placement `{}`: score: {e}", placed.id)))?;
        Ok(Some(Self { id: placed.id.clone(), placed: placed.clone(), now: acting.now(), score, names, seat: 1. }))
    }

    fn eyes(&self, stand: &Stand) -> [Option<usize>; 2] {
        self.names.eyes.as_ref().map_or([None; 2], |names| names.each_ref().map(|n| stand.tree.model.find(n)))
    }

    /// Every joint of the eyes. A score that aims them takes these from the clip and the constraints.
    fn eye_nodes(&self, stand: &Stand) -> Vec<usize> {
        self.names.eyes.iter().flatten().chain(&self.names.eye_bones).filter_map(|n| stand.tree.model.find(n)).collect()
    }

    /// Where a head looks, as a turn of +Z in the scene.
    fn facing(&self, stand: &Stand, head: usize) -> Quat {
        let ahead = Quat::from_rotation_arc(Vec3::Z, self.placed.forward.normalize_or(Vec3::Z));
        (stand.turn(head) * stand.rest_above(head, 0).inverse() * ahead).normalize()
    }
}

/// Turns a joint by a rotation in the scene.
fn turn_in_scene(stand: &mut Stand, node: usize, by: Quat) {
    let above = stand.tree.world_above(node).to_scale_rotation_translation().1.normalize();
    let t = &mut stand.tree.places[node];
    t.rotation = (above.inverse() * by * above * t.rotation).normalize();
}

/// The nodes that have face shapes.
fn holders(tree: &Tree) -> Vec<usize> {
    (0..tree.weights.len()).filter(|&n| !tree.weights[n].is_empty()).collect()
}

/// What the model calls its joints and channels. Shapes that are not drawn do not count.
pub(super) fn model_names(tree: &Tree) -> RigProfile {
    let mut names = super::tags::body(&tree.model).unwrap_or_default();
    let shapes: Vec<_> = holders(tree).into_iter().filter(|&h| tree.drawn(h)).flat_map(|h| shape_names(tree, h)).collect();
    names.learn(shapes.iter().map(String::as_str));
    names
}

/// Names of a face's shapes in the order of its weights.
fn shape_names(tree: &Tree, holder: usize) -> Vec<String> {
    let names = &tree.model.nodes[holder].shapes;
    (0..tree.weights[holder].len()).map(|i| names.get(i).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| format!("target{i}"))).collect()
}

/// One surface of a face with its shapes.
struct Skin<'a> {
    node: usize,
    surface: &'a Surface,
}

impl<'a> Skin<'a> {
    fn all(tree: &'a Tree, holder: usize) -> Vec<Self> {
        let all = tree.model.surfaces().into_iter().filter(|(node, surface)| *node == holder && !surface.moves.is_empty());
        all.map(|(node, surface)| Self { node, surface }).collect()
    }

    fn moved(&self, shape: usize, vertex: usize) -> Vec3 {
        self.surface.moves.get(shape * self.surface.points.len() + vertex).copied().unwrap_or_default()
    }

    /// The vertices that follow only this joint, and how the joint at rest turns them.
    fn ball(&self, stand: &Stand, eye: usize) -> Option<Ball> {
        let Surface { points, joints, shares, .. } = self.surface;
        let (index, bind) = stand.tree.model.skin(self.node).iter().enumerate().find_map(|(i, j)| Some((i, j.filter(|(j, _)| *j == eye)?.1)))?;
        let bind = bind.to_scale_rotation_translation().1;
        if joints.is_empty() {
            return None;
        }
        let only = |v: &usize| joints[*v].iter().zip(shares[*v]).filter(|(j, _)| usize::from(**j) == index).map(|(_, w)| w).sum::<f32>() > 0.99;
        let found: Vec<_> = (0..points.len()).filter(only).map(|v| (v, points[v])).collect();
        (found.len() >= 8).then(|| ((stand.rest_above(eye, 0) * bind).normalize(), found))
    }
}

/// Plays the scores of the placements in `subset`, or of all, and solves the rig. Called once per projection, when each pose is in
/// its joints.
pub(super) fn play(stage: &mut Stage, subset: Option<HashSet<String>>) -> Result<(), RuntimeError> {
    let mut actors = vec![];
    for (id, stand) in &stage.stands {
        if subset.as_ref().is_none_or(|s| s.contains(id))
            && let Some(actor) = Actor::new(stand)?
        {
            actors.push(Actor { seat: super::rig::seat(stage, id), ..actor });
        }
    }
    actors.iter().for_each(|a| hands(stage, a));
    super::rig::apply(stage, subset.as_ref())?;
    for a in &actors {
        act(stage, a);
    }
    // All heads turn first, so that actors can look each other in the eye.
    let turns: Vec<_> = actors.iter().filter_map(|a| Some((a, head_turn(stage, a)?))).collect();
    for (a, turn) in &turns {
        turn_head(&mut stage[&a.id], *turn);
    }
    // Mouths, heads and replaced models carry what hangs on them, and an eye can look at that.
    let kept: HashMap<_, _> = actors.iter().filter(|a| a.score.turns_eyes()).map(|a| (a.id.clone(), a.eye_nodes(&stage[&a.id]))).collect();
    let turned: HashSet<String> = actors.iter().map(|a| a.id.clone()).collect();
    let moved: HashSet<String> = subset.into_iter().flatten().chain(turned.iter().cloned()).collect();
    if !moved.is_empty() {
        super::rig::follow(stage, moved, turned, &kept)?;
    }
    for (a, _) in &turns {
        eyes(stage, a);
    }
    let turned: HashSet<String> = turns.iter().map(|(a, _)| a.id.clone()).collect();
    if turned.is_empty() { Ok(()) } else { super::rig::follow(stage, turned.clone(), turned, &kept) }
}

/// A joint at rest in the frame of the wrist above it.
fn rest_in(stand: &Stand, wrist: usize, mut node: usize) -> Option<Mat4> {
    let mut m = Mat4::IDENTITY;
    while node != wrist {
        m = Place { rotation: stand.rest_of(node), ..stand.tree.places[node] }.matrix() * m;
        node = stand.tree.model.nodes[node].parent?;
    }
    Some(m)
}

struct HandJoints {
    wrist: usize,
    /// How many metres of the scene a unit of the wrist's frame is.
    scale: f32,
    digits: [Option<[usize; 3]>; 5],
}

fn hand_joints(stand: &Stand, a: &Actor, hand: usize) -> Option<HandJoints> {
    let wrist = joint(stand, ["hand.L", "hand.R"][hand]).ok()?;
    let scale = stand.tree.world(wrist).to_scale_rotation_translation().0.abs().element_sum() / 3. * a.seat;
    let digits = std::array::from_fn(|d| {
        let [x, y, z] = Names::finger(&a.names, hand, d)?.each_ref().map(|n| stand.tree.model.find(n));
        Some([x?, y?, z?])
    });
    Some(HandJoints { wrist, scale, digits })
}

/// The joints of a hand at rest, in its own frame and in metres.
fn hand_profile(stand: &Stand, a: &Actor, hand: usize) -> HandProfile {
    let found = hand_joints(stand, a, hand);
    let digits = found.map_or([None; 5], |HandJoints { wrist, scale, digits }| {
        digits.map(|digit| {
            let [x, y, z] = digit?.map(|e| rest_in(stand, wrist, e).map(|m| in_metres(m, scale)));
            Some([x?, y?, z?])
        })
    });
    let size = Vec3::from(a.placed.placement.transform.scale).abs().element_sum() / 3. * a.seat;
    HandProfile::measure(hand == 0, digits).with_palm(a.names.palm_depth_m.map(|d| d * size))
}

/// Both hands, fitted to what the score does with them.
fn fitted(stage: &mut Stage, a: &Actor, authored: Quat) -> Hands {
    let (stand, kept) = (&stage.stands[&a.id], &mut stage.fitted);
    let bones = [0, 1].map(|hand| hand_profile(stand, a, hand));
    super::grip::fit(kept, &a.score, bones, authored, |hand| {
        let HandJoints { wrist, scale, digits } = hand_joints(stand, a, hand)?;
        let [a0, a1, a2, a3, a4] = digits;
        super::grip::read_hand(stand, wrist, [a0?, a1?, a2?, a3?, a4?], bones[hand], scale, |e| rest_in(stand, wrist, e))
    })
}

fn turn_by(stand: &mut Stand, node: Option<usize>, by: Quat) {
    if let Some(node) = node {
        let t = &mut stand.tree.places[node];
        t.rotation = (t.rotation * by).normalize();
    }
}

/// Adds the angles that somebody gave a hand to its pose. Returns the turn of the wrist, for a grip that decides about it later.
fn bend(stand: &mut Stand, a: &Actor, hand: usize, own: Option<&HandBends>) -> Quat {
    let Some(own) = own else { return Quat::IDENTITY };
    let bones = hand_profile(stand, a, hand);
    for digit in 0..5 {
        let (Some(names), Some(turns)) = (Names::finger(&a.names, hand, digit), own.finger(digit, &bones)) else { continue };
        for (name, by) in names.iter().zip(turns) {
            turn_by(stand, stand.tree.model.find(name), by);
        }
    }
    let [forearm, wrist] = [["forearm.L", "hand.L"], ["forearm.R", "hand.R"]][hand].map(|n| joint(stand, n).ok());
    let along = wrist.map_or(bones.along, |node| stand.tree.places[node].translation);
    let Some([half, whole]) = own.wrist(along, &bones) else { return Quat::IDENTITY };
    turn_by(stand, forearm, half);
    turn_by(stand, wrist, whole);
    whole
}

/// Where a placement and its arms are, for commands that place a prop.
pub(super) fn arms(stand: &Stand) -> Option<Arms> {
    let a = Actor::new(stand).ok()??;
    let chain = |side: usize| {
        let names = [["upper_arm.L", "forearm.L", "hand.L"], ["upper_arm.R", "forearm.R", "hand.R"]][side];
        let [x, y, z] = names.map(|n| joint(stand, n).ok());
        Some([x?, y?, z?])
    };
    let chains = [chain(0)?, chain(1)?];
    let size = Vec3::from(stand.placed.placement.transform.scale) * stand.socket_size();
    let bones = [0, 1].map(|hand| hand_profile(stand, &a, hand));
    let wrists = chains.map(|[.., wrist]| stand.turn(wrist));
    Some(Arms::new(stands(stand), size.abs().element_sum() / 3., chains.map(|c| c.map(|node| stand.at(node))), wrists, bones.each_ref()))
}

/// Where a placement has its position, and how it is turned.
pub(super) fn stands(stand: &Stand) -> Pose {
    let turn = stand.turn(0);
    // What hangs on a model's socket grows with it, and its pivot too.
    Pose { at: stand.at(0) + turn * (stand.placed.pivot * stand.socket_size()), turn }
}

fn hands(stage: &mut Stage, a: &Actor) {
    // A grip can also move a prop that no hand touches.
    let own = a.placed.placement.score.as_ref().map(|s| s.bends.clone()).unwrap_or_default();
    let turned = [0, 1].map(|hand| bend(&mut stage[&a.id], a, hand, own.get(["L", "R"][hand])));
    if a.score.grip().is_none() && !(0..2).any(|hand| a.score.moves(hand, &a.names)) {
        return;
    }
    // What the cut turned the actor by does not count. A hand would change its side of the prop on the way.
    let placement = &a.placed.placement;
    let turn = |r: [f32; 3]| Quat::from_euler(EulerRot::XYZ, r[0], r[1], r[2]);
    let still = placement.score.as_ref().and_then(|s| s.authored_rot).unwrap_or(placement.transform.rot);
    let authored = (stage[&a.id].turn(0) * turn(placement.transform.rot).inverse() * turn(still)).normalize();
    let hands = fitted(stage, a, authored);
    let stand = &mut stage[&a.id];
    let digits = a.score.digits(&hands, a.now.frame, authored);
    for hand in 0..2 {
        if !a.score.moves(hand, &a.names) {
            continue;
        }
        for digit in 0..5 {
            for (segment, name) in Names::finger(&a.names, hand, digit).into_iter().flatten().enumerate() {
                let Some(node) = stand.tree.model.find(name) else { continue };
                let (rest, t) = (stand.rest_of(node), &mut stand.tree.places[node]);
                t.rotation = digits.finger([hand, digit, segment], name, t.rotation, rest);
            }
        }
        // A grip decides where a wrist is, so its own track comes after that.
        let wrist = ["hand.L", "hand.R"][hand];
        if !a.score.grip().is_some_and(|g| g.has(hand))
            && let Ok(node) = joint(stand, wrist)
        {
            let t = &mut stand.tree.places[node];
            t.rotation = digits.wrist(wrist, t.rotation);
        }
    }
    let wrists = [0, 1].map(|hand| digits.wrist(["hand.L", "hand.R"][hand], turned[hand]));
    if let Some(grip) = a.score.grip().cloned() {
        let phases = [0, 1].map(|hand| a.score.grip_phase(hand, a.now.frame));
        stand.holding = Some(Holding { grip, hands, phases, frame: a.now.frame, authored, wrists });
    }
}

/// The face, and the joints of the face that the score takes from the clip.
fn act(stage: &mut Stage, a: &Actor) {
    let aim = a.score.old_target().and_then(|target| {
        let stand = &stage[&a.id];
        let (at, head) = (find(stage, a, target)?, stand.turn(joint(stand, "head").ok()?));
        let [left, right] = a.eyes(stand);
        Some(look::old_aim([left?, right?].map(|eye| head.inverse() * (at - stand.at(eye)))))
    });
    let stand = &mut stage[&a.id];
    let mut jaw = 0f32;
    for holder in holders(&stand.tree) {
        let face = face(&stand.tree, a, holder);
        jaw = jaw.max(face.play(&a.score, a.now, aim, &mut stand.tree.weights[holder]));
    }
    let mut to_rest = |name: &String, part: f32| {
        let Some(node) = stand.tree.model.find(name).filter(|_| part > 0.) else { return };
        let (rest, t) = (stand.rest_of(node), &mut stand.tree.places[node]);
        t.rotation = t.rotation.slerp(rest, part);
    };
    let part = a.score.jaw_rest(a.now.frame, jaw);
    a.names.mouth_bones.iter().for_each(|n| to_rest(n, part));
    if a.score.turns_eyes() {
        a.names.eyes.iter().flatten().chain(&a.names.eye_bones).for_each(|n| to_rest(n, 1.));
    }
}

fn face(tree: &Tree, a: &Actor, holder: usize) -> Face {
    let skins = if a.score.limited() { Skin::all(tree, holder) } else { vec![] };
    let moves: Vec<_> = skins.iter().map(|s| move |shape: usize, vertex: usize| s.moved(shape, vertex)).collect();
    let parts: Vec<_> = skins.iter().zip(&moves).map(|(s, moves)| Part { rest: s.surface.points.clone(), moves }).collect();
    Face::new(&shape_names(tree, holder), &a.names, a.score.limited(), &parts)
}

/// Where a target is in the scene.
fn find(stage: &Stage, a: &Actor, target: &Target) -> Option<Vec3> {
    let other = |name: &str| stage.stands.get(&named(name, stage.stands.values().map(|s| &s.placed.placement))?.id);
    // An actor cannot look at itself.
    let head = |stand: &Stand| (stand.placed.id != a.id).then(|| stand.at(joint(stand, "head").unwrap_or(0)));
    let prop = |stand: &Stand| {
        let prop = other(held(&stand.placed.placement, &stand.placed.sockets)?)?;
        // The middle of what the hands hold, if there is a grip.
        let gripped = stand.placed.placement.score.as_ref().is_some_and(|s| s.prop.is_some());
        let middle = stand.holding.as_ref().filter(|_| gripped).map_or(Vec3::ZERO, |h| h.grip.middle());
        Some(prop.at(0) + prop.turn(0) * (prop.placed.pivot * prop.socket_size() + middle))
    };
    match target {
        Target::None => None,
        Target::Camera => stage.camera,
        Target::Point(at) => Some(*at),
        Target::Object(name) => head(other(name)?),
        Target::Prop(None) => prop(&stage[&a.id]),
        Target::Prop(Some(name)) => prop(other(name)?),
        Target::Eyes(name) => {
            let stand = other(name).filter(|s| s.placed.id != a.id)?;
            let eye = |name: &str| joint(stand, name).ok().map(|node| stand.at(node));
            eye("eye.L").zip(eye("eye.R")).map(|(l, r)| (l + r) / 2.).or_else(|| head(stand))
        }
    }
}

/// How the new gaze turns a head, in the scene. None if the score does not aim the eyes.
fn head_turn(stage: &Stage, a: &Actor) -> Option<Quat> {
    let (gaze, stand) = (a.score.aims()?, &stage[&a.id]);
    let head = joint(stand, "head").ok()?;
    // A lookAt that already aims the head keeps it.
    let free = a.placed.placement.look_at.as_ref().map_or(1., |l| 1. - l.weight.clamp(0., 1.));
    let (facing, from) = (a.facing(stand, head), stand.at(head));
    let angles = gaze.head(a.now.frame, free, |t| find(stage, a, t).map(|to| facing.inverse() * (to - from)));
    Some(facing * look::head_turn(angles) * facing.inverse())
}

fn turn_head(stand: &mut Stand, by: Quat) {
    let Ok(head) = joint(stand, "head") else { return };
    // Some rigs hang the arms on the neck. They must not move, because a hand can hold on to something.
    let above = |neck: usize, arm: &str| joint(stand, arm).is_ok_and(|arm| stand.tree.model.above(arm).any(|n| n == neck));
    let neck = joint(stand, "neck").ok().filter(|n| !["upper_arm.L", "upper_arm.R"].iter().any(|arm| above(*n, arm)));
    let part = neck.map_or(Quat::IDENTITY, |_| Quat::IDENTITY.slerp(by, ragatta_core::gaze::NECK));
    if let Some(neck) = neck {
        turn_in_scene(stand, neck, part);
    }
    turn_in_scene(stand, head, by * part.inverse());
}

fn eyes(stage: &mut Stage, a: &Actor) {
    let stand = &stage[&a.id];
    let Ok(head) = joint(stand, "head") else { return };
    let joints = a.eyes(stand);
    let facing = a.facing(stand, head);
    let from = joints.map(|e| stand.at(e.unwrap_or(head)));
    let see = |t: &Target| find(stage, a, t).map(|to| from.map(|from| facing.inverse() * (to - from)));
    let Some(goals) = a.score.eye_goals(a.now, see) else { return };
    let faces: Vec<_> = holders(&stand.tree).into_iter().map(|h| (h, face(&stand.tree, a, h))).collect();
    let shapes = {
        let skins: Vec<_> = faces.iter().flat_map(|(h, face)| Skin::all(&stand.tree, *h).into_iter().map(move |s| (s, face.channels()))).collect();
        let moves: Vec<_> = skins.iter().map(|(s, _)| move |shape: usize, vertex: usize| s.moved(shape, vertex)).collect();
        let part = |((skin, channels), moves)| {
            let (skin, channels): (&Skin, &[String]) = (skin, channels);
            look::Part { channels, vertices: skin.surface.points.len(), moves, balls: joints.map(|eye| skin.ball(stand, eye?)) }
        };
        look::measure(
            &skins.iter().map(|(s, c)| (s, *c)).zip(&moves).map(|(s, m)| part((s, m as &dyn Fn(usize, usize) -> Vec3))).collect::<Vec<_>>(),
            joints.map(|e| e.is_some()),
        )
    };
    let (weights, rest) = look::pose(&shapes, goals);
    let lids = a.score.lids(&shapes, goals);
    let stand = &mut stage[&a.id];
    for (holder, face) in &faces {
        face.look(&weights, lids, &mut stand.tree.weights[*holder]);
    }
    for i in 0..2 {
        if let (Some(eye), Some(by), false) = (joints[i], rest[i], lids.keyed[i]) {
            turn_in_scene(stand, eye, facing * by * facing.inverse());
        }
    }
}
