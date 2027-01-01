//! What a cut can set, changing and spreading its settings, the order of the film and its timeline.

mod common;
use common::{CUT, at, state_with};
use ragatta_core::film::{Search, check_label};
use ragatta_core::otio::{Media, escape, timeline};
use ragatta_core::*;
use serde_json::{Value, json};

fn scene(s: &AppState) -> &SceneDoc {
    s.active_scene().unwrap()
}

fn cut(s: &AppState) -> &CutDef {
    scene(s).cuts.iter().find(|c| c.id == CUT).unwrap()
}

fn change(s: &AppState, changes: Value) -> Result<AppState, ReconcileError> {
    let cut = edit::change(scene(s), cut(s), &changes)?;
    Ok(reconcile(s, Diff::UpsertCut { cut })?.0)
}

fn refused(s: &AppState, changes: Value) -> String {
    change(s, changes).unwrap_err().to_string()
}

fn subject(s: &AppState, frame: u32) -> Placement {
    at(s, frame).effective_placements().into_iter().find(|p| p.id == "pl_subject").unwrap()
}

/// Acting, materials and variation of one cut replace the placement's own there and nowhere else.
#[test]
fn a_cut_sets_a_score_materials_and_variation_for_itself() {
    let s = state_with(json!([]));
    let score = |v: f32| json!({"data": {"version": 1, "tracks": {"happy": [[0, v]]}}, "timeSec": 1.0});
    let own = serde_json::from_value(score(0.2)).unwrap();
    let id = scene(&s).id.clone();
    let s = reconcile(&s, Diff::SetScore { scene_id: id.clone(), placement_id: "pl_subject".into(), score: Some(own) }).unwrap().0;
    let slot = Diff::SetMaterialOverride { scene_id: id, placement_id: "pl_subject".into(), slot: "coat".into(), value: "#111111".into() };
    let s = reconcile(&s, slot).unwrap().0;
    let here = json!({"score": score(0.9), "materialOverrides": {"hat": "#00ff00"}, "poseVariation": {"seed": 1, "maxDeg": 5, "joints": ["head"]}});
    let s = change(&s, json!({"start": {"placements": {"pl_subject": here}}, "end": {"placements": {"pl_subject": {"score": null}}}})).unwrap();

    let first = subject(&s, 3);
    let acting = first.score.unwrap();
    assert_eq!(acting.data, score(0.9)["data"]);
    assert!((acting.time_sec - (1.0 + 3.0 / scene(&s).fps as f32)).abs() < 1e-6, "a score of a cut plays with it");
    assert_eq!(json!(first.material_overrides), json!({"coat": "#111111", "hat": "#00ff00"}));
    assert_eq!(first.pose_variation.unwrap().seed, 1);
    // From the middle on, the end counts, which says nothing.
    let late = subject(&s, 9);
    assert_eq!((late.score.unwrap().data, late.pose_variation), (score(0.2)["data"].clone(), None));
    assert_eq!(late.material_overrides.len(), 1);
    // The live view of the anchor shows the same.
    let live = reconcile(&s, Diff::SwitchCut { cut_id: CUT.into(), anchor: CutAnchorMode::Start, hard_cut: true }).unwrap().0;
    let live = live.effective_placements().into_iter().find(|p| p.id == "pl_subject").unwrap();
    assert_eq!((live.material_overrides.len(), live.score.unwrap().data), (2, score(0.9)["data"].clone()));
    assert!(state_at(&s, "CUT-01", 0).unwrap().active_scene().unwrap().placements["pl_subject"].pose_variation.is_none());

    // `null` in an override is no score at all, and survives a save.
    let mut quiet = cut(&s).clone();
    quiet.start.placements.get_mut("pl_subject").unwrap().score = Some(None);
    let quiet: CutDef = serde_json::from_value(json!(quiet)).unwrap();
    let s = reconcile(&s, Diff::UpsertCut { cut: quiet }).unwrap().0;
    assert_eq!(subject(&s, 0).score, None);
}

