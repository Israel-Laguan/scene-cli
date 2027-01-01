//! Read a rig for [`il_teatrino_model::modules`], and make a character of it whose tag says what was found. The source is never changed.
use crate::Result;
use crate::array::Array;
use crate::canonicalize::{self, bind, detect, normalize};
use crate::document::{Model, index, list, list_mut};
use crate::files::{Export, beside};
use crate::scene::{Clip, Tree, local};
use glam::{DMat3, DMat4, DQuat, DVec3, DVec4};
use il_teatrino_model::modules::{Evidence, Options, Plan, Rest, Stop, Tolerances, plan, plan_id};
use il_teatrino_model::rig::RigProfile;
use il_teatrino_model::tag::{CANONICAL_SKELETON_V1, actor_tag, tag_value};
use ragatta_core::CanonicalBone as Bone;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

pub(crate) fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// A model with the checksum of everything that it is read from.
pub struct Source {
    pub model: Model,
    pub sha256: String,
}

impl Source {
    pub fn read(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let read = beside(path.parent().unwrap_or(Path::new("")));
        // Every file that the reader asks for counts, by its name and its bytes.
        let used = std::cell::RefCell::new(BTreeMap::new());
        let resolve = |name: &str| {
            let data = read(name)?;
            used.borrow_mut().insert(name.to_owned(), hex(&data));
            Ok(data)
        };
        let mut model = Model::parse(&bytes, &resolve)?;
        canonicalize::select_scene(&mut model)?;
        let used = used.into_inner();
        let sha256 = if used.is_empty() { hex(&bytes) } else { hex(json!([hex(&bytes), used]).to_string().as_bytes()) };
        Ok(Self { model, sha256 })
    }
}

/// The v1 tag of a humanoid, from the scene or a node.
fn humanoid(doc: &Value) -> Option<Value> {
    let raw = |v: &Value| v["extras"].get("il_teatrino").map(|_| v["extras"].to_string());
    let nodes: Vec<_> = list(doc, "nodes").iter().filter_map(raw).collect();
    let scene = raw(&doc["scenes"][0]);
    let (_, _, tag) = actor_tag(scene.as_deref(), nodes.iter().map(String::as_str))?;
    (tag["kind"] == "canonical_humanoid").then_some(tag)
}

fn named(doc: &Value, tree: &Tree, name: &str) -> Option<usize> {
    tree.order.iter().copied().find(|i| doc["nodes"][*i]["name"] == name)
}

fn overrides(options: &Options) -> (Vec<(Bone, String)>, Vec<Stop>) {
    let (mut out, mut stops) = (vec![], vec![]);
    for (control, node) in &options.body {
        match Bone::from_str_any(control) {
            Some(bone) => out.push((bone, node.clone())),
            None => stops.push(Stop {
                code: "unknown".into(),
                message: format!("there is no control `{control}`"),
                fix: "Use a name such as `chest` or `upper_arm.L`.".into(),
            }),
        }
    }
    (out, stops)
}

