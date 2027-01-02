//! What a second renderer must do here. Needs a Vulkan adapter, `WGPU_ADAPTER_NAME` does not matter to threers.

use ragatta_capture::{CaptureRequest, Capturer};
use ragatta_core::{AppState, RenderPassMode};
use threers_spike::{ThreersEngine, scene};

fn shot(engine: &ThreersEngine, state: AppState, pass: RenderPassMode) -> String {
    let dir = tempfile::tempdir().unwrap();
    engine.capture(state, CaptureRequest { width: 320, height: 180, pass, out_path: dir.path().join("a.png") }).unwrap().sha256
}

#[test]
fn a_picture_is_the_same_whatever_was_drawn_before() {
    use RenderPassMode::{CelOutline, Depth, PbrLit, SemanticMask};
    let all: Vec<_> = [0.1, 0.6, 1.3].into_iter().flat_map(|t| [PbrLit, CelOutline, Depth, SemanticMask].map(|pass| (t, pass))).collect();
    let draw = |engine: &ThreersEngine, (t, pass): (f32, RenderPassMode)| shot(engine, scene::walkers(t, &[("AK_25_JawOpen", t / 2.0)]), pass);
    let engine = ThreersEngine::new();
    let forward: Vec<_> = all.iter().map(|a| draw(&engine, *a)).collect();
    let mut backward: Vec<_> = all.iter().rev().map(|a| draw(&engine, *a)).collect();
    backward.reverse();
    assert_eq!(forward, backward);
    // A new renderer that has drawn nothing else.
    for i in 4..8 {
        assert_eq!(draw(&ThreersEngine::new(), all[i]), forward[i], "{:?}", all[i]);
    }
    let different: std::collections::HashSet<_> = forward.iter().collect();
    assert_eq!(different.len(), all.len());
}

/// threers blends at most 64 face shapes and drops the rest without a word. The avatar has 67.
#[test]
fn the_last_face_shapes_of_the_avatar_are_lost() {
    let engine = ThreersEngine::new();
    let face = |shape: &str| shot(&engine, scene::close_up(scene::walkers(0.5, &[(shape, 1.0)])), RenderPassMode::PbrLit);
    let still = shot(&engine, scene::close_up(scene::walkers(0.5, &[])), RenderPassMode::PbrLit);
    assert_ne!(face("AK_25_JawOpen"), still);
    assert_ne!(face("AK_49_MouthUpperUpRight"), still, "number 63");
    for lost in ["AK_50_NoseSneerLeft", "AK_51_NoseSneerRight", "AK_52_TongueOut"] {
        assert_eq!(face(lost), still, "{lost}");
    }
}
