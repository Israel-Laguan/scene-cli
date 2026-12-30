use super::super::Hands;
use super::plan::Bar;
use super::*;
use crate::{Grasp, HandProfile};
use serde_json::json;

fn grip(more: Value) -> Grip {
    let mut g = json!({"path":"props/test.glb","L":[0,0,0],"R":[0,0,0.2],"position":[0,1,0]});
    g.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    Grip::parse(&g).unwrap()
}

/// Hands with the right size, but without joints for their digits.
fn measured() -> Hands {
    Hands::new([0, 1].map(|i| HandProfile { measured: true, ..*Hands::default().bones(i) }))
}

const STILL: [Option<Pose>; 2] = [Some(Pose::IDENTITY); 2];

/// Both wrists with a full grip.
fn targets(g: &Grip, hands: &Hands) -> [Option<(Vec3, Quat)>; 2] {
    let plan = g.plan(hands, [Phase::even(1., 1.); 2], 0., Pose::IDENTITY, Quat::IDENTITY, STILL);
    plan.wrists.map(|w| w.map(|(t, _)| (t.at, t.turn)))
}

fn close(a: Vec3, b: Vec3) {
    assert!(a.distance(b) < 1e-5, "{a} instead of {b}");
}

/// Any solved grip: the palm looks at the bar from its -Y side and the thumb is at its head.
fn solve(g: &Grip, hands: &mut Hands) {
    hands.solve(g, Quat::IDENTITY, |hand, bar: &Bar| {
        let side = if hand == 0 { 1. } else { -1. };
        // Z to the thumb and Y out of the palm, in a hand with its palm down. Other props keep their turn.
        let handle = bar.wide.map_or(Quat::from_mat3(&glam::Mat3::from_cols(Vec3::NEG_X, Vec3::NEG_Y, Vec3::Z)), |w| w.0);
        Some(Grasp { handle, middle: Vec3::new(0.05 * side, -0.04, 0.), turns: [[Quat::from_rotation_z(0.5); 3]; 5] })
    });
}

fn base_joint(g: &Grip, hands: &Hands, hand: usize) -> Quat {
    g.digits(hands, 0., Quat::IDENTITY)[hand].unwrap()[0][0]
}

#[test]
fn a_palm_lies_on_the_prop_at_its_grip_point() {
    let g = grip(json!({"half":[0.015,0.015,0.18]}));
    let hands = Hands::default();
    for (i, target) in targets(&g, &hands).into_iter().enumerate() {
        let (p, q) = target.unwrap();
        close(p + q * hands.bones(i).palm, Vec3::new(0., 1.015, [0., 0.2][i]));
    }
}

#[test]
fn palms_cross_the_longest_side() {
    let at = |half: [f32; 3], turn: f32| targets(&grip(json!({"R":[0,0,0],"half":half,"rotation":[0,turn,0]})), &Hands::default()).map(|t| t.unwrap().1);
    // A bar held in front, whichever way the prop was modelled. Fingers point forward, palms down and thumbs inward.
    for hands in [at([0.2, 0.01, 0.01], 0.), at([0.01, 0.01, 0.2], 90.), at([0.01, 0.01, 0.2], -90.)] {
        for (q, side) in hands.into_iter().zip([1., -1.]) {
            close(q * Vec3::X * side, Vec3::Z);
            close(q * Vec3::NEG_Y, Vec3::NEG_Y);
            close(q * Vec3::Z, Vec3::NEG_X * side);
        }
    }
    // An upright pole. Palms face each other and the thumbs are at the top.
    for (q, side) in at([0.01, 0.2, 0.01], 0.).into_iter().zip([1., -1.]) {
        close(q * Vec3::X * side, Vec3::Z);
        close(q * Vec3::NEG_Y, Vec3::NEG_X * side);
        close(q * Vec3::Z, Vec3::Y);
    }
    // Props along X or without a longest side keep the turn that saved scores were made with.
    for half in [[0.2, 0.01, 0.01], [0.1, 0.1, 0.1]] {
        for (q, y) in at(half, 30.).into_iter().zip([-60f32, 120.]) {
            assert!(q.angle_between(Quat::from_rotation_y(y.to_radians())) < 1e-3);
        }
    }
}

