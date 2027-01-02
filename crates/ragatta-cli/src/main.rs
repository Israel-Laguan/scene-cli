//! `scene-cli`: one-off pictures and scene status from the command line, or an MCP server that an agent drives.
//! Every mutation goes through `History`/`reconcile()`.

mod agent;

use clap::{Parser, Subcommand};
use ragatta_capture::{blob::BlobStore, character::dress};
use ragatta_core::{AppState, CutAnchorMode, Diff, History, RenderPassMode, load_libraries, load_scene_file, state_at, state_at_anchor};
use ragatta_runtime::{CaptureEngine, CaptureRequest};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(version, name = "scene-cli", about = "Direct 3D scenes from JSON files or through MCP")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Print what a scene holds and which of its files or keyframes no longer fit. Draws nothing.
    Status {
        #[command(flatten)]
        files: agent::Files,
        #[arg(long)]
        scene: PathBuf,
    },
    /// Serve MCP over stdin and stdout until the agent disconnects. Logs go to stderr.
    Mcp {
        #[command(flatten)]
        files: agent::Files,
        /// Scene to load at startup.
        #[arg(long)]
        scene: Option<PathBuf>,
        /// Also append the log to this file.
        #[arg(long)]
        log: Option<PathBuf>,
        /// Directory that pictures are confined to.
        #[arg(long, default_value = "renders")]
        out_dir: PathBuf,
        /// Force Mesa llvmpipe (Lavapipe) for byte-identical output across machines.
        #[arg(long)]
        software: bool,
        /// The program that may repair rigs, with its arguments, split at spaces. See docs/rig-repair.md. Without it, nothing is started.
        #[arg(long)]
        repair_command: Option<String>,
        /// Seconds that a repair may take.
        #[arg(long, default_value_t = 120)]
        repair_timeout: u64,
    },
    /// Upgrade a library and optional scene into a new directory. Source files are preserved.
    Upgrade {
        #[arg(long, default_value = "assets/library.json")]
        library: Vec<PathBuf>,
        #[arg(long)]
        scene: Option<PathBuf>,
        #[arg(long)]
        out_dir: PathBuf,
    },
    /// Capture one deterministic photo.
    Photo {
        #[command(flatten)]
        args: PhotoArgs,
        /// Force Mesa llvmpipe (Lavapipe) for byte-identical output across machines.
        #[arg(long)]
        software: bool,
    },
    /// Say what the rig of a model has: hands, tails, wings, face and places for equipment. With `--plan`, write a copy of the
    /// model with that in its tag. The model itself is never changed.
    Rig {
        /// A .glb or .gltf file.
        model: PathBuf,
        /// A JSON file with what the model cannot say, see docs/rig-modules.md.
        #[arg(long)]
        options: Option<PathBuf>,
        /// Print the whole plan as JSON.
        #[arg(long)]
        json: bool,
        /// The id of the plan that was printed for the same model and options.
        #[arg(long, requires = "out_dir")]
        plan: Option<String>,
        #[arg(long, requires = "plan")]
        out_dir: Option<PathBuf>,
    },
    /// Compare a model that was repaired by hand with its source, as a repair program's result is compared. Fails if anything but the
    /// module changed, or if the module still fails its checks.
    RigCompare {
        source: PathBuf,
        repaired: PathBuf,
        /// The module of the repair request, such as `wing.L.0`.
        #[arg(long)]
        module: String,
        /// The options of the plan.
        #[arg(long)]
        options: Option<PathBuf>,
    },
    /// Print the NOTICE "Third-party assets" credit lines generated from the library's attribution fields.
    Notice {
        /// Repeat to combine libraries; an id defined twice is an error.
        #[arg(long, default_value = "assets/library.json")]
        library: Vec<PathBuf>,
    },
    /// Capture many photos in one process: one `photo` argument line per line of the jobs file,
    /// sharing a single warm renderer (no per-photo Bevy startup).
    Batch {
        /// Text file, one job per line, same flags as `photo` (whitespace-separated, no quoting; `#` starts a comment).
        jobs: PathBuf,
        #[arg(long)]
        software: bool,
    },
    /// Capture every cut (start and end anchors) of a scene in one process, one warm renderer.
    /// Files: `<out-dir>/<CUT>-<start|end>-<pass>.png`.
    Cuts {
        /// Repeat to combine libraries; an id defined twice is an error.
        #[arg(long, default_value = "assets/library.json")]
        library: Vec<PathBuf>,
        /// Where earlier imports are remembered. A model that the scene uses and no library has comes from there.
        #[arg(long, default_value = ".ragatta/blobs")]
        blob_dir: PathBuf,
        #[arg(long)]
        scene: PathBuf,
        /// One or more of pbr | mask (repeat the flag); default: the scene's renderPass.
        #[arg(long = "pass")]
        passes: Vec<String>,
        #[arg(long)]
        out_dir: PathBuf,
        /// Default: the scene's renderWidth/renderHeight.
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        height: Option<u32>,
        #[arg(long)]
        software: bool,
        /// Also write `contact-sheet.png` + `contact-sheet.html` (first --pass, every cut, start | end).
        #[arg(long)]
        sheet: bool,
    },
    /// Render all cuts in the order of the film, with a record of the frames and an OpenTimelineIO file. `tools/rendering/encode.py`
    /// makes a video of it.
    Film {
        #[command(flatten)]
        files: agent::Files,
        #[arg(long)]
        scene: PathBuf,
        /// Start with this cut, by its id or unique name.
        #[arg(long, allow_hyphen_values = true)]
        from: Option<String>,
        /// One or more of pbr | cel | depth | mask (repeat the flag); default: the scene's renderPass. The timeline has the first.
        #[arg(long = "pass")]
        passes: Vec<String>,
        /// Files: `sequence-<CUT>/<CUT>-<frame, 5 digits>-<pass>.png` and `<SCENE>-<number>.otio`.
        #[arg(long)]
        out_dir: PathBuf,
        /// Default: the scene's renderWidth/renderHeight.
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        height: Option<u32>,
        #[arg(long)]
        software: bool,
    },
    /// Render the frames of one cut, interpolated between its start and end anchors, in one process with one warm renderer.
    /// Frame 0 is the start anchor and the last frame the end anchor. Files: `<out-dir>/<CUT>-<frame, 5 digits>-<pass>.png`.
    Sequence {
        /// Repeat to combine libraries; an id defined twice is an error.
        #[arg(long, default_value = "assets/library.json")]
        library: Vec<PathBuf>,
        /// Where earlier imports are remembered. A model that the scene uses and no library has comes from there.
        #[arg(long, default_value = ".ragatta/blobs")]
        blob_dir: PathBuf,
        #[arg(long)]
        scene: PathBuf,
        /// Cut id to render.
        #[arg(long, allow_hyphen_values = true)]
        cut: String,
        /// One or more of pbr | cel | depth | mask (repeat the flag); default: the scene's renderPass.
        #[arg(long = "pass")]
        passes: Vec<String>,
        #[arg(long)]
        out_dir: PathBuf,
        /// First frame to render (default 0).
        #[arg(long)]
        from: Option<u32>,
        /// Last frame to render, inclusive (default: the cut's last frame).
        #[arg(long)]
        to: Option<u32>,
        /// Default: the scene's renderWidth/renderHeight.
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        height: Option<u32>,
        #[arg(long)]
        software: bool,
    },
}

