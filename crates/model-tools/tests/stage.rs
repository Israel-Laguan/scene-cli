//! What acts in a browser is read from files that nobody checked before (#30). A damaged one is an error, and never a crash.
#[allow(dead_code, reason = "each program uses a part of it")]
mod support;

use il_teatrino_model::modules::Options;
use model_tools::array::Array;
use model_tools::document::{Model, index, list_mut};
use model_tools::modules::{Source, derive, inspect};
use model_tools::stage::Stage;
use serde_json::json;
use support::{AVATAR, MANNEQUIN, model};

fn stage(model: Model) -> Result<Stage, String> {
    Stage::new(&Source { model, sha256: String::new() })
}

/// With the list of its modules in the file, so that nothing looks at it again.
fn avatar() -> Model {
    let (path, dir) = (model(AVATAR), tempfile::tempdir().unwrap());
    let plan = inspect(&Source::read(&path).unwrap(), &Options::default()).unwrap();
    let made = derive(&path, "a.glb", &Options::default(), &plan.plan_id).unwrap();
    Model::read(&made.export.write(dir.path()).unwrap()).unwrap()
}

#[test]
fn a_damaged_skin_is_an_error() {
    let right = avatar();
    assert!(stage(right.clone()).is_ok());
    let binds = index(&right.doc["skins"][0]["inverseBindMatrices"]).unwrap();
    let mut short = right.clone();
    short.arrays[binds] = Array::floats(16, short.arrays[binds].to_floats()[..16].to_vec());
    assert!(stage(short).err().unwrap().contains("bind matrices"));
    let mut lost = right.clone();
    lost.doc["skins"][0]["joints"][20] = json!(lost.doc["nodes"].as_array().unwrap().len());
    assert!(stage(lost).err().unwrap().contains("joint that is not there"));
    let mut plain = right;
    model_tools::document::remove(&mut plain.doc["skins"][0], "inverseBindMatrices");
    assert!(stage(plain).is_ok(), "a skin can leave them out");
}

#[test]
fn the_tag_of_an_actor_in_another_scene_does_not_count() {
    let mut m = Model::read(&model(MANNEQUIN)).unwrap();
    let tag = m.doc["scenes"][0]["extras"].take();
    model_tools::document::remove(&mut m.doc["scenes"][0], "extras");
    m.doc["nodes"].as_array_mut().unwrap().iter_mut().for_each(|n| _ = n.as_object_mut().unwrap().remove("extras"));
    list_mut(&mut m.doc, "nodes").push(json!({"name": "other", "extras": tag}));
    let other = m.doc["nodes"].as_array().unwrap().len() - 1;
    list_mut(&mut m.doc, "scenes").push(json!({"nodes": [other]}));
    assert!(stage(m.clone()).err().unwrap().contains("no tag of an actor"));
    list_mut(&mut m.doc["scenes"][0], "nodes").push(json!(other));
    assert!(stage(m).is_ok());
}

#[test]
fn every_part_of_a_face_needs_its_shapes() {
    // Whichever part it is.
    for part in [0, 1] {
        let mut m = avatar();
        let face = m.doc["meshes"].as_array().unwrap().iter().position(|m| m["primitives"].as_array().unwrap().len() > 1).unwrap();
        model_tools::document::remove(&mut m.doc["meshes"][face]["primitives"][part], "targets");
        assert!(stage(m).err().unwrap().contains("number of face shapes"), "{part}");
    }
}
