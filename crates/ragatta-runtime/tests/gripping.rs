//! How a grip joins the rest of a frame: who has the prop and when, what it hangs on, and arms that are too short.

#[path = "common/world.rs"]
mod world;

use bevy::math::{Mat4, Quat, Vec3};
use ragatta_core::{AppState, Diff, reconcile, state_at};
use ragatta_runtime::bevy;
use serde_json::{Value, json};
use world::{Stage, asset, avatar, state};

/// Where the actor stands, turned by a quarter.
const ACTOR: [f32; 3] = [3., 0., -2.];
const YAW: f32 = 0.7;

fn actor() -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_y(YAW), ACTOR.into())
}

/// A place in front of the actor, in the scene.
fn front(x: f32, y: f32, z: f32) -> [f32; 3] {
    actor().transform_point3(Vec3::new(x, y, z)).to_array()
}

fn turned() -> [f32; 3] {
    [0., YAW.to_degrees() + 90., 0.]
}

fn scene(grip: Value, more: Value) -> AppState {
    scene_with(asset("SEAT", &avatar()), grip, more)
}

fn scene_with(seat: ragatta_core::AssetDef, grip: Value, more: Value) -> AppState {
    let cube = |id: &str, pivot: [f32; 3]| serde_json::from_value(json!({"id": id, "name": id, "sourceUri": "builtin:box", "pivot": pivot})).unwrap();
    let camera = json!({"pos": [0, 1.6, 3], "target": [0, 1.6, 0], "focalLengthMm": 50});
    let cut =
        json!({"id": "c", "order": 1, "name": "c", "durationFrames": 201, "deterministicSeed": 0, "start": {"camera": camera}, "end": {"camera": camera}});
    // The model stands with its arms out, so let them hang first.
    let hanging = json!([{"limb": "leftHand", "target": front(0.28, 0.85, 0.08)}, {"limb": "rightHand", "target": front(-0.28, 0.85, 0.08)}]);
    let mut all = json!({
        "a": {"id": "a", "assetId": "F", "transform": {"pos": ACTOR, "rot": [0, YAW, 0], "scale": [1, 1, 1]}, "contacts": hanging, "score": {"prop": "bar", "data": {"version": 3, "grip": grip}}},
        // The middle of the box is where the placement is, as for the shapes of the grip.
        "bar": {"id": "bar", "assetId": "BAR", "transform": {"pos": [0, 0, 0], "rot": [0, 0, 0], "scale": [0.03, 0.03, 0.4]}}
    });
    for (id, v) in more.as_object().unwrap() {
        match all.get_mut(id).and_then(Value::as_object_mut) {
            Some(old) => old.extend(v.as_object().unwrap().clone()),
            None => all[id] = v.clone(),
        }
    }
    state([asset("F", &avatar()), seat, cube("BAR", [0., 0.5, 0.])], json!({"placements": all, "cuts": [cut]}))
}

fn bar(more: Value) -> Value {
    let mut grip = json!({"path": "props/bar.glb", "half": [0.015, 0.015, 0.2], "L": [0, 0, 0.1], "R": [0, 0, -0.1]});
    grip.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    grip
}

/// The right hand takes the bar and brings it to the front, the left one takes it over, and it is put down.
fn passed_on() -> Value {
    bar(json!({
        "holds": [{"hand": "R", "start": 30, "end": 90}, {"hand": "L", "start": 80, "end": 150, "approach": 20, "meet": {"position": [0, 1.2, 0.3], "rotation": [0, 90, 0]}}],
        "carry": [{"frame": 0, "by": "world", "position": front(-0.1, 1.1, 0.3), "rotation": turned()}, {"frame": 35, "by": "R"},
            {"frame": 85, "by": "L", "position": front(0., 1.2, 0.3), "rotation": turned()},
            {"frame": 140, "by": "world", "position": front(0.15, 1., 0.3), "rotation": turned()}]
    }))
}

/// Both hands and the middle of a placement, as a turn and a place in the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    hands: [(Quat, Vec3); 2],
    prop: (Quat, Vec3),
}

