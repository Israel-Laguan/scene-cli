//! Commands that pick up, hold, move, release and pass on a prop at a frame. They write `holds` and `carry`.
use super::super::gestures::HANDS;
use super::super::number;
use super::{Grip, vector};
use crate::HandProfile;
use crate::hold::Pose;
use glam::{EulerRot, Mat3, Quat, Vec3};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::f32::consts::PI;

/// Where an actor and its arms are at a frame, as the renderer has them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Arms {
    /// The place of the actor and how large it is.
    pub actor: [f32; 3],
    pub turn: [f32; 4],
    pub scale: f32,
    /// Shoulder, elbow and wrist of the left and the right arm.
    pub joints: [[[f32; 3]; 3]; 2],
    /// What turns an open hand so that it reaches forward with a prop: from the turn of the prop to that in the actor's frame.
    pub ahead: [[f32; 4]; 2],
}

impl Arms {
    /// `wrists` are the turns of both hands in the scene.
    pub fn new(actor: Pose, scale: f32, joints: [[Vec3; 3]; 2], wrists: [Quat; 2], hands: [&HandProfile; 2]) -> Self {
        let ahead = [0, 1].map(|i| (super::plan::forward(i, hands[i]) * wrists[i].inverse()).normalize().to_array());
        Self { actor: actor.at.to_array(), turn: actor.turn.to_array(), scale, joints: joints.map(|j| j.map(|p| p.to_array())), ahead }
    }

    fn front(&self, prop: Quat) -> Front {
        let actor = Pose { at: self.actor.into(), turn: Quat::from_array(self.turn).normalize() };
        let (mut shoulders, mut arm) = (Vec3::ZERO, 0.);
        for joints in self.joints {
            let [shoulder, elbow, wrist] = joints.map(|p| actor.inverse().point(p.into()) / self.scale);
            shoulders += shoulder / 2.;
            arm += (shoulder.distance(elbow) + elbow.distance(wrist)) / 2.;
        }
        let turns = self.ahead.map(|q| (Quat::from_array(q) * prop).normalize());
        // This height and distance suit an adult and a child, by the length of their arms.
        Front { actor, scale: self.scale, middle: shoulders + Vec3::new(0., -0.35, 0.65) * arm, arm, turns }
    }

    /// Where a prop waits for the right hand, in the actor's frame: at the height of the waist, in reach.
    pub fn waist(&self) -> Vec3 {
        let front = self.front(Quat::IDENTITY);
        front.middle + Vec3::new(-0.2, -0.27, 0.) * front.arm
    }
}

/// What a command knows about its frame.
#[derive(Debug, Clone, Default)]
pub struct Stand {
    /// The prop in the scene. None if it is not there.
    pub prop: Option<([f32; 3], [f32; 4])>,
    pub arms: Option<Arms>,
}

struct Now {
    frame: f32,
    /// The prop in the scene: position in metres and turn in degrees.
    prop: [[f32; 3]; 2],
    /// For `lift`.
    front: Option<Front>,
}

impl Now {
    fn new(frame: f32, stand: &Stand) -> Result<Self, String> {
        let (at, turn) = stand.prop.ok_or("the actor has no prop in this frame. score.prop has to name a placement that is there")?;
        let turn = Quat::from_array(turn).normalize();
        Ok(Self { frame, prop: [at, degrees(turn)], front: stand.arms.as_ref().map(|a| a.front(turn)) })
    }
}

/// What decides where an actor brings a prop for the other hand.
#[derive(Clone)]
struct Front {
    actor: Pose,
    scale: f32,
    /// Between the hands in front of the chest, in the actor's frame.
    middle: Vec3,
    arm: f32,
    /// How the prop is turned if each hand reaches forward with it.
    turns: [Quat; 2],
}