#[test]
fn what_a_cut_sets_is_checked_like_what_a_placement_has() {
    let s = state_with(json!([]));
    let place = |o: Value| json!({"start": {"placements": {"pl_subject": o}}});
    assert!(refused(&s, place(json!({"materialOverrides": {"hat": "#zzz"}}))).contains("invalid colour"));
    assert!(refused(&s, place(json!({"assemblyChoices": {"hat": "red"}}))).contains("no assembly"));
    assert!(refused(&s, place(json!({"poseVariation": {"seed": 1, "maxDeg": 500, "joints": ["head"]}}))).contains("maxDeg"));
    assert!(refused(&s, place(json!({"score": {"data": {"version": 9}}}))).contains("score"));
    // A prop of a score that only a cut has is checked too, with everyone else who holds something there.
    let grip = json!({"version": 2, "grip": {"path": "a.glb", "half": [0.1, 0.1, 0.1], "L": [0, 0, 0], "position": [0, 1, 0]}});
    let holds = |prop: &str| place(json!({"score": {"data": grip, "prop": prop}}));
    assert!(refused(&s, holds("nobody")).contains("score prop `nobody` is not in the scene"));
    assert!(refused(&s, holds("pl_subject")).contains("its own placement"));
    assert!(change(&s, holds("pl_observer")).is_ok());
}

/// Everything new is optional: scenes without it are written as before.
#[test]
fn scenes_without_the_new_fields_stay_as_they_are() {
    let s = state_with(json!([]));
    let text = json!(scene(&s)).to_string();
    for name in ["zoom", "notes", "labels", "takes", "objectClips"] {
        assert!(!text.contains(&format!("\"{name}\"")), "{name}");
    }
    let again: SceneDoc = serde_json::from_str(&text).unwrap();
    assert_eq!(json!(again).to_string(), text);
}

#[test]
fn a_change_touches_only_what_it_names_and_null_goes_back_to_the_scene() {
    let s = state_with(json!([]));
    let home = scene(&s).placements["pl_subject"].transform.clone();
    let changed = change(
        &s,
        json!({"name": "Hello", "labels": ["a"], "both": {"camera": {"rollDeg": 3.0}, "placements": {"pl_subject": {"transform": {"pos": [1, 2, 3]}, "visible": true}}},
            "end": {"camera": {"rollDeg": 5.0}, "lights": {"key": {"intensity": 2}}}}),
    )
    .unwrap();
    let new = cut(&changed);
    assert_eq!((new.name.as_str(), new.start.camera.roll_deg, new.end.camera.roll_deg), ("Hello", 3.0, 5.0));
    assert_eq!((new.start.camera.pos, new.end.lights["key"].intensity, new.start.lights.len()), (cut(&s).start.camera.pos, Some(2.0), 0));
    let moved = new.start.placements["pl_subject"].transform.clone().unwrap();
    assert_eq!((moved.pos, moved.rot, moved.scale), ([1.0, 2.0, 3.0], home.rot, home.scale), "what is not given stays");
    assert_eq!(subject(&changed, 0).transform.pos, [1.0, 2.0, 3.0]);

    let back =
        change(&changed, json!({"both": {"placements": {"pl_subject": {"transform": null, "visible": null}}}, "end": {"lights": {"key": null}}})).unwrap();
    assert_eq!(cut(&back).start.placements.get("pl_subject"), cut(&s).start.placements.get("pl_subject"), "no empty override is left");
    assert_eq!(subject(&back, 0).transform, home);
    assert!(cut(&back).end.lights.is_empty());

    for (changes, why) in [
        (json!({"id": "x"}), "keeps its id"),
        (json!({"order": 3}), "move_cut"),
        (json!({"colour": 1}), "no setting `colour`"),
        (json!({"start": {"actors": {}}}), "no `actors`"),
        (json!({"start": {"camera": {"fov": 3}}}), "no setting `fov`"),
        (json!({"start": {"camera": {"pos": null}}}), "cannot come from the scene"),
        (json!({"start": {"placements": {"nobody": {"visible": true}}}}), "unknown placement"),
        (json!({"start": {"placements": {"pl_subject": {"clip": "x"}}}}), "no setting `clip`"),
        (json!({"start": {"placements": {"pl_subject": {"transform": {"pos": [1, 2]}}}}}), "not be valid"),
        (json!({"start": {"lights": {"lamp": {"intensity": 1}}}}), "no light `lamp`"),
        (json!({"durationFrames": null}), "cannot be null"),
    ] {
        let found = refused(&s, changes.clone());
        assert!(found.contains(why), "{changes}: {found}");
    }
}

