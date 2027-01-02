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
    let saved = serde_json::to_value(ragatta_core::load_scene_file(&scene).unwrap()).unwrap();
    assert_eq!(saved["placements"]["w"]["score"], json!({"data": data}));
    let mut client = stdio::Client::new(d.path(), &args);
    assert_eq!(still(&mut client, 30), acting);
}

/// Runs the program on its own, with the models that were imported over MCP into `dir`.
fn alone(dir: &std::path::Path, args: &[&str]) -> Vec<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_scene-cli"))
        .current_dir(ROOT)
        .args(args)
        .args(LIBRARY)
        .args(["--software", "--width", "96", "--height", "96", "--blob-dir"])
        .arg(dir.join("blobs"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let shots: Value = serde_json::from_slice(&out.stdout).unwrap();
    let all = shots.as_array().cloned().unwrap_or_else(|| vec![shots]);
    all.iter().map(|s| s["sha256"].as_str().unwrap().to_owned()).collect()
}

/// An actor that was imported over MCP is the same one in `photo`, `cuts` and `sequence`, with what its cut sets, and in a take.
#[test]
fn an_imported_actor_plays_its_cut_in_every_command_and_take() {
    let d = tempfile::tempdir().unwrap();
    let model = std::path::Path::new(ROOT).join("tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb").canonicalize().unwrap();
    let scene = d.path().join("s.json");
    let camera = |x: f32| json!({"pos": [x, 1.2, 3], "target": [0, 1, 0], "focalLengthMm": 35});
    let cut = |id: &str, order: u32| json!({"id": id, "order": order, "name": id, "durationFrames": 3, "deterministicSeed": 0, "start": {"camera": camera(0.0)}, "end": {"camera": camera(1.0)}});
    let light = json!({"key": {"id": "key", "kind": "directional", "colorHex": "#ffffff", "intensity": 2, "pos": [1, 3, 3]}});
    // The file has the second cut first.
    std::fs::write(&scene, json!({"schemaVersion": 2, "id": "s", "name": "s", "fps": 30, "lights": light, "cuts": [cut("b", 2), cut("a", 1)]}).to_string())
        .unwrap();
    let path = scene.to_str().unwrap();
    let args = [&LIBRARY[..], &["--scene", path]].concat();
    let mut client = stdio::Client::new(d.path(), &args);
    client.call("import_asset", json!({"path": model, "id": "WOMAN"}));
    client.call("add_placement", json!({"id": "w", "asset_id": "WOMAN", "name": "Anna"}));
    let turned = json!({"rot": [0, 0.7, 0], "pos": [0.3, 0, 0]});
    let acting = json!({"data": {"version": 3, "tracks": {"surprised": [[0, 1]]}}});
    client.call("change_cut", json!({"id": "a", "changes": {"both": {"placements": {"Anna": {"transform": turned, "score": acting}}}}}));
    let still = |client: &mut stdio::Client, cut: &str, frame: u32, take: bool| {
        client.call("capture_still", json!({"cut_id": cut, "frame": frame, "width": 96, "height": 96, "path_only": true, "take": take}))
    };
    let taken = still(&mut client, "a", 1, true);
    assert_eq!((&taken["take"], &taken["warnings"]), (&json!(1), &json!([])));
    let expected: Vec<_> = (0..3).map(|f| still(&mut client, "a", f, false)["sha256"].as_str().unwrap().to_owned()).collect();
    assert_eq!(expected[1], taken["sha256"].as_str().unwrap());
    let other = still(&mut client, "b", 0, false)["sha256"].as_str().unwrap().to_owned();
    assert_ne!(expected[0], other, "the other cut has the actor as the scene does");
    client.call("save_scene", json!({}));
    drop(client);

    let out = |name: &str| d.path().join(name).display().to_string();
    assert_eq!(alone(d.path(), &["photo", "--scene", path, "--cut", "a", "--out", &out("p.png")]), expected[..1]);
    assert_eq!(alone(d.path(), &["sequence", "--scene", path, "--cut", "a", "--out-dir", &out("seq")]), expected);
    // An edit of a cut saves them in the order of the film.
    let cuts = alone(d.path(), &["cuts", "--scene", path, "--out-dir", &out("cuts")]);
    assert_eq!((&cuts[0], &cuts[1], &cuts[2]), (&expected[0], &expected[2], &other));
    let empty = tempfile::tempdir().unwrap();
    assert_ne!(
        alone(empty.path(), &["photo", "--scene", path, "--cut", "a", "--out", &out("q.png")]),
        expected[..1],
        "without the imports there is a placeholder"
    );

    // Restarted, changed and back to the take.
    let mut client = stdio::Client::new(d.path(), &args);
    client.call("update_placement", json!({"id": "w", "transform": {"pos": [9, 0, 0]}}));
    client.call("change_cut", json!({"id": "a", "changes": {"both": {"placements": {"w": null}, "camera": {"verticalFovDeg": 20}}}}));
    assert_ne!(still(&mut client, "a", 1, false)["sha256"], taken["sha256"]);
    let back = client.call("load_take", json!({"id": "a", "take": 1}));
    assert_eq!((&back["loaded"]["problems"], &back["savedAs"]), (&json!([]), &json!(1)), "{back}");
    assert_eq!(still(&mut client, "a", 1, false)["sha256"], taken["sha256"]);
    client.call("undo", json!({}));
    assert_eq!(client.call("inspect_cut", json!({"id": "a"}))["savedAs"], Value::Null);
}
