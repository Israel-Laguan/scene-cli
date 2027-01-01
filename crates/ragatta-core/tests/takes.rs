//! Takes: when a picture counts as the same, and what going back to one brings.

mod common;
use common::{CUT, state_with};
use ragatta_core::take::{bare, differences, freeze, thaw};
use ragatta_core::*;
use serde_json::{Value, json};

fn base() -> AppState {
    state_with(json!([]))
}

/// The scene as its JSON, changed.
fn edit(s: &AppState, f: impl FnOnce(&mut SceneDoc)) -> AppState {
    let mut scene = s.active_scene().unwrap().clone();
    f(&mut scene);
    reconcile(s, Diff::LoadScene { scene }).unwrap().0
}

fn change(s: &AppState, changes: Value) -> AppState {
    let scene = s.active_scene().unwrap();
    let cut = ragatta_core::edit::change(scene, scene.cut_named(CUT).unwrap(), &changes).unwrap();
    reconcile(s, Diff::UpsertCut { cut }).unwrap().0
}

fn print(s: &AppState) -> String {
    freeze(s, CUT).unwrap().print
}

fn load(s: &AppState, take: &Take) -> (AppState, Vec<String>) {
    let loaded = thaw(s, CUT, take).unwrap();
    (reconcile(s, Diff::UpsertCut { cut: loaded.cut }).unwrap().0, loaded.problems)
}

#[test]
fn a_print_changes_with_the_picture_and_with_nothing_else() {
    let s = base();
    let first = print(&s);
    let same = [
        change(&s, json!({"name": "x", "notes": "[ ] y @1", "labels": ["z"]})),
        edit(&s, |d| d.cuts.iter_mut().find(|c| c.id == CUT).unwrap().order = 99),
        edit(&s, |d| d.placements.get_mut("pl_subject").unwrap().name = "Ann".into()),
        // The cut can say itself what the scene says.
        change(&s, json!({"both": {"placements": {"pl_subject": {"transform": {}}}, "lights": {"key": {"intensity": 1.0}}}})),
        change(&s, json!({"zoom": "focal"})),
    ];
    for (i, other) in same.iter().enumerate() {
        assert_eq!(print(other), first, "{i}");
    }
    // The same name of a face, with another clip behind it.
    let talking = |jaw: f32| {
        edit(&s, |d| {
            let clip = json!({"id": "talk", "durationSec": 0, "sampleTimesSec": [0], "boneTracks": {}, "faceTracks": {"JawOpen": [jaw]}});
            d.canonical_clips.insert("talk".into(), serde_json::from_value(clip).unwrap());
            let face = json!({"clip": "canonical:clip/talk"});
            d.placements.get_mut("pl_subject").unwrap().face_clip = serde_json::from_value(face).unwrap();
        })
    };
    let other = [
        change(&s, json!({"durationFrames": 11})),
        change(&s, json!({"zoom": "angle"})),
        change(&s, json!({"end": {"camera": {"rollDeg": 1}}})),
        change(&s, json!({"end": {"placements": {"pl_subject": {"visible": false}}}})),
        change(&s, json!({"beats": [{"kind": "camera_shake", "id": "s", "startFrame": 0, "endFrame": 9, "amplitudeM": 0.1, "frequencyHz": 2}]})),
        edit(&s, |d| d.placements.get_mut("pl_subject").unwrap().transform.pos[0] = 1.0),
        edit(&s, |d| d.lights.get_mut("key").unwrap().pos[0] = 1.0),
        edit(&s, |d| d.fps = 30),
        talking(0.0),
        talking(0.5),
        change(&talking(0.0), json!({"start": {"placements": {"pl_subject": {"faceClip": {"clip": "canonical:clip/talk", "timeSec": 1}}}}})),
    ];
    let mut seen = std::collections::BTreeSet::from([first]);
    for (i, other) in other.iter().enumerate() {
        assert!(seen.insert(print(other)), "{i}");
    }
}

