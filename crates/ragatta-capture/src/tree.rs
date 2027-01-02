//! The nodes of a model and how they stand: names, places, skins, surfaces, face weights and clips, read from glTF without a renderer.
//! A [`Model`] is what the file says. A [`Tree`] is one placement of it, which a clip or the bind pose moves.

use crate::canonical::{keys_at, load_gltf_with_buffers};
use crate::ingest::{animation_duration, animation_names};
use glam::{Mat4, Quat, Vec3, Vec4};
use gltf::animation::{Interpolation, util::ReadOutputs};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

/// Where a node is in its parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Place {
    pub const IDENTITY: Self = Self { translation: Vec3::ZERO, rotation: Quat::IDENTITY, scale: Vec3::ONE };

    pub fn from_matrix(m: Mat4) -> Self {
        let (scale, rotation, translation) = m.to_scale_rotation_translation();
        Self { translation, rotation, scale }
    }

    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}

#[derive(Debug)]
pub struct Node {
    pub name: String,
    /// None for the root, which stands for the placement and is no node of the file.
    pub parent: Option<usize>,
    /// In the order of the file.
    pub children: Vec<usize>,
    pub rest: Place,
    pub weights: Vec<f32>,
    /// What the face shapes behind `weights` are called. Shorter, or with empty names, where the file does not say.
    pub shapes: Vec<String>,
    /// What the file says about the node, as JSON.
    pub extras: Option<String>,
    /// The material of each part of its mesh, in the order of the file.
    pub parts: Vec<Material>,
    skin: Option<usize>,
    mesh: Option<usize>,
}

/// What decides how a material can be changed. The rest of it is in the file.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    pub name: Option<String>,
    pub alpha: f32,
    /// Neither a cutout nor blended.
    pub opaque: bool,
}

#[derive(Debug)]
struct Skin {
    /// Each joint with its inverse bind matrix. None for one that is not in the scene.
    joints: Vec<Option<(usize, Mat4)>>,
}

/// One part of a mesh that joints or face shapes move.
#[derive(Debug, Default)]
pub struct Surface {
    pub points: Vec<Vec3>,
    /// Up to four joints of the skin for each point, and how much each of them moves it. Empty without a skin.
    pub joints: Vec<[u16; 4]>,
    pub shares: Vec<[f32; 4]>,
    /// Three for each triangle.
    pub corners: Vec<usize>,
    /// Where each face shape moves the points, one shape after the other.
    pub moves: Vec<Vec3>,
}

#[derive(Debug)]
pub struct Clip {
    name: String,
    /// The time of its last key.
    pub duration_sec: f32,
    /// Where it starts again: the last key of what moves. A track with one key does not, and a track of another scene counts.
    loop_sec: f32,
    tracks: Vec<Track>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Translation,
    Rotation,
    Scale,
    Weights,
}

#[derive(Debug)]
struct Track {
    node: usize,
    part: Part,
    by: Interpolation,
    times: Vec<f32>,
    /// `width` numbers for each key, and three times as many for a cubic spline.
    values: Vec<f32>,
    width: usize,
}

/// The first scene of a file. A parent comes before its children, and the last child before the others: where two nodes have
/// one name, the first in this order is the one that the name means.
#[derive(Debug)]
pub struct Model {
    pub nodes: Vec<Node>,
    /// What the file says about the scene, as JSON.
    pub extras: Option<String>,
    skins: Vec<Skin>,
    /// By the index of the mesh in the file. Empty for a mesh that stays as it is.
    meshes: Vec<Vec<Surface>>,
    clips: Result<Vec<Clip>, String>,
}

