//! Editing and inspecting the score of one actor, for the scene or for one cut (IT-SCORE-002 and 008, IT-CONTACT-002 and 004).
use super::*;
use ragatta_core::performance::edit::{self, Edit, Surroundings};
use ragatta_core::performance::grip::edit::{Block, Stand};
use ragatta_core::performance::{FPS, frame_at};

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct EditScoreReq {
    /// Id of the actor's placement, or a name that only one has.
    pub placement_id: String,
    /// Change what this cut shows, at both anchors. If omitted, the score of the scene, which cuts without their own follow.
    pub cut_id: Option<String>,
    /// Start with the score of this placement instead, as it is in the same cut or scene. Its prop is not copied.
    pub copy_from: Option<String>,
    /// Changes in their order, all of them or none: `[{"op": "expressions", "mix": {"happy": 0.6}, "frame": 30}, ...]`.
    #[serde(default)]
    pub edits: Vec<Edit>,
    /// With cut_id: `frame` counts the frames of the cut, not those of the score.
    #[serde(default)]
    pub cut_frames: bool,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct InspectScoreReq {
    /// Id of the actor's placement, or a name that only one has.
    pub placement_id: String,
    /// As this cut shows it. The score of the scene if omitted.
    pub cut_id: Option<String>,
    /// Frame of the score, 30 a second. With cut_id, a frame of the cut (default 0).
    pub frame: Option<f32>,
}

/// What a score is in a cut or in the scene.
struct Found {
    scene: SceneDoc,
    placement: Placement,
    cut: Option<CutDef>,
    score: Option<Acting>,
    /// Whether the cut has its own.
    own: bool,
}

fn find(state: &AppState, placement: &str, cut: Option<&str>) -> Result<Found, ApiError> {
    let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?.clone();
    let placement = scene.placement_named(placement).map_err(rejected)?.clone();
    let Some(cut) = cut else { return Ok(Found { score: placement.score.clone(), scene, placement, cut: None, own: false }) };
    let cut = scene.cut_named(cut).map_err(rejected)?.clone();
    let at = |a: &CutAnchor| a.placements.get(&placement.id).and_then(|o| o.score.clone());
    let (start, end) = (at(&cut.start), at(&cut.end));
    if start != end && cut.duration_frames > 1 {
        let why = "the cut has another score at its end than at its start. Give both anchors one with change_cut first";
        return Err(ApiError::new(409, "anchorsDiffer", why));
    }
    let own = start.is_some();
    Ok(Found { score: start.unwrap_or_else(|| placement.score.clone()), scene, placement, cut: Some(cut), own })
}

/// The frame of a score at a frame of the cut.
fn score_frame(score: Option<&Acting>, scene: &SceneDoc, frame: f32) -> f32 {
    frame_at(score.map_or(0., |s| s.time_sec) + frame / scene.fps.max(1) as f32)
}

/// The scene as the cut shows it at one of its frames, or as it is without a cut.
fn shown(state: &AppState, found: &Found, frame: f32) -> SceneDoc {
    let at = found.cut.as_ref().and_then(|cut| state_at(state, &cut.id, (frame.round() as u32).min(cut.duration_frames.max(1) - 1)).ok());
    at.and_then(|at| at.active_scene().cloned()).unwrap_or_else(|| found.scene.clone())
}

struct Scene<'a> {
    svc: &'a Service,
    state: &'a AppState,
    found: &'a Found,
}

