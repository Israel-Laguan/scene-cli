//! Scene files are three.js JSON.

use ragatta_core::{SceneDoc, Transform3D, three};
use serde_json::{Value, json};
use std::path::Path;

fn everything() -> SceneDoc {
    three::parse(include_bytes!("fixtures/three/everything.json")).unwrap()
}

fn file(scene: &SceneDoc) -> Value {
    serde_json::from_slice(&three::to_bytes(scene).unwrap()).unwrap()
}

/// The object with this name, anywhere.
fn find<'a>(node: &'a mut Value, name: &str) -> Option<&'a mut Value> {
    if node["name"] == name {
        return Some(node);
    }
    node.get_mut("children")?.as_array_mut()?.iter_mut().find_map(|c| find(c, name))
}

fn object<'a>(file: &'a mut Value, name: &str) -> &'a mut Value {
    find(&mut file["object"], name).unwrap()
}

fn problem(file: Value) -> String {
    three::from_value(file).unwrap_err().to_string()
}

fn same_place(a: &Transform3D, b: &Transform3D) {
    for (a, b) in [(a.pos, b.pos), (a.rot, b.rot), (a.scale, b.scale)] {
        assert!(a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-5), "{a:?} is not {b:?}");
    }
}

#[test]
fn every_scene_here_is_the_same_after_a_save() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut seen = 0;
    for dir in ["assets/test", "docs/schemas", "docs/spikes", "tests/migration/scenes", "crates/ragatta-core/tests/fixtures/three"] {
        for path in std::fs::read_dir(root.join(dir)).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "json")) {
            let bytes = std::fs::read(&path).unwrap();
            if !three::is_scene(&serde_json::from_slice(&bytes).unwrap()) {
                continue;
            }
            let scene = three::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let saved = three::to_bytes(&scene).unwrap();
            assert_eq!(three::parse(&saved).unwrap(), scene, "{}", path.display());
            assert_eq!(three::to_bytes(&three::parse(&saved).unwrap()).unwrap(), saved, "{}", path.display());
            seen += 1;
        }
    }
    assert!(seen >= 15, "{seen} scenes");
}

#[test]
fn what_three_js_has_a_field_for_is_there() {
    let mut f = file(&everything());
    assert_eq!(f["metadata"]["type"], "Object");
    let man = object(&mut f, "man2");
    assert_eq!(man["position"], json!([1.3, 0.0, -0.7]), "the digits of a person");
    assert_eq!(man["userData"]["sceneCli"]["placement"]["assetId"], "TEST-CESIUMMAN");
    assert_eq!(object(&mut f, "Group")["children"][0]["name"], "man2");
    assert_eq!(object(&mut f, "key")["color"], 0xebf3fa);
    assert_eq!(f["animations"][1]["tracks"][0]["type"], "quaternion");
    assert!(f["animations"][1]["userData"].is_string());
}

/// The project that the three.js editor r188 saved after it imported `everything.json`: it has matrices, and all keys of ours that
/// it does not know.
#[test]
fn nothing_changes_in_the_three_js_editor() {
    assert_eq!(three::parse(include_bytes!("fixtures/three/editor.json")).unwrap(), everything());
}

/// The same after someone moved `man`, turned `box` by 0.2, made a copy of `man`, and added a light.
#[test]
fn edits_from_the_three_js_editor_arrive() {
    let (before, after) = (everything(), three::parse(include_bytes!("fixtures/three/edited.json")).unwrap());
    let (man, copy) = (&after.placements["man"], &after.placements["man_2"]);
    assert_eq!(man.transform.pos, [1.0, 0.0, 2.0]);
    assert_eq!((copy.id.as_str(), &copy.asset_id, &copy.score), ("man_2", &man.asset_id, &man.score));
    let (old, new) = (&before.placements["box"].transform, &after.placements["box"].transform);
    same_place(new, &Transform3D { rot: [old.rot[0], old.rot[1] + 0.2, old.rot[2]], ..old.clone() });
    assert_eq!(after.lights["PointLight"].kind, "point");
    assert_eq!((after.cuts, after.canonical_clips), (before.cuts, before.canonical_clips));
}

