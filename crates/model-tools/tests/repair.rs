//! A repaired file has to be the same model everywhere else: every vertex, face, face shape, material and clip (#29). The model here is
//! the creature with a loose wing, with a texture, a face shape and a clip that moves it, and it is repaired in the file itself.
#[allow(dead_code, reason = "each program uses a part of it")]
mod support;

use il_teatrino_model::modules::Options;
use model_tools::array::{Array, Data};
use model_tools::document::{Image, Model, index, list_mut};
use model_tools::modules::{Source, by_names};
use model_tools::repair::{Report, propose, review};
use serde_json::{Value, json};
use std::path::Path;
use support::{model, node};

fn source(model: Model) -> Source {
    Source { model, sha256: "x".into() }
}

fn png(red: u8) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image::RgbImage::from_fn(4, 4, |x, y| image::Rgb([red, x as u8 * 60, y as u8 * 60])).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn primitive(m: &mut Model) -> &mut Value {
    &mut m.doc["meshes"][0]["primitives"][0]
}

/// The accessor of an attribute, a face shape or the indices.
fn array<'a>(m: &'a mut Model, at: &Value) -> &'a mut Array {
    let i = index(at).unwrap();
    &mut m.arrays[i]
}

fn floats(a: &mut Array, change: impl FnOnce(&mut Vec<f32>)) {
    let Data::F32(v) = &mut a.data else { panic!("not floats") };
    change(v);
}

fn rich() -> Model {
    let mut m = Model::read(&model("creatures/winged_loose.glb")).unwrap();
    let place = primitive(&mut m)["attributes"]["POSITION"].clone();
    let count = m.array(&place).unwrap().len();
    let uvs = m.push("VEC2", Array::floats(2, (0..count).flat_map(|i| [i as f32 / count as f32, (i % 7) as f32 / 7.]).collect()));
    let smile = m.push("VEC3", Array::floats(3, (0..count).flat_map(|i| [0., if i % 5 == 0 { 0.02 } else { 0. }, 0.]).collect()));
    let times = m.doc["animations"][0]["samplers"][0]["input"].clone();
    let keys = m.array(&times).unwrap().len();
    let output = m.push("SCALAR", Array::floats(1, (0..keys).map(|k| if k % 2 == 0 { 0. } else { 1. }).collect()));
    let p = primitive(&mut m);
    p["attributes"]["TEXCOORD_0"] = json!(uvs);
    p["targets"] = json!([{"POSITION": smile}]);
    m.doc["meshes"][0]["extras"] = json!({"targetNames": ["smile"]});
    m.images.push(Image { bytes: png(200), uri: None });
    m.doc["images"] = json!([{"mimeType": "image/png"}]);
    m.doc["textures"] = json!([{"source": 0}]);
    m.doc["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": 0});
    let mesh = m.doc["nodes"].as_array().unwrap().iter().position(|n| !n["mesh"].is_null()).unwrap();
    let clip = &mut m.doc["animations"][0];
    list_mut(clip, "samplers").push(json!({"input": times, "output": output}));
    let sampler = clip["samplers"].as_array().unwrap().len() - 1;
    list_mut(clip, "channels").push(json!({"sampler": sampler, "target": {"node": mesh, "path": "weights"}}));
    m
}

/// Hangs the wing on the chest and leaves it where it is. Nodes only move at rest here.
fn attached(mut m: Model) -> Model {
    let (wing, chest) = (node(&m.doc, "Wing_L_1"), node(&m.doc, "Spine1"));
    list_mut(&mut m.doc["scenes"][0], "nodes").retain(|n| *n != wing);
    // 0.95 + 0.13 + 0.16 is where the chest is.
    let y = m.doc["nodes"][wing]["translation"][1].as_f64().unwrap() - 1.24;
    m.doc["nodes"][wing]["translation"][1] = json!(y);
    list_mut(&mut m.doc["nodes"][chest], "children").push(json!(wing));
    m
}

fn compare(a: Model, b: Model, options: &Options) -> Report {
    let (a, b) = (source(a), source(b));
    let (_, proposal) = propose(&a, options, "wing.L.0").unwrap();
    review(&a, &b, options, &proposal.request, &proposal.changes).unwrap()
}

