use super::*;
use crate::performance::Plain;

/// A prop that is always at the same place, and no arms.
struct Table;
impl Surroundings for Table {
    fn stand(&self, _: &Acting, _: f32) -> Result<Stand, String> {
        Ok(Stand { prop: Some(([0., 1., 0.4], [0., 0., 0., 1.])), arms: None })
    }
    fn blocks(&self, prop: &str) -> Result<(String, Vec<grips::Block>), String> {
        Ok((format!("{prop}.glb"), vec![([0.015, 0.015, 0.18], [0.; 3])]))
    }
}

fn op(v: Value) -> Edit {
    serde_json::from_value(v).unwrap_or_else(|e| panic!("{e}"))
}
fn acting(data: Value) -> Acting {
    Acting { data, ..Acting::default() }
}
fn run(old: Option<&Acting>, change: Value) -> Result<Acting, String> {
    edit(old, &Plain, &op(change), &Table).map(|a| a.expect("something is left"))
}
fn after(data: Value, change: Value) -> Value {
    run(Some(&acting(data)), change).unwrap().data
}

#[test]
fn expressions_blend_from_what_plays() {
    let first = run(None, json!({"op": "expressions", "mix": {"happy": 0.6, "surprised": 0.3}, "frame": 20})).unwrap();
    let tracks = json!({"happy": [[10.0, 0.0], [20.0, 0.6]], "surprised": [[10.0, 0.0], [20.0, 0.3]]});
    assert_eq!(first.data, json!({"version": 3, "faceLimits": true, "tracks": tracks}));
    // What played before fades out, from where it was. Other tracks stay.
    let mut old = first.data;
    old["tracks"]["JawOpen"] = json!([[0, 0.2]]);
    let next = after(old.clone(), json!({"op": "expressions", "mix": {"sad": 1}, "frame": 60, "ease": 15}));
    let at = |v: &Value, k: &str, f: f32| Score::parse(v, &Plain).unwrap().get(k, f);
    let seen = [("happy", 45.), ("happy", 60.), ("surprised", 60.), ("sad", 45.), ("sad", 60.), ("sad", 99.)].map(|(k, f)| at(&next, k, f));
    assert_eq!(seen, [0.6, 0., 0., 0., 1., 1.]);
    assert_eq!((&next["tracks"]["JawOpen"], next["tracks"].get("angry")), (&old["tracks"]["JawOpen"], None));
    // A key in between is not lost, and the same call again changes nothing.
    let half = json!({"op": "expressions", "mix": {"sad": 0.5}, "frame": 62, "ease": 30});
    let close = after(next, half.clone());
    assert_eq!(at(&close, "sad", 60.), 1.);
    assert_eq!(after(close.clone(), half), close);
    let calm = after(close, json!({"op": "expressions", "mix": {"neutral": 1}, "frame": 90}));
    assert!(EXPRESSIONS.iter().skip(1).all(|(k, _)| at(&calm, k, 90.) == 0.));
    // An old score keeps its version, because these are old tracks.
    let old = json!({"version": 1, "tracks": {"happy": [[0, 1]]}});
    assert_eq!(after(old, json!({"op": "expressions", "mix": {"sad": 1}, "frame": 9, "ease": 3}))["version"], 1);
}

#[test]
fn keyed_gestures_leave_old_scores_alone() {
    let gesture = |side: &str, name: &str, frame: f32| json!({"op": "gesture", "side": side, "gesture": name, "frame": frame});
    let mut both = gesture("both", "present", 30.);
    both["ease"] = json!(6);
    let a = run(None, both).unwrap();
    let a = run(Some(&a), gesture("right", "fist", 10.)).unwrap();
    let v = run(Some(&a), gesture("right", "phone", 10.)).unwrap().data;
    let right = json!([{"frame": 10.0, "pose": "phone", "weight": 1.0}, {"frame": 30.0, "pose": "present", "weight": 1.0, "ease": 6.0}]);
    assert_eq!((&v["gestures"]["R"], v["gestures"]["L"].as_array().unwrap().len()), (&right, 1));
    // The other hand of an old score can have the new ones.
    let old = json!({"version": 1, "tracks": {"fistR": [[0, 1]]}});
    assert_eq!(after(old.clone(), gesture("right", "point", 5.)), json!({"version": 1, "tracks": {"fistR": [[0, 1]], "pointR": [[5.0, 1.0]]}}));
    assert!(run(Some(&acting(old.clone())), gesture("right", "phone", 5.)).unwrap_err().contains("gesture tracks"));
    let v = after(old, gesture("left", "phone", 5.));
    assert!(v["version"] == 3 && v.get("faceLimits").is_none() && v["tracks"]["fistR"] == json!([[0, 1]]));
    // Editing one hand of a mirrored pair separates them.
    let pair = json!({"version": 3, "gestures": {"R": [{"frame": 0, "pose": "open"}], "L": "mirror"}});
    let v = after(pair, gesture("left", "fist", 9.));
    assert_eq!((v["gestures"]["L"].as_array().unwrap().len(), v["gestures"]["R"].as_array().unwrap().len()), (2, 1));
}