impl Scene<'_> {
    /// The state in which a frame of this score shows, with only the actor and its prop drawn.
    fn at(&self, acting: &Acting, frame: f32) -> Result<AppState, String> {
        let mut state = self.state.clone();
        let (scene, id) = (&self.found.scene.id, &self.found.placement.id);
        let gone = || "the scene is gone".to_owned();
        let doc = state.scenes.get_mut(scene).ok_or_else(gone)?;
        let mut at = match &self.found.cut {
            None => {
                doc.placements.get_mut(id).ok_or_else(gone)?.score = Some(acting.clone());
                state.active_cut_id = None;
                state
            }
            Some(cut) => {
                let last = cut.duration_frames.max(1) - 1;
                let own = doc.cuts.iter_mut().find(|c| c.id == cut.id).ok_or_else(gone)?;
                for anchor in [&mut own.start, &mut own.end] {
                    anchor.placements.entry(id.clone()).or_default().score = Some(Some(acting.clone()));
                }
                let of_cut = ((frame / FPS - acting.time_sec) * doc.fps.max(1) as f32).round();
                if !(0. ..=last as f32).contains(&of_cut) {
                    return Err(format!("frame {frame} of the score is not in the cut `{}`, so the place of the prop is not known there", cut.id));
                }
                state_at(&state, &cut.id, of_cut as u32).map_err(|e| e.to_string())?
            }
        };
        for (key, p) in &mut at.scenes.get_mut(scene).ok_or_else(gone)?.placements {
            p.visible = key == id || acting.prop.as_ref() == Some(key);
            if let Some(score) = p.score.as_mut().filter(|_| key == id) {
                score.time_sec = frame / FPS;
            }
        }
        self.svc.dressed(at).map_err(|e| e.body["detail"].to_string())
    }

    fn observe(&self, acting: &Acting, frame: f32) -> Result<Vec<ragatta_capture::frame::PlacementObservation>, String> {
        self.svc.engine.observe(self.at(acting, frame)?, 64, 64).map_err(|e| e.to_string())
    }
}

impl Surroundings for Scene<'_> {
    fn stand(&self, now: &Acting, frame: f32) -> Result<Stand, String> {
        let all = self.observe(now, frame)?;
        let find = |id: &str| all.iter().find(|o| o.id == id);
        let prop = now.prop.as_deref().and_then(find).and_then(|o| o.stands);
        Ok(Stand { prop, arms: find(&self.found.placement.id).and_then(|o| o.arms.clone()) })
    }

    fn blocks(&self, prop: &str) -> Result<(String, Vec<Block>), String> {
        let scene = shown(self.state, self.found, 0.);
        let placement = scene.placements.get(prop).ok_or_else(|| format!("there is no placement `{prop}`"))?;
        let asset = self.state.library.get(&placement.asset_id).ok_or_else(|| format!("there is no asset `{}`", placement.asset_id))?;
        let scale = scene.world_transform(prop).map_or(placement.transform.scale, |t| t.scale);
        let name: String = asset.id.chars().map(|c| if c.is_ascii_alphanumeric() || "-_".contains(c) { c } else { '_' }).collect();
        Ok((format!("props/{name}.glb"), ragatta_capture::acting::prop_blocks(asset, scale)?))
    }
}

/// Moves the frame of an edit from the time of a cut to that of the score.
fn moved(edit: &Edit, to: impl Fn(f32) -> f32) -> Result<Edit, ApiError> {
    let mut v = json!(edit);
    if let Some(frame) = v["frame"].as_f64() {
        v["frame"] = json!(to(frame as f32));
    }
    serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
}

impl Service {
    fn not_played(&self, state: &AppState, found: &Found, score: Option<&Acting>, frame: f32) -> Vec<String> {
        let mut p = found.placement.clone();
        p.score = score.cloned();
        let all: Vec<_> = shown(state, found, frame).placements.into_values().collect();
        ragatta_capture::acting::problems(&p, &state.library, &all)
    }

