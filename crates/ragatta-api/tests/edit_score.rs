//! Changing the acting of one actor with the renderer behind it: a prop is taken where the frame shows it, every edit is one undo step,
//! and inspecting changes nothing (IT-SCORE-002 and 008, IT-CONTACT-002 and 004, IT-EDITOR-002 and 003).

use ragatta_api::service::*;
use ragatta_runtime::CaptureEngine;
use serde_json::{Value, json};

const AVATAR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb");

fn req<T: serde::de::DeserializeOwned>(v: Value) -> T {
    serde_json::from_value(v).unwrap_or_else(|e| panic!("{e}"))
}

struct Stage {
    svc: Service,
    _dir: tempfile::TempDir,
}

impl Stage {
    /// Ann stands turned with her arms down, and a bar and another actor stand somewhere. None without a renderer.
    fn new() -> Option<Self> {
        let dir = tempfile::tempdir().unwrap();
        let engine = CaptureEngine::spawn(30);
        let svc = Service::new(engine, dir.path().join("out"), dir.path().join("blobs")).unwrap();
        svc.import_asset(req(json!({"path": AVATAR, "id": "WOMAN", "kind": "Character"}))).unwrap();
        svc.dispatch(ragatta_core::Diff::ImportAsset { asset: req(json!({"id": "BAR", "name": "bar", "sourceUri": "builtin:box", "pivot": [0, 0.5, 0]})) })
            .unwrap();
        let camera = json!({"pos": [0, 1.6, 3], "target": [0, 1.2, 0], "focalLengthMm": 50});
        // Without this, the arms point to the sides.
        let down = |x: f32| json!([x, 0.95, 0.1]);
        let hanging = json!([{"limb": "leftHand", "target": down(0.25)}, {"limb": "rightHand", "target": down(-0.25)}]);
        let at = |x: f32| json!({"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]});
        let scene = json!({"schemaVersion": 2, "id": "s", "name": "s", "fps": 24, "renderWidth": 160, "renderHeight": 90,
            "placements": {
                "ann": {"id": "ann", "name": "Ann", "assetId": "WOMAN", "transform": at(0.0), "contacts": hanging},
                "bob": {"id": "bob", "name": "Bob", "assetId": "WOMAN", "transform": at(2.0)},
                "bar": {"id": "bar", "name": "bar", "assetId": "BAR", "transform": {"pos": [0, 1, 1], "rot": [0, 0, 0], "scale": [0.03, 0.03, 0.4]}}
            },
            "cuts": [{"id": "c", "order": 1, "name": "Main", "durationFrames": 97, "deterministicSeed": 0, "start": {"camera": camera}, "end": {"camera": camera}}]});
        svc.load_scene(req(json!({"scene": scene}))).unwrap();
        let first = svc.frame_report(req(json!({"cut_id": "c", "width": 32, "height": 32})));
        if let Err(e) = &first
            && e.body.to_string().contains("engine unavailable")
        {
            eprintln!("SKIP: no render engine: {}", e.body);
            return None;
        }
        first.unwrap();
        Some(Self { svc, _dir: dir })
    }
    fn edit(&self, more: Value) -> ApiResult {
        let mut r = json!({"placement_id": "Ann"});
        r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.svc.edit_score(req(r))
    }
    fn look(&self, frame: f32) -> Value {
        self.svc.inspect_score(req(json!({"placement_id": "ann", "cut_id": "c", "frame": frame}))).unwrap()
    }
    /// Where the bar is at a frame of the cut.
    fn bar(&self, frame: f32) -> [f64; 3] {
        serde_json::from_value(self.look(frame)["grip"]["prop"]["position"].clone()).unwrap()
    }
    fn misses(&self, frame: f32) -> Vec<f64> {
        self.look(frame)["grip"]["contacts"].as_array().unwrap().iter().map(|c| c["residualM"].as_f64().or(c["residual_m"].as_f64()).unwrap()).collect()
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.svc.shutdown();
    }
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt()
}

#[test]
fn a_prop_is_picked_up_handed_over_and_put_down_by_commands() {
    let Some(s) = Stage::new() else { return };
    let before = s.svc.bus.state();
    // All of it is one undo step. The frames are those of the cut, 24 a second.
    let edits = json!([
        {"op": "add_prop", "prop": "bar"},
        {"op": "pick_up", "side": "right", "frame": 24, "approach": 20},
        {"op": "handoff", "frame": 48, "lift": true},
        {"op": "release", "side": "left", "frame": 72},
    ]);
    let r = s.edit(json!({"cut_id": "Main", "cut_frames": true, "edits": edits})).unwrap();
    assert_eq!((&r["cutId"], &r["scoreNotPlayed"], &r["score"]["prop"]), (&json!("c"), &json!([]), &json!("bar")));
    let grip = &r["score"]["data"]["grip"];
    let frames: Vec<_> = grip["carry"].as_array().unwrap().iter().map(|k| (k["frame"].as_f64().unwrap(), k["by"].as_str().unwrap())).collect();
    // 24 frames of the cut are 30 of the score.
    assert_eq!(frames, [(0., "world"), (30., "R"), (60., "L"), (90., "world")]);
    // It waits where it lies, does not jump when a hand takes it, moves to the front, and stays where the hand leaves it.
    assert!(apart(s.bar(0.), s.bar(24.)) < 1e-3, "{:?} {:?}", s.bar(0.), s.bar(24.));
    assert!(apart(s.bar(24.), s.bar(48.)) > 0.05);
    assert!(apart(s.bar(72.), s.bar(96.)) < 1e-3);
    assert_eq!([10., 30., 60., 96.].map(|f| s.look(f)["now"]["carriedBy"].clone()), ["world", "R", "L", "world"].map(|v| json!(v)));
    for frame in [24., 36., 48., 60., 72.] {
        let misses = s.misses(frame);
        assert!(!misses.is_empty() && misses.iter().all(|m| *m < 0.005), "frame {frame}: {}", s.look(frame)["grip"]);
    }
    // The scene itself has no score, and Bob none in this cut.
    assert!(s.svc.bus.state().active_scene().unwrap().placements["ann"].score.is_none());
    s.svc.undo().unwrap();
    assert_eq!(s.svc.bus.state(), before);
}

/// What counts is what the cut shows: its time in the score, its scale of the prop, and who holds something there.
#[test]
fn edits_and_reports_go_by_the_cut_and_not_by_the_scene() {
    let Some(s) = Stage::new() else { return };
    let small = json!({"transform": {"scale": [0.015, 0.015, 0.2]}});
    let late = json!({"score": {"timeSec": 2, "data": {"version": 3, "tracks": {"happy": [[0, 0.5]]}}}});
    s.svc.change_cut("c".into(), req(json!({"changes": {"both": {"placements": {"bar": small, "ann": late}}}}))).unwrap();
    // The cut starts at second 2 of the score, and has nothing before.
    let r = s.edit(json!({"cut_id": "Main", "edits": [{"op": "add_prop", "prop": "bar"}]})).unwrap();
    assert_eq!(r["score"]["data"]["grip"]["shapes"][0]["half"], json!([0.0075, 0.0075, 0.1]));
    // Without its score, the actor starts again at second 0, also for later edits of the same call.
    let key = |frame: u32, weight: f32| json!({"op": "key", "channel": "happy", "frame": frame, "weight": weight});
    let r = s.edit(json!({"cut_id": "Main", "cut_frames": true, "edits": [{"op": "reset"}, key(0, 0.), key(24, 1.)]})).unwrap();
    assert_eq!((r["score"]["data"]["tracks"]["happy"].clone(), r["score"]["timeSec"].as_f64().unwrap_or(0.)), (json!([[0.0, 0.0], [30.0, 1.0]]), 0.));
    // Bob holds the bar in this cut only, and Ann looks at it.
    s.svc.edit_score(req(json!({"placement_id": "bob", "cut_id": "c", "edits": [{"op": "add_prop", "prop": "bar"}]}))).unwrap();
    let r = s.edit(json!({"cut_id": "Main", "edits": [{"op": "look", "at": {"prop": "Bob"}, "frame": 0}]})).unwrap();
    assert_eq!(r["scoreNotPlayed"], json!([]));
    assert_eq!(s.look(5.)["scoreNotPlayed"], json!([]));
}

#[test]
fn inspecting_changes_nothing_and_says_what_plays() {
    let Some(s) = Stage::new() else { return };
    let edits = json!([
        {"op": "expressions", "mix": {"happy": 0.7}, "frame": 30},
        {"op": "look", "at": {"eyes": "Bob"}, "frame": 20},
        {"op": "gesture", "side": "left", "gesture": "fist", "frame": 40},
        {"op": "bend_wrist", "side": "right", "twist": 12},
        {"op": "add_prop", "prop": "bar"},
        {"op": "pick_up", "side": "right", "frame": 30},
    ]);
    s.edit(json!({"edits": edits})).unwrap();
    let before = s.svc.bus.state();
    let seen = s.look(32.);
    assert_eq!(seen, s.look(32.));
    assert_eq!(s.svc.bus.state(), before);
    // The cut follows the score of the scene, and its frame 32 is frame 40 of the score.
    let now = &seen["now"];
    assert_eq!((&seen["from"], &now["frame"], &now["carriedBy"]), (&json!("scene"), &json!(40.0), &json!("R")));
    assert_eq!(
        (&now["tracks"]["happy"], &now["look"]["at"], &now["hands"]["L"]["gesture"]["pose"]),
        (&json!(0.7), &json!({"eyes": "Bob"}), &json!({"fist": 1.0}))
    );
    assert_eq!((&now["hands"]["R"]["bends"]["wrist"], &now["hands"]["R"]["grip"]["touches"]), (&json!([0.0, 0.0, 12.0]), &json!(true)));
    assert_eq!(seen["scoreNotPlayed"], json!([]));
    let nobody = s.svc.inspect_score(req(json!({"placement_id": "bob"}))).unwrap();
    assert_eq!((&nobody["from"], &nobody["score"], nobody.get("now")), (&json!("none"), &Value::Null, None));
}

#[test]
fn a_cut_has_its_own_acting_and_a_wrong_edit_changes_nothing() {
    let Some(s) = Stage::new() else { return };
    s.edit(json!({"edits": [{"op": "key", "channel": "happy", "frame": 0, "weight": 1}]})).unwrap();
    let r = s.edit(json!({"cut_id": "c", "edits": [{"op": "reset", "region": "face"}, {"op": "look", "at": "camera", "frame": 0}]})).unwrap();
    // Nothing was left after the face, so the look starts a new score.
    assert_eq!(r["score"]["data"], json!({"version": 3, "faceLimits": true, "look": [{"at": "camera", "frame": 0.0}]}));
    let of_scene = s.svc.inspect_score(req(json!({"placement_id": "ann"}))).unwrap();
    assert_eq!((&of_scene["score"]["data"]["tracks"]["happy"], &s.look(0.)["from"]), (&json!([[0.0, 1.0]]), &json!("cut")));
    // Bob acts like Ann, and what the model lacks is named.
    let copy = s
        .svc
        .edit_score(req(json!({"placement_id": "bob", "copy_from": "ann", "edits": [{"op": "key", "channel": "Antenna", "frame": 0, "weight": 1}]})))
        .unwrap();
    assert_eq!((&copy["score"]["data"]["tracks"]["happy"], &copy["scoreNotPlayed"]), (&json!([[0.0, 1.0]]), &json!(["Antenna: Antenna"])));
    let before = s.svc.bus.state();
    for (r, status, why) in [
        (
            json!({"edits": [{"op": "key", "channel": "sad", "frame": 0, "weight": 1}, {"op": "gesture", "side": "left", "gesture": "wave", "frame": 0}]}),
            422,
            "no gesture wave",
        ),
        (json!({"edits": [{"op": "pick_up", "side": "left", "frame": 0}]}), 422, "add_prop"),
        (json!({"edits": [{"op": "add_prop", "prop": "nobody"}]}), 404, "nobody"),
        (json!({"edits": []}), 400, "give edits"),
        (json!({"cut_frames": true, "edits": [{"op": "reset"}]}), 400, "needs cut_id"),
        (json!({"cut_id": "c", "edits": [{"op": "add_prop", "prop": "bar"}, {"op": "pick_up", "side": "left", "frame": 500}]}), 422, "not in the cut"),
    ] {
        let e = s.edit(r.clone()).unwrap_err();
        assert!(e.status == status && e.body.to_string().contains(why), "{r}: {:?}", e.body);
        assert_eq!(s.svc.bus.state(), before);
    }
    // One undo for each call.
    s.svc.undo().unwrap();
    s.svc.undo().unwrap();
    assert_eq!(s.look(0.)["from"], "scene");
}

/// Angles that somebody gives a hand move that hand, and no more than a hand can do.
#[test]
fn bends_turn_one_hand() {
    let Some(s) = Stage::new() else { return };
    let wrists = || {
        let r = s.svc.frame_report(req(json!({"cut_id": "c", "width": 64, "height": 64}))).unwrap();
        let ann = r["placements"].as_array().unwrap().iter().find(|p| p["id"] == "ann").unwrap().clone();
        [ann["landmarks"]["hand.L"]["world"].clone(), ann["landmarks"]["hand.R"]["world"].clone()]
    };
    let sum = |name: &str| s.svc.capture_still(req(json!({"cut_id": "c", "out_path": name, "width": 160, "height": 90}))).unwrap()["sha256"].clone();
    // A score that does nothing, for a fair comparison.
    s.edit(json!({"edits": [{"op": "key", "channel": "happy", "frame": 0, "weight": 0}]})).unwrap();
    let (rest, still) = (wrists(), sum("a.png"));
    s.edit(json!({"edits": [{"op": "bend_wrist", "side": "right", "flexion": 60}, {"op": "bend_finger", "side": "right", "finger": "index", "base": 80}]}))
        .unwrap();
    let bent = sum("b.png");
    assert_ne!(still, bent);
    // The hands stay where they are.
    assert_eq!(wrists(), rest);
    s.edit(json!({"edits": [{"op": "bend_wrist", "side": "right", "flexion": 80}]})).unwrap();
    let most = sum("c.png");
    s.edit(json!({"edits": [{"op": "bend_wrist", "side": "right", "flexion": 170}]})).unwrap();
    assert_eq!(sum("d.png"), most);
    s.edit(json!({"edits": [{"op": "reset", "region": "right_hand"}]})).unwrap();
    assert_eq!(sum("e.png"), still);
}

#[test]
fn a_model_report_says_what_the_inspect_command_says() {
    let Some(s) = Stage::new() else { return };
    let r = s.svc.inspect_model(req(json!({"asset_id": "WOMAN", "full": true}))).unwrap();
    assert_eq!((&r["passed"], &r["kind"], &r["library"]["boundControls"]), (&json!(true), &json!("canonical_humanoid"), &json!(17)));
    assert!(r["text"].as_str().unwrap().starts_with("canonical humanoid v1") && r["report"]["inventory"]["triangles"].as_u64().unwrap() > 100);
    let by_path = s.svc.inspect_model(req(json!({"path": AVATAR}))).unwrap();
    assert_eq!((&by_path["text"], by_path.get("library"), &by_path["package"]), (&r["text"], None, &Value::Null));
    assert_eq!(s.svc.inspect_model(req(json!({"asset_id": "BAR"}))).unwrap_err().status, 400);
}