#[test]
fn whatever_else_a_program_changes_is_noticed() {
    let right = compare(rich(), attached(rich()), &Options::default());
    assert!(right.passed && right.faces == [460, 460] && right.vertices == [276, 276], "{right:?}");
    type Change = fn(&mut Model);
    let wrong: [(&str, Change); 17] = [
        ("faces are gone", |m| {
            let i = primitive(m)["indices"].clone();
            let a = array(m, &i);
            *a = Array { data: Data::U16(vec![0; a.len()]), width: 1, normalized: false };
        }),
        // One triangle turned around, far into the mesh.
        ("1 of 460 faces are gone", |m| {
            let i = primitive(m)["indices"].clone();
            let Data::U16(v) = &mut array(m, &i).data else { panic!() };
            v.swap(3 * 301, 3 * 301 + 1);
        }),
        ("faces are new", |m| primitive(m)["mode"] = json!(5)),
        ("face shapes", |m| {
            let i = primitive(m)["targets"][0]["POSITION"].clone();
            floats(array(m, &i), |v| v.fill(0.));
        }),
        ("1 of 276 vertices are not where they were", |m| {
            let i = primitive(m)["targets"][0]["POSITION"].clone();
            floats(array(m, &i), |v| v[3 * 131] = 0.01);
        }),
        ("other names, or some are gone", |m| m.doc["meshes"][0]["extras"]["targetNames"][0] = json!("frown")),
        ("start with other weights", |m| m.doc["meshes"][0]["weights"] = json!([0.5])),
        ("moves the face in another way", |m| {
            let i = m.doc["animations"][0]["samplers"].as_array().unwrap().last().unwrap()["output"].clone();
            floats(array(m, &i), |v| v[1] = 0.5);
        }),
        ("another metal or roughness", |m| m.doc["materials"][0]["pbrMetallicRoughness"]["metallicFactor"] = json!(1)),
        ("another texture", |m| m.images[0].bytes = png(10)),
        ("another texture", |m| m.doc["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["texCoord"] = json!(1)),
        ("another glow", |m| m.doc["materials"][0]["emissiveFactor"] = json!([1, 0, 0])),
        ("another transparency", |m| m.doc["materials"][0]["alphaMode"] = json!("BLEND")),
        ("another back side", |m| m.doc["materials"][0]["doubleSided"] = json!(true)),
        ("another extension", |m| m.doc["materials"][0]["extensions"] = json!({"KHR_materials_unlit": {}})),
        ("texture coordinates", |m| {
            let i = primitive(m)["attributes"]["TEXCOORD_0"].clone();
            floats(array(m, &i), |v| v[2 * 77] += 0.1);
        }),
        ("other normals", |m| {
            let i = primitive(m)["attributes"]["NORMAL"].clone();
            floats(array(m, &i), |v| v.iter_mut().for_each(|x| *x = -*x));
        }),
    ];
    for (says, change) in wrong {
        let mut m = attached(rich());
        change(&mut m);
        let report = compare(rich(), m, &Options::default());
        assert!(!report.passed && report.problems.iter().any(|p| p.contains(says)), "{says}: {:?}", report.problems);
    }
}

/// Another program numbers and splits things in its own way, and that is no difference.
#[test]
fn another_way_to_write_the_same_is_the_same() {
    let mut m = attached(rich());
    // Every corner has a vertex of its own.
    let indices = primitive(&mut m)["indices"].clone();
    let order = m.array(&indices).unwrap().indices();
    let attributes: Vec<Value> = primitive(&mut m)["attributes"].as_object().unwrap().values().cloned().collect();
    for i in attributes.into_iter().chain([primitive(&mut m)["targets"][0]["POSITION"].clone()]) {
        let a = array(&mut m, &i);
        *a = a.select(&order);
    }
    model_tools::document::remove(primitive(&mut m), "indices");
    // The picture was written again, and what is usual was left out.
    m.images[0].bytes = {
        let mut out = std::io::Cursor::new(vec![]);
        image::load_from_memory(&png(200)).unwrap().to_rgba8().write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    };
    m.doc["materials"][0]["emissiveFactor"] = json!([0, 0, 0]);
    m.doc["materials"][0]["alphaMode"] = json!("OPAQUE");
    let report = compare(rich(), m, &Options::default());
    assert!(report.passed, "{:?}", report.problems);
}

/// `#0` is another node after nodes were numbered again.
#[test]
fn numbers_of_nodes_in_options_are_those_of_the_source() {
    let options: Options = serde_json::from_value(json!({"body": {"pelvis": "#0"}})).unwrap();
    let mut m = attached(rich());
    let last = m.doc["nodes"].as_array().unwrap().len() - 1;
    let new = |i: &Value| {
        if *i == 0 {
            json!(last)
        } else if *i == last {
            json!(0)
        } else {
            i.clone()
        }
    };
    m.doc["nodes"].as_array_mut().unwrap().swap(0, last);
    let lists = |v: &mut Value, key: &str| list_mut(v, key).iter_mut().for_each(|i| *i = new(i));
    lists(&mut m.doc["scenes"][0], "nodes");
    lists(&mut m.doc["skins"][0], "joints");
    m.doc["skins"][0]["skeleton"] = new(&m.doc["skins"][0]["skeleton"].clone());
    m.doc["nodes"].as_array_mut().unwrap().iter_mut().filter(|n| !n["children"].is_null()).for_each(|n| lists(n, "children"));
    for c in list_mut(&mut m.doc["animations"][0], "channels") {
        c["target"]["node"] = new(&c["target"]["node"].clone());
    }
    let report = compare(rich(), m, &options);
    assert!(report.passed, "{:?}", report.problems);
    assert_eq!(by_names(&source(rich()), &options).unwrap().body["pelvis"], "Hips");
}

/// A mesh without a skin and without a name moves with its node, and nobody may move it.
#[test]
fn a_thing_without_a_name_has_to_stay_where_it_is() {
    let with = |name: Option<&str>, x: f64| {
        let mut m = rich();
        let mut p = m.doc["meshes"][0]["primitives"][0].clone();
        for key in ["JOINTS_0", "WEIGHTS_0"] {
            model_tools::document::remove(&mut p["attributes"], key);
        }
        model_tools::document::remove(&mut p, "targets");
        list_mut(&mut m.doc, "meshes").push(json!({"primitives": [p]}));
        let mut thing = json!({"mesh": 1, "translation": [x, 0, 0]});
        if let Some(name) = name {
            thing["name"] = json!(name);
        }
        list_mut(&mut m.doc, "nodes").push(thing);
        let i = m.doc["nodes"].as_array().unwrap().len() - 1;
        list_mut(&mut m.doc["scenes"][0], "nodes").push(json!(i));
        m
    };
    for name in [None, Some("Mesh.001")] {
        let report = compare(with(None, 3.), attached(with(name, 3.)), &Options::default());
        assert!(report.passed, "{name:?}: {:?}", report.problems);
        let report = compare(with(None, 3.), attached(with(name, 3.2)), &Options::default());
        assert!(report.problems.iter().any(|p| p.contains("vertices are not where they were")), "{:?}", report.problems);
    }
}

/// The 17 controls carry the joints of the skin and are no joints of it themselves.
#[test]
fn a_part_can_hang_on_a_control() {
    let dir = tempfile::tempdir().unwrap();
    let mut m = Model::read(&model("creatures/winged_loose.glb")).unwrap();
    model_tools::canonicalize::canonicalize(&mut m, &[]).unwrap();
    let path = m.export("a.glb").unwrap().0.write(dir.path()).unwrap();
    let a = Source::read(Path::new(&path)).unwrap();
    let (_, proposal) = propose(&a, &Options::default(), "wing.L.0").unwrap();
    assert_eq!(serde_json::to_value(&proposal.changes).unwrap()[0]["parent"], "chest");
    let mut b = a.model.clone();
    let (wing, chest) = (node(&b.doc, "Wing_L_1"), node(&b.doc, "chest"));
    let tree = model_tools::scene::Tree::new(&b.doc).unwrap();
    let rest = tree.rest(&b.doc);
    match tree.parents[wing] {
        Some(p) => list_mut(&mut b.doc["nodes"][p], "children").retain(|n| *n != wing),
        None => list_mut(&mut b.doc["scenes"][0], "nodes").retain(|n| *n != wing),
    }
    list_mut(&mut b.doc["nodes"][chest], "children").push(json!(wing));
    model_tools::scene::set_local(&mut b.doc["nodes"][wing], &(rest[chest].inverse() * rest[wing]));
    let check = |b: &Model| review(&a, &source(b.clone()), &Options::default(), &proposal.request, &proposal.changes).unwrap();
    assert!(check(&b).passed, "{:?}", check(&b).problems);
    // Some programs make a joint of it.
    let count = b.doc["skins"][0]["joints"].as_array().unwrap().len();
    list_mut(&mut b.doc["skins"][0], "joints").push(json!(chest));
    let binds = index(&b.doc["skins"][0]["inverseBindMatrices"]).unwrap();
    let mut all = b.arrays[binds].to_floats();
    all.extend(rest[chest].inverse().as_mat4().to_cols_array());
    assert_eq!(all.len(), (count + 1) * 16);
    b.arrays[binds] = Array::floats(16, all);
    assert!(check(&b).passed, "{:?}", check(&b).problems);
}

/// Between two keys, a straight line and a smooth curve meet in the middle.
#[test]
fn another_curve_between_the_same_keys_is_noticed() {
    let smooth = |m: &mut Model, channel: usize| {
        let sampler = index(&m.doc["animations"][0]["channels"][channel]["sampler"]).unwrap();
        let output = m.doc["animations"][0]["samplers"][sampler]["output"].clone();
        let old = m.array(&output).unwrap().clone();
        let flat = vec![0.; old.width];
        let row = |k: usize| old.to_floats()[k * old.width..(k + 1) * old.width].to_vec();
        let values = (0..old.len()).flat_map(|k| [flat.clone(), row(k), flat.clone()].concat()).collect();
        let made = m.push(if old.width == 1 { "SCALAR" } else { "VEC4" }, Array::floats(old.width, values));
        let sampler = &mut m.doc["animations"][0]["samplers"][sampler];
        (sampler["output"], sampler["interpolation"]) = (json!(made), json!("CUBICSPLINE"));
    };
    let face = rich().doc["animations"][0]["channels"].as_array().unwrap().len() - 1;
    for (channel, says) in [(0, "mm away in a clip"), (face, "moves the face in another way")] {
        let mut m = attached(rich());
        smooth(&mut m, channel);
        let report = compare(rich(), m, &Options::default());
        assert!(report.problems.iter().any(|p| p.contains(says)), "{says}: {:?}", report.problems);
    }
}

/// Two meshes have a shape of the same name, and only one of them smiles.
#[test]
fn a_face_shape_belongs_to_its_mesh() {
    let with = |weights: [f64; 2], order: [usize; 2]| {
        let mut m = rich();
        // The clip would move the first one.
        list_mut(&mut m.doc["animations"][0], "channels").pop();
        let mesh = m.doc["meshes"][0].clone();
        let node = m.doc["nodes"].as_array().unwrap().iter().find(|n| !n["mesh"].is_null()).unwrap().clone();
        let place = mesh["primitives"][0]["attributes"]["POSITION"].clone();
        let mut there = m.array(&place).unwrap().to_floats();
        there.iter_mut().step_by(3).for_each(|x| *x += 5.);
        let there = m.push("VEC3", Array::floats(3, there));
        let mut second = mesh.clone();
        second["primitives"][0]["attributes"]["POSITION"] = json!(there);
        m.doc["meshes"] = json!([mesh, second]);
        for (k, w) in weights.iter().enumerate() {
            m.doc["meshes"][k]["weights"] = json!([w]);
        }
        let at = m.doc["nodes"].as_array().unwrap().iter().position(|n| !n["mesh"].is_null()).unwrap();
        m.doc["nodes"][at]["mesh"] = json!(order[0]);
        let mut other = node;
        (other["mesh"], other["name"]) = (json!(order[1]), json!("second"));
        list_mut(&mut m.doc, "nodes").push(other);
        let last = m.doc["nodes"].as_array().unwrap().len() - 1;
        list_mut(&mut m.doc["scenes"][0], "nodes").push(json!(last));
        m
    };
    // The nodes can be in another order.
    let report = compare(with([0., 1.], [0, 1]), attached(with([0., 1.], [1, 0])), &Options::default());
    assert!(report.passed, "{:?}", report.problems);
    let report = compare(with([0., 1.], [0, 1]), attached(with([1., 0.], [0, 1])), &Options::default());
    assert!(report.problems.iter().any(|p| p.contains("start with other weights")), "{:?}", report.problems);
}

/// A second mesh on top of the first one, also if it looks the same at rest.
#[test]
fn a_copy_of_a_mesh_is_new() {
    for (weight, first) in [(0., true), (0., false), (0.5, true), (0.5, false)] {
        let mut m = attached(rich());
        let mut node = m.doc["nodes"].as_array().unwrap().iter().find(|n| !n["mesh"].is_null()).unwrap().clone();
        (node["name"], node["weights"]) = (json!("copy"), json!([weight]));
        let last = m.doc["nodes"].as_array().unwrap().len();
        list_mut(&mut m.doc, "nodes").push(node);
        let roots = list_mut(&mut m.doc["scenes"][0], "nodes");
        roots.insert(if first { 0 } else { roots.len() }, json!(last));
        let report = compare(rich(), m, &Options::default());
        assert_eq!(report.problems, ["460 faces are new"], "{weight} {first}");
    }
}

/// Two surfaces in one place, of which only one has normals.
#[test]
fn parts_in_one_place_can_change_their_order() {
    let with = |order: [usize; 2]| {
        let mut m = rich();
        let plain = {
            let p = primitive(&mut m);
            model_tools::document::remove(&mut p["attributes"], "NORMAL");
            p.clone()
        };
        let count = m.array(&plain["attributes"]["POSITION"]).unwrap().len();
        let up = m.push("VEC3", Array::floats(3, [0., 1., 0.].repeat(count)));
        let mut lit = plain.clone();
        lit["attributes"]["NORMAL"] = json!(up);
        let both = [plain, lit];
        m.doc["meshes"][0]["primitives"] = json!(order.map(|i| &both[i]));
        m
    };
    for (a, b) in [([0, 1], [1, 0]), ([1, 0], [0, 1]), ([0, 1], [0, 1])] {
        let report = compare(with(a), attached(with(b)), &Options::default());
        assert!(report.passed, "{a:?} {b:?} {:?}", report.problems);
    }
}

/// Two meshes in one place without names, and a clip moves the face of one of them.
#[test]
fn meshes_in_one_place_can_change_their_order() {
    let with = |swapped: bool| {
        let mut m = rich();
        let at = m.doc["nodes"].as_array().unwrap().iter().position(|n| !n["mesh"].is_null()).unwrap();
        model_tools::document::remove(&mut m.doc["nodes"][at], "name");
        let node = m.doc["nodes"][at].clone();
        let last = m.doc["nodes"].as_array().unwrap().len();
        list_mut(&mut m.doc, "nodes").push(node);
        let roots = list_mut(&mut m.doc["scenes"][0], "nodes");
        roots.retain(|n| *n != at);
        roots.extend(if swapped { [json!(last), json!(at)] } else { [json!(at), json!(last)] });
        m
    };
    for (a, b) in [(false, true), (true, false), (false, false)] {
        let report = compare(with(a), attached(with(b)), &Options::default());
        assert!(report.passed, "{a} {b} {:?}", report.problems);
    }
}

/// Every pair of them is compared, so there is a limit.
#[test]
fn too_many_faces_in_one_place_are_an_error() {
    let with = |copies: usize| {
        let mut m = rich();
        let p = primitive(&mut m).clone();
        let mut faces = m.array(&p["indices"]).unwrap().indices();
        // One of them is there already.
        faces.extend(faces[..3].repeat(copies - 1));
        let indices = m.push("SCALAR", Array { data: Data::U32(faces), width: 1, normalized: false });
        primitive(&mut m)["indices"] = json!(indices);
        m
    };
    let check = |copies: usize| {
        let (a, b) = (source(with(copies)), source(attached(with(copies))));
        let (_, proposal) = propose(&a, &Options::default(), "wing.L.0").unwrap();
        review(&a, &b, &Options::default(), &proposal.request, &proposal.changes)
    };
    let most = check(1000).unwrap();
    assert!(most.passed, "{:?}", most.problems);
    assert_eq!(check(1001).err().unwrap(), "1001 and 1001 faces are at one place, which is too many to compare");
}