impl Front {
    /// The place of the prop in the actor's frame. Each hand is on its own side. The tilt is the one in which the wrists of adults
    /// and children turn least, as measured in Il Teatrino.
    fn meet(&self, giver: usize, points: [Vec3; 2]) -> Pose {
        let turn = self.turns[giver];
        let across = turn * (points[0] - points[1]);
        // Without two different points, only the wrist decides.
        let level = across.with_y(0.);
        let turn = if across.length() < 0.02 || level.length() < 0.5 * across.length() {
            turn
        } else {
            let side = if level.x < 0. { Vec3::NEG_X } else { Vec3::X };
            let flat = Quat::from_rotation_y((-side.z).atan2(side.x) - (-level.z).atan2(level.x));
            Quat::from_rotation_arc((flat * across).normalize(), side) * flat * turn
        }
        .normalize();
        let turn = Quat::from_rotation_x(40f32.to_radians()) * turn;
        // Places count from the actor and grow with it, and points of the prop do not.
        Pose { at: self.middle - turn * ((points[0] + points[1]) / (2. * self.scale)), turn }
    }
}

fn degrees(q: Quat) -> [f32; 3] {
    let (x, y, z) = q.normalize().to_euler(EulerRot::XYZ);
    [x, y, z].map(|v| v * 180. / PI)
}

fn numbers(v: [f32; 3]) -> Value {
    v.map(|v| number((v * 1e4).round() / 1e4)).to_vec().into()
}

fn entries<'a>(grip: &'a mut Value, key: &str) -> Result<&'a mut Vec<Value>, String> {
    let list = &mut grip[key];
    if list.is_null() {
        *list = json!([]);
    }
    list.as_array_mut().ok_or_else(|| format!("{key} is not a list"))
}

fn at(v: &Value, key: &str, default: f32) -> f32 {
    v[key].as_f64().map_or(default, |v| v as f32)
}

/// Who has the prop at a frame, from which frame on, and when that ends.
pub fn carrier(grip: &Value, frame: f32) -> Option<(Option<usize>, f32, f32)> {
    let keys = grip["carry"].as_array()?;
    let k = keys.iter().rposition(|k| at(k, "frame", 0.) <= frame)?;
    let hand = HANDS.iter().position(|h| keys[k]["by"] == *h);
    Some((hand, at(&keys[k], "frame", 0.), keys.get(k + 1).map_or(f32::INFINITY, |n| at(n, "frame", 0.))))
}

/// Adds a key, or replaces the one at its frame.
fn carry(grip: &mut Value, now: &Now, frame: f32, by: &str, [position, rotation]: [[f32; 3]; 2]) -> Result<(), String> {
    let keys = entries(grip, "carry")?;
    if keys.is_empty() && frame > 0. {
        keys.push(json!({"frame": 0, "by": "world", "position": numbers(now.prop[0]), "rotation": numbers(now.prop[1])}));
    }
    keys.retain(|k| at(k, "frame", 0.) != frame);
    keys.push(json!({"frame": number(frame), "by": by, "position": numbers(position), "rotation": numbers(rotation)}));
    keys.sort_by(|a, b| at(a, "frame", 0.).total_cmp(&at(b, "frame", 0.)));
    Ok(())
}

/// Where the arm that carries the prop brings it for the other hand, as `meet` of its hold and as the same place in the scene.
fn lift(grip: &mut Value, now: &Now, giver: usize, options: &Value) -> Result<(Value, [[f32; 3]; 2]), String> {
    let front = now.front.as_ref().ok_or("the actor has no shoulders and arms to lift the prop with")?;
    let mut points = HANDS.map(|h| vector(&grip[h]));
    for (hand, point) in points.iter_mut().enumerate() {
        let own = holding(grip, hand, now.frame).and_then(|h| vector(&h["point"]));
        *point = (hand != giver).then(|| vector(&options["point"])).flatten().or(own).or(*point);
    }
    let [Some(left), Some(right)] = points else { return Err("a hand has no grip point".into()) };
    // Hands that already meet in front stay there.
    let there = holding(grip, 1 - giver, now.frame).and_then(|h| super::meet(h.get("meet")?));
    let to = there.unwrap_or_else(|| front.meet(giver, [left, right]));
    let scene = front.actor.then(Pose { at: to.at * front.scale, turn: to.turn });
    Ok((json!({"position": numbers(to.at.to_array()), "rotation": numbers(degrees(to.turn))}), [scene.at.to_array(), degrees(scene.turn)]))
}

