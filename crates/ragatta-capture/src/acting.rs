//! What a placement's score asks for and its model or scene cannot give.

use crate::character::drawn_nodes;
use il_teatrino_model::{rig::RigProfile, tag};
use ragatta_core::performance::grip::edit::Block;
use ragatta_core::performance::{Score, held, look::Target, missing, named};
use ragatta_core::{AssetDef, AssetId, Placement};
use std::collections::{BTreeMap, BTreeSet};

/// The names that a model's tag and its shapes give to channels and joints.
pub(crate) fn names(doc: &gltf::Gltf, nodes: &[gltf::Node], shapes: &[String]) -> RigProfile {
    let scenes: Vec<_> = doc.scenes().take(1).filter_map(|s| s.extras().as_ref().map(|e| e.get().to_owned())).collect();
    let nodes: Vec<_> = nodes.iter().filter_map(|n| n.extras().as_ref().map(|e| e.get().to_owned())).collect();
    let found = tag::actor_tag(scenes.iter().map(String::as_str), nodes.iter().map(String::as_str));
    let mut names = found.and_then(|(_, _, value)| RigProfile::from_tag(&value)).unwrap_or_default();
    names.learn(shapes.iter().map(String::as_str));
    names
}

/// The shapes of the model that is drawn. The renderer hides the nodes beside `sourceNode`.
fn shapes(doc: &gltf::Gltf, asset: &AssetDef) -> Vec<String> {
    let Some(source) = &asset.source_node else { return asset.morph_targets.clone() };
    let mut groups: Vec<Vec<gltf::Node>> = doc.scenes().next().into_iter().map(|s| s.nodes().collect()).collect();
    let mut meshes = BTreeSet::new();
    while let Some(mut group) = groups.pop() {
        if group.iter().any(|n| n.name() == Some(source)) {
            group.retain(|n| n.name() == Some(source));
        }
        meshes.extend(group.iter().filter_map(|n| n.mesh()).map(|m| m.index()));
        groups.extend(group.iter().map(|n| n.children().collect()));
    }
    crate::ingest::extract_morph_targets(doc, &meshes.into_iter().collect::<Vec<_>>())
}

/// The names of an asset's channels and joints. Those of a model without a tag if it has no file that can be read.
pub fn model_names(asset: &AssetDef) -> RigProfile {
    match gltf::Gltf::open(&asset.source_uri) {
        Ok(doc) => names(&doc, &drawn_nodes(&doc), &shapes(&doc, asset)),
        Err(_) => RigProfile::default(),
    }
}

