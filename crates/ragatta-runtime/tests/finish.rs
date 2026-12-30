//! Depth of field, bloom, vignette and colour fringes of a scene or a cut, and the sheen of a material (IT-CAPTURE-011 to 013).

use ragatta_core::{AppState, Diff, PostProcess, RenderPassMode, load_library_file, load_scene_file, reconcile};
use ragatta_runtime::{CaptureEngine, CaptureRequest, RuntimeError};
use std::path::Path;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn state(change: impl FnOnce(&mut ragatta_core::SceneDoc)) -> AppState {
    let mut state = AppState::default();
    for asset in load_library_file(&Path::new(ROOT).join("assets/test/test-library.json")).unwrap() {
        state = reconcile(&state, Diff::ImportAsset { asset }).unwrap().0;
    }
    let mut scene = load_scene_file(&Path::new(ROOT).join("assets/test/scene.json")).unwrap();
    change(&mut scene);
    reconcile(&state, Diff::LoadScene { scene }).unwrap().0
}

fn post(v: serde_json::Value) -> Option<PostProcess> {
    Some(serde_json::from_value(v).unwrap())
}

/// The mean brightness of the pixels in a part of the picture, from 0 to 255.
fn light(img: &image::RgbImage, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> f32 {
    let n = (x.len() * y.len() * 3) as f32;
    y.flat_map(|y| x.clone().map(move |x| (x, y))).flat_map(|(x, y)| img.get_pixel(x, y).0).map(f32::from).sum::<f32>() / n
}

/// How much neighbours differ.
fn detail(img: &image::RgbImage) -> f32 {
    let rows = (0..img.height()).flat_map(|y| (1..img.width()).map(move |x| (x, y)));
    rows.map(|(x, y)| (f32::from(img.get_pixel(x, y)[1]) - f32::from(img.get_pixel(x - 1, y)[1])).abs()).sum()
}

#[test]
fn a_finish_changes_the_lit_passes_and_no_data() {
    let dir = tempfile::tempdir().unwrap();
    let engine = CaptureEngine::spawn(24);
    let shot = |s: &AppState, pass| -> Result<(String, image::RgbImage), RuntimeError> {
        let r = engine.capture(s.clone(), CaptureRequest { width: 240, height: 136, pass, out_path: dir.path().join("out.png") })?;
        Ok((r.sha256, image::open(&r.path).unwrap().to_rgb8()))
    };
    let plain = state(|_| {});
    let first = match shot(&plain, RenderPassMode::PbrLit) {
        Err(RuntimeError::EngineUnavailable(m)) => {
            eprintln!("SKIP: no render engine: {m}");
            return engine.shutdown();
        }
        r => r,
    };
    let with = |v: serde_json::Value| state(|s| s.post_process = post(v));
    let mut lit = vec![];
    for v in [
        serde_json::json!({"preset": "none"}),
        serde_json::json!({"vignette": 0.9}),
        serde_json::json!({"apertureFStops": 0.5, "focusM": 0.3}),
        serde_json::json!({"bloom": 0.9}),
        serde_json::json!({"chromaticAberration": 0.05}),
        serde_json::json!({"preset": "cinematic"}),
    ] {
        lit.push(shot(&with(v), RenderPassMode::PbrLit));
    }
    let data: Vec<_> = [RenderPassMode::Depth, RenderPassMode::SemanticMask]
        .into_iter()
        .flat_map(|pass| [shot(&plain, pass), shot(&with(serde_json::json!({"preset": "cinematic"})), pass)])
        .collect();
    let cel = [shot(&plain, RenderPassMode::CelOutline), shot(&with(serde_json::json!({"preset": "cinematic"})), RenderPassMode::CelOutline)];
    // A cut has its own finish, also none.
    let of_cut = |own: serde_json::Value| {
        let s = state(|s| {
            s.post_process = post(serde_json::json!({"vignette": 0.9}));
            let anchor = serde_json::json!({"camera": serde_json::json!(plain.active_camera)});
            let cut = serde_json::json!({"id": "c", "order": 1, "name": "c", "durationFrames": 2, "deterministicSeed": 0, "start": anchor, "end": anchor, "postProcess": own});
            s.cuts.push(serde_json::from_value(cut).unwrap());
        });
        ragatta_core::state_at(&s, "c", 1).unwrap()
    };
    let cuts = [shot(&of_cut(serde_json::json!({"preset": "none"})), RenderPassMode::PbrLit), shot(&of_cut(serde_json::Value::Null), RenderPassMode::PbrLit)];
    let again = shot(&plain, RenderPassMode::PbrLit);
    engine.shutdown();
    let first = first.unwrap();
    let lit: Vec<_> = lit.into_iter().map(Result::unwrap).collect();
    assert_eq!((&lit[0].0, &again.unwrap().0), (&first.0, &first.0), "no finish, and none left over from before");
    let corner = |img| light(img, 0..12, 0..12);
    assert!(corner(&lit[1].1) < corner(&first.1) * 0.8, "vignette");
    assert!(detail(&lit[2].1) < detail(&first.1) * 0.9, "depth of field: {} {}", detail(&lit[2].1), detail(&first.1));
    assert!(lit[3..].iter().all(|(sum, _)| *sum != first.0));
    for pair in data.chunks(2) {
        assert_eq!(pair[0].as_ref().unwrap().0, pair[1].as_ref().unwrap().0, "depth and semantic IDs are data");
    }
    assert_ne!(cel[0].as_ref().unwrap().0, cel[1].as_ref().unwrap().0);
    assert_eq!((&cuts[0].as_ref().unwrap().0, &cuts[1].as_ref().unwrap().0), (&first.0, &lit[1].0));
}

#[test]
fn a_sheen_lights_its_slot_and_no_other() {
    let dir = tempfile::tempdir().unwrap();
    let engine = CaptureEngine::spawn(24);
    let shot = |sheen: Option<&str>, pass| -> Result<(String, image::RgbImage), RuntimeError> {
        let s = state(|s| {
            let man = s.placements.get_mut("pl_man").unwrap();
            man.material_overrides.extend(sheen.map(|v| ("Cesium_Man-effect:sheen".to_string(), v.to_string())));
        });
        let r = engine.capture(s, CaptureRequest { width: 240, height: 136, pass, out_path: dir.path().join("out.png") })?;
        Ok((r.sha256, image::open(&r.path).unwrap().to_rgb8()))
    };
    let first = match shot(None, RenderPassMode::PbrLit) {
        Err(RuntimeError::EngineUnavailable(m)) => {
            eprintln!("SKIP: no render engine: {m}");
            return engine.shutdown();
        }
        r => r,
    };
    let all: Vec<_> = [Some("none"), Some("rim_hero"), Some("warm_sss")].into_iter().map(|s| shot(s, RenderPassMode::PbrLit)).collect();
    let masks = [shot(None, RenderPassMode::SemanticMask), shot(Some("rim_hero"), RenderPassMode::SemanticMask)];
    engine.shutdown();
    let (first, all): (_, Vec<_>) = (first.unwrap(), all.into_iter().map(Result::unwrap).collect());
    let masks = masks.map(Result::unwrap);
    assert_eq!((&all[0].0, &masks[0].0), (&first.0, &masks[1].0));
    let [r, g, b] = ragatta_capture::frame::mask_rgb("pl_man");
    for (_, img) in &all[1..] {
        let (mut brighter, mut inside) = (0, 0);
        for (x, y, id) in masks[0].1.enumerate_pixels() {
            let (now, was) = (light(img, x..x + 1, y..y + 1), light(&first.1, x..x + 1, y..y + 1));
            if id.0 == [r, g, b] {
                inside += 1;
                brighter += u32::from(now > was);
                assert!(now >= was - 2., "{x},{y}: {now} {was}");
            } else {
                assert!((now - was).abs() <= 1.5, "outside of the slot at {x},{y}: {now} {was}");
            }
        }
        assert!(inside > 50 && brighter * 2 > inside, "{brighter} of {inside}");
    }
}
