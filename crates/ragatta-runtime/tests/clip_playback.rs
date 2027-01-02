//! F-007: a clip is shown at the requested time, deterministically, and time wraps modulo the clip duration.

use ragatta_core::{AppState, Diff, RenderPassMode, load_library_file, load_scene_file, reconcile};
use ragatta_runtime::{CaptureEngine, CaptureRequest, RuntimeError};
use std::path::Path;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Fixture scene with CesiumMan (clip0, 2.0 s walk cycle) showing its clip at `seconds`.
fn state_at_time(seconds: f32) -> AppState {
    let mut state = AppState::default();
    for a in load_library_file(&Path::new(ROOT).join("assets/test/test-library.json")).unwrap() {
        state = reconcile(&state, Diff::ImportAsset { asset: a }).unwrap().0;
    }
    let mut scene = load_scene_file(&Path::new(ROOT).join("assets/test/scene.json")).unwrap();
    let man = scene.placements.get_mut("pl_man").unwrap();
    man.pose_or_anim = Some("clip0".into());
    man.anim_time_sec = Some(seconds);
    reconcile(&state, Diff::LoadScene { scene }).unwrap().0
}

#[test]
fn clip_time_selects_the_pose_deterministically_and_wraps() {
    let dir = tempfile::tempdir().unwrap();
    let engine = CaptureEngine::spawn(24);
    let shot = |seconds: f32, name: &str| {
        let req = CaptureRequest { width: 200, height: 150, pass: RenderPassMode::PbrLit, out_path: dir.path().join(name) };
        engine.capture(state_at_time(seconds), req)
    };
    let first = shot(0.5, "a.png");
    if let Err(RuntimeError::EngineUnavailable(m)) = &first {
        eprintln!("SKIP: no render engine: {m}");
        return engine.shutdown();
    }
    let hash = |r: Result<ragatta_runtime::CaptureResult, RuntimeError>| r.expect("capture").sha256;
    let (a, b, other, wrapped) = (hash(first), hash(shot(0.5, "b.png")), hash(shot(1.1, "c.png")), hash(shot(2.5, "d.png")));
    engine.shutdown();
    assert_eq!(a, b, "the same clip time must give identical bytes (warm engine, repeated)");
    assert_ne!(a, other, "a different clip time must show a different pose");
    assert_eq!(a, wrapped, "2.5 s on a 2.0 s clip is 0.5 s");
}

/// T-039: a clip name selects its own glTF animation, not the first one.
#[test]
fn a_clip_name_selects_its_animation() {
    let dir = tempfile::tempdir().unwrap();
    // CesiumMan with its walk under a name, and a second animation that moves only a few joints.
    let glb = std::fs::read(Path::new(ROOT).join("assets/test/CesiumMan.glb")).unwrap();
    let json_end = 20 + u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let mut doc: serde_json::Value = serde_json::from_slice(&glb[20..json_end]).unwrap();
    let animations = doc["animations"].as_array_mut().unwrap();
    animations[0]["name"] = "walk".into();
    let mut part = animations[0].clone();
    part["name"] = "part".into();
    part["channels"].as_array_mut().unwrap().truncate(12);
    animations.push(part);
    let mut json = serde_json::to_vec(&doc).unwrap();
    json.resize(json.len().next_multiple_of(4), b' ');
    let mut out = glb[..8].to_vec();
    out.extend(((20 + json.len() + glb.len() - json_end) as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(&glb[16..20]);
    out.extend(json);
    out.extend(&glb[json_end..]);
    let model = dir.path().join("two.glb");
    std::fs::write(&model, out).unwrap();

    let at = |clip: &str| {
        let mut state = state_at_time(0.5);
        let man = state.library.get_mut("TEST-CESIUMMAN").unwrap();
        (man.source_uri, man.clips) = (model.display().to_string(), vec!["walk".into(), "part".into()]);
        state.scenes.values_mut().next().unwrap().placements.get_mut("pl_man").unwrap().pose_or_anim = Some(clip.into());
        state
    };
    let engine = CaptureEngine::spawn(24);
    let shot = |s: AppState, name: &str| {
        engine.capture(s, CaptureRequest { width: 200, height: 150, pass: RenderPassMode::PbrLit, out_path: dir.path().join(name) }).map(|r| r.sha256)
    };
    let first = shot(state_at_time(0.5), "a.png");
    if let Err(RuntimeError::EngineUnavailable(m)) = &first {
        eprintln!("SKIP: no render engine: {m}");
        return engine.shutdown();
    }
    let (walk, part, again) = (shot(at("walk"), "b.png"), shot(at("part"), "c.png"), shot(at("part"), "d.png"));
    engine.shutdown();
    assert_eq!(first.unwrap(), *walk.as_ref().unwrap(), "`walk` is the original animation");
    assert_ne!(walk.as_ref().unwrap(), part.as_ref().unwrap(), "`part` must play the second animation");
    assert_eq!(part.unwrap(), again.unwrap(), "the first picture of another clip of a loaded file shows it too");
}

/// B-014: a clip name the glTF does not have is an error, not the animation at the same position in `clips`.
#[test]
fn a_clip_missing_from_the_gltf_is_an_error_not_another_animation() {
    let mut state = state_at_time(0.5);
    state.library.get_mut("TEST-CESIUMMAN").map_or_else(|| panic!("fixture asset id changed"), |a| a.clips = vec!["walk".into()]);
    state.scenes.values_mut().next().unwrap().placements.get_mut("pl_man").unwrap().pose_or_anim = Some("walk".into());
    let dir = tempfile::tempdir().unwrap();
    let engine = CaptureEngine::spawn(24);
    let r = engine.capture(state, CaptureRequest { width: 200, height: 150, pass: RenderPassMode::PbrLit, out_path: dir.path().join("x.png") });
    engine.shutdown();
    match r {
        Err(RuntimeError::EngineUnavailable(m)) => eprintln!("SKIP: no render engine: {m}"),
        Err(RuntimeError::Asset(m)) => assert!(m.contains("`walk`") && m.contains("clip0"), "{m}"),
        other => panic!("expected an Asset error naming the clip, got {other:?}"),
    }
}
