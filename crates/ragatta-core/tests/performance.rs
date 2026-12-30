//! Scores of version 1 to 3: what they mean, that they stay as written, and that a cut plays them. The documents come from Il Teatrino.

use ragatta_core::channels::VISEMES;
use ragatta_core::performance::face::Face;
use ragatta_core::performance::{Now, Plain, Score, frame_at, upgraded};
use ragatta_core::{Acting, AppState, Diff, Placement, SceneDoc, reconcile, state_at};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const OLD: &str = include_str!("fixtures/performance/old_scores.json");
const TALK: &str = include_str!("fixtures/performance/talk.json");
const PP: usize = 1;

fn talk() -> Value {
    serde_json::from_str::<Value>(TALK).unwrap()["scores"][0].clone()
}

fn score(v: &Value) -> Score {
    Score::parse(v, &Plain).unwrap_or_else(|e| panic!("{e}: {v}"))
}

fn legacy(path: &str) -> Value {
    json!({
        "version": 1,
        "tracks": {"happy": [[0, 0], [30, 1]]},
        "visemes": [{"startSec": 0.1, "endSec": 0.4, "viseme": "PP", "weight": 1}],
        "grip": {"path": path, "R": [0, 0, 0], "half": [0.1, 0.1, 0.1], "position": [0, 1, 0]}
    })
}

#[test]
fn legacy_grip_binds_without_losing_expression_or_speech() {
    let written = legacy("models//props/./mug.glb");
    let before = written.to_string();
    let s = score(&written);
    assert_eq!(s.get("happy", 15.), 0.5);
    assert_eq!((s.speech(6.)[PP], s.speech(30.)[PP], s.speech(6.)[PP]), (1., 0., 1.));
    assert!(s.grip().is_some_and(|g| g.has(1) && !g.has(0) && !g.timed()));
    assert_eq!(written.to_string(), before, "the document stays as it was written");
    let second = upgraded(&written).unwrap();
    assert_eq!((&second["version"], &second["grip"]["path"]), (&json!(2), &json!("models/props/mug.glb")));
    assert_eq!(upgraded(&second).unwrap(), second);
    for path in ["../mug.glb", "/bad.glb", "props/../bad.gltf", "user://bad.glb", "prop.glb#Scene1", "prop.obj"] {
        assert!(Score::parse(&legacy(path), &Plain).unwrap_err().contains("path must name a model"), "{path}");
    }
}

#[test]
fn versions_guard_the_fields_that_came_with_them() {
    let bad = |v: Value| Score::parse(&v, &Plain).unwrap_err();
    let pose = json!({"R": [{"frame": 0, "pose": "fist"}]});
    assert!(bad(json!({"version": 4})).contains("version must be 1, 2 or 3") && bad(json!([])).contains("JSON object"));
    assert!(bad(json!({"version": 2, "gestures": pose})).contains("gestures needs version 3"));
    assert!(bad(json!({"version": 1, "faceLimits": true})).contains("faceLimits needs version 3"));
    assert!(bad(json!({"version": 3, "faceLimits": 1})).contains("true or false"));
    assert!(bad(json!({"version": 3, "gestures": pose, "tracks": {"fistR": [[0, 1]]}})).contains("old gesture tracks"));
    score(&json!({"version": 3, "gestures": pose, "faceLimits": true, "tracks": {"fistL": [[0, 1]]}}));
    let mut held = legacy("a.glb");
    held["version"] = json!(2);
    held["grip"]["holds"] = json!([{"hand": "R", "start": 20}]);
    assert!(bad(held.clone()).contains("needs version 3"));
    held["version"] = json!(3);
    score(&held);
    held["tracks"]["gripR"] = json!([[0, 1]]);
    assert!(bad(held).contains("cannot have holds"));
    for (tracks, reason) in [
        (json!({"happy": []}), "no keys"),
        (json!({"happy": [[1, 2]]}), "from 0 to 1"),
        (json!({"happy": [[5, 1], [5, 0]]}), "increase"),
        (json!({"happy": [[0, -0.1]]}), "from 0 to 1"),
        (json!({"happy": 1}), "not a list"),
    ] {
        assert!(bad(json!({"tracks": tracks})).contains(reason), "{reason}");
    }
    assert_eq!(score(&json!({"tracks": {"gazeX": [[0, -0.5]], "hand.L": [[0, -1]]}})).get("hand.L", 3.), -1.);
}

