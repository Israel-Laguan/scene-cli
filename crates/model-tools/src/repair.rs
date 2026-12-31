//! What to change for a repair request, and whether a repaired file is still the same model everywhere else (#29). Another program
//! numbers nodes and vertices in its own way, so everything is compared by its name and its place.
use crate::Result;
use crate::array::Array;
use crate::document::{Model, index, list};
use crate::modules::{Source, by_names, inspect, look, most_of, wide};
use crate::scene::{Clip, Tree};
use crate::surface;
use glam::{DMat3, DMat4, DVec3, DVec4};
use il_teatrino_model::modules::{Options, Plan, RepairRequest, Tolerances};
use ragatta_core::CanonicalBone as Bone;
use ragatta_core::modules::{Check, Kind};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// One change that a repair program may make. There are no others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Change {
    /// Hang a joint on another one, and leave it where it is.
    Attach { joint: String, parent: String },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub request: RepairRequest,
    /// For a repair program. Empty if none of them can do it.
    pub changes: Vec<Change>,
    /// Options that solve it without any repair, with `null` where somebody has to choose.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Value>,
    /// What a person does by hand.
    pub steps: Vec<String>,
}

/// What would put a module right. A mapping comes before a repair, because it changes no file.
pub fn propose(source: &Source, options: &Options, module: &str) -> Result<(Plan, Proposal)> {
    let plan = inspect(source, options)?;
    let request = plan.repairs.iter().find(|r| r.module == module).cloned();
    let request = request
        .ok_or_else(|| format!("{module} needs no repair{}", if plan.manifest.module(module).is_none() { ", and there is no such module" } else { "" }))?;
    let part = plan.manifest.module(module).ok_or("the plan has no such module")?;
    let (mut changes, mut wanted, mut steps) = (vec![], None, vec![]);
    match request.route.as_str() {
        "attachment" => {
            let (seen, _) = look(source, options)?;
            let first = part.joints.first().ok_or("the module has no joints")?;
            let at = |i: usize| DVec3::from(seen.rest[i].at);
            let place = at(first.node.index);
            // The place decides for everything that has no usual one.
            let near = Bone::CORE_BONES.iter().filter_map(|b| seen.body.get(b)).min_by(|a, b| at(**a).distance(place).total_cmp(&at(**b).distance(place)));
            let usual = match part.kind {
                Kind::Wing => seen.body.get(&Bone::Chest),
                Kind::Tail => seen.body.get(&Bone::Pelvis),
                _ => None,
            };
            let parent = *usual.or(near).ok_or("no joint of the body is known to hang it on")?;
            let parent = source.model.doc["nodes"][parent]["name"].as_str().unwrap_or_default().to_owned();
            steps.push(format!("Make `{parent}` the parent of `{}`, keep its offset, and do not connect them.", first.node.name));
            changes.push(Change::Attach { joint: first.node.name.clone(), parent });
        }
        "mapping" if part.kind == Kind::Body => {
            let missing: BTreeMap<_, _> =
                Bone::CORE_BONES.iter().filter(|b| !part_has(&plan, source, **b, options)).map(|b| (b.crosswalk_name(), Value::Null)).collect();
            steps.push("Name the joint of each of these controls in options.body.".into());
            wanted = Some(json!({"body": missing}));
        }
        "mapping" => {
            let joints: Vec<_> = part.joints.iter().map(|j| format!("#{}", j.node.index)).collect();
            steps.push(format!("Say what {module} is: tail, wing, limb or appendage. If names are shared, rename them in the source."));
            wanted = Some(json!({"modules": {module: {"kind": null, "joints": joints}}}));
        }
        _ => {
            steps.extend(request.failed.iter().map(|c| format!("{}: {}", c.name, c.detail)));
            steps.push("Model and weight the missing parts by hand. Names alone never make a joint move skin.".into());
        }
    }
    Ok((plan, Proposal { request, changes, options: wanted, steps }))
}

fn part_has(_: &Plan, source: &Source, bone: Bone, options: &Options) -> bool {
    look(source, options).is_ok_and(|(seen, _)| seen.body.contains_key(&bone))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub passed: bool,
    /// Every reason to refuse the file.
    pub problems: Vec<String>,
    pub module: String,
    pub before: Vec<Check>,
    pub after: Vec<Check>,
    /// Vertices of the source that were found again, of how many.
    pub vertices: [usize; 2],
    /// Triangles outside of a part that was modelled again, with the same corners, normals and texture coordinates, of how many.
    pub faces: [usize; 2],
    pub rest_vertex_m: f64,
    pub animated_vertex_m: f64,
    pub joint_m: f64,
    pub clips: usize,
    pub source_sha256: String,
    pub repaired_sha256: String,
}

struct Follow {
    name: String,
    node: usize,
    /// From the mesh to the joint.
    bind: DMat4,
    weight: f64,
}

