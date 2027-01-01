//! Repairs of a rig in another program: only approved changes, only in the folder of the job, and nothing is registered or changed when
//! the program fails, hangs, lies or is stopped (#29). `tools/repair/fake_adapter.py` stands in for Blender.
#![cfg(unix)]

use ragatta_api::service::*;
use ragatta_capture::{CaptureRequest, CaptureResult, Capturer, RuntimeError};
use ragatta_core::AppState;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct NoRenderer;
impl Capturer for NoRenderer {
    fn capture(&self, _: AppState, _: CaptureRequest) -> Result<CaptureResult, RuntimeError> {
        Err(RuntimeError::EngineUnavailable("no renderer".into()))
    }
    fn shutdown(&self) {}
}

fn req<T: serde::de::DeserializeOwned>(v: Value) -> T {
    serde_json::from_value(v).unwrap_or_else(|e| panic!("{e}"))
}

struct Stage {
    svc: Service,
    dir: tempfile::TempDir,
    model: PathBuf,
}

impl Stage {
    fn new(mode: &str, creature: &str, seconds: f32) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("model.glb");
        std::fs::copy(format!("{ROOT}/tests/assets/models/creatures/{creature}.glb"), &model).unwrap();
        let command = vec!["python3".into(), Path::new(ROOT).join("tools/repair/fake_adapter.py").canonicalize().unwrap().display().to_string(), mode.into()];
        let svc = Service::new(NoRenderer, dir.path().join("out"), dir.path().join("blobs")).unwrap();
        let svc = if mode.is_empty() { svc } else { svc.with_repair_adapter(RepairAdapter { command, timeout: Duration::from_secs_f32(seconds) }) };
        Self { svc, dir, model }
    }
    fn start(&self, module: &str) -> ApiResult {
        let plan = self.svc.plan_rig(req(json!({"path": self.model}))).unwrap();
        self.svc.start_rig_repair(req(json!({"path": self.model, "plan_id": plan["planId"], "module": module})))
    }
    fn run(&self, job: &Value, changes: &Value) -> ApiResult {
        self.svc.run_rig_repair(req(json!({"job_id": job["jobId"], "changes": changes})))
    }
    fn finish(&self, job: &Value, action: &str, code: &Value) -> ApiResult {
        self.svc.finish_rig_repair(req(json!({"job_id": job["jobId"], "action": action, "code": code, "id": "FIXED"})))
    }
    fn untouched(&self, before: &(AppState, Vec<u8>)) {
        assert_eq!((&self.svc.bus.state(), &std::fs::read(&self.model).unwrap()), (&before.0, &before.1));
        assert!(ragatta_capture::rebake::load_generated_library(&self.dir.path().join("blobs")).unwrap().is_empty());
    }
    fn now(&self) -> (AppState, Vec<u8>) {
        (self.svc.bus.state(), std::fs::read(&self.model).unwrap())
    }
}