#[test]
fn an_object_keeps_its_place_in_the_world_under_another_one() {
    let mut f = file(&everything());
    let man = object(&mut f, "man").take();
    *object(&mut f, "Clips") = json!({ "type": "Object3D", "position": [1, 0, 0], "rotation": [0, std::f64::consts::FRAC_PI_2, 0], "visible": false,
        "children": [{ "type": "Group", "position": [0, 0, 2], "children": [man] }] });
    f["animations"] = json!([]);
    f["object"]["children"].as_array_mut().unwrap().retain(|c| !c.is_null());
    let man = &three::from_value(f).unwrap().placements["man"];
    same_place(&man.transform, &Transform3D { pos: [3.0, 0.0, 0.0], rot: [0.0, std::f32::consts::FRAC_PI_2, 0.0], ..Default::default() });
    assert!(!man.visible);
}

/// A group in the editor.
fn group(id: &str, pos: [f64; 3], children: Value) -> Value {
    json!({ "type": "Group", "name": id, "position": pos, "children": children, "userData": { "sceneCli": { "group": { "id": id } } } })
}

fn add(f: &mut Value, node: Value) {
    f["object"]["children"].as_array_mut().unwrap().push(node);
}

/// Takes an object out of its parent.
fn take(f: &mut Value, name: &str) -> Value {
    let node = object(f, name).take();
    f["object"]["children"].as_array_mut().unwrap().retain(|c| !c.is_null());
    node
}

#[test]
fn a_group_inside_another_one_stays_where_it_is() {
    let mut f = file(&everything());
    let mut man = take(&mut f, "man");
    man["position"] = json!([1, 0, 0]);
    let mut outer = group("outer", [10.0, 0.0, 0.0], json!([group("inner", [2.0, 0.0, 0.0], json!([man]))]));
    outer["visible"] = false.into();
    add(&mut f, outer);
    let scene = three::from_value(f).unwrap();
    assert_eq!(scene.placements["man"].group.as_deref(), Some("inner"));
    assert_eq!(scene.world_transform("man").unwrap().pos, [13.0, 0.0, 0.0]);
    assert!(!scene.groups["inner"].visible && scene.placements["man"].visible);
}

/// The places in cuts are in the space of the group, as with `set_placement_group`.
#[test]
fn a_cut_shows_the_same_place_after_a_change_of_group() {
    let mut scene = everything();
    let at = |x: f32| Transform3D { pos: [x, 0.0, 0.0], ..Default::default() };
    scene.cuts[0].start.placements.entry("man".into()).or_default().transform = Some(at(1.0));
    let anchor = |s: &SceneDoc| s.cuts[0].start.placements["man"].transform.clone().unwrap();
    let mut f = file(&scene);
    let man = take(&mut f, "man");
    add(&mut f, group("new", [10.0, 0.0, 0.0], json!([man])));
    let grouped = three::from_value(f).unwrap();
    same_place(&anchor(&grouped), &at(-9.0));
    // And out again.
    let mut f = file(&grouped);
    let man = object(&mut f, "new")["children"][0].take();
    object(&mut f, "new")["children"] = json!([]);
    add(&mut f, man.clone());
    same_place(&anchor(&three::from_value(f.clone()).unwrap()), &at(1.0));
    // Without the old group, nobody knows where that was.
    take(&mut f, "new");
    assert!(problem(f).contains("new"));
}

