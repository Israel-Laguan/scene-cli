//! Garments and sockets by the tags of the models through `Service`, without a renderer.

#[path = "../../ragatta-runtime/tests/common/body.rs"]
mod body;

use body::{Model, garment};
use ragatta_api::service::{LoadSceneReq, Service};
use ragatta_capture::{CaptureRequest, CaptureResult, Capturer, RuntimeError};
use ragatta_core::AppState;
use serde_json::{Value, json};
use std::path::Path;

struct NoFile;

impl Capturer for NoFile {
    fn capture(&self, _: AppState, r: CaptureRequest) -> Result<CaptureResult, RuntimeError> {
        Ok(CaptureResult { path: r.out_path, width: r.width, height: r.height, pass: r.pass, sha256: "fake".into() })
    }
    fn shutdown(&self) {}
}

fn service(dir: &Path) -> Service {
    let svc = Service::new(NoFile, dir.join("out"), dir.join("blobs")).unwrap();
    let camera = json!({"pos": [0, 1, 3], "target": [0, 1, 0], "focalLengthMm": 50});
    let cut = json!({"id": "c", "order": 1, "name": "c", "durationFrames": 9, "deterministicSeed": 0, "start": {"camera": camera}, "end": {"camera": camera}});
    svc.load_scene(LoadSceneReq { path: None, scene: Some(json!({"schemaVersion": 2, "id": "s", "name": "s", "cuts": [cut]})) }).unwrap();
    svc
}

fn import(svc: &Service, id: &str, path: &Path) -> Value {
    svc.import_asset(serde_json::from_value(json!({"path": path, "id": id})).unwrap()).unwrap()
}

fn add(svc: &Service, v: Value) {
    svc.add_placement(serde_json::from_value(v).unwrap()).unwrap();
}

fn update(svc: &Service, id: &str, v: Value) -> Result<Value, Value> {
    svc.update_placement(id.into(), serde_json::from_value(v).unwrap()).map_err(|e| e.body)
}

fn fit(svc: &Service, garments: &[&Path], license: &str) -> Result<Value, Value> {
    let provenance = json!({"author": "A", "sourceUrl": "u", "version": "1", "license": license});
    svc.fit_garments("BODY".into(), serde_json::from_value(json!({"garments": garments, "provenance": provenance})).unwrap()).map_err(|e| e.body)
}

#[test]
fn tags_choose_the_slot_and_the_joints_decide_whether_it_fits() {
    let d = tempfile::tempdir().unwrap();
    let svc = service(d.path());
    let file = |name: &str, model: Model| model.write(&d.path().join(format!("{name}.gltf")));
    let imported = import(&svc, "BODY", &file("body", body::body()));
    assert_eq!(imported["asset"]["modelSockets"]["hand_r"]["joint"], "hand.R");
    add(&svc, json!({"id": "a", "asset_id": "BODY"}));
    let tunic = file("tunic", garment("top", "tunic", &["torso", "wings"]));
    let shorts = file("shorts", garment("bottom", "", &["upper_legs"]));
    let before = svc.bus.state();
    let refused = [
        (file("large", Model { size: 1.1, ..garment("top", "large", &[]) }), "inverse bind pose mismatch on joint `pelvis`"),
        (file("alien", Model { spine: "spine_01", ..garment("top", "alien", &[]) }), "missing base joint `spine_01`"),
        (file("shoes", garment("feet", "shoes", &[])), "no slot `feet`, only top, bottom"),
        (file("other", body::body()), "no tag of a garment"),
        (d.path().join("gone.glb"), "garment `"),
    ];
    for (path, reason) in &refused {
        // The one that fits does not get in either.
        let error = fit(&svc, &[&tunic, path], "CC0-1.0").unwrap_err().to_string();
        assert!(error.contains(reason), "{error}");
    }
    assert!(fit(&svc, &[&tunic], "MIT").unwrap_err().to_string().contains("allowlist"));
    assert!(fit(&svc, &[], "CC0-1.0").is_err());
    assert_eq!(svc.bus.state(), before);

    let done = fit(&svc, &[&tunic, &shorts], "CC0-1.0").unwrap();
    assert_eq!((&done["fits"][0]["hides"], &done["fits"][0]["unknownRegions"]), (&json!(["torso"]), &json!(["wings"])));
    let slots = &done["assembly"]["slots"];
    assert!(slots["top"]["variants"]["tunic"]["sourceUri"].as_str().unwrap().ends_with("tunic.gltf"));
    assert_eq!(slots["bottom"]["variants"]["shorts"]["kind"], "skin", "without a variant in the tag, the file's name counts");
    // A second call adds to it, and one undo takes that back.
    let vest = file("vest", garment("top", "vest", &[]));
    let more = fit(&svc, &[&vest], "CC0-1.0").unwrap();
    assert_eq!(more["assembly"]["slots"]["top"]["variants"].as_object().unwrap().len(), 2);
    svc.undo().unwrap();
    assert_eq!(svc.get_scene().unwrap()["scene"]["assemblyOverrides"]["BODY"], done["assembly"]);
}

#[test]
fn a_socket_can_be_one_that_the_model_declares() {
    let d = tempfile::tempdir().unwrap();
    let svc = service(d.path());
    import(&svc, "BODY", &body::body().write(&d.path().join("body.gltf")));
    add(&svc, json!({"id": "a", "asset_id": "BODY"}));
    add(&svc, json!({"id": "b", "asset_id": "BODY"}));
    update(&svc, "a", json!({"sockets": [{"joint": "hand_r", "placementId": "b"}]})).unwrap();
    let error = update(&svc, "a", json!({"sockets": [{"joint": "tail", "placementId": "b"}]})).unwrap_err().to_string();
    assert!(error.contains("joint `tail`"), "the tag claims it, but the file has no such joint: {error}");
}

