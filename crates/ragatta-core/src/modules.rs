//! What a rig has besides the 17 controls: hands, feet, face, tails, wings, more limbs and places for equipment. It is the part
//! `modules` of the `extras.il_teatrino` tag, and an asset keeps a copy. A module says what the file proves, and never more.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const VERSION: u32 = 1;

#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Body,
    Hand,
    Foot,
    Face,
    Eyes,
    Jaw,
    Tail,
    Wing,
    /// An arm or a leg besides the four of the body.
    Limb,
    /// Ears, horns, hair, tentacles and everything else that moves.
    Appendage,
}

impl Kind {
    /// Chains can be there many times, and people can add them. The others come from the body.
    pub fn is_chain(self) -> bool {
        matches!(self, Self::Tail | Self::Wing | Self::Limb | Self::Appendage)
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Body => "body",
            Self::Hand => "hand",
            Self::Foot => "foot",
            Self::Face => "face",
            Self::Eyes => "eyes",
            Self::Jaw => "jaw",
            Self::Tail => "tail",
            Self::Wing => "wing",
            Self::Limb => "limb",
            Self::Appendage => "appendage",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    /// The file proves everything that `offers` says.
    Supported,
    /// A part of it is there, and `offers` says which.
    Approximate,
    Missing,
    /// It could be this or something else. Somebody has to choose.
    Ambiguous,
    /// Turned off by the options.
    Off,
}

/// A node of the file. The path of names stays when a program numbers the nodes in another way.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeRef {
    pub index: usize,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Joint {
    pub node: NodeRef,
    /// The local transform at rest. A pose of the module counts from here.
    pub rest_translation: [f32; 3],
    /// XYZW.
    pub rest_rotation: [f32; 4],
    /// To the next joint, in metres. 0 for the last one.
    pub length_m: f32,
    /// How many vertices follow it, by their weights. 0 means that it moves nothing.
    pub weight: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Binding {
    /// The same skin as the body, so the surface goes on without a seam.
    Skin,
    /// A skin of its own. It bends, and hangs on the body by its first joint.
    OwnSkin,
    /// Hard parts on a joint. Nothing in it bends.
    Rigid,
    /// Only face shapes.
    Shapes,
    None,
}

/// One thing that was looked at in the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Module {
    /// `hand.L`, `tail.0`, `wing.R.0`
    pub id: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    pub status: Status,
    /// What a program may ask of it, such as `wrist`, `fingers`, `adaptiveGrip`, `chain`, `visemes` or `gaze`.
    pub offers: Vec<String>,
    pub binding: Binding,
    /// The node that it hangs on, and the module of that node if there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attached_to: Option<NodeRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attached_module: Option<String>,
    /// From the first joint to the tip.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joints: Vec<Joint>,
    /// Joints that are part of it and not of its chain, such as the fingers of a wing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<NodeRef>,
    /// The way along the chain, in the frame of its first joint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub along: Option<[f32; 3]>,
    /// How far each joint may turn away from its rest, in degrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_deg: Option<f32>,
    /// Channels and the shapes of the file that play them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shapes: BTreeMap<String, String>,
    pub evidence: Vec<String>,
    pub checks: Vec<Check>,
}

impl Module {
    pub fn is_on(&self) -> bool {
        matches!(self.status, Status::Supported | Status::Approximate)
    }
}

/// A place for something that is worn or held. What hangs there is hard. Cloth that bends is a garment and needs the joints of the body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Equipment {
    pub name: String,
    pub joint: NodeRef,
    #[serde(rename = "offsetM")]
    pub offset_m: [f32; 3],
    /// Free room around the place, in metres.
    #[serde(rename = "clearanceM")]
    pub clearance_m: f32,
    pub enabled: bool,
    /// Modules that are in its way.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_by: Vec<String>,
}

/// What a garment of a slot needs to fit this body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GarmentRule {
    pub slot: String,
    /// The garment has to name this in `openings` of its tag.
    pub needs_opening: String,
    pub because: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calibration {
    /// `standard`, `compact`, `massive` or `hunched`. Measured, or chosen by somebody.
    pub preset: String,
    pub chosen: bool,
    pub height_m: f32,
    /// Legs, arms, the head and the shoulders as parts of the height. 0 if the joints are not known.
    pub legs: f32,
    pub arms: f32,
    pub head: f32,
    pub shoulders: f32,
    /// How far the back leans forward, in degrees.
    pub lean_deg: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub version: u32,
    /// What wrote it.
    pub tool: String,
    /// Of the file that it was made from, with the files beside it.
    pub source_sha256: String,
    pub plan_id: String,
    pub calibration: Calibration,
    pub modules: Vec<Module>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub equipment: Vec<Equipment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub garment_rules: Vec<GarmentRule>,
    /// What this version cannot do with such a rig.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsupported: Vec<String>,
}

impl Manifest {
    /// The one in a tag. A newer version is not guessed at.
    pub fn from_tag(tag: &serde_json::Value) -> Result<Option<Self>, String> {
        let Some(found) = tag.get("modules").filter(|m| !m.is_null()) else { return Ok(None) };
        if found["version"] != VERSION {
            return Err(format!("modules have version {}, and this program reads version {VERSION}", found["version"]));
        }
        let manifest: Self = serde_json::from_value(found.clone()).map_err(|e| format!("modules: {e}"))?;
        manifest.validate()?;
        Ok(Some(manifest))
    }

    pub fn module(&self, id: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.id == id)
    }

    /// Whether the parts of it agree with each other. The file is not looked at.
    pub fn validate(&self) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        let mut owners: BTreeMap<usize, &str> = BTreeMap::new();
        for m in &self.modules {
            if !ids.insert(&m.id) {
                return Err(format!("modules: two are called {}", m.id));
            }
            for j in m.joints.iter().filter(|_| m.is_on()) {
                if let Some(other) = owners.insert(j.node.index, &m.id) {
                    return Err(format!("modules: {other} and {} both use {}", m.id, j.node.name));
                }
                if !j.rest_translation.iter().chain(&j.rest_rotation).chain([&j.length_m, &j.weight]).all(|v| v.is_finite()) {
                    return Err(format!("modules: {} has a number that is not finite", m.id));
                }
            }
        }
        for m in &self.modules {
            let up = |m: &Module| m.attached_module.as_deref().and_then(|id| self.module(id));
            if std::iter::successors(up(m), |m| up(m)).take(self.modules.len() + 1).count() > self.modules.len() {
                return Err(format!("modules: {} hangs on itself", m.id));
            }
        }
        Ok(())
    }

    /// The names by which poses and sockets reach the joints of the chains: `wing.L.0.2` is the third joint of the first left wing.
    pub fn joint_names(&self) -> impl Iterator<Item = (String, &str)> {
        let chains = self.modules.iter().filter(|m| m.is_on() && m.kind.is_chain());
        chains.flat_map(|m| m.joints.iter().enumerate().map(move |(i, j)| (format!("{}.{i}", m.id), j.node.name.as_str())))
    }

    /// Why a garment does not fit over what the body has. `openings` are those of its tag.
    pub fn refuses(&self, slot: &str, openings: &[String]) -> Option<String> {
        let rule = self.garment_rules.iter().find(|r| r.slot == slot && !openings.contains(&r.needs_opening))?;
        Some(format!(
            "the body has {}, and a garment for `{slot}` needs an opening for it. Use one whose tag has \"openings\": [\"{}\"], or turn {} off",
            rule.because, rule.needs_opening, rule.because
        ))
    }
}