fn look(stage: &mut Stage, state: &AppState, frame: u32) -> Seen {
    show(stage, &state_at(state, "c", frame).unwrap())
}

fn show(stage: &mut Stage, state: &AppState) -> Seen {
    stage.show(state);
    let hands = ["hand.L", "hand.R"].map(|n| {
        let e = stage.node("a", n);
        let (_, turn, at) = stage.matrix(e).to_scale_rotation_translation();
        (turn, at)
    });
    let e = stage.root("bar");
    let m = stage.matrix(e);
    Seen { hands, prop: (m.to_scale_rotation_translation().1, m.transform_point3(Vec3::Y * 0.5)) }
}

impl Seen {
    /// The prop in the frame of a hand.
    fn held(&self, hand: usize) -> Vec3 {
        self.hands[hand].0.inverse() * (self.prop.1 - self.hands[hand].1)
    }
}

#[test]
fn a_prop_is_picked_up_passed_on_and_put_down() {
    let state = scene(passed_on(), json!({}));
    let mut stage = Stage::new();
    let frames: Vec<_> = (0..=170).map(|f| look(&mut stage, &state, f)).collect();
    let gap = |f: usize, place: [f32; 3]| frames[f].prop.1.distance(place.into());
    for f in [0, 30, 35] {
        assert!(gap(f, front(-0.1, 1.1, 0.3)) < 1e-4, "frame {f}: {:?}", frames[f].prop);
    }
    assert!(gap(85, front(0., 1.2, 0.3)) < 1e-3);
    for f in [140, 150, 170] {
        assert!(gap(f, front(0.15, 1., 0.3)) < 1e-3, "frame {f}");
    }
    assert!(gap(60, front(-0.1, 1.1, 0.3)) > 0.1, "in between, it goes with the hand");
    // Nothing jumps, also when the prop changes hands. A score has a place for every moment, so look between the frames too. The limits are
    // those of the source.
    let base = state_at(&state, "c", 0).unwrap();
    let id = base.active_scene_id.clone().unwrap();
    let mut last: Option<Seen> = None;
    for quarter in 80..=600 {
        let mut now = base.clone();
        let score = now.scenes.get_mut(&id).unwrap().placements.get_mut("a").unwrap().score.as_mut().unwrap();
        score.time_sec = quarter as f32 / 120.;
        let seen = show(&mut stage, &now);
        let before = last.replace(seen).unwrap_or(seen);
        let both = before.hands.iter().zip(&seen.hands).chain([(&before.prop, &seen.prop)]);
        for ((turn, at), (next, to)) in both {
            let (moved, turned) = (at.distance(*to), turn.angle_between(*next).to_degrees());
            assert!(moved < 0.05 && turned < 12., "{moved} m and {turned} degrees before frame {}", quarter as f32 / 4.);
        }
    }
    // While a hand holds on, the prop does not move in it.
    for (hand, from, to) in [(1, 30, 89), (0, 80, 150)] {
        for f in from..=to {
            assert!(frames[f].held(hand).distance(frames[from].held(hand)) < 2e-3, "hand {hand} slips at frame {f}");
        }
    }
    // Any frame looks the same, whichever was shown before, and in a world of its own.
    for f in [165, 85, 32, 86, 5, 100] {
        assert_eq!(look(&mut stage, &state, f), frames[f as usize], "frame {f}");
    }
    assert_eq!(look(&mut Stage::new(), &state, 86), frames[86]);
}

