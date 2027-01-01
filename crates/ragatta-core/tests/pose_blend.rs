//! `pose` beats: a fade from a shared clip to a shared pose inside a cut (spike for issue #3).
use glam::Quat;
use ragatta_core::*;
use serde_json::{Value, json};
use std::f32::consts::FRAC_1_SQRT_2;

mod common;
use common::*;

/// `pl_subject` plays a clip that turns the left thigh by 90 degrees about X in each second. `stand` turns the left arm by 90
/// degrees about Z and is half a hip lower.
fn state(beat: Value) -> AppState {
    let mut s = state_with(json!([]));
    let scene = s.scenes.values_mut().next().unwrap();
    let turn = |deg: f32| Quat::from_rotation_x(deg.to_radians()).to_array();
    let walk = json!({"id":"walk","durationSec":2.0,"sampleTimesSec":[0.0,1.0,2.0],"boneTracks":{"thigh.L":[turn(0.0),turn(90.0),turn(180.0)]}});
    let stand = json!({"id":"stand","rotations":{"upper_arm.L":[0,0,FRAC_1_SQRT_2,FRAC_1_SQRT_2]},"rootTranslationHipUnits":[0,-0.5,0]});
    scene.canonical_clips.insert("walk".into(), serde_json::from_value(walk).unwrap());
    scene.canonical_poses.insert("stand".into(), serde_json::from_value(stand).unwrap());
    let p = scene.placements.get_mut("pl_subject").unwrap();
    (p.pose_or_anim, p.anim_time_sec) = (Some("canonical:clip/walk".into()), None);
    let cut = scene.cuts.iter_mut().find(|c| c.id == CUT).unwrap();
    cut.beats = serde_json::from_value(json!([beat])).unwrap();
    s
}

fn stop(more: Value) -> Value {
    let mut beat = json!({"kind":"pose","id":"stop","startFrame":2,"endFrame":9,"placementId":"pl_subject","poseOrAnim":"canonical:pose/stand","fadeFrames":4});
    beat.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    beat
}

fn subject(s: &AppState) -> &Placement {
    &s.active_scene().unwrap().placements["pl_subject"]
}

/// Degrees between a joint of the shown shared pose and a turn about `axis`.
fn off(s: &AppState, bone: CanonicalBone, axis: glam::Vec3, deg: f32) -> f32 {
    let id = parse_canonical_pose_id(subject(s).pose_or_anim.as_deref().unwrap()).unwrap();
    let q = Quat::from_array(s.active_scene().unwrap().canonical_poses[id].rotations[&bone]);
    q.angle_between(Quat::from_axis_angle(axis, deg.to_radians())).to_degrees()
}

#[test]
fn joints_at_the_start_the_middle_and_the_end_of_a_fade() {
    let s = state(stop(json!({})));
    let fps = s.active_scene().unwrap().fps as f32;
    let walk = |f: f32| 90.0 * f / fps;
    for frame in [0, 1, 2] {
        let now = at(&s, frame);
        assert_eq!(subject(&now).pose_or_anim.as_deref(), Some("canonical:clip/walk"), "frame {frame} is the walk alone");
        assert_eq!(subject(&now).anim_time_sec, Some(frame as f32 / fps));
    }
    // Half of each side. The walk has gone on to the time of this frame.
    let middle = at(&s, 4);
    assert!(off(&middle, CanonicalBone::LeftThigh, glam::Vec3::X, walk(4.0) / 2.0) < 0.1);
    assert!(off(&middle, CanonicalBone::LeftUpperArm, glam::Vec3::Z, 45.0) < 0.1);
    let id = parse_canonical_pose_id(subject(&middle).pose_or_anim.as_deref().unwrap()).unwrap();
    assert!((middle.active_scene().unwrap().canonical_poses[id].root_translation_hip_units[1] + 0.25).abs() < 1e-5);
    // A quarter of the way, a smooth fade is at 0.15625.
    assert!(off(&at(&s, 3), CanonicalBone::LeftUpperArm, glam::Vec3::Z, 90.0 * 0.15625) < 0.1);
    for frame in [6, 9] {
        let now = at(&s, frame);
        assert_eq!(subject(&now).pose_or_anim.as_deref(), Some("canonical:pose/stand"), "frame {frame} is the new pose alone");
        assert_eq!(now.active_scene().unwrap().canonical_poses.len(), 1, "nothing is left of the fade");
    }
}

#[test]
fn without_a_fade_any_pose_switches_at_once_and_a_clip_starts_at_its_second() {
    let s = state(stop(json!({"fadeFrames":0,"poseOrAnim":"canonical:clip/walk","startSec":1.5,"endFrame":5})));
    let fps = s.active_scene().unwrap().fps as f32;
    assert_eq!(subject(&at(&s, 2)).anim_time_sec, Some(1.5));
    assert_eq!(subject(&at(&s, 5)).anim_time_sec, Some(1.5 + 3.0 / fps));
    assert_eq!(subject(&at(&s, 6)).anim_time_sec, Some(6.0 / fps), "after the beat the cut is as without it");
}

