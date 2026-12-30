//! What a placement's score asks for and its model or scene cannot give.

use il_teatrino_model::{rig::RigProfile, tag};
use ragatta_core::performance::{Score, look::Target, missing, named};
use ragatta_core::{AssetDef, Placement};
use std::collections::BTreeSet;

/// The names that a model's tag and its shapes give to channels and joints.
fn names(doc: &gltf::Gltf, shapes: &[String]) -> RigProfile {
    let scenes: Vec<_> = doc.scenes().filter_map(|s| s.extras().as_ref().map(|e| e.get().to_owned())).collect();
    let nodes: Vec<_> = doc.nodes().filter_map(|n| n.extras().as_ref().map(|e| e.get().to_owned())).collect();
    let found = tag::actor_tag(scenes.iter().map(String::as_str), nodes.iter().map(String::as_str));
    let mut names = found.and_then(|(_, _, value)| RigProfile::from_tag(&value)).unwrap_or_default();
    names.learn(shapes.iter().map(String::as_str));
    names
}

/// One entry for each control without effect. Empty without a score, or if the model file cannot be read, which has a warning of
/// its own.
pub fn problems<'a>(p: &Placement, asset: &AssetDef, all: impl Iterator<Item = &'a Placement> + Clone) -> Vec<String> {
    let Some(acting) = &p.score else { return vec![] };
    if asset.source_uri.starts_with("builtin:") {
        return vec!["score: this is no model with a face or joints".into()];
    }
    let Ok(doc) = gltf::Gltf::open(&asset.source_uri) else { return vec![] };
    let names = names(&doc, &asset.morph_targets);
    let score = match Score::parse(&acting.data, &names) {
        Ok(score) => score,
        Err(e) => return vec![format!("score: {e}")],
    };
    let nodes: BTreeSet<_> = doc.nodes().filter_map(|n| n.name().map(str::to_owned)).collect();
    // The head can have another name in this rig.
    let joint = |name: &str| nodes.contains(name) || asset.joint_nodes().get(name).is_some_and(|t| nodes.contains(t.node()));
    let mut out = missing(&score, &names, &asset.morph_targets, &joint);
    let targets: BTreeSet<_> = score.targets().filter_map(Target::name).collect();
    out.extend(targets.into_iter().filter(|n| named(n, all.clone()).is_none()).map(|n| format!("gaze target: no single placement is `{n}`")));
    out
}
