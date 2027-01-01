//! Find what a rig has besides the 17 controls, from its tag, the names, the hierarchy, the weights and the shapes, and check every
//! part of it. Nothing here opens a file: the host reads it and hands over the [`Evidence`].
use crate::channels::VISEMES;
use crate::face::FaceProfile;
use crate::inventory::{index, list, morph_names};
use crate::rig::{DIGITS, RigProfile};
use il_teatrino_core::CanonicalBone;
use il_teatrino_core::modules::{Binding, Calibration, Check, Equipment, GarmentRule, Joint, Kind, Manifest, Module, NodeRef, Status, VERSION};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Part of every plan id, so that a plan of another version is not taken for one of this.
pub const TOOL: &str = "scene-cli modules 3";

/// What somebody chose. Without any of it, the plan says what the file itself shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Options {
    /// The node of a control, by its name or as `#12`, where the names of the file are not enough.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub body: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub modules: BTreeMap<String, Choice>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub equipment: BTreeMap<String, Place>,
    /// `standard`, `compact`, `massive` or `hunched`, instead of the measured one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calibration: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Choice {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// For a chain that nobody could name: what it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    /// The chain from its first joint to the tip, by name or as `#12`. With `kind`, it can be a new module.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joints: Option<Vec<String>>,
    /// How far each joint may turn away from its rest, in degrees.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_deg: Option<f32>,
    /// The module that it hangs on, if the hierarchy does not say it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attach_to: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Place {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joint: Option<String>,
    #[serde(rename = "offsetM", skip_serializing_if = "Option::is_none")]
    pub offset_m: Option<[f32; 3]>,
    #[serde(rename = "clearanceM", skip_serializing_if = "Option::is_none")]
    pub clearance_m: Option<f32>,
}

/// A node at rest.
#[derive(Clone, Debug, Default)]
pub struct Rest {
    /// In the scene, in metres.
    pub at: [f64; 3],
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    /// Takes a way in the scene into the frame of the node, by columns.
    pub into: [[f64; 3]; 3],
}

/// What the host read from the file.
#[derive(Clone, Debug, Default)]
pub struct Evidence {
    pub source_sha256: String,
    /// Which names the body goes by, and the node of each control, eye and finger joint.
    pub convention: String,
    pub body: BTreeMap<CanonicalBone, usize>,
    /// Joints that ride on a control or a finger at the same place, as the native ones do after a conversion.
    pub native: Vec<usize>,
    /// Why the body could not be recognized completely.
    pub body_problems: Vec<String>,
    /// How many joints do not rest in the bind pose of their skins. The conversion puts them there.
    pub posed: usize,
    /// By node.
    pub rest: Vec<Rest>,
    /// By node: the sum of all weights that follow it, over the vertices of the scene.
    pub weights: Vec<f64>,
    /// By node: which skins have it as a joint, and with how much weight of each.
    pub skins: Vec<Vec<usize>>,
    /// What is wrong with a skin itself.
    pub broken: Vec<String>,
    /// Lowest and highest point of the meshes at rest, in metres.
    pub floor_top: [f64; 2],
}

/// Something that stops the derivation, with what to do about it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    pub code: String,
    pub message: String,
    pub fix: String,
}

/// What a person or a program has to put right in the file, because no option can.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairRequest {
    pub version: u32,
    pub source_sha256: String,
    pub plan_id: String,
    pub module: String,
    pub failed: Vec<Check>,
    /// `mapping` or `attachment` can be repaired by a tool. `manual` needs somebody who can model.
    pub route: String,
    pub allowed_changes: Vec<String>,
    /// How far the rest may be from the source afterwards.
    pub tolerances: Tolerances,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tolerances {
    pub rest_vertex_m: f64,
    pub animated_vertex_m: f64,
}

impl Default for Tolerances {
    fn default() -> Self {
        Self { rest_vertex_m: 1e-4, animated_vertex_m: 5e-4 }
    }
}

/// A checkbox or a slider for one of the options.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Control {
    /// Where it goes in the options, such as `modules/tail.0/enabled`.
    pub option: String,
    /// `checkbox`, `slider` or `choice`
    pub control: &'static str,
    pub value: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<[f32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<&'static str>>,
    /// Why it cannot be used. A checkbox does not make geometry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disabled: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub plan_id: String,
    /// Whether a character can be made from it as it is.
    pub ready: bool,
    pub convention: String,
    pub options: Options,
    pub manifest: Manifest,
    pub stops: Vec<Stop>,
    pub repairs: Vec<RepairRequest>,
    pub controls: Vec<Control>,
}

/// The id of a plan: the same file, options and version always give the same one.
pub fn plan_id(source_sha256: &str, options: &Options, digest: impl Fn(&[u8]) -> String) -> String {
    let mut id = digest(json!([TOOL, source_sha256, options]).to_string().as_bytes());
    id.truncate(16);
    id
}

/// Words and numbers of a name: `Wing_L.001` and `leftWing1` are both wings.
fn words(name: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut last = ' ';
    for c in name.chars() {
        let starts =
            !c.is_alphanumeric() || (c.is_uppercase() && last.is_lowercase()) || (c.is_ascii_digit() != last.is_ascii_digit() && last.is_alphanumeric());
        if starts || out.is_empty() {
            out.push(String::new());
        }
        if c.is_alphanumeric() {
            out.last_mut().unwrap().extend(c.to_lowercase());
        }
        last = c;
    }
    out.retain(|w| !w.is_empty());
    out
}

/// Joints that only help others, or that a program for inverse kinematics uses.
const HELPERS: [&str; 14] = ["twist", "roll", "ik", "fk", "pole", "target", "ctrl", "control", "helper", "nub", "end", "mch", "org", "socket"];

fn kind_of(words: &[String]) -> Option<Kind> {
    if words.iter().any(|w| HELPERS.contains(&w.as_str())) {
        return None;
    }
    words.iter().find_map(|w| match w.trim_end_matches('s') {
        "wing" => Some(Kind::Wing),
        "tail" => Some(Kind::Tail),
        "jaw" | "mandible" => Some(Kind::Jaw),
        "toe" | "ball" => Some(Kind::Foot),
        "ear" | "horn" | "antler" | "tentacle" | "fin" | "hair" | "ponytail" | "antenna" | "tongue" | "beard" | "mane" => Some(Kind::Appendage),
        "arm" | "upperarm" | "lowerarm" | "forearm" | "hand" | "leg" | "thigh" | "shin" | "calf" | "upleg" => Some(Kind::Limb),
        _ => None,
    })
}

fn side_of(words: &[String]) -> Option<&'static str> {
    words.iter().find_map(|w| match w.as_str() {
        "l" | "left" => Some("L"),
        "r" | "right" => Some("R"),
        _ => None,
    })
}

struct Rig<'a> {
    nodes: &'a [Value],
    parents: Vec<Option<usize>>,
    /// Parents first.
    order: Vec<usize>,
    seen: &'a Evidence,
    names: BTreeMap<&'a str, usize>,
}

