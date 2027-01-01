//! The moments that a picture with motion blur averages (spike for issue #49).

mod common;

use common::{CUT, at, state_with};
use ragatta_core::{AppState, CutDef, Diff, Placement, reconcile};
use serde_json::{Value, json};

fn blurred(beats: Value, edit: impl FnOnce(&mut CutDef)) -> AppState {
    let s = state_with(beats);
    let mut cut = s.active_scene().unwrap().cuts.iter().find(|c| c.id == CUT).unwrap().clone();
    cut.post_process = Some(serde_json::from_value(json!({"shutterDeg": 180, "shutterSamples": 4})).unwrap());
    edit(&mut cut);
    reconcile(&s, Diff::UpsertCut { cut }).unwrap().0
}

fn subject(s: &AppState) -> &Placement {
    &s.active_scene().unwrap().placements["pl_subject"]
}

fn xs(s: &AppState) -> Vec<f32> {
    s.moments.iter().map(|m| subject(m).transform.pos[0]).collect()
}

#[test]
fn moments_lie_around_the_frame_and_inside_the_cut() {
    // 24 metres in a second is one metre in a frame.
    let fps = state_with(json!([])).active_scene().unwrap().fps;
    let path = json!([{"kind": "placement_path", "id": "p", "startFrame": 0, "endFrame": 9, "placementId": "pl_subject",
        "waypoints": [[0, 0, 0], [100, 0, 0]], "speedMetersPerSec": fps}]);
    let s = blurred(path.clone(), |_| {});
    let near = |got: Vec<f32>, want: [f32; 4]| assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-4) && got.len() == 4, "{got:?} {want:?}");
    near(xs(&at(&s, 5)), [4.8125, 4.9375, 5.0625, 5.1875]);
    near(xs(&at(&s, 0)), [0.03125, 0.09375, 0.15625, 0.21875]);
    near(xs(&at(&s, 9)), [8.78125, 8.84375, 8.90625, 8.96875]);
    // The frame itself is the same as without blur, and then there are no moments.
    let (sharp, mut frame) = (at(&state_with(path), 5), at(&s, 5));
    assert!(sharp.moments.is_empty());
    assert_eq!(subject(&sharp), subject(&frame));
    assert_eq!(at(&s, 5), frame, "pure");
    assert!(frame.moments.iter().all(|m| m.moments.is_empty()));
    frame.moments.clear();
    assert_eq!(frame.active_camera, sharp.active_camera);
}

#[test]
fn no_picture_shows_both_sides_of_a_switch() {
    // Frame 5 is the first one of the end anchor, and of a path that starts elsewhere.
    let path = json!([{"kind": "placement_path", "id": "p", "startFrame": 5, "endFrame": 7, "placementId": "pl_subject",
        "waypoints": [[50, 0, 0], [60, 0, 0]], "speedMetersPerSec": 1}]);
    let s = blurred(path, |cut| {
        cut.start.placements.insert("pl_subject".into(), serde_json::from_value(json!({"visible": false})).unwrap());
        cut.end.placements.insert("pl_subject".into(), serde_json::from_value(json!({"visible": true})).unwrap());
    });
    for frame in 0..10 {
        let here = at(&s, frame);
        assert_eq!(subject(&here).visible, frame >= 5);
        assert!(here.moments.iter().all(|m| subject(m).visible == (frame >= 5)), "frame {frame}");
        assert!(xs(&here).iter().all(|x| (*x >= 50.) == (5..=7).contains(&frame)), "frame {frame}: {:?}", xs(&here));
    }
}

#[test]
fn a_step_of_an_object_clip_is_not_blurred() {
    let s = blurred(json!([{"kind": "object_clip", "id": "o", "startFrame": 0, "endFrame": 9, "placementId": "pl_subject", "clipId": "jump"}]), |_| {});
    let fps = s.active_scene().unwrap().fps as f32;
    let mut scene = s.active_scene().unwrap().clone();
    let track = |how: &str| json!({"interpolation": how, "keys": [{"atSec": 0, "value": [1, 1, 1]}, {"atSec": 5. / fps, "value": [10, 10, 10]}]});
    let clip = json!({"durationSec": 1, "pos": track("step"), "scale": track("linear")});
    scene.object_clips.insert("jump".into(), serde_json::from_value(clip).unwrap());
    let s = reconcile(&s, Diff::LoadScene { scene }).unwrap().0;
    assert_eq!(xs(&at(&s, 4)), [1.; 4]);
    assert_eq!(xs(&at(&s, 5)), [10.; 4]);
    let size: Vec<_> = at(&s, 4).moments.iter().map(|m| subject(m).transform.scale[0]).collect();
    assert!(size.windows(2).all(|w| w[0] < w[1]), "what moves evenly still does: {size:?}");
}

#[test]
fn a_moment_with_the_camera_in_its_target_does_not_stop_the_frame() {
    // One metre in a frame, and 3/16 of a frame before frame 5 it is in the target.
    let s = blurred(json!([]), |cut| {
        for (anchor, z) in [(&mut cut.start, 4.8125), (&mut cut.end, -11.1875)] {
            (anchor.camera.pos, anchor.camera.target) = ([0., 0., z], [0.; 3]);
        }
        cut.duration_frames = 17;
    });
    let here = at(&s, 5);
    let z: Vec<_> = here.moments.iter().map(|m| m.active_camera.pos[2]).collect();
    assert_eq!((z[0], z.len()), (here.active_camera.pos[2], 4));
    assert!(z[1] != z[0]);
}