#[test]
fn a_copy_never_takes_the_id_of_another_object() {
    let mut scene = everything();
    let other = ragatta_core::Placement { id: "man_2".into(), name: "other".into(), ..scene.placements["man"].clone() };
    scene.placements.insert("man_2".into(), other);
    let mut f = file(&scene);
    let mut copy = object(&mut f, "man").clone();
    (copy["uuid"], copy["name"]) = ("another".into(), "copy".into());
    let mut lamp = json!({ "type": "PointLight", "name": "key" });
    lamp["uuid"] = "new".into();
    // Both are before the first ones.
    let all = f["object"]["children"].as_array_mut().unwrap();
    all.insert(0, copy);
    all.insert(0, lamp);
    let after = three::from_value(f).unwrap();
    assert_eq!(["man", "man_2", "man_3"].map(|id| after.placements[id].name.as_str()), ["man", "other", "copy"]);
    assert_eq!((&after.lights["key"], after.lights["key_2"].kind.as_str()), (&scene.lights["key"], "point"));
}

#[test]
fn a_clip_without_tracks_is_kept() {
    let clip = json!({ "id": "idle", "durationSec": 1, "sampleTimesSec": [0], "boneTracks": {} });
    let scene = json!({ "schemaVersion": 2, "id": "s", "name": "s", "canonicalClips": { "idle": clip } });
    let scene = three::from_value(scene).unwrap();
    assert_eq!(three::from_value(file(&scene)).unwrap(), scene);
}

#[test]
fn a_large_seed_is_text_because_javascript_would_round_it() {
    let mut scene = everything();
    scene.cuts[0].deterministic_seed = u64::MAX;
    let f = file(&scene);
    assert_eq!(f["object"]["userData"]["sceneCli"]["cuts"][0]["deterministicSeed"], u64::MAX.to_string());
    assert_eq!(three::from_value(f).unwrap(), scene);
}

#[test]
fn what_a_scene_cannot_keep_is_refused() {
    let with = |edit: &dyn Fn(&mut Value)| {
        let mut f = file(&everything());
        edit(&mut f);
        problem(f)
    };
    let add = |node: Value| with(&|f| f["object"]["children"].as_array_mut().unwrap().push(node.clone()));
    assert!(add(json!({ "type": "Mesh", "name": "Cup" })).contains("`Cup` (Mesh)"));
    assert!(add(json!({ "type": "PointLight", "name": "Lamp", "visible": false })).contains("hidden"));
    assert!(add(json!({ "type": "Object3D", "name": "odd", "rotation": [0, 1, 0, "ZYX"] })).contains("`odd`"));
    let data = object(&mut file(&everything()), "man")["userData"].clone();
    assert!(add(json!({ "type": "Mesh", "name": "Cup", "userData": data })).contains("`Cup` (Mesh)"));
    assert!(add(json!({ "type": "PointLight", "name": "Lamp", "userData": data })).contains("another type"));
    let lamp = json!({ "type": "PointLight", "name": "Lamp" });
    assert!(add(json!({ "type": "Group", "visible": false, "userData": { "sceneCli": { "group": { "id": "x" } } }, "children": [lamp] })).contains("hidden"));
    let turned = json!({ "type": "Object3D", "name": "odd", "rotation": [0, 0, 0.8], "userData": data });
    assert!(add(json!({ "type": "Object3D", "scale": [2, 1, 1], "children": [turned] })).contains("`odd` (Object3D) is skewed"));
    assert!(with(&|f| f["object"]["background"] = 0.into()).contains("background"));
    assert!(with(&|f| f["animations"][1]["userData"] = "{}".into()).contains("`Walk`"));
    assert!(with(&|f| f["animations"][1]["tracks"][0]["times"] = json!([0])).contains("key times"));
    assert!(with(&|f| f["object"]["userData"] = json!({})).contains("schemaVersion"));
    // Our own names are as strict as ever.
    assert!(with(&|f| object(f, "man")["userData"]["sceneCli"]["placement"]["visibel"] = true.into()).contains("unknown field `visibel`"));
    assert!(!three::is_scene(&json!({ "metadata": { "type": "Object" }, "object": { "type": "Scene" } })));
}