#[test]
fn a_cue_overlapping_another_or_past_the_end_is_refused() {
    let cue = |from: f32, to: f32, name: &str, weight: f32| json!({"startSec": from, "endSec": to, "viseme": name, "weight": weight});
    let bad = |cues: Value| Score::parse(&json!({"durationSec": 2, "visemes": cues}), &Plain).unwrap_err();
    assert!(bad(json!([cue(0., 1., "PP", 1.), cue(0.5, 1.5, "aa", 1.)])).contains("viseme 1: it overlaps"));
    assert!(bad(json!([cue(1., 2.5, "PP", 1.)])).contains("beyond durationSec"));
    assert!(bad(json!([cue(1., 1., "PP", 1.)])).contains("ends before it starts"));
    assert!(bad(json!([cue(0., 1., "pp", 1.)])).contains("viseme must be one of Sil, PP"));
    assert!(bad(json!([cue(0., 1., "PP", 1.5)])).contains("from 0 to 1"));
}

/// Every score that Il Teatrino keeps for its own regression checks.
#[test]
fn every_old_score_is_read_kept_and_played_from_any_side() {
    let all: BTreeMap<String, Value> = serde_json::from_str(OLD).unwrap();
    assert_eq!(all.len(), 27 - 2);
    let mut played = 0;
    for (name, entry) in &all {
        let Some(data) = (if entry["actor"].is_null() { Some(entry) } else { entry["actor"].get("performance") }) else { continue };
        let acting = Acting { data: data.clone(), ..Default::default() };
        acting.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
        let saved = serde_json::to_string(&acting).unwrap();
        assert_eq!(serde_json::from_str::<Acting>(&saved).unwrap(), acting, "{name}");
        let s = score(data);
        let at = |f: u32| (s.speech(f as f32), s.gesture(0, f as f32), s.gesture(1, f as f32), s.get("happy", f as f32));
        let forward: Vec<_> = (0..=120).map(at).collect();
        assert!((0..=120).rev().all(|f| at(f) == forward[f as usize]), "{name}");
        played += 1;
    }
    assert_eq!(played, 23);
}

#[test]
fn speech_takes_the_most_of_each_shape_and_shares_what_is_above_one() {
    let s = score(&json!({
        "visemes": [{"startSec": 1.0, "endSec": 1.5, "viseme": "aa", "weight": 0.8}],
        "tracks": {"aa": [[0, 0.3]], "PP": [[0, 0.6]]}
    }));
    let aa = VISEMES.iter().position(|v| *v == "aa").unwrap();
    // The larger of cue and track counts, not their sum. Together they are 1.4, so both shrink alike.
    let both = s.speech(36.);
    assert!((both[aa] - 0.8 / 1.4).abs() < 1e-6 && (both[PP] - 0.6 / 1.4).abs() < 1e-6, "{both:?}");
    // At most 1 leaves the weights alone.
    assert_eq!((s.speech(0.)[aa], s.speech(0.)[PP]), (0.3, 0.6));

    let one = score(&json!({"visemes": [{"startSec": 1.0, "endSec": 1.5, "viseme": "PP", "weight": 1}]}));
    let at = |sec: f32| one.speech(sec * 30.)[PP];
    // It comes over the 40 ms before, and goes over the 45 ms after.
    assert_eq!((at(0.95), at(1.0), at(1.5), at(1.55)), (0., 1., 1., 0.));
    assert!((at(0.98) - 0.5).abs() < 1e-3 && (at(1.5225) - 0.5).abs() < 1e-3 && at(1.544) < 0.01);
    let shifted = score(&json!({"offsetSec": 0.5, "intensity": 0.5, "visemes": [{"startSec": 1.0, "endSec": 1.5, "viseme": "PP", "weight": 1}]}));
    assert_eq!((shifted.speech(33.)[PP], shifted.speech(51.)[PP]), (0., 0.5));
}

/// The face of a model with the shapes that `talk` moves, without its mesh.
fn face(limited: bool) -> (Face, Vec<String>) {
    let mut names: Vec<_> = ["JawOpen", "MouthClose", "MouthSmileLeft", "MouthSmileRight", "EyeBlinkLeft", "EyeWideLeft", "TongueOut"].map(String::from).into();
    names.extend(VISEMES.map(String::from));
    (Face::new(&names, &Plain, limited, &[]), names)
}