impl Model {
    /// A model without surfaces or clips: each node with its name, its parent and its place. The root is node 0, and not in the list.
    pub fn of_nodes(nodes: impl IntoIterator<Item = (String, usize, Place)>) -> Self {
        let mut all = vec![Node::root()];
        for (name, parent, rest) in nodes {
            let i = all.len();
            all[parent].children.insert(0, i);
            all.push(Node { name, parent: Some(parent), rest, ..Node::root() });
        }
        Self { nodes: all, extras: None, skins: vec![], meshes: vec![], clips: Ok(vec![]) }
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let (doc, buffers) = load_gltf_with_buffers(path)?;
        let scene = doc.scenes().next().ok_or_else(|| format!("{} has no scene", path.display()))?;
        let mut nodes = vec![Node::root()];
        let mut of_file = vec![None; doc.nodes().len()];
        let mut open: Vec<_> = scene.nodes().map(|n| (n, 0)).collect();
        while let Some((node, parent)) = open.pop() {
            let i = nodes.len();
            if of_file[node.index()].replace(i).is_some() {
                return Err(format!("{}: node {} has two parents", path.display(), node.index()));
            }
            open.extend(node.children().map(|c| (c, i)));
            nodes[parent].children.insert(0, i);
            nodes.push(read_node(&node, parent));
        }
        let skins = doc.skins().map(|skin| {
            let binds: Option<Vec<_>> = skin
                .reader(|b| buffers.get(b.index()).map(Vec::as_slice))
                .read_inverse_bind_matrices()
                .map(|all| all.map(|m| Mat4::from_cols_array_2d(&m)).collect());
            let bind = |i: usize| binds.as_ref().map_or(Some(Mat4::IDENTITY), |all| all.get(i).copied());
            Skin { joints: skin.joints().enumerate().map(|(i, j)| Some((of_file[j.index()]?, bind(i)?))).collect() }
        });
        let skins = skins.collect();
        let skinned: HashSet<usize> = nodes.iter().filter(|n| n.skin.is_some()).filter_map(|n| n.mesh).collect();
        let used: HashSet<usize> = nodes.iter().filter_map(|n| n.mesh).collect();
        let mesh = |mesh: gltf::Mesh| {
            let parts = mesh.primitives().filter(|p| used.contains(&mesh.index()) && (skinned.contains(&mesh.index()) || p.morph_targets().len() > 0));
            parts.filter_map(|p| read_surface(&p, &buffers)).collect()
        };
        let meshes = doc.meshes().map(mesh).collect();
        // A model whose clips share a name can stand still, but not play.
        let clips = animation_names(&doc).map_err(|e| e.to_string()).map(|names| {
            let clip = |(animation, name): (gltf::Animation, String)| {
                let tracks: Vec<_> = animation.channels().filter_map(|channel| read_track(&channel, &of_file, &buffers)).collect();
                let ends = animation.channels().filter_map(|c| {
                    let times: Vec<f32> = c.reader(|b| buffers.get(b.index()).map(Vec::as_slice)).read_inputs()?.collect();
                    times.last().copied().filter(|_| times.len() > 1)
                });
                let (duration_sec, loop_sec) = (animation_duration(&animation).unwrap_or(0.), ends.fold(0., f32::max));
                Clip { name, duration_sec, loop_sec, tracks }
            };
            doc.animations().zip(names).map(clip).collect()
        });
        let extras = scene.extras().as_ref().map(|e| e.get().to_owned());
        Ok(Self { nodes, extras, skins, meshes, clips })
    }

    /// The node and everything above it, up to the root.
    pub fn above(&self, node: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(node), |&n| self.nodes[n].parent)
    }

    /// Every surface that joints or face shapes move, with its node. The last one comes first, and those of a node come after
    /// those below it: whoever adds up their points gets the same sum each time.
    pub fn surfaces(&self) -> Vec<(usize, &Surface)> {
        let own = |node: usize| self.nodes[node].mesh.and_then(|m| self.meshes.get(m)).into_iter().flatten().rev().map(move |s| (node, s));
        self.from_below().into_iter().flat_map(own).collect()
    }

    /// Every node after those below it, and the last child first.
    pub fn from_below(&self) -> Vec<usize> {
        fn add(model: &Model, node: usize, out: &mut Vec<usize>) {
            model.nodes[node].children.iter().rev().for_each(|&c| add(model, c, out));
            out.push(node);
        }
        let mut out = vec![];
        add(self, 0, &mut out);
        out
    }

    /// The joints that move the surfaces of a node, each with its inverse bind matrix, by the numbers in [`Surface::joints`].
    pub fn skin(&self, node: usize) -> &[Option<(usize, Mat4)>] {
        self.nodes[node].skin.and_then(|s| self.skins.get(s)).map_or(&[], |s| &s.joints)
    }

    /// The node that a name means.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.parent.is_some() && n.name == name)
    }

    /// A clip by its name in the file, never another one: the library's list of clips can disagree with the model.
    pub fn clip(&self, name: &str) -> Result<&Clip, String> {
        let clips = self.clips.as_ref().map_err(String::clone)?;
        clips.iter().find(|c| c.name == name).ok_or_else(|| {
            let names: Vec<_> = clips.iter().map(|c| c.name.as_str()).collect();
            format!("clip `{name}` is not an animation of the model (it has: {})", names.join(", "))
        })
    }
}