/// A vertex in its mesh, with everything that makes it what it is.
struct Vertex {
    follows: Vec<Follow>,
    /// It belongs to a node without a skin and without a name, so another program may have made up a name.
    unnamed: bool,
    point: DVec4,
    /// How each face shape moves it at rest, in the scene. Shapes that do not are left out.
    shapes: Vec<(usize, DVec3)>,
    /// In the scene at rest.
    normal: Option<DVec3>,
    uvs: Vec<[f64; 2]>,
    colour: Option<[f64; 4]>,
}

/// A triangle, line or point: its vertices and its material.
struct Face {
    corners: Vec<usize>,
    material: Option<usize>,
    /// The node of its mesh.
    node: usize,
}

struct Shape<'a> {
    model: &'a Model,
    tree: Tree,
    by_name: HashMap<&'a str, usize>,
    vertices: Vec<Vertex>,
    faces: Vec<Face>,
}

/// The names of the face shapes of a mesh. Without names, programs count them in their own way.
fn shape_names(mesh: &Value) -> Vec<String> {
    let count = list(mesh, "primitives").iter().map(|p| list(p, "targets").len()).max().unwrap_or(0);
    let plain = |name: &str| {
        let number = name.strip_prefix("target").map(|n| n.trim_start_matches('_'));
        number.filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map_or_else(|| name.to_owned(), |n| format!("#{n}"))
    };
    (0..count).map(|i| mesh["extras"]["targetNames"][i].as_str().map_or_else(|| format!("#{i}"), plain)).collect()
}

/// Turns a direction like the surface that it stands on.
fn upright(m: &DMat4) -> DMat3 {
    let m = DMat3::from_mat4(*m);
    if m.determinant().abs() < 1e-18 { m } else { m.inverse().transpose() }
}

impl<'a> Shape<'a> {
    /// `known` gives every name of a face shape a number, the same one for both files.
    fn new(model: &'a Model, known: &mut BTreeMap<String, usize>) -> Result<Self> {
        let doc = &model.doc;
        let tree = Tree::new(doc)?;
        let worlds = tree.rest(doc);
        let by_name = tree.order.iter().filter_map(|i| Some((doc["nodes"][*i]["name"].as_str()?, *i))).collect();
        let (mut vertices, mut faces) = (vec![], vec![]);
        for &i in &tree.order {
            let node = &doc["nodes"][i];
            let Some(mesh) = index(&node["mesh"]).and_then(|m| list(doc, "meshes").get(m)) else { continue };
            let skin = index(&node["skin"]).and_then(|s| list(doc, "skins").get(s));
            let name = |i: usize| doc["nodes"][i]["name"].as_str().unwrap_or_default().to_owned();
            let bones: Vec<(usize, String, DMat4)> = match skin {
                None => vec![(i, name(i), DMat4::IDENTITY)],
                Some(skin) => {
                    let binds = Some(&skin["inverseBindMatrices"]).filter(|b| !b.is_null());
                    let binds = binds.map(|b| wide(model, b, 16).ok_or("a skin has damaged bind matrices")).transpose()?;
                    let bind =
                        |k: usize| binds.filter(|b| k < b.len()).map_or(DMat4::IDENTITY, |b| DMat4::from_cols_array(&std::array::from_fn(|c| b.get(k, c))));
                    list(skin, "joints").iter().filter_map(index).enumerate().map(|(k, j)| (j, name(j), bind(k))).collect()
                }
            };
            let numbers: Vec<usize> = shape_names(mesh)
                .into_iter()
                .map(|n| {
                    let next = known.len();
                    *known.entry(n).or_insert(next)
                })
                .collect();
            for primitive in list(mesh, "primitives") {
                let a = &primitive["attributes"];
                let read = |v: &Value, width: usize| wide(model, v, width).ok_or_else(|| "a mesh has damaged vertices".to_owned());
                let p = read(&a["POSITION"], 3)?;
                let all = |key: &str, width: usize| (0..).map_while(|n| a.get(format!("{key}_{n}"))).map(|v| read(v, width)).collect::<Result<Vec<_>>>();
                let (joints, weights, uvs) = (all("JOINTS", 4)?, all("WEIGHTS", 4)?, all("TEXCOORD", 2)?);
                let normals = a.get("NORMAL").map(|v| read(v, 3)).transpose()?;
                let colours = a.get("COLOR_0").and_then(|v| model.array(v).ok()).filter(|c| c.len() == p.len() && c.width >= 3);
                let moves = list(primitive, "targets").iter().map(|t| if t["POSITION"].is_null() { Ok(None) } else { read(&t["POSITION"], 3).map(Some) });
                let moves: Vec<_> = moves.collect::<Result<_>>()?;
                let lengths = joints.iter().chain(&weights).chain(&uvs).chain(&normals).chain(moves.iter().flatten()).map(|a| a.len());
                if lengths.into_iter().any(|n| n != p.len()) {
                    return Err("a mesh has parts of different lengths".into());
                }
                let first = vertices.len();
                for v in 0..p.len() {
                    let mut follows = vec![];
                    let mut follow = |k: usize, weight: f64| {
                        if let Some((node, name, bind)) = bones.get(k).filter(|_| weight > 0.) {
                            follows.push(Follow { name: name.clone(), node: *node, bind: *bind, weight });
                        }
                    };
                    if skin.is_none() {
                        follow(0, 1.);
                    } else {
                        joints.iter().zip(&weights).for_each(|(j, w)| (0..4).for_each(|c| follow(j.get(v, c) as usize, w.get(v, c))));
                    }
                    let at = |a: &Array| DVec3::new(a.get(v, 0), a.get(v, 1), a.get(v, 2));
                    let sum: f64 = follows.iter().map(|f| f.weight).sum::<f64>().max(1e-9);
                    let shapes = moves.iter().zip(&numbers).filter_map(|(m, n)| {
                        let by = at((*m)?);
                        let by = if by == DVec3::ZERO {
                            by
                        } else {
                            follows.iter().map(|f| (worlds[f.node] * f.bind).transform_vector3(by) * f.weight).sum::<DVec3>() / sum
                        };
                        (by.length_squared() > 1e-14).then_some((*n, by))
                    });
                    let mut shapes: Vec<_> = shapes.collect();
                    shapes.sort_by_key(|s| s.0);
                    let normal =
                        normals.map(|n| follows.iter().map(|f| upright(&(worlds[f.node] * f.bind)) * at(n) * f.weight).sum::<DVec3>().normalize_or_zero());
                    vertices.push(Vertex {
                        unnamed: skin.is_none() && follows.iter().all(|f| f.name.is_empty()),
                        point: at(p).extend(1.),
                        shapes,
                        normal,
                        uvs: uvs.iter().map(|u| [u.get(v, 0), u.get(v, 1)]).collect(),
                        colour: colours.map(|c| std::array::from_fn(|k| if k < c.width { c.get(v, k) } else { 1. })),
                        follows,
                    });
                }
                let material = index(&primitive["material"]);
                faces.extend(surface::faces(model, primitive)?.into_iter().map(|c| Face { corners: c.iter().map(|v| first + v).collect(), material, node: i }));
            }
        }
        Ok(Self { model, tree, by_name, vertices, faces })
    }

