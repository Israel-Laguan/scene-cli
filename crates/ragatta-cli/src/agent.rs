//! `status` and `mcp`: one scene behind the same `Service`. `status` has no renderer; `mcp` keeps one until the agent leaves.

use ragatta_api::{
    mcp::RagattaMcp,
    service::{ExportOtioReq, LoadSceneReq, RenderSequenceReq, RepairAdapter, Service, repair, rig},
};
use ragatta_capture::{CaptureRequest, CaptureResult, Capturer, RuntimeError};
use ragatta_core::{AppState, Diff};
use rmcp::ServiceExt;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(clap::Args)]
pub struct Files {
    /// Repeat to combine libraries; an id defined twice is an error.
    #[arg(long, default_value = "assets/library.json")]
    library: Vec<PathBuf>,
    /// Content-addressed store for imported GLBs.
    #[arg(long, default_value = ".ragatta/blobs")]
    blob_dir: PathBuf,
}

struct NoRenderer;

impl Capturer for NoRenderer {
    fn capture(&self, _: AppState, _: CaptureRequest) -> Result<CaptureResult, RuntimeError> {
        Err(RuntimeError::EngineUnavailable("status does not render".into()))
    }
    fn shutdown(&self) {}
}

fn load(svc: &Service, files: &Files, scene: Option<PathBuf>) -> Result<(), String> {
    let doc = ragatta_capture::character::libraries(&files.library)?;
    // Earlier imports first: a library entry with the same id replaces them.
    let mut assets = ragatta_capture::rebake::load_generated_library(&files.blob_dir).map_err(|e| e.to_string())?;
    assets.extend(doc.assets);
    for asset in assets {
        svc.dispatch(Diff::ImportAsset { asset }).map_err(|e| e.body.to_string())?;
    }
    for character in doc.characters {
        svc.dispatch(Diff::ImportCharacter { character }).map_err(|e| e.body.to_string())?;
    }
    if let Some(path) = scene {
        svc.load_scene(LoadSceneReq { path: Some(path.display().to_string()), scene: None }).map_err(|e| e.body.to_string())?;
    }
    Ok(())
}

pub fn status(files: &Files, scene: PathBuf) -> Result<serde_json::Value, String> {
    let svc = Service::new(NoRenderer, PathBuf::from("renders"), files.blob_dir.clone()).map_err(|e| e.to_string())?;
    load(&svc, files, Some(scene))?;
    svc.get_scene_summary().map_err(|e| e.body.to_string())
}

fn rig_options(path: Option<&Path>) -> Result<Option<serde_json::Value>, String> {
    let given = path.map(|p| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))).transpose()?;
    given.map(|b| serde_json::from_slice(&b).map_err(|e| format!("options: {e}"))).transpose()
}

pub fn rig_compare(source: &Path, repaired: &Path, module: &str, options: Option<&Path>) -> Result<serde_json::Value, String> {
    let report = repair::compare_by_hand(source, repaired, rig_options(options)?, module)?;
    let text = serde_json::to_value(&report).map_err(|e| e.to_string())?;
    if report.passed { Ok(text) } else { Err(text.to_string()) }
}

/// The plan for a rig, or the character that is made from one.
pub fn rig(model: &Path, options: Option<&Path>, json: bool, make: Option<(&str, &Path)>) -> Result<serde_json::Value, String> {
    use model_tools::modules::{Refused, Source, derive, inspect};
    let options = rig::options(rig_options(options)?)?;
    let Some((plan, out_dir)) = make else {
        let plan = inspect(&Source::read(model)?, &options)?;
        return if json { serde_json::to_value(plan).map_err(|e| e.to_string()) } else { Ok(rig::text(&plan).into()) };
    };
    let made = derive(model, &model_tools::glb_name(model)?, &options, plan).map_err(|e| match e {
        Refused::Stopped(plan) => rig::text(&plan),
        Refused::Stale(why) | Refused::Failed(why) => why,
    })?;
    let path = made.export.write(out_dir)?;
    Ok(serde_json::json!({"path": path, "planId": made.plan.plan_id, "converted": made.converted, "comparison": made.comparison, "repairs": made.plan.repairs}))
}