#[test]
fn a_loose_wing_is_attached_reviewed_and_only_then_imported() {
    let s = Stage::new("good", "winged_loose", 60.);
    std::fs::write(s.model.with_file_name("LICENCE"), "terms").unwrap();
    let before = s.now();
    let job = s.start("wing.L.0").unwrap();
    assert_eq!((&job["adapter"], &job["proposal"]["request"]["failed"][0]["name"]), (&json!(true), &json!("attached")));
    let changes = &job["proposal"]["changes"];
    assert_eq!(*changes, json!([{"op": "attach", "joint": "Wing_L_1", "parent": "Spine1"}]));
    assert_eq!(s.finish(&job, "import", &json!("x")).unwrap_err().body["error"], "notReady");
    let run = s.run(&job, changes).unwrap();
    let report = &run["report"];
    assert_eq!((&report["passed"], &report["problems"], &report["vertices"]), (&json!(true), &json!([]), &json!([276, 276])));
    let attached = |list: &Value| list.as_array().unwrap().iter().find(|c| c["name"] == "attached").unwrap()["passed"].clone();
    assert_eq!((attached(&report["before"]), attached(&report["after"])), (json!(false), json!(true)));
    // The program sees its own folder and none of the server's settings.
    assert_eq!(run["adapter"]["home"].as_str(), Path::new(job["folder"].as_str().unwrap()).canonicalize().unwrap().to_str());
    assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some() && !run["adapter"]["environment"].to_string().contains("CARGO"));
    s.untouched(&before);
    assert_eq!(s.finish(&job, "import", &json!("guess")).unwrap_err().status, 409);
    // An import that cannot be remembered shows nothing either.
    let lock = s.dir.path().join("blobs/generated-library.lock");
    std::fs::create_dir(&lock).unwrap();
    assert_eq!(s.finish(&job, "import", &run["code"]).unwrap_err().status, 500);
    std::fs::remove_dir(&lock).unwrap();
    s.untouched(&before);
    let made = s.finish(&job, "import", &run["code"]).unwrap();
    assert_eq!(made["repairedFrom"]["module"], "wing.L.0");
    let state = s.svc.bus.state();
    let asset = &state.library["FIXED"];
    assert!(asset.modules.as_ref().unwrap().module("wing.L.0").unwrap().is_on() && asset.legacy_map.contains_key("wing.L.0.0"));
    assert_eq!(std::fs::read(&s.model).unwrap(), before.1);
    // The registered model stays when the job goes.
    // The repair and the rig import each made a copy, and the licence came along.
    let licences = ragatta_capture::blob::licences(Path::new(&asset.source_uri)).unwrap();
    assert_eq!(licences.iter().map(|l| std::fs::read_to_string(l).unwrap()).collect::<Vec<_>>(), ["terms"]);
    s.finish(&job, "discard", &Value::Null).unwrap();
    assert!(Path::new(&asset.source_uri).is_file() && s.finish(&job, "discard", &Value::Null).unwrap_err().status == 404);
}

#[test]
fn a_repair_is_either_imported_or_discarded() {
    let s = Stage::new("good", "winged_loose", 60.);
    let job = s.start("wing.L.0").unwrap();
    let run = s.run(&job, &job["proposal"]["changes"]).unwrap();
    // Whoever has this lock keeps the import from being remembered.
    let lock = std::fs::File::create(s.dir.path().join("blobs/generated-library.lock")).unwrap();
    lock.lock().unwrap();
    std::thread::scope(|scope| {
        // It has to go before the scope waits for the import, also if an assertion fails.
        let lock = lock;
        let import = scope.spawn(|| s.finish(&job, "import", &run["code"]));
        // The import makes a file for the character last, before it wants the lock.
        let waits = || std::fs::read_dir(s.dir.path().join("blobs/characters")).is_ok_and(|d| d.count() > 0);
        assert!((0..500).any(|_| waits() || (std::thread::sleep(Duration::from_millis(20)), false).1));
        assert_eq!(s.finish(&job, "discard", &Value::Null).unwrap_err().body["error"], "running");
        assert!(!s.svc.bus.state().library.contains_key("FIXED"));
        lock.unlock().unwrap();
        import.join().unwrap().unwrap();
    });
    assert!(s.svc.bus.state().library.contains_key("FIXED"));
    s.finish(&job, "discard", &Value::Null).unwrap();
}

#[test]
fn a_model_without_faults_never_gets_to_a_repair_program() {
    let s = Stage::new("crash", "winged", 60.);
    assert_eq!(s.start("wing.L.0").unwrap_err().body["error"], "nothingToRepair");
    // And without a program, the repair is explained and nothing else changes.
    let s = Stage::new("", "winged_loose", 60.);
    let job = s.start("wing.L.0").unwrap();
    assert!(job["adapter"] == false && job["proposal"]["steps"][0].as_str().unwrap().contains("Spine1"));
    assert_eq!(s.run(&job, &job["proposal"]["changes"]).unwrap_err().body["error"], "noAdapter");
}