    fn at(&self, v: &Vertex, worlds: &[DMat4]) -> DVec3 {
        let sum: DVec4 = v.follows.iter().map(|f| worlds[f.node] * f.bind * v.point * f.weight).sum();
        (sum / sum.w.max(1e-9)).truncate()
    }

    fn rest(&self) -> Vec<DMat4> {
        self.tree.rest(&self.model.doc)
    }

    fn parent(&self, name: &str) -> Option<&str> {
        let up = self.tree.parents[*self.by_name.get(name)?]?;
        self.model.doc["nodes"][up]["name"].as_str()
    }

    /// The names of the face shapes that are drawn.
    fn shapes(&self) -> BTreeSet<String> {
        let nodes = self.tree.order.iter().filter_map(|i| list(&self.model.doc, "meshes").get(index(&self.model.doc["nodes"][*i]["mesh"])?));
        nodes.flat_map(shape_names).collect()
    }
}

fn weights(v: &Vertex) -> BTreeMap<&str, f64> {
    let mut out = BTreeMap::new();
    v.follows.iter().for_each(|f| *out.entry(f.name.as_str()).or_insert(0.) += f.weight);
    out
}

/// Whether two vertices follow the same joints and the same face shapes.
fn alike(v: &Vertex, w: &Vertex, within: f64) -> bool {
    let joints = v.unnamed || w.unnamed || {
        let (v, w) = (weights(v), weights(w));
        v.keys().chain(w.keys()).all(|k| (v.get(k).unwrap_or(&0.) - w.get(k).unwrap_or(&0.)).abs() < 0.02)
    };
    let by = |v: &Vertex, n: usize| v.shapes.binary_search_by_key(&n, |s| s.0).map_or(DVec3::ZERO, |i| v.shapes[i].1);
    joints && v.shapes.iter().chain(&w.shapes).all(|(n, _)| by(v, *n).distance(by(w, *n)) <= within)
}

/// The vertices of a model at rest, to look them up by their place.
struct Grid<'a> {
    shape: &'a Shape<'a>,
    cell: f64,
    cells: HashMap<glam::I64Vec3, Vec<(usize, DVec3)>>,
}

impl<'a> Grid<'a> {
    fn new(shape: &'a Shape<'a>, within: f64) -> Self {
        let mut out = Self { shape, cell: (within * 4.).max(1e-3), cells: HashMap::new() };
        let rest = shape.rest();
        for (i, v) in shape.vertices.iter().enumerate() {
            let p = shape.at(v, &rest);
            out.cells.entry(out.key(p)).or_default().push((i, p));
        }
        out
    }

    fn key(&self, p: DVec3) -> glam::I64Vec3 {
        (p / self.cell).floor().as_i64vec3()
    }

    /// The vertices that are alike and not further away.
    fn around(&self, v: &'a Vertex, p: DVec3, within: f64) -> impl Iterator<Item = (usize, f64)> {
        let near = (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| glam::I64Vec3::new(x, y, z))));
        let all = near.filter_map(move |d| self.cells.get(&(self.key(p) + d))).flatten().map(move |(i, q)| (*i, p.distance(*q)));
        all.filter(move |(i, d)| *d <= within && alike(v, &self.shape.vertices[*i], within.max(1e-4)))
    }
}