#[test]
fn what_cannot_fade_is_refused_and_named() {
    let error = |s: &AppState| state_at(s, CUT, 3).unwrap_err().to_string();
    assert!(error(&state(stop(json!({"poseOrAnim":"seated"})))).contains("`seated`"));
    assert!(error(&state(stop(json!({"poseOrAnim":"canonical:pose/none"})))).contains("no shared pose `none`"));
    let mut keyed = state(stop(json!({})));
    let scene = keyed.scenes.values_mut().next().unwrap();
    let pose = json!({"id":"nod","label":"nod","sourceClip":"canonical:clip/walk","keys":[{"atSec":0.1,"joints":{"head":[20,0,0]}}]});
    let asset = scene.placements["pl_subject"].asset_id.clone();
    scene.pose_overrides.entry(asset).or_default().insert("nod".into(), serde_json::from_value(pose).unwrap());
    scene.placements.get_mut("pl_subject").unwrap().pose_or_anim = Some("nod".into());
    assert!(error(&keyed).contains("`nod` has keys"));

    let beat: CutBeat = serde_json::from_value(stop(json!({"fadeFrames":8}))).unwrap();
    assert!(beat.validate().unwrap_err().contains("ends before its fade"));
    let missing = state(stop(json!({"placementId":"nobody"})));
    assert!(state_at(&missing, CUT, 3).is_ok(), "a beat can outlive its placement");
}

#[test]
fn a_take_notices_when_the_pose_of_a_beat_changes() {
    let mut s = state(stop(json!({})));
    let before = take::freeze(&s, CUT).unwrap().print;
    s.scenes.values_mut().next().unwrap().canonical_poses.get_mut("stand").unwrap().root_translation_hip_units = [0.0; 3];
    assert_ne!(before, take::freeze(&s, CUT).unwrap().print);
}

#[test]
fn contacts_of_a_beat_hold_from_its_first_frame_to_its_last() {
    let s = state(stop(json!({"endFrame":7,"contacts":[{"limb":"leftFoot","target":[0,0,1]}]})));
    // The fade starts before the middle of the cut, and its first frame is still the walk.
    assert_eq!([1, 2, 4, 7, 8].map(|f| subject(&at(&s, f)).contacts.len()), [0, 1, 1, 1, 0]);
    assert_eq!(subject(&at(&s, 2)).pose_or_anim.as_deref(), Some("canonical:clip/walk"));

    let wrong = state(stop(json!({"contacts":[{"limb":"leftFoot","target":"nobody:head"}]})));
    let scene = wrong.active_scene().unwrap().clone();
    let error = reconcile(&wrong, Diff::LoadScene { scene }).unwrap_err().to_string();
    assert!(error.contains("frame 2") && error.contains("`nobody`"), "{error}");
}

#[test]
fn an_old_clip_plays_on_when_its_beat_or_its_anchor_ends_during_the_fade() {
    let s = state(stop(json!({"fadeFrames":6})));
    let arm = |s: &AppState, frame| {
        let now = at(s, frame);
        let id = parse_canonical_pose_id(subject(&now).pose_or_anim.as_deref().unwrap()).unwrap().to_owned();
        now.active_scene().unwrap().canonical_poses[&id].clone()
    };
    // The end anchor has a pose that cannot fade. The cut goes to it at frame 5, in the middle of the fade.
    let mut turns = s.clone();
    let scene = turns.scenes.values_mut().next().unwrap();
    let cut = scene.cuts.iter_mut().find(|c| c.id == CUT).unwrap();
    cut.end.placements.entry("pl_subject".into()).or_default().pose_or_anim = Some("seated".into());
    assert_eq!([3, 5, 7].map(|f| arm(&turns, f)), [3, 5, 7].map(|f| arm(&s, f)));

    // The walk is itself a beat, which ends right before the fade or in it.
    for end in [1, 4] {
        let mut beats = s.clone();
        let scene = beats.scenes.values_mut().next().unwrap();
        scene.placements.get_mut("pl_subject").unwrap().pose_or_anim = Some("seated".into());
        let walk = json!({"kind":"pose","id":"walk","startFrame":0,"endFrame":end,"placementId":"pl_subject","poseOrAnim":"canonical:clip/walk"});
        scene.cuts.iter_mut().find(|c| c.id == CUT).unwrap().beats.insert(0, serde_json::from_value(walk).unwrap());
        assert_eq!([3, 5, 7].map(|f| arm(&beats, f)), [3, 5, 7].map(|f| arm(&s, f)), "the walk ends at {end}");
    }
}

#[test]
fn contacts_of_beats_that_overlap_cannot_wait_for_each_other() {
    let mut s = state(stop(json!({})));
    let scene = s.scenes.values_mut().next().unwrap();
    let asset = scene.placements["pl_subject"].asset_id.clone();
    s.library.get_mut(&asset).unwrap().legacy_map.insert("hook".into(), serde_json::from_value(json!("hook")).unwrap());
    let other = Placement { id: "other".into(), ..scene.placements["pl_subject"].clone() };
    scene.placements.insert("other".into(), other);
    let add = |s: &AppState, id: &str, start: u32, who: &str, target: &str| {
        let more = json!({"id":id,"startFrame":start,"endFrame":start + 4,"placementId":who,"contacts":[{"limb":"leftHand","target":target}]});
        reconcile(s, Diff::UpsertBeat { cut_id: CUT.into(), beat: serde_json::from_value(stop(more)).unwrap() }).map(|r| r.0)
    };
    let one = add(&s, "a", 0, "pl_subject", "other:hook").unwrap();
    assert!(add(&one, "b", 3, "other", "pl_subject:hook").unwrap_err().to_string().contains("cycle"));
    assert!(add(&one, "b", 5, "other", "pl_subject:hook").is_ok(), "one after the other is fine");
    assert!(add(&s, "a", 0, "pl_subject", "nobody:hook").is_err());
}
