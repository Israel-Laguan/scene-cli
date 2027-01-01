//! The parts of a rig besides the 17 controls: what is found in small creatures, what is refused, and that a derived file shows the
//! same as its source (#28). `tools/generators/creatures.py` makes the creatures.
#[allow(dead_code, reason = "each program uses a part of it")]
mod support;

use il_teatrino_model::modules::{Options, Plan};
use model_tools::document::{Model, index, list, list_mut};
use model_tools::modules::{Refused, Source, derive, inspect};
use model_tools::scene::Tree;
use ragatta_core::modules::{Binding, Manifest, Module, Status};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use support::{AVATAR, MANNEQUIN, model, node};

fn creature(name: &str) -> PathBuf {
    model(&format!("creatures/{name}.glb"))
}
fn options(v: Value) -> Options {
    serde_json::from_value(v).unwrap()
}
fn look(path: &Path, given: Value) -> Plan {
    inspect(&Source::read(path).unwrap(), &options(given)).unwrap()
}
fn part<'a>(plan: &'a Plan, id: &str) -> &'a Module {
    plan.manifest.module(id).unwrap_or_else(|| panic!("no {id}"))
}
fn stops(plan: &Plan) -> Vec<&str> {
    assert_eq!(plan.ready, plan.stops.is_empty());
    plan.stops.iter().map(|s| s.code.as_str()).collect()
}
/// A creature after a change to its file.
fn changed(dir: &Path, name: &str, change: impl FnOnce(&mut Model)) -> PathBuf {
    let mut m = Model::read(&creature(name)).unwrap();
    change(&mut m);
    let (export, _) = m.export("changed.glb").unwrap();
    export.write(dir).unwrap()
}

#[test]
fn an_ogre_without_fingers_only_offers_its_wrists() {
    let plan = look(&creature("ogre"), json!({}));
    assert!(plan.ready && plan.repairs.is_empty());
    for hand in ["hand.L", "hand.R"] {
        assert_eq!((part(&plan, hand).status, &part(&plan, hand).offers), (Status::Approximate, &vec!["wrist".to_owned()]));
    }
    assert_eq!((plan.manifest.calibration.preset.as_str(), plan.manifest.calibration.chosen), ("massive", false));
    // Joints alone are no fingers, whatever they are called and whoever asks for them.
    let plan = look(&creature("ogre_bare_fingers"), json!({"modules": {"hand.L": {"enabled": true}}}));
    assert_eq!(part(&plan, "hand.L").offers, ["wrist"]);
    let hands: Vec<_> = plan.repairs.iter().map(|r| (r.module.as_str(), r.route.as_str(), r.failed[0].name.as_str())).collect();
    assert_eq!(hands, [("hand.L", "manual", "fingerGeometry"), ("hand.R", "manual", "fingerGeometry")]);
}

#[test]
fn wings_and_tails_are_chains_of_their_own() {
    let plan = look(&creature("winged"), json!({}));
    assert!(plan.ready);
    let [left, right] = ["wing.L.0", "wing.R.0"].map(|w| part(&plan, w));
    let names = |m: &Module| m.joints.iter().map(|j| j.node.name.clone()).collect::<Vec<_>>();
    assert_eq!(
        (names(left), names(right)),
        (vec!["Wing_L_1", "Wing_L_2", "Wing_L_3"].into_iter().map(String::from).collect(), ["Wing_R_1", "Wing_R_2", "Wing_R_3"].map(String::from).to_vec())
    );
    assert_eq!((left.status, left.binding, left.attached_module.as_deref()), (Status::Supported, Binding::Skin, Some("body")));
    assert_eq!(left.attached_to.as_ref().unwrap().path, "Hips/Spine/Spine1");
    assert!(left.along.unwrap()[0] > 0.9 && right.along.unwrap()[0] < -0.9);
    let plan = look(&creature("tailed"), json!({"modules": {"tail.0": {"limitDeg": 20}}}));
    let tail = part(&plan, "tail.0");
    assert_eq!((tail.joints.len(), tail.limit_deg, tail.side.as_deref()), (4, Some(20.), None));
    assert!(tail.joints[..3].iter().all(|j| (j.length_m - 0.21633).abs() < 1e-4 && j.weight > 0.), "{tail:?}");
}

