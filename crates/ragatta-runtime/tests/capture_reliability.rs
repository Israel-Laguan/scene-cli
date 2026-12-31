//! What a picture may wait for, what is left after one that failed, and that a changed file is read again (IT-CAPTURE-001, 004, 005).

use ragatta_core::{AppState, Diff, RenderPassMode, load_library_file, load_scene_file, reconcile};
use ragatta_runtime::{CaptureEngine, CaptureRequest, RuntimeError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn library() -> AppState {
    let mut state = AppState::default();
    for asset in load_library_file(&Path::new(ROOT).join("assets/test/test-library.json")).unwrap() {
        state = reconcile(&state, Diff::ImportAsset { asset }).unwrap().0;
    }
    state
}

fn fixture() -> AppState {
    let scene = load_scene_file(&Path::new(ROOT).join("assets/test/scene.json")).unwrap();
    reconcile(&library(), Diff::LoadScene { scene }).unwrap().0
}

/// The fixture with a triangle in a file of its own, whose vertices are in `triangle.bin` beside it.
fn with_triangle(dir: &Path) -> AppState {
    let doc = serde_json::json!({
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "triangle", "mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [-1, 0, 0], "max": [1, 2, 0]}],
        "bufferViews": [{"buffer": 0, "byteLength": 36}],
        "buffers": [{"uri": "triangle.bin", "byteLength": 36}],
    });
    std::fs::write(dir.join("triangle.gltf"), doc.to_string()).unwrap();
    let mut state = fixture();
    let id = state.active_scene_id.clone().unwrap();
    let asset = serde_json::json!({"id": "TRI", "kind": "Prop", "name": "TRI", "sourceUri": dir.join("triangle.gltf")});
    state = reconcile(&state, Diff::ImportAsset { asset: serde_json::from_value(asset).unwrap() }).unwrap().0;
    let placement = serde_json::json!({"id": "tri", "assetId": "TRI", "name": "tri", "transform": {"pos": [0, 0, 1], "rot": [0, 0, 0], "scale": [1, 1, 1]}});
    reconcile(&state, Diff::AddPlacement { scene_id: id, placement: serde_json::from_value(placement).unwrap() }).unwrap().0
}

fn triangle(height: f32) -> Vec<u8> {
    [-1f32, 0., 0., 1., 0., 0., 0., height, 0.].iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn shot(engine: &CaptureEngine, state: &AppState, pass: RenderPassMode, out: PathBuf) -> Result<String, RuntimeError> {
    engine.capture(state.clone(), CaptureRequest { width: 160, height: 90, pass, out_path: out }).map(|r| r.sha256)
}

/// None if no renderer starts. CI fails on this note.
fn started(first: Result<String, RuntimeError>) -> Option<Result<String, RuntimeError>> {
    if let Err(RuntimeError::EngineUnavailable(m)) = &first {
        eprintln!("SKIP: no render engine: {m}");
        return None;
    }
    Some(first)
}

const PASSES: [RenderPassMode; 4] = [RenderPassMode::PbrLit, RenderPassMode::CelOutline, RenderPassMode::Depth, RenderPassMode::SemanticMask];

#[test]
fn a_cold_renderer_and_a_warm_one_draw_the_same_in_every_pass() {
    let dir = tempfile::tempdir().unwrap();
    let state = fixture();
    let warm = CaptureEngine::spawn(24);
    let mut first = vec![];
    for pass in PASSES {
        let Some(sum) = started(shot(&warm, &state, pass, dir.path().join("a.png"))) else { return warm.shutdown() };
        first.push(sum.expect("cold"));
    }
    // Backwards, so that each pass comes after another one than before.
    for (pass, sum) in PASSES.into_iter().zip(&first).rev() {
        assert_eq!(&shot(&warm, &state, pass, dir.path().join("b.png")).expect("warm"), sum, "{pass:?} on a warm renderer");
    }
    warm.shutdown();
    for (pass, sum) in PASSES.into_iter().zip(&first) {
        let cold = CaptureEngine::spawn(24);
        let again = shot(&cold, &state, pass, dir.path().join("c.png"));
        cold.shutdown();
        assert_eq!(&again.expect("cold"), sum, "{pass:?} as the first picture of a renderer");
    }
}

#[test]
fn a_picture_with_a_missing_file_fails_and_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (state, out) = (with_triangle(dir.path()), dir.path().join("out.png"));
    let engine = CaptureEngine::spawn(24);
    std::fs::write(&out, "the picture from before").unwrap();
    let Some(first) = started(shot(&engine, &state, RenderPassMode::PbrLit, out.clone())) else { return engine.shutdown() };
    assert!(matches!(&first, Err(RuntimeError::Asset(_))), "{first:?}");
    assert_eq!(std::fs::read(&out).unwrap(), b"the picture from before");
    // Another scene is not affected, and the same one works once the file is there.
    let plain = shot(&engine, &fixture(), RenderPassMode::PbrLit, dir.path().join("plain.png")).expect("another scene");
    std::fs::write(dir.path().join("triangle.bin"), triangle(2.)).unwrap();
    let found = shot(&engine, &state, RenderPassMode::PbrLit, out.clone()).expect("the file is there now");
    engine.shutdown();
    let fresh = CaptureEngine::spawn(24);
    let want = [shot(&fresh, &fixture(), RenderPassMode::PbrLit, dir.path().join("x.png")), shot(&fresh, &state, RenderPassMode::PbrLit, out)];
    fresh.shutdown();
    assert_eq!([plain, found], want.map(|w| w.expect("fresh")));
}

#[test]
fn a_changed_file_is_read_again() {
    let dir = tempfile::tempdir().unwrap();
    let state = with_triangle(dir.path());
    let mask = |engine: &CaptureEngine| shot(engine, &state, RenderPassMode::SemanticMask, dir.path().join("out.png"));
    std::fs::write(dir.path().join("triangle.bin"), triangle(2.)).unwrap();
    let engine = CaptureEngine::spawn(24);
    let Some(tall) = started(mask(&engine)) else { return engine.shutdown() };
    let tall = tall.expect("tall");
    // The same length, so only the date tells. It has to be another one.
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(dir.path().join("triangle.bin"), triangle(0.5)).unwrap();
    let small = mask(&engine).expect("small");
    engine.shutdown();
    let fresh = CaptureEngine::spawn(24);
    let want = mask(&fresh).expect("fresh");
    fresh.shutdown();
    assert_ne!(tall, small);
    assert_eq!(small, want, "a warm renderer shows the file as it is now");
}

/// A model without the node that its asset names is never complete.
#[test]
fn a_model_that_is_never_ready_ends_at_the_timeout_and_is_named() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("triangle.bin"), triangle(2.)).unwrap();
    let good = with_triangle(dir.path());
    let mut asset = good.library["TRI"].clone();
    asset.source_node = Some("nobody".into());
    let bad = reconcile(&good, Diff::ImportAsset { asset }).unwrap().0;
    let limit = Duration::from_secs(4);
    let engine = CaptureEngine::spawn_with_timeout(24, limit);
    let out = |name: &str| dir.path().join(name);
    let plain = shot(&engine, &good, RenderPassMode::PbrLit, out("a.png"));
    let Some(plain) = started(plain) else { return engine.shutdown() };
    let start = Instant::now();
    let late = shot(&engine, &bad, RenderPassMode::PbrLit, out("late.png"));
    let took = start.elapsed();
    let again = shot(&engine, &good, RenderPassMode::PbrLit, out("b.png"));
    engine.shutdown();
    let Err(RuntimeError::Timeout(what)) = &late else { panic!("{late:?}") };
    assert!(what.contains("placement `tri`"), "{what}");
    assert!(took >= limit && took < limit * 4, "{took:?}");
    assert!(!out("late.png").exists());
    assert_eq!(again.expect("the renderer goes on"), plain.expect("good"), "nothing of the failed picture is left");
    assert_eq!(ragatta_runtime::TIMEOUT, Duration::from_secs(30));
}

