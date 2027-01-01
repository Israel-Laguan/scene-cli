use ragatta_api::service::{CheckCanonicalFkReq, ExportSceneReq, ImportCanonicalClipReq, UpsertCanonicalPoseReq};
use ragatta_capture::{CaptureRequest, CaptureResult, Capturer, RuntimeError};
use ragatta_core::{AppState, Diff, load_library_file, load_scene_file, reconcile, state_at};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

struct FakeCapturer;
impl Capturer for FakeCapturer {
    fn capture(&self, _state: AppState, req: CaptureRequest) -> Result<CaptureResult, RuntimeError> {
        Ok(CaptureResult { path: req.out_path, width: req.width, height: req.height, pass: req.pass, sha256: "fake".into() })
    }
    fn shutdown(&self) {}
}

fn setup_service() -> (tempfile::TempDir, Arc<ragatta_api::service::Service>) {
    let dir = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let svc = Arc::new(ragatta_api::service::Service::new(FakeCapturer, dir.path().join("out"), dir.path().join("blobs")).unwrap());
    for asset in load_library_file(&root.join("assets/test/test-library.json")).unwrap() {
        svc.dispatch(Diff::ImportAsset { asset }).unwrap();
    }
    let scene = load_scene_file(&root.join("assets/test/scene.json")).unwrap();
    svc.dispatch(Diff::LoadScene { scene }).unwrap();
    (dir, svc)
}

#[test]
fn canonical_service_fk_check_and_file_roundtrip() {
    let (_dir, svc) = setup_service();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cesium_id = svc.bus.state().library.values().find(|a| a.source_uri.contains("CesiumMan")).unwrap().id.clone();

    // 1. Generate rig profile
    let prof = svc.generate_rig_profile(cesium_id.clone()).unwrap();
    assert_eq!(prof["missingCoreBones"].as_array().unwrap().len(), 0);

    // 2. Upsert canonical pose from S-013 JSON
    let s013: Value = serde_json::from_str(&std::fs::read_to_string(root.join("docs/spikes/pose.example.json")).unwrap()).unwrap();
    svc.upsert_canonical_pose("sit".into(), UpsertCanonicalPoseReq { label: Some("Sit".into()), pose: None, s013_pose: Some(s013) }).unwrap();

    // 3. FK check on pose
    let fk = svc.check_canonical_fk(CheckCanonicalFkReq { asset_id: cesium_id.clone(), pose_id: Some("sit".into()), ..Default::default() }).unwrap();
    assert_eq!(fk["passed"], json!(true), "FK failed: {fk}");

    // 4. Import canonical clip from CesiumMan.glb
    svc.import_canonical_clip(ImportCanonicalClipReq {
        path: root.join("assets/test/CesiumMan.glb").display().to_string(),
        clip_id: "cesium_walk".into(),
        animation_name: None,
        label: None,
        looping: true,
    })
    .unwrap();

    // 5. FK check across all frames of imported clip
    let fk_clip = svc
        .check_canonical_fk(CheckCanonicalFkReq { asset_id: cesium_id, clip_id: Some("cesium_walk".into()), all_frames: true, ..Default::default() })
        .unwrap();
    assert_eq!(fk_clip["passed"], json!(true), "Clip FK failed: {fk_clip}");

    // 6. Undo removes clip, then re-import for file roundtrip
    svc.undo().unwrap();
    assert_eq!(svc.get_scene_summary().unwrap()["counts"]["canonicalClips"], json!(0));
    svc.import_canonical_clip(ImportCanonicalClipReq {
        path: root.join("assets/test/CesiumMan.glb").display().to_string(),
        clip_id: "cesium_walk".into(),
        animation_name: None,
        label: None,
        looping: true,
    })
    .unwrap();

    // 7. File save & reopen roundtrip preserves canonical poses & clips
    let path = _dir.path().join("canon.json").display().to_string();
    svc.save_scene(ragatta_api::service::SaveSceneReq { path: Some(path.clone()) }).unwrap();
    svc.load_scene(ragatta_api::service::LoadSceneReq { path: Some(path), scene: None }).unwrap();
    let summary = svc.get_scene_summary().unwrap();
    assert_eq!(summary["counts"]["canonicalPoses"], json!(1));
    assert_eq!(summary["counts"]["canonicalClips"], json!(1));

    // 8. Portable export succeeds
    svc.export_scene(ExportSceneReq { out_dir: Some("canon-export".into()) }).unwrap();

    // 9. state_at advances animTimeSec for canonical:clip/ selections
    let mut state = svc.bus.state();
    let scene_id = state.active_scene_id.clone().unwrap();
    let cut_id = state.active_scene().unwrap().cuts[0].id.clone();
    let pid = state.active_scene().unwrap().placements.keys().next().unwrap().clone();
    state = reconcile(
        &state,
        Diff::UpsertCanonicalClip {
            clip: ragatta_core::CanonicalClip {
                id: "w".into(),
                label: "W".into(),
                duration_sec: 1.0,
                sample_times_sec: vec![0.0, 1.0],
                bone_tracks: BTreeMap::new(),
                root_translation_hip_units: vec![[0.0; 3], [0.0; 3]],
                face_tracks: BTreeMap::new(),
                looping: true,
            },
        },
    )
    .unwrap()
    .0;
    state =
        reconcile(&state, Diff::SetPose { scene_id, placement_id: pid.clone(), pose_or_anim: "canonical:clip/w".into(), anim_time_sec: Some(0.0) }).unwrap().0;
    let s1 = state_at(&state, &cut_id, 1).unwrap();
    assert!(s1.active_scene().unwrap().placements[&pid].anim_time_sec.unwrap() > 0.0);
}