#[test]
fn names_find_a_placement_only_if_one_has_it() {
    let mut s = state_with(json!([]));
    let id = s.active_scene_id.clone().unwrap();
    let all = &mut s.scenes.get_mut(&id).unwrap().placements;
    all.get_mut("pl_subject").unwrap().name = "Ann".into();
    all.get_mut("pl_observer").unwrap().name = "pl_subject".into();
    assert_eq!(scene(&s).placement_named("Ann").unwrap().id, "pl_subject");
    assert_eq!(scene(&s).placement_named("pl_subject").unwrap().id, "pl_subject", "an id counts before a name");
    let changed = change(&s, json!({"start": {"placements": {"Ann": {"visible": false}}}})).unwrap();
    assert_eq!(cut(&changed).start.placements["pl_subject"].visible, Some(false), "stored by id");
    s.scenes.get_mut(&id).unwrap().placements.get_mut("pl_observer").unwrap().name = "Ann".into();
    assert!(scene(&s).placement_named("Ann").unwrap_err().to_string().contains("several placements"));
    assert!(refused(&s, json!({"start": {"placements": {"Ann": null}}})).contains("several placements"), "also to clear it");
    // Cuts are played by the id inside, so another key would be an edit without an effect.
    s.scenes.get_mut(&id).unwrap().placements.get_mut("pl_room").unwrap().id = "other".into();
    assert!(refused(&s, json!({"start": {"placements": {"pl_room": {"transform": {"pos": [1, 0, 0]}}}}})).contains("fix the manifest"));
    assert!(change(&s, json!({"start": {"placements": {"gone": null}}})).is_ok());
    assert!(matches!(scene(&s).placement_named("Bob"), Err(ReconcileError::UnknownPlacement(_))));
}

/// The two ways to say how wide a lens sees, and what stays even between two of them.
#[test]
fn a_field_of_view_becomes_a_focal_length_and_can_zoom_evenly() {
    let s = state_with(json!([]));
    let wide =
        |zoom: Value| json!({"zoom": zoom, "start": {"camera": {"verticalFovDeg": 60}}, "end": {"camera": {"verticalFovDeg": 20, "sensorHeightMm": 12}}});
    let fov = |s: &AppState, f: u32| at(s, f).active_camera.vertical_fov_rad().to_degrees();
    let angle = change(&s, wide(json!("angle"))).unwrap();
    for f in 0..10 {
        let want = 60.0 - 40.0 * f as f32 / 9.0;
        assert!((fov(&angle, f) - want).abs() < 1e-4, "{f}: {} and not {want}", fov(&angle, f));
    }
    let (first, last) = (at(&angle, 0).active_camera, at(&angle, 9).active_camera);
    assert_eq!((&first.focal_length_mm, &last.focal_length_mm), (&cut(&angle).start.camera.focal_length_mm, &cut(&angle).end.camera.focal_length_mm));
    assert_eq!(last.sensor_height_mm, 12.0);
    // Without it, a cut zooms as before.
    let focal = change(&s, wide(Value::Null)).unwrap();
    let same = change(&s, wide(json!("focal"))).unwrap();
    let mid = (first.focal_length_mm + (last.focal_length_mm - first.focal_length_mm) * 4.0 / 9.0) as f64;
    assert!((at(&focal, 4).active_camera.focal_length_mm as f64 - mid).abs() < 1e-4);
    assert_eq!(at(&focal, 4).active_camera, at(&same, 4).active_camera);
    assert!((fov(&focal, 4) - fov(&angle, 4)).abs() > 1.0);
    // At the longest lens, rounding must not lead out of what a camera can have.
    let glass = |s: f32| json!({"camera": {"focalLengthMm": 2000, "sensorHeightMm": s}});
    let long = change(&s, json!({"zoom": "angle", "durationFrames": 3, "start": glass(100.0), "end": glass(24.0)})).unwrap();
    assert_eq!(at(&long, 1).active_camera.focal_length_mm, 2000.0);
    assert!(refused(&s, json!({"both": {"camera": {"verticalFovDeg": 180}}})).contains("below 180"));
    assert!(refused(&s, json!({"both": {"camera": {"verticalFovDeg": 30, "focalLengthMm": 50}}})).contains("not both"));
}

