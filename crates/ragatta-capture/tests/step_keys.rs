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
    // Smooth keys have three values each, and this file has one.
    assert!(clip("CUBICSPLINE").unwrap_err().contains("number of values"));
}

/// The curve of the glTF specification, written on its own.
fn curve(keys: &[Vec<f32>], times: &[f32], t: f32) -> Vec<f32> {
    let i = times.partition_point(|x| *x <= t).clamp(1, times.len() - 1) - 1;
    let dt = times[i + 1] - times[i];
    let s = (t - times[i]) / dt;
    // Slopes from the neighbours, as many programs export them.
    let slope = |i: usize, k: usize| {
        let (a, b) = (i.saturating_sub(1), (i + 1).min(times.len() - 1));
        (keys[b][k] - keys[a][k]) / (times[b] - times[a])
    };
    let [h0, h1, h2, h3] = [(1. + 2. * s) * (1. - s).powi(2), s * (1. - s).powi(2), s * s * (3. - 2. * s), s * s * (s - 1.)];
    (0..keys[0].len()).map(|k| h0 * keys[i][k] + h1 * dt * slope(i, k) + h2 * keys[i + 1][k] + h3 * dt * slope(i + 1, k)).collect()
}

/// CesiumMan with every sixth key only. Smooth, or as straight lines through many points of the same curves.
fn sparse(dir: &Path, smooth: bool) -> PathBuf {
    let path = model(dir, "LINEAR");
    let mut doc: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let mut bin = std::fs::read(dir.join("model.bin")).unwrap();
    let floats = |doc: &serde_json::Value, bin: &[u8], accessor: &serde_json::Value| -> (Vec<Vec<f32>>, String) {
        let a = &doc["accessors"][accessor.as_u64().unwrap() as usize];
        let view = &doc["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
        assert!(view["byteStride"].is_null() && a["componentType"] == 5126);
        let start = (view["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0)) as usize;
        let width = match a["type"].as_str().unwrap() {
            "SCALAR" => 1,
            "VEC3" => 3,
            _ => 4,
        };
        let count = a["count"].as_u64().unwrap() as usize;
        let all: Vec<f32> = bin[start..start + count * width * 4].chunks(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
        (all.chunks(width).map(<[f32]>::to_vec).collect(), a["type"].as_str().unwrap().to_owned())
    };
    for i in 0..doc["animations"][0]["samplers"].as_array().unwrap().len() {
        let sampler = doc["animations"][0]["samplers"][i].clone();
        let (times, _) = floats(&doc, &bin, &sampler["input"]);
        let (values, kind) = floats(&doc, &bin, &sampler["output"]);
        let picked = |n: usize| (0..n).filter(|k| k % 6 == 0);
        let times: Vec<f32> = picked(times.len()).map(|k| times[k][0]).collect();
        let mut keys: Vec<Vec<f32>> = vec![];
        for k in picked(values.len()) {
            let mut v = values[k].clone();
            if keys.last().is_some_and(|last| kind == "VEC4" && last.iter().zip(&v).map(|(a, b)| a * b).sum::<f32>() < 0.) {
                v.iter_mut().for_each(|x| *x = -*x);
            }
            keys.push(v);
        }
        let (new_times, new_values): (Vec<f32>, Vec<Vec<f32>>) = if smooth {
            let slope = |i: usize| {
                let (a, b) = (i.saturating_sub(1), (i + 1).min(keys.len() - 1));
                keys[a].iter().zip(&keys[b]).map(|(x, y)| (y - x) / (times[b] - times[a])).collect::<Vec<_>>()
            };
            (times.clone(), (0..keys.len()).flat_map(|i| [slope(i), keys[i].clone(), slope(i)]).collect())
        } else {
            let (first, last) = (times[0], *times.last().unwrap());
            let n = 2000;
            let dense: Vec<f32> = (0..=n).map(|k| first + (last - first) * k as f32 / n as f32).collect();
            let values = dense.iter().map(|t| curve(&keys, &times, *t)).collect();
            (dense, values)
        };
        let mut add = |values: Vec<f32>, kind: &str, width: usize| {
            let view = serde_json::json!({"buffer": 0, "byteOffset": bin.len(), "byteLength": values.len() * 4});
            bin.extend(values.iter().flat_map(|v| v.to_le_bytes()));
            let views = doc["bufferViews"].as_array_mut().unwrap();
            views.push(view);
            let accessor = serde_json::json!({"bufferView": views.len() - 1, "componentType": 5126, "count": values.len() / width, "type": kind,
                "min": [values[0]], "max": [values[values.len() - 1]]});
            let accessors = doc["accessors"].as_array_mut().unwrap();
            accessors.push(accessor);
            accessors.len() - 1
        };
        let width = keys[0].len();
        let (input, output) = (add(new_times, "SCALAR", 1), add(new_values.concat(), &kind, width));
        doc["animations"][0]["samplers"][i] =
            serde_json::json!({"input": input, "output": output, "interpolation": if smooth { "CUBICSPLINE" } else { "LINEAR" }});
    }
    for accessor in doc["accessors"].as_array_mut().unwrap().iter_mut().filter(|a| a["type"] != "SCALAR" && a["min"].as_array().is_some_and(|m| m.len() == 1)) {
        accessor.as_object_mut().unwrap().retain(|k, _| k != "min" && k != "max");
    }
    doc["buffers"][0]["byteLength"] = bin.len().into();
    std::fs::write(dir.join("model.bin"), bin).unwrap();
    std::fs::write(&path, doc.to_string()).unwrap();
    path
}

#[test]
fn smooth_tracks_follow_their_curve_between_the_keys() {
    let clip = |smooth: bool| {
        let dir = tempfile::tempdir().unwrap();
        import_canonical_clip(&sparse(dir.path(), smooth), "walk", None, None, false, &BTreeMap::new()).unwrap()
    };
    let (found, wanted) = (clip(true), clip(false));
    // Without the samples between the keys, this is what a straight line would give.
    let mut straight = found.clone();
    let keys: Vec<usize> =
        (0..found.sample_times_sec.len()).filter(|i| found.sample_times_sec[*i] * 24. % 6. < 0.02 || *i == found.sample_times_sec.len() - 1).collect();
    straight.sample_times_sec = keys.iter().map(|i| found.sample_times_sec[*i]).collect();
    straight.bone_tracks.values_mut().for_each(|t| *t = keys.iter().map(|i| t[*i]).collect());
    straight.root_translation_hip_units = keys.iter().map(|i| found.root_translation_hip_units[*i]).collect();
    let mut worst = [0f32; 3];
    for i in 0..=997 {
        let t = found.duration_sec * i as f32 / 997.;
        let (a, b, c) = (found.sample(t), wanted.sample(t), straight.sample(t));
        for (bone, turn) in &b.rotations {
            let turn = glam::Quat::from_array(*turn);
            worst[0] = worst[0].max(glam::Quat::from_array(a.rotations[bone]).angle_between(turn).to_degrees());
            worst[2] = worst[2].max(glam::Quat::from_array(c.rotations[bone]).angle_between(turn).to_degrees());
        }
        let root = |p: &ragatta_core::CanonicalPose| glam::Vec3::from(p.root_translation_hip_units);
        worst[1] = worst[1].max(root(&a).distance(root(&b)));
    }
    println!("{worst:?} with {} samples", found.sample_times_sec.len());
    assert!(worst[0] < 0.1 && worst[1] < 1e-4, "{worst:?}");
    assert!(worst[2] > 1., "the curves are no straight lines: {worst:?}");
    assert!(found.sample_times_sec.len() < 300, "{} samples", found.sample_times_sec.len());
}