#[test]
fn every_skin_of_a_garment_has_to_fit() {
    let d = tempfile::tempdir().unwrap();
    let svc = service(d.path());
    import(&svc, "BODY", &body::body().write(&d.path().join("body.gltf")));
    let cloth = garment("top", "coat", &[]).write(&d.path().join("coat.gltf"));
    let original: Value = serde_json::from_slice(&std::fs::read(&cloth).unwrap()).unwrap();
    let write = |edit: &dyn Fn(&mut Value)| {
        let mut doc = original.clone();
        edit(&mut doc);
        std::fs::write(&cloth, doc.to_string()).unwrap();
        fit(&svc, &[&cloth], "CC0-1.0")
    };
    // A first skin without binds, which means identity, and a second one that fits and has the same joints.
    let two = |doc: &mut Value, drawn: bool| {
        let good = doc["skins"][0].clone();
        doc["skins"][0].as_object_mut().unwrap().remove("inverseBindMatrices");
        doc["skins"].as_array_mut().unwrap().push(good);
        let mesh = doc["nodes"].as_array().unwrap().len() - 1;
        let mut second = doc["nodes"][mesh].clone();
        second["skin"] = json!(1);
        doc["nodes"].as_array_mut().unwrap().push(second);
        doc["scenes"][0]["nodes"].as_array_mut().unwrap().push(json!(mesh + 1));
        if !drawn {
            doc["nodes"][mesh].as_object_mut().unwrap().remove("skin");
        }
    };
    let error = write(&|doc| two(doc, true)).unwrap_err().to_string();
    assert!(error.contains("inverse bind pose mismatch on joint `pelvis`"), "{error}");
    write(&|doc| two(doc, false)).unwrap();
}

/// A capturer that remembers which garment files each frame was compiled with.
#[derive(Clone, Default)]
struct Worn(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

impl Capturer for Worn {
    fn capture(&self, state: AppState, r: CaptureRequest) -> Result<CaptureResult, RuntimeError> {
        let assembly = state.compiled["a"].assembly.clone().unwrap();
        let choices = state.effective_placements().remove(0).assembly_choices;
        self.0.lock().unwrap().push(assembly.worn("top", &choices).unwrap().0.to_owned());
        NoFile.capture(state, r)
    }
    fn shutdown(&self) {}
}

/// A character is compiled with the clothes of the selected cut. Each cut still shows its own.
#[test]
fn a_character_wears_what_each_cut_chooses() {
    let d = tempfile::tempdir().unwrap();
    let worn = Worn::default();
    let svc = Service::new(worn.clone(), d.path().join("out"), d.path().join("blobs")).unwrap();
    let camera = json!({"pos": [0, 1, 3], "target": [0, 1, 0], "focalLengthMm": 50});
    let cut = |id: &str, order: u32| json!({"id": id, "order": order, "name": id, "durationFrames": 2, "deterministicSeed": 0, "start": {"camera": camera}, "end": {"camera": camera}});
    let scene = json!({"schemaVersion": 2, "id": "s", "name": "s", "cuts": [cut("c", 1), cut("d", 2)]});
    svc.load_scene(LoadSceneReq { path: None, scene: Some(scene) }).unwrap();
    let file = |name: &str, model: Model| model.write(&d.path().join(format!("{name}.gltf")));
    import(&svc, "BODY", &file("body", body::body()));
    add(&svc, json!({"id": "a", "asset_id": "BODY"}));
    let (tunic, vest) = (file("tunic", garment("top", "tunic", &["torso"])), file("vest", garment("top", "vest", &[])));
    fit(&svc, &[&tunic, &vest], "CC0-1.0").unwrap();
    svc.upsert_character(serde_json::from_value(json!({"id": "guest", "assetId": "BODY", "proportions": {"height": 1.1}})).unwrap()).unwrap();
    svc.set_placement_character("a".into(), serde_json::from_value(json!({"character_id": "guest"})).unwrap()).unwrap();
    let choose = |svc: &Service, anchor: &str, v: &str| {
        let changes = json!({anchor: {"placements": {"a": {"assemblyChoices": {"top": v}}}}});
        svc.change_cut("d".into(), serde_json::from_value(json!({"changes": changes})).unwrap()).unwrap()
    };
    choose(&svc, "end", "vest");
    let still = |cut: &str, frame: u32| {
        svc.capture_still(serde_json::from_value(json!({"cut_id": cut, "frame": frame, "out_path": "x.png"})).unwrap()).unwrap();
        worn.0.lock().unwrap().pop().unwrap()
    };
    assert_eq!([still("c", 0), still("d", 0), still("d", 1)], ["tunic", "tunic", "vest"]);
    svc.render_sequence(serde_json::from_value(json!({"cut_id": "d"})).unwrap()).unwrap();
    assert_eq!(std::mem::take(&mut *worn.0.lock().unwrap()), ["tunic", "vest"]);
    // Also while the other clothes are on the stage.
    svc.switch_cut("d".into(), serde_json::from_value(json!({"anchor": "end"})).unwrap()).unwrap();
    assert_eq!([still("c", 0), still("d", 1)], ["tunic", "vest"]);
    // A file that only a cut needs counts as missing too.
    std::fs::remove_file(&vest).unwrap();
    let summary = svc.get_scene_summary().unwrap();
    assert_eq!(summary["unresolvedDependencies"][0]["variant"], "vest", "{summary}");
}