#[test]
fn what_is_in_the_way_is_refused_with_a_way_out() {
    // The wings start where a backpack lies.
    let plan = look(&creature("winged"), json!({}));
    let back = plan.manifest.equipment.iter().find(|e| e.name == "back").unwrap();
    assert!(!back.enabled && back.blocked_by == ["wing.L.0", "wing.R.0"]);
    let both = look(&creature("winged"), json!({"equipment": {"back": {"enabled": true}}}));
    assert_eq!(stops(&both), ["space"]);
    let without = json!({"equipment": {"back": {"enabled": true}}, "modules": {"wing.L.0": {"enabled": false}, "wing.R.0": {"enabled": false}}});
    assert_eq!(stops(&look(&creature("winged"), without)), [""; 0]);
    // A tail goes through trousers.
    let plan = look(&creature("tailed"), json!({}));
    let why = plan.manifest.refuses("bottom", &[]).unwrap();
    assert!(why.contains("tail.0") && why.contains("openings"), "{why}");
    assert_eq!((plan.manifest.refuses("bottom", &["tail".into()]), plan.manifest.refuses("top", &[])), (None, None));
    // Parts that hang on each other, joints for two parts, and names that are not there.
    let ring = json!({"modules": {"wing.L.0": {"attachTo": "wing.R.0"}, "wing.R.0": {"attachTo": "wing.L.0"}}});
    assert_eq!(stops(&look(&creature("winged"), ring)), ["cycle"]);
    let twice =
        json!({"modules": {"tail.0": {"kind": "tail", "joints": ["Wing_L_1", "Wing_L_2"]}, "limb.0": {"kind": "limb", "joints": ["Wing_L_1", "Wing_L_2"]}}});
    assert!(stops(&look(&creature("winged"), twice)).contains(&"conflict"));
    for (given, code) in [
        (json!({"modules": {"tail.0": {"enabled": true}}}), "unknown"),
        (json!({"modules": {"jaw": {"enabled": true}}}), "notThere"),
        (json!({"modules": {"tail.0": {"kind": "tail", "joints": ["Nobody"]}}}), "node"),
        (json!({"modules": {"tail.0": {"kind": "tail", "joints": ["Wing_L_2", "Wing_L_1"]}}}), "chain"),
        (json!({"modules": {"wing.L.0": {"limitDeg": 200}}}), "limit"),
        (json!({"calibration": "tiny"}), "calibration"),
        (json!({"body": {"nose": "Head"}}), "unknown"),
    ] {
        let plan = look(&creature("winged"), given.clone());
        assert!(stops(&plan).contains(&code), "{given}: {:?}", plan.stops);
        assert!(plan.stops.iter().all(|s| !s.fix.is_empty()));
    }
}

#[test]
fn damaged_and_unclear_files_are_not_guessed_at() {
    let dir = tempfile::tempdir().unwrap();
    let twice = changed(&dir.path().join("a"), "winged", |m| {
        m.doc["nodes"].as_array_mut().unwrap().iter_mut().filter(|n| n["name"] == "Wing_L_2").for_each(|n| n["name"] = json!("Wing_R_2"))
    });
    let plan = look(&twice, json!({}));
    assert!(stops(&plan).contains(&"duplicateNames"), "{:?}", plan.stops);
    let broken = changed(&dir.path().join("b"), "winged", |m| {
        let binds = index(&m.doc["skins"][0]["inverseBindMatrices"]).unwrap();
        let mut values = m.arrays[binds].to_floats();
        values[16..32].fill(0.);
        m.arrays[binds] = model_tools::array::Array::floats(16, values);
    });
    let plan = look(&broken, json!({}));
    assert!(stops(&plan) == ["brokenBind"] && plan.stops[0].message.contains("Spine"), "{:?}", plan.stops);
    // Without a name that says something, a person has to say what it is.
    let unnamed = changed(&dir.path().join("c"), "tailed", |m| {
        for (i, n) in m.doc["nodes"].as_array_mut().unwrap().iter_mut().filter(|n| n["name"].as_str().unwrap().starts_with("Tail")).enumerate() {
            n["name"] = json!(format!("Bone.{i:03}"));
        }
    });
    let plan = look(&unnamed, json!({}));
    assert_eq!((part(&plan, "appendage.0").status, part(&plan, "appendage.0").offers.len()), (Status::Ambiguous, 0));
    assert_eq!((plan.repairs[0].module.as_str(), plan.repairs[0].route.as_str()), ("appendage.0", "mapping"));
    let named = json!({"modules": {"tail.0": {"kind": "tail", "joints": ["Bone.000", "Bone.001", "Bone.002", "Bone.003"]}}});
    assert_eq!(part(&look(&unnamed, named), "tail.0").status, Status::Supported);
    // A wing that does not hang on the body asks for a repair, and says which check failed.
    let plan = look(&creature("winged_loose"), json!({}));
    let repair = &plan.repairs[0];
    assert_eq!((repair.module.as_str(), repair.route.as_str(), repair.failed.len(), repair.failed[0].name.as_str()), ("wing.L.0", "attachment", 1, "attached"));
    assert_eq!((&repair.plan_id, &repair.source_sha256), (&plan.plan_id, &plan.manifest.source_sha256));
}