#[test]
fn what_a_program_gets_wrong_is_refused_and_changes_nothing() {
    for (mode, code, says) in [
        ("crash", "repairFailed", "no more memory"),
        ("nothing", "repairFailed", "no repaired.glb"),
        ("link", "repairFailed", "a link"),
        ("garbage", "repairFailed", "cannot be read"),
        ("source", "repairFailed", "changed its source"),
        ("moved", "", "moved or turned at rest"),
        ("unchanged", "", "still fails"),
        ("renamed", "", "RightHand"),
        ("clip", "", "mm away in a clip"),
        ("colour", "", "another colour"),
        ("metal", "", "another metal"),
        ("flat", "", "faces are gone"),
    ] {
        let s = Stage::new(mode, "winged_loose", 60.);
        let before = s.now();
        let job = s.start("wing.L.0").unwrap();
        match s.run(&job, &job["proposal"]["changes"]) {
            Err(e) => assert!(e.body["error"] == code && e.body.to_string().contains(says), "{mode}: {}", e.body),
            Ok(run) => {
                assert!(code.is_empty() && run["report"]["passed"] == false && run["code"].is_null(), "{mode}: {run}");
                assert!(run["report"]["problems"].to_string().contains(says), "{mode}: {}", run["report"]["problems"]);
            }
        }
        assert_eq!(s.finish(&job, "import", &json!("x")).unwrap_err().body["error"], "notReady", "{mode}");
        s.untouched(&before);
    }
}

#[test]
fn a_program_that_hangs_is_ended_with_everything_it_started() {
    let s = Stage::new("slow", "winged_loose", 1.);
    let before = s.now();
    let job = s.start("wing.L.0").unwrap();
    let e = s.run(&job, &job["proposal"]["changes"]).unwrap_err();
    assert_eq!((e.status, &e.body["error"]), (504, &json!("repairTimeout")));
    // Its own program ends with it. A process that nobody has asked about yet is a zombie.
    let ended = |pid: &str| {
        let ps = || std::process::Command::new("ps").args(["-o", "stat=", "-p", pid]).output().unwrap().stdout;
        (0..100).any(|_| {
            let said = String::from_utf8(ps()).unwrap();
            let gone = said.trim().is_empty() || said.trim().starts_with('Z');
            if !gone {
                std::thread::sleep(Duration::from_millis(50));
            }
            gone
        })
    };
    let child = |job: &Value| std::fs::read_to_string(Path::new(job["folder"].as_str().unwrap()).join("child.pid"));
    let first = child(&job).unwrap();
    assert!(first.parse::<u32>().is_ok() && ended(&first), "a program of the program went on");
    s.untouched(&before);
    // Somebody can stop it before.
    let s = Stage::new("slow", "winged_loose", 60.);
    let job = s.start("wing.L.0").unwrap();
    let started = Instant::now();
    std::thread::scope(|scope| {
        let run = scope.spawn(|| s.run(&job, &job["proposal"]["changes"]).unwrap_err());
        let pid = std::iter::repeat_with(|| (std::thread::sleep(Duration::from_millis(20)), child(&job)).1).take(500).find_map(Result::ok).unwrap();
        // Another call for the same job changes nothing of it.
        let work = Path::new(job["folder"].as_str().unwrap()).to_owned();
        let asked = std::fs::read(work.join("job.json")).unwrap();
        let other = json!([{"op": "attach", "joint": "Wing_L_1", "parent": "Head"}]);
        assert_eq!(s.run(&job, &other).unwrap_err().body["error"], "running");
        assert_eq!(s.finish(&job, "import", &json!("x")).unwrap_err().body["error"], "running");
        assert_eq!(std::fs::read(work.join("job.json")).unwrap(), asked);
        s.finish(&job, "discard", &Value::Null).unwrap();
        assert_eq!(run.join().unwrap().body["error"], "cancelled");
        assert!(ended(&pid));
    });
    assert!(started.elapsed() < Duration::from_secs(20) && !Path::new(job["folder"].as_str().unwrap()).exists());
    // Nothing starts any more when the server stops.
    let s = Stage::new("good", "winged_loose", 60.);
    let job = s.start("wing.L.0").unwrap();
    s.svc.shutdown();
    assert_eq!(s.run(&job, &job["proposal"]["changes"]).unwrap_err().body["error"], "stopping");
}