impl Node {
    fn root() -> Self {
        let rest = Place::IDENTITY;
        Self { name: String::new(), parent: None, children: vec![], rest, weights: vec![], shapes: vec![], extras: None, parts: vec![], skin: None, mesh: None }
    }
}

/// None for a surface without points.
fn read_surface(primitive: &gltf::Primitive, buffers: &[Vec<u8>]) -> Option<Surface> {
    let reader = primitive.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
    let points: Vec<Vec3> = reader.read_positions()?.map(Vec3::from).collect();
    let moves = reader.read_morph_targets().flat_map(|(moves, ..)| {
        let mut moves: Vec<_> = moves.into_iter().flatten().map(Vec3::from).collect();
        moves.resize(points.len(), Vec3::ZERO);
        moves
    });
    let mut surface = Surface {
        moves: moves.collect(),
        joints: reader.read_joints(0).map(|j| j.into_u16().collect()).unwrap_or_default(),
        shares: reader.read_weights(0).map(|w| w.into_f32().collect()).unwrap_or_default(),
        corners: reader.read_indices().map(|i| i.into_u32().map(|i| i as usize).collect()).unwrap_or_default(),
        points,
    };
    // A part cannot be moved by joints that it names for some of its points only.
    if surface.joints.len() != surface.points.len() || surface.shares.len() != surface.points.len() {
        (surface.joints, surface.shares) = (vec![], vec![]);
    }
    Some(surface)
}

fn read_node(node: &gltf::Node, parent: usize) -> Node {
    let rest = match node.transform() {
        gltf::scene::Transform::Matrix { matrix } => Place::from_matrix(Mat4::from_cols_array_2d(&matrix)),
        gltf::scene::Transform::Decomposed { translation, rotation, scale } => {
            Place { translation: translation.into(), rotation: Quat::from_array(rotation), scale: scale.into() }
        }
    };
    let (mut weights, mut shapes) = (vec![], vec![]);
    if let Some(mesh) = node.mesh() {
        let count = mesh.primitives().map(|p| p.morph_targets().len()).max().unwrap_or(0);
        weights = mesh.weights().unwrap_or_default().to_vec();
        weights.resize(weights.len().max(count), 0.);
        let extras = mesh.extras().as_ref().and_then(|e| serde_json::from_str::<serde_json::Value>(e.get()).ok());
        shapes = extras.and_then(|e| serde_json::from_value(e.get("targetNames")?.clone()).ok()).unwrap_or_default();
    }
    let material = |m: gltf::Material| Material {
        name: m.name().map(str::to_owned),
        alpha: m.pbr_metallic_roughness().base_color_factor()[3],
        opaque: m.alpha_mode() == gltf::material::AlphaMode::Opaque,
    };
    Node {
        name: node.name().map_or_else(|| format!("GltfNode{}", node.index()), str::to_owned),
        parent: Some(parent),
        children: vec![],
        rest,
        weights,
        shapes,
        extras: node.extras().as_ref().map(|e| e.get().to_owned()),
        parts: node.mesh().into_iter().flat_map(|m| m.primitives().map(|p| material(p.material())).collect::<Vec<_>>()).collect(),
        skin: node.mesh().and(node.skin()).map(|s| s.index()),
        mesh: node.mesh().map(|m| m.index()),
    }
}