#[test]
fn a_derived_file_shows_the_same_and_reads_back_the_same_modules() {
    for file in [creature("ogre"), creature("winged"), creature("tailed"), model(MANNEQUIN), model(AVATAR)] {
        let before = std::fs::read(&file).unwrap();
        let plan = look(&file, json!({}));
        let made = derive(&file, "made.glb", &Options::default(), &plan.plan_id).map_err(|e| format!("{}: {e:?}", file.display())).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), before, "the source stays as it is");
        assert!(made.comparison.vertices > 100 && made.comparison.differs.is_empty());
        assert!(made.comparison.rest_vertex_m < 1e-6 && made.comparison.animated_vertex_m < 1e-6, "{:?}", made.comparison);
        // The names of older tags are controls already.
        assert_eq!(made.converted, file.to_string_lossy().contains("creatures"));
        let again = derive(&file, "made.glb", &Options::default(), &plan.plan_id).unwrap();
        assert_eq!(made.export.files(), again.export.files(), "the same plan gives the same bytes");
        let dir = tempfile::tempdir().unwrap();
        let written = made.export.write(dir.path()).unwrap();
        let read = Model::read(&written).unwrap();
        let tag = &read.doc["scenes"][0]["extras"]["il_teatrino"];
        assert_eq!((&tag["schema"], &tag["kind"]), (&json!(1), &json!("canonical_humanoid")));
        let found = Manifest::from_tag(tag).unwrap().unwrap();
        for m in found.modules.iter().flat_map(|m| &m.joints) {
            assert_eq!(read.doc["nodes"][m.node.index]["name"], m.node.name.as_str());
        }
        // Looked at again, the file says the same about itself.
        let second = look(&written, json!({}));
        let brief = |m: &Manifest| m.modules.iter().map(|m| (m.id.clone(), m.status, m.offers.clone())).collect::<Vec<_>>();
        assert_eq!((brief(&second.manifest), &second.manifest.calibration.preset), (brief(&plan.manifest), &plan.manifest.calibration.preset));
        assert!(il_teatrino_model::inspect(&std::fs::read(&written).unwrap(), &|uri| std::fs::read(dir.path().join(uri)).ok()).unwrap().claim.kind.is_some());
    }
}

#[test]
fn a_plan_is_for_one_file_and_one_set_of_options() {
    let (a, b) = (look(&creature("tailed"), json!({})), look(&creature("tailed"), json!({})));
    assert_eq!((&a, serde_json::to_string(&a).unwrap()), (&b, serde_json::to_string(&b).unwrap()));
    assert_ne!(a.plan_id, look(&creature("tailed"), json!({"calibration": "hunched"})).plan_id);
    let dir = tempfile::tempdir().unwrap();
    let other = changed(dir.path(), "tailed", |m| m.doc["materials"][0]["name"] = json!("fur"));
    assert!(matches!(derive(&other, "x.glb", &Options::default(), &a.plan_id), Err(Refused::Stale(_))));
    assert!(matches!(derive(&creature("tailed"), "x.glb", &options(json!({"calibration": "hunched"})), &a.plan_id), Err(Refused::Stale(_))));
    let stopped = json!({"modules": {"jaw": {"enabled": true}}});
    let plan = look(&creature("tailed"), stopped.clone());
    assert!(matches!(derive(&creature("tailed"), "x.glb", &options(stopped), &plan.plan_id), Err(Refused::Stopped(_))));
}

/// Something that no conversion knows keeps its chains, and is no humanoid for older readers.
#[test]
fn a_creature_without_a_known_body_keeps_its_parts() {
    let dir = tempfile::tempdir().unwrap();
    let path = changed(dir.path(), "tailed", |m| {
        for n in list_mut(&mut m.doc, "nodes") {
            let name = n["name"].as_str().unwrap().to_owned();
            if name == "Hips" || name.starts_with("Spine") {
                n["name"] = json!(format!("Lump{name}"));
            }
        }
    });
    let plan = look(&path, json!({}));
    assert!(plan.ready && part(&plan, "body").status == Status::Approximate && part(&plan, "body").offers.is_empty());
    let made = derive(&path, "made.glb", &Options::default(), &plan.plan_id).unwrap();
    assert!(!made.converted && part(&made.plan, "tail.0").is_on());
    let again = Model::parse(&made.export.files().last().unwrap().1, &|_: &str| Err("nothing".into())).unwrap();
    let tag = &again.doc["scenes"][0]["extras"]["il_teatrino"];
    assert_eq!(tag["kind"], "modular_character");
    assert_eq!(il_teatrino_model::tag::parse_extras_json(&again.doc["scenes"][0]["extras"].to_string()), None);
    assert_eq!(node(&again.doc, "Tail1"), part(&made.plan, "tail.0").joints[0].node.index);
}

/// The tag of what a plan makes.
fn made(path: &Path, given: Value) -> (Plan, Value) {
    let plan = look(path, given.clone());
    let made = derive(path, "made.glb", &options(given), &plan.plan_id).unwrap();
    let again = Model::parse(&made.export.files().last().unwrap().1, &|_: &str| Err("nothing".into())).unwrap();
    (made.plan, again.doc["scenes"][0]["extras"]["il_teatrino"].clone())
}

