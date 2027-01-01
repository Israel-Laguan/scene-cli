//! Repairs of a rig in another program, such as Blender (#29). It works on copies in a folder of their own, makes only the changes that
//! somebody approved, and its result is compared with the source before anything is registered. Everything else works without it.
use super::rig::options;
use super::*;
use model_tools::modules::{Source, by_names, inspect};
use model_tools::repair::{Change, Proposal, Report, propose, review};
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const WORK: &str = "work";
const STATE: &str = "state.json";
/// More of an answer than this is no answer.
const LOG_BYTES: u64 = 4000;

/// The program that repairs. Only whoever starts the server can choose it.
#[derive(Clone, Debug)]
pub struct RepairAdapter {
    /// The program and what comes before the name of the job file.
    pub command: Vec<String>,
    pub timeout: Duration,
}

/// The adapter and the jobs that somebody works on now.
#[derive(Default)]
pub(super) struct Repairs {
    adapter: Option<RepairAdapter>,
    running: Mutex<Running>,
}

#[derive(Default)]
struct Running {
    /// The server stops, so nothing starts any more.
    closed: bool,
    /// With the id of the process, while the program runs.
    jobs: BTreeMap<String, Option<u32>>,
    /// Jobs whose import has begun. It is too late to discard them until that is over.
    importing: BTreeSet<String>,
    /// Discarded jobs, which nobody can work on any more, even while their files still go.
    discarded: BTreeSet<String>,
}

/// Keeps a job for one call. It is free again when this goes.
struct Reserved<'a> {
    repairs: &'a Repairs,
    id: String,
}

impl Drop for Reserved<'_> {
    fn drop(&mut self) {
        let mut running = self.repairs.running.lock().unwrap();
        running.jobs.remove(&self.id);
        running.importing.remove(&self.id);
    }
}

impl Repairs {
    pub fn end_all(&self) {
        let mut running = self.running.lock().unwrap();
        running.closed = true;
        std::mem::take(&mut running.jobs).into_values().flatten().for_each(end);
    }

    fn reserve(&self, id: &str, import: bool) -> Result<Reserved<'_>, ApiError> {
        let mut running = self.running.lock().unwrap();
        if running.discarded.contains(id) {
            return Err(ApiError::new(409, "cancelled", "the repair was discarded"));
        }
        if running.jobs.contains_key(id) {
            return Err(ApiError::new(409, "running", "this repair runs already"));
        }
        running.jobs.insert(id.into(), None);
        if import {
            running.importing.insert(id.into());
        }
        Ok(Reserved { repairs: self, id: id.into() })
    }
}