/// Two models with different licences: each stored copy, and the character made from one, is exported with its own.
#[test]
fn imported_and_rebaked_models_are_exported_with_their_own_licence() {
    use ragatta_api::service::RebakeCharacterReq;
    let (dir, svc) = setup_service();
    svc.load_scene(serde_json::from_value(json!({"scene": {"schemaVersion": 2, "id": "s", "name": "s"}})).unwrap()).unwrap();
    for (id, file) in [("A", "CesiumMan.glb"), ("B", "RiggedFigure.glb")] {
        let folder = dir.path().join(id);
        std::fs::create_dir(&folder).unwrap();
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/test").join(file), folder.join(file)).unwrap();
        std::fs::write(folder.join("LICENSE.txt"), format!("terms of {id}")).unwrap();
        std::fs::write(folder.join("notes.txt"), "private").unwrap();
        let import = json!({"id": id, "path": folder.join(file), "kind": "Character"});
        svc.import_asset(serde_json::from_value(import.clone()).unwrap()).unwrap();
        svc.import_asset(serde_json::from_value(import).unwrap()).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
    }
    svc.generate_rig_profile("A".into()).unwrap();
    let made = svc.rebake_character("A".into(), RebakeCharacterReq { height: Some(1.1), arms: None, legs: None }).unwrap();
    for id in ["A", "B", made["asset"]["id"].as_str().unwrap()] {
        svc.add_placement(serde_json::from_value(json!({"id": id, "asset_id": id})).unwrap()).unwrap();
    }
    let exported = svc.export_scene(ExportSceneReq { out_dir: Some("licensed".into()) }).unwrap();
    let assets = load_library_file(Path::new(exported["library"].as_str().unwrap())).unwrap();
    assert_eq!(assets.len(), 3);
    for asset in assets {
        let folder = Path::new(&asset.source_uri).parent().unwrap();
        let owner = if asset.id == "B" { "B" } else { "A" };
        assert_eq!(std::fs::read_to_string(folder.join("LICENSE.txt")).unwrap(), format!("terms of {owner}"), "{}", asset.id);
        assert_eq!(std::fs::read_dir(folder).unwrap().count(), 2, "only the model and its licence");
    }
}

#[test]
fn rebake_and_set_placement_asset_roundtrip() {
    let (dir, svc) = setup_service();
    let cesium_id = svc.bus.state().library.values().find(|a| a.source_uri.contains("CesiumMan")).unwrap().id.clone();
    svc.generate_rig_profile(cesium_id.clone()).unwrap();

    let r1 = svc.rebake_character(cesium_id.clone(), ragatta_api::service::RebakeCharacterReq { height: Some(1.1), arms: Some(0.9), legs: Some(1.2) }).unwrap();
    assert_eq!(r1["cacheHit"], json!(false));
    let rebake_id = r1["asset"]["id"].as_str().unwrap().to_string();

    let r2 = svc.rebake_character(cesium_id.clone(), ragatta_api::service::RebakeCharacterReq { height: Some(1.1), arms: Some(0.9), legs: Some(1.2) }).unwrap();
    assert_eq!(r2["cacheHit"], json!(true));

    let pid = svc.bus.state().active_scene().unwrap().placements.keys().next().unwrap().clone();
    let orig_asset = svc.bus.state().active_scene().unwrap().placements[&pid].asset_id.clone();
    svc.set_placement_asset(pid.clone(), ragatta_api::service::SetPlacementAssetReq { asset_id: rebake_id.clone() }).unwrap();
    assert_eq!(svc.bus.state().active_scene().unwrap().placements[&pid].asset_id, rebake_id);
    svc.undo().unwrap();
    assert_eq!(svc.bus.state().active_scene().unwrap().placements[&pid].asset_id, orig_asset);

    assert_eq!(ragatta_capture::rebake::load_generated_library(&dir.path().join("blobs")).unwrap().len(), 1);
}