#[test]
fn a_chosen_place_for_equipment_replaces_the_usual_one() {
    let usual = made(&creature("ogre"), json!({})).1["sockets"]["hand_r"].clone();
    assert_eq!((&usual["joint"], &usual["offset_mode"]), (&json!("hand.R"), &json!("boneLength")));
    for file in [creature("ogre"), model(MANNEQUIN)] {
        // The skin's own joint, which is right below the control.
        let head = if file == creature("ogre") { "Head" } else { "head" };
        let (plan, tag) = made(&file, json!({"equipment": {"hand_r": {"joint": head, "offsetM": [0, 0.5, 0]}, "hand_l": {"offsetM": [0, 0, 0.25]}}}));
        let place = |name: &str| plan.manifest.equipment.iter().find(|e| e.name == name).unwrap();
        for (name, joint, offset) in [("hand_r", head, [0., 0.5, 0.]), ("hand_l", "hand.L", [0., 0., 0.25])] {
            let socket = &tag["sockets"][name];
            assert_eq!((&socket["joint"], &socket["offset_m"], &socket["offset_mode"]), (&json!(joint), &json!(offset), &json!("metric")));
            assert_eq!((place(name).joint.name.as_str(), place(name).offset_m), (joint, offset.map(|v| v as f32)));
        }
    }
}

#[test]
fn a_list_for_one_part_leaves_the_others_as_they_are() {
    let ids = |p: &Plan| p.manifest.modules.iter().filter(|m| m.kind.is_chain()).map(|m| (m.id.clone(), m.joints[0].node.name.clone())).collect::<Vec<_>>();
    let id = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    // Its own joints, and no kind, because the file says it.
    let plan = look(&creature("tailed"), json!({"modules": {"tail.0": {"joints": ["Tail1", "Tail2"]}}}));
    assert!(plan.ready, "{:?}", plan.stops);
    assert_eq!(ids(&plan), [id("tail.0", "Tail1"), id("tail.1", "Tail3")]);
    assert_eq!(part(&plan, "tail.1").attached_module.as_deref(), Some("tail.0"));
    // The number of the left wing for the right one.
    let plan = look(&creature("winged"), json!({"modules": {"wing.L.0": {"joints": ["Wing_R_1", "Wing_R_2", "Wing_R_3"]}}}));
    let mut found = ids(&plan);
    found.sort();
    assert_eq!(found, [id("wing.L.0", "Wing_R_1"), id("wing.L.1", "Wing_L_1")]);
    assert!(part(&plan, "wing.L.1").evidence[1].contains("wing.L.0"));
    // A part that is off gives its joints to one that somebody lists.
    let arm = json!({"kind": "limb", "joints": ["LeftArm", "LeftForeArm", "LeftHand"]});
    assert!(stops(&look(&creature("ogre"), json!({"modules": {"limb.L.0": arm}}))).contains(&"conflict"));
    assert_eq!(stops(&look(&creature("ogre"), json!({"modules": {"body": {"enabled": false}, "limb.L.0": arm}}))), [""; 0]);
}

#[test]
fn an_option_proves_nothing_about_the_file() {
    // The wing stays behind when the body moves, whatever somebody says about it.
    let plan = look(&creature("winged_loose"), json!({"modules": {"wing.L.0": {"attachTo": "body"}}}));
    assert_eq!((part(&plan, "wing.L.0").status, part(&plan, "wing.L.0").offers.len()), (Status::Missing, 0));
    assert_eq!(plan.repairs[0].route, "attachment");
    // What hangs on a loose part is loose as well.
    let plan = look(&creature("winged_loose"), json!({"modules": {"wing.L.0": {"joints": ["Wing_L_1"]}}}));
    assert_eq!(["wing.L.0", "wing.L.1", "wing.R.0"].map(|w| part(&plan, w).status), [Status::Missing, Status::Missing, Status::Supported]);
    let dir = tempfile::tempdir().unwrap();
    let chestless = changed(dir.path(), "tailed", |m| {
        list_mut(&mut m.doc, "nodes").iter_mut().filter(|n| n["name"].as_str().unwrap().starts_with("Spine")).for_each(|n| n["name"] = json!("Lump"));
    });
    assert_eq!(stops(&look(&chestless, json!({}))), [""; 0]);
    let back = look(&chestless, json!({"equipment": {"back": {"enabled": true}}}));
    assert!(stops(&back) == ["notThere"] && back.stops[0].fix.contains("equipment/back/joint"), "{:?}", back.stops);
}

#[test]
fn a_tail_can_start_at_the_hip_itself() {
    let dir = tempfile::tempdir().unwrap();
    let path = changed(dir.path(), "tailed", |m| {
        let tail = node(&m.doc, "Tail1");
        m.doc["nodes"][tail]["translation"] = json!([0, 0, 0]);
    });
    assert_eq!(part(&look(&path, json!({})), "tail.0").joints[0].node.name, "Tail1");
}

