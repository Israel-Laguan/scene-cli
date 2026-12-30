//! Brings hands to a prop, fits them to it on their own skin, and moves the prop. What a grip means is in
//! `ragatta_core::performance::grip`. This reads the loaded model for it and writes the joints and the prop's place.

use super::performance::{Rest, parent};
use super::rig::{SocketSize, global, joint};
use super::*;
use bevy::mesh::VertexAttributeValues;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use ragatta_capture::frame::ContactObservation;
use ragatta_core::grasp::{Joint, Vertex};
use ragatta_core::hold::Pose;
use ragatta_core::performance::arm::Arm;
use ragatta_core::performance::grip::Bar;
use ragatta_core::performance::{Grip, Hands, Score};
use ragatta_core::{Bends, ContactLimb, Gesture, Grasp, HandProfile, Phase, Skin};

/// Hands whose fits are kept, and fits for each. One hand takes about 0.2 MB.
const KEPT: usize = 64;

/// The grip of an actor at the frame that shows, for the rig pass.
#[derive(Component, Clone)]
pub(super) struct Holding {
    pub grip: Grip,
    pub hands: Hands,
    pub phases: [Phase; 2],
    pub frame: f32,
    /// The turn of the actor outside of any cut.
    pub authored: Quat,
    /// What tracks of their own turn the wrists of the grip on top.
    pub wrists: [Quat; 2],
}

/// What makes a grip look wrong although it plays.
#[derive(Component, Clone)]
pub(super) struct GripProblems(pub(super) Vec<String>);

/// A hand, its joints and its skin, as the solver gets them. Lengths are metres of the scene.
#[derive(PartialEq)]
pub(super) struct HandSkin {
    pub bones: HandProfile,
    pub joints: [[Mat4; 3]; 5],
    pub vertices: Vec<Vertex>,
    pub faces: Vec<[usize; 3]>,
}

struct Fits {
    hand: HandSkin,
    props: Vec<(Bar, Option<Grasp>)>,
    gestures: Vec<(Gesture, [Bends; 5])>,
}

/// Fits by hand, because one takes up to 0.1 s and every frame needs it.
#[derive(Resource, Default)]
pub(super) struct Fitted(Vec<Fits>);

impl Fitted {
    /// The places of both hands of an actor. The oldest ones go first, and never between the two.
    fn both(&mut self, hands: [Option<HandSkin>; 2]) -> [Option<usize>; 2] {
        self.0.drain(..(self.0.len() + 2).saturating_sub(KEPT));
        hands.map(|hand| {
            let hand = hand?;
            Some(self.0.iter().position(|f| f.hand == hand).unwrap_or_else(|| {
                self.0.push(Fits { hand, props: vec![], gestures: vec![] });
                self.0.len() - 1
            }))
        })
    }
}

impl Fits {
    fn skin(&self) -> Skin {
        Skin::new(self.hand.bones, self.hand.joints, &self.hand.vertices, self.hand.faces.iter().copied())
    }

    fn grasp(&mut self, bar: &Bar) -> Option<Grasp> {
        if let Some((_, grasp)) = self.props.iter().find(|(b, _)| b.fits(bar)) {
            return *grasp;
        }
        let grasp = bar.grasp(&self.skin());
        if self.props.len() == KEPT {
            self.props.remove(0);
        }
        self.props.push((bar.clone(), grasp));
        grasp
    }

    fn gesture(&mut self, gesture: Gesture) -> [Bends; 5] {
        if let Some((_, bends)) = self.gestures.iter().find(|(g, _)| *g == gesture) {
            return *bends;
        }
        let bends = self.skin().gesture(gesture);
        self.gestures.push((gesture, bends));
        bends
    }
}