#[test]
fn talk_replays_at_every_cue_boundary_from_either_side() {
    let (doc, s) = (talk(), score(&talk()));
    let (face, names) = face(s.limited());
    let at = |name: &str| names.iter().position(|n| n == name).unwrap();
    let play = |sec: f32| {
        let mut w = vec![0.; names.len()];
        face.play(&s, Now { frame: frame_at(sec), phase: 0. }, None, &mut w);
        w
    };
    let cues = doc["visemes"].as_array().unwrap();
    assert_eq!(cues.len(), 20);
    let mut times = vec![];
    for (i, cue) in cues.iter().enumerate() {
        let (start, end) = (cue["startSec"].as_f64().unwrap() as f32, cue["endSec"].as_f64().unwrap() as f32);
        let shape = VISEMES.iter().position(|v| *v == cue["viseme"]).unwrap();
        // In the middle only this cue counts. At a boundary both neighbours are complete, 1.8 together, so each has half.
        let middle = s.speech((start + end) / 2. * 30.);
        assert!((middle[shape] - 0.9).abs() < 1e-6 && (middle.iter().sum::<f32>() - 0.9).abs() < 1e-6, "cue {i}");
        if let Some(next) = cues.get(i + 1) {
            let next = VISEMES.iter().position(|v| *v == next["viseme"]).unwrap();
            let edge = s.speech(end * 30.);
            assert!((edge[shape] - 0.5).abs() < 1e-3 && (edge[next] - 0.5).abs() < 1e-3, "cue {i}: {edge:?}");
        }
        times.extend([start - 0.02, start, start + 0.02, (start + end) / 2., end, end + 0.02, end + 0.045]);
    }
    times.sort_by(f32::total_cmp);
    let forward: Vec<_> = times.iter().map(|t| play(*t)).collect();
    let backward: Vec<_> = times.iter().rev().map(|t| play(*t)).collect();
    assert!(forward.iter().eq(backward.iter().rev()), "a frame does not depend on the one before");
    assert!(forward.iter().flatten().all(|w| (0. ..=1.).contains(w)));
    // The smile at 1.68 s is 0.4 * 0.72. A closed mouth takes 0.65 + 0.35 of what PP has away from it.
    let smile = 0.4 * 0.72;
    let lips = play(1.68);
    assert!((lips[at("PP")] - 0.9).abs() < 1e-6 && (lips[at("MouthSmileLeft")] - smile * 0.1).abs() < 1e-6, "{lips:?}");
    let open = play(1.86);
    assert!((open[at("U")] - 0.9).abs() < 1e-6 && (open[at("MouthSmileLeft")] - smile * (1. - 0.9 * 0.35)).abs() < 1e-6);
    // Surprise would open the jaw, but speech has it.
    assert!(play(2.7)[at("JawOpen")] < 0.4 * 0.58 * 0.11);
}

#[test]
fn face_limits_are_opt_in() {
    let run = |more: Value| {
        let mut v = json!({"tracks": {"MouthClose": [[0, 1]], "TongueOut": [[0, 1]], "EyeBlinkLeft": [[0, 1]], "EyeWideLeft": [[0, 0.5]]}});
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let s = score(&v);
        let (face, names) = face(s.limited());
        let mut w = vec![0.; names.len()];
        let jaw = face.play(&s, Now::default(), None, &mut w);
        (jaw, names.iter().cloned().zip(w).filter(|(_, w)| *w > 0.).collect::<BTreeMap<_, _>>())
    };
    let (jaw, plain) = run(json!({"version": 1}));
    assert_eq!((jaw, plain["MouthClose"], plain.get("JawOpen"), plain.get("EyeWideLeft")), (0., 1., None, None));
    assert_eq!(run(json!({"version": 3})), (jaw, plain));
    // The tongue opens the jaw, and the lips close no further than that.
    let (jaw, limited) = run(json!({"version": 3, "faceLimits": true}));
    assert!((jaw - 0.65).abs() < 1e-6 && limited["JawOpen"] == jaw && (limited["MouthClose"] - 0.68 / 1.4).abs() < 1e-6, "{limited:?}");
}

#[test]
fn a_score_is_played_on_top_of_what_the_pose_has() {
    let s = score(&json!({"tracks": {"happy": [[0, 0.5]], "JawOpen": [[0, 0.2]]}}));
    let (face, names) = face(false);
    let mut w: Vec<_> = names.iter().map(|n| if matches!(n.as_str(), "MouthSmileLeft" | "JawOpen" | "EyeBlinkLeft") { 0.3 } else { 0. }).collect();
    face.play(&s, Now::default(), None, &mut w);
    let at = |name: &str| w[names.iter().position(|n| n == name).unwrap()];
    // An expression adds, a track of the shape itself replaces, and the rest stays.
    assert!((at("MouthSmileLeft") - 0.66).abs() < 1e-6 && at("JawOpen") == 0.2 && at("EyeBlinkLeft") == 0.3);
}