#[test]
fn thin_bars_are_held_palm_first() {
    let bar = json!({"half":[0.015,0.015,0.2]});
    assert!(grip(bar.clone()).bars(&Hands::default(), Quat::IDENTITY).iter().all(Option::is_none), "the size of the hand is unknown");
    let has = |more: Value| grip(more).bars(&measured(), Quat::IDENTITY).iter().map(|b| b.as_ref().unwrap().wide.is_none()).collect::<Vec<_>>();
    assert_eq!(has(bar), [true, true]);
    assert_eq!(has(json!({"half":[0.036,0.006,0.073]})), [false, false]);
    assert_eq!(has(json!({"half":[0.015,0.015,0.2],"driver":"L"})), [true, true]);
    // A prop with an authored turn in the hand keeps it.
    assert_eq!(has(json!({"half":[0.015,0.015,0.2],"driver":"L","rotation":[0,0,0]})), [false, true]);
    assert_eq!(has(json!({"shapes":[{"type":"sphere","radius":0.03}]})), [false, false]);
    // Along any axis, also as a shape with its own turn, and for one hand.
    let round = json!([{"type":"cylinder","radius":0.015,"length":0.4,"rotation":[90,0,0]}]);
    for shape in [json!({"half":[0.2,0.015,0.015]}), json!({"half":[0.015,0.2,0.015]}), json!({"shapes":round}), json!({"half":[0.015,0.015,0.2]})] {
        let mut g = json!({"path":"props/test.glb","L":[0,0,0],"position":[0,1,0.3]});
        g.as_object_mut().unwrap().extend(shape.as_object().unwrap().clone());
        let g = Grip::parse(&g).unwrap();
        let mut hands = measured();
        // The hand comes from the same side as without the solver.
        let before = targets(&g, &hands)[0].unwrap().1;
        solve(&g, &mut hands);
        let (p, q) = targets(&g, &hands)[0].unwrap();
        close(p + q * Vec3::new(0.05, -0.04, 0.), Vec3::new(0., 1., 0.3));
        close(q * Vec3::Z, before * Vec3::Z);
        close(q * Vec3::NEG_Y, before * Vec3::NEG_Y);
        assert_eq!(base_joint(&g, &hands, 0), Quat::from_rotation_z(0.5));
        // Another prop does not get these digits.
        assert_ne!(base_joint(&grip(json!({"half":[0.036,0.006,0.073]})), &hands, 0), Quat::from_rotation_z(0.5));
    }
}

#[test]
fn a_hand_holds_the_part_at_its_grip_point() {
    // A hammer with its handle beside the origin.
    let shapes = json!([{"type":"capsule","radius":0.012,"length":0.3,"position":[0.1,0,0]}, {"type":"box","half":[0.05,0.03,0.03],"position":[0.1,0,0.17]}]);
    let g = grip(json!({"shapes":shapes,"L":[0.1,0,-0.05],"R":[0.1,0,0.17]}));
    let bars = g.bars(&measured(), Quat::IDENTITY);
    let bar = bars[0].as_ref().unwrap();
    assert!(bar.half.distance(Vec3::new(0.012, 0.012, 0.15)) < 1e-6 && bars[1].as_ref().unwrap().wide.is_some());
    // The bar starts at the grip point, and the digits also see the head.
    assert!((bar.shape.gap(Vec3::X * 0.02) - 0.008).abs() < 1e-6);
    assert!(bar.shape.gap(bar.turn.inverse() * Vec3::new(0.04, 0., 0.22)) < 0.);
    // The palm on the head lies on its top.
    let hands = measured();
    let (p, q) = targets(&g, &hands)[1].unwrap();
    assert!(((p + q * hands.bones(1).palm).y - 1.03).abs() < 1e-5);
}

#[test]
fn the_driver_and_the_other_hand_share_a_bar() {
    for half in [[0.015, 0.015, 0.2], [0.2, 0.015, 0.015]] {
        let g = grip(json!({"half":half,"L":[half[0] - 0.015,0,half[2] - 0.015],"R":[0,0,0],"driver":"L"}));
        let mut hands = measured();
        solve(&g, &mut hands);
        let left = Pose { at: Vec3::new(0.2, 1., 0.3), turn: Quat::from_rotation_y(0.4) };
        let plan = g.plan(&hands, [Phase::even(1., 1.); 2], 0., Pose::IDENTITY, Quat::IDENTITY, [Some(left), Some(Pose::IDENTITY)]);
        // The hand that carries it stays with the clip, and the prop goes wherever that hand goes.
        let (prop, carrier) = plan.prop.unwrap();
        assert!(plan.wrists[0].is_none() && carrier.is_some_and(|c| c.hand == 0 && c.free == 1.));
        let (right, _) = plan.wrists[1].unwrap();
        close(right.point(Vec3::new(-0.05, -0.04, 0.)), prop.at);
        // The thumbs point at each other along the bar.
        assert!((left.turn * Vec3::Z).dot(right.turn * Vec3::Z) < -0.999);
    }
}

