//! What a surface looks like, for a comparison with a file from another program: its faces, and what its material really says. Another
//! program numbers materials, textures and images in its own way, and leaves out what is usual.
use crate::Result;
use crate::document::{Model, index, list};
use serde_json::Value;

/// Colours and factors, because programs keep some of them in 8 or 32 bits.
const CLOSE: f64 = 2e-3;
/// Of 255, for a picture that was written again.
const PIXEL: u8 = 3;

/// The vertices of each triangle, line or point of a primitive.
pub(crate) fn faces(model: &Model, primitive: &Value) -> Result<Vec<Vec<usize>>> {
    let count = model.array(&primitive["attributes"]["POSITION"])?.len();
    let all: Vec<usize> = match &primitive["indices"] {
        Value::Null => (0..count).collect(),
        i => model.array(i)?.indices().into_iter().map(|i| i as usize).collect(),
    };
    if let Some(i) = all.iter().find(|i| **i >= count) {
        return Err(format!("a face uses the vertex {i} of {count}"));
    }
    let closed = |mut v: Vec<Vec<usize>>| {
        v.extend(all.last().zip(all.first()).filter(|_| all.len() > 2).map(|(a, b)| vec![*a, *b]));
        v
    };
    Ok(match primitive["mode"].as_u64().unwrap_or(4) {
        0 => all.iter().map(|v| vec![*v]).collect(),
        1 => all.as_chunks::<2>().0.iter().map(|l| l.as_slice()).map(<[_]>::to_vec).collect(),
        2 => closed(all.windows(2).map(<[_]>::to_vec).collect()),
        3 => all.windows(2).map(<[_]>::to_vec).collect(),
        4 => all.as_chunks::<3>().0.iter().map(|t| t.as_slice()).map(<[_]>::to_vec).collect(),
        // Every other triangle of a strip is turned around.
        5 => all.windows(3).enumerate().map(|(i, t)| if i % 2 == 0 { t.to_vec() } else { vec![t[1], t[0], t[2]] }).collect(),
        6 => all.windows(2).skip(1).map(|t| vec![all[0], t[0], t[1]]).collect(),
        other => return Err(format!("faces of the kind {other} are not known")),
    })
}

/// The same JSON, with numbers that are close.
fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => (x.as_f64().unwrap_or(0.) - y.as_f64().unwrap_or(1.)).abs() < CLOSE,
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| close(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| close(v, w))),
        _ => a == b,
    }
}

fn pixels(a: &[u8], b: &[u8]) -> bool {
    if a == b {
        return true;
    }
    let (Ok(a), Ok(b)) = (image::load_from_memory(a), image::load_from_memory(b)) else { return false };
    let (a, b) = (a.to_rgba8(), b.to_rgba8());
    a.dimensions() == b.dimensions() && a.iter().zip(b.iter()).all(|(x, y)| x.abs_diff(*y) <= PIXEL)
}

fn texture(a: (&Model, &Value), b: (&Model, &Value)) -> bool {
    match (a.1.is_null(), b.1.is_null()) {
        (true, true) => return true,
        (false, false) => {}
        _ => return false,
    }
    let transform = |v: &Value| {
        let t = &v["extensions"]["KHR_texture_transform"];
        let of = |key: &str, k: usize, usual: f64| t[key][k].as_f64().unwrap_or(usual);
        [of("offset", 0, 0.), of("offset", 1, 0.), of("scale", 0, 1.), of("scale", 1, 1.), t["rotation"].as_f64().unwrap_or(0.)]
    };
    let set = |v: &Value| v["extensions"]["KHR_texture_transform"]["texCoord"].as_u64().or(v["texCoord"].as_u64()).unwrap_or(0);
    // `scale` of a normal map and `strength` of an occlusion.
    let much = |v: &Value| v["scale"].as_f64().or(v["strength"].as_f64()).unwrap_or(1.);
    let found = |(m, v): (&Model, &Value)| {
        let t = index(&v["index"]).and_then(|i| list(&m.doc, "textures").get(i).cloned()).unwrap_or_default();
        let sampler = index(&t["sampler"]).and_then(|i| list(&m.doc, "samplers").get(i).cloned()).unwrap_or_default();
        let wrap = ["wrapS", "wrapT"].map(|k| sampler[k].as_u64().unwrap_or(10497));
        // Only 9728 shows the texels themselves.
        let source = index(&t["source"]).or_else(|| index(&t["extensions"]["KHR_texture_basisu"]["source"]));
        (source, wrap, sampler["magFilter"].as_u64() == Some(9728))
    };
    let ((i, wrap, sharp), (j, wrap_b, sharp_b)) = (found(a), found(b));
    let same = |(i, j): (usize, usize)| a.0.images.get(i).zip(b.0.images.get(j)).is_some_and(|(x, y)| pixels(&x.bytes, &y.bytes));
    transform(a.1).iter().zip(transform(b.1)).all(|(x, y)| (x - y).abs() < 1e-4)
        && set(a.1) == set(b.1)
        && (much(a.1) - much(b.1)).abs() < CLOSE
        && (wrap, sharp) == (wrap_b, sharp_b)
        && i.zip(j).is_some_and(same)
}

