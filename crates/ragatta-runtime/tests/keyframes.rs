//! Keyframes changed on top of a clip, clips that play once, and both on a clip shared between two characters.

use ragatta_core::{AppState, AssetDef, Diff, RenderPassMode, load_library_file, reconcile};
use ragatta_runtime::{CaptureEngine, CaptureRequest, RuntimeError};
use serde_json::{Value, json};
use std::path::Path;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn man() -> AssetDef {
    let path = Path::new(ROOT).join("assets/test/test-library.json");
    load_library_file(&path).unwrap().into_iter().find(|a| a.id == "TEST-CESIUMMAN").unwrap()
}

/// Il Teatrino's avatar: a face, and a skeleton tag instead of hand-written joint names.
fn woman() -> AssetDef {
    let uri = Path::new(ROOT).join("tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb").display().to_string();
    let mut a: AssetDef = serde_json::from_value(json!({"id":"WOMAN","name":"w","sourceUri":uri})).unwrap();
    ragatta_capture::character::read_skeleton_tag(&mut a, true).unwrap();
    ragatta_capture::character::profile_asset(&mut a).unwrap();
    a
}

/// `asset` alone, showing `pose` after `seconds`. The scene also holds the walk of CesiumMan as a shared clip.
fn state(asset: AssetDef, pose: Value, seconds: f32, close_up: bool) -> AppState {
    let id = asset.id.clone();
    let source = man();
    let clip = ragatta_capture::canonical::import_canonical_clip(Path::new(&source.source_uri), "walk", None, None, true, &source.joint_nodes()).unwrap();
    let mut full = json!({"id":"p","label":"p"});
    full.as_object_mut().unwrap().extend(pose.as_object().unwrap().clone());
    let (y, z) = if close_up { (1.6, 0.8) } else { (1.0, 4.0) };
    let mut scene = json!({"schemaVersion":2,"id":"s","name":"s","canonicalClips":{"walk":clip},
        "lights":{"key":{"id":"key","kind":"point","colorHex":"#ffffff","intensity":50.0,"pos":[1,3,3]}},
        "placements":{"a":{"id":"a","assetId":id,"poseOrAnim":"p","animTimeSec":seconds}}});
    scene["poseOverrides"][&id]["p"] = full;
    let s = reconcile(&AppState::default(), Diff::ImportAsset { asset }).unwrap().0;
    let mut s = reconcile(&s, Diff::LoadScene { scene: serde_json::from_value(scene).unwrap() }).unwrap().0;
    s.active_camera = serde_json::from_value(json!({"pos":[0.5,y,z],"target":[0,y,0],"focalLengthMm":35})).unwrap();
    s
}

#[test]
fn keys_change_a_moment_and_leave_the_rest() {
    let keep = std::env::var_os("KEEP_PICTURES").map(std::path::PathBuf::from);
    let dir = tempfile::tempdir().unwrap();
    let dir = keep.as_deref().unwrap_or(dir.path());
    let engine = CaptureEngine::spawn(24);
    let mut n = 0;
    let mut shot = |state: AppState| {
        n += 1;
        engine
            .capture(state, CaptureRequest { width: 200, height: 200, pass: RenderPassMode::PbrLit, out_path: dir.join(format!("{n:02}.png")) })
            .map(|r| r.sha256)
    };
    let neck = "Skeleton_neck_joint_1";
    let key = json!({"atSec":1.0,"blendInSec":0.3,"blendOutSec":0.3,"joints":{neck:[0,70,0]}});
    let plain = |t: f32| state(man(), json!({"sourceClip":"clip0"}), t, false);
    let keyed = |t: f32| state(man(), json!({"sourceClip":"clip0","keys":[key]}), t, false);
    let first = shot(plain(0.5));
    if let Err(RuntimeError::EngineUnavailable(m)) = &first {
        eprintln!("SKIP: no render engine: {m}");
        return engine.shutdown();
    }
    let mut h = |s: AppState| shot(s).expect("capture");
    let before = first.expect("capture");
    assert_eq!(h(keyed(0.5)), before, "outside the fade the clip is untouched");
    let full = h(keyed(1.0));
    assert_ne!(full, h(plain(1.0)));
    assert_eq!(full, h(state(man(), json!({"sourceClip":"clip0","sampleTimeSec":1.0,"boneOverrides":{neck:[0,70,0]}}), 0.0, false)), "full at its moment");
    let fading = h(keyed(0.85));
    assert_ne!(fading, h(plain(0.85)));

    // Past the end: a clip that plays once stays on its last frame, a loop starts again.
    let once = |t: f32| state(man(), json!({"sourceClip":"clip0","playOnce":true}), t, false);
    let start = h(plain(0.0));
    let end = h(once(5.0));
    assert_eq!(end, h(once(9.0)));
    assert_ne!(end, start);
    // Speed and start change the clip time only.
    assert_eq!(h(state(man(), json!({"sourceClip":"clip0","speed":2.0,"startSec":0.1}), 0.2, false)), before);

    // One shared clip on two models, with the same key in canonical names.
    let shared = json!({"sourceClip":"canonical:clip/walk"});
    let shared_key = json!({"sourceClip":"canonical:clip/walk","keys":[{"atSec":1.0,"joints":{"upper_arm.L":[0,0,60]}}]});
    for asset in [man(), woman()] {
        let at = |pose: &Value, t: f32| state(asset.clone(), pose.clone(), t, false);
        let walking = h(at(&shared, 1.0));
        assert_ne!(walking, h(at(&shared, 0.5)), "{} walks", asset.id);
        assert_ne!(walking, h(at(&shared_key, 1.0)), "{} takes the key", asset.id);
        assert_eq!(h(at(&shared, 0.5)), h(at(&shared_key, 0.5)), "{}", asset.id);
    }

    // A face shape opens on the avatar.
    let jaw = |w: f32| state(woman(), json!({"sourceClip":"canonical:clip/walk","keys":[{"atSec":1.0,"face":{"AK_25_JawOpen":w}}]}), 1.0, true);
    assert_ne!(h(jaw(0.0)), h(jaw(1.0)));

    // A name that the model lacks stops the picture and is named; the next picture works.
    for (pose, name) in [
        (json!({"sourceClip":"clip0","keys":[{"atSec":1.0,"joints":{"Tail":[0,0,5]}}]}), "Tail"),
        (json!({"sourceClip":"clip0","keys":[{"atSec":1.0,"face":{"Grin":1.0}}]}), "Grin"),
    ] {
        let error = shot(state(man(), pose, 0.0, false)).unwrap_err().to_string();
        assert!(error.contains(name), "{error}");
    }
    assert_eq!(shot(plain(0.5)).unwrap(), before);
    engine.shutdown();
}
