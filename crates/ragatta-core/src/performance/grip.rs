//! Which prop an actor holds, where its hands go on it, and what carries it. Grip points are in metres from the middle of the
//! prop's placement.
use super::num;
use crate::hold::{Key, Pose};
use crate::{Carry, Hold, Part, Phase, Shape, Solid};
use glam::{EulerRot, Quat, Vec3};
use serde_json::Value;
use std::f32::consts::PI;

pub mod edit;
mod plan;

pub use plan::{Bar, Carrier, Plan};

#[derive(Clone, Debug)]
pub struct Grip {
    /// The prop in the frame of the actor, or in the hand that drives it.
    pose: Pose,
    /// Whether the document has a rotation. The hand that drives a prop keeps it.
    turned: bool,
    /// The hand that has the prop the whole time.
    driver: Option<usize>,
    shape: Shape,
    /// A plain box counts as centred on every grip point, as if it went on in both directions.
    plain: bool,
    /// One for each hold, or one for each hand without holds.
    places: Vec<Place>,
    timing: Option<Timing>,
}

#[derive(Clone, Copy, Debug)]
struct Place {
    hand: usize,
    point: Vec3,
    /// Where the arm that carries the prop brings it for this hand, in the actor's frame.
    meet: Option<Pose>,
}

#[derive(Clone, Debug)]
struct Timing {
    holds: Vec<Hold>,
    carry: Option<Carry>,
}

fn vector(v: &Value) -> Option<Vec3> {
    serde_json::from_value(v.clone()).ok().map(Vec3::from_array).filter(|p| p.is_finite())
}

/// A field that may be missing, but not wrong.
fn field<T>(v: &Value, key: &str, default: T, read: impl Fn(&Value) -> Option<T>) -> Result<T, String> {
    v.get(key).map_or(Ok(default), |v| read(v).ok_or_else(|| format!("{key} is not valid")))
}

fn turn(v: &Value) -> Option<Quat> {
    let [x, y, z] = (vector(v)? * PI / 180.).to_array();
    // Large numbers overflow on the way.
    Some(Quat::from_euler(EulerRot::XYZ, x, y, z)).filter(|q| q.is_finite())
}

fn side(v: &Value) -> Option<usize> {
    super::gestures::HANDS.iter().position(|h| v == h)
}

fn list<'a>(v: &'a Value, key: &str) -> Result<Option<&'a Vec<Value>>, String> {
    v.get(key).map(|v| v.as_array().filter(|a| !a.is_empty()).ok_or_else(|| format!("{key} is not a list with entries"))).transpose()
}

fn part(v: &Value) -> Option<Part> {
    let size = |key: &str| num(v.get(key)?);
    let solid = match v["type"].as_str()? {
        "box" => Solid::Box { half: vector(&v["half"])? },
        "cylinder" => Solid::Cylinder { radius: size("radius")?, half: size("length")? / 2. },
        "capsule" => Solid::Capsule { radius: size("radius")?, half: size("length")? / 2. },
        "sphere" => Solid::Sphere { radius: size("radius")? },
        _ => return None,
    };
    Some(Part { solid, at: field(v, "position", Vec3::ZERO, vector).ok()?, turn: field(v, "rotation", Quat::IDENTITY, turn).ok()? })
}

/// A place in front of the actor, in the actor's frame.
fn meet(v: &Value) -> Option<Pose> {
    v.as_object().filter(|v| v.keys().all(|k| k == "position" || k == "rotation"))?;
    Some(Pose { at: vector(v.get("position")?)?, turn: field(v, "rotation", Quat::IDENTITY, turn).ok()? })
}

fn timing(v: &Value, points: [Option<Vec3>; 2]) -> Result<Option<(Timing, Vec<Place>)>, String> {
    let (holds, carry) = (list(v, "holds")?, list(v, "carry")?);
    if holds.is_none() && carry.is_none() {
        return Ok(None);
    }
    let mut read = vec![];
    for (i, h) in holds.into_iter().flatten().enumerate() {
        let at = |e: String| format!("hold {i}: {e}");
        let hand = side(&h["hand"]).ok_or_else(|| at("hand must be L or R".into()))?;
        let frames = |key: &str, default: f32| field(h, key, default, |v| num(v).filter(|v| *v >= 0.)).map_err(at);
        let hold = Hold {
            hand,
            start: frames("start", 0.)?,
            end: frames("end", f32::INFINITY)?,
            approach: frames("approach", 15.)?,
            release: frames("release", 10.)?,
            strength: frames("strength", 1.)?,
        };
        if hold.end < hold.start || hold.strength > 1. {
            return Err(at("it ends before it starts, or its strength is above 1".into()));
        }
        let point = field(h, "point", points[hand], |v| vector(v).map(Some)).map_err(at)?;
        let meet = field(h, "meet", None, |v| meet(v).map(Some)).map_err(at)?;
        read.push((hold, Place { hand, point: point.ok_or_else(|| at("this hand has no grip point".into()))?, meet }));
    }
    read.sort_by(|a, b| a.0.start.total_cmp(&b.0.start));
    for (i, name) in ["left", "right"].into_iter().enumerate() {
        let spans: Vec<_> = read.iter().filter(|(h, _)| h.hand == i).map(|(h, _)| h.span()).collect();
        if spans.windows(2).any(|w| w[1].0 < w[0].1) {
            return Err(format!("two holds of the {name} hand overlap, with their approach and release"));
        }
    }
    let (holds, places): (Vec<_>, Vec<_>) = read.into_iter().unzip();
    let mut keys = vec![];
    for (i, k) in carry.into_iter().flatten().enumerate() {
        let at = |e: String| format!("carry key {i}: {e}");
        let hand = match k["by"].as_str() {
            Some("world") => None,
            _ => Some(side(&k["by"]).ok_or_else(|| at("by must be world, L or R".into()))?),
        };
        let pose = field(k, "position", None, |v| vector(v).map(Some)).map_err(at)?;
        let turn = field(k, "rotation", Quat::IDENTITY, turn).map_err(at)?;
        let frame = num(&k["frame"]).ok_or_else(|| at("frame is missing".into()))?;
        keys.push(Key { frame, hand, pose: pose.map(|at| Pose { at, turn }), settle: field(k, "settle", 10., num).map_err(at)? });
    }
    let carry = (!keys.is_empty()).then(|| Carry::new(keys, &holds)).transpose()?;
    Ok(Some((Timing { holds, carry }, places)))
}