/// Work on an actor of another cut does not make a take look old. One that someone looks at counts, also if it is hidden.
#[test]
fn who_is_not_in_shot_counts_only_if_something_refers_to_it() {
    let hide = json!({"both": {"placements": {"pl_observer": {"visible": false}}}});
    let move_it = |s: &AppState| edit(s, |d| d.placements.get_mut("pl_observer").unwrap().transform.pos[0] += 1.0);
    let s = change(&base(), hide);
    assert_eq!(print(&s), print(&move_it(&s)));
    let follow = json!({"kind": "camera_follow", "id": "f", "startFrame": 0, "endFrame": 9, "placementId": "pl_observer", "offsetM": [0, 0, 4]});
    let s = change(&s, json!({"beats": [follow]}));
    assert_ne!(print(&s), print(&move_it(&s)));
}

#[test]
fn a_take_brings_back_what_the_scene_said_then() {
    let s = change(&base(), json!({"start": {"camera": {"rollDeg": 4}, "placements": {"pl_subject": {"transform": {"pos": [1, 0, 0]}}}}}));
    let take = freeze(&s, CUT).unwrap();
    let later = change(&s, json!({"name": "new", "notes": "n", "start": {"camera": {"rollDeg": 0}, "placements": {"pl_subject": null}}}));
    let later = edit(&later, |d| {
        let p = d.placements.get_mut("pl_subject").unwrap();
        p.transform.pos = [0.0, 0.0, 7.0];
        p.visible = false;
        p.material_overrides.insert("hat".into(), "#ffffff".into());
        d.lights.get_mut("key").unwrap().intensity = 9.0;
    });
    let (back, problems) = load(&later, &take);
    // A material that the scene has now cannot be taken off by a cut.
    assert_eq!(problems, ["placement `pl_subject` has another material hat since the take"]);
    let cut = back.active_scene().unwrap().cut_named(CUT).unwrap();
    assert_eq!((cut.name.as_str(), cut.notes.as_str(), cut.start.camera.roll_deg), ("new", "n", 4.0));
    let clean = edit(&back, |d| _ = d.placements.get_mut("pl_subject").unwrap().material_overrides.remove("hat"));
    assert_eq!(print(&clean), take.print);
    for frame in [0, 4, 9] {
        let shown = |s: &AppState| {
            let s = state_at(s, CUT, frame).unwrap();
            (s.active_camera.clone(), s.effective_placements(), s.active_scene().unwrap().lights.clone())
        };
        assert_eq!(shown(&clean), shown(&s), "frame {frame}");
    }
    // The other cuts keep what the scene says now.
    let x = |s: &AppState| state_at(s, "CUT-01", 0).unwrap().active_scene().unwrap().placements["pl_subject"].clone();
    assert_eq!(x(&clean).transform.pos, [0.0, 0.0, 7.0]);
    assert_eq!(thaw(&clean, CUT, &take).unwrap().problems, Vec::<String>::new());
}

#[test]
fn a_take_says_what_it_cannot_bring_back() {
    let s = change(&base(), json!({"both": {"placements": {"pl_observer": {"visible": false}}}}));
    let take = freeze(&s, CUT).unwrap();
    let problems = |s: &AppState| thaw(s, CUT, &take).unwrap().problems;
    assert!(problems(&s).is_empty());
    let new = edit(&s, |d| {
        let copy = d.placement_copy(&d.placements["pl_subject"], "extra".into());
        d.placements.insert("extra".into(), copy);
    });
    assert_eq!(problems(&new), ["placement `extra` is new since the take"]);
    let gone = edit(&s, |d| _ = d.placements.remove("pl_subject"));
    assert_eq!(problems(&gone), ["placement `pl_subject` is no longer in the scene"]);
    let lit = edit(&s, |d| d.lights.get_mut("key").unwrap().pos = [1.0, 1.0, 1.0]);
    assert_eq!(problems(&lit), ["light `key` has another kind, place, target or shadow since the take"]);
    let faster = edit(&s, |d| d.fps = 60);
    assert_eq!(problems(&faster), ["the scene has 60 frames a second, and 24 in the take"]);
    // Someone who was not in shot is hidden by the cut when the scene shows them in all cuts now.
    let mut seen = s.active_scene().unwrap().cut_named(CUT).unwrap().clone();
    seen.start.placements.remove("pl_observer");
    seen.end.placements.remove("pl_observer");
    let seen = reconcile(&s, Diff::UpsertCut { cut: seen }).unwrap().0;
    let (back, problems) = load(&seen, &take);
    assert!(problems.is_empty() && print(&back) == take.print);
}