#[test]
fn a_prop_that_a_hand_cannot_reach_stays_finite_and_does_not_jump() {
    // Further than an arm is long.
    let far = |x: f32| front(x, 1.1, 1.);
    let grip = bar(json!({"holds": [{"hand": "R", "start": 30, "end": 80}],
        "carry": [{"frame": 0, "by": "world", "position": far(-0.1), "rotation": turned()}, {"frame": 35, "by": "R"},
            {"frame": 70, "by": "world", "position": far(-0.2), "rotation": turned()}]}));
    let state = scene(grip, json!({}));
    let mut stage = Stage::new();
    let frames: Vec<_> = (28..=82).map(|f| look(&mut stage, &state, f)).collect();
    let at = |f: usize| &frames[f - 28];
    for (f, seen) in frames.iter().enumerate() {
        let all = seen.hands.iter().chain([&seen.prop]);
        assert!(all.clone().all(|(turn, at)| turn.is_finite() && at.is_finite()), "frame {}", f + 28);
    }
    // It leaves and arrives where the keys say, and is in the hand in between.
    assert!(at(35).prop.1.distance(far(-0.1).into()) < 1e-3 && at(70).prop.1.distance(far(-0.2).into()) < 1e-3);
    // The gap only gets smaller, and is gone when the hand has settled after 10 frames.
    let held = at(52).held(1);
    let gaps: Vec<_> = (35..=45).map(|f| at(f).held(1).distance(held)).collect();
    assert!(gaps[0] > 0.1 && gaps[10] < 1e-3 && gaps.windows(2).all(|g| g[1] < g[0] + 1e-3), "{gaps:?}");
    assert!(frames.windows(2).all(|w| w[0].prop.1.distance(w[1].prop.1) < 0.2));
}

#[test]
fn a_prop_stays_in_the_scene_while_the_actor_moves_and_turns() {
    let hold = bar(json!({"holds": [{"hand": "R", "start": 30}],
        "carry": [{"frame": 0, "by": "world", "position": front(-0.1, 1.1, 0.4), "rotation": turned()}, {"frame": 35, "by": "R"}]}));
    let mut state = scene(hold, json!({}));
    let id = state.active_scene_id.clone().unwrap();
    let still = look(&mut Stage::new(), &state, 32);
    let cut = &mut state.scenes.get_mut(&id).unwrap().cuts[0];
    let end = json!({"transform": {"pos": [ACTOR[0] + 0.3, 0, ACTOR[2]], "rot": [0, YAW + 2.5, 0], "scale": [1, 1, 1]}});
    cut.end.placements.insert("a".into(), serde_json::from_value(end).unwrap());
    let mut stage = Stage::new();
    let frames: Vec<_> = (0..=32).step_by(2).map(|f| look(&mut stage, &state, f)).collect();
    for seen in &frames {
        assert!(seen.prop.1.distance(front(-0.1, 1.1, 0.4).into()) < 1e-4, "{:?}", seen.prop);
    }
    // The palm takes it by the side that it would take without the cut.
    let last = frames.last().unwrap();
    assert!(last.held(1).distance(still.held(1)) < 2e-3, "{} instead of {}", last.held(1), still.held(1));
}

#[test]
fn who_watches_a_prop_finds_it_wherever_it_is() {
    let eyes = |at: Value| json!({"data": {"version": 3, "look": [{"frame": 0, "at": at, "head": 1}]}});
    let more = json!({
        "b": {"id": "b", "assetId": "F", "transform": {"pos": [3, 0, 1], "rot": [0, std::f32::consts::PI, 0], "scale": [1, 1, 1]}, "score": eyes(json!({"prop": "a"}))}
    });
    let mut state = scene(passed_on(), more);
    let mut stage = Stage::new();
    let ahead = |stage: &mut Stage| {
        let head = stage.node("b", "head");
        let (_, turn, at) = stage.matrix(head).to_scale_rotation_translation();
        (at, turn * Vec3::Z)
    };
    let mut turns = vec![];
    for f in [10, 60, 160] {
        let seen = look(&mut stage, &state, f);
        let (from, to) = ahead(&mut stage);
        let off = to.angle_between(seen.prop.1 - from).to_degrees();
        // A head leaves the first 8 degrees to the eyes, and takes less than all of the rest.
        assert!(off < 14., "frame {f}: {off} degrees beside the bar");
        turns.push(to);
    }
    assert!(turns[0].angle_between(turns[1]) > 0.02 && turns[1].angle_between(turns[2]) > 0.02, "{turns:?}");
    // A hidden bar is watched and held as well.
    let shown = (look(&mut stage, &state, 60), ahead(&mut stage));
    let id = state.active_scene_id.clone().unwrap();
    state.scenes.get_mut(&id).unwrap().placements.get_mut("bar").unwrap().visible = false;
    assert_eq!((look(&mut stage, &state, 60), ahead(&mut stage)), shown);
    // And a shown bar is in the hand of a hidden actor.
    let all = &mut state.scenes.get_mut(&id).unwrap().placements;
    all.get_mut("bar").unwrap().visible = true;
    for id in ["a", "b"] {
        all.get_mut(id).unwrap().visible = false;
    }
    assert_eq!(look(&mut stage, &state, 60), shown.0);
}