#[test]
fn a_score_without_speech_leaves_the_mouth_of_the_pose_alone() {
    let (face, names) = face(false);
    let pp = names.iter().position(|n| n == "PP").unwrap();
    let play = |v: Value, sec: f32| {
        let mut w = vec![0.; names.len()];
        w[pp] = 0.6;
        face.play(&score(&v), Now { frame: frame_at(sec), phase: 0. }, None, &mut w);
        w[pp]
    };
    assert_eq!(play(json!({"tracks": {"autoBlink": [[0, 1]]}}), 0.), 0.6);
    // A key of zero, or a cue at any time, takes it over.
    assert_eq!(play(json!({"tracks": {"PP": [[0, 0]]}}), 0.), 0.);
    assert_eq!(play(json!({"visemes": [{"startSec": 1, "endSec": 2, "viseme": "aa", "weight": 1}]}), 0.), 0.);
}

#[test]
fn a_track_for_either_eye_keeps_a_shape_for_both() {
    let names = ["EyeLookUp".to_string()];
    let face = Face::new(&names, &Plain, false, &[]);
    for side in ["Left", "Right"] {
        let s = score(&json!({"version": 3, "look": [{"frame": 0, "at": "none"}], "tracks": {format!("EyeLookUp{side}"): [[0, 0.8]]}}));
        let mut w = [0.];
        face.play(&s, Now::default(), None, &mut w);
        let eyes = Default::default();
        face.look(&[], s.lids(&eyes, [glam::Vec3::Z; 2]), &mut w);
        assert_eq!(w, [0.4], "{side}");
    }
}

fn scene(score: Option<Value>, fps: u32) -> AppState {
    let camera = json!({"pos": [0, 1, 3], "target": [0, 1, 0], "focalLengthMm": 50});
    let mut actor = json!({"id": "a", "assetId": "BOX"});
    if let Some(score) = score {
        actor["score"] = score;
    }
    let scene = json!({"schemaVersion": 2, "id": "S", "name": "S", "fps": fps, "placements": {"a": actor}, "cuts": [{
        "id": "c", "order": 1, "name": "c", "durationFrames": 100, "deterministicSeed": 0,
        "start": {"camera": camera}, "end": {"camera": camera}}]});
    let asset = serde_json::from_value(json!({"id": "BOX", "name": "b", "sourceUri": "builtin:box"})).unwrap();
    let state = reconcile(&AppState::default(), Diff::ImportAsset { asset }).unwrap().0;
    reconcile(&state, Diff::LoadScene { scene: serde_json::from_value(scene).unwrap() }).unwrap().0
}

fn time(state: &AppState) -> f32 {
    state.active_scene().unwrap().placements["a"].score.as_ref().unwrap().time_sec
}

#[test]
fn a_cut_plays_the_score_in_seconds_at_any_frame_rate() {
    for (fps, frame) in [(30, 6), (60, 12), (24, 24)] {
        let state = scene(Some(json!({"data": legacy("a.glb"), "timeSec": 0.5})), fps);
        let at = |f: u32| time(&state_at(&state, "c", f).unwrap());
        assert!((at(frame) - 0.5 - frame as f32 / fps as f32).abs() < 1e-6);
        assert_eq!((at(0), at(frame), at(0)), (0.5, at(frame), 0.5), "seeking back");
    }
    // Whole frames of a cut are whole frames of the score, whatever a third of a second is as a number.
    assert!((0..5000).all(|f| frame_at(f as f32 / 30.) == f as f32));
}

#[test]
fn scenes_without_a_score_load_and_save_as_before() {
    let raw = include_str!("fixtures/docs/schemas/scene-manifest.example.json");
    let doc: SceneDoc = serde_json::from_str(raw).unwrap();
    let saved = serde_json::to_value(&doc).unwrap();
    assert!(!saved.to_string().contains("\"score\""));
    assert_eq!(serde_json::from_value::<SceneDoc>(saved.clone()).unwrap(), doc);
    // With one, only that field is new, and the document in it is the same.
    let mut with = doc.clone();
    let id = with.placements.keys().next().unwrap().clone();
    with.placements.get_mut(&id).unwrap().score = Some(Acting { data: talk(), ..Default::default() });
    let mut after = serde_json::to_value(&with).unwrap();
    let field = after["placements"][&id].as_object_mut().unwrap().remove("score").unwrap();
    assert_eq!((after, field), (saved, json!({"data": talk()})));
}

