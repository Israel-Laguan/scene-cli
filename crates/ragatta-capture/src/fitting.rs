//! Which slot of a body a garment is for, from the tags of both files, and whether it really fits. The tags name the slot, the
//! variant and the regions. The joints and inverse binds of the files decide.

use crate::{canonical::load_gltf_with_buffers, character::drawn_nodes};
use glam::Mat4;
use il_teatrino_model::tag::{self, IlTeatrinoTag};
use ragatta_core::{assembly::IBM_TOLERANCE, modules::Manifest};
use serde::Serialize;
use std::{collections::HashMap, path::Path};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fit {
    pub skeleton: String,
    pub slot: String,
    pub variant: String,
    /// Meshes of the body that disappear under it.
    pub hides: Vec<String>,
    /// Regions that the garment names and the body does not have.
    pub unknown_regions: Vec<String>,
}

type Tags = (Vec<IlTeatrinoTag>, Vec<String>);

/// The tags and the node names of the scene that is drawn.
fn tags(doc: &gltf::Document) -> Tags {
    let nodes = drawn_nodes(doc);
    let scenes = doc.scenes().take(1).filter_map(|s| s.extras().as_ref().and_then(|e| tag::parse_extras_json(e.get())));
    let own = nodes.iter().filter_map(|n| n.extras().as_ref().and_then(|e| tag::parse_extras_json(e.get())));
    (scenes.chain(own).collect(), nodes.iter().filter_map(|n| n.name().map(str::to_owned)).collect())
}

/// Every joint of every skinned mesh that is drawn, with its inverse bind. Skins can share a joint and disagree about it.
fn binds(doc: &gltf::Document, buffers: &[Vec<u8>]) -> Result<Vec<(String, Mat4)>, String> {
    let mut out = vec![];
    for skin in drawn_nodes(doc).iter().filter(|n| n.mesh().is_some()).filter_map(|n| n.skin()) {
        let joints: Vec<_> = skin.joints().collect();
        let reader = skin.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
        // glTF takes identity where the file has none.
        let own = reader.read_inverse_bind_matrices().map(|all| all.map(|m| Mat4::from_cols_array_2d(&m)).collect::<Vec<_>>());
        let own = own.unwrap_or_else(|| vec![Mat4::IDENTITY; joints.len()]);
        if own.len() != joints.len() {
            return Err("joints and inverse binds differ in number".into());
        }
        for (joint, bind) in joints.iter().zip(own) {
            out.push((joint.name().ok_or("a joint has no name")?.to_owned(), bind));
        }
    }
    Ok(out)
}

/// The tags as they are written, those of the scene first.
fn raw_tags(doc: &gltf::Document) -> Vec<serde_json::Value> {
    let scenes = doc.scenes().take(1).filter_map(|s| s.extras().as_ref().and_then(|e| tag::tag_value(e.get())));
    scenes.chain(drawn_nodes(doc).iter().filter_map(|n| n.extras().as_ref().and_then(|e| tag::tag_value(e.get())))).collect()
}

fn modules(body: &gltf::Document) -> Result<Option<Manifest>, String> {
    raw_tags(body).iter().find(|t| t["kind"] == "canonical_humanoid" && !t["modules"].is_null()).map_or(Ok(None), Manifest::from_tag)
}

/// What a garment leaves open, such as `tail`. Only its own tag counts, and not that of a buckle on it.
fn openings(cloth: &gltf::Document) -> Vec<String> {
    raw_tags(cloth)
        .iter()
        .find(|t| t["kind"] == "garment")
        .into_iter()
        .flat_map(|t| t["openings"].as_array().into_iter().flatten())
        .filter_map(|v| Some(v.as_str()?.to_owned()))
        .collect()
}

/// What `garment` is on `body`, or why it does not fit.
pub fn fit(body: &Path, garment: &Path) -> Result<Fit, String> {
    let (body, body_data) = load_gltf_with_buffers(body)?;
    let (cloth, cloth_data) = load_gltf_with_buffers(garment)?;
    let (of_body, nodes) = tags(&body);
    let slots = of_body.into_iter().find_map(|t| if let IlTeatrinoTag::CanonicalHumanoid { skeleton, slots, .. } = t { Some((skeleton, slots)) } else { None });
    let (skeleton, slots) = slots.ok_or("the body has no tag that names its slots")?;
    let worn = tags(&cloth).0.into_iter().find_map(|t| match t {
        IlTeatrinoTag::Garment { skeleton, slot, variant, hide_body_regions } => Some((skeleton, slot, variant, hide_body_regions)),
        _ => None,
    });
    let (made_for, slot, variant, regions) = worn.ok_or("the file has no tag of a garment")?;
    if made_for != skeleton {
        return Err(format!("it is made for the skeleton `{made_for}`, and the body has `{skeleton}`"));
    }
    if !slots.contains(&slot) {
        return Err(format!("the body has no slot `{slot}`, only {}", if slots.is_empty() { "none".into() } else { slots.join(", ") }));
    }
    if let Some(why) = modules(&body)?.and_then(|m| m.refuses(&slot, &openings(&cloth))) {
        return Err(why);
    }
    let base: HashMap<_, _> = binds(&body, &body_data)?.into_iter().collect();
    let own = binds(&cloth, &cloth_data)?;
    if own.is_empty() {
        return Err("it has no skinned mesh".into());
    }
    for (name, own) in &own {
        let bind = base.get(name).ok_or_else(|| format!("missing base joint `{name}`"))?;
        if !bind.abs_diff_eq(*own, IBM_TOLERANCE) {
            return Err(format!("inverse bind pose mismatch on joint `{name}`: it was made for another body"));
        }
    }
    let (hides, unknown_regions) = regions.into_iter().partition(|r| nodes.iter().any(|n| n.strip_prefix("body_") == Some(r)));
    let variant = if variant.is_empty() { garment.file_stem().unwrap_or_default().to_string_lossy().into_owned() } else { variant };
    Ok(Fit { skeleton, slot, variant, hides, unknown_regions })
}
