//! Plays the scores of placements: hands before the rig pass, so that sockets find them, then faces, heads and eyes, so that
//! every target is where the frame shows it. What a score means is in `ragatta_core::performance`. This reads the loaded model for it
//! and writes the joints and weights.

use super::grip::{Holding, in_metres};
use super::rig::{global, joint, roots};
use super::*;
use bevy::mesh::VertexAttributeValues;
use bevy::mesh::morph::{MeshMorphWeights, MorphAttributes, MorphWeights};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use il_teatrino_model::rig::RigProfile;
use ragatta_core::HandProfile;
use ragatta_core::hold::Pose;
use ragatta_core::performance::face::{Face, Part};
use ragatta_core::performance::grip::edit::Arms;
use ragatta_core::performance::look::{self, Ball, Target};
use ragatta_core::performance::{HandBends, Hands, Names, Now, Score, held, named};
use std::collections::HashSet;

/// Where the camera stands, for actors that look into it.
#[derive(Resource)]
pub(super) struct Viewpoint(pub(super) Vec3);

/// The model of a scored placement as it was loaded: its entities without garments, and how its joints stood.
#[derive(Component, Clone)]
pub(super) struct Rest {
    entities: Vec<Entity>,
    turns: HashMap<Entity, Quat>,
}

impl Rest {
    /// The turn of a joint at rest, in the frame of one above it.
    pub(super) fn above(&self, world: &World, e: Entity, above: Entity) -> Quat {
        let chain = std::iter::successors(Some(e), |e| parent(world, *e)).take_while(|e| *e != above);
        chain.fold(Quat::IDENTITY, |q, e| self.turns.get(&e).copied().unwrap_or_default() * q)
    }
}

/// Called before a pose or clip lands.
pub(super) fn capture_rest(world: &mut World, root: Entity, entities: &[Entity]) {
    if world.get::<Placed>(root).is_none_or(|p| p.placement.score.is_none()) {
        return;
    }
    let turns = entities.iter().filter_map(|&e| Some((e, world.get::<Transform>(e)?.rotation))).collect();
    world.entity_mut(root).insert(Rest { entities: entities.to_vec(), turns });
}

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
    root: Entity,
    placed: Placed,
    score: Score,
    now: Now,
    names: RigProfile,
    rest: Rest,
    /// How much larger the socket that it hangs in will make it.
    seat: f32,
}

impl Actor {
    /// None for a placement without a score, or without a model file.
    fn new(world: &World, root: Entity, placed: &Placed) -> Result<Option<Self>, RuntimeError> {
        let (Some(acting), Some(rest)) = (&placed.placement.score, world.get::<Rest>(root)) else { return Ok(None) };
        let names = model_names(world, &rest.entities);
        let score = Score::parse(&acting.data, &names).map_err(|e| RuntimeError::Asset(format!("placement `{}`: score: {e}", placed.id)))?;
        Ok(Some(Self { id: placed.id.clone(), root, placed: placed.clone(), now: acting.now(), score, names, rest: rest.clone(), seat: 1. }))
    }

    fn node(&self, world: &World, name: &str) -> Option<Entity> {
        self.rest.entities.iter().copied().find(|&e| world.get::<Name>(e).is_some_and(|n| n.as_str() == name))
    }

    /// A joint by its canonical name.
    fn joint(&self, world: &World, name: &str) -> Option<Entity> {
        joint(world, self.root, &self.placed, name).ok()
    }

    fn eyes(&self, world: &World) -> [Option<Entity>; 2] {
        self.names.eyes.as_ref().map_or([None; 2], |names| names.each_ref().map(|n| self.node(world, n)))
    }

    /// Every joint of the eyes. A score that aims them takes these from the clip and the constraints.
    fn eye_nodes(&self, world: &World) -> Vec<Entity> {
        self.names.eyes.iter().flatten().chain(&self.names.eye_bones).filter_map(|n| self.node(world, n)).collect()
    }

    fn rest_of(&self, e: Entity) -> Quat {
        self.rest.turns.get(&e).copied().unwrap_or_default()
    }

    /// The turn of a joint at rest, in the placement's frame.
    fn rest_from_root(&self, world: &World, e: Entity) -> Quat {
        self.rest.above(world, e, self.root)
    }