/// Sketchfab puts a number behind the name of every joint, and one more joint above them.
#[test]
fn joints_that_sketchfab_numbered_are_still_known() {
    let dir = tempfile::tempdir().unwrap();
    let number = |name: &str, only: fn(&str) -> bool| {
        changed(&dir.path().join(format!("{name}{}", only("Hips"))), name, |m| {
            let joints: Vec<_> = list(&m.doc["skins"][0], "joints").iter().filter_map(index).collect();
            for (k, &j) in joints.iter().enumerate() {
                let own = m.doc["nodes"][j]["name"].as_str().unwrap().to_owned();
                if only(&own) {
                    m.doc["nodes"][j]["name"] = json!(format!("mixamorig:{own}_{k:02}"));
                }
            }
        })
    };
    for name in ["ogre", "winged", "ogre_bare_fingers"] {
        let path = number(name, |_| true);
        let (plain, plan) = (look(&creature(name), json!({})), look(&path, json!({})));
        let brief = |p: &Plan| p.manifest.modules.iter().map(|m| (m.id.clone(), m.status, m.offers.clone())).collect::<Vec<_>>();
        assert_eq!(brief(&plan), brief(&plain), "{name}");
        assert!(derive(&path, "made.glb", &Options::default(), &plan.plan_id).unwrap().converted);
    }
    // Numbers of only some joints are part of their names.
    let plan = look(&number("ogre", |n| n.starts_with("Spine")), json!({}));
    assert_eq!(part(&plan, "body").status, Status::Approximate);
}

/// Mixamo ends each finger with a joint that moves nothing.
#[test]
fn the_end_of_a_finger_is_no_limb() {
    let dir = tempfile::tempdir().unwrap();
    let path = changed(dir.path(), "ogre_bare_fingers", |m| {
        let binds = index(&m.doc["skins"][0]["inverseBindMatrices"]).unwrap();
        let mut values = m.arrays[binds].to_floats();
        for last in ["LeftHandIndex3", "RightHandThumb3"] {
            let (above, tip) = (node(&m.doc, last), list(&m.doc, "nodes").len());
            list_mut(&mut m.doc, "nodes").push(json!({"name": last.replace('3', "4"), "translation": [0, 0.02, 0]}));
            m.doc["nodes"][above]["children"] = json!([tip]);
            list_mut(&mut m.doc["skins"][0], "joints").push(json!(tip));
            values.extend_from_within(..16);
        }
        m.arrays[binds] = model_tools::array::Array::floats(16, values);
    });
    let ids = |p: &Plan| p.manifest.modules.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
    let repairs = |p: &Plan| p.repairs.iter().map(|r| r.module.clone()).collect::<Vec<_>>();
    let (plain, plan) = (look(&creature("ogre_bare_fingers"), json!({})), look(&path, json!({})));
    assert_eq!((ids(&plan), repairs(&plan)), (ids(&plain), repairs(&plain)));
}

/// A claw on a finger is a part of its own, with its end and with a joint above it that moves nothing.
#[test]
fn a_claw_on_a_finger_keeps_its_own_joints() {
    let dir = tempfile::tempdir().unwrap();
    let path = changed(dir.path(), "ogre_bare_fingers", |m| {
        let first = list(&m.doc, "nodes").len();
        let finger = node(&m.doc, "LeftHandIndex3");
        m.doc["nodes"][finger]["children"] = json!([first]);
        for (k, name) in ["ClawBase", "ClawRoot", "ClawTip"].into_iter().enumerate() {
            let mut joint = json!({"name": name, "translation": [0, 0.02, 0]});
            if k < 2 {
                joint["children"] = json!([first + k + 1]);
            }
            list_mut(&mut m.doc, "nodes").push(joint);
        }
        // The skin follows the second of them where it followed the head.
        let binds = index(&m.doc["skins"][0]["inverseBindMatrices"]).unwrap();
        let rest = Tree::new(&m.doc).unwrap().rest(&m.doc);
        let head = node(&m.doc, "Head");
        let joints = list_mut(&mut m.doc["skins"][0], "joints");
        let (old, new) = (joints.iter().position(|j| index(j) == Some(head)).unwrap(), joints.len() + 1);
        joints.extend((first..first + 3).map(|j| json!(j)));
        let mut values = m.arrays[binds].to_floats();
        values.extend((first..first + 3).flat_map(|j| rest[j].inverse().as_mat4().to_cols_array()));
        m.arrays[binds] = model_tools::array::Array::floats(16, values);
        let used = index(&m.doc["meshes"][0]["primitives"][0]["attributes"]["JOINTS_0"]).unwrap();
        let model_tools::array::Data::U16(used) = &mut m.arrays[used].data else { panic!() };
        let some = used.iter_mut().filter(|j| usize::from(**j) == old).step_by(2);
        some.for_each(|j| *j = new as u16);
    });
    for joints in [json!(["ClawRoot", "ClawTip"]), json!(["ClawBase", "ClawRoot", "ClawTip"])] {
        let plan = look(&path, json!({"modules": {"claw": {"kind": "appendage", "joints": joints}}}));
        assert!(!stops(&plan).contains(&"conflict"), "{:?}", plan.stops);
        assert_eq!(part(&plan, "claw").joints.len(), joints.as_array().unwrap().len());
    }
}

