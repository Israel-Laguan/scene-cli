//! What a rig has besides the 17 controls, and an import that writes it into a copy of the model (#28).
use super::*;
use il_teatrino_model::modules::{Options, Plan, Stop};
use model_tools::modules::{Refused, Source, derive, inspect};
use ragatta_core::modules::{Module, Status};
use std::fmt::Write;

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct PlanRigReq {
    /// Server-local path to a .glb or .gltf file.
    pub path: String,
    /// What the file cannot say: `{body: {chest: "Spine2"}, modules: {"tail.0": {enabled, kind, joints, limitDeg, attachTo}}, equipment: {back: {enabled, joint, offsetM, clearanceM}}, calibration}`. Nodes go by name or as `#12`.
    pub options: Option<Value>,
}

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub struct ImportRig {
    /// From `plan_rig` with the same file and options.
    pub plan_id: String,
    /// The options of that plan.
    pub options: Option<Value>,
}

pub fn options(given: Option<Value>) -> Result<Options, String> {
    given.map_or(Ok(Options::default()), |v| serde_json::from_value(v).map_err(|e| format!("options: {e}")))
}

fn line(m: &Module) -> String {
    let status = match m.status {
        Status::Supported => "supported",
        Status::Approximate => "approximate",
        Status::Missing => "missing",
        Status::Ambiguous => "ambiguous",
        Status::Off => "off",
    };
    let failed: Vec<_> = m.checks.iter().filter(|c| !c.passed).map(|c| c.detail.as_str()).collect();
    let offers = if m.offers.is_empty() { "nothing".into() } else { m.offers.join(", ") };
    let why = if failed.is_empty() { m.evidence.join("; ") } else { failed.join("; ") };
    format!("{:<12} {status:<11} offers {offers}: {why}", m.id)
}

/// A plan as people read it.
pub fn text(plan: &Plan) -> String {
    let mut out = format!("plan {}, {}\n", plan.plan_id, if plan.ready { "ready" } else { "stopped" });
    plan.manifest.modules.iter().for_each(|m| _ = writeln!(out, "  {}", line(m)));
    for e in &plan.manifest.equipment {
        let blocked = if e.blocked_by.is_empty() { String::new() } else { format!(", {} start there", e.blocked_by.join(" and ")) };
        _ = writeln!(out, "  {:<12} {} on `{}`{blocked}", e.name, if e.enabled { "free" } else { "off" }, e.joint.name);
    }
    plan.manifest.garment_rules.iter().for_each(|r| _ = writeln!(out, "  a garment for `{}` needs an opening for the {}", r.slot, r.needs_opening));
    plan.stops.iter().for_each(|s: &Stop| _ = writeln!(out, "stopped: {}. {}", s.message, s.fix));
    plan.repairs
        .iter()
        .for_each(|r| _ = writeln!(out, "repair {} ({}): {}", r.module, r.route, r.failed.iter().map(|c| c.detail.as_str()).collect::<Vec<_>>().join("; ")));
    out
}

impl Service {
    /// Looks at a rig and says what an import would write. Changes nothing.
    pub fn plan_rig(&self, r: PlanRigReq) -> ApiResult {
        let options = options(r.options).map_err(ApiError::bad)?;
        let plan = Source::read(Path::new(&r.path)).and_then(|s| inspect(&s, &options)).map_err(ApiError::bad)?;
        let mut out = json!(plan);
        out["text"] = json!(text(&plan));
        Ok(out)
    }

    /// Makes the character of a plan below the store. Returns its path, and what was compared.
    pub(super) fn derive_rig(&self, path: &Path, rig: &ImportRig) -> Result<(PathBuf, Value), ApiError> {
        let options = options(rig.options.clone()).map_err(ApiError::bad)?;
        let name = format!("{}.glb", path.file_stem().unwrap_or_default().to_string_lossy());
        let made = derive(path, &name, &options, &rig.plan_id).map_err(|e| match e {
            Refused::Stale(why) => ApiError::new(409, "stalePlan", format!("{why}. Look at the new one with plan_rig")),
            Refused::Stopped(plan) => ApiError::new(422, "rigStopped", json!({"message": text(&plan), "stops": plan.stops, "repairs": plan.repairs})),
            Refused::Failed(why) => ApiError::new(422, "rigFailed", why),
        })?;
        let io = |e: std::io::Error| ApiError::new(500, "io", e.to_string());
        // Named by its plan and its bytes, so a folder that is there already is this one.
        let all: Vec<_> = made.export.files().iter().map(|(name, bytes)| (name, ragatta_capture::blob::sha256_hex(bytes))).collect();
        let folder = self.blobs.root().join("characters").join(format!("{}-{}", made.plan.plan_id, take::short(&json!(all))));
        if !folder.join(&name).is_file() {
            std::fs::create_dir_all(folder.parent().unwrap_or(&folder)).map_err(io)?;
            let draft = tempfile::Builder::new().prefix(".draft-").tempdir_in(self.blobs.root()).map_err(io)?;
            made.export.write(draft.path()).map_err(|e| ApiError::new(500, "io", e))?;
            // The draft goes away by itself if another import was faster.
            std::fs::rename(draft.path(), &folder).or_else(|e| if folder.join(&name).is_file() { Ok(()) } else { Err(e) }).map_err(io)?;
        }
        ragatta_capture::blob::keep_licences(path, &folder.join(&name)).map_err(io)?;
        let about = json!({"planId": made.plan.plan_id, "converted": made.converted, "comparison": made.comparison, "repairs": made.plan.repairs, "text": text(&made.plan)});
        Ok((folder.join(name), about))
    }
}
