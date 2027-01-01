//! Face weights of a source file become tracks by channel, so that a model with other names can play them.

use ragatta_capture::canonical::import_canonical_clip;
use ragatta_core::CanonicalClip;
use ragatta_core::canonical::face_weight;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

fn import(path: &Path) -> Result<CanonicalClip, String> {
    import_canonical_clip(path, "talk", None, None, false, &BTreeMap::new())
}

/// A file with one shape for each name on one mesh, or on two if there are two lists of values.
fn face(names: Value, interpolation: &str, times: &[f32], values: &[&[f32]]) -> Result<CanonicalClip, String> {
    let dir = tempfile::tempdir().unwrap();
    let mut bin = vec![0u8; 36];
    let mut views = vec![json!({"buffer": 0, "byteLength": 36})];
    let mut accessors = vec![json!({"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [0, 0, 0]})];
    for data in [times].into_iter().chain(values.iter().copied()) {
        accessors.push(json!({"bufferView": views.len(), "componentType": 5126, "count": data.len(), "type": "SCALAR", "min": [0], "max": [9]}));
        views.push(json!({"buffer": 0, "byteOffset": bin.len(), "byteLength": data.len() * 4}));
        bin.extend(data.iter().flat_map(|v| v.to_le_bytes()));
    }
    std::fs::write(dir.path().join("face.bin"), &bin).unwrap();
    let all = 0..values.len();
    let target = json!({"POSITION": 0});
    let count = names.as_array().map_or(1, Vec::len);
    let mesh = json!({"primitives": [{"attributes": {"POSITION": 0}, "targets": vec![target; count]}], "extras": {"targetNames": names}});
    let doc = json!({"asset": {"version": "2.0"}, "scenes": [{"nodes": all.clone().collect::<Vec<_>>()}],
        "nodes": vec![json!({"mesh": 0}); values.len()], "meshes": [mesh], "accessors": accessors, "bufferViews": views,
        "buffers": [{"uri": "face.bin", "byteLength": bin.len()}],
        "animations": [{"samplers": all.clone().map(|i| json!({"input": 1, "output": i + 2, "interpolation": interpolation})).collect::<Vec<_>>(),
            "channels": all.map(|i| json!({"sampler": i, "target": {"node": i, "path": "weights"}})).collect::<Vec<_>>()}]});
    let path = dir.path().join("face.gltf");
    std::fs::write(&path, doc.to_string()).unwrap();
    import(&path)
}

#[test]
fn names_become_channels_and_need_no_skeleton() {
    let clip = import(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spikes/talk-face.gltf")).unwrap();
    let names: Vec<_> = clip.face_tracks.keys().map(String::as_str).collect();
    assert_eq!(names, ["BrowInnerUp", "EyeBlinkLeft", "EyeBlinkRight", "JawOpen", "MouthFunnel", "MouthSmileLeft", "MouthSmileRight", "PP"]);
    assert!(clip.bone_tracks.is_empty() && (clip.duration_sec - 1.6).abs() < 1e-4);
    // A saved clip without a face reads as before, and writes no new field.
    let mut old = serde_json::to_value(&clip).unwrap();
    old.as_object_mut().unwrap().remove("faceTracks");
    let old: CanonicalClip = serde_json::from_value(old).unwrap();
    assert!(old.face_tracks.is_empty() && !serde_json::to_string(&old).unwrap().contains("faceTracks"));
}

#[test]
fn meshes_with_the_same_shapes_are_one_face() {
    let clip = face(json!(["jawOpen", "Wink"]), "LINEAR", &[0., 1.], &[&[0., 0.2, 1., 0.], &[0., 0., 1., 0.4]]).unwrap();
    assert_eq!(clip.face_tracks, [("JawOpen".into(), vec![0., 0.3333, 1.]), ("Wink".into(), vec![0.2, 0.1333, 0.4])].into());
    // The larger one counts at every moment, also where one overtakes the other.
    for (t, wink) in [(0.25, 0.15), (0.3333, 0.1333), (0.5, 0.2)] {
        assert!((clip.sample_face(t)["Wink"] - wink).abs() < 1e-3 && (clip.sample_face(t)["JawOpen"] - t).abs() < 1e-3, "{t}");
    }
    // 1 - s^2(3 - 2s) against s^2(3 - 2s), which meet in the middle.
    let both: &[&[f32]] = &[&[0., 0., 0., 0., 1., 0.], &[0., 1., 0., 0., 0., 0.]];
    let smooth = face(json!(["jawOpen"]), "CUBICSPLINE", &[0., 1.], both).unwrap();
    for s in [0.1f32, 0.25, 0.45, 0.5, 0.55, 0.9] {
        let up = s * s * (3. - 2. * s);
        assert!((smooth.sample_face(s)["JawOpen"] - up.max(1. - up)).abs() < 3e-3, "{s}");
    }
}

#[test]
fn jumps_stay_sharp_and_curves_are_followed() {
    let step = face(json!(["jawOpen"]), "STEP", &[0., 1.], &[&[0., 1.]]).unwrap();
    assert_eq!([0.99, 1.].map(|t| step.sample_face(t)["JawOpen"]), [0., 1.]);
    // Flat at both keys: 3s^2 - 2s^3.
    let smooth = face(json!(["jawOpen"]), "CUBICSPLINE", &[0., 1.], &[&[0., 0., 0., 0., 1., 0.]]).unwrap();
    for s in [0.1f32, 0.25, 0.6, 0.9] {
        assert!((smooth.sample_face(s)["JawOpen"] - s * s * (3. - 2. * s)).abs() < 3e-3, "{s}");
    }
    assert!(face(json!(["jawOpen"]), "LINEAR", &[0., 1.], &[&[0., 1., 1.]]).unwrap_err().contains("number of values"));
    // A shape without a name is left out, and the others keep their weights.
    let some = face(json!([" ", "jawOpen"]), "LINEAR", &[0., 1.], &[&[0.9, 0., 0.9, 1.]]).unwrap();
    assert_eq!(some.face_tracks, [("JawOpen".into(), vec![0., 1.])].into());
    // By its place in the file alone, a shape could be anything on another model.
    assert!(face(Value::Null, "LINEAR", &[0., 1.], &[&[0., 1.]]).unwrap().face_tracks.is_empty());
}

#[test]
fn shapes_with_and_without_a_side_meet() {
    let of = |tracks: &[(&str, f32)], channel: &str| face_weight(&tracks.iter().map(|(n, w)| ((*n).to_owned(), *w)).collect(), channel);
    let sides = [("MouthSmileLeft", 0.4), ("MouthSmileRight", 0.8)];
    assert_eq!(of(&sides, "MouthSmileRight"), Some(0.8));
    assert!((of(&sides, "MouthSmile").unwrap() - 0.6).abs() < 1e-6);
    assert_eq!(of(&[("MouthSmile", 0.5)], "MouthSmileLeft"), Some(0.5));
    assert_eq!(of(&sides, "MouthFrown"), None);
}
