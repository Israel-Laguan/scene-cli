//! Object clips in cuts: which part of the clip a frame shows, and what a clip leaves alone.

mod common;
use common::{at, state_with};
use ragatta_core::*;
use serde_json::{Value, json};

fn beat(more: Value) -> Value {
    let mut beat = json!({"kind": "object_clip", "id": "k", "startFrame": 2, "endFrame": 8, "placementId": "pl_subject", "clipId": "swing"});
    beat.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    beat
}

fn swing() -> Value {
    let (s, c) = (std::f32::consts::FRAC_PI_4 / 2.0).sin_cos();
    json!({"durationSec": 0.25, "pos": {"keys": [{"atSec": 0, "value": [0, 1, 0]}, {"atSec": 0.25, "value": [6, 1, 0]}]},
        "rot": {"interpolation": "step", "keys": [{"atSec": 0, "value": [0, 0, 0, 1]}, {"atSec": 0.125, "value": [0, s, 0, c]}]}})
}

fn with(beats: Value, clip: Value) -> Result<AppState, ReconcileError> {
    let s = state_with(beats);
    let clip = serde_json::from_value(clip).unwrap();
    Ok(reconcile(&s, Diff::UpsertObjectClip { scene_id: s.active_scene_id.clone().unwrap(), clip_id: "swing".into(), clip })?.0)
}

fn place(s: &AppState, frame: u32) -> Transform3D {
    at(s, frame).active_scene().unwrap().placements["pl_subject"].transform.clone()
}

#[test]
fn a_clip_plays_from_its_own_second_and_only_in_its_frames() {
    let s = with(json!([beat(json!({}))]), swing()).unwrap();
    assert_eq!(s.active_scene().unwrap().fps, 24);
    let home = s.active_scene().unwrap().placements["pl_subject"].transform.clone();
    assert_eq!((place(&s, 1), place(&s, 9)), (home.clone(), home.clone()));
    // A metre a frame, and a turn at half of the clip.
    let x = |s: &AppState, f| place(s, f).pos[0];
    assert!((0..=6).all(|i| (x(&s, 2 + i) - i as f32).abs() < 1e-5));
    assert!(place(&s, 4).rot[1].abs() < 1e-6 && (place(&s, 5).rot[1] - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
    assert_eq!(place(&s, 5).scale, home.scale, "no track, no change");
    // Later in the clip, and it stops at the end.
    let later = with(json!([beat(json!({"startSec": 0.125}))]), swing()).unwrap();
    assert_eq!([2, 5, 6, 8].map(|f| x(&later, f).round()), [3.0, 6.0, 6.0, 6.0]);
    // Backwards and again. Only what comes after the start is faster.
    let mut round = swing();
    (round["speed"], round["repeat"]) = (json!(-2.0), json!(true));
    let round = with(json!([beat(json!({"startSec": 0.125}))]), round).unwrap();
    assert_eq!([2, 3, 4, 5].map(|f| x(&round, f).round()), [3.0, 1.0, 5.0, 3.0]);
    // Any order of frames, and the input stays.
    let before = s.clone();
    let forward: Vec<_> = (0..10).map(|f| at(&s, f)).collect();
    assert!((0..10).rev().all(|f| at(&s, f) == forward[f as usize]));
    assert_eq!(s, before);
}

#[test]
fn later_beats_win_and_a_camera_follows_the_clip() {
    let path = json!({"kind": "placement_path", "id": "p", "startFrame": 0, "endFrame": 9, "placementId": "pl_subject", "waypoints": [[0, 9, 0]], "speedMetersPerSec": 0});
    let follow = json!({"kind": "camera_follow", "id": "f", "startFrame": 0, "endFrame": 9, "placementId": "pl_subject", "offsetM": [0, 0, 4]});
    let first = with(json!([path, beat(json!({})), follow]), swing()).unwrap();
    assert_eq!(place(&first, 4).pos, [2.0, 1.0, 0.0]);
    assert_eq!(at(&first, 4).active_camera.pos, [2.0, 1.0, 4.0]);
    let last = with(json!([beat(json!({})), path]), swing()).unwrap();
    assert_eq!(place(&last, 4).pos, [0.0, 9.0, 0.0]);
    assert!(place(&last, 6).rot[1] > 0.7, "a path moves, and the clip still turns");
}

#[test]
fn a_missing_clip_is_dormant_and_undo_brings_it_back() {
    let s = with(json!([beat(json!({}))]), swing()).unwrap();
    let scene_id = s.active_scene_id.clone().unwrap();
    let mut history = History::default();
    let gone = history.apply(&s, Diff::RemoveObjectClip { scene_id: scene_id.clone(), clip_id: "swing".into() }).unwrap().0;
    assert_eq!(place(&gone, 5), place(&gone, 0));
    let back = history.apply(&gone, Diff::Undo).unwrap().0;
    assert_eq!(back, s);
    assert!(reconcile(&gone, Diff::RemoveObjectClip { scene_id, clip_id: "swing".into() }).is_err());
    // Saved and loaded again.
    let text = json!(s.active_scene().unwrap()).to_string();
    let again = reconcile(&s, Diff::LoadScene { scene: serde_json::from_str(&text).unwrap() }).unwrap().0;
    assert_eq!(again.active_scene(), s.active_scene());
}

#[test]
fn clips_that_cannot_play_are_refused() {
    let wrong = [
        json!({"durationSec": 1}),
        json!({"durationSec": 0, "pos": {"keys": [{"atSec": 0, "value": [0, 0, 0]}]}}),
        json!({"durationSec": 1, "pos": {"keys": []}}),
        json!({"durationSec": 1, "pos": {"keys": [{"atSec": 1, "value": [0, 0, 0]}, {"atSec": 0, "value": [0, 0, 0]}]}}),
        json!({"durationSec": 1, "pos": {"keys": [{"atSec": 1, "value": [0, 0, 0]}, {"atSec": 1, "value": [0, 0, 0]}]}}),
        json!({"durationSec": 1, "rot": {"keys": [{"atSec": 0, "value": [0, 0, 0, 0]}]}}),
    ];
    for clip in wrong {
        assert!(with(json!([]), clip.clone()).is_err(), "{clip}");
        // Also in a file.
        let mut scene = json!(state_with(json!([])).active_scene().unwrap());
        scene["objectClips"] = json!({"swing": clip});
        let scene = serde_json::from_value(scene).unwrap();
        assert!(reconcile(&state_with(json!([])), Diff::LoadScene { scene }).is_err());
    }
    let s = state_with(json!([]));
    for bad in [json!({"clipId": ""}), json!({"placementId": 3}), json!({"startSec": null})] {
        let beat: CutBeat = serde_json::from_value(beat(bad.clone())).unwrap();
        assert!(reconcile(&s, Diff::UpsertBeat { cut_id: common::CUT.into(), beat }).is_err(), "{bad}");
    }
}