/// None for a track without a node in the scene, or whose keys make no sense.
fn read_track(channel: &gltf::animation::Channel, of_file: &[Option<usize>], buffers: &[Vec<u8>]) -> Option<Track> {
    let node = of_file[channel.target().node().index()]?;
    let by = channel.sampler().interpolation();
    let reader = channel.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
    let times: Vec<f32> = reader.read_inputs()?.collect();
    let (part, width, values) = match reader.read_outputs()? {
        ReadOutputs::Translations(all) => (Part::Translation, 3, all.flatten().collect::<Vec<_>>()),
        ReadOutputs::Rotations(all) => (Part::Rotation, 4, all.into_f32().flatten().collect()),
        ReadOutputs::Scales(all) => (Part::Scale, 3, all.flatten().collect()),
        ReadOutputs::MorphTargetWeights(all) => {
            let values: Vec<f32> = all.into_f32().collect();
            (Part::Weights, values.len() / (times.len() * parts(by)).max(1), values)
        }
    };
    let fits = !times.is_empty() && width > 0 && values.len() == times.len() * width * parts(by);
    (fits && times.is_sorted() && times.iter().all(|t| t.is_finite())).then_some(Track { node, part, by, times, values, width })
}

/// How many values a key has.
fn parts(by: Interpolation) -> usize {
    if by == Interpolation::CubicSpline { 3 } else { 1 }
}

impl Track {
    fn at(&self, seconds: f32) -> Vec<f32> {
        let (from, to, part) = keys_at(&self.times, seconds, self.by);
        let key = |key: usize, of: usize| {
            let start = (key * parts(self.by) + of) * self.width;
            &self.values[start..start + self.width]
        };
        let own = parts(self.by) / 2;
        let (a, b) = (key(from, own), key(to, own));
        if part == 0. {
            return a.to_vec();
        }
        if self.by == Interpolation::CubicSpline {
            // The curve of glTF: each key has the slope before it, itself and the slope after it.
            let (leave, arrive, step) = (key(from, 2), key(to, 0), self.times[to] - self.times[from]);
            let c = (Vec4::new(2., 1., -2., 1.) * part + Vec4::new(-3., -2., 3., -1.)) * part;
            let curve = |i: usize| a[i] * (c.x * part + 1.) + leave[i] * step * part * (c.y + 1.) + b[i] * part * c.z + arrive[i] * step * part * c.w;
            return (0..self.width).map(curve).collect();
        }
        if self.part == Part::Rotation {
            return Quat::from_slice(a).slerp(Quat::from_slice(b), part).to_array().to_vec();
        }
        a.iter().zip(b).map(|(a, b)| a * (1. - part) + b * part).collect()
    }
}

/// How one placement of a model stands.
#[derive(Debug, Clone)]
pub struct Tree {
    pub model: Arc<Model>,
    /// By the index of the node in the model.
    pub places: Vec<Place>,
    pub weights: Vec<Vec<f32>>,
    /// Which nodes are not drawn, and with them all below.
    pub hidden: Vec<bool>,
}

/// Of the same model, and standing the same way.
impl PartialEq for Tree {
    fn eq(&self, other: &Self) -> bool {
        let same = Arc::ptr_eq(&self.model, &other.model) || self.model.nodes.len() == 1 && other.model.nodes.len() == 1;
        same && self.places == other.places && self.weights == other.weights && self.hidden == other.hidden
    }
}

impl Tree {
    /// The model at rest, with its root at `root`.
    pub fn new(model: Arc<Model>, root: Place) -> Self {
        let mut places: Vec<_> = model.nodes.iter().map(|n| n.rest).collect();
        places[0] = root;
        let weights = model.nodes.iter().map(|n| n.weights.clone()).collect();
        let hidden = vec![false; places.len()];
        Self { model, places, weights, hidden }
    }

    /// The place of the parent of a node in the scene.
    pub fn world_above(&self, node: usize) -> Mat4 {
        self.above(node, &[])
    }

    /// Whether neither a node nor one above it is hidden. The root does not count.
    pub fn drawn(&self, node: usize) -> bool {
        self.model.above(node).filter(|&n| n > 0).all(|n| !self.hidden[n])
    }

    /// The place of a node in the scene.
    pub fn world(&self, node: usize) -> Mat4 {
        self.world_with(node, &[])
    }

