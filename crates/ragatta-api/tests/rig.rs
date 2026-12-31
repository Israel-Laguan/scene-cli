//! Planning a rig and importing it: nothing changes without a plan, every wing and tail moves on its own, and a garment that a tail
//! goes through is refused (#28).

use model_tools::document::{Model, index, list};
use ragatta_api::service::*;
use ragatta_runtime::CaptureEngine;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn creature(name: &str) -> String {
    format!("{}/../../tests/assets/models/creatures/{name}.glb", env!("CARGO_MANIFEST_DIR"))
}
fn req<T: serde::de::DeserializeOwned>(v: Value) -> T {
    serde_json::from_value(v).unwrap_or_else(|e| panic!("{e}"))
}

struct Stage {
    svc: Service,
    dir: tempfile::TempDir,
}

impl Stage {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let svc = Service::new(CaptureEngine::spawn(30), dir.path().join("out"), dir.path().join("blobs")).unwrap();
        Self { svc, dir }
    }
    fn plan(&self, path: &str, options: Value) -> Value {
        self.svc.plan_rig(req(json!({"path": path, "options": options}))).unwrap()
    }
    fn import(&self, path: &str, id: &str, options: Value, plan: &Value) -> ApiResult {
        self.svc.import_asset(req(json!({"path": path, "id": id, "rig": {"plan_id": plan, "options": options}})))
    }
    /// The picture of semantic colours of one creature from the front. None without a renderer.
    fn silhouette(&self, id: &str) -> Option<image::RgbImage> {
        let camera = json!({"pos": [0, 1.2, 5], "target": [0, 1.0, 0], "focalLengthMm": 50});
        let place =
            |pose: Value| json!({"c": {"id": "c", "assetId": id, "transform": {"pos": [0, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]}, "poseOrAnim": pose}});
        let scene = json!({"schemaVersion": 2, "id": "s", "name": "s", "fps": 24, "placements": place(json!("p")),
            "poseOverrides": {(id): self.svc.bus.state().active_scene().and_then(|s| s.pose_overrides.get(id)).map_or(json!({"p": {"id": "p", "label": "p", "rootOffset": [0, 0, 0]}}), |p| json!(p))},
            "cuts": [{"id": "c", "order": 1, "name": "c", "durationFrames": 1, "deterministicSeed": 0, "start": {"camera": camera}, "end": {"camera": camera}}]});
        self.svc.load_scene(req(json!({"scene": scene}))).unwrap();
        let r = self.svc.capture_still(req(json!({"cut_id": "c", "pass": "mask", "width": 200, "height": 120, "out_path": "s.png", "path_only": true})));
        match r {
            Err(e) if e.body.to_string().contains("engine unavailable") => {
                eprintln!("SKIP: no render engine: {}", e.body);
                None
            }
            r => Some(image::open(r.unwrap()["path"].as_str().unwrap()).unwrap().to_rgb8()),
        }
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.svc.shutdown();
    }
}