/// The scene hid someone from all cuts, and shows them now. The take was without them, at both ends.
#[test]
fn who_the_scene_shows_since_the_take_stays_out_of_it() {
    // The cut of the fixture hides them itself.
    let s = change(&base(), json!({"both": {"placements": {"pl_observer": null}}}));
    let s = edit(&s, |d| d.placements.get_mut("pl_observer").unwrap().visible = false);
    let take = freeze(&s, CUT).unwrap();
    assert!(!take.placements.contains_key("pl_observer"));
    let (back, problems) = load(&edit(&s, |d| d.placements.get_mut("pl_observer").unwrap().visible = true), &take);
    assert_eq!((problems, print(&back)), (vec![], take.print));
    for frame in [0, 9] {
        assert!(!state_at(&back, CUT, frame).unwrap().active_scene().unwrap().placements["pl_observer"].visible, "{frame}");
    }
}

#[test]
fn an_object_clip_or_action_that_changed_is_named() {
    let clip = |x: f32| -> ObjectClip { serde_json::from_value(json!({"durationSec": 1, "pos": {"keys": [{"atSec": 0, "value": [x, 0, 0]}]}})).unwrap() };
    let s = edit(&base(), |d| _ = d.object_clips.insert("c".into(), clip(0.0)));
    let beat = json!({"kind": "object_clip", "id": "k", "startFrame": 0, "endFrame": 9, "placementId": "pl_subject", "clipId": "c"});
    let s = change(&s, json!({"beats": [beat]}));
    let take = freeze(&s, CUT).unwrap();
    let changed = edit(&s, |d| _ = d.object_clips.insert("c".into(), clip(1.0)));
    let [problem] = &thaw(&changed, CUT, &take).unwrap().problems[..] else { panic!() };
    assert!(problem.starts_with("poses, clips, actions"), "{problem}");
    let unused = edit(&s, |d| _ = d.object_clips.insert("other".into(), clip(1.0)));
    assert_eq!(print(&unused), take.print);
}

#[test]
fn numbers_count_up_and_photos_of_the_same_picture_share_a_take() {
    let s = base();
    let (a, b) = (freeze(&s, CUT).unwrap(), freeze(&change(&s, json!({"both": {"camera": {"rollDeg": 1}}})), CUT).unwrap());
    let photo =
        |path: &str| Photo { path: path.into(), sha256: "0".into(), frame: 0, pass: RenderPassMode::PbrLit, width: 1, height: 1, files: Default::default() };
    let mut takes = CutTakes::default();
    assert_eq!((takes.keep(a.clone(), 0), takes.keep(b.clone(), 0), takes.keep(a.clone(), 0)), (1, 2, 1));
    takes.add_photo(1, photo("x.png"));
    takes.add_photo(1, photo("y.png"));
    assert_eq!((takes.takes[&1].photos.len(), takes.takes[&2].photos.len(), takes.current, takes.with(&b.print)), (2, 0, Some(1), Some(2)));
    // Undo took back the first take, but its number was given out.
    assert_eq!(CutTakes::default().keep(a.clone(), 2), 3);
    // Saved with the scene, by number.
    let saved = reconcile(&s, Diff::SetCutTakes { cut_id: CUT.into(), takes: takes.clone() }).unwrap().0;
    let text = serde_json::to_string(saved.active_scene().unwrap()).unwrap();
    let again: SceneDoc = serde_json::from_str(&text).unwrap();
    assert_eq!((&again.takes[CUT], &again), (&takes, saved.active_scene().unwrap()));
    // They stay when the cut is replaced, and go with it.
    let replaced = change(&saved, json!({"both": {"camera": {"rollDeg": 1}}}));
    assert_eq!(replaced.active_scene().unwrap().takes[CUT], takes);
    let gone = reconcile(&replaced, Diff::RemoveCut { cut_id: CUT.into() }).unwrap().0;
    assert!(gone.active_scene().unwrap().takes.is_empty());
    assert!(reconcile(&gone, Diff::SetCutTakes { cut_id: CUT.into(), takes }).is_err());
}