    /// Where a head looks, as a turn of +Z in the scene.
    fn facing(&self, world: &World, head: Entity) -> Quat {
        let ahead = Quat::from_rotation_arc(Vec3::Z, self.placed.forward.normalize_or(Vec3::Z));
        (turn_of(world, head) * self.rest_from_root(world, head).inverse() * ahead).normalize()
    }
}

pub(super) fn parent(world: &World, e: Entity) -> Option<Entity> {
    world.get::<ChildOf>(e).map(|c| c.parent())
}

fn place_of(world: &World, e: Entity) -> Vec3 {
    global(world, e).w_axis.truncate()
}

fn turn_of(world: &World, e: Entity) -> Quat {
    global(world, e).to_scale_rotation_translation().1.normalize()
}

/// Turns a joint by a rotation in the scene.
fn turn_in_scene(world: &mut World, e: Entity, by: Quat) {
    let above = parent(world, e).map_or(Quat::IDENTITY, |p| turn_of(world, p));
    if let Some(mut t) = world.get_mut::<Transform>(e) {
        t.rotation = (above.inverse() * by * above * t.rotation).normalize();
    }
}

fn holders(world: &World, entities: &[Entity]) -> Vec<Entity> {
    entities.iter().copied().filter(|&e| world.get::<MorphWeights>(e).is_some()).collect()
}

/// Whether nothing between a node and its placement hides it, as for the models beside the `sourceNode` of an asset.
fn drawn(world: &World, e: Entity) -> bool {
    world.get::<Placed>(e).is_some()
        || world.get::<Visibility>(e) != Some(&Visibility::Hidden) && world.get::<ChildOf>(e).is_none_or(|c| drawn(world, c.parent()))
}

/// What the model calls its joints and channels. Shapes that are not drawn do not count.
pub(super) fn model_names(world: &World, entities: &[Entity]) -> RigProfile {
    let mut names = super::tags::body(world, entities).unwrap_or_default();
    let shapes: Vec<_> = holders(world, entities).into_iter().filter(|&h| drawn(world, h)).flat_map(|h| shape_names(world, h)).collect();
    names.learn(shapes.iter().map(String::as_str));
    names
}

/// Names of a face's shapes in the order of its weights.
fn shape_names(world: &World, holder: Entity) -> Vec<String> {
    let Some(weights) = world.get::<MorphWeights>(holder) else { return vec![] };
    let mesh = weights.first_mesh().and_then(|m| world.get_resource::<Assets<Mesh>>()?.get(m));
    let names = mesh.and_then(|m| m.try_morph_target_names().ok().flatten()).unwrap_or_default();
    (0..weights.weights().len()).map(|i| names.get(i).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| format!("target{i}"))).collect()
}

/// The primitives of a face with their shapes.
struct Skin<'a> {
    entity: Entity,
    mesh: &'a Mesh,
    rest: Vec<Vec3>,
    morphs: &'a [MorphAttributes],
}

impl<'a> Skin<'a> {
    fn all(world: &'a World, entities: &[Entity], holder: Entity) -> Vec<Self> {
        let Some(meshes) = world.get_resource::<Assets<Mesh>>() else { return vec![] };
        let of = |e: &Entity| *e == holder || matches!(world.get::<MeshMorphWeights>(*e), Some(MeshMorphWeights::Reference(h)) if *h == holder);
        let read = |entity: Entity| {
            let mesh = meshes.get(&world.get::<Mesh3d>(entity)?.0)?;
            let rest = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?.iter().copied().map(Vec3::from).collect();
            Some(Self { entity, mesh, rest, morphs: mesh.try_morph_targets().ok()? })
        };
        entities.iter().copied().filter(of).filter_map(read).collect()
    }

    fn moved(&self, shape: usize, vertex: usize) -> Vec3 {
        self.morphs.get(shape * self.rest.len() + vertex).map_or(Vec3::ZERO, |m| m.position)
    }

    /// The vertices that follow only this joint, and how the joint at rest turns them.
    fn ball(&self, world: &World, actor: &Actor, eye: Entity) -> Option<Ball> {
        let skin = world.get::<SkinnedMesh>(self.entity)?;
        let index = skin.joints.iter().position(|j| *j == eye)?;
        let bind = world.get_resource::<Assets<SkinnedMeshInverseBindposes>>().and_then(|b| b.get(&skin.inverse_bindposes)?.get(index).copied());
        let bind = bind.map_or(Quat::IDENTITY, |m| m.to_scale_rotation_translation().1);
        let VertexAttributeValues::Uint16x4(joints) = self.mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)? else { return None };
        let VertexAttributeValues::Float32x4(shares) = self.mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)? else { return None };
        let only = |v: &usize| joints[*v].iter().zip(shares[*v]).filter(|(j, _)| usize::from(**j) == index).map(|(_, w)| w).sum::<f32>() > 0.99;
        let found: Vec<_> = (0..self.rest.len()).filter(only).map(|v| (v, self.rest[v])).collect();
        (found.len() >= 8).then(|| ((actor.rest_from_root(world, eye) * bind).normalize(), found))
    }
}

