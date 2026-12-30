//! What to change for a repair request, and whether a repaired file is still the same model everywhere else (#29). Another program
//! numbers nodes and vertices in its own way, so everything is compared by its name and its place.
use crate::Result;
use crate::document::{Model, index, list};
use crate::modules::{Source, inspect, look};
use crate::scene::{Clip, Tree};
use glam::{DMat4, DVec3, DVec4};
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
    pub rest_vertex_m: f64,
    pub animated_vertex_m: f64,
    pub joint_m: f64,
    pub clips: usize,
    pub source_sha256: String,
    pub repaired_sha256: String,
}

struct Vertex {
    /// In the mesh, with what it follows: a joint and a matrix from the mesh to that joint.
    follows: Vec<(String, DMat4, f64)>,
    point: DVec4,
}

struct Shape<'a> {
    model: &'a Model,
    tree: Tree,
    by_name: HashMap<&'a str, usize>,
    vertices: Vec<Vertex>,
}

impl<'a> Shape<'a> {
    fn new(model: &'a Model) -> Result<Self> {
        let doc = &model.doc;
        let tree = Tree::new(doc)?;
        let by_name = tree.order.iter().filter_map(|i| Some((doc["nodes"][*i]["name"].as_str()?, *i))).collect();
        let mut vertices = vec![];
        for &i in &tree.order {
            let node = &doc["nodes"][i];
            let Some(mesh) = index(&node["mesh"]) else { continue };
            let skin = index(&node["skin"]).and_then(|s| list(doc, "skins").get(s));
            let name = |i: usize| doc["nodes"][i]["name"].as_str().unwrap_or_default().to_owned();
            let bones: Vec<(String, DMat4)> = match skin {
                None => vec![(name(i), DMat4::IDENTITY)],
                Some(skin) => {
                    let binds = Some(&skin["inverseBindMatrices"]).filter(|b| !b.is_null()).map(|b| model.array(b)).transpose()?;
                    let bind =
                        |k: usize| binds.filter(|b| k < b.len()).map_or(DMat4::IDENTITY, |b| DMat4::from_cols_array(&std::array::from_fn(|c| b.get(k, c))));
                    list(skin, "joints").iter().filter_map(index).enumerate().map(|(k, j)| (name(j), bind(k))).collect()
                }
            };
            for primitive in list(&doc["meshes"][mesh], "primitives") {
                let a = &primitive["attributes"];
                let p = model.array(&a["POSITION"])?;
                let sets: Vec<_> =
                    (0..).map_while(|n| Some((model.array(a.get(format!("JOINTS_{n}"))?).ok()?, model.array(a.get(format!("WEIGHTS_{n}"))?).ok()?))).collect();
                for v in 0..p.len() {
                    let mut follows: Vec<_> = if skin.is_none() { vec![(bones[0].0.clone(), bones[0].1, 1.)] } else { vec![] };
                    for (j, w) in sets.iter().filter(|_| skin.is_some()) {
                        for c in 0..4 {
                            if let Some((name, bind)) = bones.get(j.get(v, c) as usize).filter(|_| w.get(v, c) > 0.) {
                                follows.push((name.clone(), *bind, w.get(v, c)));
                            }
                        }
                    }
                    vertices.push(Vertex { follows, point: DVec4::new(p.get(v, 0), p.get(v, 1), p.get(v, 2), 1.) });
                }
            }
        }
        Ok(Self { model, tree, by_name, vertices })
    }

    fn at(&self, v: &Vertex, worlds: &[DMat4]) -> DVec3 {
        let sum: DVec4 = v.follows.iter().filter_map(|(name, bind, w)| Some(worlds[*self.by_name.get(name.as_str())?] * *bind * v.point * *w)).sum();
        (sum / sum.w.max(1e-9)).truncate()
    }

    fn rest(&self) -> Vec<DMat4> {
        self.tree.rest(&self.model.doc)
    }