#[test]
fn settings_go_to_other_cuts_and_values_of_the_scene_clear_theirs() {
    let s = state_with(json!([]));
    let s = change(
        &s,
        json!({"zoom": "angle", "both": {"camera": {"rollDeg": 7}, "placements": {"pl_subject": {"visible": false}, "pl_observer": {"visible": null}}}}),
    )
    .unwrap();
    let (from, to) = (cut(&s), scene(&s).cuts.iter().find(|c| c.id == "CUT-01").unwrap());
    let mut other = to.clone();
    other.start.placements.insert("pl_observer".into(), PlacementOverride { visible: Some(false), ..Default::default() });
    let settings = json!({"cut": ["zoom"], "camera": ["rollDeg"], "placements": {"pl_subject": ["visible"], "pl_observer": ["visible"]}});
    let (cuts, rows) = edit::spread(scene(&s), from, &settings, &[&other]).unwrap();
    let [new] = &cuts[..] else { panic!("{cuts:?}") };
    assert_eq!((new.zoom, new.start.camera.roll_deg, new.start.camera.pos), (Some(Zoom::Angle), 7.0, other.start.camera.pos));
    assert_eq!(new.end.placements["pl_subject"].visible, Some(false));
    assert!(!new.start.placements.contains_key("pl_observer"), "it follows the scene, as in the first cut");
    let cleared = rows.iter().find(|r| r.placement_id.as_deref() == Some("pl_observer")).unwrap();
    assert_eq!(
        (cleared.from_the_scene, &cleared.old, &cleared.new, cleared.anchor),
        (true, &json!(false), &json!(scene(&s).placements["pl_observer"].visible), Some("start"))
    );
    assert_eq!(edit::spread(scene(&s), from, &settings, &[new]).unwrap(), (vec![], vec![]), "nothing is left to change");
    // The finish of a cut comes from the scene, if it has none.
    let mut finished = scene(&s).clone();
    finished.post_process = Some(serde_json::from_value(json!({"preset": "cinematic"})).unwrap());
    let mut own = to.clone();
    own.post_process = Some(serde_json::from_value(json!({"preset": "portrait"})).unwrap());
    let (cuts, rows) = edit::spread(&finished, from, &json!({"cut": ["postProcess"]}), &[&own]).unwrap();
    assert_eq!((&cuts[0].post_process, rows[0].from_the_scene), (&None, true));
    assert_eq!((&rows[0].old, &rows[0].new), (&json!({"preset": "portrait"}), &json!({"preset": "cinematic"})));
    for wrong in [
        json!({}),
        json!({"cut": ["name"]}),
        json!({"cut": []}),
        json!({"camera": ["fov"]}),
        json!({"placements": {"nobody": ["visible"]}}),
        json!({"x": ["y"]}),
    ] {
        assert!(edit::spread(scene(&s), from, &wrong, &[to]).is_err(), "{wrong}");
    }
}