/// Plays every score and solves the rig. Called once per projection, when each pose is in its joints.
pub(super) fn play(world: &mut World) -> Result<(), RuntimeError> {
    let subset = world.get_resource::<effects::RigSubset>().map(|s| s.0.clone());
    let mut actors = vec![];
    let all = roots(world);
    for (id, (root, placed)) in &all {
        if subset.as_ref().is_none_or(|s| s.contains(id))
            && let Some(actor) = Actor::new(world, *root, placed)?
        {
            actors.push(Actor { seat: super::rig::seat(world, &all, id), ..actor });
        }
    }
    actors.sort_by(|a, b| a.id.cmp(&b.id));
    actors.iter().for_each(|a| hands(world, a));
    super::rig::apply(world)?;
    for a in &actors {
        act(world, a);
    }
    // All heads turn first, so that actors can look each other in the eye.
    let turns: Vec<_> = actors.iter().filter_map(|a| Some((a, head_turn(world, a)?))).collect();
    for (a, turn) in &turns {
        turn_head(world, a, *turn);
    }
    // Mouths, heads and replaced models carry what hangs on them, and an eye can look at that.
    let kept: HashSet<Entity> = actors.iter().filter(|a| a.score.turns_eyes()).flat_map(|a| a.eye_nodes(world)).collect();
    let turned: HashSet<String> = actors.iter().map(|a| a.id.clone()).collect();
    let moved: HashSet<String> = subset.into_iter().flatten().chain(turned.iter().cloned()).collect();
    if !moved.is_empty() {
        super::rig::follow(world, moved, turned, &kept)?;
    }
    for (a, _) in &turns {
        eyes(world, a);
    }
    let turned: HashSet<String> = turns.iter().map(|(a, _)| a.id.clone()).collect();
    if turned.is_empty() { Ok(()) } else { super::rig::follow(world, turned.clone(), turned, &kept) }
}

/// A joint at rest in the frame of the wrist above it.
fn rest_in(world: &World, a: &Actor, wrist: Entity, mut e: Entity) -> Option<Mat4> {
    let mut m = Mat4::IDENTITY;
    while e != wrist {
        m = world.get::<Transform>(e)?.with_rotation(a.rest_of(e)).to_matrix() * m;
        e = parent(world, e)?;
    }
    Some(m)
}

struct HandJoints {
    wrist: Entity,
    /// How many metres of the scene a unit of the wrist's frame is.
    scale: f32,
    digits: [Option<[Entity; 3]>; 5],
}

fn hand_joints(world: &World, a: &Actor, hand: usize) -> Option<HandJoints> {
    let wrist = a.joint(world, ["hand.L", "hand.R"][hand])?;
    let scale = global(world, wrist).to_scale_rotation_translation().0.abs().element_sum() / 3. * a.seat;
    let digits = std::array::from_fn(|d| {
        let [x, y, z] = Names::finger(&a.names, hand, d)?.each_ref().map(|n| a.node(world, n));
        Some([x?, y?, z?])
    });
    Some(HandJoints { wrist, scale, digits })
}

/// The joints of a hand at rest, in its own frame and in metres.
fn hand_profile(world: &World, a: &Actor, hand: usize) -> HandProfile {
    let found = hand_joints(world, a, hand);
    let digits = found.map_or([None; 5], |HandJoints { wrist, scale, digits }| {
        digits.map(|digit| {
            let [x, y, z] = digit?.map(|e| rest_in(world, a, wrist, e).map(|m| in_metres(m, scale)));
            Some([x?, y?, z?])
        })
    });
    let size = Vec3::from(a.placed.placement.transform.scale).abs().element_sum() / 3. * a.seat;
    HandProfile::measure(hand == 0, digits).with_palm(a.names.palm_depth_m.map(|d| d * size))
}