#[test]
fn what_hangs_on_a_prop_goes_along() {
    // A doll is the prop. It has a joint, and something in its hand.
    let more = json!({
        "bar": {"assetId": "F", "transform": {"pos": [0, 0, 0], "rot": [0, 0, 0], "scale": [0.2, 0.2, 0.2]}, "sockets": [{"joint": "hand.L", "placementId": "cup"}]},
        "cup": {"id": "cup", "assetId": "BAR", "transform": {"pos": [9, 9, 9], "rot": [0, 0, 0], "scale": [0.01, 0.01, 0.01]}}
    });
    let state = scene(passed_on(), more);
    let mut stage = Stage::new();
    let mut last = Vec3::ZERO;
    for f in [0, 60, 85, 160] {
        look(&mut stage, &state, f);
        let (hand, cup) = (stage.node("bar", "hand.L"), stage.root("cup"));
        let (hand, cup) = (stage.matrix(hand).w_axis.truncate(), stage.matrix(cup).transform_point3(Vec3::Y * 0.5));
        assert!(hand.distance(cup) < 1e-4, "frame {f}: {cup} is not in the doll's hand at {hand}");
        assert!(cup.distance(std::mem::replace(&mut last, cup)) > 0.05, "the doll moves");
    }
}

#[test]
fn an_actor_that_is_carried_reaches_for_its_prop_from_its_new_place() {
    // The rider stands on the neck of an actor who turns the head.
    let rider = |carried: bool| {
        let look = json!({"data": {"version": 3, "look": [{"frame": 0, "at": [9, 1.6, 0], "head": 1}]}});
        let mut b = json!({"id": "b", "assetId": "F", "transform": {"pos": ACTOR, "rot": [0, YAW, 0], "scale": [1, 1, 1]}, "score": look});
        if carried {
            b["sockets"] = json!([{"joint": "head", "placementId": "a", "offsetM": [0.1, -1.5, 0]}]);
        }
        json!({"b": b})
    };
    let state = scene(passed_on(), rider(true));
    let mut stage = Stage::new();
    let seen = look(&mut stage, &state, 32);
    let place = Vec3::from(front(-0.1, 1.1, 0.3));
    assert!(seen.prop.1.distance(place) < 1e-4, "the bar still lies there");
    let root = stage.root("a");
    assert!(stage.matrix(root).w_axis.truncate().distance(ACTOR.into()) > 0.05, "the rider is somewhere else");
    let without = look(&mut Stage::new(), &scene(passed_on(), rider(false)), 32);
    assert!((seen.held(1).length() - without.held(1).length()).abs() < 2e-3, "{} and {}", seen.held(1), without.held(1));
    // Carried by the hand, it goes where the rider goes.
    let seen = look(&mut stage, &state, 60);
    assert!((seen.held(1).length() - without.held(1).length()).abs() < 2e-3, "{}", seen.held(1));
}

/// The angle of a wrist against its forearm, in degrees.
fn bent(stage: &mut Stage, side: &str) -> f32 {
    let [a, b] = ["forearm", "hand"].map(|part| stage.node("a", &format!("{part}.{side}"))).map(|e| stage.matrix(e).to_scale_rotation_translation().1);
    a.angle_between(b).to_degrees()
}