#[test]
fn a_score_is_checked_when_it_enters_the_scene() {
    let state = scene(None, 30);
    let set = |score: Value| {
        let score = serde_json::from_value(score).unwrap();
        reconcile(&state, Diff::SetScore { scene_id: "S".into(), placement_id: "a".into(), score })
    };
    let next = set(json!({"data": talk(), "seed": 3})).unwrap().0;
    assert_eq!(next.active_scene().unwrap().placements["a"].score.as_ref().unwrap().seed, 3);
    assert!(set(json!({"data": {"version": 9}})).unwrap_err().to_string().contains("score: version must be"));
    let nan = Some(Acting { time_sec: f32::NAN, data: talk(), ..Default::default() });
    assert!(reconcile(&state, Diff::SetScore { scene_id: "S".into(), placement_id: "a".into(), score: nan }).is_err());
    let placement: Placement = serde_json::from_value(json!({"id": "a", "assetId": "BOX", "score": {"data": {"gaze": 3}}})).unwrap();
    assert!(reconcile(&state, Diff::UpsertPlacement { scene_id: "S".into(), placement }).is_err());
    assert_eq!(set(Value::Null).unwrap().0, state);
    // A name of the model itself can be anything, so it is left to the renderer.
    set(json!({"data": {"tracks": {"joint-c": [[0, -0.3]]}}})).unwrap();
}

#[test]
fn a_crowd_blinks_at_different_times() {
    let s = score(&json!({"tracks": {"autoBlink": [[0, 1]], "saccade": [[0, 1]]}}));
    let (face, names) = face(false);
    let blink = names.iter().position(|n| n == "EyeBlinkLeft").unwrap();
    let closed = |seed: u32| {
        let shut = |f: &u32| {
            let now = Acting { data: json!({}), time_sec: *f as f32 / 30., seed, ..Default::default() }.now();
            let mut w = vec![0.; names.len()];
            face.play(&s, now, None, &mut w);
            w[blink] > 0.5
        };
        (0..117).find(shut).unwrap()
    };
    assert_eq!((closed(0), closed(7)), (closed(0), closed(7)));
    assert!(closed(0) != closed(7) && closed(7) != closed(8), "{} {} {}", closed(0), closed(7), closed(8));
    let phases = [1, 2, 50].map(|seed| Acting { data: json!({}), seed, ..Default::default() }.now().phase * 16777216.);
    assert_eq!(phases, [6850960., 13701921., 564529.], "the same shift as in Il Teatrino");
}

#[test]
fn holds_replace_the_grip_tracks_and_close_with_their_strength() {
    use ragatta_core::Phase;
    let read = |version: u32, more: Value, tracks: Value| {
        let mut g = json!({"path": "props/a.glb", "half": [0.1, 0.1, 0.1], "L": [0, 0, 0], "position": [0, 1, 0]});
        g.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        Score::parse(&json!({"version": version, "grip": g, "tracks": tracks}), &Plain)
    };
    let holds = json!({"holds": [{"hand": "L", "start": 30, "strength": 0.5}]});
    assert!(read(2, holds.clone(), json!({})).unwrap_err().contains("version 3"));
    let s = read(3, holds, json!({"closeL": [[0, 0.5]]})).unwrap();
    assert_eq!((s.grip_phase(0, 30.).reach, s.grip_phase(0, 30.).close, s.grip_phase(1, 30.)), (1., 0.25, Phase::default()));
    // Two holds that meet: the first lets go before the second comes.
    let s = read(3, json!({"holds": [{"hand": "L", "end": 20, "release": 5}, {"hand": "L", "start": 30, "approach": 5}]}), json!({})).unwrap();
    assert_eq!([25., 30.].map(|f| s.grip_phase(0, f).close), [0., 1.]);
    let s = read(2, json!({}), json!({"gripL": [[0, 0.6]]})).unwrap();
    assert_eq!(s.grip_phase(0, 0.), Phase::even(0.6, 0.6));
    let s = read(2, json!({}), json!({"gripL": [[0, 1]], "closeL": [[0, 0.2]]})).unwrap();
    assert_eq!(s.grip_phase(0, 0.), Phase::even(1., 0.2));
}

