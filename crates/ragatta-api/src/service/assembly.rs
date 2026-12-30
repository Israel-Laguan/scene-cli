//! Character assemblies (T-069): reusable library definitions with slot variants, chosen per placement.
//! All three ops go through `Diff`s, so they are validated (provenance, licence allowlist) and undoable.

use super::{ApiError, ApiResult, Service};
use ragatta_capture::fitting::fit;
use ragatta_core::{
    Diff, ReconcileError,
    assembly::{CharacterAssemblyDef, Component, Provenance},
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::path::Path;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetAssemblyChoiceReq {
    /// Assembly slot (or material slot) to change.
    pub slot: String,
    /// Variant id to wear in that slot.
    pub variant: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetLicenseAllowlistReq {
    /// SPDX-style ids an assembly component may use. Replaces the active scene's list.
    pub licenses: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FitGarmentsReq {
    /// Garment files (.glb or .gltf) made for the body of this asset. Their tags name the slot and the variant.
    pub garments: Vec<String>,
    /// `{ author, sourceUrl, version, license }` of all of them.
    pub provenance: serde_json::Value,
}

impl Service {
    /// Adds garments to the assembly of an asset, in the slots that the tags of both files name. All fit, or nothing changes.
    pub fn fit_garments(&self, asset_id: String, r: FitGarmentsReq) -> ApiResult {
        if r.garments.is_empty() {
            return Err(ApiError::bad("garments is empty"));
        }
        let provenance: Provenance = serde_json::from_value(r.provenance).map_err(|e| ApiError::bad(format!("provenance: {e}")))?;
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| super::rejected(ReconcileError::NoActiveScene))?;
        let asset = state.library.get(&asset_id).ok_or_else(|| super::rejected(ReconcileError::UnknownAsset(asset_id.clone())))?;
        let before = scene.assembly(asset).cloned();
        let mut assembly = before.clone().unwrap_or_default();
        let mut fits = vec![];
        for path in &r.garments {
            let bad = |e: String| ApiError::bad(format!("garment `{path}`: {e}"));
            let path = Path::new(path).canonicalize().map_err(|e| bad(e.to_string()))?;
            let found = fit(Path::new(&asset.source_uri), &path).map_err(bad)?;
            if assembly.skeleton.is_empty() {
                assembly.skeleton.clone_from(&found.skeleton);
            }
            let part = Component::Skin { source_uri: path.display().to_string(), provenance: provenance.clone(), hide_regions: vec![] };
            assembly.slots.entry(found.slot.clone()).or_default().variants.insert(found.variant.clone(), part);
            fits.push(found);
        }
        self.dispatch_with(|state| {
            let now = state.active_scene().zip(state.library.get(&asset_id));
            let same = now.is_some_and(|(s, a)| {
                s.id == scene.id && (&a.source_uri, &a.content_hash) == (&asset.source_uri, &asset.content_hash) && s.assembly(a) == before.as_ref()
            });
            if !same {
                return Err(ReconcileError::Invalid(format!(
                    "the scene, the body or the assembly of `{asset_id}` changed while the garments were checked; try again"
                )));
            }
            Ok(Diff::UpsertAssembly { asset_id: asset_id.clone(), assembly: assembly.clone() })
        })?;
        Ok(json!({ "assetId": asset_id, "fits": fits, "assembly": assembly }))
    }

    pub fn upsert_assembly(&self, asset_id: String, assembly: serde_json::Value) -> ApiResult {
        let mut assembly: CharacterAssemblyDef = serde_json::from_value(assembly).map_err(|e| ApiError::bad(format!("assembly: {e}")))?;
        // Admit each garment as a model before the assembly (and later an export) can point at it.
        for uri in assembly.skin_uris_mut() {
            ragatta_capture::ingest::inspect_gltf(std::path::Path::new(uri.as_str())).map_err(|e| ApiError::bad(format!("assembly garment `{uri}`: {e}")))?;
        }
        self.dispatch_with(|_| Ok(Diff::UpsertAssembly { asset_id: asset_id.clone(), assembly: assembly.clone() }))?;
        Ok(json!({ "assetId": asset_id, "assembly": assembly }))
    }

    pub fn set_assembly_choice(&self, placement_id: String, r: SetAssemblyChoiceReq) -> ApiResult {
        self.dispatch_with(|state| {
            let scene_id = state.active_scene_id.clone().ok_or(ReconcileError::NoActiveScene)?;
            Ok(Diff::SetAssemblyChoice { scene_id, placement_id: placement_id.clone(), slot: r.slot.clone(), variant: r.variant.clone() })
        })?;
        Ok(json!({ "placementId": placement_id, "slot": r.slot, "variant": r.variant }))
    }

    pub fn set_license_allowlist(&self, r: SetLicenseAllowlistReq) -> ApiResult {
        self.dispatch_with(|state| {
            let scene_id = state.active_scene_id.clone().ok_or(ReconcileError::NoActiveScene)?;
            Ok(Diff::SetLicenseAllowlist { scene_id, licenses: r.licenses.clone() })
        })?;
        Ok(json!({ "licenses": r.licenses }))
    }
}