/// Finds the vertices of one model in another, by place, weights and face shapes.
fn matches(a: &Shape, b: &Grid, within: f64) -> Vec<Option<usize>> {
    let rest = a.rest();
    a.vertices.iter().map(|v| b.around(v, a.at(v, &rest), within).min_by(|x, y| x.1.total_cmp(&y.1).then(x.0.cmp(&y.0))).map(|(i, _)| i)).collect()
}

/// The same place on a surface: texture coordinates, normal and colour. `b` can say more than `a`.
fn painted(a: &Vertex, b: &Vertex) -> bool {
    a.uvs.iter().enumerate().all(|(i, u)| b.uvs.get(i).is_some_and(|w| (u[0] - w[0]).abs() < 1e-4 && (u[1] - w[1]).abs() < 1e-4))
        // About 3 degrees, because some programs store normals in few bits.
        && a.normal.filter(|n| *n != DVec3::ZERO).is_none_or(|n| b.normal.is_some_and(|m| n.distance(m) < 0.05))
        && a.colour.is_none_or(|c| b.colour.is_some_and(|d| c.iter().zip(d).all(|(x, y)| (x - y).abs() < 0.02)))
}

/// A face with its corners in the order of its key.
struct Candidate {
    corners: Vec<usize>,
    material: Option<usize>,
    face: usize,
}

/// Where a face is.
enum Spot {
    /// Two corners are at one place, so it has no surface. Some programs leave such faces out.
    Flat,
    /// A corner is at a place that the other file does not have.
    Lost,
    /// The places of its corners from the smallest number on, with the same way around, and the corners in that order.
    At(Vec<usize>, Vec<usize>),
}

fn spot(f: &Face, place: &[Option<usize>]) -> Spot {
    let Some(at) = f.corners.iter().map(|c| place[*c]).collect::<Option<Vec<_>>>() else { return Spot::Lost };
    if at.iter().collect::<BTreeSet<_>>().len() < at.len() {
        return Spot::Flat;
    }
    let first = (0..at.len()).min_by_key(|i| at[*i]).unwrap_or(0);
    let turn = |v: &[usize]| v[first..].iter().chain(&v[..first]).copied().collect();
    Spot::At(turn(&at), turn(&f.corners))
}

/// What came out of comparing every face.
#[derive(Default)]
struct Faces {
    /// Of the source: found again, of how many.
    found: [usize; 2],
    fresh: usize,
    /// What is different about materials.
    other: BTreeSet<String>,
    /// Nodes of both files whose meshes share a face, so they have to move their face shapes alike.
    nodes: BTreeSet<(usize, usize)>,
}

/// `place` gives each vertex the number of its place, the same one for both files, and `free` says which vertices may change.
fn compare_faces(a: &Shape, b: &Shape, place: [&[Option<usize>]; 2], free: impl Fn(&Vertex) -> bool) -> Result<Faces> {
    let mut nodes: BTreeSet<(usize, usize)> = BTreeSet::new();
    let moods = moods(a, b)?;
    let mut alike = HashMap::new();
    let name = |s: &Shape, i: usize| s.model.doc["nodes"][i]["name"].clone();
    // The faces of both files at each place.
    let mut places: BTreeMap<Vec<usize>, [Vec<Candidate>; 2]> = BTreeMap::new();
    let mut fresh: Vec<_> = b.faces.iter().map(|f| !f.corners.iter().any(|c| free(&b.vertices[*c]))).collect();
    let (mut found, mut all, mut other) = (0, 0, BTreeSet::new());
    for (face, f) in a.faces.iter().enumerate().filter(|(_, f)| !f.corners.iter().any(|c| free(&a.vertices[*c]))) {
        match spot(f, place[0]) {
            Spot::Flat => continue,
            Spot::Lost => {}
            Spot::At(key, corners) => places.entry(key).or_default()[0].push(Candidate { corners, material: f.material, face }),
        }
        all += 1;
    }
    for (face, f) in b.faces.iter().enumerate() {
        match spot(f, place[1]) {
            Spot::Flat => fresh[face] = false,
            Spot::Lost => {}
            Spot::At(key, corners) => places.entry(key).or_default()[1].push(Candidate { corners, material: f.material, face }),
        }
    }
    let mut same: HashMap<_, Vec<&'static str>> = HashMap::new();
    for [old, new] in places.values() {
        if old.len() * new.len() > PAIRS_AT_ONE_PLACE {
            return Err(format!("{} and {} faces are at one place, which is too many to compare", old.len(), new.len()));
        }
        // What can stand for what, the most alike first, whatever the order in the files is.
        let mut pairs = vec![];
        for (i, f) in old.iter().enumerate() {
            for (j, c) in new.iter().enumerate() {
                let corners = || f.corners.iter().zip(&c.corners).map(|(i, j)| (&a.vertices[*i], &b.vertices[*j]));
                if !corners().all(|(v, w)| painted(v, w)) {
                    continue;
                }
                let differs = same.entry((f.material, c.material)).or_insert_with(|| surface::materials((a.model, f.material), (b.model, c.material))).len();
                let pair = (a.faces[f.face].node, b.faces[c.face].node);
                let mood = old.len() * new.len() == 1
                    || *alike.entry(pair).or_insert_with(|| {
                        let one = BTreeSet::from([pair]);
                        moods.iter().all(|(x, y, times)| times.iter().all(|t| x.apart(y, &one, *t) <= WEIGHT))
                    });
                let exact = corners().all(|(v, w)| says(v) == says(w));
                pairs.push(((differs, !mood, !exact, !nodes.contains(&pair), name(a, pair.0) != name(b, pair.1), i, j), i, j));
            }
        }
        pairs.sort_unstable();
        let mut choices = vec![vec![]; old.len()];
        pairs.iter().for_each(|(_, i, j)| choices[*i].push(*j));
        // Each face stands for one, or a second mesh could hide on top of the first.
        let mut taken: Vec<Option<usize>> = vec![None; new.len()];
        let mut placed = vec![false; old.len()];
        for (_, i, j) in &pairs {
            if !placed[*i] && taken[*j].is_none() {
                (placed[*i], taken[*j]) = (true, Some(*i));
            }
        }
        for i in (0..old.len()).filter(|i| !placed[*i]) {
            make_room(i, &choices, &mut taken, &mut vec![false; new.len()]);
        }
        for (i, f) in old.iter().enumerate() {
            // Some programs merge two faces that are the same.
            let Some(j) = taken.iter().position(|t| *t == Some(i)).or_else(|| choices[i].first().copied()) else { continue };
            let c = &new[j];
            found += 1;
            fresh[c.face] = false;
            nodes.insert((a.faces[f.face].node, b.faces[c.face].node));
            let differs = &same[&(f.material, c.material)];
            if !differs.is_empty() {
                let name = f.material.and_then(|m| a.model.doc["materials"][m]["name"].as_str()).unwrap_or("unnamed");
                other.insert(format!("the material `{name}` has another {}", differs.join(" and another ")));
            }
        }
    }
    Ok(Faces { found: [found, all], fresh: fresh.into_iter().filter(|f| *f).count(), other, nodes })
}