/// The boxes that stand for a placement as a prop, the longest first, in metres from its position. `scale` is its own size.
pub fn prop_blocks(asset: &AssetDef, scale: [f32; 3]) -> Result<Vec<Block>, String> {
    let nowhere = || format!("asset `{}` has no mesh to hold", asset.id);
    let boxes: Vec<_> = match asset.source_uri.as_str() {
        "builtin:box" => vec![([0.5; 3], [0., 0.5, 0.])],
        uri if uri.starts_with("builtin:") => return Err(nowhere()),
        uri => {
            let bytes = std::fs::read(uri).map_err(|e| format!("{uri}: {e}"))?;
            let near = std::path::Path::new(uri).parent().unwrap_or(std::path::Path::new("."));
            // The files are those that the import accepted: none is outside of the model's folder.
            let known = crate::ingest::gltf_dependency_paths(std::path::Path::new(uri)).map_err(|e| e.to_string())?;
            let resolve = |name: &str| known.iter().find(|p| **p == near.join(name)).and_then(|p| std::fs::read(p).ok());
            il_teatrino_model::shelf::blocks(&bytes, &resolve).ok_or_else(nowhere)?.into_iter().map(|b| (b.half, b.at)).collect()
        }
    };
    let whole = |half: [f32; 3], at: [f32; 3]| {
        let half = std::array::from_fn(|i| half[i] * asset.unit_scale * scale[i].abs());
        (half, std::array::from_fn(|i| (at[i] * asset.unit_scale - asset.pivot[i]) * scale[i]))
    };
    let mut boxes: Vec<_> = boxes.into_iter().map(|(half, at)| whole(half, at)).collect();
    // A scale that is not the same everywhere can change which is the longest.
    let long = |b: &Block| b.0.into_iter().fold(0f32, f32::max);
    boxes.sort_by(|a, b| long(b).total_cmp(&long(a)));
    Ok(boxes)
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

/// The tracks of a placement's `faceClip` that move something and that no shape of its model plays.
pub fn face_problems(p: &Placement, scene: &ragatta_core::SceneDoc, asset: &AssetDef) -> Vec<String> {
    let Some(clip) = p.face_clip.as_ref().and_then(|f| scene.face(f).ok()) else { return vec![] };
    let Ok(doc) = gltf::Gltf::open(&asset.source_uri) else { return vec![] };
    let shapes = shapes(&doc, asset);
    let names = names(&doc, &drawn_nodes(&doc), &shapes);
    let plays = |track: &str| {
        shapes.iter().map(|shape| names.channel(shape)).any(|own| {
            // As `face_weight` finds them.
            own == track || ragatta_core::channels::base(own) == track || own == ragatta_core::channels::base(track)
        })
    };
    clip.face_tracks.iter().filter(|(name, track)| track.iter().any(|w| *w != 0.) && !plays(name)).map(|(name, _)| name.clone()).collect()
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
    let shapes = shapes(&doc, asset);
    let names = names(&doc, &nodes, &shapes);
    let score = match Score::parse(&acting.data, &names) {
        Ok(score) => score,
        Err(e) => return vec![format!("score: {e}")],
    };
    let nodes: BTreeSet<_> = nodes.iter().filter_map(|n| n.name()).collect();
    // The head can have another name in this rig.
    let joint = |name: &str| nodes.contains(name) || asset.joint_nodes().get(name).is_some_and(|t| nodes.contains(t.node()));
    let mut out = missing(&score, &names, &shapes, &joint);
    for (hand, bends) in &acting.bends {
        let side = usize::from(hand == "R");
        for finger in bends.fingers.keys() {
            let digit = ["thumb", "index", "middle", "ring", "little"].iter().position(|d| d == finger);
            let found = digit.and_then(|d| ragatta_core::performance::Names::finger(&names, side, d)).is_some_and(|all| all.iter().all(|n| joint(n)));
            if !found {
                out.push(format!("bends: the model has no joints for the {finger} of {hand}"));
            }
        }
        if bends.wrist.is_some() && !(joint(&format!("hand.{hand}")) && joint(&format!("forearm.{hand}"))) {
            out.push(format!("bends: the model has no joints for the wrist of {hand}"));
        }
    }
    if score.grip().is_some() && acting.prop.is_none() {
        out.push("grip: score.prop names no placement, so the hands hold nothing".into());
    }
    let lost: BTreeSet<_> = score.targets().filter_map(|t| lost(p, t, library, all)).collect();
    out.extend(lost.into_iter().map(|e| format!("gaze target: {e}")));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two boxes of which a scale makes the shorter one the longer, in a buffer whose name has a percent sign.
    #[test]
    fn blocks_are_sorted_as_they_stand_and_buffers_are_found_by_their_name() {
        let dir = tempfile::tempdir().unwrap();
        let halves = [[0.2f32, 0.01, 0.01], [0.01, 0.01, 0.1]];
        let mut bytes = vec![];
        for (half, x) in halves.iter().zip([0f32, 1.]) {
            for i in 0..8u8 {
                let corner: [f32; 3] = std::array::from_fn(|k| if i >> k & 1 == 1 { half[k] } else { -half[k] });
                bytes.extend([corner[0] + x, corner[1], corner[2]].iter().flat_map(|v| v.to_le_bytes()));
            }
        }
        std::fs::write(dir.path().join("bar%20mesh.bin"), &bytes).unwrap();
        let accessor = |i: usize| {
            let (h, x) = (halves[i], i as f32);
            serde_json::json!({"bufferView": i, "componentType": 5126, "count": 8, "type": "VEC3", "min": [x - h[0], -h[1], -h[2]], "max": [x + h[0], h[1], h[2]]})
        };
        let doc = serde_json::json!({"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0, 1]}], "nodes": [{"mesh": 0}, {"mesh": 1}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}, {"primitives": [{"attributes": {"POSITION": 1}}]}],
            "accessors": [accessor(0), accessor(1)], "buffers": [{"uri": "bar%2520mesh.bin", "byteLength": bytes.len()}],
            "bufferViews": [{"buffer": 0, "byteLength": 96}, {"buffer": 0, "byteOffset": 96, "byteLength": 96}]});
        let path = dir.path().join("bar.gltf");
        std::fs::write(&path, doc.to_string()).unwrap();
        let asset: AssetDef = serde_json::from_value(serde_json::json!({"id": "B", "name": "b", "sourceUri": path})).unwrap();
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
        let blocks = prop_blocks(&asset, [1.; 3]).unwrap();
        assert!(blocks.len() == 2 && near(blocks[0].0, halves[0]) && near(blocks[1].0, halves[1]), "{blocks:?}");
        let blocks = prop_blocks(&asset, [0.1, 1., 10.]).unwrap();
        assert!(near(blocks[0].0, [0.001, 0.01, 1.]) && near(blocks[1].0, [0.02, 0.01, 0.1]), "{blocks:?}");
    }
}