/// Both hands, fitted to what the score does with them.
fn fitted(world: &mut World, a: &Actor, authored: Quat) -> Hands {
    let bones = [0, 1].map(|hand| hand_profile(world, a, hand));
    super::grip::fit(world, &a.score, bones, authored, |world, hand| {
        let HandJoints { wrist, scale, digits } = hand_joints(world, a, hand)?;
        let [a0, a1, a2, a3, a4] = digits;
        let digits = [a0?, a1?, a2?, a3?, a4?];
        super::grip::read_hand(world, &a.rest.entities, wrist, digits, bones[hand], scale, |e| rest_in(world, a, wrist, e))
    })
}

fn turn_by(world: &mut World, e: Option<Entity>, by: Quat) {
    if let Some(mut t) = e.and_then(|e| world.get_mut::<Transform>(e)) {
        t.rotation = (t.rotation * by).normalize();
    }
}

/// Adds the angles that somebody gave a hand to its pose. Returns the turn of the wrist, for a grip that decides about it later.
fn bend(world: &mut World, a: &Actor, hand: usize, own: Option<&HandBends>) -> Quat {
    let Some(own) = own else { return Quat::IDENTITY };
    let bones = hand_profile(world, a, hand);
    for digit in 0..5 {
        let (Some(names), Some(turns)) = (Names::finger(&a.names, hand, digit), own.finger(digit, &bones)) else { continue };
        for (name, by) in names.iter().zip(turns) {
            let e = a.node(world, name);
            turn_by(world, e, by);
        }
    }
    let [forearm, wrist] = [["forearm.L", "hand.L"], ["forearm.R", "hand.R"]][hand].map(|n| a.joint(world, n));
    let along = wrist.and_then(|e| world.get::<Transform>(e)).map_or(bones.along, |t| t.translation);
    let Some([half, whole]) = own.wrist(along, &bones) else { return Quat::IDENTITY };
    turn_by(world, forearm, half);
    turn_by(world, wrist, whole);
    whole
}

/// Where a placement and its arms are, for commands that place a prop.
pub(super) fn arms(world: &World, root: Entity, placed: &Placed) -> Option<Arms> {
    let a = Actor::new(world, root, placed).ok()??;
    let chain = |side: usize| {
        let names = [["upper_arm.L", "forearm.L", "hand.L"], ["upper_arm.R", "forearm.R", "hand.R"]][side];
        let [x, y, z] = names.map(|n| a.joint(world, n));
        Some([x?, y?, z?])
    };
    let chains = [chain(0)?, chain(1)?];
    let size = Vec3::from(placed.placement.transform.scale) * world.get::<super::rig::SocketSize>(root).map_or(Vec3::ONE, |s| s.0);
    let bones = [0, 1].map(|hand| hand_profile(world, &a, hand));
    let wrists = chains.map(|[.., wrist]| turn_of(world, wrist));
    let actor = stands(world, root, placed);
    Some(Arms::new(actor, size.abs().element_sum() / 3., chains.map(|c| c.map(|e| place_of(world, e))), wrists, bones.each_ref()))
}

/// Where a placement has its position, and how it is turned.
pub(super) fn stands(world: &World, root: Entity, placed: &Placed) -> Pose {
    let turn = turn_of(world, root);
    // What hangs on a model's socket grows with it, and its pivot too.
    let size = world.get::<super::rig::SocketSize>(root).map_or(Vec3::ONE, |s| s.0);
    Pose { at: place_of(world, root) + turn * (placed.pivot * size), turn }
}