/// A thousand faces on top of each other in both files. Every pair is kept, so the memory grows with it.
const PAIRS_AT_ONE_PLACE: usize = 1_000_000;

/// Which optional things a vertex says about its surface.
fn says(v: &Vertex) -> (usize, bool, bool) {
    (v.uvs.len(), v.normal.is_some(), v.colour.is_some())
}

/// Finds a face for `i`, if others can take another one that suits them.
fn make_room(i: usize, choices: &[Vec<usize>], taken: &mut [Option<usize>], seen: &mut [bool]) -> bool {
    for &j in &choices[i] {
        if !std::mem::replace(&mut seen[j], true) && taken[j].is_none_or(|k| make_room(k, choices, taken, seen)) {
            taken[j] = Some(i);
            return true;
        }
    }
    false
}

/// The face shapes of both files at rest and in each clip that both have, with the moments to compare.
fn moods(a: &Shape, b: &Shape) -> Result<Vec<(Mimic, Mimic, Vec<f64>)>> {
    let mut out = vec![(Mimic::new(a, None)?, Mimic::new(b, None)?, vec![0.])];
    for clip in list(&a.model.doc, "animations") {
        let Some(other) = list(&b.model.doc, "animations").iter().find(|c| c["name"] == clip["name"]) else { continue };
        let (x, y) = (Mimic::new(a, Some(clip))?, Mimic::new(b, Some(other))?);
        let mut times: Vec<_> = x.times().chain(y.times()).collect();
        times.sort_by(f64::total_cmp);
        times.dedup();
        times.extend(times.windows(2).map(|w| w[0] + (w[1] - w[0]) / 4.).collect::<Vec<_>>());
        out.push((x, y, times));
    }
    Ok(out)
}

/// Of a face shape, from 0 to 1.
const WEIGHT: f64 = 2e-3;

/// The weights of all face shapes at a moment of a clip, or without one.
struct Mimic {
    /// The names and the usual weights of each mesh.
    nodes: BTreeMap<usize, (Vec<String>, Vec<f64>)>,
    tracks: Vec<(usize, Vec<f64>, Vec<f64>, String)>,
}