#[test]
fn a_plan_changes_nothing_and_only_its_own_id_imports() {
    let s = Stage::new();
    let before = s.svc.bus.state();
    let path = creature("winged");
    let plan = s.plan(&path, json!({}));
    assert_eq!((&plan["ready"], &plan["stops"]), (&json!(true), &json!([])));
    assert!(plan["text"].as_str().unwrap().contains("wing.L.0     supported   offers chain"), "{}", plan["text"]);
    let box_of = |option: &str| plan["controls"].as_array().unwrap().iter().find(|c| c["option"] == option).unwrap().clone();
    assert_eq!((&box_of("modules/wing.L.0/enabled")["value"], box_of("modules/wing.L.0/limitDeg")["range"].clone()), (&json!(true), json!([0.0, 180.0])));
    assert!(box_of("modules/jaw/enabled")["disabled"].is_string() && box_of("equipment/back/enabled")["disabled"].as_str().unwrap().contains("wing"));
    assert_eq!(s.svc.bus.state(), before);
    assert_eq!(std::fs::read_dir(s.dir.path().join("blobs")).map_or(0, |d| d.count()), 0, "a plan writes nothing");
    // Another file, other options and what is stopped are refused, and nothing is registered.
    for (options, id, status, code) in [
        (json!({}), json!("0000"), 409, "stalePlan"),
        (json!({"calibration": "hunched"}), plan["planId"].clone(), 409, "stalePlan"),
        (
            json!({"modules": {"tail.0": {"enabled": true}}}),
            s.plan(&path, json!({"modules": {"tail.0": {"enabled": true}}}))["planId"].clone(),
            422,
            "rigStopped",
        ),
    ] {
        let e = s.import(&path, "W", options, &id).unwrap_err();
        assert_eq!((e.status, e.body["error"].as_str()), (status, Some(code)));
    }
    assert_eq!(s.svc.bus.state(), before);
    let made = s.import(&path, "W", json!({}), &plan["planId"]).unwrap();
    assert_eq!((&made["rig"]["converted"], &made["rig"]["comparison"]["differs"]), (&json!(true), &json!([])));
    let asset = &s.svc.bus.state().library["W"];
    assert_eq!(asset.modules.as_ref().unwrap().plan_id, plan["planId"].as_str().unwrap());
    assert_eq!(asset.legacy_map["wing.R.0.2"].node(), "Wing_R_3");
    assert_eq!(asset.rig_profile.as_ref().unwrap().missing_core_bones.len(), 0);
    // The plain import knows nothing of it, as before.
    s.svc.import_asset(req(json!({"path": path, "id": "PLAIN"}))).unwrap();
    assert_eq!(s.svc.bus.state().library["PLAIN"].modules, None);
    // Both are there after a restart.
    let kept = ragatta_capture::rebake::load_generated_library(&s.dir.path().join("blobs")).unwrap();
    assert_eq!(kept.iter().find(|a| a.id == "W").unwrap().modules, asset.modules);
}

#[test]
fn each_wing_moves_on_its_own() {
    let s = Stage::new();
    let plan = s.plan(&creature("winged"), json!({}));
    s.import(&creature("winged"), "W", json!({}), &plan["planId"]).unwrap();
    let Some(rest) = s.silhouette("W") else { return };
    let changed = |joint: &str| {
        s.svc.upsert_pose("W".into(), "p".into(), req(json!({"bone_overrides": {(joint): [0, 0, 60]}}))).unwrap();
        let now = s.silhouette("W").unwrap();
        s.svc.upsert_pose("W".into(), "p".into(), req(json!({"bone_overrides": {(joint): null}}))).unwrap();
        // How many pixels change on the actor's right, which is on the left of the picture, and on its left.
        let half =
            |x: std::ops::Range<u32>| x.flat_map(|x| (0..120).map(move |y| (x, y))).filter(|(x, y)| now.get_pixel(*x, *y) != rest.get_pixel(*x, *y)).count();
        (half(0..100), half(100..200))
    };
    let (right, left) = (changed("wing.R.0.1"), changed("wing.L.0.1"));
    assert!(right.0 > 40 && right.1 == 0, "{right:?}");
    assert!(left.1 > 40 && left.0 == 0, "{left:?}");
}

/// A creature and a garment for it, with the joints and the tag that the check wants.
fn dressed(dir: &Path, source: &Path, tag: impl FnOnce(&mut Value), name: &str) -> PathBuf {
    let mut m = Model::read(source).unwrap();
    tag(&mut m.doc["scenes"][0]["extras"]["il_teatrino"]);
    m.export(name).unwrap().0.write(dir).unwrap()
}

