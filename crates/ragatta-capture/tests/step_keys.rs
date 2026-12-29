//! Blender writes a STEP track for a joint that stays still. The shared clip must take it, and keep a real jump sharp.

use ragatta_capture::canonical::import_canonical_clip;
use ragatta_core::{CanonicalBone, CanonicalClip};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// CesiumMan as separate files, with the interpolation of every track replaced.
fn model(dir: &Path, interpolation: &str) -> PathBuf {
    let glb = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/test/CesiumMan.glb")).unwrap();
    let glb = gltf::Glb::from_slice(&glb).unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&glb.json).unwrap();
    for sampler in doc["animations"][0]["samplers"].as_array_mut().unwrap() {
        sampler["interpolation"] = interpolation.into();
    }
    doc["buffers"][0]["uri"] = "model.bin".into();
    std::fs::write(dir.join("model.bin"), glb.bin.unwrap()).unwrap();
    let path = dir.join("model.gltf");
    std::fs::write(&path, doc.to_string()).unwrap();
    path
}

#[test]
fn step_tracks_import_and_keep_their_jumps() {
    let dir = tempfile::tempdir().unwrap();
    let clip = |kind: &str| import_canonical_clip(&model(dir.path(), kind), "walk", None, None, false, &BTreeMap::new());
    let (step, linear) = (clip("STEP").unwrap(), clip("LINEAR").unwrap());
    let thigh = |c: &CanonicalClip, t: f32| glam::Quat::from_array(c.sample(t).rotations[&CanonicalBone::LeftThigh]);
    let (t0, t1) = (linear.sample_times_sec[3], linear.sample_times_sec[4]);
    let middle = (t0 + t1) / 2.0;
    assert!(thigh(&step, middle).angle_between(thigh(&linear, t0)) < 2e-3, "held until the next key");
    assert!(thigh(&step, t1).angle_between(thigh(&linear, t1)) < 2e-3);
    assert!(thigh(&linear, middle).angle_between(thigh(&linear, t0)) > 5e-3, "the fixture moves here");
    assert!(clip("CUBICSPLINE").unwrap_err().contains("CUBICSPLINE"));
}