    fn parent(&self, name: &str) -> Option<&str> {
        let up = self.tree.parents[*self.by_name.get(name)?]?;
        self.model.doc["nodes"][up]["name"].as_str()
    }
}

fn weights(v: &Vertex) -> BTreeMap<&str, f64> {
    let mut out = BTreeMap::new();
    v.follows.iter().for_each(|(name, _, w)| *out.entry(name.as_str()).or_insert(0.) += w);
    out
}

/// Finds the vertices of one model in another, by place and weights.
fn matches(a: &Shape, b: &Shape, within: f64) -> Vec<Option<usize>> {
    let (rest_a, rest_b) = (a.rest(), b.rest());
    let cell = (within * 4.).max(1e-3);
    let key = |p: DVec3| (p / cell).floor().as_i64vec3();
    let mut grid: HashMap<_, Vec<(usize, DVec3)>> = HashMap::new();
    for (i, v) in b.vertices.iter().enumerate() {
        let p = b.at(v, &rest_b);
        grid.entry(key(p)).or_default().push((i, p));
    }
    let same = |v: &Vertex, w: &Vertex| {
        let (v, w) = (weights(v), weights(w));
        v.keys().chain(w.keys()).all(|k| (v.get(k).unwrap_or(&0.) - w.get(k).unwrap_or(&0.)).abs() < 0.02)
    };
    let find = |v: &Vertex| {
        let p = a.at(v, &rest_a);
        let near = (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| glam::I64Vec3::new(x, y, z))));
        let all = near.filter_map(|d| grid.get(&(key(p) + d))).flatten().filter(|(_, q)| p.distance(*q) <= within);
        all.filter(|(i, _)| same(v, &b.vertices[*i])).min_by(|x, y| x.1.distance(p).total_cmp(&y.1.distance(p))).map(|(i, _)| *i)
    };
    a.vertices.iter().map(find).collect()
}