#[test]
fn a_list_of_changes_has_the_slots_of_the_scene_too() {
    let s = state_with(json!([]));
    let slot = Diff::SetMaterialOverride { scene_id: scene(&s).id.clone(), placement_id: "pl_subject".into(), slot: "coat".into(), value: "#000000".into() };
    let s = change(&reconcile(&s, slot).unwrap().0, json!({"start": {"placements": {"pl_subject": {"materialOverrides": {"hat": "#ffffff"}}}}})).unwrap();
    let other = scene(&s).cut_named("CUT-01").unwrap();
    let (cuts, rows) = edit::spread(scene(&s), cut(&s), &json!({"placements": {"pl_subject": ["materialOverrides"]}}), &[other]).unwrap();
    assert_eq!((&rows[0].old, &rows[0].new), (&json!({"coat": "#000000"}), &json!({"coat": "#000000", "hat": "#ffffff"})));
    assert_eq!(cuts[0].start.placements["pl_subject"].material_overrides.as_ref().unwrap().len(), 1, "only what the first cut sets is written");
}

#[test]
fn copied_paths_get_ids_that_differ_from_each_other() {
    let path = |id: &str| json!({"kind": "placement_path", "id": id, "startFrame": 0, "endFrame": 9, "placementId": "pl_subject", "waypoints": [[0, 0, 0]], "speedMetersPerSec": 1});
    let s = state_with(json!([path("p"), path("p_2")]));
    let (cuts, _) = edit::copy_in_cuts(scene(&s), "pl_subject", "2", [0.0; 3]);
    assert!(reconcile(&s, Diff::UpsertCut { cut: cuts.into_iter().find(|c| c.id == CUT).unwrap() }).is_ok());
}

#[test]
fn a_copy_of_an_actor_gets_what_every_cut_says_about_it() {
    let path = json!({"kind": "placement_path", "id": "p", "startFrame": 0, "endFrame": 9, "placementId": "pl_subject", "waypoints": [[0, 0, 0], [9, 0, 0]], "speedMetersPerSec": 1});
    let clip = json!({"kind": "object_clip", "id": "k", "startFrame": 0, "endFrame": 9, "placementId": "pl_subject", "clipId": "turn"});
    let mut s = state_with(json!([path, clip]));
    let id = s.active_scene_id.clone().unwrap();
    let doc = s.scenes.get_mut(&id).unwrap();
    // In a group that is turned by a quarter and twice as large.
    let group = json!({"id": "g", "transform": {"pos": [5, 0, 0], "rot": [0, std::f32::consts::FRAC_PI_2, 0], "scale": [2, 2, 2]}});
    doc.groups.insert("g".into(), serde_json::from_value(group).unwrap());
    doc.placements.get_mut("pl_subject").unwrap().group = Some("g".into());
    let s =
        change(&s, json!({"start": {"placements": {"pl_subject": {"transform": {"pos": [1, 0, 0]}, "materialOverrides": {"hat": "#00ff00"}, "sockets": []}}}}))
            .unwrap();
    let doc = scene(&s);
    let copy = doc.placement_copy_at(&doc.placements["pl_subject"], "b".into(), [0.0, 0.0, 3.0]);
    let (cuts, left) = edit::copy_in_cuts(doc, "pl_subject", "b", [0.0, 0.0, 3.0]);
    assert_eq!(left, [json!({"cutId": CUT, "beatId": "k"})]);
    let copied = &cuts[0].start.placements["b"];
    assert!(copied.sockets.is_none() && cut(&s).start.placements["pl_subject"].sockets.is_some(), "a prop has one holder");
    let mut diffs = vec![Diff::AddPlacement { scene_id: id, placement: copy }];
    diffs.extend(cuts.into_iter().map(|cut| Diff::UpsertCut { cut }));
    let s = reconcile(&s, Diff::Batch { diffs }).unwrap().0;
    for frame in [0, 5, 9] {
        let all = at(&s, frame).effective_placements();
        let [a, b] = ["pl_subject", "b"].map(|id| all.iter().find(|p| p.id == id).unwrap());
        let apart: [f32; 3] = std::array::from_fn(|i| b.transform.pos[i] - a.transform.pos[i]);
        assert!(apart.iter().zip([0.0, 0.0, 3.0]).all(|(x, y)| (x - y).abs() < 1e-5), "frame {frame}: {apart:?}");
        assert_eq!(a.material_overrides, b.material_overrides);
    }
}