#[test]
fn a_comparison_names_each_setting_once() {
    let s = change(&base(), json!({"both": {"placements": {"pl_observer": {"visible": false}}}}));
    let a = freeze(&s, CUT).unwrap();
    let other =
        change(&s, json!({"durationFrames": 20, "both": {"camera": {"rollDeg": 1}}, "end": {"placements": {"pl_subject": {"transform": {"pos": [1, 0, 0]}}}}}));
    let b = freeze(&edit(&other, |d| _ = d.placements.get_mut("pl_observer").unwrap().material_overrides.insert("hat".into(), "#ffffff".into())), CUT).unwrap();
    let rows = differences(&a, &b);
    let short: Vec<_> = rows.iter().map(|r| (r["placementId"].as_str(), r["anchor"].as_str(), r["setting"].as_str().unwrap())).collect();
    assert_eq!(short, [(None, None, "durationFrames"), (None, Some("both"), "rollDeg"), (Some("pl_subject"), Some("end"), "transform")], "{rows:#?}");
    assert_eq!((&rows[1]["a"], &rows[1]["b"]), (&json!(0.0), &json!(1.0)));
    assert!(differences(&a, &a).is_empty());
}

#[test]
fn starting_from_the_scene_keeps_the_camera_and_who_is_in_shot() {
    let s = change(
        &base(),
        json!({"postProcess": {"preset": "portrait"}, "both": {"camera": {"rollDeg": 1}, "placements": {"pl_subject": {"transform": {"pos": [1, 0, 0]}}, "pl_observer": {"visible": false, "transform": {}}}}}),
    );
    assert!(s.active_scene().unwrap().cut_named(CUT).unwrap().post_process.is_some());
    let cut = bare(s.active_scene().unwrap().cut_named(CUT).unwrap());
    assert_eq!((cut.start.camera.roll_deg, cut.post_process), (1.0, None));
    let hidden = PlacementOverride { visible: Some(false), ..Default::default() };
    assert_eq!((cut.start.placements.get("pl_observer"), cut.end.placements.get("pl_subject").and_then(|o| o.transform.as_ref())), (Some(&hidden), None));
}

/// Two actors that can hold, look and choose clothes, and a mug.
fn holding() -> AppState {
    let provenance = json!({"author": "A", "sourceUrl": "u", "version": "1", "license": "CC0-1.0"});
    let hat = |id: &str| json!({(id): {"kind": "node", "node": "n", "provenance": provenance}});
    let mut variants = hat("red");
    variants.as_object_mut().unwrap().extend(hat("blue").as_object().unwrap().clone());
    let rig = json!({"id": "RIG", "name": "r", "sourceUri": "r.glb", "boneMap": {"hand.R": "H", "head": "D", "neck": "N"},
        "poses": {"sit": {"id": "sit", "label": "sit", "rootOffset": [0, 0, 0]}}, "assembly": {"skeleton": "s", "slots": {"hat": {"variants": variants}}}});
    let mut s = AppState::default();
    for asset in [rig, json!({"id": "BOX", "name": "b", "sourceUri": "builtin:box"})] {
        s = reconcile(&s, Diff::ImportAsset { asset: serde_json::from_value(asset).unwrap() }).unwrap().0;
    }
    let anchor = json!({"camera": {"pos": [0, 1, 4], "target": [0, 1, 0], "focalLengthMm": 50}});
    let holds = json!([{"joint": "hand.R", "placementId": "mug"}]);
    let scene = json!({"schemaVersion": 2, "id": "s", "name": "s", "placements": {
            "a": {"id": "a", "assetId": "RIG", "poseOrAnim": "sit", "sockets": holds, "lookAt": {"target": "b:head"}, "assemblyChoices": {"hat": "red"}},
            "b": {"id": "b", "assetId": "RIG", "name": "Ben"}, "mug": {"id": "mug", "assetId": "BOX"}},
        "cuts": [{"id": CUT, "order": 1, "name": "c", "durationFrames": 9, "deterministicSeed": 0, "start": anchor, "end": anchor}]});
    reconcile(&s, Diff::LoadScene { scene: serde_json::from_value(scene).unwrap() }).unwrap().0
}