impl Mimic {
    fn new(shape: &Shape, clip: Option<&Value>) -> Result<Self> {
        let model = shape.model;
        let mut out = Self { nodes: BTreeMap::new(), tracks: vec![] };
        for &i in &shape.tree.order {
            let node = &model.doc["nodes"][i];
            let Some(mesh) = index(&node["mesh"]).and_then(|m| list(&model.doc, "meshes").get(m)) else { continue };
            let names = shape_names(mesh);
            let usual = if node["weights"].is_null() { list(mesh, "weights") } else { list(node, "weights") };
            let usual = (0..names.len()).map(|k| usual.get(k).and_then(Value::as_f64).unwrap_or(0.)).collect();
            out.nodes.insert(i, (names, usual));
        }
        for channel in clip.into_iter().flat_map(|c| list(c, "channels")).filter(|c| c["target"]["path"] == "weights") {
            let sampler = index(&channel["sampler"]).and_then(|s| list(clip?, "samplers").get(s)).ok_or("an animation channel has no sampler")?;
            let Some((node, count)) = index(&channel["target"]["node"]).and_then(|n| Some((n, out.nodes.get(&n)?.0.len()))) else { continue };
            let read = |key: &str| Ok::<_, String>(model.array(&sampler[key])?.to_floats().into_iter().map(f64::from).collect::<Vec<_>>());
            let (times, values, by) = (read("input")?, read("output")?, sampler["interpolation"].as_str().unwrap_or("LINEAR").to_owned());
            if times.is_empty() || values.len() != times.len() * count * if by == "CUBICSPLINE" { 3 } else { 1 } {
                return Err("an animation sampler has mismatched keys and values".into());
            }
            out.tracks.push((node, times, values, by));
        }
        Ok(out)
    }

    fn times(&self) -> impl Iterator<Item = f64> {
        self.tracks.iter().flat_map(|t| t.1.iter().copied())
    }

    /// The weights of each mesh by their names.
    fn at(&self, t: f64) -> BTreeMap<usize, BTreeMap<&str, f64>> {
        let mut out: BTreeMap<usize, BTreeMap<&str, f64>> = BTreeMap::new();
        for (node, (names, usual)) in &self.nodes {
            let track = self.tracks.iter().find(|t| t.0 == *node);
            for (k, name) in names.iter().enumerate() {
                let value = track.map_or(usual[k], |(_, times, values, by)| {
                    let (n, cubic) = (names.len(), by == "CUBICSPLINE");
                    // Of the three rows of a cubic key, the middle one is the value.
                    let row = |key: usize, part: usize| values[if cubic { (key * 3 + part) * n + k } else { key * n + k }];
                    let next = times.partition_point(|x| *x <= t);
                    if next == 0 || next == times.len() || by == "STEP" {
                        return row(next.saturating_sub(1), 1);
                    }
                    let span = times[next] - times[next - 1];
                    let u = (t - times[next - 1]) / span;
                    let (a, b) = (row(next - 1, 1), row(next, 1));
                    if !cubic {
                        return a + (b - a) * u;
                    }
                    let (u2, u3) = (u * u, u * u * u);
                    (2. * u3 - 3. * u2 + 1.) * a + (u3 - 2. * u2 + u) * span * row(next - 1, 2) + (3. * u2 - 2. * u3) * b + (u3 - u2) * span * row(next, 0)
                });
                out.entry(*node).or_default().insert(name, value);
            }
        }
        out
    }

    /// The largest difference at a moment, for the meshes that belong together.
    fn apart(&self, other: &Self, nodes: &BTreeSet<(usize, usize)>, t: f64) -> f64 {
        let (a, b, none) = (self.at(t), other.at(t), BTreeMap::new());
        let two = |a: &BTreeMap<&str, f64>, b: &BTreeMap<&str, f64>| {
            a.keys().chain(b.keys()).map(|k| (a.get(k).unwrap_or(&0.) - b.get(k).unwrap_or(&0.)).abs()).fold(0., f64::max)
        };
        nodes.iter().map(|(i, j)| two(a.get(i).unwrap_or(&none), b.get(j).unwrap_or(&none))).fold(0., f64::max)
    }
}