/// Fit both hands to their gestures and to the prop. `read` gives the skin of a hand. Without one, a hand keeps the preset angles and
/// closes by the length of its bones.
pub(super) fn fit(world: &mut World, score: &Score, bones: [HandProfile; 2], authored: Quat, read: impl Fn(&World, usize) -> Option<HandSkin>) -> Hands {
    let mut hands = Hands::new(bones);
    let touching = [0, 1].map(|i| score.touching(i));
    if score.grip().is_none() && touching.iter().all(Vec::is_empty) {
        return hands;
    }
    let skins = [0, 1].map(|i| (!touching[i].is_empty() || score.grip().is_some_and(|g| g.has(i))).then(|| read(world, i)).flatten());
    let mut fitted = world.remove_resource::<Fitted>().unwrap_or_default();
    let at = fitted.both(skins);
    for i in 0..2 {
        let Some(at) = at[i] else { continue };
        for gesture in &touching[i] {
            hands.fit(i, *gesture, fitted.0[at].gesture(*gesture));
        }
    }
    if let Some(grip) = score.grip() {
        hands.solve(grip, authored, |hand, bar| fitted.0[at[hand]?].grasp(bar));
    }
    world.insert_resource(fitted);
    hands
}

/// Add the vertices and triangles of a mesh. `joints` are None for the rest of the body.
pub(super) fn read_mesh(mesh: &Mesh, joints: &[Option<(Joint, Mat4)>], vertices: &mut Vec<Vertex>, faces: &mut Vec<[usize; 3]>) {
    let attribute = |id| mesh.try_attribute_option(id).ok().flatten();
    let (Some(points), Some(VertexAttributeValues::Uint16x4(indices)), Some(VertexAttributeValues::Float32x4(weights))) = (
        attribute(Mesh::ATTRIBUTE_POSITION).and_then(VertexAttributeValues::as_float3),
        attribute(Mesh::ATTRIBUTE_JOINT_INDEX),
        attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT),
    ) else {
        return;
    };
    let first = vertices.len();
    vertices.extend(points.iter().zip(indices).zip(weights).map(|((p, indices), weights)| {
        let moved = indices.iter().zip(weights).filter(|(_, w)| **w > 0.);
        moved.filter_map(|(j, w)| joints.get(usize::from(*j)).copied().flatten().map(|(joint, m)| (joint, m.transform_point3((*p).into()), *w))).collect()
    }));
    let Ok(Some(indices)) = mesh.try_indices_option() else { return };
    let corners: Vec<_> = indices.iter().map(|i| first + i).collect();
    // Most triangles are elsewhere on the body.
    faces.extend(corners.as_chunks::<3>().0.iter().filter(|face| face.iter().all(|i| vertices.get(*i).is_some_and(|v| !v.is_empty()))));
}

/// The skin of a hand on all meshes of the body. `place` is a joint at rest in the frame of the wrist, in the model's own units, and `scale`
/// makes metres of them.
pub(super) fn read_hand(
    world: &World,
    entities: &[Entity],
    wrist: Entity,
    digits: [[Entity; 3]; 5],
    bones: HandProfile,
    scale: f32,
    place: impl Fn(Entity) -> Option<Mat4>,
) -> Option<HandSkin> {
    let (meshes, binds) = (world.get_resource::<Assets<Mesh>>()?, world.get_resource::<Assets<SkinnedMeshInverseBindposes>>()?);
    let mut joints = [[Mat4::IDENTITY; 3]; 5];
    for (d, s) in (0..5).flat_map(|d| (0..3).map(move |s| (d, s))) {
        joints[d][s] = in_metres(place(digits[d][s])?, scale);
    }
    // What a joint of the skin moves with, and its place in that frame.
    let moves = |e: Entity| -> Option<(Joint, Mat4)> {
        let at = Mat4::from_scale(Vec3::splat(scale)) * place(e)?;
        for e in std::iter::successors(Some(e), |e| parent(world, *e)) {
            if let Some((d, s)) = (0..5).flat_map(|d| (0..3).map(move |s| (d, s))).find(|(d, s)| digits[*d][*s] == e) {
                return Some((Some((d, s)), joints[d][s].inverse() * at));
            }
            if e == wrist {
                break;
            }
        }
        Some((None, at))
    };
    let (mut vertices, mut faces) = (vec![], vec![]);
    for &e in entities {
        let (Some(mesh), Some(skin)) = (world.get::<Mesh3d>(e), world.get::<SkinnedMesh>(e)) else { continue };
        let (mesh, binds) = (meshes.get(&mesh.0)?, binds.get(&skin.inverse_bindposes)?);
        let joints: Vec<_> = skin.joints.iter().zip(binds.iter()).map(|(e, bind)| moves(*e).map(|(j, at)| (j, at * *bind))).collect();
        if joints.iter().any(Option::is_some) {
            read_mesh(mesh, &joints, &mut vertices, &mut faces);
        }
    }
    (!vertices.is_empty()).then_some(HandSkin { bones, joints, vertices, faces })
}