impl<'a> Rig<'a> {
    fn new(doc: &'a Value, seen: &'a Evidence) -> Result<Self, String> {
        let nodes = list(doc, "nodes");
        if seen.rest.len() != nodes.len() || seen.weights.len() != nodes.len() || seen.skins.len() != nodes.len() {
            return Err("the evidence is not about this file".into());
        }
        let mut parents = vec![None; nodes.len()];
        let mut found = vec![false; nodes.len()];
        let mut open: Vec<_> = list(&doc["scenes"][0], "nodes").iter().rev().filter_map(index).map(|i| (i, None)).collect();
        let mut order = vec![];
        while let Some((i, parent)) = open.pop() {
            if found.get(i) != Some(&false) {
                return Err(format!("node {i} is missing, or has two parents, or is its own ancestor"));
            }
            (found[i], parents[i]) = (true, parent);
            order.push(i);
            open.extend(list(&nodes[i], "children").iter().rev().filter_map(index).map(|c| (c, Some(i))));
        }
        let mut names = BTreeMap::new();
        for &i in &order {
            *names.entry(nodes[i]["name"].as_str().unwrap_or_default()).or_insert(0) += 1;
        }
        Ok(Self { nodes, parents, order, seen, names })
    }

    fn name(&self, i: usize) -> &'a str {
        self.nodes[i]["name"].as_str().unwrap_or_default()
    }

    fn above(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.parents[i], |i| self.parents[*i])
    }

    fn node(&self, i: usize) -> NodeRef {
        let mut path: Vec<_> = std::iter::once(i).chain(self.above(i)).map(|i| self.name(i)).collect();
        path.reverse();
        NodeRef { index: i, name: self.name(i).into(), path: path.join("/") }
    }

    fn find(&self, wanted: &str) -> Result<usize, Stop> {
        let stop = |message: String, fix: &str| Err(Stop { code: "node".into(), message, fix: fix.into() });
        if let Some(i) = wanted.strip_prefix('#').and_then(|n| n.parse().ok()) {
            return if self.order.contains(&i) { Ok(i) } else { stop(format!("node {wanted} is not in the scene"), "Take a number from the plan.") };
        }
        let mut found = self.order.iter().copied().filter(|&i| self.name(i) == wanted);
        match (found.next(), found.next()) {
            (Some(i), None) => Ok(i),
            (None, _) => stop(format!("no node is called `{wanted}`"), "Take a name from the plan, or a number as `#12`."),
            (Some(a), Some(b)) => stop(format!("several nodes are called `{wanted}`"), &format!("Use a number, such as `#{a}` or `#{b}`.")),
        }
    }

    fn far(&self, a: usize, b: usize) -> f64 {
        let (a, b) = (self.seen.rest[a].at, self.seen.rest[b].at);
        (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
    }

    /// The way from one node to another, in the frame of the first.
    fn along(&self, a: usize, b: usize) -> Option<[f32; 3]> {
        let far = self.far(a, b);
        let (from, to, into) = (self.seen.rest[a].at, self.seen.rest[b].at, self.seen.rest[a].into);
        let way: [f64; 3] = std::array::from_fn(|k| to[k] - from[k]);
        let turned: [f64; 3] = std::array::from_fn(|r| (0..3).map(|c| into[c][r] * way[c]).sum());
        let long = turned.iter().map(|v| v * v).sum::<f64>().sqrt();
        (far > 1e-6 && long > 0.).then(|| turned.map(|v| round((v / long) as f32)))
    }

    fn joints(&self, chain: &[usize]) -> Vec<Joint> {
        let joint = |(k, &i): (usize, &usize)| {
            let rest = &self.seen.rest[i];
            let length = chain.get(k + 1).map_or(0., |n| self.far(i, *n));
            Joint {
                node: self.node(i),
                rest_translation: rest.translation.map(round),
                rest_rotation: rest.rotation.map(round),
                length_m: round(length as f32),
                weight: round(self.seen.weights[i] as f32),
            }
        };
        chain.iter().enumerate().map(joint).collect()
    }

    /// The nodes that no two in the scene share a name with.
    fn check_names(&self, chain: &[usize]) -> Check {
        let twice: BTreeSet<_> = chain.iter().map(|i| self.name(*i)).filter(|n| n.is_empty() || self.names[n] > 1).collect();
        let list: Vec<_> = twice.iter().map(|n| if n.is_empty() { "a node without a name".into() } else { format!("`{n}`") }).collect();
        check(
            "uniqueNames",
            twice.is_empty(),
            if twice.is_empty() { "every joint has a name of its own".into() } else { format!("poses cannot tell {} apart", list.join(", ")) },
        )
    }

    fn weighted(&self, chain: &[usize]) -> Check {
        // The last joint of a chain often only marks its tip.
        let bare: Vec<_> =
            chain.iter().enumerate().filter(|(k, i)| self.seen.weights[**i] <= 0. && (*k == 0 || k + 1 < chain.len())).map(|(_, i)| self.name(*i)).collect();
        let detail = if bare.is_empty() { format!("the skin follows all {} joints", chain.len()) } else { format!("no vertex follows {}", bare.join(", ")) };
        check("weightedGeometry", bare.is_empty(), detail)
    }
}

fn check(name: &str, passed: bool, detail: impl Into<String>) -> Check {
    Check { name: name.into(), passed, detail: detail.into() }
}

fn round(v: f32) -> f32 {
    let v = (v * 1e5).round() / 1e5;
    if v == 0. { 0. } else { v }
}

/// Joints that belong together, before anything is checked.
struct Chain {
    kind: Kind,
    side: Option<&'static str>,
    joints: Vec<usize>,
    others: Vec<usize>,
    how: &'static str,
    /// Its number before somebody gave that to other joints.
    before: Option<String>,
}

impl Chain {
    fn has(&self, i: usize) -> bool {
        self.joints.contains(&i) || self.others.contains(&i)
    }
}

/// What the plan is made from step by step.
struct Work<'a> {
    rig: Rig<'a>,
    options: &'a Options,
    tag: &'a Value,
    modules: Vec<Module>,
    stops: Vec<Stop>,
    /// Which module has a node.
    taken: BTreeMap<usize, String>,
}