#[test]
fn overlapping_hands_are_reported() {
    let problem = |more: Value| grip(more).plan(&measured(), [Phase::even(1., 1.); 2], 0., Pose::IDENTITY, Quat::IDENTITY, STILL).problem;
    assert!(problem(json!({"half":[0.015,0.015,0.2],"R":[0,0,0.02]})).unwrap().contains("the hands overlap by about"));
    assert_eq!(problem(json!({"half":[0.015,0.015,0.2],"R":[0,0,0.2]})), None);
    // At the same height of a post, but on opposite sides of it.
    assert_eq!(problem(json!({"half":[0.06,0.3,0.06],"R":[0,0,0]})), None);
}

#[test]
fn the_other_hand_on_a_driven_box_keeps_its_side() {
    let g = grip(json!({"half":[0.1,0.03,0.15],"L":[0.1,0,0],"R":[-0.1,0,0],"driver":"L","rotation":[0,20,0]}));
    assert!(g.bars(&measured(), Quat::IDENTITY).iter().all(|b| b.as_ref().unwrap().wide.is_some()));
    let mut hands = measured();
    solve(&g, &mut hands);
    // However the arm that drives the box moves, the solved grip stays valid.
    let turn = |arm: Quat| {
        let base = Pose { at: Vec3::new(0.2, 1., 0.3), turn: arm };
        let plan = g.plan(&hands, [Phase::even(1., 1.); 2], 0., Pose::IDENTITY, Quat::IDENTITY, [Some(base); 2]);
        plan.prop.unwrap().0.inverse().then(plan.wrists[1].unwrap().0)
    };
    assert_eq!(base_joint(&g, &hands, 1), Quat::from_rotation_z(0.5));
    let still = turn(Quat::IDENTITY);
    for step in 1..12 {
        let now = turn(Quat::from_euler(EulerRot::XYZ, step as f32 * 0.3, step as f32 * 0.5, 0.));
        assert!(now.turn.angle_between(still.turn) < 1e-2 && now.at.distance(still.at) < 1e-4);
    }
}

/// The right hand picks the prop up, brings it to the left one, and that puts it down.
fn passed_on() -> Grip {
    Grip::parse(&json!({"path":"props/test.glb","half":[0.015,0.015,0.2],"L":[0,0,0.1],"R":[0,0,-0.1],
        "holds":[{"hand":"R","start":20,"end":65},{"hand":"L","start":60,"end":100,"meet":{"position":[0,1.2,0.3],"rotation":[0,90,0]}}],
        "carry":[{"frame":0,"by":"world","position":[5,1,0.4]},{"frame":10,"by":"world","position":[4.8,1,0.4]},{"frame":25,"by":"R"},
            {"frame":60,"by":"L","position":[5,1.2,0.3],"rotation":[0,90,0]},{"frame":90,"by":"world","position":[5.2,1,0.4]}]}))
    .unwrap()
}

