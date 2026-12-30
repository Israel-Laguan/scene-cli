//! What a placement's score asks for and its model or scene cannot give.

use crate::character::drawn_nodes;
use il_teatrino_model::{rig::RigProfile, tag};
use ragatta_core::performance::{Score, held, look::Target, missing, named};
use ragatta_core::{AssetDef, AssetId, Placement};
use std::collections::{BTreeMap, BTreeSet};

/// The names that a model's tag and its shapes give to channels and joints.
fn names(doc: &gltf::Gltf, nodes: &[gltf::Node], shapes: &[String]) -> RigProfile {
    let scenes: Vec<_> = doc.scenes().take(1).filter_map(|s| s.extras().as_ref().map(|e| e.get().to_owned())).collect();
    let nodes: Vec<_> = nodes.iter().filter_map(|n| n.extras().as_ref().map(|e| e.get().to_owned())).collect();
    let found = tag::actor_tag(scenes.iter().map(String::as_str), nodes.iter().map(String::as_str));
    let mut names = found.and_then(|(_, _, value)| RigProfile::from_tag(&value)).unwrap_or_default();
    names.learn(shapes.iter().map(String::as_str));
    names
}

/// Why nothing is at a target, as the renderer looks for it.
fn lost(p: &Placement, target: &Target, library: &BTreeMap<AssetId, AssetDef>, all: &[Placement]) -> Option<String> {
    let holds = |q: &Placement| {
        let sockets = library.get(&q.asset_id).map(|a| &a.model_sockets).cloned().unwrap_or_default();
        held(q, &sockets).is_some_and(|id| all.iter().any(|o| o.id == id))
    };
    let of = |name: &String| named(name, all.iter());
    match target {
        Target::None | Target::Camera | Target::Point(_) => None,
        Target::Prop(None) => (!holds(p)).then(|| format!("`{}` holds nothing", p.id)),
        Target::Eyes(name) | Target::Prop(Some(name)) | Target::Object(name) => match of(name) {
            None => Some(format!("no single placement is `{name}`")),
            Some(q) if matches!(target, Target::Prop(_)) => (!holds(q)).then(|| format!("`{name}` holds nothing")),
            Some(q) => (q.id == p.id).then(|| format!("`{name}` cannot look at itself")),
        },
    }
}

/// One entry for each control without effect. Empty without a score, or if the model file cannot be read, which has a warning of
/// its own. `all` are the placements of the frame.
pub fn problems(p: &Placement, library: &BTreeMap<AssetId, AssetDef>, all: &[Placement]) -> Vec<String> {
    let (Some(acting), Some(asset)) = (&p.score, library.get(&p.asset_id)) else { return vec![] };
    if asset.source_uri.starts_with("builtin:") {
        return vec!["score: this is no model with a face or joints".into()];
    }
    let Ok(doc) = gltf::Gltf::open(&asset.source_uri) else { return vec![] };
    let nodes = drawn_nodes(&doc);
    let names = names(&doc, &nodes, &asset.morph_targets);
    let score = match Score::parse(&acting.data, &names) {
        Ok(score) => score,
        Err(e) => return vec![format!("score: {e}")],
    };
    let nodes: BTreeSet<_> = nodes.iter().filter_map(|n| n.name()).collect();
    // The head can have another name in this rig.
    let joint = |name: &str| nodes.contains(name) || asset.joint_nodes().get(name).is_some_and(|t| nodes.contains(t.node()));
    let mut out = missing(&score, &names, &asset.morph_targets, &joint);
    if score.grip().is_some() && acting.prop.is_none() {
        out.push("grip: score.prop names no placement, so the hands hold nothing".into());
    }
    let lost: BTreeSet<_> = score.targets().filter_map(|t| lost(p, t, library, all)).collect();
    out.extend(lost.into_iter().map(|e| format!("gaze target: {e}")));
    out
}