fn holding(grip: &mut Value, hand: usize, frame: f32) -> Option<&mut Value> {
    let covers = |h: &&mut Value| h["hand"] == HANDS[hand] && at(h, "start", 0.) <= frame && at(h, "end", f32::INFINITY) >= frame;
    // Of two holds that meet at a frame, the first has ended.
    grip["holds"].as_array_mut()?.iter_mut().filter(covers).max_by(|a, b| at(a, "start", 0.).total_cmp(&at(b, "start", 0.)))
}

/// Makes sure that a hand holds the prop from now until a frame, which may be infinite.
fn hold_until(grip: &mut Value, now: &Now, hand: usize, until: f32, options: &Value) -> Result<(), String> {
    let end = until.is_finite().then_some(until);
    if holding(grip, hand, now.frame).is_some() && options.as_object().is_some_and(|o| !o.is_empty()) {
        return Err("this hand already holds the prop, so its approach, strength and grip point cannot change here".into());
    }
    let Some(found) = holding(grip, hand, now.frame) else { return hold(grip, now, hand, end, options) };
    if at(found, "end", f32::INFINITY) < until {
        match end {
            Some(end) => found["end"] = number(end),
            None => _ = found.as_object_mut().map(|h| h.remove("end")),
        }
    }
    Ok(())
}

/// Lets a hand touch the prop from now on. `until` is a frame, if it ends.
fn hold(grip: &mut Value, now: &Now, hand: usize, until: Option<f32>, options: &Value) -> Result<(), String> {
    if holding(grip, hand, now.frame).is_some() {
        return Err("this hand already holds the prop".into());
    }
    let mut hold = json!({"hand": HANDS[hand], "start": number(now.frame)});
    for (key, value) in options.as_object().into_iter().flatten() {
        hold[key] = value.clone();
    }
    if let Some(end) = until {
        hold["end"] = number(end);
    }
    entries(grip, "holds")?.push(hold);
    Ok(())
}

fn pick_up(grip: &mut Value, now: &Now, hand: usize, options: &Value) -> Result<(), String> {
    let next = match carrier(grip, now.frame) {
        Some((Some(_), ..)) => return Err("a hand already carries the prop. Use handoff".into()),
        Some((None, _, next)) => next,
        None => f32::INFINITY,
    };
    hold_until(grip, now, hand, next, options)?;
    carry(grip, now, now.frame, HANDS[hand], now.prop)
}

fn release(grip: &mut Value, now: &Now, hand: usize, frames: f32) -> Result<(), String> {
    let carried = carrier(grip, now.frame).filter(|c| c.0 == Some(hand));
    let hold = holding(grip, hand, now.frame).ok_or("this hand does not hold the prop")?;
    hold["end"] = number(now.frame);
    hold["release"] = number(frames);
    if let Some((_, from, _)) = carried {
        if from == now.frame {
            return Err("this hand takes the prop at this frame. Release it later".into());
        }
        carry(grip, now, now.frame, "world", now.prop)?;
    }
    Ok(())
}

/// The other hand holds on too, and the arm that carries the prop brings it there.
fn join(grip: &mut Value, now: &Now, hand: usize, until: Option<f32>, options: &Value) -> Result<(), String> {
    if !matches!(carrier(grip, now.frame), Some((Some(h), ..)) if h != hand) {
        return Err("the other hand does not carry the prop, so nothing lifts it".into());
    }
    let (meet, _) = lift(grip, now, 1 - hand, options)?;
    let mut options = options.clone();
    options["meet"] = meet;
    hold(grip, now, hand, until, &options)
}