impl Grip {
    /// Read the `grip` of a score, or say what is wrong with it.
    pub fn parse(v: &Value) -> Result<Self, String> {
        v["path"].as_str().filter(|p| super::is_model(p)).ok_or("path must name a model in the project")?;
        let points = [field(v, "L", None, |v| vector(v).map(Some))?, field(v, "R", None, |v| vector(v).map(Some))?];
        let driver = field(v, "driver", None, |v| if v == "actor" { Some(None) } else { side(v).map(Some) })?;
        if driver.is_some_and(|i| points[i].is_none()) {
            return Err("the hand that drives the prop has no grip point".into());
        }
        let (shape, plain) = match (v.get("half"), list(v, "shapes")?) {
            (Some(half), None) => (vector(half).and_then(Shape::cuboid).ok_or("half is not valid")?, true),
            (None, Some(parts)) => {
                let parts = parts.iter().enumerate().map(|(i, p)| part(p).ok_or(format!("shape {i} is not valid"))).collect::<Result<_, _>>()?;
                (Shape::new(parts).ok_or("a shape has no size, or a capsule is shorter than it is wide")?, false)
            }
            _ => return Err("the prop needs either half or shapes".into()),
        };
        if v.get("meet").is_some() {
            return Err("meet belongs to a hold".into());
        }
        let (timing, places) = match timing(v, points)? {
            Some(_) if driver.is_some() => return Err("a prop with holds or carry cannot have a driver".into()),
            Some((timing, places)) => (Some(timing), places),
            None => (None, points.iter().enumerate().filter_map(|(hand, p)| p.map(|point| Place { hand, point, meet: None })).collect()),
        };
        if places.is_empty() && timing.is_none() {
            return Err("no hand has a grip point".into());
        }
        // A carried prop starts at its first key instead.
        let at = match v.get("position") {
            None if timing.as_ref().is_some_and(|t| t.carry.is_some()) => Vec3::ZERO,
            position => position.and_then(vector).ok_or("position is not valid")?,
        };
        Ok(Self {
            pose: Pose { at, turn: field(v, "rotation", Quat::IDENTITY, turn)? },
            turned: v.get("rotation").is_some(),
            driver,
            shape,
            plain,
            places,
            timing,
        })
    }

    /// The same grip for an actor of another size: places that count from the actor move, and the prop keeps its size.
    pub fn for_size(mut self, scale: f32) -> Self {
        self.pose.at *= scale;
        self.places.iter_mut().filter_map(|p| p.meet.as_mut()).for_each(|m| m.at *= scale);
        self
    }

    /// The middle of the prop's shapes, in the frame of the prop.
    pub fn middle(&self) -> Vec3 {
        self.shape.middle()
    }

    /// Whether this hand ever holds the prop.
    pub fn has(&self, hand: usize) -> bool {
        self.places.iter().any(|p| p.hand == hand)
    }

    /// Whether holds say when the hands move, instead of tracks.
    pub fn timed(&self) -> bool {
        self.timing.is_some()
    }

    /// The hand of a place.
    pub fn hand_of(&self, k: usize) -> usize {
        self.places[k].hand
    }

    /// The place that a hand has at a frame. Of two holds that meet there, the first has ended.
    fn place(&self, hand: usize, frame: f32) -> Option<usize> {
        match &self.timing {
            Some(t) => t.holds.iter().rposition(|h| h.hand == hand && (h.span().0..=h.span().1).contains(&frame)),
            None => self.places.iter().position(|p| p.hand == hand),
        }
    }
}

impl super::Score {
    /// How far a hand is in its grip. `closeL` and `closeR` close the digits less than the hand reaches.
    pub fn grip_phase(&self, hand: usize, frame: f32) -> Phase {
        let Some(g) = self.grip.as_ref().filter(|g| g.has(hand)) else { return Phase::default() };
        let track = |name: &str| format!("{name}{}", super::gestures::HANDS[hand]);
        let close = Some(track("close")).filter(|k| self.has(k)).map(|k| self.get(&k, frame).clamp(0., 1.));
        if let Some(timing) = &g.timing {
            let mut phase = g.place(hand, frame).map(|k| timing.holds[k].phase(frame)).unwrap_or_default();
            let close = close.unwrap_or(1.);
            phase.oppose *= close;
            phase.close *= close;
            return phase;
        }
        let grip = self.get(&track("grip"), frame).clamp(0., 1.);
        Phase::even(grip, close.unwrap_or(grip))
    }
}

#[cfg(test)]
mod tests;
