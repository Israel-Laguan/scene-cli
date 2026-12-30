//! Scores in rendered pictures. Il Teatrino needed a fix for faces that showed the expression of another actor when they came into
//! view, which is every picture here, because each one starts from an empty world.

#[path = "common/world.rs"]
mod world;

use ragatta_core::{AppState, RenderPassMode};
use ragatta_runtime::{CaptureEngine, CaptureRequest, RuntimeError};
use serde_json::json;
use world::{asset, avatar, state};

/// Two actors a metre apart, each with an expression.
fn scene(shown: [bool; 2]) -> AppState {
    let actor = |id: &str, x: f32, expression: &str, visible: bool| {
        json!({"id": id, "assetId": "F", "visible": visible, "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]},
            "score": {"data": {"version": 3, "tracks": {expression: [[0, 1]]}}}})
    };
    let placements = json!({"a": actor("a", -0.5, "surprised", shown[0]), "b": actor("b", 0.5, "in_pain", shown[1])});
    let light = json!({"id": "key", "kind": "directional", "colorHex": "#ffffff", "intensity": 2, "pos": [0, 2, 4]});
    let mut state = state([asset("F", &avatar())], json!({"placements": placements, "lights": {"key": light}}));
    (state.active_camera.pos, state.active_camera.target, state.active_camera.focal_length_mm) = ([0., 1.6, 2.4], [0., 1.6, 0.], 45.);
    state
}

/// The pixels of one head, above the arms, which reach over to the other actor.
fn face(picture: &image::RgbImage, right: bool) -> Vec<u8> {
    let x = if right { 204 } else { 80 };
    image::imageops::crop_imm(picture, x, 52, 36, 40).to_image().into_raw()
}

#[test]
fn every_actor_shows_its_own_expression() {
    let dir = tempfile::tempdir().unwrap();
    let engine = CaptureEngine::spawn(30);
    let shot = |shown: [bool; 2]| {
        let req = CaptureRequest { width: 320, height: 160, pass: RenderPassMode::PbrLit, out_path: dir.path().join("p.png") };
        engine.capture(scene(shown), req).map(|r| image::open(r.path).unwrap().to_rgb8())
    };
    let both = shot([true, true]);
    if let Err(RuntimeError::EngineUnavailable(m)) = &both {
        eprintln!("SKIP: no render engine: {m}");
        return engine.shutdown();
    }
    let (both, left, right, none) = (both.unwrap(), shot([true, false]).unwrap(), shot([false, true]).unwrap(), shot([false, false]).unwrap());
    engine.shutdown();
    assert!(face(&left, false) != face(&none, false) && face(&right, true) != face(&none, true), "the heads are where the test looks");
    assert!(face(&both, false) == face(&left, false), "the left face depends on the other actor");
    assert!(face(&both, true) == face(&right, true), "the right face depends on the other actor");
}