#[test]
fn looks_and_limits_replace_the_older_gaze() {
    let old = json!({"version": 1, "gaze": "Bob"});
    let v = after(old, json!({"op": "look", "at": {"eyes": "Ann"}, "frame": 40, "head": 0.6}));
    assert_eq!(v, json!({"version": 3, "look": [{"frame": 0, "at": {"object": "Bob"}, "head": 0}, {"frame": 40.0, "at": {"eyes": "Ann"}, "head": 0.6}]}));
    let v = after(v, json!({"op": "eye_limits", "up": 12, "converge": 0.5}));
    assert_eq!(v["eyes"], json!({"up": 12.0, "converge": 0.5}));
    let v = after(v, json!({"op": "eye_limits", "down": 9}));
    assert_eq!(v["eyes"], json!({"up": 12.0, "converge": 0.5, "down": 9.0}));
    // One eye alone needs the new gaze, and keeps it when the last look goes.
    let v = after(json!({"version": 1}), json!({"op": "key", "channel": "gazeXL", "frame": 3, "weight": -0.5}));
    assert_eq!(v, json!({"version": 3, "eyes": {}, "tracks": {"gazeXL": [[3.0, -0.5]]}}));
    let v = json!({"version": 3, "look": [{"frame": 0, "at": "camera"}], "tracks": {"gazeXL": [[3, 0.5]]}});
    assert_eq!(after(v, json!({"op": "remove_key", "channel": "look", "frame": 0}))["eyes"], json!({}));
}

#[test]
fn keys_go_one_by_one_and_then_the_track() {
    let v = json!({"version": 3, "tracks": {"happy": [[0, 1], [9, 0]]}, "gestures": {"L": [{"frame": 4, "pose": "fist"}], "R": "mirror"}});
    let v = after(v, json!({"op": "remove_key", "channel": "happy", "frame": 9}));
    assert_eq!(v["tracks"]["happy"], json!([[0, 1]]));
    let v = after(v, json!({"op": "remove_key", "channel": "happy", "frame": 0}));
    assert!(v.get("tracks").is_none());
    assert_eq!(after(v, json!({"op": "remove_key", "channel": "gestures.L", "frame": 4})), json!({"version": 3}));
}

#[test]
fn a_region_takes_its_bends_and_its_prop_along() {
    let mut a = run(None, json!({"op": "bend_finger", "side": "left", "finger": "index", "base": 20})).unwrap();
    for change in [
        json!({"op": "bend_wrist", "side": "left", "twist": 30}),
        json!({"op": "bend_wrist", "side": "right", "flexion": 10}),
        json!({"op": "key", "channel": "happy", "frame": 0, "weight": 1}),
    ] {
        a = run(Some(&a), change).unwrap();
    }
    assert_eq!(json!(a.bends), json!({"L": {"fingers": {"index": [20.0, 0.0, 0.0, 0.0, 0.0]}, "wrist": [0.0, 0.0, 30.0]}, "R": {"wrist": [10.0, 0.0, 0.0]}}));
    let free = run(Some(&a), json!({"op": "bend_wrist", "side": "right"})).unwrap();
    assert!(!free.bends.contains_key("R"));
    let left = run(Some(&a), json!({"op": "reset", "region": "left_hand"})).unwrap();
    assert!(!left.bends.contains_key("L") && left.bends.contains_key("R") && left.data["tracks"]["happy"] == json!([[0.0, 1.0]]));
    // Bends alone are enough to stay.
    let bare = run(Some(&a), json!({"op": "reset", "region": "face"})).unwrap();
    assert_eq!((bare.data, bare.bends.len()), (json!({"version": 3}), 2));
    let grip = json!({"path": "a.glb", "half": [0.01, 0.01, 0.1], "position": [0, 1, 0], "L": [0, 0, 0]});
    let holds = Acting { prop: Some("bat".into()), ..acting(json!({"version": 3, "grip": grip})) };
    assert_eq!(edit(Some(&holds), &Plain, &op(json!({"op": "reset", "region": "grip"})), &Table).unwrap(), None);
    assert_eq!(edit(Some(&a), &Plain, &op(json!({"op": "reset"})), &Table).unwrap(), None);
}

