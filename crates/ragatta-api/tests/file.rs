//! Loading, saving and reloading the scene file.

use ragatta_api::service::{ApiResult, LoadSceneReq, ReloadSceneReq, SaveSceneReq, Service};
use ragatta_capture::{CaptureRequest, CaptureResult, Capturer, RuntimeError};
use ragatta_core::{AppState, Diff};
use serde_json::json;
use std::path::Path;

struct NoRenderer;
impl Capturer for NoRenderer {
    fn capture(&self, _: AppState, _: CaptureRequest) -> Result<CaptureResult, RuntimeError> {
        Err(RuntimeError::EngineUnavailable("test".into()))
    }
    fn shutdown(&self) {}
}

fn service(d: &Path) -> Service {
    Service::new(NoRenderer, d.join("out"), d.join("blobs")).unwrap()
}

fn load(svc: &Service, path: &Path) -> ApiResult {
    svc.load_scene(LoadSceneReq { path: Some(path.display().to_string()), scene: None })
}

fn save_as(svc: &Service, path: &Path) -> ApiResult {
    svc.save_scene(SaveSceneReq { path: Some(path.display().to_string()) })
}

fn edit(svc: &Service, focal: f32) {
    let light = json!({"id":"L","kind":"point","colorHex":"#ffffff","intensity":focal,"pos":[0,0,0]});
    svc.upsert_light(serde_json::from_value(json!({"id":"L","light":light})).unwrap()).unwrap();
}

fn scene(name: &str) -> String {
    json!({"schemaVersion":2,"id":"s","name":name}).to_string()
}

#[test]
fn nothing_is_written_until_a_save_and_the_file_keeps_its_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let (svc, file) = (service(d.path()), d.path().join("a.json"));
    std::fs::write(&file, scene("a")).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o664)).unwrap();
    let link = d.path().join("link.json");
    std::os::unix::fs::symlink(&file, &link).unwrap();
    load(&svc, &link).unwrap();
    edit(&svc, 2.0);
    svc.shutdown();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), scene("a"));
    svc.save_scene(SaveSceneReq::default()).unwrap();
    assert!(std::fs::read_to_string(&file).unwrap().contains("\"L\""));
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o664);
    assert!(link.is_symlink());
    assert_eq!(svc.file_status().unwrap()["unsavedChanges"], false);
}

#[test]
fn a_file_changed_or_removed_by_a_person_is_not_overwritten() {
    let d = tempfile::tempdir().unwrap();
    let (svc, file) = (service(d.path()), d.path().join("a.json"));
    std::fs::write(&file, scene("a")).unwrap();
    load(&svc, &file).unwrap();
    edit(&svc, 2.0);
    std::fs::write(&file, scene("theirs")).unwrap();
    assert_eq!(svc.save_scene(SaveSceneReq::default()).unwrap_err().status, 409);
    assert_eq!(save_as(&svc, &file).unwrap_err().status, 409, "naming the file does not go around the check");
    assert_eq!(svc.reload_scene(ReloadSceneReq::default()).unwrap_err().body["error"], "unsavedChanges");
    save_as(&svc, &d.path().join("mine.json")).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), scene("theirs"));
    assert!(svc.file_status().unwrap()["path"].as_str().unwrap().ends_with("mine.json"));
    std::fs::remove_file(d.path().join("mine.json")).unwrap();
    assert_eq!(svc.save_scene(SaveSceneReq::default()).unwrap_err().body["error"], "changedOnDisk");
}

#[test]
fn a_reload_drops_edits_only_when_asked_and_undo_brings_them_back() {
    let d = tempfile::tempdir().unwrap();
    let (svc, file) = (service(d.path()), d.path().join("a.json"));
    std::fs::write(&file, scene("a")).unwrap();
    load(&svc, &file).unwrap();
    edit(&svc, 2.0);
    std::fs::write(&file, scene("theirs")).unwrap();
    svc.reload_scene(ReloadSceneReq { discard: true }).unwrap();
    assert_eq!(svc.get_scene_summary().unwrap()["name"], "theirs");
    svc.dispatch(Diff::Undo).unwrap();
    assert!(svc.bus.state().active_scene().unwrap().lights.contains_key("L"));
    assert!(svc.file_status().unwrap()["path"].is_string());
    std::fs::write(&file, "{").unwrap();
    assert_eq!(svc.reload_scene(ReloadSceneReq { discard: true }).unwrap_err().status, 400);
    assert!(svc.bus.state().active_scene().unwrap().lights.contains_key("L"), "a broken file changes nothing");
}

#[test]
fn undoing_a_load_never_saves_the_old_scene_over_the_new_file() {
    let d = tempfile::tempdir().unwrap();
    let svc = service(d.path());
    let (a, b) = (d.path().join("a.json"), d.path().join("b.json"));
    std::fs::write(&a, scene("a")).unwrap();
    std::fs::write(&b, json!({"schemaVersion":2,"id":"t","name":"b"}).to_string()).unwrap();
    load(&svc, &a).unwrap();
    load(&svc, &b).unwrap();
    svc.dispatch(Diff::Undo).unwrap();
    assert_eq!(svc.save_scene(SaveSceneReq::default()).unwrap_err().body["error"], "noFile");
    assert_eq!(save_as(&svc, &b).unwrap_err().status, 409, "an existing file is never replaced");
    assert!(std::fs::read_to_string(&b).unwrap().contains("\"b\""));
}