impl Work<'_> {
    fn stop(&mut self, code: &str, message: impl Into<String>, fix: impl Into<String>) {
        self.stops.push(Stop { code: code.into(), message: message.into(), fix: fix.into() });
    }

    fn at(&self, bone: CanonicalBone) -> Option<usize> {
        self.rig.seen.body.get(&bone).copied()
    }

    fn choice(&self, id: &str) -> Choice {
        self.options.modules.get(id).cloned().unwrap_or_default()
    }

    fn take(&mut self, id: &str, nodes: impl IntoIterator<Item = usize>) {
        // A part that is off still keeps its joints from being taken for a tail, but not from a part that somebody lists.
        let off = |id: &str| self.options.modules.get(id).is_some_and(|c| c.enabled == Some(false));
        for i in nodes {
            if off(id) {
                self.taken.entry(i).or_insert_with(|| id.into());
                continue;
            }
            if let Some(other) = self.taken.insert(i, id.into()).filter(|o| o != id && !off(o)) {
                let name = self.rig.name(i).to_owned();
                self.stop(
                    "conflict",
                    format!("{other} and {id} both use `{name}`"),
                    format!("Give each its own joints, or turn one of them off with modules/{id}/enabled."),
                );
            }
        }
    }

    /// Adds a module after what somebody chose for it.
    fn add(&mut self, mut m: Module) {
        let own = self.choice(&m.id);
        match own.enabled {
            Some(false) => {
                m.status = Status::Off;
                m.offers.clear();
            }
            Some(true) if !m.is_on() => {
                let failed: Vec<_> = m.checks.iter().filter(|c| !c.passed).map(|c| c.detail.clone()).collect();
                let why = if failed.is_empty() { "the file has nothing for it".into() } else { failed.join("; ") };
                self.stop("notThere", format!("{} cannot be turned on: {why}", m.id), "Repair the model. An option cannot make weighted geometry.");
            }
            _ => {}
        }
        self.modules.push(m);
    }

    fn body(&mut self) {
        let core = CanonicalBone::CORE_BONES;
        let found: Vec<_> = core.iter().filter_map(|b| Some((*b, self.at(*b)?))).collect();
        let missing: Vec<_> = core.iter().filter(|b| self.at(**b).is_none()).map(|b| b.crosswalk_name()).collect();
        let nodes: Vec<_> = found.iter().map(|(_, i)| *i).collect();
        let mut checks = vec![self.rig.check_names(&nodes)];
        checks.push(check(
            "controls",
            missing.is_empty(),
            if missing.is_empty() { "all 17 controls".into() } else { format!("no joint for {}", missing.join(", ")) },
        ));
        // A control has no weight itself. The joints below it do.
        let mut moving = BTreeSet::new();
        for &i in self.rig.order.iter().filter(|i| self.rig.seen.weights[**i] > 0.) {
            moving.extend(std::iter::once(i).chain(self.rig.above(i)));
        }
        let idle: Vec<_> = found.iter().filter(|(_, i)| !moving.contains(i)).map(|(b, _)| b.crosswalk_name()).collect();
        if !found.is_empty() {
            let detail = if idle.is_empty() { "a skin follows them".into() } else { format!("no skin follows {}", idle.join(", ")) };
            checks.push(check("weightedGeometry", idle.is_empty(), detail));
        }
        checks.extend(self.rig.seen.body_problems.iter().map(|p| check("recognized", false, p.clone())));
        let passed = checks.iter().all(|c| c.passed);
        let status = if passed {
            Status::Supported
        } else if found.is_empty() {
            Status::Missing
        } else {
            Status::Approximate
        };
        let offers = if passed { vec!["poses".into(), "sharedClips".into()] } else { vec![] };
        self.take("body", nodes.iter().chain(&self.rig.seen.native).copied());
        let mut evidence = vec![format!("{} of 17 controls, by {}", found.len(), self.rig.seen.convention)];
        if self.rig.seen.posed > 0 {
            evidence.push(format!("{} joints rest in a frame of an animation and will be put into the bind pose", self.rig.seen.posed));
        }
        let skins: BTreeSet<_> = moving.iter().flat_map(|i| &self.rig.seen.skins[*i]).collect();
        let binding = if skins.is_empty() { Binding::None } else { Binding::Skin };
        let joints = found.iter().flat_map(|(_, i)| self.rig.joints(&[*i])).collect();
        self.add(Module { joints, evidence, checks, ..blank("body", Kind::Body, None, status, offers, binding) });
    }

    fn hands(&mut self) {
        for (side, hand) in [("L", CanonicalBone::LeftHand), ("R", CanonicalBone::RightHand)] {
            let id = format!("hand.{side}");
            let Some(wrist) = self.at(hand) else {
                let c = check("wrist", false, format!("no joint for hand.{side}"));
                self.add(Module { checks: vec![c], ..blank(&id, Kind::Hand, Some(side), Status::Missing, vec![], Binding::None) });
                continue;
            };
            let mut chains = vec![];
            for digit in DIGITS {
                let bone = |part: &str| CanonicalBone::from_str_any(&format!("{digit}_{part}.{side}"));
                let nodes: Vec<_> = ["proximal", "intermediate", "distal"].into_iter().filter_map(|p| self.at(bone(p)?)).collect();
                if !nodes.is_empty() {
                    chains.push((digit, nodes));
                }
            }
            let own = |chain: &[usize]| chain.len() == 3 && chain.iter().take(2).all(|i| self.rig.seen.weights[*i] > 0.);
            // Some rigs leave the first joint of a finger to the palm. Below a control, the skin follows the native joint.
            let follows = |chain: &[usize]| {
                own(chain)
                    || chain.len() == 3
                        && chain
                            .iter()
                            .all(|c| self.rig.order.iter().any(|i| self.rig.seen.weights[*i] > 0. && (i == c || self.rig.above(*i).any(|a| a == *c))))
            };
            let good = chains.iter().filter(|(_, c)| follows(c)).count();
            let all: Vec<_> = chains.iter().flat_map(|(_, c)| c.iter().copied()).collect();
            let mut checks = vec![check("wrist", true, format!("`{}`", self.rig.name(wrist)))];
            let bare: Vec<_> = chains.iter().filter(|(_, c)| !follows(c)).map(|(d, _)| *d).collect();
            if !chains.is_empty() {
                checks.push(self.rig.check_names(&all));
                let detail =
                    if bare.is_empty() { format!("the skin follows {good} fingers") } else { format!("no skin follows the joints of {}", bare.join(", ")) };
                checks.push(check("fingerGeometry", bare.is_empty(), detail));
            }
            let mut offers = vec!["wrist".to_owned()];
            if good > 0 {
                offers.push("fingers".into());
            }
            if good == 5 {
                offers.push("adaptiveGrip".into());
            }
            let status = if good == 5 && bare.is_empty() { Status::Supported } else { Status::Approximate };
            let evidence = vec![match chains.len() {
                0 => "no finger joints, so things can only be attached to the wrist".into(),
                n => format!("{good} of {n} finger chains move skin"),
            }];
            // Many rigs end a finger with a joint that moves nothing. If skin follows a joint between or below, it is part of something else.
            let moves = |i: usize| self.rig.seen.weights[i] > 0.;
            let tips = self.rig.order.iter().copied().filter(|i| !moves(*i) && !self.taken.contains_key(i) && !all.contains(i));
            let tips = tips.filter(|i| self.rig.above(*i).find(|a| all.contains(a) || moves(*a)).is_some_and(|a| all.contains(&a)));
            let tips: Vec<_> = tips.filter(|i| !self.rig.order.iter().any(|b| moves(*b) && self.rig.above(*b).any(|a| a == *i))).collect();
            self.take(&id, all.iter().copied().chain(tips));
            // The wrist itself is one of the 17 controls.
            let attached_to = Some(self.rig.node(wrist));
            let others = all.iter().map(|i| self.rig.node(*i)).collect();
            self.add(Module {
                attached_to,
                attached_module: Some("body".into()),
                others,
                evidence,
                checks,
                ..blank(&id, Kind::Hand, Some(side), status, offers, Binding::Skin)
            });
        }
    }

    fn feet(&mut self) {
        for (side, foot) in [("L", CanonicalBone::LeftFoot), ("R", CanonicalBone::RightFoot)] {
            let id = format!("foot.{side}");
            let Some(ankle) = self.at(foot) else {
                let c = check("ankle", false, format!("no joint for foot.{side}"));
                self.add(Module { checks: vec![c], ..blank(&id, Kind::Foot, Some(side), Status::Missing, vec![], Binding::None) });
                continue;
            };
            let toes: Vec<_> = self
                .rig
                .order
                .iter()
                .copied()
                .filter(|i| self.rig.above(*i).any(|a| a == ankle) && self.rig.seen.weights[*i] > 0. && !self.taken.contains_key(i))
                .collect();
            let toes: Vec<_> = toes.into_iter().filter(|i| kind_of(&words(self.rig.name(*i))) == Some(Kind::Foot)).collect();
            let offers = if toes.is_empty() { vec!["ankle".to_owned()] } else { vec!["ankle".into(), "toes".into()] };
            let evidence = vec![if toes.is_empty() { "no toes that move skin".into() } else { format!("{} toe joints", toes.len()) }];
            self.take(&id, toes.iter().copied());
            let others = toes.iter().map(|i| self.rig.node(*i)).collect();
            let checks = vec![check("ankle", true, format!("`{}`", self.rig.name(ankle)))];
            let status = if toes.is_empty() { Status::Approximate } else { Status::Supported };
            // The ankle itself is one of the 17 controls.
            let attached_to = Some(self.rig.node(ankle));
            self.add(Module {
                attached_to,
                attached_module: Some("body".into()),
                others,
                evidence,
                checks,
                ..blank(&id, Kind::Foot, Some(side), status, offers, Binding::Skin)
            });
        }
    }

    fn head(&mut self, doc: &Value) {
        let rig = RigProfile::from_tag(self.tag).unwrap_or_default();
        let shapes: BTreeSet<_> =
            self.rig.order.iter().filter_map(|i| list(doc, "meshes").get(index(&self.rig.nodes[*i]["mesh"])?)).flat_map(morph_names).collect();
        let face = FaceProfile::new(shapes.iter().map(String::as_str), &rig);
        let has = |k: &str| !face.missing.iter().any(|m| m == k) && face.channels.contains_key(k);
        let shape = |wanted: &dyn Fn(&str) -> bool| -> BTreeMap<String, String> {
            let of = |(k, s): (&String, &crate::face::Source)| Some((k.clone(), s.morphs.first()?.clone()));
            face.channels.iter().filter(|(k, _)| wanted(k)).filter_map(of).collect()
        };
        let spoken = VISEMES.iter().filter(|v| has(v)).count();
        let all = shape(&|k| !k.starts_with("EyeLook") && k != "JawOpen");
        // Joints below the head that nothing else has move the face too.
        let head = self.at(CanonicalBone::Head);
        let mut below = vec![];
        for &i in &self.rig.order {
            let w = words(self.rig.name(i));
            let plain = !matches!(kind_of(&w), Some(Kind::Jaw | Kind::Appendage | Kind::Wing));
            let eye = [CanonicalBone::LeftEye, CanonicalBone::RightEye].iter().any(|e| self.at(*e) == Some(i));
            if head.is_some_and(|h| self.rig.above(i).any(|a| a == h)) && self.rig.seen.weights[i] > 0. && plain && !eye && !self.taken.contains_key(&i) {
                below.push(i);
            }
        }
        let mut offers = vec![];
        if spoken == VISEMES.len() {
            offers.push("visemes".to_owned());
        }
        if !all.is_empty() {
            offers.push("shapes".into());
        }
        if !below.is_empty() {
            offers.push("joints".into());
        }
        let status = match (all.is_empty() && below.is_empty(), spoken == VISEMES.len()) {
            (true, _) => Status::Missing,
            (_, true) => Status::Supported,
            _ => Status::Approximate,
        };
        self.take("face", below.iter().copied());
        let evidence = vec![format!("{spoken} of {} speech shapes, {} other shapes, {} joints", VISEMES.len(), all.len().saturating_sub(spoken), below.len())];
        let checks = vec![check(
            "faceShapes",
            status != Status::Missing,
            if status != Status::Missing {
                "shapes or joints of the face are there"
            } else if shapes.is_empty() {
                "no face shapes and no face joints"
            } else if face.channels.is_empty() {
                "the names of the shapes do not say what they do, and there are no face joints"
            } else {
                "the shapes with known names only move the jaw or the eyes, and there are no face joints"
            },
        )];
        let binding = if all.is_empty() { if below.is_empty() { Binding::None } else { Binding::Skin } } else { Binding::Shapes };
        let others = below.iter().map(|i| self.rig.node(*i)).collect();
        self.add(Module { shapes: all, others, evidence, checks, ..blank("face", Kind::Face, None, status, offers, binding) });

        let eyes: Vec<_> = [CanonicalBone::LeftEye, CanonicalBone::RightEye].iter().filter_map(|b| self.at(*b)).collect();
        let looks = shape(&|k| k.starts_with("EyeLook"));
        let turning = eyes.iter().filter(|i| self.rig.seen.weights[**i] > 0.).count();
        let status = if turning == 2 || looks.len() >= 4 {
            Status::Supported
        } else if turning + looks.len() > 0 {
            Status::Approximate
        } else {
            Status::Missing
        };
        let offers = if status == Status::Missing { vec![] } else { vec!["gaze".to_owned()] };
        self.take("eyes", eyes.iter().copied());
        let evidence = vec![format!("{} eye joints, {turning} of them move skin, {} shapes that look", eyes.len(), looks.len())];
        let checks = vec![check("eyes", status != Status::Missing, evidence[0].clone())];
        let binding = if turning > 0 {
            Binding::Skin
        } else if looks.is_empty() {
            Binding::None
        } else {
            Binding::Shapes
        };
        let joints = eyes.iter().flat_map(|i| self.rig.joints(&[*i])).collect();
        self.add(Module { joints, shapes: looks, evidence, checks, ..blank("eyes", Kind::Eyes, None, status, offers, binding) });

        let jaws: Vec<_> =
            self.rig.order.iter().copied().filter(|i| !self.taken.contains_key(i) && kind_of(&words(self.rig.name(*i))) == Some(Kind::Jaw)).collect();
        let jaw: Vec<_> = jaws.iter().copied().filter(|i| self.rig.seen.weights[*i] > 0.).take(1).collect();
        let open = shape(&|k| k == "JawOpen");
        let status = if !jaw.is_empty() || !open.is_empty() { Status::Supported } else { Status::Missing };
        let offers = if status == Status::Missing { vec![] } else { vec!["open".to_owned()] };
        self.take("jaw", jaws.iter().copied());
        let evidence = vec![format!("{} jaw joints that move skin, {} shapes that open it", jaw.len(), open.len())];
        let checks =
            vec![check("jaw", status != Status::Missing, if jaws.len() > jaw.len() { "a jaw joint moves no skin".into() } else { evidence[0].clone() })];
        let binding = if !jaw.is_empty() {
            Binding::Skin
        } else if open.is_empty() {
            Binding::None
        } else {
            Binding::Shapes
        };
        let joints = jaw.iter().flat_map(|i| self.rig.joints(&[*i])).collect();
        self.add(Module { joints, shapes: open, evidence, checks, ..blank("jaw", Kind::Jaw, None, status, offers, binding) });
    }

    /// The longest way down from a joint through joints that nothing else has.
    fn chain(&self, root: usize, joint: &dyn Fn(usize) -> bool) -> (Vec<usize>, Vec<usize>) {
        let below: Vec<_> = self
            .rig
            .order
            .iter()
            .copied()
            .filter(|&i| i == root || joint(i) && self.rig.above(i).take_while(|a| *a != root).all(joint) && self.rig.above(i).any(|a| a == root))
            .collect();
        let way = |i: usize| -> Vec<usize> {
            let mut out: Vec<_> = std::iter::once(i).chain(self.rig.above(i).take_while(|a| below.contains(a))).collect();
            out.reverse();
            out
        };
        // The first of equal ones, in the order of the file.
        let mut best = vec![root];
        for &i in &below {
            let found = way(i);
            if found.len() > best.len() {
                best = found;
            }
        }
        let others = below.into_iter().filter(|i| !best.contains(i)).collect();
        (best, others)
    }

    /// The chains that the names and weights give, each with its number. None of them has a joint of `used`.
    fn find_chains(&self, skinned: &BTreeSet<usize>, carries: &BTreeSet<usize>, used: &BTreeSet<usize>) -> Vec<(String, Chain)> {
        let mut found: Vec<Chain> = vec![];
        let free = |i: usize, w: &Self| skinned.contains(&i) && !w.taken.contains_key(&i) && !carries.contains(&i) && !used.contains(&i);
        let named = |i: usize, w: &Self| kind_of(&words(w.rig.name(i))).filter(|k| k.is_chain());
        // With a name first, so that it does not end up in a chain without one.
        for by_name in [true, false] {
            for &i in &self.rig.order.clone() {
                let kind = named(i, self);
                let done = found.iter().any(|c| c.has(i));
                if !free(i, self) || done || kind.is_some() != by_name {
                    continue;
                }
                let blocked = |j: usize| {
                    !free(j, self)
                        || found.iter().any(|c| c.has(j))
                        || by_name && named(j, self).is_some_and(|k| Some(k) != kind)
                        || !by_name && named(j, self).is_some()
                };
                let (chain, others) = self.chain(i, &|j| !blocked(j));
                let w = words(self.rig.name(i));
                let weight: f64 = chain.iter().chain(&others).map(|i| self.rig.seen.weights[*i]).sum();
                let helper = w.iter().any(|w| HELPERS.contains(&w.as_str()));
                // One joint without a name that says anything is a helper between others, such as a clavicle.
                if !by_name && (helper || weight <= 0. || chain.len() + others.len() < 2) {
                    continue;
                }
                let x = self.rig.seen.rest[*chain.get(1).unwrap_or(&i)].at[0];
                let tall = self.rig.seen.floor_top[1] - self.rig.seen.floor_top[0];
                let by_place = (x.abs() > 0.02 * tall && kind != Some(Kind::Tail)).then_some(if x > 0. { "L" } else { "R" });
                let how = match (by_name, side_of(&w).is_none() && by_place.is_some()) {
                    (true, false) => "its name",
                    (true, true) => "its name, and the side by its place",
                    _ => "nothing but its weights",
                };
                found.push(Chain { kind: kind.unwrap_or(Kind::Appendage), side: side_of(&w).or(by_place), joints: chain, others, how, before: None });
            }
        }
        // By place, because another program can write the same nodes in another order. From the top down, then from the front, then across.
        let place = |c: &Chain| self.rig.seen.rest[c.joints[0]].at.map(|v| (v * 1000.).round() as i64);
        let key = |c: &Chain| {
            let [x, y, z] = place(c);
            (c.kind, c.side, -y, -z, x)
        };
        found.sort_by_key(key);
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut ready = vec![];
        for c in found {
            let stem = c.side.map_or(c.kind.name().to_owned(), |s| format!("{}.{s}", c.kind.name()));
            let n = counts.entry(stem.clone()).or_default();
            ready.push((format!("{stem}.{n}"), c));
            *n += 1;
        }
        ready
    }

    /// Tails, wings and everything else that hangs on the body.
    fn chains(&mut self) {
        let skinned: BTreeSet<usize> = (0..self.rig.nodes.len()).filter(|i| !self.rig.seen.skins[*i].is_empty()).collect();
        // A joint that carries a control belongs to the body.
        let carries: BTreeSet<usize> = self.rig.seen.body.values().flat_map(|i| self.rig.above(*i).collect::<Vec<_>>()).collect();
        let chosen: Vec<_> = self.options.modules.iter().filter_map(|(id, c)| Some((id.clone(), c.clone(), c.joints.clone()?))).collect();
        let mut listed = vec![];
        for (id, own, names) in chosen {
            let nodes: Result<Vec<_>, _> = names.iter().map(|n| self.rig.find(n)).collect();
            match nodes {
                Err(stop) => self.stops.push(stop),
                Ok(nodes) if nodes.is_empty() || nodes.windows(2).any(|p| !self.rig.above(p[1]).any(|a| a == p[0])) => {
                    self.stop("chain", format!("the joints of {id} are not one below the other"), "List them from the first joint to the tip.");
                }
                Ok(nodes) => listed.push((id, own, nodes)),
            }
        }
        // The numbers come before the lists, so that a list for one part never gives another part its number.
        let plain = self.find_chains(&skinned, &carries, &BTreeSet::new());
        let used: BTreeSet<usize> = listed.iter().flat_map(|(.., n)| n.iter().copied()).collect();
        let mut ready: Vec<(String, Chain)> = vec![];
        let mut rest = vec![];
        for (id, c) in self.find_chains(&skinned, &carries, &used) {
            let stem = id.rsplit_once('.').map_or(id.clone(), |s| s.0.to_owned());
            let old = plain.iter().find(|(_, p)| p.has(c.joints[0])).map(|(id, _)| id.clone()).unwrap_or(id);
            let free = !listed.iter().any(|l| l.0 == old) && !ready.iter().any(|r| r.0 == old);
            if free && old.rsplit_once('.').is_some_and(|s| s.0 == stem) { ready.push((old, c)) } else { rest.push((stem, old, c)) }
        }
        // A list took the number of these, so they get the next one.
        for (stem, old, mut c) in rest {
            let id =
                (0..).map(|n| format!("{stem}.{n}")).find(|id| !listed.iter().any(|l| l.0 == *id) && !ready.iter().any(|r| r.0 == *id)).unwrap_or_default();
            c.before = Some(old);
            ready.push((id, c));
        }
        for (id, own, nodes) in listed {
            let old = plain.iter().find(|p| p.0 == id).map(|p| (p.1.kind, p.1.side));
            let Some(kind) = own.kind.or(old.map(|o| o.0)).filter(|k| k.is_chain()) else {
                self.stop("kind", format!("{id} has no kind"), "Give it the kind tail, wing, limb or appendage.");
                continue;
            };
            let side = old.and_then(|o| o.1).or_else(|| side_of(&words(&id)));
            ready.push((id, Chain { kind, side, joints: nodes, others: vec![], how: "the options", before: None }));
        }
        let mut loose: BTreeSet<usize> = BTreeSet::new();
        if !used.is_empty() {
            // What hangs on another part comes after it.
            ready.sort_by_key(|(_, c)| self.rig.above(c.joints[0]).count());
        }
        for (id, Chain { mut kind, side, joints: chain, others, mut how, before }) in ready {
            let own = self.choice(&id);
            if let Some(k) = own.kind.filter(|k| k.is_chain()) {
                (kind, how) = (k, "the options");
            }
            let guessed = how == "nothing but its weights";
            let weighted = self.rig.weighted(&chain);
            let moves = chain.iter().any(|i| self.rig.seen.weights[*i] > 0.);
            let hangs = self.rig.parents[chain[0]];
            let pelvis = self.at(CanonicalBone::Pelvis);
            // Without a body, a chain only has to hang on something that moves, or be the one that everything hangs on.
            let above: Vec<_> = self.rig.above(chain[0]).collect();
            // What hangs on a loose part is as loose as that.
            let on_body =
                above.iter().any(|a| self.taken.contains_key(a) && !loose.contains(a) || carries.contains(a) && pelvis.is_some_and(|p| above.contains(&p)))
                    || pelvis.is_none() && (self.rig.seen.body.is_empty() || above.iter().any(|a| skinned.contains(a)));
            if !on_body {
                loose.extend(chain.iter().copied());
            }
            let mut checks = vec![self.rig.check_names(&chain), weighted];
            let base = hangs.map_or("the top of the scene".to_owned(), |p| format!("`{}`", self.rig.name(p)));
            // An option can say where it belongs, but it does not move the joints there.
            checks.push(check(
                "attached",
                on_body,
                if on_body { format!("hangs on {base}") } else { format!("hangs on {base}, so it stays behind when the body moves") },
            ));
            let flat = chain.windows(2).any(|p| self.rig.far(p[0], p[1]) < 1e-4);
            checks.push(check("lengths", !flat, if flat { "two joints are at the same place" } else { "every joint has a length" }));
            let ok = |name: &str| checks.iter().any(|c| c.name == name && c.passed);
            let status = if !moves {
                Status::Missing
            } else if guessed || !ok("uniqueNames") {
                Status::Ambiguous
            } else if checks.iter().all(|c| c.passed) {
                Status::Supported
            } else if ok("attached") {
                Status::Approximate
            } else {
                Status::Missing
            };
            let own_skin = chain.iter().flat_map(|i| &self.rig.seen.skins[*i]).all(|s| !self.of_body(*s));
            let binding = if own_skin { Binding::OwnSkin } else { Binding::Skin };
            let offers = if matches!(status, Status::Supported | Status::Approximate) { vec!["chain".to_owned()] } else { vec![] };
            let limit = own.limit_deg.unwrap_or(match kind {
                Kind::Wing => 60.,
                Kind::Tail => 45.,
                Kind::Limb => 90.,
                _ => 30.,
            });
            if !(0. ..=180.).contains(&limit) {
                self.stop("limit", format!("modules/{id}/limitDeg is {limit}"), "Use degrees from 0 to 180.");
            }
            if own.enabled != Some(false) && !guessed {
                self.take(&id, chain.iter().copied());
            }
            if status == Status::Ambiguous && guessed && own.enabled.is_none() {
                checks.push(check("recognized", false, "neither its names nor the options say what it is"));
            }
            let mut evidence = vec![format!("{} joints, found by {how}", chain.len() + others.len())];
            evidence.extend(before.map(|b| format!("it was {b} before the options used that name or its joints")));
            let attached_module = own.attach_to.clone().or_else(|| self.rig.above(chain[0]).find_map(|a| self.taken.get(&a).cloned()));
            let along = chain.get(1).and_then(|n| self.rig.along(chain[0], *n));
            let others = others.iter().map(|i| self.rig.node(*i)).collect();
            let joints = self.rig.joints(&chain);
            let attached_to = hangs.map(|p| self.rig.node(p));
            self.add(Module {
                attached_to,
                attached_module,
                joints,
                others,
                along,
                limit_deg: Some(limit),
                evidence,
                checks,
                ..blank(&id, kind, side, status, offers, binding)
            });
        }
    }

    /// Whether a control of the body, or a joint right below one, is in this skin.
    fn of_body(&self, skin: usize) -> bool {
        self.rig.seen.body.iter().filter(|(b, _)| b.is_core()).any(|(_, i)| {
            let near = |j: &usize| self.rig.above(*j).take_while(|a| !self.rig.seen.body.values().any(|b| b == a && b != i)).any(|a| a == *i) || j == i;
            self.rig.order.iter().filter(|j| self.rig.seen.skins[**j].contains(&skin)).any(|j| near(j) && self.taken.get(j).is_none_or(|t| t == "body"))
        })
    }

    fn links(&mut self) {
        let ids: BTreeSet<_> = self.modules.iter().map(|m| m.id.clone()).collect();
        for (id, own) in &self.options.modules {
            if !ids.contains(id) {
                self.stops.push(Stop {
                    code: "unknown".into(),
                    message: format!("there is no module `{id}`"),
                    fix: format!("There are {}. A new one needs `kind` and `joints`.", ids.iter().cloned().collect::<Vec<_>>().join(", ")),
                });
            } else if let Some(to) = own.attach_to.as_ref().filter(|to| !ids.contains(*to)) {
                self.stops.push(Stop {
                    code: "unknown".into(),
                    message: format!("{id} cannot hang on `{to}`, which is not there"),
                    fix: "Name a module of the plan.".into(),
                });
            }
        }
        let up = |id: &str| self.modules.iter().find(|m| m.id == id).and_then(|m| m.attached_module.clone());
        let mut rings = BTreeSet::new();
        for m in &self.modules {
            let mut way = vec![m.id.clone()];
            while let Some(next) = up(way.last().unwrap()) {
                if let Some(at) = way.iter().position(|w| *w == next) {
                    let mut ring = way[at..].to_vec();
                    ring.sort();
                    rings.insert(ring);
                    break;
                }
                way.push(next);
            }
        }
        for ring in rings {
            self.stop("cycle", format!("{} hang on each other", ring.join(" and ")), "Take away one attachTo. Each part has to end at the body.");
        }
    }

    fn equipment(&mut self) -> Vec<Equipment> {
        let mut out = vec![];
        let chest = self.at(CanonicalBone::Chest);
        let tall = (self.rig.seen.floor_top[1] - self.rig.seen.floor_top[0]) as f32;
        let mut places: Vec<(String, Option<usize>, [f32; 3])> = vec![];
        for (name, spec) in self.tag["sockets"].as_object().into_iter().flatten() {
            let joint = spec["joint"].as_str().and_then(|j| self.rig.find(j).ok());
            let offset = list(spec, "offset_m").iter().filter_map(Value::as_f64).map(|v| v as f32).collect::<Vec<_>>();
            places.push((name.clone(), joint, offset.try_into().unwrap_or_default()));
        }
        for (name, bone) in [("hand_l", CanonicalBone::LeftHand), ("hand_r", CanonicalBone::RightHand), ("head_top", CanonicalBone::Head)] {
            if !places.iter().any(|p| p.0 == name) {
                places.push((name.into(), self.at(bone), [0.; 3]));
            }
        }
        if !places.iter().any(|p| p.0 == "back") {
            places.push(("back".into(), chest, [0., 0., round(-0.08 * tall)]));
        }
        let usual: Vec<_> = places.iter().map(|p| p.0.clone()).collect();
        for (name, own) in &self.options.equipment {
            if !places.iter().any(|p| p.0 == *name) {
                if own.joint.is_none() {
                    self.stops.push(Stop { code: "unknown".into(), message: format!("equipment `{name}` has no joint"), fix: "Give it a joint.".into() });
                }
                places.push((name.clone(), None, [0.; 3]));
            }
        }
        // Everything that starts between the shoulders, where a backpack lies.
        let wings: Vec<_> = self
            .modules
            .iter()
            .filter(|m| {
                m.is_on()
                    && m.kind == Kind::Wing
                    && m.attached_to.as_ref().is_some_and(|a| {
                        chest.is_some_and(|c| a.index == c || self.rig.above(a.index).any(|x| x == c) || self.rig.above(c).any(|x| x == a.index))
                    })
            })
            .map(|m| m.id.clone())
            .collect();
        for (name, mut joint, offset) in places {
            let own = self.options.equipment.get(&name).cloned().unwrap_or_default();
            if let Some(wanted) = &own.joint {
                match self.rig.find(wanted) {
                    Ok(i) => joint = Some(i),
                    Err(stop) => self.stops.push(stop),
                }
            }
            let Some(joint) = joint else {
                if own.enabled == Some(true) && own.joint.is_none() && usual.contains(&name) {
                    self.stop("notThere", format!("`{name}` has no joint in this model"), format!("Name one with equipment/{name}/joint."));
                }
                continue;
            };
            let blocked_by = if name == "back" || name == "backpack" { wings.clone() } else { vec![] };
            if own.enabled == Some(true) && !blocked_by.is_empty() {
                self.stop(
                    "space",
                    format!("`{name}` is where {} start", blocked_by.join(" and ")),
                    format!("Turn off either equipment/{name} or the wings, or give the equipment another joint and name."),
                );
            }
            let clearance = own.clearance_m.unwrap_or(round(0.05 * tall));
            if !(0. ..=10.).contains(&clearance) {
                self.stop("limit", format!("equipment/{name}/clearanceM is {clearance}"), "Use metres from 0 to 10.");
            }
            let enabled = own.enabled.unwrap_or(blocked_by.is_empty());
            out.push(Equipment { name, joint: self.rig.node(joint), offset_m: own.offset_m.unwrap_or(offset), clearance_m: clearance, enabled, blocked_by });
        }
        out
    }

    fn garments(&self) -> Vec<GarmentRule> {
        let on = |kind: Kind| self.modules.iter().filter(move |m| m.is_on() && m.kind == kind).map(|m| m.id.clone()).collect::<Vec<_>>().join(" and ");
        let mut out = vec![];
        for (kind, slots) in [(Kind::Tail, &["bottom", "full"][..]), (Kind::Wing, &["top", "full"][..])] {
            let because = on(kind);
            if !because.is_empty() {
                out.extend(slots.iter().map(|slot| GarmentRule { slot: (*slot).into(), needs_opening: kind.name().into(), because: because.clone() }));
            }
        }
        out
    }

    fn calibration(&mut self) -> Calibration {
        use CanonicalBone::*;
        let far = |a: CanonicalBone, b: CanonicalBone| self.at(a).zip(self.at(b)).map_or(0., |(a, b)| self.rig.far(a, b));
        let tall = (self.rig.seen.floor_top[1] - self.rig.seen.floor_top[0]).max(0.);
        let part = |v: f64| if tall > 0. { round((v / tall) as f32) } else { 0. };
        let legs = part((far(LeftThigh, LeftShin) + far(LeftShin, LeftFoot) + far(RightThigh, RightShin) + far(RightShin, RightFoot)) / 2.);
        let arms = part((far(LeftUpperArm, LeftForearm) + far(LeftForearm, LeftHand) + far(RightUpperArm, RightForearm) + far(RightForearm, RightHand)) / 2.);
        let shoulders = part(far(LeftUpperArm, RightUpperArm));
        let head = self.at(Head).map_or(0., |h| part((self.rig.seen.floor_top[1] - self.rig.seen.rest[h].at[1]).max(0.)));
        let lean = self.at(Pelvis).zip(self.at(Neck)).map_or(0., |(a, b)| {
            let (a, b) = (self.rig.seen.rest[a].at, self.rig.seen.rest[b].at);
            (b[2] - a[2]).atan2(b[1] - a[1]).to_degrees() as f32
        });
        let measured = if lean > 25. {
            "hunched"
        } else if legs > 0. && (legs < 0.38 || head > 0.22) {
            "compact"
        } else if shoulders > 0.27 {
            "massive"
        } else {
            "standard"
        };
        let known = ["standard", "compact", "massive", "hunched"];
        let own = self.options.calibration.clone();
        if let Some(own) = own.as_ref().filter(|o| !known.contains(&o.as_str())) {
            self.stop("calibration", format!("there is no calibration `{own}`"), format!("Use {}.", known.join(", ")));
        }
        Calibration {
            chosen: own.is_some(),
            preset: own.unwrap_or(measured.into()),
            height_m: round(tall as f32),
            legs,
            arms,
            head,
            shoulders,
            lean_deg: round(lean),
        }
    }
}

