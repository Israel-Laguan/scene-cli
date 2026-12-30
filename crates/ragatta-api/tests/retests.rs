//! Service calls checked against the real renderer. They need a Vulkan adapter and fail without one.
use ragatta_api::service::{LoadSceneReq, Service};
use ragatta_capture::blob::sha256_hex;
use ragatta_core::{Diff, load_library_file};
use ragatta_runtime::CaptureEngine;
use serde_json::{Value, from_value, json};
use std::path::Path;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn studio() -> (Service, tempfile::TempDir) {
    let d = tempfile::tempdir().unwrap();
    let svc = Service::new(CaptureEngine::spawn(24), d.path().join("out"), d.path().join("blobs")).unwrap();
    (svc, d)
}

fn shot(positions: &[(&str, &str, f32)], scale: f32) -> Value {
    let camera = json!({"pos":[0,1,5],"target":[0,1,0],"focalLengthMm":35});
    let mut scene = json!({"schemaVersion":1,"id":"check","name":"check","renderWidth":320,"renderHeight":180,"placements":{},
        "cuts":[{"id":"a","name":"a","order":1,"durationFrames":8,"deterministicSeed":1,"start":{"camera":camera},"end":{"camera":camera}}]});
    for &(id, asset, z) in positions {
        scene["placements"][id] = json!({"id":id,"assetId":asset,"transform":{"pos":[0,0,z],"rot":[0,0,0],"scale":[scale,scale,scale]}});
    }
    scene
}
fn load(svc: &Service, scene: Value) {
    svc.load_scene(LoadSceneReq { path: None, scene: Some(scene) }).unwrap();
}
fn actor<'a>(report: &'a Value, id: &str) -> &'a Value {
    report["placements"].as_array().unwrap().iter().find(|p| p["id"] == id).unwrap()
}

#[test]
fn alternating_clips_keep_their_silhouettes() {
    let (svc, d) = studio();
    for asset in load_library_file(&Path::new(ROOT).join("assets/test/test-library.json")).unwrap() {
        svc.dispatch(Diff::ImportAsset { asset }).unwrap();
    }
    let mut scene = shot(&[("figure", "TEST-RIGGEDFIGURE", 0.), ("man", "TEST-CESIUMMAN", 0.)], 1.);
    for id in ["figure", "man"] {
        scene["placements"][id]["poseOrAnim"] = json!("clip0");
    }
    let mut other = scene["cuts"][0].clone();
    other["id"] = json!("b");
    other["order"] = json!(2);
    for anchor in ["start", "end"] {
        other[anchor]["placements"] = json!({"figure":{"visible":false}});
        scene["cuts"][0][anchor]["placements"] = json!({"man":{"visible":false}});
    }
    scene["cuts"].as_array_mut().unwrap().push(other);
    load(&svc, scene);
    let report = |id| svc.frame_report(from_value(json!({"cut_id":id,"frame":0})).unwrap()).unwrap();
    let mask = |id| {
        let r = svc.render_sequence(from_value(json!({"cut_id":id,"passes":["mask"],"from":0,"to":0})).unwrap()).unwrap();
        let f = &r["frames"][0];
        let bytes = std::fs::read(f["path"].as_str().unwrap()).unwrap();
        assert_eq!(sha256_hex(&bytes), f["sha256"]);
        let img = image::load_from_memory(&bytes).unwrap().to_rgb8();
        assert_eq!(img.dimensions(), (320, 180));
        assert!(img.pixels().any(|p| p.0 != [0; 3]));
        img
    };
    let a = report("a");
    let b = report("b");
    assert_eq!(actor(&a, "figure")["visible"], true);
    assert_eq!(actor(&b, "man")["visible"], true);
    let (first, second) = (mask("a"), mask("b"));
    assert_ne!(first, second);
    for (cut, expected, baseline) in [("a", &first, &a), ("b", &second, &b)] {
        assert_eq!(report(cut), *baseline);
        svc.export_contact_sheet(from_value(json!({"pass":"mask"})).unwrap()).unwrap();
        let path = d.path().join(format!("out/contact-sheet/{cut}-start-mask.png"));
        assert_eq!(&image::open(path).unwrap().to_rgb8(), expected);
        assert_eq!(&mask(cut), expected);
    }
    svc.shutdown();
}