/// What is different about two materials, as people call it. None is the usual material of glTF.
pub(crate) fn materials(a: (&Model, Option<usize>), b: (&Model, Option<usize>)) -> Vec<&'static str> {
    let of = |(m, i): (&Model, Option<usize>)| i.and_then(|i| list(&m.doc, "materials").get(i).cloned()).unwrap_or_default();
    let (x, y) = (of(a), of(b));
    let (p, q) = (&x["pbrMetallicRoughness"], &y["pbrMetallicRoughness"]);
    let near = |a: &Value, b: &Value, usual: f64| (a.as_f64().unwrap_or(usual) - b.as_f64().unwrap_or(usual)).abs() < CLOSE;
    let row = |a: &Value, b: &Value, n: usize, usual: f64| (0..n).all(|k| near(&a[k], &b[k], usual));
    let mode = |v: &Value| v["alphaMode"].as_str().unwrap_or("OPAQUE").to_owned();
    let textures = [
        (&p["baseColorTexture"], &q["baseColorTexture"]),
        (&p["metallicRoughnessTexture"], &q["metallicRoughnessTexture"]),
        (&x["normalTexture"], &y["normalTexture"]),
        (&x["occlusionTexture"], &y["occlusionTexture"]),
        (&x["emissiveTexture"], &y["emissiveTexture"]),
    ];
    let extensions = |v: &Value| v["extensions"].as_object().filter(|e| !e.is_empty()).map(|e| Value::Object(e.clone()));
    // An extension can have textures, whose numbers say nothing across files. Such a material cannot be compared, so it is not the same.
    fn textured(v: &Value) -> bool {
        match v {
            Value::Object(o) => o.iter().any(|(k, v)| k.ends_with("Texture") || textured(v)),
            Value::Array(a) => a.iter().any(textured),
            _ => false,
        }
    }
    let same_extensions = match (extensions(&x), extensions(&y)) {
        (None, None) => true,
        (Some(x), Some(y)) => close(&x, &y) && !textured(&x),
        _ => false,
    };
    [
        ("colour", row(&p["baseColorFactor"], &q["baseColorFactor"], 4, 1.)),
        ("texture", textures.iter().all(|(s, t)| texture((a.0, s), (b.0, t)))),
        ("metal or roughness", near(&p["metallicFactor"], &q["metallicFactor"], 1.) && near(&p["roughnessFactor"], &q["roughnessFactor"], 1.)),
        ("glow", row(&x["emissiveFactor"], &y["emissiveFactor"], 3, 0.)),
        ("transparency", mode(&x) == mode(&y) && (mode(&x) != "MASK" || near(&x["alphaCutoff"], &y["alphaCutoff"], 0.5))),
        ("back side", x["doubleSided"].as_bool().unwrap_or(false) == y["doubleSided"].as_bool().unwrap_or(false)),
        ("extension", same_extensions),
    ]
    .into_iter()
    .filter(|(_, same)| !same)
    .map(|(what, _)| what)
    .collect()
}

#[test]
fn faces_follow_the_mode_of_a_primitive() {
    let doc = serde_json::json!({"asset": {"version": "2.0"}, "accessors": [{"type": "VEC3"}]});
    let model = Model { doc, arrays: vec![crate::array::Array::floats(3, vec![0.; 15])], images: vec![], decoded: vec![], size: 0 };
    let of = |mode: u64| faces(&model, &serde_json::json!({"attributes": {"POSITION": 0}, "mode": mode})).unwrap();
    assert_eq!(of(4), [[0, 1, 2]]);
    assert_eq!(of(5), [[0, 1, 2], [2, 1, 3], [2, 3, 4]]);
    assert_eq!(of(6), [[0, 1, 2], [0, 2, 3], [0, 3, 4]]);
    assert_eq!((of(1).len(), of(2).len(), of(3).len(), of(0).len()), (2, 5, 4, 5));
}
