//! Contacts that hold for a part of a cut (issue #47).
use ragatta_core::*;
use serde_json::{Value, json};

mod common;
use common::*;

/// The cut of 10 frames where `who` has these contacts in both anchors.
fn with(s: &AppState, who: &str, contacts: Value) -> Result<AppState, String> {
    let mut cut = s.active_scene().unwrap().cuts.iter().find(|c| c.id == CUT).unwrap().clone();
    for anchor in [&mut cut.start, &mut cut.end] {
        anchor.placements.entry(who.into()).or_default().contacts = Some(serde_json::from_value(contacts.clone()).unwrap());
    }
    reconcile(s, Diff::UpsertCut { cut }).map(|r| r.0).map_err(|e| e.to_string())
}

fn hand(more: Value) -> Value {
    let mut contact = json!({"limb":"leftHand","target":[0,1,0]});
    contact.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    json!([contact])
}

fn weights(s: &AppState) -> [Option<f32>; 10] {
    std::array::from_fn(|f| at(s, f as u32).active_scene().unwrap().placements["pl_subject"].contacts.first().map(|c| c.weight))
}

#[test]
fn a_contact_holds_from_its_first_frame_to_its_last() {
    let s = state_with(json!([]));
    let held =
        |more| weights(&with(&s, "pl_subject", hand(more)).unwrap()).map(|w| w.map_or('.', |w| if w == 1.0 { 'x' } else { '?' })).iter().collect::<String>();
    assert_eq!(held(json!({})), "xxxxxxxxxx");
    assert_eq!(held(json!({"startFrame":2,"endFrame":7})), "..xxxxxx..");
    assert_eq!(held(json!({"startFrame":4,"endFrame":4})), "....x.....");
    assert_eq!(held(json!({"startFrame":6})), "......xxxx");
    assert_eq!(held(json!({"endFrame":3})), "xxxx......");

    // What the renderer gets has no range any more, so it is the same contact as one that holds for the whole cut.
    let ranged = with(&s, "pl_subject", hand(json!({"startFrame":2,"endFrame":7}))).unwrap();
    let whole = with(&s, "pl_subject", hand(json!({}))).unwrap();
    assert_eq!(at(&ranged, 2).effective_placements(), at(&whole, 2).effective_placements());
}

#[test]
fn a_fade_is_inside_the_range_and_only_at_the_edges_that_are_given() {
    let s = state_with(json!([]));
    let of = |more| weights(&with(&s, "pl_subject", hand(more)).unwrap()).map(|w| w.map(|w| (w * 1000.0).round() as i32));
    // A third and two thirds of the way, smoothed, and the same way back.
    let both = of(json!({"startFrame":1,"endFrame":8,"fadeFrames":2}));
    assert_eq!(both, [None, Some(259), Some(741), Some(1000), Some(1000), Some(1000), Some(1000), Some(741), Some(259), None]);
    let late = of(json!({"endFrame":8,"fadeFrames":1,"weight":0.5}));
    assert_eq!((late[0], late[7], late[8], late[9]), (Some(500), Some(500), Some(250), None));
}

#[test]
fn a_wrong_range_is_refused() {
    let s = state_with(json!([]));
    let error = |more| with(&s, "pl_subject", hand(more)).unwrap_err();
    assert!(error(json!({"startFrame":5,"endFrame":4})).contains("startFrame 5 is after endFrame 4"));
    assert!(error(json!({"startFrame":2,"endFrame":5,"fadeFrames":2})).contains("too few"));
    assert!(error(json!({"fadeFrames":2})).contains("needs a startFrame"));
    assert!(error(json!({"startFrame":2,"fadeFrames":2,"floorY":0})).contains("cannot fade"));
    // Also in a frame of the cut that does not show it, and in a beat.
    assert!(error(json!({"startFrame":2,"endFrame":3,"target":"nobody:head"})).contains("`nobody`"));
    // The beat is after the end of the cut, so no frame shows it.
    let beat = json!({"kind":"pose","id":"b","startFrame":20,"endFrame":30,"placementId":"pl_subject","poseOrAnim":"seated","contacts":hand(json!({"startFrame":5,"endFrame":4}))});
    let beat = Diff::UpsertBeat { cut_id: CUT.into(), beat: serde_json::from_value(beat).unwrap() };
    assert!(reconcile(&s, beat).unwrap_err().to_string().contains("startFrame 5"));
}