impl Reserved<'_> {
    /// Fails if somebody discarded the job meanwhile.
    fn check(&self) -> Result<(), ApiError> {
        if self.repairs.running.lock().unwrap().jobs.contains_key(&self.id) { Ok(()) } else { Err(ApiError::new(409, "cancelled", "the repair was discarded")) }
    }
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct StartRepairReq {
    /// Server-local path to the model that `plan_rig` looked at.
    pub path: String,
    /// The plan with the repair request.
    pub plan_id: String,
    /// The options of that plan.
    pub options: Option<Value>,
    /// The module to repair, such as `wing.L.0`.
    pub module: String,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct RunRepairReq {
    pub job_id: String,
    /// The changes to make, as `start_rig_repair` proposed them or with another parent.
    pub changes: Vec<Value>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct FinishRepairReq {
    pub job_id: String,
    /// `import` registers the repaired model, and `discard` removes the job. A job that still runs is stopped.
    pub action: String,
    /// For import: the `code` of the run whose result was looked at.
    pub code: Option<String>,
    /// For import: id, name and attribution of the asset.
    pub id: Option<String>,
    pub name: Option<String>,
    pub attribution: Option<Attribution>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    path: String,
    source_sha256: String,
    plan_id: String,
    options: Option<Value>,
    module: String,
    /// Of the last run that passed: what it made, and the code to import it.
    #[serde(default)]
    made: Option<(String, String)>,
}

fn io(e: std::io::Error) -> ApiError {
    ApiError::new(500, "io", e.to_string())
}

/// The end of what a program said.
fn tail(path: &Path) -> String {
    let mut bytes = vec![];
    if let Ok(mut file) = fs::File::open(path) {
        let start = file.metadata().map_or(0, |m| m.len().saturating_sub(LOG_BYTES));
        _ = file.seek(SeekFrom::Start(start)).and_then(|_| file.take(LOG_BYTES).read_to_end(&mut bytes));
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Ends a program and everything that it started.
fn end(pid: u32) {
    #[cfg(unix)]
    let _ = Command::new("kill").args(["-KILL", "--", &format!("-{pid}")]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    #[cfg(not(unix))]
    let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Waits for a program. None if it took too long, and then it was ended.
fn wait(child: &mut Child, limit: Duration) -> std::io::Result<Option<std::process::ExitStatus>> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if start.elapsed() > limit {
            end(child.id());
            child.wait()?;
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Only a plain file counts, because a link could lead out of the job.
fn plain(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_file())
}

impl Service {
    /// Lets `run_rig_repair` start a program. Without one, repairs are done by hand and compared.
    pub fn with_repair_adapter(mut self, adapter: RepairAdapter) -> Self {
        self.repairs.adapter = Some(adapter);
        self
    }

    fn job_folder(&self, id: &str) -> Result<PathBuf, ApiError> {
        let folder = self.blobs.root().join("repairs").join(id);
        let named = id.starts_with("job-") && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if !named || !plain(&folder.join(STATE)) || folder.symlink_metadata().is_ok_and(|m| !m.is_dir()) {
            return Err(ApiError::new(404, "notFound", format!("there is no repair `{id}`")));
        }
        Ok(folder)
    }

    fn job(&self, id: &str) -> Result<(PathBuf, State), ApiError> {
        let folder = self.job_folder(id)?;
        let state = fs::read(folder.join(STATE)).map_err(io)?;
        Ok((folder, serde_json::from_slice(&state).map_err(|e| ApiError::new(500, "internal", e.to_string()))?))
    }

    /// The source as it is now, if it is still the one of the job.
    fn job_source(state: &State) -> Result<Source, ApiError> {
        let source = Source::read(Path::new(&state.path)).map_err(ApiError::bad)?;
        if source.sha256 != state.source_sha256 {
            return Err(ApiError::new(409, "stalePlan", "the source changed since the repair was started. Discard the job and plan again"));
        }
        Ok(source)
    }

    /// Copies a model into a job and says what would put the module right. Runs nothing.
    pub fn start_rig_repair(&self, r: StartRepairReq) -> ApiResult {
        let own = options(r.options.clone()).map_err(ApiError::bad)?;
        let source = Source::read(Path::new(&r.path)).map_err(ApiError::bad)?;
        let plan = inspect(&source, &own).map_err(ApiError::bad)?;
        if plan.plan_id != r.plan_id {
            return Err(ApiError::new(409, "stalePlan", format!("the plan is {} by now. Look at it with plan_rig", plan.plan_id)));
        }
        let (_, proposal) = propose(&source, &own, &r.module).map_err(|e| ApiError::new(422, "nothingToRepair", e))?;
        let all = self.blobs.root().join("repairs");
        fs::create_dir_all(&all).map_err(io)?;
        let draft = tempfile::Builder::new().prefix("job-").tempdir_in(&all).map_err(io)?;
        let work = draft.path().join(WORK);
        fs::create_dir(&work).map_err(io)?;
        // One file with everything in it, so that no other file has to be there.
        let mut model = source.model.clone();
        model.images.iter_mut().for_each(|i| i.uri = None);
        let (export, _) = model.export("source.glb").map_err(ApiError::bad)?;
        export.write(&work).map_err(|e| ApiError::new(500, "io", e))?;
        let state = State { path: r.path, source_sha256: source.sha256, plan_id: r.plan_id, options: r.options, module: r.module, made: None };
        fs::write(draft.path().join(STATE), json!(state).to_string()).map_err(io)?;
        let folder = draft.keep();
        let id = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Ok(json!({"jobId": id, "folder": folder.join(WORK), "proposal": proposal, "adapter": self.repairs.adapter.is_some() && !proposal.changes.is_empty()}))
    }

    /// Makes approved changes with the repair program and compares the result with the source. Registers nothing.
    pub fn run_rig_repair(&self, r: RunRepairReq) -> ApiResult {
        let (folder, mut state) = self.job(&r.job_id)?;
        let adapter = self.repairs.adapter.as_ref().ok_or_else(|| {
            let how =
                "this server has no repair program. Start it with --repair-command, or repair the model by hand and compare it with `scene-cli rig-compare`";
            ApiError::new(409, "noAdapter", how)
        })?;
        let changes: Vec<Change> = serde_json::from_value(json!(r.changes)).map_err(|e| ApiError::bad(format!("changes: {e}")))?;
        if changes.is_empty() {
            return Err(ApiError::bad("changes is empty. Take those of start_rig_repair"));
        }
        let source = Self::job_source(&state)?;
        let own = options(state.options.clone()).map_err(ApiError::bad)?;
        let (plan, proposal) = propose(&source, &own, &state.module).map_err(ApiError::bad)?;
        self.allowed(&plan, &proposal, &changes)?;
        // From here on, nobody else changes the files of this job.
        let reserved = self.repairs.reserve(&r.job_id, false)?;
        let work = folder.join(WORK);
        for old in ["repaired.glb", "before.png", "after.png", "adapter.json", "adapter.log"] {
            match fs::remove_file(work.join(old)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(e)),
                _ => {}
            }
        }
        state.made = None;
        let save = |state: &State| fs::write(folder.join(STATE), json!(state).to_string()).map_err(io);
        save(&state)?;
        let copy = ragatta_capture::blob::sha256_hex(&fs::read(work.join("source.glb")).map_err(io)?);
        let job = json!({"version": 1, "source": "source.glb", "output": "repaired.glb", "previews": true, "changes": changes});
        fs::write(work.join("job.json"), job.to_string()).map_err(io)?;
        let started = Instant::now();
        self.run_adapter(adapter, &reserved, &work)?;
        // The program had this folder, so nothing in it is taken as it is.
        let made = work.join("repaired.glb");
        if !plain(&made) {
            return Err(ApiError::new(422, "repairFailed", "the program wrote no repaired.glb, or a link"));
        }
        if fs::read(work.join("source.glb")).map_or(true, |b| ragatta_capture::blob::sha256_hex(&b) != copy) {
            return Err(ApiError::new(422, "repairFailed", "the program changed its source"));
        }
        let source = Self::job_source(&state)?;
        let repaired = Source::read(&made).map_err(|e| ApiError::new(422, "repairFailed", format!("the repaired file cannot be read: {e}")))?;
        // The import takes this one file, so all of the model has to be in it.
        if fs::read(&made).map_or(true, |b| ragatta_capture::blob::sha256_hex(&b) != repaired.sha256) {
            return Err(ApiError::new(422, "repairFailed", "the repaired file needs other files, or changed again"));
        }
        let report = review(&source, &repaired, &own, &proposal.request, &changes).map_err(ApiError::bad)?;
        let code = take::short(&json!([r.job_id, repaired.sha256, changes]));
        reserved.check()?;
        if report.passed {
            state.made = Some((repaired.sha256.clone(), code.clone()));
            save(&state)?;
        }
        let previews: Vec<_> = ["before.png", "after.png"].into_iter().map(|p| work.join(p)).filter(|p| plain(p)).collect();
        let about = Some(work.join("adapter.json")).filter(|p| plain(p)).and_then(|p| fs::read(p).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        self.bus.log.push(
            "info",
            "rig repair",
            json!({"jobId": r.job_id, "module": state.module, "passed": report.passed, "ms": started.elapsed().as_millis() as u64}),
        );
        Ok(json!({"jobId": r.job_id, "report": report, "previews": previews, "path": made, "adapter": about, "code": report.passed.then_some(code)}))
    }

    /// Whether the changes are of the kind that the request allows, on joints that are there.
    fn allowed(&self, plan: &il_teatrino_model::modules::Plan, proposal: &Proposal, changes: &[Change]) -> Result<(), ApiError> {
        let refuse = |why: String| Err(ApiError::new(422, "notAllowed", why));
        if proposal.changes.is_empty() {
            return refuse(format!("a program cannot repair this. {}", proposal.steps.join(" ")));
        }
        let own: Vec<_> = plan.manifest.module(&proposal.request.module).into_iter().flat_map(|m| &m.joints).map(|j| j.node.name.as_str()).collect();
        for Change::Attach { joint, parent } in changes {
            if own.first() != Some(&joint.as_str()) {
                return refuse(format!("only the first joint of {} can be attached, `{}`", proposal.request.module, own.first().unwrap_or(&"")));
            }
            let body = plan.manifest.modules.iter().filter(|m| m.is_on()).flat_map(|m| &m.joints);
            if !body.clone().any(|j| j.node.name == *parent) {
                return refuse(format!("`{parent}` is not a joint of a part that works"));
            }
        }
        if changes.len() > 1 { refuse("one joint can be attached once".into()) } else { Ok(()) }
    }

    fn run_adapter(&self, adapter: &RepairAdapter, job: &Reserved, work: &Path) -> Result<(), ApiError> {
        let (program, before) = adapter.command.split_first().ok_or_else(|| ApiError::bad("the repair command is empty"))?;
        let work = &work.canonicalize().map_err(io)?;
        let log = fs::File::create(work.join("adapter.log")).map_err(io)?;
        let mut command = Command::new(program);
        command.args(before).arg("job.json").current_dir(work).stdin(Stdio::null()).stdout(log.try_clone().map_err(io)?).stderr(log);
        // Nothing of the server's own settings, such as keys, and a home that goes with the job.
        command.env_clear().env("HOME", work).env("TMPDIR", work);
        for keep in ["PATH", "SystemRoot", "LD_LIBRARY_PATH", "LANG"] {
            command.envs(std::env::var_os(keep).map(|v| (keep, v)));
        }
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = {
            // Under the lock, so that a discard or the end of the server comes before or after the start, and never in between.
            let mut running = self.repairs.running.lock().unwrap();
            if running.closed {
                return Err(ApiError::new(503, "stopping", "the server stops"));
            }
            let Some(slot) = running.jobs.get_mut(&job.id) else { return Err(ApiError::new(409, "cancelled", "the repair was discarded")) };
            let child = command.spawn().map_err(|e| ApiError::new(422, "repairFailed", format!("`{program}` cannot be started: {e}")))?;
            *slot = Some(child.id());
            child
        };
        let ended = wait(&mut child, adapter.timeout);
        let cancelled = match self.repairs.running.lock().unwrap().jobs.get_mut(&job.id) {
            // Its number can belong to another process soon.
            Some(slot) => slot.take().is_none(),
            None => true,
        };
        let said = tail(&work.join("adapter.log"));
        match ended.map_err(io)? {
            _ if cancelled => Err(ApiError::new(409, "cancelled", "the repair was discarded")),
            None => Err(ApiError::new(
                504,
                "repairTimeout",
                json!({"message": format!("the program took longer than {} s and was ended", adapter.timeout.as_secs_f32()), "log": said}),
            )),
            Some(status) if !status.success() => {
                Err(ApiError::new(422, "repairFailed", json!({"message": format!("the program ended with {status}"), "log": said})))
            }
            Some(_) => Ok(()),
        }
    }

    /// Registers a repaired model that passed, or removes the job.
    pub fn finish_rig_repair(&self, r: FinishRepairReq) -> ApiResult {
        match r.action.as_str() {
            "discard" => {
                let folder = self.job_folder(&r.job_id)?;
                {
                    let mut running = self.repairs.running.lock().unwrap();
                    if running.importing.contains(&r.job_id) {
                        return Err(ApiError::new(409, "running", "this repair is being imported"));
                    }
                    running.discarded.insert(r.job_id.clone());
                    if let Some(Some(pid)) = running.jobs.remove(&r.job_id) {
                        end(pid);
                    }
                }
                // The program can still be writing its last file.
                let gone = (0..50).any(|_| {
                    let done = fs::remove_dir_all(&folder).is_ok() || !folder.exists();
                    if !done {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    done
                });
                if gone {
                    Ok(json!({"jobId": r.job_id, "discarded": true}))
                } else {
                    Err(ApiError::new(500, "io", format!("{} cannot be removed", folder.display())))
                }
            }
            "import" => {
                self.job_folder(&r.job_id)?;
                let _reserved = self.repairs.reserve(&r.job_id, true)?;
                let (folder, state) = self.job(&r.job_id)?;
                let (sha256, code) = state.made.as_ref().ok_or_else(|| ApiError::new(409, "notReady", "no run of this repair has passed yet"))?;
                if r.code.as_ref() != Some(code) {
                    return Err(ApiError::new(409, "notReady", "the code is not the one of the last run. Look at its report and previews first"));
                }
                let source = Self::job_source(&state)?;
                let made = folder.join(WORK).join("repaired.glb");
                let bytes = Some(&made).filter(|p| plain(p)).and_then(|p| fs::read(p).ok()).filter(|b| ragatta_capture::blob::sha256_hex(b) == *sha256);
                let bytes = bytes.ok_or_else(|| ApiError::new(409, "filesChanged", "the repaired file is another one than the one that was compared"))?;
                // A copy of what was compared, where no program was told to write.
                let copy = tempfile::Builder::new().prefix(".draft-").tempdir_in(self.blobs.root()).map_err(io)?;
                let made = copy.path().join("repaired.glb");
                fs::write(&made, bytes).map_err(io)?;
                ragatta_capture::blob::keep_licences(Path::new(&state.path), &made).map_err(io)?;
                let own = by_names(&source, &options(state.options.clone()).map_err(ApiError::bad)?).map_err(ApiError::bad)?;
                let plan = Source::read(&made).and_then(|s| inspect(&s, &own)).map_err(ApiError::bad)?;
                let name = r.name.unwrap_or_else(|| Path::new(&state.path).file_stem().unwrap_or_default().to_string_lossy().into_owned());
                let rig = ImportRig { plan_id: plan.plan_id, options: Some(json!(own)) };
                let mut out = self.import_asset(ImportAssetReq {
                    path: made.display().to_string(),
                    id: r.id,
                    name: Some(name),
                    kind: None,
                    source_node: None,
                    unit_scale: None,
                    attribution: r.attribution,
                    rig: Some(rig),
                })?;
                out["repairedFrom"] = json!({"path": state.path, "sha256": state.source_sha256, "module": state.module});
                Ok(out)
            }
            other => Err(ApiError::bad(format!("action `{other}` is not import or discard"))),
        }
    }
}

/// For a model that was repaired by hand: the same comparison as for a program.
pub fn compare_by_hand(source: &Path, repaired: &Path, given: Option<Value>, module: &str) -> Result<Report, String> {
    let own = options(given)?;
    let (source, repaired) = (Source::read(source)?, Source::read(repaired)?);
    let (_, proposal) = propose(&source, &own, module)?;
    // With one usual change, only that one is right. Everything else is up to whoever did it.
    review(&source, &repaired, &own, &proposal.request, &proposal.changes)
}