    /// Changes the score of one actor as one undo step, or not at all.
    pub fn edit_score(&self, r: EditScoreReq) -> ApiResult {
        if r.edits.is_empty() && r.copy_from.is_none() {
            return Err(ApiError::bad("give edits, or copy_from"));
        }
        if r.cut_frames && r.cut_id.is_none() {
            return Err(ApiError::bad("cut_frames needs cut_id"));
        }
        let _transition = self.transition.lock().unwrap();
        let state = self.bus.state();
        let mut found = find(&state, &r.placement_id, r.cut_id.as_deref())?;
        if let Some(from) = &r.copy_from {
            let other = find(&state, from, r.cut_id.as_deref())?;
            let mut copy = other.score.ok_or_else(|| ApiError::bad(format!("`{from}` has no score")))?;
            // One prop has one holder, and each of the two has its own blinks.
            (copy.prop, copy.seed) = (None, found.score.as_ref().map_or(copy.seed, |s| s.seed));
            found.score = Some(copy);
        }
        let asset = state.library.get(&found.placement.asset_id).ok_or_else(|| rejected(ReconcileError::UnknownAsset(found.placement.asset_id.clone())))?;
        let names = ragatta_capture::acting::model_names(asset);
        let around = Scene { svc: self, state: &state, found: &found };
        let mut score = found.score.clone();
        for (i, change) in r.edits.iter().enumerate() {
            let mut change = if r.cut_frames { moved(change, |f| score_frame(score.as_ref(), &found.scene, f))? } else { change.clone() };
            if let Edit::AddProp { prop } = &mut change {
                *prop = found.scene.placement_named(prop).map_err(rejected)?.id.clone();
            }
            let refused = |e| ApiError::new(422, "rejected", json!({"edit": i, "message": e}));
            score = edit::edit(score.as_ref(), &names, &change, &around).map_err(refused)?;
        }
        if score != found.score || r.copy_from.is_some() {
            let diff = match found.cut.clone() {
                None => Diff::SetScore { scene_id: found.scene.id.clone(), placement_id: found.placement.id.clone(), score: score.clone() },
                Some(mut cut) => {
                    for anchor in [&mut cut.start, &mut cut.end] {
                        anchor.placements.entry(found.placement.id.clone()).or_default().score = Some(score.clone());
                    }
                    Diff::UpsertCut { cut }
                }
            };
            self.dispatch_locked(diff)?;
        }
        let missing = self.not_played(&state, &found, score.as_ref(), 0.);
        Ok(json!({"placementId": found.placement.id, "cutId": found.cut.map(|c| c.id), "score": score, "scoreNotPlayed": missing}))
    }

    /// What an actor's score has, what it does at a frame, and what cannot play. Changes nothing.
    pub fn inspect_score(&self, r: InspectScoreReq) -> ApiResult {
        let state = self.bus.state();
        let found = find(&state, &r.placement_id, r.cut_id.as_deref())?;
        let given = r.frame.unwrap_or(0.);
        if !(0. ..1e6).contains(&given) {
            return Err(ApiError::bad("frame must be 0 or more"));
        }
        let mut out = json!({"placementId": found.placement.id, "cutId": found.cut.as_ref().map(|c| &c.id),
            "from": if found.own { "cut" } else if found.score.is_some() { "scene" } else { "none" }, "score": found.score});
        let Some(acting) = &found.score else { return Ok(out) };
        let frame = if found.cut.is_some() { score_frame(found.score.as_ref(), &found.scene, given) } else { given };
        let names = state.library.get(&found.placement.asset_id).map(ragatta_capture::acting::model_names).unwrap_or_default();
        let score = Score::parse(&acting.data, &names).map_err(ApiError::bad)?;
        out["now"] = edit::inspect(&score, acting, frame);
        out["scoreNotPlayed"] = json!(self.not_played(&state, &found, Some(acting), given));
        if score.grip().is_some() && acting.prop.is_some() {
            let scene = Scene { svc: self, state: &state, found: &found };
            match scene.observe(acting, frame) {
                Ok(all) => {
                    let own = all.iter().find(|o| o.id == found.placement.id);
                    let prop = all.iter().find(|o| Some(&o.id) == acting.prop.as_ref()).and_then(|o| o.stands);
                    out["grip"] = json!({"prop": prop.map(|(at, turn)| json!({"position": at, "rotation": turn})),
                        "contacts": own.and_then(|o| o.contacts.clone()), "problems": own.map(|o| o.grip_problems.clone())});
                }
                Err(e) => out["grip"] = json!({"unavailable": e}),
            }
        }
        Ok(out)
    }
}
