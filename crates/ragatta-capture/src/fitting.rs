//! Which slot of a body a garment is for, from the tags of both files, and whether it really fits. The tags name the slot, the
//! variant and the regions. The joints and inverse binds of the files decide.

use crate::canonical::{ExtractedSkeleton, extract_skeleton};
use glam::Mat4;
use il_teatrino_model::tag::{self, IlTeatrinoTag};
use ragatta_core::assembly::IBM_TOLERANCE;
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

fn tags(path: &Path) -> Result<(Vec<IlTeatrinoTag>, Vec<String>), String> {
    let doc = gltf::Gltf::open(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let scenes = doc.scenes().filter_map(|s| s.extras().as_ref().and_then(|e| tag::parse_extras_json(e.get())));
    let nodes = doc.nodes().filter_map(|n| n.extras().as_ref().and_then(|e| tag::parse_extras_json(e.get())));
    Ok((scenes.chain(nodes).collect(), doc.nodes().filter_map(|n| n.name().map(str::to_owned)).collect()))
}

fn binds(skeleton: &ExtractedSkeleton) -> HashMap<&str, Mat4> {
    skeleton.inverse_bind_matrices.iter().filter_map(|(i, m)| Some((skeleton.nodes.get(*i)?.name.as_str(), *m))).collect()
}

/// What `garment` is on `body`, or why it does not fit.
pub fn fit(body: &Path, garment: &Path) -> Result<Fit, String> {
    let (of_body, nodes) = tags(body)?;
    let slots = of_body.into_iter().find_map(|t| if let IlTeatrinoTag::CanonicalHumanoid { skeleton, slots, .. } = t { Some((skeleton, slots)) } else { None });
    let (skeleton, slots) = slots.ok_or("the body has no tag that names its slots")?;
    let worn = tags(garment)?.0.into_iter().find_map(|t| match t {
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
    let (base, own) = (extract_skeleton(body)?, extract_skeleton(garment)?);
    let (base, own) = (binds(&base), binds(&own));
    if own.is_empty() {
        return Err("it has no skinned mesh".into());
    }
    let mut names: Vec<_> = own.keys().copied().collect();
    names.sort_unstable();
    for name in names {
        let bind = base.get(name).ok_or_else(|| format!("missing base joint `{name}`"))?;
        if !bind.abs_diff_eq(own[name], IBM_TOLERANCE) {
            return Err(format!("inverse bind pose mismatch on joint `{name}`: it was made for another body"));
        }
    }
    let (hides, unknown_regions) = regions.into_iter().partition(|r| nodes.iter().any(|n| n.strip_prefix("body_") == Some(r)));
    let variant = if variant.is_empty() { garment.file_stem().unwrap_or_default().to_string_lossy().into_owned() } else { variant };
    Ok(Fit { skeleton, slot, variant, hides, unknown_regions })
}
