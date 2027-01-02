//! The scene of the comparison: the Rocketbox avatar and CesiumMan, both in the shared walk, in the builtin room.

use ragatta_core::{AppState, Diff, load_library_file, load_scene_file, reconcile};
use serde_json::{from_value, json};
use std::collections::BTreeMap;
use std::path::Path;

pub const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Both actors `seconds` into the walk, and the face of the avatar with these weights.
pub fn walkers(seconds: f32, face: &[(&str, f32)]) -> AppState {
    let root = Path::new(ROOT);
    let avatar = root.join("tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb").canonicalize().unwrap();
    let store = tempfile::tempdir().unwrap();
    let blobs = ragatta_capture::blob::BlobStore::open(store.path()).unwrap();
    let mut woman = ragatta_capture::ingest::prepare_import(&avatar, &blobs, None).unwrap().asset;
    (woman.id, woman.source_uri) = ("F".into(), avatar.display().to_string());
    ragatta_capture::character::read_skeleton_tag(&mut woman, true).unwrap();
    ragatta_capture::character::profile_asset(&mut woman).unwrap();

    let mut assets = load_library_file(&root.join("assets/test/test-library.json")).unwrap();
    assets.push(woman);
    for kind in ["box", "room"] {
        assets.push(from_value(json!({"id": kind, "name": kind, "sourceUri": format!("builtin:{kind}")})).unwrap());
    }
    let mut state = assets.into_iter().fold(AppState::default(), |s, asset| reconcile(&s, Diff::ImportAsset { asset }).unwrap().0);

    // Only its walk and its light are used.
    let mut scene = load_scene_file(&root.join("docs/spikes/walk-to-stand.scene.json")).unwrap();
    scene.cuts.clear();
    let at = |x: f32, turn: f32, scale: [f32; 3]| json!({"pos": [x, 0, 0], "rot": [0, turn, 0], "scale": scale});
    let weights: BTreeMap<_, _> = face.iter().copied().collect();
    scene.placements = from_value(json!({
        "room": {"id": "room", "assetId": "room"},
        "crate": {"id": "crate", "assetId": "box", "transform": {"pos": [-1.5, 0, -1], "rot": [0, 0.4, 0], "scale": [0.6, 0.9, 0.6]}, "materialOverrides": {"color": "#b5402a"}},
        "man": {"id": "man", "assetId": "TEST-CESIUMMAN", "transform": at(0.6, -0.5, [1.; 3]), "poseOrAnim": "canonical:clip/walk", "animTimeSec": seconds},
        "woman": {"id": "woman", "assetId": "F", "transform": at(-0.4, 0.4, [1.; 3]), "poseOrAnim": "canonical:clip/walk", "animTimeSec": seconds, "morphWeights": weights},
    }))
    .unwrap();
    state = reconcile(&state, Diff::LoadScene { scene }).unwrap().0;
    let camera = &mut state.active_camera;
    (camera.pos, camera.target, camera.focal_length_mm) = ([0., 1.4, 3.6], [0., 0.85, 0.], 35.);
    state
}

/// The same scene with the camera at the avatar's face.
pub fn close_up(mut state: AppState) -> AppState {
    let camera = &mut state.active_camera;
    (camera.pos, camera.target, camera.focal_length_mm) = ([-0.1, 1.62, 0.95], [-0.4, 1.6, 0.05], 50.);
    state
}
