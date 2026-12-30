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

/// A square in front of the camera. Its material has holes everywhere, or takes no light.
fn square(dir: &Path, material: serde_json::Value) -> std::path::PathBuf {
    let corners = [[-0.5f32, -0.5, 0.], [0.5, -0.5, 0.], [0.5, 0.5, 0.], [-0.5, 0.5, 0.]];
    let mut bytes: Vec<u8> = corners.iter().chain([[0., 0., 1.]; 4].iter()).flatten().flat_map(|v| v.to_le_bytes()).collect();
    bytes.extend([0u16, 1, 2, 0, 2, 3].iter().flat_map(|v| v.to_le_bytes()));
    std::fs::write(dir.join("square.bin"), &bytes).unwrap();
    let doc = serde_json::json!({"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}], "materials": [material],
        "extensionsUsed": ["KHR_materials_unlit"],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1}, "indices": 2, "material": 0}]}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-0.5, -0.5, 0], "max": [0.5, 0.5, 0]},
            {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3"}, {"bufferView": 2, "componentType": 5123, "count": 6, "type": "SCALAR"}],
        "bufferViews": [{"buffer": 0, "byteLength": 48}, {"buffer": 0, "byteOffset": 48, "byteLength": 48}, {"buffer": 0, "byteOffset": 96, "byteLength": 12}],
        "buffers": [{"uri": "square.bin", "byteLength": bytes.len()}]});
    let path = dir.join("square.gltf");
    std::fs::write(&path, doc.to_string()).unwrap();
    path
}

#[test]
fn a_sheen_keeps_holes_and_materials_without_light() {
    let engine = CaptureEngine::spawn(24);
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let holes = square(dirs[0].path(), serde_json::json!({"name": "m", "alphaMode": "MASK", "pbrMetallicRoughness": {"baseColorFactor": [1, 0, 0, 0.2]}}));
    let unlit = square(
        dirs[1].path(),
        serde_json::json!({"name": "m", "extensions": {"KHR_materials_unlit": {}}, "pbrMetallicRoughness": {"baseColorFactor": [0.2, 0.1, 0.1, 1]}}),
    );
    let shot = |file: &Path, sheen: &str, power: f32| {
        let blobs = tempfile::tempdir().unwrap();
        let store = ragatta_capture::blob::BlobStore::open(blobs.path()).unwrap();
        let mut asset = ragatta_capture::ingest::prepare_import(file, &store, None).unwrap().asset;
        (asset.id, asset.source_uri) = ("S".into(), file.display().to_string());
        let mut state = reconcile(&AppState::default(), Diff::ImportAsset { asset }).unwrap().0;
        let scene = serde_json::json!({"schemaVersion": 2, "id": "s", "name": "s", "fps": 24,
            "placements": {"s": {"id": "s", "assetId": "S", "transform": {"pos": [0, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]}, "materialOverrides": {"m:sheen": sheen}}},
            "lights": {"k": {"id": "k", "kind": "directional", "pos": [0, 1, 3], "target": [0, 0, 0], "colorHex": "#ffffff", "intensity": power}}, "cuts": []});
        state = reconcile(&state, Diff::LoadScene { scene: serde_json::from_value(scene).unwrap() }).unwrap().0;
        (state.active_camera.pos, state.active_camera.target) = ([0., 0., 3.], [0.; 3]);
        engine
            .capture(state, CaptureRequest { width: 64, height: 64, pass: RenderPassMode::PbrLit, out_path: blobs.path().join("out.png") })
            .map(|r| image::open(r.path).unwrap().to_rgb8())
    };
    let first = match shot(&holes, "rim_hero", 2.) {
        Err(RuntimeError::EngineUnavailable(m)) => {
            eprintln!("SKIP: no render engine: {m}");
            return engine.shutdown();
        }
        r => r,
    };
    let plain = shot(&holes, "none", 2.);
    let lit = [shot(&unlit, "none", 0.), shot(&unlit, "none", 4.), shot(&unlit, "rim_hero", 0.), shot(&unlit, "rim_hero", 4.)];
    engine.shutdown();
    let first = first.unwrap();
    assert_eq!(first.get_pixel(32, 32), first.get_pixel(1, 1), "only the background is seen through the holes");
    assert_eq!(first, plain.unwrap());
    let [none, none_lit, sheen, sheen_lit] = lit.map(Result::unwrap);
    assert_ne!(none.get_pixel(32, 32), none.get_pixel(1, 1));
    assert_eq!((&none, &sheen), (&none_lit, &sheen_lit), "a light changes nothing");
    assert_ne!(none, sheen);
}