/// Compares a repaired file with its source. Only the module of the request may be another one, and it has to pass its checks now.
pub fn review(source: &Source, repaired: &Source, options: &Options, request: &RepairRequest, changes: &[Change]) -> Result<Report> {
    let (old, new) = (inspect(source, options)?, inspect(repaired, options)?);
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
    let (a, b) = (Shape::new(&source.model)?, Shape::new(&repaired.model)?);
    let joints = |m: &Model| -> BTreeSet<String> {
        let of =
            |s: &Value| list(s, "joints").iter().filter_map(index).filter_map(|j| Some(m.doc["nodes"][j]["name"].as_str()?.to_owned())).collect::<Vec<_>>();
        list(&m.doc, "skins").iter().flat_map(of).collect()
    };
    let (joints_a, joints_b) = (joints(&source.model), joints(&repaired.model));
    for name in joints_a.iter().filter(|n| !joints_b.contains(*n) && !own.contains(*n)) {
        problems.push(format!("the joint `{name}` is gone"));
    }
    for name in joints_b.iter().filter(|n| !joints_a.contains(*n) && !own.contains(*n)) {
        problems.push(format!("the joint `{name}` is new"));
    }
    let moved: BTreeMap<_, _> = changes.iter().map(|Change::Attach { joint, parent }| (joint.as_str(), parent.as_str())).collect();
    for name in joints_a.iter().filter(|n| joints_b.contains(*n)) {
        let (was, is) = (a.parent(name).filter(|p| joints_a.contains(*p)), b.parent(name).filter(|p| joints_b.contains(*p)));
        let wanted = moved.get(name.as_str()).copied().or(was);
        if is != wanted && !(moved.is_empty() && own.contains(name)) {
            problems.push(format!("`{name}` hangs on {} and not on {}", is.unwrap_or("nothing"), wanted.unwrap_or("nothing")));
        }
    }
    let (rest_a, rest_b) = (a.rest(), b.rest());
    let shared: Vec<_> = joints_a.iter().filter_map(|n| Some((n, *a.by_name.get(n.as_str())?, *b.by_name.get(n.as_str())?))).collect();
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
    let found = matches(&a, &b, rest_vertex_m);
    let mine = |v: &Vertex| v.follows.iter().filter(|(n, ..)| own.contains(n)).map(|(.., w)| w).sum::<f64>() > 0.5;
    out.vertices = [found.iter().flatten().count(), found.len()];
    // A repair by hand may model the part again. A change of the hierarchy moves nothing.
    let lost = a.vertices.iter().zip(&found).filter(|(v, f)| f.is_none() && !(moved.is_empty() && mine(v))).count();
    if lost > 0 {
        problems.push(format!("{lost} of {} vertices are not where they were, or follow other joints", found.len()));
    }
    let known: BTreeSet<_> = found.iter().flatten().copied().collect();
    let extra = matches(&b, &a, rest_vertex_m)
        .iter()
        .enumerate()
        .filter(|(i, f)| f.is_none() && !known.contains(i) && !(moved.is_empty() && mine(&b.vertices[*i])))
        .count();
    if extra > 0 {
        problems.push(format!("{extra} vertices are new"));
    }
    let pairs: Vec<_> = a.vertices.iter().zip(&found).filter_map(|(v, f)| Some((v, &b.vertices[(*f)?]))).collect();
    let pairs: Vec<_> = pairs.iter().step_by((pairs.len() / 3000).max(1)).collect();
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
        for k in 0..=16 {
            let t = last(&x) * f64::from(k) / 16.;
            let (wa, wb) = (a.tree.worlds(x.locals(t)), b.tree.worlds(y.locals(t)));
            // The repaired part follows the body now, so only everything else has to move as before.
            let off = pairs.iter().filter(|(v, _)| !v.follows.iter().any(|(n, ..)| own.contains(n))).map(|(v, w)| a.at(v, &wa).distance(b.at(w, &wb)));
            out.animated_vertex_m = off.fold(out.animated_vertex_m, f64::max);
        }
    }
    problems.extend(clips_b.iter().filter(|c| !clips_a.iter().any(|a| name(a) == name(c))).map(|c| format!("the clip `{}` is new", name(c))));
    if out.animated_vertex_m > animated_vertex_m {
        problems.push(format!("a vertex outside of the module is {:.2} mm away in a clip", out.animated_vertex_m * 1e3));
    }
    problems.extend(looks(&source.model, &repaired.model));
    (out.passed, out.problems) = (problems.is_empty(), problems);
    Ok(out)
}

/// Face shapes, materials and tags.
fn looks(a: &Model, b: &Model) -> Vec<String> {
    let mut out = vec![];
    let shapes = |m: &Model| {
        list(&m.doc, "meshes").iter().flat_map(|m| list(&m["extras"], "targetNames")).filter_map(|n| Some(n.as_str()?.to_owned())).collect::<BTreeSet<_>>()
    };
    if shapes(a) != shapes(b) {
        out.push("the face shapes have other names, or some are gone".into());
    }
    let colour = |m: &Value| -> [f64; 4] { std::array::from_fn(|i| m["pbrMetallicRoughness"]["baseColorFactor"][i].as_f64().unwrap_or(1.)) };
    let textured = |m: &Value| !m["pbrMetallicRoughness"]["baseColorTexture"].is_null();
    for m in list(&a.doc, "materials") {
        let name = m["name"].as_str().unwrap_or("unnamed");
        match list(&b.doc, "materials").iter().find(|n| n["name"] == m["name"]) {
            None => out.push(format!("the material `{name}` is gone")),
            Some(n) if textured(m) != textured(n) || colour(m).iter().zip(colour(n)).any(|(x, y)| (x - y).abs() > 2e-3) => {
                out.push(format!("the material `{name}` has another colour or texture"))
            }
            Some(_) => {}
        }
    }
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
