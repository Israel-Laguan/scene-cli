//! The real program over MCP stdio, on the committed fixture models.

use serde_json::{Value, json};
use std::process::{Child, Command, Stdio};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const LIBRARY: [&str; 2] = ["--library", "assets/test/test-library.json"];

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn spawn(out_dir: &std::path::Path, args: &[&str]) -> Server {
    Server(
        Command::new(env!("CARGO_BIN_EXE_scene-cli"))
            .current_dir(ROOT)
            .arg("mcp")
            .args(args)
            .args(["--software", "--out-dir"])
            .arg(out_dir)
            .arg("--blob-dir")
            .arg(out_dir.join("blobs"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    )
}

#[path = "common/authoring.rs"]
mod authoring;
#[path = "common/stdio.rs"]
mod stdio;

#[test]
fn authoring_script() {
    let d = tempfile::tempdir().unwrap();
    let mut client = stdio::Client::new(d.path(), &LIBRARY);
    let file = d.path().join("motion.json").display().to_string();
    authoring::mcp(|req| client.rpc(req), &file);
}

/// A person and an agent on one file: the log, a refused save, a reload, and `status` on the result.
#[test]
fn a_scene_file_is_shared_with_a_person() {
    let d = tempfile::tempdir().unwrap();
    let scene = d.path().join("shot.json");
    let log = d.path().join("run.log");
    std::fs::write(&scene, r#"{"schemaVersion":2,"id":"s","name":"first"}"#).unwrap();
    let (scene_arg, log_arg) = (scene.to_str().unwrap(), log.to_str().unwrap());
    let mut client = stdio::Client::new(d.path(), &[&LIBRARY[..], &["--scene", scene_arg, "--log", log_arg]].concat());
    client.call("upsert_light", json!({"id":"key","light":{"id":"key","kind":"point","colorHex":"#ffffff","intensity":2.0,"pos":[0,2,0]}}));
    assert_eq!(client.call("get_scene_summary", json!({}))["file"]["unsavedChanges"], true);
    std::fs::write(&scene, r#"{"schemaVersion":2,"id":"s","name":"by hand"}"#).unwrap();
    let refused = client.rpc(json!({"jsonrpc":"2.0","id":99,"method":"tools/call","params":{"name":"save_scene","arguments":{}}}));
    assert!(refused["result"]["isError"] == true && refused.to_string().contains("changedOnDisk"), "{refused}");
    assert!(std::fs::read_to_string(&scene).unwrap().contains("by hand"));
    client.call("reload_scene", json!({"discard":true}));
    client.call("upsert_light", json!({"id":"key","light":{"id":"key","kind":"point","colorHex":"#ffffff","intensity":3.0,"pos":[0,2,0]}}));
    client.call("save_scene", json!({}));
    // The log has its own thread, and dropping the client kills the program.
    for _ in 0..200 {
        if std::fs::read_to_string(&log).unwrap().contains("savedTo") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    drop(client);

    let log = std::fs::read_to_string(log).unwrap();
    assert!(log.lines().all(|l| serde_json::from_str::<Value>(l).is_ok()) && log.contains("savedTo"), "{log}");
    let out = Command::new(env!("CARGO_BIN_EXE_scene-cli"))
        .current_dir(ROOT)
        .args(["status", "--scene", scene_arg, "--blob-dir"])
        .arg(d.path().join("blobs"))
        .args(LIBRARY)
        .output()
        .unwrap();
    let status: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
    assert_eq!((&status["name"], &status["counts"]["lights"], &status["file"]["unsavedChanges"]), (&json!("by hand"), &json!(1), &json!(false)));
}

/// The avatar's textures are files beside it. An imported model must keep them and still be there after a restart.
#[test]
fn an_imported_model_keeps_its_textures_and_survives_a_restart() {
    let d = tempfile::tempdir().unwrap();
    let model = std::path::Path::new(ROOT).join("tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb").canonicalize().unwrap();
    let scene = d.path().join("s.json");
    std::fs::write(&scene, r#"{"schemaVersion":2,"id":"s","name":"s","placements":{"w":{"id":"w","assetId":"WOMAN"}}}"#).unwrap();
    let args = [&LIBRARY[..], &["--scene", scene.to_str().unwrap()]].concat();
    let shot = |client: &mut stdio::Client| {
        client.call("set_camera", json!({"pos":[0.5,1.0,4.0],"target":[0,0.9,0],"focal_length_mm":35}));
        client.call("capture_photo", json!({"width":128,"height":128,"out_path":"w.png","path_only":true}))["sha256"].clone()
    };
    let mut client = stdio::Client::new(d.path(), &args);
    let missing = client.call("get_scene_summary", json!({}))["unresolvedDependencies"].clone();
    assert_eq!(missing[0]["reason"], "missingAsset");
    let asset = client.call("import_asset", json!({"path":model,"id":"WOMAN"}));
    assert_eq!(asset["asset"]["sourceUri"], json!(model));
    let first = shot(&mut client);
    drop(client);
    let mut client = stdio::Client::new(d.path(), &args);
    assert_eq!(client.call("get_scene_summary", json!({}))["unresolvedDependencies"], json!([]));
    assert_eq!(shot(&mut client), first);
}

/// A score over MCP: it changes the picture, a cut plays it, and it is in the saved file.
#[test]
fn a_score_acts_in_photos_cuts_and_after_a_restart() {
    let d = tempfile::tempdir().unwrap();
    let model = std::path::Path::new(ROOT).join("tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb").canonicalize().unwrap();
    let scene = d.path().join("s.json");
    let camera = json!({"pos": [0, 1.6, 0.9], "target": [0, 1.6, 0], "focalLengthMm": 50});
    let cut = json!({"id": "c", "order": 1, "name": "c", "durationFrames": 60, "deterministicSeed": 0, "start": {"camera": camera}, "end": {"camera": camera}});
    let light = json!({"key": {"id": "key", "kind": "directional", "colorHex": "#ffffff", "intensity": 2, "pos": [1, 3, 3]}});
    std::fs::write(&scene, json!({"schemaVersion": 2, "id": "s", "name": "s", "fps": 30, "lights": light, "cuts": [cut]}).to_string()).unwrap();
    let args = [&LIBRARY[..], &["--scene", scene.to_str().unwrap()]].concat();
    let still = |client: &mut stdio::Client, frame: u32| {
        let shot = client.call("capture_still", json!({"cut_id": "c", "frame": frame, "width": 96, "height": 96, "out_path": "s.png", "path_only": true}));
        assert_eq!(shot["warnings"], json!([]));
        shot["sha256"].clone()
    };
    let mut client = stdio::Client::new(d.path(), &args);
    client.call("import_asset", json!({"path": model, "id": "WOMAN"}));
    client.call("add_placement", json!({"id": "w", "asset_id": "WOMAN"}));
    let plain = still(&mut client, 30);
    let data = json!({"version": 3, "tracks": {"surprised": [[15, 0], [30, 1]]}});
    client.call("update_placement", json!({"id": "w", "score": {"data": data}}));
    let (before, acting) = (still(&mut client, 10), still(&mut client, 30));
    assert!(before == plain && acting != plain, "the score starts at frame 15");
    assert_eq!(still(&mut client, 10), before, "seeking back");
    client.call("save_scene", json!({}));
    drop(client);
    let saved: Value = serde_json::from_slice(&std::fs::read(&scene).unwrap()).unwrap();
    assert_eq!(saved["placements"]["w"]["score"], json!({"data": data}));
    let mut client = stdio::Client::new(d.path(), &args);
    assert_eq!(still(&mut client, 30), acting);
}
