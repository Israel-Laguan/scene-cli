//! What a model file has and can do, and the files beside a generated body (IT-ASSEMBLY-009 and 011).
use super::*;
use il_teatrino_model::Status;

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct InspectModelReq {
    /// An asset of the library. Give this or path.
    pub asset_id: Option<String>,
    /// Server-local path to a .glb or .gltf file.
    pub path: Option<String>,
    /// Also return the whole report with every mesh, joint, shape and channel.
    #[serde(default)]
    pub full: bool,
}

impl Service {
    /// The same report as the `inspect` command of the model tools.
    pub fn inspect_model(&self, r: InspectModelReq) -> ApiResult {
        let state = self.bus.state();
        let asset = r.asset_id.as_ref().map(|id| state.library.get(id).ok_or_else(|| rejected(ReconcileError::UnknownAsset(id.clone())))).transpose()?;
        let path = match (asset, &r.path) {
            (Some(a), None) if a.source_uri.starts_with("builtin:") => return Err(ApiError::bad("a built-in asset has no model file")),
            (Some(a), None) => PathBuf::from(&a.source_uri),
            (None, Some(path)) => PathBuf::from(path),
            _ => return Err(ApiError::bad("pass exactly one of `asset_id` or `path`")),
        };
        let bytes = std::fs::read(&path).map_err(|e| ApiError::bad(format!("{}: {e}", path.display())))?;
        let near = path.parent().unwrap_or(Path::new("."));
        // Only files that an import would take, so nothing outside of the model's folder. One that is refused does not hide the others.
        let inside = |uri: &str| Path::new(uri).components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
        let resolve = |uri: &str| inside(uri).then(|| std::fs::read(near.join(uri)).ok()).flatten();
        let report = il_teatrino_model::inspect(&bytes, &resolve).map_err(ApiError::bad)?;
        let verified: Vec<_> = report.capabilities.iter().filter(|(_, c)| c.status == Status::Verified).map(|(name, _)| *name).collect();
        let mut out = json!({"path": path, "assetId": r.asset_id, "kind": report.claim.kind, "passed": report.passed, "verified": verified,
            "problems": report.problems, "needsScene": report.needs_scene, "text": report.to_string()});
        if let Some(asset) = asset {
            // What only the library knows: which of the 17 controls the shared poses reach.
            let bound = asset.rig_profile.as_ref().map(|p| p.bones.keys().copied().collect::<Vec<_>>()).unwrap_or_default();
            let missing: Vec<_> = CanonicalBone::CORE_BONES.iter().filter(|b| !bound.contains(b)).map(|b| b.crosswalk_name()).collect();
            out["library"] = json!({"boundControls": CanonicalBone::CORE_BONES.len() - missing.len(), "missingControls": missing, "sockets": asset.model_sockets.keys().collect::<Vec<_>>()});
        }
        if r.full {
            out["report"] = json!(report);
        }
        // The files are beside the original, not beside the copy that an import keeps.
        out["package"] = ragatta_capture::package::find(&path).map_or(Value::Null, |p| {
            let bodies: Vec<_> = p.bodies.iter().map(|(quality, lod, path)| json!({"quality": quality, "lod": lod, "path": path})).collect();
            let garments: Vec<_> = p.garments.iter().map(|(slot, variant, path)| json!({"slot": slot, "variant": variant, "path": path})).collect();
            json!({"quality": p.quality, "lod": p.lod, "bodies": bodies, "garments": garments, "accessories": p.accessories, "props": p.props, "skins": p.skins})
        });
        Ok(out)
    }
}