#[test]
fn moving_a_cut_changes_only_the_numbers_that_have_to() {
    let mut s = state_with(json!([])).active_scene().unwrap().clone();
    let source = s.cuts[0].clone();
    let film = |numbers: &[(&str, u32)]| numbers.iter().map(|(id, order)| CutDef { id: (*id).into(), order: *order, ..source.clone() }).collect::<Vec<_>>();
    // The place in the file does not count.
    s.cuts = film(&[("c", 30), ("a", 10), ("b", 20)]);
    let ids = |s: &SceneDoc| s.film().iter().map(|c| c.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&s), ["a", "b", "c"]);
    let wanted = |w: [&str; 3]| w.map(String::from);
    assert_eq!(s.arrange(&wanted(["a", "c", "b"])), [("c".into(), 20), ("b".into(), 30)]);
    assert!(s.arrange(&wanted(["a", "b", "c"])).is_empty());
    s.cuts = film(&[("a", 1), ("b", 1), ("c", 5)]);
    assert_eq!(ids(&s), ["a", "b", "c"], "equal numbers keep the order of the file");
    assert_eq!(s.arrange(&wanted(["b", "a", "c"])), [("a".into(), 2), ("c".into(), 3)]);
}

#[test]
fn a_search_looks_at_words_and_whole_labels() {
    let source = state_with(json!([])).active_scene().unwrap().cuts[0].clone();
    let cut = CutDef { id: "wide".into(), name: "The Door".into(), notes: "[ ] slower @3".into(), labels: vec!["day-1".into()], ..source };
    let finds = |label: Option<&str>, text: Option<&str>| Search { label: label.map(Into::into), text: text.map(Into::into) }.finds(&cut);
    assert!(finds(None, None) && finds(None, Some("dOOr")) && finds(None, Some("SLOW")) && finds(Some("day-1"), Some("wide")) && finds(None, Some("day")));
    assert!(!finds(Some("day"), None) && !finds(None, Some("night")) && !finds(Some("day-1"), Some("night")));
    assert!(check_label("day-1.b_C").is_ok() && ["", "a b", "é", "a/b"].iter().all(|l| check_label(l).is_err()));
}