/// Compares a repaired file with its source. Only the module of the request may be another one, and it has to pass its checks now.
pub fn review(source: &Source, repaired: &Source, options: &Options, request: &RepairRequest, changes: &[Change]) -> Result<Report> {
    let (old, new) = (inspect(source, options)?, inspect(repaired, &by_names(source, options)?)?);
    let mut out =
        Report { module: request.module.clone(), source_sha256: source.sha256.clone(), repaired_sha256: repaired.sha256.clone(), ..Report::default() };
    let mut problems = vec![];
    let checks = |plan: &Plan| plan.manifest.module(&request.module).map(|m| m.checks.clone()).unwrap_or_default();
    (out.before, out.after) = (checks(&old), checks(&new));
    // What the repair was for.
    let still: Vec<_> = out.after.iter().filter(|c| !c.passed).map(|c| c.detail.as_str()).collect();
    match new.manifest.module(&request.module) {
        None => problems.push(format!("{} is gone", request.module)),
        Some(_) if !still.is_empty() => problems.push(format!("{} still fails: {}", request.module, still.join("; "))),
        Some(_) => {}
    }
    for stop in new.stops.iter().filter(|s| !old.stops.contains(s)) {
        problems.push(stop.message.clone());
    }
    for m in old.manifest.modules.iter().filter(|m| m.id != request.module) {
        match new.manifest.module(&m.id) {
            None => problems.push(format!("{} is gone", m.id)),
            Some(n) if (n.status, &n.offers) != (m.status, &m.offers) => {
                problems.push(format!(
                    "{} offers {} now, and offered {} before",
                    m.id,
                    n.offers.join(", "),
                    if m.offers.is_empty() { "nothing".into() } else { m.offers.join(", ") }
                ));
            }
            Some(_) => {}
        }
    }
    problems.extend(new.manifest.modules.iter().filter(|m| m.is_on() && old.manifest.module(&m.id).is_none()).map(|m| format!("{} is new", m.id)));

    // The names of the module's own joints, in either file. A repair by hand may add some.
    let own: BTreeSet<String> = [&old, &new]
        .iter()
        .filter_map(|p| p.manifest.module(&request.module))
        .flat_map(|m| m.joints.iter().map(|j| j.node.name.clone()).chain(m.others.iter().map(|n| n.name.clone())))
        .collect();
    let mut known = BTreeMap::new();
    let (a, b) = (Shape::new(&source.model, &mut known)?, Shape::new(&repaired.model, &mut known)?);
    let joints = |m: &Model| -> BTreeSet<String> {
        let of =
            |s: &Value| list(s, "joints").iter().filter_map(index).filter_map(|j| Some(m.doc["nodes"][j]["name"].as_str()?.to_owned())).collect::<Vec<_>>();
        list(&m.doc, "skins").iter().flat_map(of).collect()
    };
    let (joints_a, joints_b) = (joints(&source.model), joints(&repaired.model));
    // Some programs make a joint of every node that has joints below it, so a node that both files have is nothing new.
    for name in joints_a.iter().filter(|n| !b.by_name.contains_key(n.as_str()) && !own.contains(*n)) {
        problems.push(format!("the joint `{name}` is gone"));
    }
    for name in joints_b.iter().filter(|n| !a.by_name.contains_key(n.as_str()) && !own.contains(*n)) {
        problems.push(format!("the joint `{name}` is new"));
    }
    let both: BTreeSet<_> = joints_a.union(&joints_b).filter(|n| a.by_name.contains_key(n.as_str()) && b.by_name.contains_key(n.as_str())).collect();
    let moved: BTreeMap<_, _> = changes.iter().map(|Change::Attach { joint, parent }| (joint.as_str(), parent.as_str())).collect();
    for name in &both {
        let among = |p: &&str| both.iter().any(|n| n == p);
        let (is, wanted) = match moved.get(name.as_str()) {
            Some(parent) => (b.parent(name), Some(*parent)),
            None => (b.parent(name).filter(among), a.parent(name).filter(among)),
        };
        if is != wanted && !(moved.is_empty() && own.contains(*name)) {
            problems.push(format!("`{name}` hangs on {} and not on {}", is.unwrap_or("nothing"), wanted.unwrap_or("nothing")));
        }
    }
    let (rest_a, rest_b) = (a.rest(), b.rest());
    let shared: Vec<_> = both.iter().map(|n| (*n, a.by_name[n.as_str()], b.by_name[n.as_str()])).collect();
    // The axes of a joint count too, or every pose of it would turn it another way.
    let apart = |x: &DMat4, y: &DMat4| (0..4).map(|c| (x.col(c) - y.col(c)).truncate().length()).fold(0., f64::max);
    for (name, i, j) in &shared {
        let off = apart(&rest_a[*i], &rest_b[*j]);
        out.joint_m = out.joint_m.max(off);
        if off > request.tolerances.rest_vertex_m * 2. && !(moved.is_empty() && own.contains(*name)) {
            problems.push(format!("the joint `{name}` moved or turned at rest, by {off:.4}"));
        }
    }

    let Tolerances { rest_vertex_m, animated_vertex_m } = request.tolerances;
    let (grid_a, grid_b) = (Grid::new(&a, rest_vertex_m), Grid::new(&b, rest_vertex_m));
    let (found, back) = (matches(&a, &grid_b, rest_vertex_m), matches(&b, &grid_a, rest_vertex_m));
    let mine = |v: &Vertex| v.follows.iter().filter(|f| own.contains(&f.name)).map(|f| f.weight).sum::<f64>() > 0.5;
    out.vertices = [found.iter().flatten().count(), found.len()];
    // A repair by hand may model the part again. A change of the hierarchy moves nothing.
    let lost = a.vertices.iter().zip(&found).filter(|(v, f)| f.is_none() && !(moved.is_empty() && mine(v))).count();
    if lost > 0 {
        problems.push(format!("{lost} of {} vertices are not where they were, or follow other joints or face shapes", found.len()));
    }
    let known: BTreeSet<_> = found.iter().flatten().copied().collect();
    let extra = back.iter().enumerate().filter(|(i, f)| f.is_none() && !known.contains(i) && !(moved.is_empty() && mine(&b.vertices[*i]))).count();
    if extra > 0 {
        problems.push(format!("{extra} vertices are new"));
    }
    let pairs: Vec<_> = a.vertices.iter().zip(&found).filter_map(|(v, f)| Some((v, &b.vertices[(*f)?]))).collect();
    // Vertices at one place count as one, because programs split them in different ways.
    let first: Vec<_> = a.vertices.iter().map(|v| grid_a.around(v, a.at(v, &rest_a), 1e-6).map(|(i, _)| i).min()).collect();
    let place: Vec<_> = back.iter().map(|i| first[(*i)?]).collect();
    let faces = compare_faces(&a, &b, [&first, &place], |v| moved.is_empty() && mine(v))?;
    out.faces = faces.found;
    let [there, all] = faces.found;
    if there < all {
        problems.push(format!("{} of {} faces are gone, or have other normals, texture coordinates or colours", all - there, all));
    }
    if faces.fresh > 0 {
        problems.push(format!("{} faces are new", faces.fresh));
    }
    problems.extend(faces.other);
    out.rest_vertex_m = pairs.iter().map(|(v, w)| a.at(v, &rest_a).distance(b.at(w, &rest_b))).fold(0., f64::max);

    let name = |clip: &Value| clip["name"].as_str().unwrap_or("unnamed").to_owned();
    let (clips_a, clips_b) = (list(&source.model.doc, "animations"), list(&repaired.model.doc, "animations"));
    for clip in clips_a {
        let Some(other) = clips_b.iter().find(|c| name(c) == name(clip)) else {
            problems.push(format!("the clip `{}` is gone", name(clip)));
            continue;
        };
        out.clips += 1;
        let (x, y) = (Clip::new(&source.model, clip)?, Clip::new(&repaired.model, other)?);
        let last = |c: &Clip| c.times().last().copied().unwrap_or(0.);
        if (last(&x) - last(&y)).abs() > 1e-3 {
            problems.push(format!("the clip `{}` takes {:.3} s and not {:.3} s", name(clip), last(&y), last(&x)));
        }
        let (face_a, face_b) = (Mimic::new(&a, Some(clip))?, Mimic::new(&b, Some(other))?);
        // Every key of both files, and the moments between them.
        let mut times: Vec<_> = x.times().into_iter().chain(y.times()).chain(face_a.times()).chain(face_b.times()).collect();
        times.sort_by(f64::total_cmp);
        times.dedup();
        // Two curves can cross in the middle, so there is more than one of these.
        let between = [x.between(&times), y.between(&times)].concat();
        times.extend(between);
        let ending = |m: &Mimic| m.times().fold(0., f64::max);
        if (ending(&face_a) - ending(&face_b)).abs() > 1e-3 || most_of(&times, |t| face_a.apart(&face_b, &faces.nodes, *t)) > WEIGHT {
            problems.push(format!("the clip `{}` moves the face in another way", name(clip)));
        }
        // The repaired part follows the body now, so only everything else has to move as before.
        let rest: Vec<_> = pairs.iter().filter(|(v, _)| !v.follows.iter().any(|f| own.contains(&f.name))).collect();
        let off = |t: &f64| {
            let (wa, wb) = (a.tree.worlds(x.locals(*t)), b.tree.worlds(y.locals(*t)));
            rest.iter().map(|(v, w)| a.at(v, &wa).distance(b.at(w, &wb))).fold(0., f64::max)
        };
        out.animated_vertex_m = out.animated_vertex_m.max(most_of(&times, off));
    }
    problems.extend(clips_b.iter().filter(|c| !clips_a.iter().any(|a| name(a) == name(c))).map(|c| format!("the clip `{}` is new", name(c))));
    if out.animated_vertex_m > animated_vertex_m {
        problems.push(format!("a vertex outside of the module is {:.2} mm away in a clip", out.animated_vertex_m * 1e3));
    }
    if Mimic::new(&a, None)?.apart(&Mimic::new(&b, None)?, &faces.nodes, 0.) > WEIGHT {
        problems.push("the face shapes start with other weights".into());
    }
    problems.extend(looks(&a, &b));
    (out.passed, out.problems) = (problems.is_empty(), problems);
    Ok(out)
}