/// A joint without the scale of the model.
pub(super) fn in_metres(m: Mat4, scale: f32) -> Mat4 {
    let (_, turn, at) = m.to_scale_rotation_translation();
    Mat4::from_rotation_translation(turn, at * scale)
}

fn rigid(m: Mat4) -> Pose {
    let (_, turn, at) = m.to_scale_rotation_translation();
    Pose { at, turn: turn.normalize() }
}

/// The joints that a placement's grip turns.
pub(super) fn arms(world: &World, root: Entity) -> Vec<&'static str> {
    let Some(holding) = world.get::<Holding>(root) else { return vec![] };
    [ContactLimb::LeftHand, ContactLimb::RightHand]
        .into_iter()
        .enumerate()
        .filter(|(i, _)| holding.grip.has(*i))
        .flat_map(|(_, limb)| <[&str; 3]>::from(limb.chain_bones()))
        .collect()
}

/// Moves the arms of an actor to its prop, and the prop with them. Says where each hand should be and is.
pub(super) fn reach(world: &mut World, roots: &HashMap<String, (Entity, Placed)>, root: Entity, placed: &Placed) -> Vec<ContactObservation> {
    let Some(holding) = world.get::<Holding>(root).cloned() else { return vec![] };
    let Holding { grip, hands, phases, frame, authored, wrists } = holding;
    let size = Vec3::from(placed.placement.transform.scale) * world.get::<SocketSize>(root).map_or(Vec3::ONE, |s| s.0);
    let grip = grip.for_size(size.abs().element_sum() / 3.);
    // The actor stands where its placement has its position.
    let scene = rigid(global(world, root)).then(Pose { at: placed.pivot, turn: Quat::IDENTITY });
    let inside = |world: &World, e: Entity| scene.inverse().then(rigid(global(world, e)));
    let limbs = [ContactLimb::LeftHand, ContactLimb::RightHand];
    let chains = limbs.map(|limb| {
        let [a, b, c] = <[&str; 3]>::from(limb.chain_bones()).map(|n| joint(world, root, placed, n).ok());
        Some([a?, b?, c?])
    });
    let base = chains.map(|chain| chain.map(|[.., hand]| inside(world, hand)));
    let plan = grip.plan(&hands, phases, frame, scene, authored, base);
    let mut problems: Vec<_> = plan.problem.into_iter().collect();
    let mut found = vec![];
    let rest = world.get::<Rest>(root).cloned();
    let chest = joint(world, root, placed, "chest").ok().zip(rest.as_ref()).map(|(e, rest)| inside(world, e).turn * rest.above(world, e, root).inverse());
    for (i, limb) in limbs.into_iter().enumerate() {
        let (Some(chain), Some((to, weight))) = (chains[i], plan.wrists[i]) else { continue };
        let arm = Arm {
            joints: chain.map(|e| inside(world, e)),
            right: i == 1,
            chest: chest.unwrap_or_default(),
            rest: rest.as_ref().map(|rest| rest.above(world, chain[2], chain[1])).unwrap_or_default(),
        };
        let reached = arm.reach(to, weight, hands.bones(i));
        if let Some(reached) = &reached {
            for (k, (e, to)) in chain.into_iter().zip(reached.joints).enumerate() {
                // Only a shoulder moves. The other joints keep their place on the bone above.
                put(world, e, scene.then(to), k == 0 && to.at != arm.joints[0].at);
            }
            problems.extend(reached.problems.iter().map(|p| format!("{} hand: {p}", ["left", "right"][i])));
        }
        let (target, achieved) = (scene.point(to.at), global(world, chain[2]).w_axis.truncate());
        found.push(ContactObservation {
            limb,
            target_pos: target.to_array(),
            achieved_pos: achieved.to_array(),
            residual_m: achieved.distance(target),
            clamped: reached.as_ref().is_some_and(|r| r.clamped),
            degenerate: reached.is_none(),
        });
    }
    // Wrists without a grip have theirs already. This does not need the whole arm.
    for (i, limb) in limbs.into_iter().enumerate().filter(|(i, _)| grip.has(*i)) {
        if let Some(mut t) = joint(world, root, placed, limb.chain_bones().2).ok().and_then(|e| world.get_mut::<Transform>(e)) {
            t.rotation = (t.rotation * wrists[i]).normalize();
        }
    }
    world.entity_mut(root).insert(GripProblems(problems));
    let prop = placed.placement.score.as_ref().and_then(|s| roots.get(s.prop.as_ref()?));
    if let (Some((mut to, carrier)), Some((prop, own))) = (plan.prop, prop) {
        if let Some((c, [.., hand])) = carrier.and_then(|c| Some((c, chains[c.hand]?))) {
            // The arm may not reach as far as planned. The prop stays in the hand, except where the hand takes or leaves it: there
            // it is in its place, and what the arm lacks shows as a gap instead of a jump.
            to = to.towards(inside(world, hand).then(c.held), c.free, c.free);
        }
        let to = scene.then(to);
        let turn = world.get::<super::sprite::Billboard>(*prop).map_or(to.turn, |b| b.0);
        if let Some(mut t) = world.get_mut::<Transform>(*prop) {
            (t.rotation, t.translation) = (turn, to.at - turn * own.pivot);
        }
    }
    found
}