/// Draws every frame of all cuts in the order of the film, and writes a timeline of them.
pub fn film(
    files: &Files,
    scene: PathBuf,
    passes: &[String],
    out_dir: PathBuf,
    size: (Option<u32>, Option<u32>),
    from: Option<String>,
) -> Result<serde_json::Value, String> {
    let said = |e: ragatta_api::service::ApiError| e.body.to_string();
    let svc = Service::new(ragatta_runtime::CaptureEngine::spawn(24), out_dir, files.blob_dir.clone()).map_err(|e| e.to_string())?;
    let run = || -> Result<serde_json::Value, String> {
        load(&svc, files, Some(scene))?;
        let state = svc.bus.state();
        let scene = state.active_scene().ok_or("no active scene")?;
        let first = from.map(|name| scene.cut_named(&name).map(|c| c.id.clone())).transpose().map_err(|e| e.to_string())?;
        let cuts: Vec<_> = scene.film().into_iter().skip_while(|c| first.as_ref().is_some_and(|id| *id != c.id)).collect();
        if cuts.is_empty() {
            return Err("the scene has no cuts".into());
        }
        // One request draws a limited number of images.
        let step = (ragatta_api::service::MAX_SEQUENCE_IMAGES / passes.len().max(1) as u32).max(1);
        let mut frames = 0;
        for cut in &cuts {
            let last = cut.duration_frames.max(1) - 1;
            for from in (0..=last).step_by(step as usize) {
                let to = (from + step - 1).min(last);
                let own = (!passes.is_empty()).then(|| passes.to_vec());
                let r = RenderSequenceReq {
                    cut_id: cut.id.clone(),
                    passes: own,
                    from: Some(from),
                    to: Some(to),
                    width: size.0,
                    height: size.1,
                    out_dir: None,
                    record: true,
                };
                svc.render_sequence(r).map_err(said)?;
                eprintln!("{}: frames {from} to {to} of {last}", cut.id);
            }
            frames += last + 1;
        }
        let pass = passes.first().cloned();
        let mut out = svc.export_otio(ExportOtioReq { pass, ..Default::default() }).map_err(said)?;
        out["drawnCuts"] = serde_json::json!(cuts.iter().map(|c| &c.id).collect::<Vec<_>>());
        out["drawnFrames"] = frames.into();
        Ok(out)
    };
    let out = run();
    svc.shutdown();
    out
}

/// Serves MCP over stdin and stdout. Every change is logged to stderr, and to `log` if given, as one JSON object per line.
pub fn serve(files: &Files, scene: Option<PathBuf>, out_dir: PathBuf, log: Option<PathBuf>, repair: Option<(String, u64)>) -> Result<(), String> {
    let mut log = log.map(|p| std::fs::File::options().create(true).append(true).open(&p).map_err(|e| format!("{}: {e}", p.display()))).transpose()?;
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    let mut svc = Service::new(ragatta_runtime::CaptureEngine::spawn(24), out_dir, files.blob_dir.clone()).map_err(|e| e.to_string())?;
    if let Some((command, seconds)) = repair {
        let command = command.split_whitespace().map(str::to_owned).collect();
        svc = svc.with_repair_adapter(RepairAdapter { command, timeout: std::time::Duration::from_secs(seconds) });
    }
    let svc = Arc::new(svc);
    let result = load(&svc, files, scene).and_then(|()| {
        let mut events = svc.bus.subscribe();
        runtime.spawn(async move {
            use tokio::sync::broadcast::error::RecvError;
            loop {
                let line = match events.recv().await {
                    Ok(event) => serde_json::to_string(&event).unwrap_or_default(),
                    Err(RecvError::Lagged(n)) => format!(r#"{{"event":"lostLogLines","count":{n}}}"#),
                    Err(RecvError::Closed) => return,
                };
                eprintln!("{line}");
                if let Some(Err(e)) = log.as_mut().map(|f| writeln!(f, "{line}")) {
                    eprintln!("log file: {e}");
                    log = None;
                }
            }
        });
        runtime.block_on(async {
            let running = RagattaMcp::new(svc.clone()).serve(rmcp::transport::stdio()).await.map_err(|e| e.to_string())?;
            tokio::select! {
                r = running.waiting() => r.map(|_| ()).map_err(|e| e.to_string()),
                _ = tokio::signal::ctrl_c() => Ok(()),
            }
        })
    });
    svc.shutdown(); // join the render thread before exit (Vulkan teardown)
    if let Ok(true) = svc.file_status().map(|s| s["unsavedChanges"] == true) {
        eprintln!("the scene had changes that were not saved");
    }
    // Reading stdin cannot be cancelled, so do not wait for it.
    runtime.shutdown_background();
    result
}
