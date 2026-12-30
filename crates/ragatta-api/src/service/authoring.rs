//! Whole-object authoring operations. Scene objects use the same JSON as load_scene.
use super::*;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpsertLightReq {
    pub light: LightDef,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpsertCutReq {
    pub cut: CutDef,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct CloneCutReq {
    /// Omit to use the first free `<source>_<number>` id.
    pub new_id: Option<String>,
    /// Put it right behind the first one instead of at the end of the film.
    #[serde(default)]
    pub behind: bool,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct PatchCutReq {
    pub name: Option<String>,
    pub order: Option<u32>,
    pub duration_frames: Option<u32>,
    pub deterministic_seed: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpsertBoneTagReq {
    pub asset_id: String,
    pub tag: BoneTag,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ClonePlacementReq {
    pub id: String,
    /// Omit for the first free `<id>_<number>`.
    pub new_id: Option<String>,
    /// Where the copy stands, from the first one, in metres in the world (default [0.5, 0, 0]).
    pub offset: Option<[f32; 3]>,
    /// Also copy what every cut says about it: overrides and `placement_path` beats, moved by the same offset.
    #[serde(default)]
    pub with_cuts: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetRenderPassReq {
    /// pbr | cel | depth | mask
    #[schemars(with = "PhotoPass")]
    pub pass: String,
}

impl Service {
    /// Compact ordered cut list for shot selection without returning every anchor and beat.
    pub fn list_cuts(&self) -> ApiResult {
        self.find_cuts(Default::default())
    }

    /// Full authored definition of one cut, with the same path-conflict diagnostics as upsert_cut.
    pub fn inspect_cut(&self, id: &str) -> ApiResult {
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| ApiError::new(409, "noActiveScene", "load a scene first"))?;
        let cut = scene.cuts.iter().find(|cut| cut.id == id).ok_or_else(|| ApiError::new(404, "unknownCut", format!("no cut `{id}` in the active scene")))?;
        let print = take::freeze(&state, &cut.id).map_err(rejected)?.print;
        let takes = scene.takes.get(&cut.id);
        Ok(json!({
            "cut": cut,
            "warnings": beats::cut_warnings(&state, scene, cut),
            "fingerprint": change::fingerprint(&state, cut)?,
            "verticalFovDeg": { "start": cut.start.camera.vertical_fov_rad().to_degrees(), "end": cut.end.camera.vertical_fov_rad().to_degrees() },
            "ticks": notes::ticks(&cut.notes),
            "takes": takes.map(CutTakes::summary).unwrap_or_else(|| json!([])),
            // The take that has what the cut shows now.
            "savedAs": takes.and_then(|t| t.with(&print)),
        }))
    }

    /// Clone a complete cut without changing its source. The copy is ordered after the current last cut.
    pub fn clone_cut(&self, id: String, r: CloneCutReq) -> ApiResult {
        let _transition = self.transition.lock().unwrap();
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| ApiError::new(409, "noActiveScene", "load a scene first"))?;
        if !scene.cuts.iter().any(|cut| cut.id == id) {
            return Err(ApiError::new(404, "unknownCut", format!("no cut `{id}` in the active scene")));
        }
        if r.new_id.as_ref().is_some_and(|n| n.trim().is_empty()) {
            return Err(ApiError::bad("empty new_id"));
        }
        if let Some(taken) = r.new_id.as_ref().filter(|n| scene.cuts.iter().any(|cut| &cut.id == *n)) {
            return Err(ApiError::new(409, "conflict", format!("cut `{taken}` already exists")));
        }
        let cut = scene.cut_copy(&id, r.new_id).ok_or_else(|| ApiError::new(409, "conflict", "no cut order remains after the current last cut"))?;
        let new_id = cut.id.clone();
        let warnings = beats::cut_warnings(&state, scene, &cut);
        if r.behind {
            let mut with = scene.clone();
            with.cuts.push(cut.clone());
            let mut wanted: Vec<_> = scene.film().iter().map(|c| c.id.clone()).collect();
            let at = wanted.iter().position(|c| *c == id).expect("found above");
            wanted.insert(at + 1, new_id.clone());
            self.arrange_locked(&with, &wanted, vec![Diff::UpsertCut { cut }])?;
        } else {
            self.dispatch_locked(Diff::UpsertCut { cut })?;
        }
        let order = self.bus.state().active_scene().and_then(|s| s.cuts.iter().find(|c| c.id == new_id).map(|c| c.order));
        Ok(json!({ "cutId": new_id, "order": order, "warnings": warnings }))
    }

    /// Sparse metadata patch; anchor camera/placement edits remain on their dedicated operations.
    pub fn patch_cut(&self, id: String, r: PatchCutReq) -> ApiResult {
        if r.name.is_none() && r.order.is_none() && r.duration_frames.is_none() && r.deterministic_seed.is_none() {
            return Err(ApiError::bad("give name, order, duration_frames and/or deterministic_seed to patch"));
        }
        let _transition = self.transition.lock().unwrap();
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| ApiError::new(409, "noActiveScene", "load a scene first"))?;
        let mut cut = scene
            .cuts
            .iter()
            .find(|cut| cut.id == id)
            .cloned()
            .ok_or_else(|| ApiError::new(404, "unknownCut", format!("no cut `{id}` in the active scene")))?;
        if let Some(name) = r.name {
            cut.name = name;
        }
        if let Some(order) = r.order {
            if let Some(other) = scene.cuts.iter().find(|other| other.order == order && other.id != id) {
                return Err(ApiError::new(409, "conflict", format!("cut `{}` already has order {order}", other.id)));
            }
            cut.order = order;
        }
        if let Some(duration_frames) = r.duration_frames {
            cut.duration_frames = duration_frames;
        }
        if let Some(seed) = r.deterministic_seed {
            cut.deterministic_seed = seed;
        }
        self.dispatch_locked(Diff::UpsertCut { cut })?;
        let updated = self.bus.state();
        let scene = updated.active_scene().ok_or_else(|| ApiError::new(409, "noActiveScene", "load a scene first"))?;
        let cut = scene.cuts.iter().find(|candidate| candidate.id == id).expect("patched cut remains present");
        Ok(json!({ "cut": cut, "warnings": beats::cut_warnings(&updated, scene, cut) }))
    }

    pub fn upsert_light(&self, r: UpsertLightReq) -> ApiResult {
        let id = r.light.id.clone();
        if id.trim().is_empty() {
            return Err(ApiError::bad("light id is required"));
        }
        self.dispatch_with(|s| Ok(Diff::UpsertLight { scene_id: s.active_scene_id.clone().ok_or(ReconcileError::NoActiveScene)?, light: r.light }))?;
        Ok(json!({"lightId": id}))
    }

    pub fn remove_light(&self, id: String) -> ApiResult {
        self.dispatch_with(|s| Ok(Diff::RemoveLight { scene_id: s.active_scene_id.clone().ok_or(ReconcileError::NoActiveScene)?, light_id: id.clone() }))?;
        Ok(json!({"removed": id}))
    }

    pub fn upsert_cut(&self, r: UpsertCutReq) -> ApiResult {
        let id = r.cut.id.clone();
        if id.trim().is_empty() {
            return Err(ApiError::bad("cut id is required"));
        }
        let mut warnings = vec![];
        self.dispatch_with(|state| {
            let scene = state.active_scene().ok_or(ReconcileError::NoActiveScene)?;
            warnings = beats::path_warnings(scene, &r.cut, beats::PathScope::Cut);
            Ok(Diff::UpsertCut { cut: r.cut })
        })?;
        Ok(json!({"cutId": id, "warnings": warnings}))
    }

    pub fn remove_cut(&self, id: String) -> ApiResult {
        let mut takes = None;
        self.dispatch_with(|s| {
            takes = s.active_scene().and_then(|s| s.takes.get(&id).cloned());
            Ok(Diff::RemoveCut { cut_id: id.clone() })
        })?;
        let mut out = json!({"removed":id});
        if let Some(takes) = takes {
            // The pictures stay on the disk.
            out["takes"] = json!(takes.takes.len());
            out["photosKept"] = takes.takes.values().flat_map(|t| &t.photos).map(|p| p.path.clone()).collect();
        }
        Ok(out)
    }

    pub fn upsert_bone_tag(&self, r: UpsertBoneTagReq) -> ApiResult {
        if !matches!(r.tag.shape.as_str(), "sphere" | "cube" | "box") {
            return Err(ApiError::bad("tag shape must be sphere, cube or box"));
        }
        let id = r.tag.id.clone();
        self.dispatch(Diff::UpsertBoneTag { asset_id: r.asset_id, tag: r.tag })?;
        Ok(json!({"tagId":id}))
    }

    pub fn clone_placement(&self, r: ClonePlacementReq) -> ApiResult {
        let mut id = String::new();
        let mut left = vec![];
        let (offset, with_cuts) = (r.offset.unwrap_or([0.5, 0.0, 0.0]), r.with_cuts);
        self.dispatch_with(|s| {
            let scene = s.active_scene().ok_or(ReconcileError::NoActiveScene)?;
            let source = scene.placements.get(&r.id).ok_or_else(|| ReconcileError::UnknownPlacement(r.id.clone()))?;
            id = r.new_id.unwrap_or_else(|| (1..).map(|n| format!("{}_{n}", r.id)).find(|key| !scene.placements.contains_key(key)).expect("unbounded"));
            if id.trim().is_empty() {
                return Err(ReconcileError::Invalid("empty new_id".into()));
            }
            let placement = scene.placement_copy_at(source, id.clone(), offset);
            let mut diffs = vec![Diff::AddPlacement { scene_id: scene.id.clone(), placement }];
            if with_cuts {
                let (cuts, shared) = edit::copy_in_cuts(scene, &r.id, &id, offset);
                diffs.extend(cuts.into_iter().map(|cut| Diff::UpsertCut { cut }));
                left = shared;
            }
            Ok(Diff::Batch { diffs })
        })?;
        let mut out = json!({"placementId":id});
        if with_cuts {
            // Object clips and shared actions name the first one, and their places are the same for everyone.
            out["notCopied"] = json!(left);
        }
        Ok(out)
    }

    pub fn set_render_pass(&self, r: SetRenderPassReq) -> ApiResult {
        let pass = parse_enum("pass", &r.pass)?;
        self.dispatch(Diff::SetRenderPass { pass })?;
        Ok(json!({"renderPass":pass}))
    }

    pub fn undo(&self) -> ApiResult {
        Ok(json!({"changed":!self.dispatch(Diff::Undo)?.is_empty()}))
    }

    pub fn redo(&self) -> ApiResult {
        Ok(json!({"changed":!self.dispatch(Diff::Redo)?.is_empty()}))
    }
}