fn hands(world: &mut World, a: &Actor) {
    // A grip can also move a prop that no hand touches.
    let own = a.placed.placement.score.as_ref().map(|s| s.bends.clone()).unwrap_or_default();
    let turned = [0, 1].map(|hand| bend(world, a, hand, own.get(["L", "R"][hand])));
    if a.score.grip().is_none() && !(0..2).any(|hand| a.score.moves(hand, &a.names)) {
        return;
    }
    // What the cut turned the actor by does not count. A hand would change its side of the prop on the way.
    let placement = &a.placed.placement;
    let turn = |r: [f32; 3]| Quat::from_euler(EulerRot::XYZ, r[0], r[1], r[2]);
    let still = placement.score.as_ref().and_then(|s| s.authored_rot).unwrap_or(placement.transform.rot);
    let authored = (turn_of(world, a.root) * turn(placement.transform.rot).inverse() * turn(still)).normalize();
    let hands = fitted(world, a, authored);
    let digits = a.score.digits(&hands, a.now.frame, authored);
    for hand in 0..2 {
        if !a.score.moves(hand, &a.names) {
            continue;
        }
        for digit in 0..5 {
            for (segment, name) in Names::finger(&a.names, hand, digit).into_iter().flatten().enumerate() {
                let Some(e) = a.node(world, name) else { continue };
                let rest = a.rest_of(e);
                if let Some(mut t) = world.get_mut::<Transform>(e) {
                    t.rotation = digits.finger([hand, digit, segment], name, t.rotation, rest);
                }
            }
        }
        // A grip decides where a wrist is, so its own track comes after that.
        let wrist = ["hand.L", "hand.R"][hand];
        if !a.score.grip().is_some_and(|g| g.has(hand))
            && let Some(e) = a.joint(world, wrist)
            && let Some(mut t) = world.get_mut::<Transform>(e)
        {
            t.rotation = digits.wrist(wrist, t.rotation);
        }
    }
    let wrists = [0, 1].map(|hand| digits.wrist(["hand.L", "hand.R"][hand], turned[hand]));
    if let Some(grip) = a.score.grip().cloned() {
        let phases = [0, 1].map(|hand| a.score.grip_phase(hand, a.now.frame));
        world.entity_mut(a.root).insert(Holding { grip, hands, phases, frame: a.now.frame, authored, wrists });
    }
}

/// The face, and the joints of the face that the score takes from the clip.
fn act(world: &mut World, a: &Actor) {
    let aim = a.score.old_target().and_then(|target| {
        let (at, head) = (find(world, a, target)?, turn_of(world, a.joint(world, "head")?));
        let [left, right] = a.eyes(world);
        Some(look::old_aim([left?, right?].map(|eye| head.inverse() * (at - place_of(world, eye)))))
    });
    let mut jaw = 0f32;
    for holder in holders(world, &a.rest.entities) {
        let face = face(world, a, holder);
        if let Some(mut weights) = world.get_mut::<MorphWeights>(holder) {
            jaw = jaw.max(face.play(&a.score, a.now, aim, weights.weights_mut()));
        }
    }
    let to_rest = |world: &mut World, name: &String, part: f32| {
        let Some(e) = a.node(world, name).filter(|_| part > 0.) else { return };
        if let Some(mut t) = world.get_mut::<Transform>(e) {
            t.rotation = t.rotation.slerp(a.rest_of(e), part);
        }
    };
    let part = a.score.jaw_rest(a.now.frame, jaw);
    a.names.mouth_bones.iter().for_each(|n| to_rest(world, n, part));
    if a.score.turns_eyes() {
        a.names.eyes.iter().flatten().chain(&a.names.eye_bones).for_each(|n| to_rest(world, n, 1.));
    }
}

fn face(world: &World, a: &Actor, holder: Entity) -> Face {
    let skins = if a.score.limited() { Skin::all(world, &a.rest.entities, holder) } else { vec![] };
    let moves: Vec<_> = skins.iter().map(|s| move |shape: usize, vertex: usize| s.moved(shape, vertex)).collect();
    let parts: Vec<_> = skins.iter().zip(&moves).map(|(s, moves)| Part { rest: s.rest.clone(), moves }).collect();
    Face::new(&shape_names(world, holder), &a.names, a.score.limited(), &parts)
}

/// Where a target is in the scene.
fn find(world: &World, a: &Actor, target: &Target) -> Option<Vec3> {
    let all: Vec<(Entity, &Placed)> = world.iter_entities().filter_map(|e| Some((e.id(), e.get::<Placed>()?))).collect();
    let other = |name: &str| {
        let id = &named(name, all.iter().map(|(_, p)| &p.placement))?.id;
        all.iter().copied().find(|(_, p)| p.id == *id)
    };
    // An actor cannot look at itself.
    let head = |(root, placed): (Entity, &Placed)| (root != a.root).then(|| place_of(world, joint(world, root, placed, "head").unwrap_or(root)));
    let prop = |(root, placed): (Entity, &Placed)| {
        let (prop, own) = other(held(&placed.placement, &placed.sockets)?)?;
        let size = world.get::<super::rig::SocketSize>(prop).map_or(Vec3::ONE, |s| s.0);
        // The middle of what the hands hold, if there is a grip.
        let gripped = placed.placement.score.as_ref().is_some_and(|s| s.prop.is_some());
        let middle = world.get::<Holding>(root).filter(|_| gripped).map_or(Vec3::ZERO, |h| h.grip.middle());
        Some(place_of(world, prop) + turn_of(world, prop) * (own.pivot * size + middle))
    };
    match target {
        Target::None => None,
        Target::Camera => world.get_resource::<Viewpoint>().map(|v| v.0),
        Target::Point(at) => Some(*at),
        Target::Object(name) => head(other(name)?),
        Target::Prop(None) => prop((a.root, &a.placed)),
        Target::Prop(Some(name)) => prop(other(name)?),
        Target::Eyes(name) => {
            let (root, placed) = other(name).filter(|(root, _)| *root != a.root)?;
            let eye = |name: &str| joint(world, root, placed, name).ok().map(|e| place_of(world, e));
            eye("eye.L").zip(eye("eye.R")).map(|(l, r)| (l + r) / 2.).or_else(|| head((root, placed)))
        }
    }
}