#[test]
fn eye_midpoint_head_fallback_and_missing_bones() {
    let (svc, _dir) = studio();
    let library = load_library_file(&Path::new(ROOT).join("assets/library.json")).unwrap();
    for mode in ["eyes", "head", "missing"] {
        let source = if mode == "missing" { "ENV-BOX" } else { "CHAR-WOMAN" };
        let mut asset = library.iter().find(|a| a.id == source).unwrap().clone();
        asset.id = mode.into();
        if mode != "eyes" {
            asset.legacy_map.retain(|bone, _| !bone.starts_with("eye."));
        }
        svc.dispatch(Diff::ImportAsset { asset }).unwrap();
        load(&svc, shot(&[("viewer", mode, 0.), ("subject", mode, -3.)], 1.));
        let before = svc.bus.state();
        let report = svc.frame_report(from_value(json!({"cut_id":"a"})).unwrap()).unwrap();
        let lm = &actor(&report, "viewer")["landmarks"];
        let r = svc.frame_cut(
            "a".into(),
            from_value(json!({"pov_placement_id":"viewer","targets":[{"placement_id":"subject","screen_u":0.5,"screen_v":0.5}]})).unwrap(),
        );
        if mode == "missing" {
            assert_eq!(r.unwrap_err().status, 400);
            assert_eq!(svc.bus.state(), before);
            continue;
        }
        let r = r.unwrap();
        assert_eq!(r["diagnostics"]["eyeSource"], mode);
        let pos = |key: &str, i: usize| lm[key]["world"][i].as_f64().unwrap();
        let error = (0..3)
            .map(|i| {
                let want = if mode == "eyes" { (pos("eye.L", i) + pos("eye.R", i)) / 2. } else { pos("head", i) };
                (r["camera"]["pos"][i].as_f64().unwrap() - want).powi(2)
            })
            .sum::<f64>()
            .sqrt();
        assert!(error < 0.01, "{mode}: {error} m");
    }
    svc.shutdown();
}

#[test]
fn scaled_head_clearance_uses_mesh_or_reports_uncertainty() {
    let (svc, d) = studio();
    // A rigid triangular head with a known 40 cm crown. A second copy is attached to
    // the parent instead, so the renderer sees exactly the same silhouette but only a bone estimate.
    let vertices = [-0.2f32, 0., 0., 0.2, 0., 0., 0., 0.4, 0.];
    std::fs::write(d.path().join("head.bin"), vertices.into_iter().flat_map(f32::to_le_bytes).collect::<Vec<_>>()).unwrap();
    for mesh in [true, false] {
        let gltf = json!({"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],
            "nodes":[{"name":"root","translation":[0,1,0],"children":if mesh{json!([1])}else{json!([1,2])}},
            {"name":"skull","children":if mesh{json!([2])}else{json!([])}},{"name":"crown","mesh":0}],
            "buffers":[{"uri":"head.bin","byteLength":36}],"bufferViews":[{"buffer":0,"byteLength":36}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[-0.2,0,0],"max":[0.2,0.4,0]}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]});
        let path = d.path().join(format!("head-{mesh}.gltf"));
        std::fs::write(&path, gltf.to_string()).unwrap();
        let id = if mesh { "mesh" } else { "bone" };
        let asset = from_value(json!({"id":id,"name":id,"sourceUri":path,"kind":"Character","boneMap":{"head":"skull"}})).unwrap();
        svc.dispatch(Diff::ImportAsset { asset }).unwrap();
        for scale in [0.6, 1.4] {
            load(&svc, shot(&[("hero", id, 0.)], scale));
            let r = svc.frame_cut("a".into(), from_value(json!({"targets":[{"placement_id":"hero","screen_u":0.5,"screen_v":0.35}]})).unwrap()).unwrap();
            let p = actor(&r["report"], "hero");
            assert_eq!(p["headTopSource"], id, "{r}");
            if mesh {
                assert_eq!(p["headClipped"], false);
            } else {
                assert_eq!(r["diagnostics"]["headClearance"]["hero"], "unverified");
                let delta = p["headTopMargin"].as_f64().unwrap() - p["bounds"]["top"].as_f64().unwrap();
                println!("scale {scale}: crown underestimate {:.3} m, margin error {delta:.4}", 0.4 * scale - 0.2);
                assert!(delta > 0.);
            }
        }
    }
    svc.shutdown();
}