#[test]
fn a_hidden_holder_and_a_pose_of_the_library_change_the_print() {
    let s = edit(&holding(), |d| d.placements.get_mut("a").unwrap().visible = false);
    let moved = edit(&s, |d| d.placements.get_mut("a").unwrap().transform.pos[0] = 1.0);
    assert_ne!(print(&moved), print(&s), "the mug that shows goes along");
    let empty = |s: &AppState| edit(s, |d| d.placements.get_mut("a").unwrap().sockets.clear());
    assert_eq!(print(&empty(&moved)), print(&empty(&s)), "without the mug nobody sees it");

    let s = holding();
    let mut asset = s.library["RIG"].clone();
    asset.poses.get_mut("sit").unwrap().root_offset = [0.0, -0.4, 0.0];
    let lower = reconcile(&s, Diff::ImportAsset { asset }).unwrap().0;
    assert_ne!(print(&lower), print(&s));
}

#[test]
fn a_name_counts_when_a_score_looks_for_it() {
    let rename = |s: &AppState| edit(s, |d| d.placements.get_mut("b").unwrap().name = "Bob".into());
    let s = holding();
    assert_eq!(print(&rename(&s)), print(&s));
    let score: Acting = serde_json::from_value(json!({"data": {"version": 3, "look": [{"frame": 0, "at": {"eyes": "Ben"}}]}})).unwrap();
    let s = edit(&s, |d| d.placements.get_mut("a").unwrap().score = Some(score));
    let take = freeze(&s, CUT).unwrap();
    let renamed = rename(&s);
    assert_ne!(print(&renamed), take.print);
    assert_eq!(thaw(&renamed, CUT, &take).unwrap().problems, ["placement `b` has another name since the take"]);
}

/// What a take needs can be gone. The rest of it still comes back.
#[test]
fn a_take_comes_back_without_what_is_gone_or_taken() {
    let s = change(&holding(), json!({"both": {"camera": {"rollDeg": 4}}}));
    let take = freeze(&s, CUT).unwrap();
    let plain = change(&s, json!({"both": {"camera": {"rollDeg": 0}}}));
    let own = |s: &AppState| s.active_scene().unwrap().cuts[0].start.clone();

    let gone = edit(&plain, |d| {
        let a = d.placements.get_mut("a").unwrap();
        a.sockets.clear();
        a.look_at = None;
        d.placements.remove("mug");
    });
    let (back, problems) = load(&gone, &take);
    assert_eq!(own(&back).camera.roll_deg, 4.0);
    assert!(own(&back).placements["a"].look_at.is_some(), "Ben is still there to look at");
    assert!(problems.iter().any(|p| p.starts_with("placement `a` cannot get all of its sockets back")), "{problems:?}");

    // The mug is in the hand of someone else in every cut now, and the hat is not made any more.
    let mut asset = plain.library["RIG"].clone();
    asset.assembly.as_mut().unwrap().slots.get_mut("hat").unwrap().variants.remove("red");
    let taken = edit(&plain, |d| {
        let a = d.placements.get_mut("a").unwrap();
        a.assembly_choices.clear();
        let sockets = std::mem::take(&mut a.sockets);
        d.placements.get_mut("b").unwrap().sockets = sockets;
        d.placements.get_mut("b").unwrap().transform.pos[0] = 1.0;
    });
    let taken = reconcile(&taken, Diff::ImportAsset { asset }).unwrap().0;
    let (back, problems) = load(&taken, &take);
    // The take knows that Ben had nothing, so the mug goes back to the first hand.
    assert_eq!((own(&back).placements["b"].sockets.as_deref(), own(&back).placements["a"].sockets.as_ref().map(Vec::len)), (Some(&[][..]), Some(1)));
    assert!(own(&back).placements["a"].assembly_choices.is_none() && problems.iter().any(|p| p.contains("assembly slots")), "{problems:?}");

    // A new actor holds it, and the take knows nothing of them.
    let new = edit(&plain, |d| {
        let mut c = d.placements["b"].clone();
        c.id = "c".into();
        c.sockets = std::mem::take(&mut d.placements.get_mut("a").unwrap().sockets);
        d.placements.get_mut("a").unwrap().look_at = None;
        d.placements.insert("c".into(), c);
    });
    let (back, problems) = load(&new, &take);
    assert_eq!(own(&back).camera.roll_deg, 4.0);
    assert!(problems.iter().any(|p| p.starts_with("placement `a` cannot get all of its sockets back")), "{problems:?}");
    let a = &own(&back).placements["a"];
    assert!(a.sockets.is_none() && a.look_at.as_ref().is_some_and(Option::is_some), "what still goes comes back on its own: {a:?}");
    assert!(!problems.iter().any(|p| p.contains("lookAt")), "{problems:?}");
}