#[test]
fn a_prop_is_one_other_placement_with_one_holder() {
    let grip = json!({"version": 2, "grip": {"path": "a.glb", "half": [0.1, 0.1, 0.1], "L": [0, 0, 0], "position": [0, 1, 0]}});
    let load = |a: Value, b: Value| {
        let mut state = AppState::default();
        let asset = serde_json::from_value(json!({"id": "BOX", "name": "box", "sourceUri": "builtin:box", "boneMap": {"x": "X"}})).unwrap();
        state = reconcile(&state, Diff::ImportAsset { asset }).unwrap().0;
        let place = |id: &str, more: Value| {
            let mut v = json!({"id": id, "assetId": "BOX"});
            v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            v
        };
        let all = json!({"a": place("a", a), "b": place("b", b), "cup": place("cup", json!({}))});
        let scene = serde_json::from_value(json!({"schemaVersion": 2, "id": "S", "name": "S", "placements": all})).unwrap();
        reconcile(&state, Diff::LoadScene { scene }).map(|r| r.0).map_err(|e| e.to_string())
    };
    let hold = |prop: &str| json!({"score": {"data": grip, "prop": prop}});
    let state = load(hold("cup"), json!({})).unwrap();
    let scene = state.active_scene().unwrap();
    // Whoever holds it comes first, also against the alphabet.
    assert_eq!(ragatta_core::rig::order(scene.placements.values()).unwrap(), ["a", "b", "cup"]);
    assert_eq!(serde_json::to_value(&scene.placements["a"]).unwrap()["score"], hold("cup")["score"], "only what was written is saved");
    let bad = |a: Value, b: Value, reason: &str| {
        let found = load(a, b).unwrap_err();
        assert!(found.contains(reason), "{found}");
    };
    bad(hold("a"), json!({}), "its own placement");
    bad(hold("mug"), json!({}), "`mug` is not in the scene");
    bad(hold("cup"), hold("cup"), "held by both");
    bad(hold("cup"), json!({"sockets": [{"joint": "x", "placementId": "cup"}]}), "socketed to both");
    bad(hold("b"), hold("a"), "cycle");
    // An edit of the score alone is checked against the scene as well.
    let (state, _) = reconcile(&load(hold("cup"), json!({})).unwrap(), Diff::SetScore { scene_id: "S".into(), placement_id: "b".into(), score: None }).unwrap();
    for (id, prop, reason) in [("a", "a", "its own placement"), ("a", "mug", "not in the scene"), ("b", "cup", "held by both"), ("cup", "a", "cycle")] {
        let score = serde_json::from_value(hold(prop)["score"].clone()).unwrap();
        let found = reconcile(&state, Diff::SetScore { scene_id: "S".into(), placement_id: id.into(), score }).unwrap_err().to_string();
        assert!(found.contains(reason), "{found}");
    }
    // A copy has the score, but not the prop, which stays with the first one.
    let scene = state.active_scene().unwrap();
    let copy = scene.placement_copy(&scene.placements["a"], "a2".into());
    assert_eq!((copy.score.as_ref().unwrap().prop.as_ref(), &copy.score.as_ref().unwrap().data), (None, &grip));
    assert_eq!(scene.placements["a"].score.as_ref().unwrap().prop.as_deref(), Some("cup"));
    reconcile(&state, Diff::AddPlacement { scene_id: "S".into(), placement: copy }).unwrap();
    bad(json!({"score": {"data": {"tracks": {"happy": [[0, 1]]}}, "prop": "cup"}}), json!({}), "prop needs a grip");
}

#[test]
fn a_full_grip_leaves_nothing_of_an_older_gesture() {
    use glam::Quat;
    use ragatta_core::performance::Hands;
    let grip = json!({"path": "a.glb", "half": [0.02, 0.02, 0.2], "L": [0, 0, 0], "position": [0, 1, 0]});
    let base = |digit: usize, gesture: &str, closed: f32| {
        let s = score(&json!({"version": 2, "grip": grip, "tracks": {"gripL": [[0, closed]], gesture: [[0, 1]]}}));
        let hands = Hands::default();
        s.digits(&hands, 0., Quat::IDENTITY).finger([0, digit, 0], "joint", Quat::from_rotation_x(0.2), Quat::IDENTITY)
    };
    for (digit, gesture) in [(1, "victoryL"), (2, "victoryL"), (0, "pinchL")] {
        assert!(base(digit, gesture, 1.).angle_between(base(digit, "openL", 1.)) < 1e-3, "{gesture} still spreads digit {digit}");
        assert!(base(digit, gesture, 0.).angle_between(base(digit, "openL", 0.)) > 0.1, "{gesture} shows without a grip");
    }
}
