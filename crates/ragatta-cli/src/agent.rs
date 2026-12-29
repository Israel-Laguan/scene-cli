//! `status` and `mcp`: one scene behind the same `Service`. `status` has no renderer; `mcp` keeps one until the agent leaves.

use ragatta_api::{
    mcp::RagattaMcp,
    service::{LoadSceneReq, Service},
};
use ragatta_capture::{CaptureRequest, CaptureResult, Capturer, RuntimeError};
use ragatta_core::{AppState, Diff};
use rmcp::ServiceExt;
use std::io::Write;
use std::path::PathBuf;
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

/// Serves MCP over stdin and stdout. Every change is logged to stderr, and to `log` if given, as one JSON object per line.
pub fn serve(files: &Files, scene: Option<PathBuf>, out_dir: PathBuf, log: Option<PathBuf>) -> Result<(), String> {
    let mut log = log.map(|p| std::fs::File::options().create(true).append(true).open(&p).map_err(|e| format!("{}: {e}", p.display()))).transpose()?;
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    let svc = Arc::new(Service::new(ragatta_runtime::CaptureEngine::spawn(24), out_dir, files.blob_dir.clone()).map_err(|e| e.to_string())?);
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