#[test]
fn a_contact_of_the_scene_counts_its_frames_in_the_cut_that_shows() {
    let mut s = state_with(json!([]));
    let scene = s.scenes.values_mut().next().unwrap();
    scene.placements.get_mut("pl_subject").unwrap().contacts = serde_json::from_value(hand(json!({"startFrame":9}))).unwrap();
    let scene = scene.clone();
    let s = reconcile(&s, Diff::LoadScene { scene }).unwrap().0;
    let count = |s: &AppState| s.effective_placements().into_iter().find(|p| p.id == "pl_subject").unwrap().contacts.len();
    assert_eq!([8, 9].map(|f| count(&at(&s, f))), [0, 1]);
    let show = |anchor| reconcile(&s, Diff::SwitchCut { cut_id: CUT.into(), anchor, hard_cut: true }).unwrap().0;
    assert_eq!([CutAnchorMode::Start, CutAnchorMode::End].map(|a| count(&show(a))), [0, 1]);
    let none = AppState { active_cut_id: None, ..s.clone() };
    assert_eq!(count(&none), 0, "there are no frames without a cut");
}

#[test]
fn contacts_can_wait_for_each_other_only_at_different_times() {
    let mut s = state_with(json!([]));
    let scene = s.scenes.values_mut().next().unwrap();
    let asset = scene.placements["pl_subject"].asset_id.clone();
    let other = Placement { id: "other".into(), ..scene.placements["pl_subject"].clone() };
    scene.placements.insert("other".into(), other);
    s.library.get_mut(&asset).unwrap().legacy_map.insert("hook".into(), serde_json::from_value(json!("hook")).unwrap());
    let one = with(&s, "pl_subject", hand(json!({"target":"other:hook","endFrame":4}))).unwrap();
    let back = |start: u32| with(&one, "other", hand(json!({"target":"pl_subject:hook","startFrame":start})));
    let turns = back(5).unwrap();
    assert!((0..10).all(|f| state_at(&turns, CUT, f).is_ok()));
    let error = back(4).unwrap_err();
    assert!(error.contains("cycle") && error.contains("frame 4"), "{error}");

    // A beat can hide the contacts that would go in a circle, so taking it away is checked too.
    let free = json!({"kind":"pose","id":"free","startFrame":0,"endFrame":9,"placementId":"pl_subject","poseOrAnim":"seated","contacts":[]});
    let hidden = reconcile(&one, Diff::UpsertBeat { cut_id: CUT.into(), beat: serde_json::from_value(free).unwrap() }).unwrap().0;
    let hidden = with(&hidden, "other", hand(json!({"target":"pl_subject:hook","startFrame":4}))).unwrap();
    // A selected anchor does not show beats, so there they do not help.
    let error = with(&hidden, "other", hand(json!({"target":"pl_subject:hook","startFrame":0}))).unwrap_err();
    assert!(error.contains("cycle") && error.contains("start)"), "{error}");
    assert!(reconcile(&hidden, Diff::RemoveBeat { cut_id: CUT.into(), beat_id: "free".into() }).is_err());
}

/// Where an elbow or knee points (issue #48).
#[test]
fn a_contact_needs_something_to_do_and_one_way_to_point() {
    let s = state_with(json!([]));
    let arm = |more: Value| {
        let mut contact = json!({"limb":"leftHand"});
        contact.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        with(&s, "pl_subject", json!([contact]))
    };
    for fine in [json!({"pole":[0,0,1]}), json!({"poleAt":[1,1,0],"startFrame":2,"endFrame":8,"fadeFrames":2}), json!({"poleAt":[1,1,0],"target":[0,1,0]})] {
        arm(fine).unwrap();
    }
    let error = |more| arm(more).unwrap_err();
    assert!(error(json!({})).contains("needs a target, a pole or a poleAt"));
    assert!(error(json!({"pole":[0,0,1],"poleAt":[1,1,0]})).contains("either pole or poleAt"));
    assert!(error(json!({"poleAt":[1,1e39,0]})).contains("finite"));
    assert!(error(json!({"poleAt":[1,1,0],"floorY":0})).contains("needs a target"));
}