#[test]
fn a_wrist_track_plays_once_with_and_without_a_grip() {
    // The left hand holds, and both wrists have a track. The actor hangs on a socket, so its constraints are solved again.
    let score = |grip: bool| {
        let mut data = json!({"version": 3, "tracks": {"hand.R": [[0, 0.3]], "hand.L": [[0, 0.3]]}});
        if grip {
            data["grip"] = json!({"path": "props/bar.glb", "half": [0.015, 0.015, 0.2], "L": [0, 0, 0], "position": [0, 1.1, 0.35], "rotation": [0, 90, 0], "holds": [{"hand": "L"}]});
        }
        json!({"data": data})
    };
    let carrier = json!({"id": "b", "assetId": "F", "transform": {"pos": ACTOR, "rot": [0, YAW, 0], "scale": [1, 1, 1]}, "sockets": [{"joint": "head", "placementId": "a", "offsetM": [0, -1.5, 0]}],
        "score": {"data": {"version": 3, "tracks": {"happy": [[0, 1]]}}}});
    let bent = |grip: bool, side: &str| {
        let mut stage = Stage::new();
        stage.show(&scene(bar(json!({"position": [0, 1, 0]})), json!({"a": {"contacts": [], "score": score(grip)}, "b": carrier})));
        bent(&mut stage, side)
    };
    let (plain, gripped) = (bent(false, "R"), bent(true, "R"));
    assert!((plain - 0.3f32.to_degrees()).abs() < 0.1 && (gripped - plain).abs() < 0.1, "{plain} and {gripped} degrees");
}

#[test]
fn an_actor_in_a_small_seat_is_fitted_at_its_size() {
    // One stands at 60 percent, and one is made that small by a socket of the model that carries it.
    let grip = bar(json!({"position": [0, 1.2, 0.32], "rotation": [0, 90, 0], "holds": [{"hand": "L", "start": 0}, {"hand": "R", "start": 0}]}));
    let held = |seated: bool, pivot: [f32; 3]| {
        let size = if seated { 1. } else { 0.6 };
        let mut more = json!({"a": {"contacts": [], "transform": {"pos": ACTOR, "rot": [0, YAW, 0], "scale": [size, size, size]}}});
        if seated {
            more["b"] = json!({"id": "b", "assetId": "SEAT", "transform": {"pos": ACTOR, "rot": [0, 0, 0], "scale": [1, 1, 1]}, "sockets": [{"joint": "seat", "placementId": "a"}]});
        }
        let mut seat = asset("SEAT", &avatar());
        let socket = json!({"joint": "head", "offsetM": [0, 0, 0], "rotDeg": [0, 0, 0], "scale": [0.6, 0.6, 0.6]});
        seat.model_sockets.insert("seat".into(), serde_json::from_value(socket).unwrap());
        let mut stage = Stage::new();
        let mut state = scene_with(seat, grip.clone(), more);
        state.library.get_mut("F").unwrap().pivot = pivot;
        stage.show(&state);
        let bar = stage.root("bar");
        let bar = stage.matrix(bar);
        let (_, turn, _) = bar.to_scale_rotation_translation();
        let middle = bar.transform_point3(Vec3::Y * 0.5);
        ["hand.L", "hand.R", "Bip01 L Finger12", "Bip01 R Finger02", "head"].map(|n| {
            let e = stage.node("a", n);
            turn.inverse() * (stage.matrix(e).w_axis.truncate() - middle)
        })
    };
    // The grip counts from the point of the actor that is at its position, which shrinks with it.
    for pivot in [[0.; 3], [0.1, 0.2, 0.]] {
        for (free, seated) in held(false, pivot).into_iter().zip(held(true, pivot)) {
            assert!(free.distance(seated) < 1e-3, "{pivot:?}: {free} and {seated}");
        }
    }
}