fn blank(id: &str, kind: Kind, side: Option<&str>, status: Status, offers: Vec<String>, binding: Binding) -> Module {
    Module {
        id: id.into(),
        kind,
        side: side.map(str::to_owned),
        status,
        offers,
        binding,
        attached_to: None,
        attached_module: None,
        joints: vec![],
        others: vec![],
        along: None,
        limit_deg: None,
        shapes: BTreeMap::new(),
        evidence: vec![],
        checks: vec![],
    }
}

/// What has to be put right in the file, for each part that fails a check and is not turned off.
fn repairs(manifest: &Manifest) -> Vec<RepairRequest> {
    let mut out = vec![];
    for m in manifest.modules.iter().filter(|m| m.status != Status::Off) {
        let failed: Vec<_> = m.checks.iter().filter(|c| !c.passed).cloned().collect();
        // Without its control, a hand is a matter of the body.
        if matches!(m.kind, Kind::Hand | Kind::Foot) && m.attached_to.is_none() {
            continue;
        }
        // A face or a jaw that was never there is nothing to repair.
        if failed.is_empty()
            || m.status == Status::Missing && m.joints.is_empty() && m.kind != Kind::Body
            || matches!(m.kind, Kind::Eyes | Kind::Jaw | Kind::Face)
        {
            continue;
        }
        let only = |names: &[&str]| failed.iter().all(|c| names.contains(&c.name.as_str()));
        let (route, allowed): (&str, &[&str]) = if only(&["attached"]) {
            ("attachment", &["parent of the first joint", "local transform of the first joint"])
        } else if only(&["uniqueNames", "recognized", "controls"]) {
            ("mapping", &["names of nodes", "tag"])
        } else {
            ("manual", &["weights", "joints", "meshes of this module"])
        };
        out.push(RepairRequest {
            version: 1,
            source_sha256: manifest.source_sha256.clone(),
            plan_id: manifest.plan_id.clone(),
            module: m.id.clone(),
            failed,
            route: route.into(),
            allowed_changes: allowed.iter().map(|s| (*s).to_owned()).collect(),
            tolerances: Tolerances::default(),
        });
    }
    out
}