/// What a joint without weights has as its bind matrix or its scale changes nothing that anybody sees.
#[test]
fn joints_that_move_no_skin_may_have_any_bind_pose() {
    let dir = tempfile::tempdir().unwrap();
    // As Sketchfab writes it: a first joint above all others, and ends of which nobody kept the bind pose.
    let path = changed(dir.path(), "ogre", |m| {
        let binds = index(&m.doc["skins"][0]["inverseBindMatrices"]).unwrap();
        let mut values = m.arrays[binds].to_floats();
        let (count, hips) = (list(&m.doc, "nodes").len(), node(&m.doc, "Hips"));
        list_mut(&mut m.doc, "nodes").extend([
            json!({"name": "_rootJoint", "translation": [0, 0.3, 0], "children": [hips]}),
            json!({"name": "Holster", "translation": [0.1, 0, 0], "scale": [0.9, -1, 1]}),
        ]);
        let hand = node(&m.doc, "LeftHand");
        m.doc["nodes"][hand]["children"] = json!([count + 1]);
        list_mut(&mut m.doc["scenes"][0], "nodes").iter_mut().filter(|n| **n == hips).for_each(|n| *n = json!(count));
        let joints = list_mut(&mut m.doc["skins"][0], "joints");
        joints.insert(0, json!(count));
        joints.push(json!(count + 1));
        let nothing = glam::Mat4::IDENTITY.to_cols_array();
        values = [&nothing[..], &values, &nothing].concat();
        m.arrays[binds] = model_tools::array::Array::floats(16, values);
        let used = index(&m.doc["meshes"][0]["primitives"][0]["attributes"]["JOINTS_0"]).unwrap();
        let model_tools::array::Data::U16(used) = &mut m.arrays[used].data else { panic!() };
        used.iter_mut().for_each(|j| *j += 1);
    });
    let plan = look(&path, json!({}));
    let made = derive(&path, "made.glb", &Options::default(), &plan.plan_id).map_err(|e| format!("{e:?}").chars().take(300).collect::<String>()).unwrap();
    assert!(made.converted && made.comparison.rest_vertex_m < 1e-6 && made.comparison.animated_vertex_m < 1e-6, "{:?}", made.comparison);
}

/// The controls rest in a T pose. A model whose arms hang gets them straight, and still shows the same.
#[test]
fn a_model_with_hanging_arms_is_made_and_compared() {
    let dir = tempfile::tempdir().unwrap();
    let path = changed(dir.path(), "ogre", |m| {
        for (arm, degrees) in [("LeftArm", -50f32), ("RightArm", 50.), ("LeftForeArm", -10.), ("LeftLeg", 5.)] {
            let arm = node(&m.doc, arm);
            m.doc["nodes"][arm]["rotation"] = json!(glam::Quat::from_rotation_z(degrees.to_radians()).to_array());
        }
        // Bound the way it stands now.
        let rest = Tree::new(&m.doc).unwrap().rest(&m.doc);
        let binds = index(&m.doc["skins"][0]["inverseBindMatrices"]).unwrap();
        let joints = list(&m.doc["skins"][0], "joints").iter().filter_map(index);
        let values = joints.flat_map(|j| rest[j].inverse().as_mat4().to_cols_array()).collect();
        m.arrays[binds] = model_tools::array::Array::floats(16, values);
    });
    let plan = look(&path, json!({}));
    let made = derive(&path, "made.glb", &Options::default(), &plan.plan_id).map_err(|e| format!("{e:?}").chars().take(300).collect::<String>()).unwrap();
    assert!(made.comparison.vertices > 100 && made.comparison.rest_vertex_m < 1e-6 && made.comparison.animated_vertex_m < 1e-6, "{:?}", made.comparison);
    let again = Model::parse(&made.export.files().last().unwrap().1, &|_: &str| Err("nothing".into())).unwrap();
    let rest = Tree::new(&again.doc).unwrap().rest(&again.doc);
    let height = |name: &str| rest[node(&again.doc, name)].w_axis.y;
    assert!((height("upper_arm.L") - height("hand.L")).abs() < 1e-6 && (height("upper_arm.R") - height("hand.R")).abs() < 1e-6);
}

/// An ogre that rests in a frame of an animation, as Sketchfab exports it. Its bind matrices still have the T pose.
fn posed(dir: &Path, more: impl FnOnce(&mut Model)) -> PathBuf {
    changed(dir, "ogre", |m| {
        for (joint, axis, degrees) in
            [("Hips", glam::Vec3::X, 25f32), ("Spine", glam::Vec3::Y, 30.), ("LeftArm", glam::Vec3::Z, -70.), ("RightLeg", glam::Vec3::X, 60.)]
        {
            let joint = node(&m.doc, joint);
            m.doc["nodes"][joint]["rotation"] = json!(glam::Quat::from_axis_angle(axis, degrees.to_radians()).to_array());
        }
        let hips = node(&m.doc, "Hips");
        m.doc["nodes"][hips]["translation"][0] = json!(0.7);
        more(m);
    })
}