#[test]
fn a_carried_actor_without_arms_keeps_its_prop() {
    // The model has none of the arm's joints under these names, so nothing but the prop moves.
    let mut armless = asset("SEAT", &avatar());
    for joint in ["upper_arm.L", "forearm.L", "hand.L"] {
        armless.legacy_map.insert(joint.into(), ragatta_core::BoneTarget::Node(format!("no {joint}")));
    }
    let look = json!({"data": {"version": 3, "look": [{"frame": 0, "at": [9, 1.6, 0], "head": 1}]}});
    let more = json!({
        "a": {"assetId": "SEAT", "contacts": []},
        "b": {"id": "b", "assetId": "F", "transform": {"pos": ACTOR, "rot": [0, YAW, 0], "scale": [1, 1, 1]}, "score": look,
            "sockets": [{"joint": "head", "placementId": "a", "offsetM": [0.4, -1.5, 0]}]}
    });
    let grip = json!({"path": "props/bar.glb", "half": [0.015, 0.015, 0.2], "L": [0, 0, 0], "position": [0, 1.1, 0.4]});
    let mut stage = Stage::new();
    stage.show(&scene_with(armless, grip, more));
    let [root, bar] = ["a", "bar"].map(|id| stage.root(id)).map(|e| stage.matrix(e));
    let (place, found) = (root.transform_point3(Vec3::new(0., 1.1, 0.4)), bar.transform_point3(Vec3::Y * 0.5));
    assert!(root.w_axis.truncate().distance(ACTOR.into()) > 0.2, "the actor is somewhere else");
    assert!(found.distance(place) < 1e-3, "{found} instead of {place}");
}

#[test]
fn who_aims_at_a_prop_aims_at_where_it_ends_up() {
    // A doll is the prop of an actor who is carried on a head that turns. Someone points at the hand of the doll.
    let look = json!({"data": {"version": 3, "look": [{"frame": 0, "at": [9, 1.6, 0], "head": 1}]}});
    let more = json!({
        "bar": {"assetId": "F", "transform": {"pos": [0, 0, 0], "rot": [0, 0, 0], "scale": [0.2, 0.2, 0.2]}},
        "b": {"id": "b", "assetId": "F", "transform": {"pos": ACTOR, "rot": [0, YAW, 0], "scale": [1, 1, 1]}, "score": look,
            "sockets": [{"joint": "head", "placementId": "a", "offsetM": [0.4, -1.5, 0]}]},
        "c": {"id": "c", "assetId": "F", "transform": {"pos": [3, 0, 1], "rot": [0, 0, 0], "scale": [1, 1, 1]},
            "aimAt": {"joint": "upper_arm.L", "target": "bar:hand.L", "axis": "+X"}, "sockets": [{"joint": "hand.L", "placementId": "cup"}]},
        "cup": {"id": "cup", "assetId": "BAR", "transform": {"pos": [9, 9, 9], "rot": [0, 0, 0], "scale": [0.05, 0.05, 0.05]}}
    });
    // The prop stays with the actor, so it moves when that is carried along.
    let grip = bar(json!({"position": [0, 1.1, 0.4], "holds": [{"hand": "R", "start": 0}]}));
    let mut stage = Stage::new();
    stage.show(&state_at(&scene(grip, more), "c", 10).unwrap());
    let [arm, hand] = ["upper_arm.L", "hand.L"].map(|n| stage.node("c", n)).map(|e| stage.matrix(e));
    let target = stage.node("bar", "hand.L");
    let target = stage.matrix(target).w_axis.truncate();
    let (to, aims) = ((target - arm.w_axis.truncate()).normalize(), arm.transform_vector3(Vec3::X).normalize());
    assert!(aims.distance(to) < 1e-3, "{aims} instead of {to}");
    let cup = stage.root("cup");
    assert!(stage.matrix(cup).transform_point3(Vec3::Y * 0.5).distance(hand.w_axis.truncate()) < 1e-4, "and its cup goes along");
}

#[test]
fn a_prop_that_no_hand_touches_follows_its_keys() {
    let mut grip = bar(json!({"carry": [{"frame": 0, "by": "world", "position": [1, 1, 1]}, {"frame": 20, "by": "world", "position": [2, 1, 1]}]}));
    let state = scene(grip.clone(), json!({}));
    let mut stage = Stage::new();
    for (f, x) in [(0, 1.), (10, 1.5), (20, 2.), (50, 2.)] {
        assert!(look(&mut stage, &state, f).prop.1.distance(Vec3::new(x, 1., 1.)) < 1e-4, "frame {f}");
    }
    // Without keys it stays with the actor.
    grip.as_object_mut().unwrap().remove("carry");
    grip["position"] = json!([0, 1, 0.5]);
    let seen = look(&mut stage, &scene(grip, json!({})), 10);
    assert!(seen.prop.1.distance(front(0., 1., 0.5).into()) < 1e-4, "{:?}", seen.prop);
}