fn controls(manifest: &Manifest, options: &Options) -> Vec<Control> {
    let mut out = vec![];
    for m in manifest.modules.iter().filter(|m| m.kind != Kind::Body) {
        let there = m.is_on() || m.status == Status::Off;
        let failed: Vec<_> = m.checks.iter().filter(|c| !c.passed).map(|c| c.detail.clone()).collect();
        let disabled = (!there).then(|| if failed.is_empty() { "the file has nothing for it".into() } else { failed.join("; ") });
        out.push(Control {
            option: format!("modules/{}/enabled", m.id),
            control: "checkbox",
            value: json!(m.is_on()),
            range: None,
            choices: None,
            disabled: disabled.clone(),
        });
        if m.status == Status::Ambiguous {
            let choices = Some(vec!["tail", "wing", "limb", "appendage"]);
            out.push(Control { option: format!("modules/{}/kind", m.id), control: "choice", value: Value::Null, range: None, choices, disabled: None });
        }
        if let Some(limit) = m.limit_deg {
            out.push(Control {
                option: format!("modules/{}/limitDeg", m.id),
                control: "slider",
                value: json!(limit),
                range: Some([0., 180.]),
                choices: None,
                disabled,
            });
        }
    }
    for e in &manifest.equipment {
        let disabled = (!e.blocked_by.is_empty()).then(|| format!("{} start there", e.blocked_by.join(" and ")));
        out.push(Control {
            option: format!("equipment/{}/enabled", e.name),
            control: "checkbox",
            value: json!(e.enabled),
            range: None,
            choices: None,
            disabled,
        });
        out.push(Control {
            option: format!("equipment/{}/clearanceM", e.name),
            control: "slider",
            value: json!(e.clearance_m),
            range: Some([0., 1.]),
            choices: None,
            disabled: None,
        });
    }
    let choices = Some(vec!["standard", "compact", "massive", "hunched"]);
    out.push(Control {
        option: "calibration".into(),
        control: "choice",
        value: json!(options.calibration.as_ref().unwrap_or(&manifest.calibration.preset)),
        range: None,
        choices,
        disabled: None,
    });
    out
}