#[test]
fn a_timeline_has_every_cut_in_the_order_of_the_film() {
    let mut s = state_with(json!([])).active_scene().unwrap().clone();
    let source = s.cuts[0].clone();
    let one = |id: &str, order, frames, notes: &str| CutDef {
        id: id.into(),
        name: id.to_uppercase(),
        order,
        duration_frames: frames,
        notes: notes.into(),
        ..source.clone()
    };
    s.fps = 24;
    s.cuts = vec![one("b", 2, 12, ""), one("a", 1, 5, "[ ] hand @4\n[x] eyes @0\n[ ] too late @5\n[ ] no frame")];
    let media = Media { folder: "../sequence-a/".into(), prefix: "a#1%20-".into(), suffix: "-pbr.png".into(), width: 64, height: 36 };
    let out = timeline(&s, &[("a".to_string(), media)].into());
    let clips = &out["tracks"]["children"][0]["children"];
    assert_eq!((&clips[0]["name"], &clips[1]["name"], clips.as_array().unwrap().len()), (&json!("A"), &json!("B"), 2));
    assert_eq!(clips[0]["source_range"]["duration"], json!({"OTIO_SCHEMA": "RationalTime.1", "rate": 24.0, "value": 5.0}));
    let shot = &clips[0]["media_references"]["DEFAULT_MEDIA"];
    assert_eq!((&shot["target_url_base"], &shot["name_prefix"], &shot["frame_zero_padding"]), (&json!("../sequence-a/"), &json!("a%231%2520-"), &json!(5)));
    let marks: Vec<_> = clips[0]["markers"].as_array().unwrap().iter().map(|m| (m["name"].clone(), m["color"].clone())).collect();
    assert_eq!(marks, [(json!("hand"), json!("RED")), (json!("eyes"), json!("GREEN"))]);
    assert_eq!(clips[1]["media_references"]["DEFAULT_MEDIA"]["OTIO_SCHEMA"], "MissingReference.1");
    assert_eq!(escape("my s/a#1%é"), "my%20s/a%231%25%C3%A9");
}

/// A face of one cut replaces the placement's own there, or removes it, and plays from its own time.
#[test]
fn a_cut_has_its_own_face_or_none() {
    let s = state_with(json!([]));
    let mut with = scene(&s).clone();
    for id in ["talk", "sing"] {
        let clip = json!({"id": id, "durationSec": 0, "sampleTimesSec": [0], "boneTracks": {}, "faceTracks": {"JawOpen": [1]}});
        with.canonical_clips.insert(id.into(), serde_json::from_value(clip).unwrap());
    }
    let id = with.id.clone();
    let s = reconcile(&s, Diff::LoadScene { scene: with }).unwrap().0;
    let face = |id: &str, t: f32| json!({"clip": format!("canonical:clip/{id}"), "timeSec": t});
    let set = |clip: Value| Diff::SetFaceClip { scene_id: id.clone(), placement_id: "pl_subject".into(), face_clip: serde_json::from_value(clip).unwrap() };
    let s = reconcile(&s, set(face("talk", 0.0))).unwrap().0;
    let fps = scene(&s).fps as f32;
    let here = json!({"start": {"placements": {"pl_subject": {"faceClip": face("sing", 2.0)}}}});
    let s = change(&s, here).unwrap();
    let (first, late) = (subject(&s, 3).face_clip.unwrap(), subject(&s, 9).face_clip.unwrap());
    assert_eq!((first.clip.as_str(), late.clip.as_str()), ("canonical:clip/sing", "canonical:clip/talk"));
    assert!((first.time_sec - (2.0 + 3.0 / fps)).abs() < 1e-5 && (late.time_sec - 9.0 / fps).abs() < 1e-5, "{first:?} {late:?}");
    let other = state_at(&s, "CUT-01", 0).unwrap().active_scene().unwrap().placements["pl_subject"].face_clip.clone().unwrap();
    assert_eq!(other.clip, "canonical:clip/talk");

    // `null` in an override is no face at all, and survives a save.
    let mut still = cut(&s).clone();
    still.start.placements.get_mut("pl_subject").unwrap().face_clip = Some(None);
    let still: CutDef = serde_json::from_value(json!(still)).unwrap();
    let s = reconcile(&s, Diff::UpsertCut { cut: still }).unwrap().0;
    assert_eq!(subject(&s, 0).face_clip, None);
    // What no clip can play is refused, on the placement and in a cut.
    for wrong in [face("gone", 0.0), json!({"clip": "talk"})] {
        assert!(refused(&s, json!({"end": {"placements": {"pl_subject": {"faceClip": wrong}}}})).contains("faceTracks"));
        assert!(reconcile(&s, set(wrong)).unwrap_err().to_string().contains("faceTracks"));
    }
}