#[test]
fn a_small_actor_holds_the_same_prop() {
    let near = |a: Vec3, b: Vec3, most: f32| assert!(a.distance(b) < most, "{a} instead of {b}");
    // Places that count from the actor grow with it. The prop does not.
    let grip = json!({"path": "props/bar.glb", "half": [0.015, 0.015, 0.2], "L": [0, 0, 0.1], "R": [0, 0, -0.1], "position": [0, 1.2, 0.32], "rotation": [0, 90, 0],
        "holds": [{"hand": "L", "start": 0}, {"hand": "R", "start": 0}]});
    let mut middle = vec![];
    for size in [1., 0.6] {
        let more = json!({"a": {"transform": {"pos": ACTOR, "rot": [0, YAW, 0], "scale": [size, size, size]}}});
        let seen = look(&mut Stage::new(), &scene(grip.clone(), more), 10);
        near(seen.prop.1, front(0., 1.2 * size, 0.32 * size).into(), 1e-4);
        let apart = seen.hands[0].1.distance(seen.hands[1].1);
        middle.push((apart, seen.held(0).length()));
    }
    // Hands stay on their points, 20 cm from each other, and a small palm is closer to the bar.
    assert!((middle[0].0 - middle[1].0).abs() < 0.05 && middle[1].1 < middle[0].1, "{middle:?}");
}

#[test]
fn the_live_view_moves_the_prop_with_its_actor() {
    use ragatta_runtime::live::apply_effects;
    // The points where its arms hang would stay behind.
    let mut state = state_at(&scene(passed_on(), json!({"a": {"contacts": []}})), "c", 60).unwrap();
    let mut stage = Stage::new();
    let edit = |stage: &mut Stage, state: &mut AppState, diff: Diff| {
        let (next, effects) = reconcile(state, diff).unwrap();
        *state = next;
        apply_effects(stage.app.world_mut(), &mut stage.resident, state, &effects).unwrap();
        stage.settle().unwrap();
        let live = {
            let e = stage.root("bar");
            stage.matrix(e)
        };
        let mut fresh = Stage::new();
        fresh.show(state);
        let e = fresh.root("bar");
        assert_eq!(live, fresh.matrix(e), "as if it was drawn from nothing");
        live.transform_point3(Vec3::Y * 0.5)
    };
    let (scene, id) = (|| "S".to_owned(), |id: &str| id.to_owned());
    let transform = |x: f32| ragatta_core::Transform3D { pos: [x, 0., -2.], rot: [0., YAW, 0.], scale: [1.; 3] };
    let first = edit(&mut stage, &mut state, Diff::UpdateTransform { scene_id: scene(), placement_id: id("a"), transform: transform(3.) });
    let moved = edit(&mut stage, &mut state, Diff::UpdateTransform { scene_id: scene(), placement_id: id("a"), transform: transform(4.) });
    assert!((moved - first).distance(Vec3::X) < 1e-3, "{first} {moved}");
    // Editing the place of the prop changes nothing while a hand has it.
    let place = ragatta_core::Transform3D { pos: [7.; 3], scale: [0.03, 0.03, 0.4], ..Default::default() };
    let same = edit(&mut stage, &mut state, Diff::UpdateTransform { scene_id: scene(), placement_id: id("bar"), transform: place });
    assert!(same.distance(moved) < 1e-6, "{same} {moved}");
    // Without the score it lies where its placement says.
    let left = edit(&mut stage, &mut state, Diff::SetScore { scene_id: scene(), placement_id: id("a"), score: None });
    assert!(left.distance(Vec3::splat(7.)) < 1e-4, "{left}");
}