/// The hand that has the prop lets go `overlap` frames later.
fn handoff(grip: &mut Value, now: &Now, overlap: f32, up: bool, options: &Value) -> Result<(), String> {
    let Some((Some(giver), from, next)) = carrier(grip, now.frame) else { return Err("no hand carries the prop".into()) };
    if from == now.frame {
        return Err("a hand takes the prop at this frame. Hand it over later".into());
    }
    let taker = 1 - giver;
    let up = up.then(|| lift(grip, now, giver, options)).transpose()?;
    hold_until(grip, now, taker, next, options)?;
    if let (Some((meet, _)), Some(hold)) = (&up, holding(grip, taker, now.frame)) {
        hold["meet"] = meet.clone();
    }
    if let Some(hold) = holding(grip, giver, now.frame) {
        hold["end"] = number(now.frame + overlap);
    }
    carry(grip, now, now.frame, HANDS[taker], up.as_ref().map_or(now.prop, |(_, place)| *place))?;
    if up.is_some()
        && let Some(key) = entries(grip, "carry")?.iter_mut().find(|k| at(k, "frame", 0.) == now.frame)
    {
        // The arm that takes it goes down as slowly as the other one came up.
        key["settle"] = number(at(options, "approach", 15.).max(10.));
    }
    Ok(())
}

fn reposition(grip: &mut Value, now: &Now, frames: f32, to: [[f32; 3]; 2]) -> Result<(), String> {
    if let Some((hand, _, next)) = carrier(grip, now.frame) {
        if hand.is_some() {
            return Err("a hand carries the prop, so it moves with the arm. Release it first".into());
        }
        if next <= now.frame + frames {
            return Err(format!("the prop already has a key at frame {next}"));
        }
    }
    if frames > 0. {
        carry(grip, now, now.frame, "world", now.prop)?;
    }
    carry(grip, now, now.frame + frames, "world", to)
}

/// What happens to a prop at a frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Move {
    PickUp { hand: usize },
    Hold { hand: usize, frames: Option<f32>, lift: bool },
    Reposition { position: [f32; 3], rotation: Option<[f32; 3]>, frames: f32 },
    Release { hand: usize, frames: f32 },
    Handoff { overlap: f32, lift: bool },
}

/// How a new hold is made. What is not set comes from the grip.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Touch {
    pub approach: Option<f32>,
    pub release: Option<f32>,
    pub strength: Option<f32>,
    pub point: Option<[f32; 3]>,
}

impl Touch {
    fn options(&self) -> Value {
        let mut out = Map::new();
        for (key, value) in [("approach", self.approach), ("release", self.release), ("strength", self.strength)] {
            out.extend(value.map(|v| (key.to_owned(), number(v))));
        }
        out.extend(self.point.map(|p| ("point".to_owned(), numbers(p))));
        out.into()
    }
}

/// Writes a move into the `grip` of a score, or says why it cannot be. Then nothing has changed.
pub(in crate::performance) fn apply(grip: &mut Value, frame: f32, what: &Move, touch: Touch, stand: &Stand) -> Result<(), String> {
    let now = Now::new(frame, stand)?;
    let options = touch.options();
    let frames = |v: f32| if (0. ..1e6).contains(&v) { Ok(v.round()) } else { Err("frames must be 0 or more".to_owned()) };
    let mut new = grip.clone();
    let g = &mut new;
    match what {
        Move::PickUp { hand } => pick_up(g, &now, *hand, &options),
        Move::Hold { hand, frames: long, lift } => {
            let until = long.map(frames).transpose()?.map(|n| frame + n);
            if *lift { join(g, &now, *hand, until, &options) } else { hold(g, &now, *hand, until, &options) }
        }
        Move::Reposition { position, rotation, frames: long } => reposition(g, &now, frames(*long)?, [*position, rotation.unwrap_or(now.prop[1])]),
        Move::Release { hand, frames: long } => release(g, &now, *hand, frames(*long)?),
        Move::Handoff { overlap, lift } => handoff(g, &now, frames(*overlap)?, *lift, &options),
    }?;
    Grip::parse(&new)?;
    *grip = new;
    Ok(())
}

/// A box of a prop: half of its size and its middle, in metres from the position of the prop.
pub type Block = ([f32; 3], [f32; 3]);

/// Bars up to this half width are gripped palm first.
const BAR: f32 = 0.03;