/// Look at a file that the host has read. `doc` is its JSON, and the first scene is the one that counts.
pub fn plan(doc: &Value, seen: &Evidence, options: &Options, plan_id: String) -> Result<Plan, String> {
    let rig = Rig::new(doc, seen)?;
    let tag = &doc["scenes"][0]["extras"]["il_teatrino"];
    let mut work = Work { rig, options, tag, modules: vec![], stops: vec![], taken: BTreeMap::new() };
    for fault in &seen.broken {
        work.stop("brokenBind", fault.clone(), "Export the model again with its skin in the bind pose.");
    }
    work.body();
    work.hands();
    work.feet();
    work.head(doc);
    work.chains();
    work.links();
    let equipment = work.equipment();
    let garment_rules = work.garments();
    let calibration = work.calibration();
    let mut unsupported = vec![];
    let many = |kind: Kind| work.modules.iter().filter(|m| m.is_on() && m.kind == kind).count();
    if many(Kind::Limb) > 0 {
        unsupported.push("Scores and grips use the two arms of the body. Other limbs only take poses.".to_owned());
    }
    if many(Kind::Wing) > 0 {
        unsupported.push("Wings take poses. Nothing here makes them fly.".to_owned());
    }
    let Work { modules, mut stops, .. } = work;
    for m in modules.iter().filter(|m| m.is_on() || m.status == Status::Ambiguous) {
        for c in m.checks.iter().filter(|c| !c.passed && c.name == "uniqueNames") {
            let fix = format!("Rename the nodes in the source, or turn {} off.", m.id);
            stops.push(Stop { code: "duplicateNames".into(), message: format!("{}: {}", m.id, c.detail), fix });
        }
    }
    let manifest = Manifest {
        version: VERSION,
        tool: TOOL.into(),
        source_sha256: seen.source_sha256.clone(),
        plan_id: plan_id.clone(),
        calibration,
        modules,
        equipment,
        garment_rules,
        unsupported,
    };
    if stops.is_empty()
        && let Err(e) = manifest.validate()
    {
        stops.push(Stop { code: "conflict".into(), message: e, fix: "Turn one of them off.".into() });
    }
    let (repairs, controls) = (repairs(&manifest), controls(&manifest, options));
    Ok(Plan { plan_id, ready: stops.is_empty(), convention: seen.convention.clone(), options: options.clone(), manifest, stops, repairs, controls })
}