#[test]
fn trousers_need_an_opening_for_a_tail() {
    let s = Stage::new();
    let plan = s.plan(&creature("tailed"), json!({}));
    s.import(&creature("tailed"), "T", json!({}), &plan["planId"]).unwrap();
    let made = PathBuf::from(&s.svc.bus.state().library["T"].source_uri);
    let body = dressed(s.dir.path(), &made, |t| t["slots"] = json!(["bottom"]), "body.glb");
    let skeleton = Model::read(&body).unwrap().doc["scenes"][0]["extras"]["il_teatrino"]["skeleton"].clone();
    let garment =
        |openings: Value| json!({"schema": 1, "kind": "garment", "skeleton": skeleton, "slot": "bottom", "variant": "trousers", "openings": openings});
    let plain = dressed(s.dir.path(), &made, |t| *t = garment(json!([])), "plain.glb");
    let open = dressed(s.dir.path(), &made, |t| *t = garment(json!(["tail"])), "open.glb");
    s.svc.import_asset(req(json!({"path": body, "id": "B"}))).unwrap();
    assert!(s.svc.bus.state().library["B"].modules.is_some());
    s.svc.load_scene(req(json!({"scene": {"schemaVersion": 2, "id": "s", "name": "s", "fps": 24, "placements": {}}}))).unwrap();
    let fit = |path: &Path| {
        let provenance = json!({"author": "scene-cli", "sourceUrl": "local", "version": "1", "license": "CC0-1.0"});
        s.svc.fit_garments("B".into(), req(json!({"garments": [path], "provenance": provenance})))
    };
    let why = fit(&plain).unwrap_err().body["detail"].to_string();
    assert!(why.contains("tail.0") && why.contains("openings"), "{why}");
    assert_eq!(fit(&open).unwrap()["fits"][0]["slot"], "bottom");
    // An opening of something that hangs on the trousers is none of theirs.
    let mut m = Model::read(&plain).unwrap();
    m.doc["nodes"][0]["extras"] = json!({"il_teatrino": {"schema": 1, "kind": "prop", "openings": ["tail"]}});
    let buckle = m.export("buckle.glb").unwrap().0.write(s.dir.path()).unwrap();
    assert!(fit(&buckle).unwrap_err().body["detail"].to_string().contains("openings"));
    // Nor is that of a tag that nobody can read.
    m.doc["nodes"][0]["extras"] = m.doc["scenes"][0]["extras"].take();
    m.doc["scenes"][0]["extras"] = json!({"il_teatrino": {"schema": 1, "kind": "garment", "openings": ["tail"]}});
    let torn = m.export("torn.glb").unwrap().0.write(s.dir.path()).unwrap();
    assert!(fit(&torn).unwrap_err().body["detail"].to_string().contains("openings"));
    // The same for the body: a tag that nobody can read says nothing about its parts.
    let mut m = Model::read(&body).unwrap();
    m.doc["nodes"][0]["extras"] = m.doc["scenes"][0]["extras"].take();
    m.doc["scenes"][0]["extras"] = json!({"il_teatrino": {"schema": 1, "kind": "canonical_humanoid", "modules": {"version": 2}}});
    let odd = m.export("odd.glb").unwrap().0.write(s.dir.path()).unwrap();
    assert_eq!(ragatta_capture::fitting::fit(&odd, &open).unwrap().slot, "bottom");
    // Modules of a later version are refused, also without a plan.
    let later = dressed(s.dir.path(), &made, |t| t["modules"] = json!({"version": 2}), "later.glb");
    let e = s.svc.import_asset(req(json!({"path": later, "id": "LATER"}))).unwrap_err();
    assert!(e.status == 400 && !s.svc.bus.state().library.contains_key("LATER"), "{}", e.body);
}

/// What the tag says is what the file has, for a reader that only knows glTF.
#[test]
fn the_derived_file_says_where_its_modules_are() {
    let s = Stage::new();
    let options = json!({"modules": {"tail.0": {"limitDeg": 25}}});
    let plan = s.plan(&creature("tailed"), options.clone());
    s.import(&creature("tailed"), "T", options, &plan["planId"]).unwrap();
    let doc = Model::read(Path::new(&s.svc.bus.state().library["T"].source_uri)).unwrap().doc;
    let tail = list(&doc["scenes"][0]["extras"]["il_teatrino"]["modules"], "modules").iter().find(|m| m["id"] == "tail.0").unwrap();
    assert_eq!((&tail["limitDeg"], tail["joints"].as_array().unwrap().len()), (&json!(25.0), 4));
    for j in list(tail, "joints") {
        assert_eq!(doc["nodes"][index(&j["node"]["index"]).unwrap()]["name"], j["node"]["name"]);
    }
}