#[test]
fn a_prop_changes_owner_at_its_keys_and_moves_only_with_them() {
    let (g, hands) = (passed_on(), measured());
    // The actor stands 5 m to the side, and its hands hang.
    let actor = Pose { at: Vec3::X * 5., turn: Quat::IDENTITY };
    let rest = [0.3, -0.3].map(|x| Some(Pose { at: Vec3::new(x, 0.8, 0.), turn: Quat::IDENTITY }));
    let phases = |frame: f32| [0, 1].map(|hand| g.place(hand, frame).map(|k| g.timing.as_ref().unwrap().holds[k].phase(frame)).unwrap_or_default());
    let at = |frame: f32| g.plan(&hands, phases(frame), frame, actor, Quat::IDENTITY, rest);
    let place = |frame: f32| actor.then(at(frame).prop.unwrap().0).at;
    let owner = |frame: f32| at(frame).prop.unwrap().1.map(|c| c.hand);
    assert_eq!([0., 24.9, 25., 59.9, 60., 89.9, 90., 500.].map(owner), [None, None, Some(1), Some(1), Some(0), Some(0), None, None]);
    // It slides on the table before anybody takes it, and lies still after.
    close(place(0.), Vec3::new(5., 1., 0.4));
    for frame in [10., 20., 25.] {
        close(place(frame), Vec3::new(4.8, 1., 0.4));
    }
    for frame in [90., 120., 1e6] {
        close(place(frame), Vec3::new(5.2, 1., 0.4));
    }
    // The arm that has it brings it to where the hands meet, and it is there for both.
    for frame in [58., 60., 62., 65.] {
        close(place(frame), Vec3::new(5., 1.2, 0.3));
        let (Some((left, _)), Some((right, _))) = (at(frame).wrists[0], at(frame).wrists[1]) else { panic!("both hands are there") };
        assert!(left.at.distance(right.at) > 0.15, "on their own grip points");
    }
    // Nobody jumps, also at the frames where the owner changes.
    let step = |a: Vec3, b: Vec3, frame: f32| assert!(a.distance(b) < 0.02, "{} m after frame {frame}", a.distance(b));
    for i in 0..1200 {
        let (frame, next) = (i as f32 / 10., (i + 1) as f32 / 10.);
        step(place(frame), place(next), frame);
        for (hand, rest) in rest.into_iter().enumerate() {
            let wrist = |f: f32| at(f).wrists[hand].map_or(rest.unwrap(), |(to, _)| to).at;
            step(wrist(frame), wrist(next), frame);
        }
    }
    // An actor that is moved by the cut does not take the prop along before it has it.
    let moved = g.plan(&hands, phases(15.), 15., Pose { at: Vec3::X * 6., turn: Quat::from_rotation_y(1.) }, Quat::IDENTITY, rest);
    close(Pose { at: Vec3::X * 6., turn: Quat::from_rotation_y(1.) }.point(moved.prop.unwrap().0.at), Vec3::new(4.8, 1., 0.4));
}

#[test]
fn an_actor_of_another_size_moves_its_places_and_not_the_prop() {
    let small = passed_on().for_size(0.5);
    assert_eq!(small.places[1].meet.unwrap().at, Vec3::new(0., 0.6, 0.15));
    assert_eq!((small.places[1].point, small.middle()), (Vec3::Z * 0.1, Vec3::ZERO));
    assert_eq!(grip(json!({"half":[0.1,0.1,0.1]})).for_size(2.).pose.at, Vec3::Y * 2.);
}

#[test]
fn mistakes_have_a_reason() {
    let bad = |more: Value, reason: &str| {
        let mut g = json!({"path":"props/test.glb","L":[0,0,0],"half":[0.1,0.1,0.1],"position":[0,1,0]});
        g.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let found = Grip::parse(&g).unwrap_err();
        assert!(found.contains(reason), "{found}");
    };
    bad(json!({"path":"../test.glb"}), "path");
    bad(json!({"shapes":[{"type":"sphere","radius":0.1}]}), "either half or shapes");
    bad(json!({"half":[0.1,0,0.1]}), "half");
    bad(json!({"driver":"R"}), "drives");
    bad(json!({"driver":"L","holds":[{"hand":"L"}]}), "driver");
    bad(json!({"meet":{"position":[0,1,0]}}), "belongs to a hold");
    bad(json!({"holds":[]}), "holds");
    bad(json!({"holds":[{"hand":"R"}]}), "no grip point");
    bad(json!({"holds":[{"hand":"L","strength":2}]}), "strength");
    bad(json!({"holds":[{"hand":"L","meet":{"position":[0,1,0],"by":"R"}}]}), "meet");
    bad(json!({"holds":[{"hand":"L","end":20},{"hand":"L","start":30}]}), "overlap");
    bad(json!({"holds":[{"hand":"L"}],"carry":[{"frame":0,"by":"left"}]}), "by must be");
    bad(json!({"position":null}), "position");
    bad(json!({"rotation":[3e38,0,0]}), "rotation");
    let mut g = json!({"path":"props/test.glb","L":[0,0,0],"position":[0,1,0]});
    for shape in [json!({"type":"cone"}), json!({"type":"cylinder","radius":0.1}), json!({"type":"capsule","radius":0.1,"length":0.1})] {
        g["shapes"] = json!([shape]);
        assert!(Grip::parse(&g).is_err(), "{shape}");
    }
}