#[derive(Parser)]
struct PhotoArgs {
    /// Repeat to combine libraries; an id defined twice is an error.
    #[arg(long, default_value = "assets/library.json")]
    library: Vec<PathBuf>,
    /// Where earlier imports are remembered. A model that the scene uses and no library has comes from there.
    #[arg(long, default_value = ".ragatta/blobs")]
    blob_dir: PathBuf,
    #[arg(long)]
    scene: PathBuf,
    /// Jump to a cut before applying camera overrides.
    #[arg(long)]
    cut: Option<String>,
    #[arg(long, value_enum, default_value = "start")]
    anchor: Anchor,
    /// Camera position `x,y,z`.
    #[arg(long, value_parser = vec3, allow_hyphen_values = true)]
    pos: Option<[f32; 3]>,
    /// Camera look-at target `x,y,z`.
    #[arg(long, value_parser = vec3, allow_hyphen_values = true)]
    target: Option<[f32; 3]>,
    #[arg(long)]
    focal: Option<f32>,
    #[arg(long, allow_hyphen_values = true)]
    roll: Option<f32>,
    /// pbr | cel | depth | mask (default: the scene's renderPass)
    #[arg(long)]
    pass: Option<String>,
    /// Default: the scene's renderWidth/renderHeight.
    #[arg(long)]
    width: Option<u32>,
    #[arg(long)]
    height: Option<u32>,
    #[arg(long)]
    out: PathBuf,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum Anchor {
    Start,
    End,
}

fn vec3(s: &str) -> Result<[f32; 3], String> {
    let v: Vec<f32> = s.split(',').map(|p| p.trim().parse::<f32>().map_err(|e| e.to_string())).collect::<Result<_, _>>()?;
    v.try_into().map_err(|_| "expected x,y,z".to_string())
}

/// Library + scene loaded into a fresh `AppState` through `reconcile`, plus the store that its clothes are compiled into.
fn load_state(library: &[PathBuf], blob_dir: &std::path::Path, scene: &std::path::Path) -> Result<(AppState, BlobStore), String> {
    let mut state = AppState::default();
    let doc = load_scene_file(scene).map_err(|e| e.to_string())?;
    let library = ragatta_capture::character::libraries_for(library, blob_dir, &doc)?;
    for asset in library.assets {
        state = ragatta_core::reconcile(&state, Diff::ImportAsset { asset }).map_err(|e| e.to_string())?.0;
    }
    for character in library.characters {
        state = ragatta_core::reconcile(&state, Diff::ImportCharacter { character }).map_err(|e| e.to_string())?.0;
    }
    state = ragatta_core::reconcile(&state, Diff::LoadScene { scene: doc }).map_err(|e| e.to_string())?.0;
    let blobs = BlobStore::open(blob_dir).map_err(|e| e.to_string())?;
    ragatta_capture::character::prepare(&mut state, &blobs).map_err(|e| e.to_string())?;
    Ok((state, blobs))
}

/// The scene's `(fps, width, height)`.
fn dims(state: &AppState) -> Result<(u32, u32, u32), String> {
    state.active_scene().map(|s| (s.fps, s.render_width, s.render_height)).ok_or_else(|| "no active scene".into())
}

/// Ids become file names: they must be a single path component so they cannot escape the output directory.
fn single_component(id: &str) -> Result<(), String> {
    let mut parts = std::path::Path::new(id).components();
    match (parts.next(), parts.next()) {
        (Some(std::path::Component::Normal(_)), None) => Ok(()),
        _ => Err(format!("cut id `{id}` must be a single file name component")),
    }
}

fn parse_pass(p: &str) -> Result<RenderPassMode, String> {
    serde_json::from_value(serde_json::Value::String(p.to_string())).map_err(|e| format!("--pass: {e}"))
}

/// Build the `AppState` and capture request for one photo; every mutation goes through `History`.
fn prepare(a: PhotoArgs) -> Result<(AppState, CaptureRequest, u32), String> {
    let PhotoArgs { library, blob_dir, scene, cut, anchor, pos, target, focal, roll, pass, width, height, out } = a;
    let (mut state, blobs) = load_state(&library, &blob_dir, &scene)?;
    let (fps, w, h) = dims(&state)?;
    let mut history = History::default();
    let mut apply = |state: &mut AppState, diff: Diff| -> Result<(), String> {
        *state = history.apply(state, diff).map_err(|e| e.to_string())?.0;
        Ok(())
    };
    if let Some(cut_id) = cut {
        let anchor = match anchor {
            Anchor::Start => CutAnchorMode::Start,
            Anchor::End => CutAnchorMode::End,
        };
        state = state_at_anchor(&state, &cut_id, anchor).and_then(|at| dress(at, &blobs)).map_err(|e| e.to_string())?;
    }
    let mut camera = state.active_camera.clone();
    camera.pos = pos.unwrap_or(camera.pos);
    camera.target = target.unwrap_or(camera.target);
    camera.focal_length_mm = focal.unwrap_or(camera.focal_length_mm);
    camera.roll_deg = roll.unwrap_or(camera.roll_deg);
    if camera != state.active_camera {
        // The moments of the cut have its own camera.
        state.moments.clear();
    }
    apply(&mut state, Diff::SetActiveCamera { camera })?;
    let pass = match pass {
        Some(p) => serde_json::from_value::<RenderPassMode>(serde_json::Value::String(p)).map_err(|e| format!("--pass: {e}"))?,
        None => state.render_pass,
    };
    let req = CaptureRequest { width: width.unwrap_or(w), height: height.unwrap_or(h), pass, out_path: out };
    Ok((state, req, fps))
}

/// One engine, every frame of `cut` (optionally `from..=to`) in every requested pass.
#[allow(clippy::too_many_arguments)]
fn run_sequence(
    library: &[PathBuf],
    blob_dir: &std::path::Path,
    scene: &std::path::Path,
    cut: &str,
    passes: &[String],
    out_dir: &std::path::Path,
    (from, to): (Option<u32>, Option<u32>),
    (width, height): (Option<u32>, Option<u32>),
    software: bool,
) -> Result<serde_json::Value, String> {
    single_component(cut)?;
    let (state, blobs) = load_state(library, blob_dir, scene)?;
    let (fps, w, h) = dims(&state)?;
    let frames = state
        .active_scene()
        .and_then(|s| s.cuts.iter().find(|c| c.id == cut))
        .map(|c| c.duration_frames.max(1))
        .ok_or_else(|| format!("unknown cut `{cut}` in the scene"))?;
    let (first, last) = (from.unwrap_or(0), to.unwrap_or(frames - 1));
    if first > last || last >= frames {
        return Err(format!("frame range {first}..={last} must lie inside 0..{frames} for cut `{cut}`"));
    }
    let passes = if passes.is_empty() { vec![state.render_pass] } else { passes.iter().map(|p| parse_pass(p)).collect::<Result<_, _>>()? };
    std::fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    if software {
        // SAFETY: set before any thread (render, sysmon) is spawned.
        unsafe { std::env::set_var("WGPU_ADAPTER_NAME", "llvmpipe") };
    }
    let engine = CaptureEngine::spawn(fps);
    let mut results = Vec::new();
    for frame in first..=last {
        let at = match state_at(&state, cut, frame).and_then(|at| dress(at, &blobs)) {
            Ok(at) => at,
            Err(e) => {
                engine.shutdown();
                return Err(e.to_string());
            }
        };
        for &pass in &passes {
            let out_path = out_dir.join(format!("{cut}-{frame:05}-{}.png", pass.tag()));
            // Stop at the first failure: later frames would each wait out their own timeout.
            match engine.capture(at.clone(), CaptureRequest { width: width.unwrap_or(w), height: height.unwrap_or(h), pass, out_path }) {
                Ok(r) => {
                    // Progress goes to stderr as each image lands, so stdout keeps its single JSON array and a later failure loses nothing.
                    eprintln!("frame {frame}/{last} {}: {}", r.path.display(), r.sha256);
                    results.push(r);
                }
                Err(e) => {
                    engine.shutdown();
                    return Err(format!("{e} ({} images already written to {})", results.len(), out_dir.display()));
                }
            }
        }
    }
    engine.shutdown();
    let out = results.into_iter().map(|r| serde_json::to_value(r).map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()?;
    Ok(serde_json::Value::Array(out))
}

fn run(cli: Cli) -> Result<serde_json::Value, String> {
    let is_batch = !matches!(cli.cmd, Cmd::Photo { .. });
    if let Cmd::Status { files, scene } = cli.cmd {
        return agent::status(&files, scene);
    }
    if let Cmd::Mcp { files, scene, log, out_dir, software, repair_command, repair_timeout } = cli.cmd {
        if software {
            // SAFETY: set before the runtime, render and telemetry threads exist.
            unsafe { std::env::set_var("WGPU_ADAPTER_NAME", "llvmpipe") };
        }
        let repair = repair_command.map(|c| (c, repair_timeout));
        return agent::serve(&files, scene, out_dir, log, repair).map(|()| serde_json::Value::String(String::new()));
    }
    if let Cmd::Film { files, scene, from, passes, out_dir, width, height, software } = cli.cmd {
        if software {
            // SAFETY: set before any thread (render, sysmon) is spawned.
            unsafe { std::env::set_var("WGPU_ADAPTER_NAME", "llvmpipe") };
        }
        return agent::film(&files, scene, &passes, out_dir, (width, height), from);
    }
    if let Cmd::Upgrade { library, scene, out_dir } = &cli.cmd {
        let mut doc = ragatta_capture::character::libraries(library)?;
        let mut state = AppState::default();
        for asset in &mut doc.assets {
            ragatta_capture::character::profile_asset(asset)?;
            state = ragatta_core::reconcile(&state, Diff::ImportAsset { asset: asset.clone() }).map_err(|e| e.to_string())?.0;
        }
        for c in &doc.characters {
            state = ragatta_core::reconcile(&state, Diff::ImportCharacter { character: c.clone() }).map_err(|e| e.to_string())?.0;
        }
        if let Some(path) = scene {
            let scene = load_scene_file(path).map_err(|e| e.to_string())?;
            state = ragatta_core::reconcile(&state, Diff::LoadScene { scene }).map_err(|e| e.to_string())?.0;
        }
        std::fs::create_dir(out_dir).map_err(|e| e.to_string())?;
        std::fs::write(out_dir.join("library.json"), serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        if let Some(scene) = state.active_scene() {
            std::fs::write(out_dir.join("scene.json"), ragatta_core::three::to_bytes(scene).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        }
        return Ok(serde_json::json!({"schemaVersion":2,"directory":out_dir}));
    }
    if let Cmd::Rig { model, options, json, plan, out_dir } = &cli.cmd {
        return agent::rig(model, options.as_deref(), *json, plan.as_deref().zip(out_dir.as_deref()));
    }
    if let Cmd::RigCompare { source, repaired, module, options } = &cli.cmd {
        return agent::rig_compare(source, repaired, module, options.as_deref());
    }
    if let Cmd::Notice { library } = &cli.cmd {
        let assets = load_libraries(library).map_err(|e| e.to_string())?;
        return Ok(serde_json::Value::String(ragatta_core::attribution_notice(&assets)));
    }
    if let Cmd::Sequence { library, blob_dir, scene, cut, passes, out_dir, from, to, width, height, software } = cli.cmd {
        return run_sequence(&library, &blob_dir, &scene, &cut, &passes, &out_dir, (from, to), (width, height), software);
    }
    let mut sheet_job = None;
    let (software, jobs) = match cli.cmd {
        Cmd::Photo { args, software } => (software, vec![args]),
        Cmd::Cuts { library, blob_dir, scene, passes, out_dir, width, height, software, sheet } => {
            let doc = load_scene_file(&scene).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
            // No --pass: use the scene's own pass, named like an explicit one (never a "default" file name).
            let passes = if passes.is_empty() { vec![doc.render_pass.tag().to_string()] } else { passes };
            if sheet {
                sheet_job = Some((out_dir.clone(), doc.cuts.iter().map(|c| c.id.clone()).collect::<Vec<_>>(), passes[0].clone()));
            }
            let mut parsed = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for cut in &doc.cuts {
                single_component(&cut.id)?;
                // Two cuts with one id would select the same cut and overwrite the same files.
                if !seen.insert(cut.id.as_str()) {
                    return Err(format!("cut id `{}` is used by more than one cut", cut.id));
                }
                for anchor in ["start", "end"] {
                    for pass in &passes {
                        let out = out_dir.join(format!("{}-{anchor}-{pass}.png", cut.id));
                        let mut argv: Vec<std::ffi::OsString> = vec![
                            "photo".into(),
                            "--scene".into(),
                            scene.clone().into(),
                            "--blob-dir".into(),
                            blob_dir.clone().into(),
                            // `--cut=<id>` keeps ids that start with `-` from being parsed as flags.
                            format!("--cut={}", cut.id).into(),
                            "--anchor".into(),
                            anchor.into(),
                            "--out".into(),
                            out.into(),
                        ];
                        for l in &library {
                            argv.extend(["--library".into(), l.clone().into()]);
                        }
                        for (flag, v) in [("--width", width), ("--height", height)] {
                            if let Some(v) = v {
                                argv.extend([flag.into(), v.to_string().into()]);
                            }
                        }
                        argv.extend(["--pass".into(), pass.into()]);
                        parsed.push(PhotoArgs::try_parse_from(argv).map_err(|e| e.to_string())?);
                    }
                }
            }
            (software, parsed)
        }
        Cmd::Status { .. }
        | Cmd::Mcp { .. }
        | Cmd::Film { .. }
        | Cmd::Upgrade { .. }
        | Cmd::Rig { .. }
        | Cmd::RigCompare { .. }
        | Cmd::Notice { .. }
        | Cmd::Sequence { .. } => {
            unreachable!("handled above")
        }
        Cmd::Batch { jobs, software } => {
            let text = std::fs::read_to_string(&jobs).map_err(|e| format!("{}: {e}", jobs.display()))?;
            let mut parsed = Vec::new();
            for (n, line) in text.lines().enumerate() {
                let line = line.split('#').next().unwrap_or("").trim();
                if line.is_empty() {
                    continue;
                }
                let argv = std::iter::once("photo").chain(line.split_whitespace());
                parsed.push(PhotoArgs::try_parse_from(argv).map_err(|e| format!("{}:{}: {e}", jobs.display(), n + 1))?);
            }
            (software, parsed)
        }
    };
    if software {
        // SAFETY: set before any thread (render, sysmon) is spawned.
        unsafe { std::env::set_var("WGPU_ADAPTER_NAME", "llvmpipe") };
    }
    // Prepare everything first so a bad line fails before the GPU starts.
    let prepared = jobs.into_iter().map(prepare).collect::<Result<Vec<_>, _>>()?;
    // shortcut: one engine, fps taken from the first job's scene, upgrade if scenes with different fps are mixed.
    let Some(fps) = prepared.first().map(|p| p.2) else { return Err("no jobs".into()) };
    let engine = CaptureEngine::spawn(fps);
    let results: Vec<_> = prepared.into_iter().map(|(state, req, _)| engine.capture(state, req)).collect();
    engine.shutdown();
    let mut out = Vec::new();
    for r in results {
        out.push(serde_json::to_value(r.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?);
    }
    if let Some((dir, ids, pass)) = sheet_job {
        ragatta_capture::sheet::write(&dir, &ids, &pass)?;
    }
    // `photo` keeps its single-object output; `batch` prints an array.
    Ok(if !is_batch { out.remove(0) } else { serde_json::Value::Array(out) })
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(serde_json::Value::String(text)) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Ok(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