#[test]
fn a_model_that_rests_in_a_frame_of_a_clip_gets_its_bind_pose_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = posed(dir.path(), |_| {});
    let (still, plan) = (look(&creature("ogre"), json!({})), look(&path, json!({})));
    let about = |p: &Plan| part(p, "body").evidence.join(", ");
    assert!(plan.ready && about(&plan).contains("joints rest in a frame of an animation") && !about(&still).contains("bind pose"), "{}", about(&plan));

    let make = |path: &Path, plan: &Plan| {
        derive(path, "made.glb", &Options::default(), &plan.plan_id).map_err(|e| format!("{e:?}").chars().take(300).collect::<String>()).unwrap()
    };
    let (made, like) = (make(&path, &plan), make(&creature("ogre"), &still));
    // The clips are compared with the file as it is. They do not move every joint that was posed, so this needs new keys.
    assert!(made.converted && made.comparison.clips > 0, "{:?}", made.comparison);
    assert!(made.comparison.rest_vertex_m < 1e-5 && made.comparison.animated_vertex_m < 1e-5, "{:?}", made.comparison);
    let worlds = |d: &model_tools::modules::Derived| {
        let m = Model::parse(&d.export.files().last().unwrap().1, &|_: &str| Err("nothing".into())).unwrap();
        let rest = Tree::new(&m.doc).unwrap().rest(&m.doc);
        ["pelvis", "chest", "hand.L", "foot.R"].map(|name| rest[node(&m.doc, name)])
    };
    for (a, b) in worlds(&made).iter().zip(worlds(&like)) {
        assert!(model_tools::scene::difference(a, &b) < 1e-5, "{a} {b}");
    }
}

#[test]
fn a_bind_pose_that_is_not_clear_is_refused_by_the_plan() {
    let dir = tempfile::tempdir().unwrap();
    let binds = |m: &Model| index(&m.doc["skins"][0]["inverseBindMatrices"]).unwrap();
    // A bind matrix of a joint that moves skin.
    let bind = |m: &mut Model, change: fn(&mut [f32])| {
        let (a, arm) = (binds(m), node(&m.doc, "LeftArm"));
        let k = list(&m.doc["skins"][0], "joints").iter().position(|j| *j == arm).unwrap();
        let mut values = m.arrays[a].to_floats();
        change(&mut values[k * 16..][..16]);
        m.arrays[a] = model_tools::array::Array::floats(16, values);
    };
    let why = |name: &str, change: &dyn Fn(&mut Model)| {
        let plan = look(&posed(&dir.path().join(name), |m| change(m)), json!({}));
        let body = part(&plan, "body");
        assert_eq!(body.status, Status::Approximate, "{name}");
        body.checks.iter().filter(|c| !c.passed).map(|c| c.detail.clone()).collect::<Vec<_>>().join("; ")
    };
    let none = why("none", &|m| drop(model_tools::document::remove(&mut m.doc["skins"][0], "inverseBindMatrices")));
    assert!(none.contains("has no bind matrices"), "{none}");
    let uneven = why("uneven", &|m| bind(m, |v| v[..4].iter_mut().for_each(|x| *x *= 2.)));
    assert!(uneven.contains("LeftArm") && uneven.contains("unevenly"), "{uneven}");
    let mesh = |m: &Model| list(&m.doc, "nodes").iter().position(|n| !n["skin"].is_null()).unwrap();
    let larger = why("larger", &|m| {
        let i = mesh(m);
        m.doc["nodes"][i]["scale"] = json!([1.2, 1.2, 1.2]);
    });
    assert!(larger.contains("another size"), "{larger}");
    let places = why("places", &|m| {
        let mut twin = m.doc["nodes"][mesh(m)].clone();
        (twin["name"], twin["translation"]) = (json!("twin"), json!([0, 1, 0]));
        let i = list(&m.doc, "nodes").len();
        list_mut(&mut m.doc, "nodes").push(twin);
        list_mut(&mut m.doc["scenes"][0], "nodes").push(json!(i));
    });
    assert!(places.contains("different places"), "{places}");
    // The hand would come off a forearm whose place nobody knows, and no vertex would show it.
    let idle = why("idle", &|m| {
        let at = |name: &str| list(&m.doc["skins"][0], "joints").iter().position(|j| *j == node(&m.doc, name)).unwrap() as u16;
        let (from, to) = (at("LeftForeArm"), at("LeftArm"));
        let used = index(&m.doc["meshes"][0]["primitives"][0]["attributes"]["JOINTS_0"]).unwrap();
        let model_tools::array::Data::U16(used) = &mut m.arrays[used].data else { panic!() };
        used.iter_mut().filter(|j| **j == from).for_each(|j| *j = to);
    });
    assert!(idle.contains("LeftForeArm") && idle.contains("moves no skin"), "{idle}");
    let two = why("two", &|m| {
        // The same mesh once more, with a skin that has the arm somewhere else.
        let (mut skin, mut mesh) = (m.doc["skins"][0].clone(), list(&m.doc, "nodes").iter().find(|n| !n["skin"].is_null()).unwrap().clone());
        let other = m.arrays[binds(m)].clone();
        skin["inverseBindMatrices"] = json!(m.push("MAT4", other));
        bind(m, |v| v[12] += 0.1);
        (mesh["skin"], mesh["name"]) = (json!(1), json!("twin"));
        list_mut(&mut m.doc, "skins").push(skin);
        let twin = list(&m.doc, "nodes").len();
        list_mut(&mut m.doc, "nodes").push(mesh);
        list_mut(&mut m.doc["scenes"][0], "nodes").push(json!(twin));
    });
    assert!(two.contains("LeftArm") && two.contains("disagree"), "{two}");
}