/// On a slow machine one frame can take longer than the limit. A picture that came after it ended the renderer.
#[test]
fn a_slow_frame_is_not_a_lost_picture() {
    let dir = tempfile::tempdir().unwrap();
    let mut scene = load_scene_file(&Path::new(ROOT).join("assets/test/scene.json")).unwrap();
    // Without models, only the picture itself has to arrive in time.
    scene.placements.clear();
    let state = reconcile(&AppState::default(), Diff::LoadScene { scene }).unwrap().0;
    let engine = CaptureEngine::spawn_with_timeout(24, Duration::from_micros(1));
    let take = || shot(&engine, &state, RenderPassMode::PbrLit, dir.path().join("out.png"));
    let Some(first) = started(take()) else { return engine.shutdown() };
    let next: Vec<_> = (0..4).map(|_| take()).collect();
    engine.shutdown();
    let first = first.expect("the first, which is the slowest");
    assert!(next.iter().all(|n| n.as_ref().is_ok_and(|n| *n == first)), "{next:?}");
}

/// Two walls in the same place: whichever is drawn last wins every pixel, so the order must come from the scene.
#[test]
fn surfaces_in_the_same_place_do_not_depend_on_what_was_loaded_first() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("triangle.bin"), triangle(2.)).unwrap();
    let state = with_triangle(dir.path());
    let id = state.active_scene_id.clone().unwrap();
    let mut both = state.clone();
    // The same shape from another file, so that both have their own mesh.
    std::fs::copy(dir.path().join("triangle.gltf"), dir.path().join("twin.gltf")).unwrap();
    let mut asset = state.library["TRI"].clone();
    (asset.id, asset.source_uri) = ("TWIN".into(), dir.path().join("twin.gltf").display().to_string());
    both = reconcile(&both, Diff::ImportAsset { asset }).unwrap().0;
    let mut twin = state.scenes[&id].placements["tri"].clone();
    (twin.id, twin.asset_id) = ("aaa".into(), "TWIN".into());
    let only_twin = |s: &AppState| {
        let hide = Diff::SetVisible { scene_id: id.clone(), placement_id: "tri".into(), visible: false };
        reconcile(s, hide).unwrap().0
    };
    both = reconcile(&both, Diff::AddPlacement { scene_id: id.clone(), placement: twin }).unwrap().0;
    let mut sums = vec![];
    for warm_up in [Some(state.clone()), Some(only_twin(&both)), None] {
        let engine = CaptureEngine::spawn(24);
        if let Some(first) = warm_up {
            let Some(first) = started(shot(&engine, &first, RenderPassMode::SemanticMask, dir.path().join("w.png"))) else { return engine.shutdown() };
            first.expect("warm-up");
        }
        let sum = shot(&engine, &both, RenderPassMode::SemanticMask, dir.path().join("out.png"));
        engine.shutdown();
        sums.push(sum.expect("both"));
    }
    assert!(sums.windows(2).all(|w| w[0] == w[1]), "{sums:?}");
}