/// A finish of the scene belongs to the picture of a take, and a cut keeps the one it had.
#[test]
fn a_take_brings_its_finish_back() {
    let scene: SceneDoc = serde_json::from_str(include_str!("../../../docs/schemas/storyboard.example.json")).unwrap();
    let state = reconcile(&AppState::default(), Diff::LoadScene { scene }).unwrap().0;
    let id = state.active_scene_id.clone().unwrap();
    let with = |s: &AppState, preset: Option<&str>| {
        let post_process = preset.map(|p| PostProcess { preset: Some(p.into()), ..PostProcess::default() });
        reconcile(s, Diff::SetPostProcess { scene_id: id.clone(), post_process }).unwrap().0
    };
    let plain = freeze(&state, "wide").unwrap();
    let soft = with(&state, Some("portrait"));
    let portrait = freeze(&soft, "wide").unwrap();
    assert_ne!(plain.print, portrait.print);
    // The same finish in other words is the same picture.
    let post_process = serde_json::from_value(json!({"preset": "portrait", "bloom": 0.08})).unwrap();
    let same = reconcile(&state, Diff::SetPostProcess { scene_id: id.clone(), post_process }).unwrap().0;
    assert_eq!(freeze(&same, "wide").unwrap().print, portrait.print);
    for (now, take, wanted) in [(&state, &portrait, "portrait"), (&soft, &plain, "none"), (&with(&state, Some("action")), &portrait, "portrait")] {
        let loaded = thaw(now, "wide", take).unwrap();
        let finish = PostProcess { preset: Some(wanted.into()), ..PostProcess::default() }.finish().unwrap();
        assert_eq!((loaded.cut.post_process.unwrap_or_default().finish().unwrap(), loaded.problems), (finish, vec![]));
    }
    // Every evaluated frame has the finish of its cut.
    let mut cut = soft.active_scene().unwrap().cuts[0].clone();
    cut.post_process = Some(PostProcess { bloom: Some(0.5), ..PostProcess::default() });
    let own = reconcile(&soft, Diff::UpsertCut { cut: cut.clone() }).unwrap().0;
    assert_eq!(state_at(&own, &cut.id, 0).unwrap().post_process(), cut.post_process.as_ref());
    cut.post_process = Some(PostProcess { bloom: Some(5.), ..PostProcess::default() });
    assert!(reconcile(&soft, Diff::UpsertCut { cut }).is_err());
}

#[test]
fn a_take_brings_back_its_face_if_the_clip_is_still_there() {
    let clip = json!({"id": "talk", "durationSec": 0, "sampleTimesSec": [0], "boneTracks": {}, "faceTracks": {"JawOpen": [1]}});
    let s = edit(&base(), |d| {
        d.canonical_clips.insert("talk".into(), serde_json::from_value(clip).unwrap());
        d.placements.get_mut("pl_subject").unwrap().face_clip = serde_json::from_value(json!({"clip": "canonical:clip/talk"})).unwrap();
    });
    let take = freeze(&s, CUT).unwrap();
    let quiet = edit(&s, |d| d.placements.get_mut("pl_subject").unwrap().face_clip = None);
    let (back, problems) = load(&quiet, &take);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(print(&back), take.print);
    let gone = edit(&quiet, |d| d.canonical_clips.clear());
    let problems = load(&gone, &take).1;
    assert!(problems.iter().any(|p| p.contains("faceClip")), "{problems:?}");
}