/// The names of face shapes and materials, and the tag. What a material says is compared with the faces that use it.
fn looks(shape_a: &Shape, shape_b: &Shape) -> Vec<String> {
    let (a, b) = (shape_a.model, shape_b.model);
    let mut out = vec![];
    if shape_a.shapes() != shape_b.shapes() {
        out.push("the face shapes have other names, or some are gone".into());
    }
    let used =
        |s: &Shape| -> BTreeSet<String> { s.faces.iter().filter_map(|f| Some(s.model.doc["materials"][f.material?]["name"].as_str()?.to_owned())).collect() };
    out.extend(used(shape_a).difference(&used(shape_b)).map(|name| format!("the material `{name}` is gone")));
    let tag = |m: &Model| {
        let own = |v: &Value| v["extras"].get("il_teatrino").cloned();
        own(&m.doc["scenes"][0]).or_else(|| list(&m.doc, "nodes").iter().find_map(own))
    };
    if tag(a).is_some() && tag(a).zip(tag(b)).is_none_or(|(x, y)| !close(&x, &y)) {
        out.push("the il_teatrino tag is gone or another one".into());
    }
    out
}

/// The same JSON. Programs write numbers with other digits.
fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => (x.as_f64().unwrap_or(0.) - y.as_f64().unwrap_or(1.)).abs() < 1e-5,
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| close(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| close(v, w))),
        _ => a == b,
    }
}