/// Shapes without names are there, but nobody can ask for them.
#[test]
fn shapes_without_names_are_not_called_missing() {
    let dir = tempfile::tempdir().unwrap();
    let path = changed(dir.path(), "ogre", |m| {
        let primitive = &mut m.doc["meshes"][0]["primitives"][0];
        primitive["targets"] = json!([{"POSITION": primitive["attributes"]["POSITION"]}]);
    });
    let why = |p: &Plan| part(p, "face").checks[0].detail.clone();
    assert_eq!(why(&look(&creature("ogre"), json!({}))), "no face shapes and no face joints");
    let plan = look(&path, json!({}));
    assert_eq!((part(&plan, "face").status, part(&plan, "face").offers.len()), (Status::Missing, 0));
    assert_eq!(why(&plan), "the names of the shapes do not say what they do, and there are no face joints");
    // These names are known, but belong to other parts.
    for (name, id) in [("jawOpen", "jaw"), ("eyeLookUpLeft", "eyes")] {
        let path = changed(&dir.path().join(name), "ogre", |m| {
            let mesh = &mut m.doc["meshes"][0];
            mesh["primitives"][0]["targets"] = json!([{"POSITION": mesh["primitives"][0]["attributes"]["POSITION"]}]);
            mesh["extras"] = json!({"targetNames": [name]});
        });
        let plan = look(&path, json!({}));
        assert_ne!(part(&plan, id).status, Status::Missing);
        assert_eq!(why(&plan), "the shapes with known names only move the jaw or the eyes, and there are no face joints");
    }
}

#[test]
fn bind_matrices_of_another_size_are_a_damaged_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = changed(dir.path(), "ogre", |m| {
        let binds = index(&m.doc["skins"][0]["inverseBindMatrices"]).unwrap();
        let count = m.arrays[binds].len();
        m.arrays[binds] = model_tools::array::Array::floats(4, vec![1.; count * 4]);
        m.doc["accessors"][binds]["type"] = json!("VEC4");
    });
    assert!(stops(&look(&path, json!({}))).contains(&"brokenBind"));
}

/// A humanoid that lost a control is one in name only.
#[test]
fn a_file_is_not_called_a_humanoid_without_its_controls() {
    let dir = tempfile::tempdir().unwrap();
    let mut m = Model::read(&model(MANNEQUIN)).unwrap();
    let chest = node(&m.doc, "chest");
    m.doc["nodes"][chest]["name"] = json!("lump");
    // A node says it, too.
    m.doc["nodes"][chest]["extras"] = json!({"il_teatrino": m.doc["scenes"][0]["extras"]["il_teatrino"].clone()});
    let path = m.export("changed.glb").unwrap().0.write(dir.path()).unwrap();
    let (plan, tag) = made(&path, json!({}));
    let derived = derive(&path, "made.glb", &Options::default(), &plan.plan_id).unwrap();
    let report = il_teatrino_model::inspect(&derived.export.files().last().unwrap().1, &|_| None).unwrap();
    assert!(!report.problems.iter().any(|p| p.code == "invalid_controls"), "{:?}", report.problems);
    assert_eq!((part(&plan, "body").status, &tag["kind"]), (Status::Approximate, &json!("modular_character")));
    assert!(tag["skeleton"].is_null() && Manifest::from_tag(&tag).unwrap().is_some());
}

/// One vertex, one face shape and one weight are enough to notice.
#[test]
fn every_vertex_and_face_shape_is_compared() {
    let source = Model::read(&model(AVATAR)).unwrap();
    let shift = |m: &mut Model, accessor: &Value| {
        let a = index(accessor).unwrap();
        let mut values = m.arrays[a].to_floats();
        // An odd one, far into the mesh.
        let v = (m.arrays[a].len() / 2) | 1;
        values[v * 3 + 1] += 0.01;
        m.arrays[a] = model_tools::array::Array::floats(3, values);
    };
    let other = |change: &dyn Fn(&mut Model)| {
        let mut m = source.clone();
        change(&mut m);
        model_tools::modules::compare(&source, &m, glam::DMat4::IDENTITY, &[], &[]).unwrap()
    };
    let same = other(&|_| {});
    assert!(same.differs.is_empty() && same.rest_vertex_m == 0. && same.animated_vertex_m == 0.);
    let primitive = |m: &Model| m.doc["meshes"][0]["primitives"][0].clone();
    let moved = other(&|m| shift(m, &primitive(m)["attributes"]["POSITION"]));
    assert!((moved.rest_vertex_m - 0.01).abs() < 1e-3, "{moved:?}");
    let shaped = other(&|m| shift(m, &primitive(m)["targets"][3]["POSITION"]));
    assert!((shaped.rest_vertex_m - 0.01).abs() < 1e-3 && shaped.animated_vertex_m == 0., "{shaped:?}");
    let count = list(&source.doc["meshes"][0]["primitives"][0], "targets").len();
    let on = other(&|m| m.doc["meshes"][0]["weights"] = json!(vec![0.5; count]));
    assert_eq!(on.differs, ["the weights of the face shapes changed"]);
}