/// What the pure part needs to know, and the way from the file to metres, Y up and facing +Z.
pub(crate) fn look(source: &Source, options: &Options) -> Result<(Evidence, DMat4)> {
    let doc = &source.model.doc;
    let tree = Tree::new(doc)?;
    let count = list(doc, "nodes").len();
    let mut seen = Evidence { source_sha256: source.sha256.clone(), weights: vec![0.; count], skins: vec![vec![]; count], ..Evidence::default() };
    let mut locals: Vec<_> = list(doc, "nodes").iter().map(local).collect();
    let mut space = DMat4::IDENTITY;
    if let Some(tag) = humanoid(doc) {
        seen.convention = "the il_teatrino tag".into();
        seen.body = Bone::CORE_BONES.iter().filter_map(|b| Some((*b, named(doc, &tree, b.crosswalk_name())?))).collect();
        let rig = RigProfile::from_tag(&tag).unwrap_or_default();
        let fingers = rig.fingers.iter().filter_map(|(key, joints)| Some((key.split_once('.')?, joints)));
        for ((digit, side), joints) in fingers {
            for (part, joint) in detect::SEGMENTS.iter().zip(joints) {
                if let (Some(bone), Some(i)) = (Bone::from_str_any(&format!("{digit}_{part}.{side}")), named(doc, &tree, joint)) {
                    seen.body.insert(bone, i);
                }
            }
        }
        for (bone, joint) in [Bone::LeftEye, Bone::RightEye].into_iter().zip(rig.eyes.iter().flatten()) {
            seen.body.extend(named(doc, &tree, joint).map(|i| (bone, i)));
        }
    } else {
        let (chosen, _) = overrides(options);
        match detect::find(doc, &tree, &chosen) {
            Err(e) => {
                seen.convention = "no names that are known".into();
                seen.body_problems.push(e);
            }
            Ok(found) => {
                let convention = if found.bones.is_empty() { "no names that are known" } else { found.convention };
                (seen.convention, seen.body, seen.body_problems) = (convention.into(), found.bones, found.problems);
                // Whatever else a conversion would refuse.
                if seen.body_problems.is_empty() && Bone::CORE_BONES.iter().all(|b| seen.body.contains_key(b)) {
                    let convert = |rig| {
                        let posed = bind::pose(&source.model, &tree, &rig)?;
                        posed.iter().for_each(|(i, place)| locals[*i] = *place);
                        Ok((posed.len(), normalize::measure(&tree.worlds(locals.clone()), &rig)?.world))
                    };
                    match detect::detect(doc, &tree, &chosen).and_then(convert) {
                        Ok(found) => (seen.posed, space) = found,
                        Err(e) => seen.body_problems.push(e),
                    }
                }
            }
        }
    }
    let rest = tree.worlds(locals.clone());
    for i in 0..count {
        let world = space * rest[i];
        let (_, r, t) = locals[i].to_scale_rotation_translation();
        let turn = DMat3::from_mat4(world);
        let into = DMat3::from_cols(turn.x_axis.normalize_or_zero(), turn.y_axis.normalize_or_zero(), turn.z_axis.normalize_or_zero()).transpose();
        seen.rest.push(Rest {
            at: world.w_axis.truncate().to_array(),
            translation: t.as_vec3().to_array(),
            rotation: r.as_quat().to_array(),
            into: into.to_cols_array_2d(),
        });
    }

    let mut used = vec![false; list(doc, "skins").len()];
    for &i in &tree.order {
        let node = &doc["nodes"][i];
        let (Some(mesh), Some(skin)) = (index(&node["mesh"]), index(&node["skin"])) else { continue };
        let Some(joints) = list(doc, "skins").get(skin).map(|s| list(s, "joints").iter().map(|j| index(j).filter(|j| *j < count)).collect::<Vec<_>>()) else {
            seen.broken.push(format!("node {i} uses skin {skin}, which is not there"));
            continue;
        };
        used[skin] = true;
        for primitive in list(&doc["meshes"][mesh], "primitives") {
            for set in 0.. {
                let a = &primitive["attributes"];
                let (Some(j), Some(w)) = (a.get(format!("JOINTS_{set}")), a.get(format!("WEIGHTS_{set}"))) else { break };
                let (j, w) = (source.model.array(j)?, source.model.array(w)?);
                if j.width != 4 || w.width != 4 {
                    seen.broken.push(format!("node {i} has joints or weights that are not in fours"));
                    break;
                }
                for v in 0..j.len().min(w.len()) {
                    for c in 0..4 {
                        let (joint, weight) = (j.get(v, c) as usize, w.get(v, c));
                        if weight > 0. {
                            match joints.get(joint) {
                                Some(Some(node)) => seen.weights[*node] += weight,
                                _ => {
                                    let fault = format!("skin {skin} has weights for joint {joint}, which is not there");
                                    if !seen.broken.contains(&fault) {
                                        seen.broken.push(fault);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    for (n, skin) in list(doc, "skins").iter().enumerate().filter(|(n, _)| used[*n]) {
        let joints: Vec<_> = list(skin, "joints").iter().filter_map(index).filter(|j| *j < count).collect();
        for &j in &joints {
            seen.skins[j].push(n);
            if !tree.order.contains(&j) {
                seen.broken.push(format!("skin {n} has a joint outside of the scene, node {j}"));
            }
        }
        if skin["inverseBindMatrices"].is_null() {
            continue;
        }
        let binds = source.model.array(&skin["inverseBindMatrices"])?;
        if binds.width != 16 {
            seen.broken.push(format!("skin {n} has bind matrices of {} numbers instead of 16", binds.width));
            continue;
        }
        if binds.len() < joints.len() {
            seen.broken.push(format!("skin {n} has {} bind matrices for {} joints", binds.len(), joints.len()));
        }
        let flat = |k: usize| {
            let m = DMat4::from_cols_array(&std::array::from_fn(|c| binds.get(k, c)));
            !m.is_finite() || m.determinant().abs() < 1e-15
        };
        let bad: Vec<_> =
            (0..binds.len().min(joints.len())).filter(|k| flat(*k)).map(|k| doc["nodes"][joints[k]]["name"].as_str().unwrap_or("a joint").to_owned()).collect();
        if !bad.is_empty() {
            seen.broken.push(format!("skin {n} has bind matrices that cannot be inverted, for {}", bad.join(", ")));
        }
    }
    // A control that was added has no weights itself. The joint that the skin follows is right below it, at the same place. A tail
    // can start there too, but then the joint above it moves skin.
    let place = |i: usize| (space * rest[i]).w_axis.truncate();
    for &i in seen.body.values().filter(|i| seen.weights[**i] == 0.) {
        let rides = |c: &usize| tree.parents[*c] == Some(i) && place(*c).distance(place(i)) < 1e-3 && !seen.body.values().any(|b| b == c);
        seen.native.extend(tree.order.iter().copied().filter(rides));
    }
    let points = positions(&source.model, &rest, None);
    let heights = points.values().flatten().map(|p| space.transform_point3(*p).y);
    seen.floor_top = heights.fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], y| [a.min(y), b.max(y)]);
    if !seen.floor_top[0].is_finite() {
        seen.floor_top = [0.; 2];
    }
    Ok((seen, space))
}

/// Looks at a file and says what could be made of it. Writes nothing.
pub fn inspect(source: &Source, options: &Options) -> Result<Plan> {
    let id = plan_id(&source.sha256, options, hex);
    let mut found = plan(&source.model.doc, &look(source, options)?.0, options, id)?;
    let (_, stops) = overrides(options);
    found.ready &= stops.is_empty();
    found.stops.extend(stops);
    Ok(found)
}

/// How far the derived model is from the source, after it was read again.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub vertices: usize,
    /// The largest distance at rest, in metres.
    pub rest_vertex_m: f64,
    /// The largest distance in any clip, at the keys and between them.
    pub animated_vertex_m: f64,
    pub clips: usize,
    /// What is not the same any more. Empty if all of it is.
    pub differs: Vec<String>,
}

impl Comparison {
    pub fn check(&self, most: Tolerances) -> Result<()> {
        let mut wrong = self.differs.clone();
        if self.rest_vertex_m > most.rest_vertex_m {
            wrong.push(format!("a vertex is {:.2} mm away at rest", self.rest_vertex_m * 1e3));
        }
        if self.animated_vertex_m > most.animated_vertex_m {
            wrong.push(format!("a vertex is {:.2} mm away in a clip", self.animated_vertex_m * 1e3));
        }
        if wrong.is_empty() { Ok(()) } else { Err(wrong.join("; ")) }
    }
}

/// Where the vertices of each node's mesh are, with the nodes at `worlds`. With `shape`, only of the meshes that have this shape,
/// which is on fully.
fn positions(model: &Model, worlds: &[DMat4], shape: Option<usize>) -> BTreeMap<usize, Vec<DVec3>> {
    let doc = &model.doc;
    let mut out = BTreeMap::new();
    let Ok(tree) = Tree::new(doc) else { return out };
    for &i in &tree.order {
        let node = &doc["nodes"][i];
        let Some(mesh) = index(&node["mesh"]) else { continue };
        let skin = index(&node["skin"]).and_then(|s| list(doc, "skins").get(s));
        let bones: Vec<DMat4> = skin.map_or(vec![], |skin| {
            let binds = Some(&skin["inverseBindMatrices"]).filter(|b| !b.is_null()).and_then(|b| wide(model, b, 16));
            let bind = |k: usize| binds.filter(|b| k < b.len()).map_or(DMat4::IDENTITY, |b| DMat4::from_cols_array(&std::array::from_fn(|c| b.get(k, c))));
            list(skin, "joints").iter().filter_map(index).enumerate().map(|(k, j)| worlds.get(j).copied().unwrap_or_default() * bind(k)).collect()
        });
        let mut all = vec![];
        for primitive in list(&doc["meshes"][mesh], "primitives") {
            let a = &primitive["attributes"];
            let Some(p) = wide(model, &a["POSITION"], 3) else { continue };
            let moved = match shape {
                None => None,
                Some(s) => match list(primitive, "targets").get(s).and_then(|t| wide(model, &t["POSITION"], 3)).filter(|d| d.len() == p.len()) {
                    None => continue,
                    moved => moved,
                },
            };
            let sets: Vec<_> =
                (0..).map_while(|n| Some((wide(model, a.get(format!("JOINTS_{n}"))?, 4)?, wide(model, a.get(format!("WEIGHTS_{n}"))?, 4)?))).collect();
            for v in 0..p.len() {
                let by = moved.map_or(DVec3::ZERO, |d| DVec3::new(d.get(v, 0), d.get(v, 1), d.get(v, 2)));
                let point = (DVec3::new(p.get(v, 0), p.get(v, 1), p.get(v, 2)) + by).extend(1.);
                let mut at = DVec4::ZERO;
                for (j, w) in sets.iter().filter(|_| !bones.is_empty()) {
                    for c in 0..4 {
                        let weight = w.get(v, c);
                        if weight != 0.
                            && let Some(bone) = bones.get(j.get(v, c) as usize)
                        {
                            at += *bone * point * weight;
                        }
                    }
                }
                all.push(if bones.is_empty() || sets.is_empty() { worlds[i] * point } else { at / at.w.max(1e-9) }.truncate());
            }
        }
        out.insert(i, all);
    }
    out
}

/// An accessor with this many numbers for each element.
pub(crate) fn wide<'a>(model: &'a Model, accessor: &Value, width: usize) -> Option<&'a Array> {
    model.array(accessor).ok().filter(|a| a.width == width)
}

/// The weights of the face shapes: those that a mesh or a node starts with, and those that clips play.
fn shape_weights(model: &Model) -> Result<Vec<(Value, Vec<f32>)>> {
    let mut out = vec![];
    for (kind, key) in [("meshes", "mesh"), ("nodes", "node")] {
        for (i, v) in list(&model.doc, kind).iter().enumerate().filter(|(_, v)| !v["weights"].is_null()) {
            out.push((json!({(key): i}), list(v, "weights").iter().map(|w| w.as_f64().unwrap_or(f64::NAN) as f32).collect()));
        }
    }
    for (i, clip) in list(&model.doc, "animations").iter().enumerate() {
        for channel in list(clip, "channels").iter().filter(|c| c["target"]["path"] == "weights") {
            let sampler = index(&channel["sampler"]).and_then(|s| list(clip, "samplers").get(s)).ok_or("an animation channel has no sampler")?;
            for part in ["input", "output"] {
                let about = json!({"clip": i, "node": channel["target"]["node"], "part": part, "by": sampler["interpolation"].as_str().unwrap_or("LINEAR")});
                out.push((about, model.array(&sampler[part])?.to_floats()));
            }
        }
    }
    Ok(out)
}

/// Compares what two models show. `space` takes the source to the metres and axes of the other one, and with the rotations of `before`, its
/// controls stand like the source at rest. `posed` has the joints of the source that were put into the bind pose on purpose. At rest they are
/// compared there, and in clips as the file has them.
pub fn compare(source: &Model, derived: &Model, space: DMat4, before: &[(Bone, DQuat)], posed: &[(usize, DMat4)]) -> Result<Comparison> {
    let (old, new) = (Tree::new(&source.doc)?, Tree::new(&derived.doc)?);
    let mut out = Comparison::default();
    let apart = |a: &BTreeMap<usize, Vec<DVec3>>, b: &BTreeMap<usize, Vec<DVec3>>| {
        if a.len() != b.len() || a.iter().any(|(i, p)| b.get(i).is_none_or(|q| q.len() != p.len())) {
            return f64::INFINITY;
        }
        let far = |(a, b): (&DVec3, &DVec3)| Some(space.transform_point3(*a).distance(*b)).filter(|d| d.is_finite()).unwrap_or(f64::INFINITY);
        a.iter().flat_map(|(i, p)| p.iter().zip(&b[i])).map(far).fold(0., f64::max)
    };
    let mut still: Vec<_> = list(&source.doc, "nodes").iter().map(local).collect();
    posed.iter().for_each(|(i, place)| still[*i] = *place);
    let still = old.worlds(still);
    let mut locals: Vec<_> = list(&derived.doc, "nodes").iter().map(local).collect();
    for (bone, turn) in before {
        let i = named(&derived.doc, &new, bone.crosswalk_name()).ok_or_else(|| format!("{} is not in the export", bone.crosswalk_name()))?;
        locals[i] *= DMat4::from_quat(*turn);
    }
    let again = new.worlds(locals);
    let rest = positions(source, &still, None);
    out.vertices = rest.values().map(Vec::len).sum();
    out.rest_vertex_m = apart(&rest, &positions(derived, &again, None));
    // Each face shape on its own, too.
    let shapes = |m: &Model| list(&m.doc, "meshes").iter().flat_map(|m| list(m, "primitives")).map(|p| list(p, "targets").len()).max().unwrap_or(0);
    let shown = |s: usize| apart(&positions(source, &still, Some(s)), &positions(derived, &again, Some(s)));
    out.rest_vertex_m = out.rest_vertex_m.max(most_of(&(0..shapes(source).max(shapes(derived))).collect::<Vec<_>>(), |s| shown(*s)));
    let clips = list(&source.doc, "animations");
    for (i, clip) in clips.iter().enumerate() {
        let name = clip["name"].as_str().unwrap_or("unnamed");
        let Some(other) = list(&derived.doc, "animations").get(i).filter(|o| o["name"] == clip["name"]) else {
            out.differs.push(format!("clip {name} is gone"));
            continue;
        };
        let (a, b) = (Clip::new(source, clip)?, Clip::new(derived, other)?);
        let times = a.times();
        let between: Vec<_> = times.windows(2).map(|w| (w[0] + w[1]) / 2.).collect();
        let all: Vec<_> = times.into_iter().chain(between).collect();
        let shown = |t: &f64| apart(&positions(source, &old.worlds(a.locals(*t)), None), &positions(derived, &new.worlds(b.locals(*t)), None));
        out.animated_vertex_m = out.animated_vertex_m.max(most_of(&all, shown));
        out.clips += 1;
    }
    let names = |m: &Model| list(&m.doc, "meshes").iter().map(|m| m["extras"]["targetNames"].clone()).collect::<Vec<_>>();
    let surfaces = |m: &Model| {
        let of = |mesh: &Value| list(mesh, "primitives").iter().map(|p| p["material"].clone()).collect::<Vec<_>>();
        (list(&m.doc, "materials").to_vec(), list(&m.doc, "meshes").iter().map(of).collect::<Vec<_>>())
    };
    let pictures = |m: &Model| m.images.iter().map(|i| hex(&i.bytes)).collect::<Vec<_>>();
    let weights = |m: &Model| -> Vec<(Vec<f32>, Vec<f32>)> {
        let of = |p: &Value| Some((m.array(&p["attributes"]["JOINTS_0"]).ok()?.to_floats(), m.array(&p["attributes"]["WEIGHTS_0"]).ok()?.to_floats()));
        list(&m.doc, "meshes").iter().flat_map(|mesh| list(mesh, "primitives")).filter_map(of).collect()
    };
    let near = |a: &[f32], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3);
    let (w, v) = (weights(source), weights(derived));
    let (faces, played) = (shape_weights(source)?, shape_weights(derived)?);
    for (what, same) in [
        ("the names of the face shapes", names(source) == names(derived)),
        ("the weights of the face shapes", faces.len() == played.len() && faces.iter().zip(&played).all(|(a, b)| a.0 == b.0 && near(&a.1, &b.1))),
        ("the materials", surfaces(source) == surfaces(derived)),
        ("the pictures", pictures(source) == pictures(derived)),
        ("the skin weights", w.len() == v.len() && w.iter().zip(&v).all(|(a, b)| near(&a.0, &b.0) && near(&a.1, &b.1))),
    ] {
        if !same {
            out.differs.push(format!("{what} changed"));
        }
    }
    Ok(out)
}

/// The largest value for any of these, with all processors.
pub(crate) fn most_of<T: Sync>(all: &[T], value: impl Fn(&T) -> f64 + Sync) -> f64 {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let part = |all: &[T]| all.iter().map(&value).fold(0., f64::max);
    // A browser has no threads.
    if threads == 1 {
        return part(all);
    }
    std::thread::scope(|s| {
        let workers: Vec<_> = all.chunks(all.len().div_ceil(threads).max(1)).map(|c| s.spawn(|| part(c))).collect();
        workers.into_iter().map(|w| w.join().unwrap_or(f64::INFINITY)).fold(0., f64::max)
    })
}

/// Why nothing was made.
#[derive(Debug)]
pub enum Refused {
    /// The file, the options or this program are other ones than for the plan.
    Stale(String),
    Stopped(Box<Plan>),
    Failed(String),
}

impl From<String> for Refused {
    fn from(e: String) -> Self {
        Self::Failed(e)
    }
}

pub struct Derived {
    /// The GLB and the images beside it.
    pub export: Export,
    /// The plan for the file that was made, whose manifest is in it.
    pub plan: Plan,
    pub comparison: Comparison,
    /// The 17 controls were added, and the model is in metres now.
    pub converted: bool,
}

/// Makes the character of a plan, reads it again and compares it with the source.
pub fn derive(path: &Path, name: &str, options: &Options, expected: &str) -> std::result::Result<Derived, Refused> {
    derive_from(&Source::read(path)?, name, options, expected)
}

/// The same for a model that was read already.
pub fn derive_from(source: &Source, name: &str, options: &Options, expected: &str) -> std::result::Result<Derived, Refused> {
    let first = inspect(source, options)?;
    if first.plan_id != expected {
        return Err(Refused::Stale(format!("the plan is {} by now, because the file, the options or this program changed", first.plan_id)));
    }
    if !first.ready {
        return Err(Refused::Stopped(Box::new(first)));
    }
    let mut made = Source { model: source.model.clone(), sha256: source.sha256.clone() };
    let mut options = numbered(&source.model.doc, options)?;
    let (_, space) = look(source, &options)?;
    let body = first.manifest.module("body").is_some_and(|b| b.checks.iter().all(|c| c.passed));
    let converted = humanoid(&source.model.doc).is_none() && body;
    let (mut before, mut posed) = (vec![], vec![]);
    if converted {
        let (chosen, _) = overrides(&options);
        let summary = canonicalize::canonicalize(&mut made.model, &chosen)?;
        (before, posed) = (summary.before, summary.posed);
        // The controls have their own names now.
        options.body.clear();
    }
    let mut plan = plan(&made.model.doc, &look(&made, &options)?.0, &options, first.plan_id.clone())?;
    if !plan.ready {
        return Err(Refused::Stopped(Box::new(plan)));
    }
    plan.options = first.options;
    write_tag(&mut made.model.doc, &plan);
    let (mut export, report) = made.model.export(name)?;
    let tag = &mut made.model.doc["scenes"][0]["extras"]["il_teatrino"];
    if tag["kind"] == "canonical_humanoid" && report.problems.iter().any(|p| p.code == "invalid_controls") {
        // The source calls itself a humanoid, but others count on controls that it does not have.
        tag["kind"] = json!("modular_character");
        tag.as_object_mut().map(|t| t.remove("skeleton"));
        // A node can say the same, and readers would take its word for it.
        for node in list_mut(&mut made.model.doc, "nodes") {
            let own = node["extras"].get("il_teatrino").and_then(|_| tag_value(&node["extras"].to_string()));
            if own.is_some_and(|t| t["kind"] == "canonical_humanoid") {
                node["extras"].as_object_mut().map(|e| e.remove("il_teatrino"));
            }
        }
        let (other, report) = made.model.export(name)?;
        if let Some(p) = report.problems.iter().find(|p| p.code == "invalid_controls") {
            return Err(Refused::Failed(format!("the export calls itself a humanoid: {}", p.message)));
        }
        export = other;
    }
    let find = |wanted: &str| export.files().iter().find(|(n, _)| n == wanted).map(|(_, b)| b.clone()).ok_or_else(|| format!("{wanted} is not in the export"));
    let again = Model::parse(&find(name)?, &find)?;
    let tag = &again.doc["scenes"][0]["extras"]["il_teatrino"];
    if ragatta_core::modules::Manifest::from_tag(tag)?.as_ref() != Some(&plan.manifest) {
        return Err(Refused::Failed("the tag of the export is not the one of the plan".into()));
    }
    let comparison = compare(&source.model, &again, if converted { space } else { DMat4::IDENTITY }, &before, &posed)?;
    comparison.check(Tolerances::default()).map_err(|e| Refused::Failed(format!("the export would not look like the source: {e}")))?;
    Ok(Derived { export, plan, comparison, converted })
}

/// The same options with a number for every node, because a conversion gives some names away.
fn numbered(doc: &Value, options: &Options) -> Result<Options> {
    let tree = Tree::new(doc)?;
    let number = |name: &mut String| {
        if !name.starts_with('#')
            && let Some(i) = named(doc, &tree, name)
        {
            *name = format!("#{i}");
        }
    };
    let mut out = options.clone();
    out.body.values_mut().for_each(number);
    out.modules.values_mut().filter_map(|m| m.joints.as_mut()).flatten().for_each(number);
    out.equipment.values_mut().filter_map(|e| e.joint.as_mut()).for_each(number);
    Ok(out)
}

/// The same options with a name for every number, because another program numbers the nodes in its own way. A name that several nodes
/// have stays a number.
pub fn by_names(source: &Source, options: &Options) -> Result<Options> {
    let doc = &source.model.doc;
    let tree = Tree::new(doc)?;
    let name = |node: &mut String| {
        let found = node.strip_prefix('#').and_then(|i| i.parse::<usize>().ok()).and_then(|i| doc["nodes"][i]["name"].as_str());
        if let Some(found) =
            found.filter(|n| !n.is_empty() && !n.starts_with('#') && tree.order.iter().filter(|i| doc["nodes"][**i]["name"] == **n).count() == 1)
        {
            *node = found.to_owned();
        }
    };
    let mut out = options.clone();
    out.body.values_mut().for_each(name);
    out.modules.values_mut().filter_map(|m| m.joints.as_mut()).flatten().for_each(name);
    out.equipment.values_mut().filter_map(|e| e.joint.as_mut()).for_each(name);
    Ok(out)
}

fn write_tag(doc: &mut Value, plan: &Plan) {
    let own = humanoid(doc);
    let scene = &mut doc["scenes"][0];
    if !scene["extras"].is_object() {
        scene["extras"] = json!({});
    }
    // Not a humanoid for older readers, because it lacks controls that they count on.
    let mut tag = own.unwrap_or_else(|| json!({"schema": 1, "kind": "modular_character", "units": "meters", "sockets": {}}));
    if tag["kind"] == "canonical_humanoid" {
        tag["skeleton"] = json!(CANONICAL_SKELETON_V1);
    }
    if !tag["sockets"].is_object() {
        tag["sockets"] = json!({});
    }
    for e in &plan.manifest.equipment {
        let known = tag["sockets"].get(&e.name).is_some();
        if e.enabled && !known {
            tag["sockets"][&e.name] = json!({"joint": e.joint.name, "offset_m": e.offset_m, "rot_deg": [0., 0., 0.], "offset_mode": "metric"});
        } else if !e.enabled && known {
            tag["sockets"].as_object_mut().map(|s| s.remove(&e.name));
        } else if let Some(own) = plan.options.equipment.get(&e.name).filter(|_| known) {
            // What somebody chose replaces what the file or the conversion has. Its turn and size stay.
            let socket = &mut tag["sockets"][&e.name];
            if own.joint.is_some() {
                socket["joint"] = json!(e.joint.name);
            }
            if own.offset_m.is_some() {
                (socket["offset_m"], socket["offset_mode"]) = (json!(e.offset_m), json!("metric"));
            }
        }
    }
    tag["modules"] = json!(plan.manifest);
    scene["extras"]["il_teatrino"] = tag;
}