    /// The same, where some nodes are known to be elsewhere.
    fn world_with(&self, node: usize, known: &[Option<Mat4>]) -> Mat4 {
        if let Some(Some(m)) = known.get(node) {
            return *m;
        }
        let local = self.places[node].matrix();
        self.model.nodes[node].parent.map_or(local, |p| self.world_with(p, known) * local)
    }

    fn above(&self, node: usize, known: &[Option<Mat4>]) -> Mat4 {
        self.model.nodes[node].parent.map_or(Mat4::IDENTITY, |p| self.world_with(p, known))
    }

    /// Puts every joint where the skins were bound. Many exports leave the joints in a frame of an animation, so a pose on top of
    /// them would start from the wrong place.
    ///
    /// A joint was bound at `frame * inverse(bind matrix)`. The frame is the parent of the topmost joint, and the node of the mesh
    /// plays no part. Each topmost joint has its own frame. shortcut: a skeleton under a joint of another skin is right only if that
    /// skin comes first; this has not been needed yet.
    pub fn reset_to_bind(&mut self) {
        let model = self.model.clone();
        let mut known = vec![None; self.places.len()];
        for skin in model.nodes.iter().filter_map(|n| model.skins.get(n.skin?)) {
            let joints: HashSet<usize> = skin.joints.iter().flatten().map(|j| j.0).collect();
            // A plain node may be between joints, so every ancestor counts.
            let top = |joint: usize| model.above(joint).filter(|n| joints.contains(n)).last().unwrap_or(joint);
            let bound: Vec<_> = skin.joints.iter().flatten().map(|&(joint, bind)| (joint, self.above(top(joint), &known) * bind.inverse())).collect();
            for (joint, at) in bound {
                known[joint] = Some(at);
            }
        }
        let places: Vec<_> = known.iter().enumerate().filter_map(|(i, at)| Some((i, Place::from_matrix(self.above(i, &known).inverse() * (*at)?)))).collect();
        for (i, place) in places {
            self.places[i] = place;
        }
    }

    /// Shows a clip at a moment. Time wraps at the end of the clip, so a walk goes on through a long sequence. What the clip does
    /// not name stays as it is.
    pub fn play(&mut self, clip: &str, seconds: f32) -> Result<(), String> {
        if !seconds.is_finite() {
            return Err(format!("animTimeSec must be finite, got {seconds}"));
        }
        let model = self.model.clone();
        let clip = model.clip(clip)?;
        let seconds = if clip.loop_sec > 0. { seconds.rem_euclid(clip.loop_sec) } else { 0. };
        for track in &clip.tracks {
            let (value, place) = (track.at(seconds), &mut self.places[track.node]);
            match track.part {
                Part::Translation => place.translation = Vec3::from_slice(&value),
                Part::Rotation => {
                    let turn = Quat::from_slice(&value);
                    place.rotation = if track.by == Interpolation::CubicSpline { turn.normalize() } else { turn };
                }
                Part::Scale => place.scale = Vec3::from_slice(&value),
                Part::Weights => self.weights[track.node].iter_mut().zip(value).for_each(|(slot, w)| *slot = w),
            }
        }
        Ok(())
    }

    /// Turns every node that `turns` names, on top of how it stands.
    pub fn turn(&mut self, turns: &std::collections::BTreeMap<String, Quat>) {
        for (node, place) in self.model.nodes.iter().zip(&mut self.places).skip(1) {
            if let Some(by) = turns.get(&node.name) {
                place.rotation *= *by;
            }
        }
    }

    /// Offers every weight to `edit`, as [`edit_weights`] does.
    pub fn edit_weights(&mut self, mut edit: impl FnMut(&str, &mut f32) -> bool) {
        for (node, weights) in self.model.nodes.iter().zip(&mut self.weights) {
            edit_weights(weights, &node.shapes, &mut edit);
        }
    }
}