/// How a prop lies before a hand takes it. With these turns, no wrist of the four bodies that were measured passes its limits.
fn lying(half: [f32; 3]) -> Quat {
    let mut order = [0, 1, 2];
    order.sort_by(|a, b| half[*b].total_cmp(&half[*a]));
    let [long, wide, thin] = order;
    let turned = |x: f32, y: f32, z: f32| {
        // The long side along Z and the thin one along Y.
        let (z_axis, y_axis) = (Vec3::AXES[long], Vec3::AXES[thin]);
        let from = Quat::from_mat3(&Mat3::from_cols(y_axis.cross(z_axis), y_axis, z_axis));
        Quat::from_euler(EulerRot::XYZ, x.to_radians(), y.to_radians(), z.to_radians()) * from.inverse()
    };
    if half[wide] <= BAR && half[long] > half[wide] * 2. {
        // Across the actor, and a little towards the hand.
        turned(15., 75., 0.)
    } else if half[thin] < half[wide] * 0.4 {
        // Flat on its upper side, like a phone on its screen, because a hand comes from above.
        turned(-30., -30., 180.)
    } else {
        Quat::IDENTITY
    }
}

/// A grip for a prop that lies in front of the actor, with the middle of its first block at `at`, in the actor's frame. The left hand
/// gets the left half of a bar. `scale` is the size of the actor, which places in its frame grow with.
pub fn lying_grip(path: &str, blocks: &[Block], at: Vec3, scale: f32) -> Result<Value, String> {
    let (half, middle) = *blocks.first().ok_or("the prop has no mesh to hold")?;
    let long = (0..3).max_by(|a, b| half[*a].total_cmp(&half[*b])).unwrap_or(0);
    // Two hands need about 9 cm each, and more room looks better.
    let apart = (half[long] - 0.045).max(half[long] * 0.3).min(0.1);
    let (middle, turn) = (Vec3::from(middle), lying(half));
    let point = |to: f32| numbers((middle + Vec3::AXES[long] * apart * to).to_array());
    let shapes: Vec<_> = blocks.iter().map(|(half, at)| json!({"type": "box", "half": numbers(*half), "position": numbers(*at)})).collect();
    let grip = json!({"path": path, "shapes": shapes, "position": numbers((at - turn * middle / scale).to_array()), "rotation": numbers(degrees(turn)),
        "L": point(1.), "R": point(-1.)});
    Grip::parse(&grip)?;
    Ok(grip)
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = r#"{"path": "props/test.glb", "half": [0.015, 0.015, 0.2], "L": [0, 0, 0.1], "R": [0, 0, -0.1], "position": [0, 1, 0.3]}"#;

    fn start() -> Value {
        serde_json::from_str(START).unwrap()
    }
    fn stand(x: f32) -> Stand {
        Stand { prop: Some(([x, 1., 0.], Quat::from_rotation_y(PI / 2.).to_array())), arms: None }
    }
    fn run(grip: &mut Value, frame: f32, what: Move, touch: Touch) -> Result<(), String> {
        apply(grip, frame, &what, touch, &stand(frame))
    }
    #[track_caller]
    fn refused(grip: &mut Value, frame: f32, what: Move, touch: Touch, reason: &str) {
        let before = grip.clone();
        let found = run(grip, frame, what, touch).unwrap_err();
        assert!(found.contains(reason), "{found}");
        assert_eq!(*grip, before);
    }

    /// The same sequence as Il Teatrino's test, with the same holds and keys as a result.
    #[test]
    fn commands_write_a_grip_that_plays() {
        let (mut g, none) = (start(), Touch::default());
        let handoff = Move::Handoff { overlap: 5., lift: false };
        refused(&mut g, 10., Move::Release { hand: 1, frames: 10. }, none, "does not hold");
        refused(&mut g, 10., handoff.clone(), none, "no hand carries");
        run(&mut g, 5., Move::Reposition { position: [2., 1., 0.], rotation: Some([0.; 3]), frames: 10. }, none).unwrap();
        run(&mut g, 30., Move::PickUp { hand: 1 }, Touch { approach: Some(12.), strength: Some(0.8), ..none }).unwrap();
        refused(&mut g, 40., Move::PickUp { hand: 0 }, none, "already carries");
        refused(&mut g, 40., Move::Reposition { position: [0.; 3], rotation: None, frames: 10. }, none, "Release it first");
        refused(&mut g, 30., Move::Release { hand: 1, frames: 10. }, none, "at this frame");
        run(&mut g, 60., handoff.clone(), none).unwrap();
        run(&mut g, 90., Move::Release { hand: 0, frames: 8. }, none).unwrap();
        // The right hand is free again after its release.
        let point = Touch { point: Some([0., 0., 0.15]), ..none };
        run(&mut g, 100., Move::Hold { hand: 1, frames: Some(10.), lift: false }, point).unwrap();
        refused(&mut g, 115., Move::Hold { hand: 1, frames: None, lift: false }, none, "overlap");
        let keys: Vec<_> = g["carry"].as_array().unwrap().iter().map(|k| (at(k, "frame", -1.), k["by"].as_str().unwrap().to_owned())).collect();
        assert_eq!(keys, [(0., "world"), (5., "world"), (15., "world"), (30., "R"), (60., "L"), (90., "world")].map(|(f, by)| (f, by.to_owned())));
        assert_eq!(g["carry"][3], json!({"frame": 30.0, "by": "R", "position": [30.0, 1.0, 0.0], "rotation": [0.0, 90.0, 0.0]}));
        let holds = json!([{"hand": "R", "start": 30.0, "end": 65.0, "approach": 12.0, "strength": 0.8}, {"hand": "L", "start": 60.0, "end": 90.0, "release": 8.0},
            {"hand": "R", "start": 100.0, "end": 110.0, "point": [0.0, 0.0, 0.15]}]);
        assert_eq!(g["holds"], holds);
        // A hand that already holds on keeps doing so while it carries the prop.
        let mut g = start();
        run(&mut g, 20., Move::Hold { hand: 1, frames: Some(30.), lift: false }, none).unwrap();
        run(&mut g, 30., Move::PickUp { hand: 1 }, none).unwrap();
        run(&mut g, 60., Move::Hold { hand: 0, frames: Some(5.), lift: false }, none).unwrap();
        run(&mut g, 62., handoff, none).unwrap();
        assert_eq!(g["holds"], json!([{"hand": "R", "start": 20.0, "end": 67.0}, {"hand": "L", "start": 60.0}]));
        // Where two holds meet, the second one counts, in any order.
        let mut g = json!({"holds": [{"hand": "L", "start": 20}, {"hand": "L", "start": 0, "end": 20}]});
        assert_eq!(holding(&mut g, 0, 20.).unwrap()["start"], 20);
        assert!(apply(&mut start(), 5., &Move::PickUp { hand: 0 }, none, &Stand::default()).unwrap_err().contains("no prop"));
    }

    #[test]
    fn a_lifted_prop_lies_across_the_chest() {
        let mut grip = start();
        grip["holds"] = json!([{"hand": "R", "start": 10}]);
        grip["carry"] = json!([{"frame": 0, "by": "world", "position": [0, 1, 0.3]}, {"frame": 10, "by": "R"}]);
        // The hand holds it in any direction, and the actor stands turned somewhere else and is larger.
        for (prop, scale) in [([0.3, 1.2, 0.1], 1.), ([0., -1.4, 2.], 1.5), ([0., 0., 0.], 1.)] {
            let actor = Pose { at: Vec3::new(3., 0., -2.), turn: Quat::from_rotation_y(1.) };
            let turns = [Quat::from_euler(EulerRot::XYZ, prop[0], prop[1], prop[2]); 2];
            let now = Now { frame: 40., prop: [[9.; 3]; 2], front: Some(Front { actor, scale, middle: Vec3::new(0., 1.2, 0.3), arm: 0.5, turns }) };
            let mut handed = grip.clone();
            handoff(&mut handed, &now, 5., true, &json!({"approach": 20})).unwrap();
            let meet = &handed["holds"][1]["meet"];
            let read = |v: &Value| vector(v).unwrap();
            let turn = |v: &Value| super::super::turn(v).unwrap();
            let points = [0.1, -0.1].map(|z| read(&meet["position"]) + turn(&meet["rotation"]) * Vec3::Z * z);
            assert!(points[0].distance(Vec3::new(0.1 * points[0].x.signum(), 1.2, 0.3)) < 1e-3 && points[0].x * points[1].x < 0., "{points:?}");
            // The key says the same in the scene, and the arm has the approach to go down again.
            let key = handed["carry"].as_array().unwrap().last().unwrap();
            assert!(read(&key["position"]).distance(actor.point(read(&meet["position"]) * scale)) < 1e-3);
            assert!(turn(&key["rotation"]).angle_between(actor.turn * turn(&meet["rotation"])) < 1e-3);
            assert_eq!((at(key, "frame", 0.), at(key, "settle", 0.)), (40., 20.));
            assert!(Grip::parse(&handed).is_ok());

            let mut joined = grip.clone();
            join(&mut joined, &now, 0, Some(60.), &json!({})).unwrap();
            assert_eq!((&joined["holds"][1]["meet"], joined["carry"].as_array().unwrap().len()), (meet, 2));
            // Hands that already meet in front hand it over right there, and others come up for it.
            for (mut grip, same) in [(joined, true), (grip.clone(), false)] {
                if !same {
                    hold(&mut grip, &now, 0, None, &json!({})).unwrap();
                }
                let mut later = Now { frame: 50., prop: now.prop, front: now.front.clone() };
                // The chest has moved since they met.
                later.front.as_mut().unwrap().middle.y += if same { 0.1 } else { 0. };
                handoff(&mut grip, &later, 5., true, &json!({})).unwrap();
                assert_eq!((&grip["holds"][1]["meet"], at(&grip["holds"][1], "start", 0.)), (meet, 40.));
                assert!(handoff(&mut grip.clone(), &later, 5., true, &json!({"strength": 1})).is_err());
            }
            // The hand that carries it cannot join itself, and nobody lifts a prop that lies somewhere.
            for (hand, frame) in [(1, 40.), (0, 5.)] {
                let now = Now { frame, prop: now.prop, front: None };
                assert!(join(&mut grip.clone(), &now, hand, None, &json!({})).unwrap_err().contains("does not carry"));
            }
        }
    }

    #[test]
    fn a_new_prop_has_a_point_for_each_hand() {
        let bar = lying_grip("props/a.glb", &[([0.015, 0.015, 0.18], [0., 0., 0.05])], Vec3::new(0., 1., 0.4), 1.).unwrap();
        assert_eq!((&bar["L"], &bar["R"]), (&json!([0.0, 0.0, 0.15]), &json!([0.0, 0.0, -0.05])));
        let turn = super::super::turn(&bar["rotation"]).unwrap();
        assert!((vector(&bar["position"]).unwrap() + turn * Vec3::Z * 0.05).distance(Vec3::new(0., 1., 0.4)) < 1e-3);
        let phone = lying_grip("props/a.glb", &[([0.035, 0.004, 0.075], [0.; 3])], Vec3::ZERO, 1.).unwrap();
        let turn = super::super::turn(&phone["rotation"]).unwrap();
        assert!(turn.angle_between(super::super::turn(&json!([-30, -30, 180])).unwrap()) < 1e-3);
        assert!(lying_grip("props/a.glb", &[], Vec3::ZERO, 1.).is_err());
        // The place grows with the actor and the prop does not, and still the middle of the prop is where it should be.
        let grip = lying_grip("props/a.glb", &[([0.2; 3], [0., 0.5, 0.])], Vec3::Y, 2.).unwrap();
        let lies = Grip::parse(&grip).unwrap().for_size(2.);
        assert!((lies.pose.at + lies.pose.turn * Vec3::Y * 0.5).distance(Vec3::Y * 2.) < 1e-3);
    }

    #[test]
    fn hands_of_every_size_meet_in_front_of_the_chest() {
        for scale in [1., 2.] {
            let front =
                Front { actor: Pose { at: Vec3::ZERO, turn: Quat::IDENTITY }, scale, middle: Vec3::new(0., 1.2, 0.3), arm: 0.5, turns: [Quat::IDENTITY; 2] };
            let points = [Vec3::X * 0.3, Vec3::X * 0.1];
            let to = front.meet(0, points);
            let hands = points.map(|p| to.at * scale + to.turn * p);
            assert!(((hands[0] + hands[1]) / 2.).distance(front.middle * scale) < 1e-4, "{hands:?}");
        }
    }
}