/// How the new gaze turns a head, in the scene. None if the score does not aim the eyes.
fn head_turn(world: &World, a: &Actor) -> Option<Quat> {
    let gaze = a.score.aims()?;
    let head = a.joint(world, "head")?;
    // A lookAt that already aims the head keeps it.
    let free = a.placed.placement.look_at.as_ref().map_or(1., |l| 1. - l.weight.clamp(0., 1.));
    let (facing, from) = (a.facing(world, head), place_of(world, head));
    let angles = gaze.head(a.now.frame, free, |t| find(world, a, t).map(|to| facing.inverse() * (to - from)));
    Some(facing * look::head_turn(angles) * facing.inverse())
}

fn turn_head(world: &mut World, a: &Actor, by: Quat) {
    let Some(head) = a.joint(world, "head") else { return };
    // Some rigs hang the arms on the neck. They must not move, because a hand can hold on to something.
    let above = |neck: Entity, arm: &str| a.joint(world, arm).is_some_and(|arm| std::iter::successors(Some(arm), |e| parent(world, *e)).any(|e| e == neck));
    let neck = a.joint(world, "neck").filter(|n| !["upper_arm.L", "upper_arm.R"].iter().any(|arm| above(*n, arm)));
    let part = neck.map_or(Quat::IDENTITY, |_| Quat::IDENTITY.slerp(by, ragatta_core::gaze::NECK));
    if let Some(neck) = neck {
        turn_in_scene(world, neck, part);
    }
    turn_in_scene(world, head, by * part.inverse());
}

fn eyes(world: &mut World, a: &Actor) {
    let Some(head) = a.joint(world, "head") else { return };
    let joints = a.eyes(world);
    let facing = a.facing(world, head);
    let from = joints.map(|e| place_of(world, e.unwrap_or(head)));
    let see = |t: &Target| find(world, a, t).map(|to| from.map(|from| facing.inverse() * (to - from)));
    let Some(goals) = a.score.eye_goals(a.now, see) else { return };
    let faces: Vec<_> = holders(world, &a.rest.entities).into_iter().map(|h| (h, face(world, a, h))).collect();
    let shapes = {
        let skins: Vec<_> = faces.iter().flat_map(|(h, face)| Skin::all(world, &a.rest.entities, *h).into_iter().map(move |s| (s, face.channels()))).collect();
        let moves: Vec<_> = skins.iter().map(|(s, _)| move |shape: usize, vertex: usize| s.moved(shape, vertex)).collect();
        let part = |((skin, channels), moves)| {
            let (skin, channels): (&Skin, &[String]) = (skin, channels);
            look::Part { channels, vertices: skin.rest.len(), moves, balls: joints.map(|eye| skin.ball(world, a, eye?)) }
        };
        look::measure(
            &skins.iter().map(|(s, c)| (s, *c)).zip(&moves).map(|(s, m)| part((s, m as &dyn Fn(usize, usize) -> Vec3))).collect::<Vec<_>>(),
            joints.map(|e| e.is_some()),
        )
    };
    let (weights, rest) = look::pose(&shapes, goals);
    let lids = a.score.lids(&shapes, goals);
    for (holder, face) in &faces {
        if let Some(mut slots) = world.get_mut::<MorphWeights>(*holder) {
            face.look(&weights, lids, slots.weights_mut());
        }
    }
    for i in 0..2 {
        if let (Some(eye), Some(by), false) = (joints[i], rest[i], lids.keyed[i]) {
            turn_in_scene(world, eye, facing * by * facing.inverse());
        }
    }
}