#[test]
fn only_the_proposed_kind_of_change_and_the_same_source_are_accepted() {
    let s = Stage::new("good", "winged_loose", 60.);
    let before = s.now();
    let job = s.start("wing.L.0").unwrap();
    for (changes, status) in [
        (json!([]), 400),
        (json!([{"op": "python", "code": "import os"}]), 400),
        (json!([{"op": "attach", "joint": "Wing_L_1", "parent": "Spine1", "script": "x"}]), 400),
        (json!([{"op": "attach", "joint": "Hips", "parent": "Head"}]), 422),
        (json!([{"op": "attach", "joint": "Wing_L_1", "parent": "../../etc"}]), 422),
        (json!([{"op": "attach", "joint": "Wing_L_1", "parent": "Wing_L_2"}]), 422),
    ] {
        assert_eq!(s.run(&job, &changes).unwrap_err().status, status, "{changes}");
    }
    for id in ["../repairs", "job-", "job-x/../..", ""] {
        assert_eq!(s.svc.run_rig_repair(req(json!({"job_id": id, "changes": []}))).unwrap_err().status, 404, "{id}");
        assert_eq!(s.svc.finish_rig_repair(req(json!({"job_id": id, "action": "discard"}))).unwrap_err().status, 404, "{id}");
    }
    s.untouched(&before);
    // A result for another source is not taken.
    let run = s.run(&job, &job["proposal"]["changes"]).unwrap();
    std::fs::copy(format!("{ROOT}/tests/assets/models/creatures/tailed.glb"), &s.model).unwrap();
    assert_eq!(s.finish(&job, "import", &run["code"]).unwrap_err().body["error"], "stalePlan");
    assert_eq!(s.run(&job, &job["proposal"]["changes"]).unwrap_err().body["error"], "stalePlan");
    std::fs::write(&s.model, &before.1).unwrap();
    // Nor one that was exchanged after it was looked at.
    std::fs::copy(format!("{ROOT}/tests/assets/models/creatures/winged.glb"), run["path"].as_str().unwrap()).unwrap();
    assert_eq!(s.finish(&job, "import", &run["code"]).unwrap_err().body["error"], "filesChanged");
    s.untouched(&before);
}

/// Names do not make fingers. Nobody but a person can add the skin that they need.
#[test]
fn empty_finger_joints_go_to_a_person_and_stay_no_grip() {
    let s = Stage::new("good", "ogre_bare_fingers", 60.);
    let job = s.start("hand.L").unwrap();
    assert_eq!((&job["adapter"], &job["proposal"]["changes"], &job["proposal"]["request"]["route"]), (&json!(false), &json!([]), &json!("manual")));
    let e = s.run(&job, &json!([{"op": "attach", "joint": "LeftHandIndex1", "parent": "LeftHand"}])).unwrap_err();
    assert_eq!(e.body["error"], "notAllowed");
    // The same file under another name of the joints is refused by the comparison, too.
    let report = ragatta_api::service::repair::compare_by_hand(&s.model, &s.model, None, "hand.L").unwrap();
    assert!(!report.passed && report.problems[0].contains("still fails"), "{:?}", report.problems);
    let plan = s.svc.plan_rig(req(json!({"path": s.model}))).unwrap();
    let hand = plan["manifest"]["modules"].as_array().unwrap().iter().find(|m| m["id"] == "hand.L").unwrap();
    assert_eq!(hand["offers"], json!(["wrist"]));
}

/// Where the names are the problem, a mapping is proposed and no file is repaired.
#[test]
fn a_mapping_comes_before_any_repair() {
    let s = Stage::new("good", "tailed", 60.);
    let mut m = model_tools::document::Model::read(&s.model).unwrap();
    for (i, n) in m.doc["nodes"].as_array_mut().unwrap().iter_mut().filter(|n| n["name"].as_str().unwrap().starts_with("Tail")).enumerate() {
        n["name"] = json!(format!("Bone{i}"));
    }
    std::fs::remove_file(&s.model).unwrap();
    m.export("model.glb").unwrap().0.write(s.dir.path()).unwrap();
    let job = s.start("appendage.0").unwrap();
    let mut options = job["proposal"]["options"].clone();
    assert!(job["proposal"]["changes"] == json!([]) && options["modules"]["appendage.0"]["kind"].is_null());
    options["modules"]["appendage.0"]["kind"] = json!("tail");
    let plan = s.svc.plan_rig(req(json!({"path": s.model, "options": options}))).unwrap();
    assert_eq!((&plan["ready"], &plan["repairs"]), (&json!(true), &json!([])));
}