/// Nothing is written unless all of it is right, and there is always a reason.
#[test]
fn every_refusal_has_a_reason() {
    let old = acting(json!({"version": 3, "tracks": {"happy": [[0, 1]]}}));
    let tracks =
        acting(json!({"version": 2, "grip": {"path": "a.glb", "half": [1, 1, 1], "L": [0, 0, 0], "position": [0, 1, 0]}, "tracks": {"gripL": [[0, 1]]}}));
    for (of, change, reason) in [
        (&old, json!({"op": "key", "channel": "happy", "frame": 0, "weight": -1}), "must be from 0 to 1"),
        (&old, json!({"op": "key", "channel": "happy", "frame": -2, "weight": 1}), "0 or more"),
        (&old, json!({"op": "expressions", "mix": {"glad": 1}, "frame": 0}), "no expression glad. Use neutral, happy"),
        (&old, json!({"op": "expressions", "mix": {"happy": 2}, "frame": 0}), "must be from 0 to 1"),
        (&old, json!({"op": "expressions", "mix": {}, "frame": 0}), "names no expression"),
        (&old, json!({"op": "remove_key", "channel": "happy", "frame": 3}), "no key at frame 3"),
        (&old, json!({"op": "look", "at": "ceiling", "frame": 3}), "at must be camera"),
        (&old, json!({"op": "eye_limits", "up": 90}), "up must be from 0 to 60"),
        (&old, json!({"op": "gesture", "side": "left", "gesture": "wave", "frame": 0}), "no gesture wave"),
        (&old, json!({"op": "bend_finger", "side": "left", "finger": "toe"}), "one of thumb"),
        (&old, json!({"op": "bend_finger", "side": "left", "finger": "index", "oppose": 5}), "only a thumb"),
        (&old, json!({"op": "bend_wrist", "side": "left", "twist": 1e9}), "-180 to 180"),
        (&old, json!({"op": "pick_up", "side": "left", "frame": 0}), "add_prop first"),
        (&old, json!({"op": "add_prop", "prop": "bat"}), "no shoulders and arms"),
        (&old, json!({"op": "reset", "region": "mouth"}), "Use face, eyes"),
        (&tracks, json!({"op": "release", "side": "left", "frame": 0}), "gripL and gripR"),
        (&tracks, json!({"op": "add_prop", "prop": "bat"}), "has a prop already"),
    ] {
        let found = edit(Some(of), &Plain, &op(change.clone()), &Table).unwrap_err();
        assert!(found.contains(reason), "{change}: {found}");
    }
    assert!(serde_json::from_value::<Edit>(json!({"op": "key", "chanel": "x", "frame": 0, "weight": 0})).is_err());
}

#[test]
fn inspecting_says_what_plays() {
    let data = json!({"version": 3, "look": [{"frame": 0, "at": "camera"}, {"frame": 50, "at": "prop"}],
        "tracks": {"happy": [[0, 0], [30, 1]]}, "visemes": [{"startSec": 1.9, "endSec": 2.1, "viseme": "PP", "weight": 1}],
        "gestures": {"L": [{"frame": 80, "pose": "fist"}]},
        "grip": {"path": "a.glb", "half": [0.015, 0.015, 0.18], "R": [0, 0, -0.1], "L": [0, 0, 0.1],
            "holds": [{"hand": "R", "start": 30, "end": 60}, {"hand": "L", "start": 55}],
            "carry": [{"frame": 0, "by": "world", "position": [0, 1.1, 0.4]}, {"frame": 30, "by": "R"}, {"frame": 55, "by": "L", "position": [0, 1.2, 0.4]}]}});
    let a = Acting { bends: [("R".to_string(), HandBends { wrist: Some([0., 0., 12.]), ..HandBends::default() })].into(), ..acting(data) };
    let score = Score::parse(&a.data, &Plain).unwrap();
    let v = inspect(&score, &a, 58.);
    assert_eq!((&v["carriedBy"], &v["look"]["at"], &v["tracks"]["happy"], &v["speech"]["PP"]), (&json!("L"), &json!("prop"), &json!(1.0), &json!(1.0)));
    // Before its first key, a hand already has that gesture.
    let left = &v["hands"]["L"];
    assert_eq!((&left["gesture"]["frame"], &left["gesture"]["pose"], &left["nextGestureFrame"]), (&json!(80.0), &json!({"fist": 1.0}), &json!(80.0)));
    assert_eq!((&left["grip"]["touches"], &left["grip"]["hold"]["start"], left["grip"]["hold"].get("end")), (&json!(true), &json!(55), None));
    assert_eq!((&v["hands"]["R"]["bends"]["wrist"], &v["hands"]["R"]["grip"]["touches"]), (&json!([0.0, 0.0, 12.0]), &json!(true)));
    assert_eq!(inspect(&score, &a, 10.)["carriedBy"], "world");
}