/// Offers each weight to `edit` by the name of its shape, then as `target<index>` unless the name was taken.
pub fn edit_weights(weights: &mut [f32], shapes: &[String], mut edit: impl FnMut(&str, &mut f32) -> bool) {
    for (i, slot) in weights.iter_mut().enumerate() {
        let name = shapes.get(i).filter(|n| !n.is_empty());
        if !name.is_some_and(|n| edit(n, slot)) {
            edit(&format!("target{i}"), slot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const STALE: Place = Place { translation: Vec3::new(5., 5., 5.), rotation: Quat::from_xyzw(0., 0., 0.479_425_5, 0.877_582_6), scale: Vec3::ONE };

    fn up(y: f32) -> Mat4 {
        Mat4::from_translation(Vec3::Y * y)
    }

    fn at(x: f32, y: f32) -> Place {
        Place { translation: Vec3::new(x, y, 0.), ..Place::IDENTITY }
    }

    /// Nodes with their parents and places. One skin of a mesh on the last node puts each joint at a height in its frame.
    fn bound(nodes: &[(usize, Place)], skin: &[(usize, f32)]) -> Tree {
        let node = |parent, rest| Node { parent, rest, ..Node::root() };
        let mut nodes: Vec<_> = std::iter::once(node(None, Place::IDENTITY)).chain(nodes.iter().map(|&(p, at)| node(Some(p), at))).collect();
        nodes.push(Node { skin: Some(0), ..node(Some(0), at(5., 0.)) });
        let skins = vec![Skin { joints: skin.iter().map(|&(joint, y)| Some((joint, up(y).inverse()))).collect() }];
        let mut tree = Tree::new(Arc::new(Model { nodes, skins, ..Model::of_nodes([]) }), at(0., 9.));
        tree.reset_to_bind();
        tree
    }

    fn is(tree: &Tree, node: usize, y: f32) {
        let p = tree.places[node];
        assert!(p.translation.abs_diff_eq(Vec3::Y * y, 1e-4) && p.rotation.abs_diff_eq(Quat::IDENTITY, 1e-4), "{p:?}, not {y}");
    }

    #[test]
    fn joints_go_to_the_bind_pose_wherever_the_mesh_and_the_placement_are() {
        let tree = bound(&[(0, STALE), (1, STALE)], &[(1, 1.), (2, 2.)]);
        is(&tree, 1, 1.);
        is(&tree, 2, 1.);
        assert_eq!((tree.places[0], tree.places[3]), (at(0., 9.), at(5., 0.)), "only joints move");
    }

    #[test]
    fn a_plain_node_between_joints_stays() {
        // The plain node is 1 above the first joint, which is at 1, so the second joint at 3 is 1 above it.
        let tree = bound(&[(0, STALE), (1, at(0., 1.)), (2, STALE)], &[(1, 1.), (3, 3.)]);
        is(&tree, 1, 1.);
        is(&tree, 2, 1.);
        is(&tree, 3, 1.);
    }

    #[test]
    fn each_topmost_joint_has_the_frame_of_its_own_parent() {
        let tree = bound(&[(0, Place { scale: Vec3::splat(2.), ..at(10., 0.) }), (0, at(-10., 0.)), (1, STALE), (2, STALE)], &[(3, 1.), (4, 1.)]);
        is(&tree, 3, 1.);
        is(&tree, 4, 1.);
    }

    /// A model of two nodes of one name, a face, and tracks of every kind, all with keys at 1 s and 3 s.
    fn model(more: serde_json::Value) -> Result<Model, String> {
        use base64::prelude::*;
        let numbers: [&[f32]; 6] = [
            &[1., 3.],
            &[0., 0., 0., 2., 4., 6.],
            // Two turns that are half a turn apart.
            &[0., 0., 0., 1., 0., 1., 0., 0.],
            &[0.2, 0.4, 0.6, 0.8],
            // A cubic spline: slope, value, slope.
            &[9., 9., 9., 0., 0., 0., 1., 0., 0., 0., 0., 0., 2., 0., 0., 9., 9., 9.],
            &[1., 0., 0., 0., 1., 0., 0., 0., 1.],
        ];
        let (mut bytes, mut views, mut accessors) = (vec![], vec![], vec![]);
        for (i, (all, (kind, width))) in numbers.iter().zip([("SCALAR", 1), ("VEC3", 3), ("VEC4", 4), ("SCALAR", 1), ("VEC3", 3), ("VEC3", 3)]).enumerate() {
            views.push(json!({"buffer": 0, "byteOffset": bytes.len(), "byteLength": all.len() * 4}));
            accessors.push(
                json!({"bufferView": i, "componentType": 5126, "type": kind, "count": all.len() / width, "min": vec![0.; width], "max": vec![if i == 0 { 3. } else { 9. }; width]}),
            );
            bytes.extend(all.iter().flat_map(|v| v.to_le_bytes()));
        }
        accessors.push(json!({"bufferView": 0, "byteOffset": 4, "componentType": 5126, "type": "SCALAR", "count": 1, "min": [3.], "max": [3.]}));
        accessors.push(json!({"bufferView": 1, "componentType": 5126, "type": "VEC3", "count": 1}));
        let sampler = |output: usize, by: &str| json!({"input": 0, "output": output, "interpolation": by});
        let channel = |sampler: usize, path: &str| json!({"sampler": sampler, "target": {"node": 1, "path": path}});
        let clip = |name: &str, output: usize, by: &str, path: &str| json!({"name": name, "samplers": [sampler(output, by)], "channels": [channel(0, path)]});
        let mut doc = json!({
            "asset": {"version": "2.0"}, "scenes": [{"nodes": [0]}],
            "nodes": [{"name": "a", "children": [1, 2]}, {"name": "twin", "mesh": 0}, {"name": "twin"}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 5}, "targets": [{"POSITION": 5}, {"POSITION": 5}]}], "weights": [0.5],
                "extras": {"targetNames": ["smile"]}}],
            "buffers": [{"byteLength": bytes.len(), "uri": format!("data:application/octet-stream;base64,{}", BASE64_STANDARD.encode(&bytes))}],
            "bufferViews": views, "accessors": accessors,
            "animations": [clip("move", 1, "LINEAR", "translation"), clip("turn", 2, "LINEAR", "rotation"), clip("step", 1, "STEP", "scale"),
                clip("face", 3, "LINEAR", "weights"), clip("curve", 4, "CUBICSPLINE", "translation")]});
        doc.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.gltf");
        std::fs::write(&path, doc.to_string()).unwrap();
        Model::read(&path)
    }

    #[test]
    fn a_clip_moves_what_it_names() {
        let model = Arc::new(model(json!({})).unwrap());
        let node = model.nodes.iter().position(|n| !n.weights.is_empty()).unwrap();
        let play = |clip: &str, seconds: f32| {
            let mut tree = Tree::new(model.clone(), Place::IDENTITY);
            tree.play(clip, seconds).unwrap();
            (tree.places[node], tree.weights[node].clone())
        };
        let moved = |x: f32, y: f32, z: f32| (Place { translation: Vec3::new(x, y, z), ..Place::IDENTITY }, vec![0.5, 0.]);
        assert_eq!(play("move", 2.), moved(1., 2., 3.), "what the clip does not name stays");
        assert_eq!([play("move", 0.5), play("move", 1.)], [moved(0., 0., 0.), moved(0., 0., 0.)], "before the first key and on it");
        assert_eq!(play("move", 5.), play("move", 2.), "a clip of 3 s starts again");
        assert_eq!(play("move", -1.), play("move", 2.));
        let (turned, _) = play("turn", 2.);
        assert!(turned.rotation.abs_diff_eq(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), 1e-6), "{turned:?}");
        assert_eq!(play("step", 2.9).0.scale, Vec3::ZERO);
        let (_, face) = play("face", 2.);
        assert!((face[0] - 0.4).abs() < 1e-6 && (face[1] - 0.6).abs() < 1e-6, "{face:?}");
        // Half way: half the way, and an eighth of the first slope times 2 s.
        assert_eq!(play("curve", 2.), moved(1.25, 0., 0.));
    }

    #[test]
    fn a_clip_is_as_long_as_its_last_key_and_starts_again_when_nothing_moves() {
        // Accessor 6 is one key at 3 s, and accessor 7 one place.
        let clip = |samplers: serde_json::Value, nodes: &[usize]| {
            let channels: Vec<_> = nodes.iter().enumerate().map(|(i, node)| json!({"sampler": i, "target": {"node": node, "path": "translation"}})).collect();
            json!({"name": "c", "samplers": samplers, "channels": channels})
        };
        let (moves, holds) = (json!({"input": 0, "output": 1}), json!({"input": 6, "output": 7}));
        let length = |more: serde_json::Value| {
            let model = model(more).unwrap();
            let clip = model.clip("c").unwrap();
            (clip.duration_sec, clip.loop_sec, clip.tracks.len())
        };
        assert_eq!(length(json!({"animations": [clip(json!([holds]), &[1])]})), (3., 0., 1), "one key");
        let elsewhere = json!({"scenes": [{"nodes": [2]}, {"nodes": [0]}], "nodes": [{"children": [1]}, {}, {}], "animations": [clip(json!([moves]), &[1])]});
        assert_eq!(length(elsewhere), (3., 3., 0), "a track of another scene");
    }

    #[test]
    fn surfaces_are_read_where_joints_or_shapes_move_them() {
        // Node 1 has the face of the model, and node 2 a mesh that nothing moves.
        let still = json!({"primitives": [{"attributes": {"POSITION": 5}}]});
        let face = json!({"primitives": [{"attributes": {"POSITION": 5}, "targets": [{"POSITION": 5}, {"POSITION": 5}]}, {"attributes": {"POSITION": 5}}]});
        let nodes = |skin: serde_json::Value| json!([{"children": [1, 2]}, {"mesh": 0}, {"mesh": 1, "skin": skin}, {}]);
        let found = model(json!({"meshes": [face, still], "nodes": nodes(json!(null))})).unwrap();
        let [(node, surface)] = found.surfaces()[..] else { panic!("{:?}", found.surfaces()) };
        assert_eq!((found.nodes[node].weights.len(), surface.points.len()), (2, 3));
        assert_eq!(surface.moves, [&surface.points[..], &surface.points[..]].concat(), "one shape after the other");
        assert!(found.skin(node).is_empty());
        // Node 3 is not in the scene. The joint after it keeps its number.
        let found = model(json!({"meshes": [face, still], "nodes": nodes(json!(0)), "skins": [{"joints": [3, 0]}]})).unwrap();
        let of: Vec<_> = found.surfaces().iter().map(|(node, _)| *node).collect();
        let skinned = found.nodes[1].children[1];
        assert_eq!(of, [skinned, found.nodes[1].children[0]], "the last node first");
        assert_eq!(found.skin(skinned), [None, Some((1, Mat4::IDENTITY))]);
    }

    #[test]
    fn a_name_means_one_node_or_one_clip() {
        let found = model(json!({})).unwrap();
        assert_eq!(found.nodes[found.find("twin").unwrap()].weights.len(), 0, "the last of two children");
        assert_eq!(found.nodes[1].children.iter().map(|&i| found.nodes[i].weights.len()).collect::<Vec<_>>(), [2, 0], "children are in the order of the file");
        assert!(found.find("").is_none());
        assert!(found.clip("jump").unwrap_err().contains("it has: move, turn, step, face, curve"));
        assert!(Tree::new(Arc::new(found), Place::IDENTITY).play("move", f32::NAN).is_err());
        let still = json!({"samplers": [], "channels": []});
        assert_eq!(model(json!({"animations": [still]})).unwrap().clip("clip0").unwrap().duration_sec, 0., "a clip without a name has its number");
        let twice = model(json!({"animations": [{"name": "walk", "samplers": [], "channels": []}, {"name": "walk", "samplers": [], "channels": []}]}));
        assert!(twice.unwrap().clip("walk").unwrap_err().contains("two glTF animations are named `walk`"), "such a model can still stand");
    }

    #[test]
    fn weights_are_set_by_name_or_by_number() {
        let mut weights = [0., 0., 0.2];
        edit_weights(&mut weights, &["wide".into(), String::new(), "strong".into()], |name, slot| {
            let new = [("wide", 0.75), ("target1", 0.4), ("unused", 1.)].into_iter().find(|(n, _)| *n == name);
            new.inspect(|(_, w)| *slot = *w).is_some()
        });
        assert_eq!(weights, [0.75, 0.4, 0.2]);
    }
}