/// Turns a joint to a place in the scene, and moves it there too if `at`.
fn put(world: &mut World, e: Entity, to: Pose, at: bool) {
    let above = parent(world, e).map_or(Mat4::IDENTITY, |p| global(world, p));
    if let Some(mut t) = world.get_mut::<Transform>(e) {
        t.rotation = (rigid(above).turn.inverse() * to.turn).normalize();
        if at {
            t.translation = above.inverse().transform_point3(to.at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{asset::RenderAssetUsages, mesh::Indices, render::render_resource::PrimitiveTopology};

    #[test]
    fn only_the_hand_of_a_mesh_is_read() {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]])
            // The last vertex is on the forearm.
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(vec![[0, 1, 0, 0], [1, 0, 0, 0], [0; 4], [2, 0, 0, 0]]))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[0.75, 0.25, 0., 0.], [1., 0., 0., 0.], [1., 0., 0., 0.], [1., 0., 0., 0.]])
            .with_inserted_indices(Indices::U16(vec![0, 1, 2, 1, 2, 3]));
        let joints = [Some((None, Mat4::IDENTITY)), Some((Some((1, 2)), Mat4::from_translation(Vec3::Y))), None];
        // Another part of the body comes first.
        let (mut vertices, mut faces) = (vec![vec![]], vec![]);
        read_mesh(&mesh, &joints, &mut vertices, &mut faces);
        assert_eq!(faces, [[1, 2, 3]]);
        assert_eq!(vertices[1], [(None, Vec3::ZERO, 0.75), (Some((1, 2)), Vec3::Y, 0.25)]);
        assert_eq!(vertices[2], [(Some((1, 2)), Vec3::new(1., 1., 0.), 1.)]);
        assert!(vertices[4].is_empty());
    }

    #[test]
    fn a_fit_is_kept_for_the_same_hand_only() {
        let hand = |x: f32| HandSkin {
            bones: HandProfile::measure(true, [None; 5]),
            joints: [[Mat4::IDENTITY; 3]; 5],
            vertices: vec![vec![(None, Vec3::X * x, 1.)]],
            faces: vec![],
        };
        let mut fitted = Fitted::default();
        assert_eq!(fitted.both([Some(hand(0.)), Some(hand(1.))]), [Some(0), Some(1)]);
        assert_eq!(fitted.both([None, Some(hand(0.))]), [None, Some(0)]);
        // Many actors: each finds its own two hands, and old ones go.
        for x in 1..KEPT + 10 {
            let own = [x, x + 1000].map(|x| hand(x as f32));
            let at = fitted.both([Some(hand(x as f32)), Some(hand((x + 1000) as f32))]);
            assert!(at.iter().zip(&own).all(|(at, own)| fitted.0[at.unwrap()].hand == *own));
            assert!(fitted.0.len() <= KEPT);
        }
        assert!(!fitted.0.iter().any(|f| f.hand == hand(0.)));
    }
}
