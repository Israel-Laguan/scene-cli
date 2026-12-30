//! Several settings of a cut at once, and settings of one cut for others (IT-STAGE-005 and 016).
use super::*;

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ChangeCutReq {
    /// Only what changes, in the JSON form of a cut: `{name?, durationFrames?, deterministicSeed?, zoom?, notes?, labels?, beats?,
    /// start?, end?, both?}`. An anchor has `camera` (also with `verticalFovDeg`), `placements` by id or unique name, and `lights`.
    /// `null` takes a value from the scene again.
    pub changes: Value,
    /// The `fingerprint` that `inspect_cut` gave. The change is refused if the cut shows something else by now.
    pub expect: Option<String>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct SpreadCutReq {
    /// Names of settings: `{"cut":["zoom"],"camera":["rollDeg"],"placements":{"actor":["poseOrAnim"]},"lights":{"key":["intensity"]}}`.
    pub settings: Value,
    /// Ids or unique names of the cuts that get them. All others if omitted.
    pub to: Option<Vec<String>>,
    /// The code from the call before. Without it, nothing is changed.
    pub confirm: Option<String>,
}

/// Stands for all that a cut shows and sets. Its name, notes, labels and place do not count.
pub(super) fn fingerprint(state: &AppState, cut: &CutDef) -> Result<String, ApiError> {
    let frozen = take::freeze(state, &cut.id).map_err(rejected)?;
    Ok(take::short(&json!([frozen.print, frozen.cut])))
}

impl Service {
    /// All changes together or none, as one undo step.
    pub fn change_cut(&self, id: String, r: ChangeCutReq) -> ApiResult {
        let _transition = self.transition.lock().unwrap();
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        let cut = scene.cut_named(&id).map_err(rejected)?;
        if let Some(expected) = r.expect {
            let now = fingerprint(&state, cut)?;
            if now != expected {
                return Err(ApiError::new(
                    409,
                    "cutChanged",
                    format!("the cut changed since: its fingerprint is {now} and not {expected}. Read it again with inspect_cut"),
                ));
            }
        }
        let new = edit::change(scene, cut, &r.changes).map_err(rejected)?;
        let id = cut.id.clone();
        // The same cut again records no undo step and keeps redo.
        if new != *cut {
            self.dispatch_locked(Diff::UpsertCut { cut: new })?;
        }
        self.inspect_cut(&id)
    }

    /// First a list of everything that would change, with a code. With the code, all of it as one undo step.
    pub fn spread_cut(&self, id: String, r: SpreadCutReq) -> ApiResult {
        let _transition = self.transition.lock().unwrap();
        let state = self.bus.state();
        let scene = state.active_scene().ok_or_else(|| rejected(ReconcileError::NoActiveScene))?;
        let from = scene.cut_named(&id).map_err(rejected)?;
        let mut to: Vec<&CutDef> = scene.film().into_iter().filter(|c| c.id != from.id).collect();
        if let Some(names) = &r.to {
            let mut wanted = std::collections::BTreeSet::new();
            for name in names {
                let cut = scene.cut_named(name).map_err(rejected)?;
                if cut.id == from.id {
                    return Err(ApiError::bad(format!("`{name}` is the cut that the settings come from")));
                }
                wanted.insert(&cut.id);
            }
            to.retain(|c| wanted.contains(&c.id));
        }
        if to.is_empty() {
            return Err(ApiError::bad("there is no other cut"));
        }
        let (cuts, rows) = edit::spread(scene, from, &r.settings, &to).map_err(rejected)?;
        let before = std::iter::once(&from)
            .chain(&to)
            .map(|c| Ok(json!([c.id, fingerprint(&state, c)?, c.name, c.notes, c.labels])))
            .collect::<Result<Vec<_>, ApiError>>()?;
        let code = take::short(&json!([r.settings, before, rows]));
        let changed: Vec<_> = cuts.iter().map(|c| c.id.clone()).collect();
        let Some(confirm) = r.confirm else {
            return Ok(json!({"changes": rows, "cutIds": changed, "done": false, "confirm": code}));
        };
        if confirm != code {
            return Err(ApiError::new(
                409,
                "cutChanged",
                "something changed since the list, or the code is for another one. Make the list again and use its code",
            ));
        }
        if !cuts.is_empty() {
            self.dispatch_locked(Diff::Batch { diffs: cuts.into_iter().map(|cut| Diff::UpsertCut { cut }).collect() })?;
        }
        Ok(json!({"changes": rows, "cutIds": changed, "done": true}))
    }
}
