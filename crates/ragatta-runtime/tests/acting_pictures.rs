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

#[test]
fn a_report_has_each_hand_once_and_says_what_it_misses() {
    let cube: ragatta_core::AssetDef = serde_json::from_value(json!({"id": "BAR", "name": "bar", "sourceUri": "builtin:box", "pivot": [0, 0.5, 0]})).unwrap();
    // The left hand rests in its contact, and the right one goes to the bar, which is near or out of reach.
    let held = |z: f32| {
        let grip = json!({"path": "bar.glb", "half": [0.015, 0.015, 0.2], "R": [0, 0, -0.1], "position": [0, 1.1, z], "rotation": [0, 90, 0], "holds": [{"hand": "R"}]});
        let contacts = json!([{"limb": "leftHand", "target": [0.28, 0.95, 0.1]}, {"limb": "rightHand", "target": [-0.28, 0.95, 0.1]}]);
        let bar = json!({"id": "bar", "assetId": "BAR", "transform": {"pos": [0, 0, 0], "rot": [0, 0, 0], "scale": [0.03, 0.03, 0.4]}});
        let mut out = scene([true, false]);
        let actor = json!({"id": "a", "assetId": "F", "contacts": contacts, "score": {"prop": "bar", "data": {"version": 3, "grip": grip}}});
        out = ragatta_core::reconcile(&out, ragatta_core::Diff::ImportAsset { asset: cube.clone() }).unwrap().0;
        let all = &mut out.scenes.get_mut("S").unwrap().placements;
        all.insert("bar".into(), serde_json::from_value(bar).unwrap());
        all.insert("a".into(), serde_json::from_value(actor).unwrap());
        out
    };
    let engine = CaptureEngine::spawn(30);
    let seen = |z: f32| engine.observe(held(z), 160, 80).map(|all| all.into_iter().find(|o| o.id == "a").unwrap());
    let near = seen(0.35);
    if let Err(RuntimeError::EngineUnavailable(m)) = &near {
        eprintln!("SKIP: no render engine: {m}");
        return engine.shutdown();
    }
    let (near, far) = (near.unwrap(), seen(2.).unwrap());
    engine.shutdown();
    for (found, misses) in [(near, false), (far, true)] {
        let contacts = found.contacts.unwrap();
        assert_eq!(contacts.iter().map(|c| c.limb).collect::<Vec<_>>(), [ragatta_core::ContactLimb::LeftHand, ragatta_core::ContactLimb::RightHand]);
        assert!(contacts[0].residual_m < 1e-3, "{:?}", contacts[0]);
        assert_eq!((contacts[1].clamped, contacts[1].residual_m > 1.), (misses, misses), "{:?}", contacts[1]);
        assert!(contacts[1].residual_m.is_finite() && contacts[1].residual_m < if misses { 2. } else { 1e-3 });
    }
}
