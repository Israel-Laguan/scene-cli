//! The `look`, `eyes` and `gaze` of a score: what an actor looks at, how far each eye turns, and how the head follows.
use super::{Now, Score, num};
use crate::channels::{BLINK, base};
use crate::gaze::{EyeLimits, Moment, blend, direction, turn_of, turned, weights};
use glam::{Quat, Vec2, Vec3};
use serde_json::Value;
use std::f32::consts::PI;

/// Tracks that move one eye: sideways and up, for the left and the right eye.
pub const TRACKS: [[&str; 2]; 2] = [["gazeXL", "gazeYL"], ["gazeXR", "gazeYR"]];
/// Fields of `eyes`. All but the last are in degrees.
const LIMITS: [&str; 5] = ["in", "out", "up", "down", "converge"];

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// Back to straight ahead, with the head as the pose has it.
    None,
    Camera,
    Point(Vec3),
    /// Between the eyes of an actor.
    Eyes(String),
    /// The prop that an actor holds, or that this actor holds.
    Prop(Option<String>),
    /// Any object with this name. An actor's head.
    Object(String),
}

impl Target {
    fn read(v: &Value) -> Option<Self> {
        match v {
            Value::String(name) => match name.as_str() {
                "none" => Some(Self::None),
                "camera" => Some(Self::Camera),
                "prop" => Some(Self::Prop(None)),
                _ => None,
            },
            Value::Object(o) if o.len() == 1 => {
                let (kind, name) = o.iter().next()?;
                let name = name.as_str().filter(|n| !n.is_empty())?.to_owned();
                match kind.as_str() {
                    "eyes" => Some(Self::Eyes(name)),
                    "prop" => Some(Self::Prop(Some(name))),
                    "object" => Some(Self::Object(name)),
                    _ => None,
                }
            }
            _ => serde_json::from_value(v.clone()).ok().map(Vec3::from_array).filter(|p| p.is_finite()).map(Self::Point),
        }
    }

    /// A target of the older `gaze` field.
    pub(super) fn old(v: &Value) -> Option<Self> {
        match v.as_str() {
            Some("camera") => Some(Self::Camera),
            Some(name) => Some(Self::Object(name.to_owned())),
            None => Self::read(v).filter(|t| matches!(t, Self::Point(_))),
        }
    }

    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Eyes(name) | Self::Prop(Some(name)) | Self::Object(name) => Some(name),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gaze {
    pub limits: EyeLimits,
    pub looks: Vec<(Moment, Target)>,
}

impl Gaze {
    /// Read `look` and `eyes`, or say what is wrong with them. `eyes` also applies to the older `gaze`.
    pub(super) fn parse(look: Option<&Value>, eyes: Option<&Value>, gaze: Option<Target>) -> Result<Self, String> {
        let mut out = Self::default();
        if let Some(eyes) = eyes {
            let all = eyes.as_object().ok_or("eyes is not an object")?;
            if let Some(k) = all.keys().find(|k| !LIMITS.contains(&k.as_str())) {
                return Err(format!("eyes has no {k}. Use {}", LIMITS.join(", ")));
            }
            let l = &mut out.limits;
            for (key, to) in LIMITS.into_iter().zip([&mut l.inward, &mut l.outward, &mut l.up, &mut l.down, &mut l.converge]) {
                let Some(v) = all.get(key) else { continue };
                let most = if key == "converge" { 1. } else { 60. };
                let v = num(v).filter(|v| (0. ..=most).contains(v)).ok_or_else(|| format!("{key} must be from 0 to {most}"))?;
                *to = if key == "converge" { v } else { v.to_radians() };
            }
        }
        if let Some(target) = gaze {
            if look.is_some() {
                return Err("look replaces gaze, so a performance cannot have both".into());
            }
            out.looks.push((Moment { frame: 0., ease: 0., head: 0., follow: 0. }, target));
        }
        let keys = look.map(|v| v.as_array().filter(|a| !a.is_empty()).ok_or("look is not a list with entries")).transpose()?;
        for (i, key) in keys.into_iter().flatten().enumerate() {
            let at = |e: &str| format!("look {i}: {e}");
            let frame = num(&key["frame"]).filter(|f| *f >= 0.).ok_or_else(|| at("frame is missing"))?;
            let since = out.looks.last().map_or(f32::MAX, |(m, _)| frame - m.frame);
            if since <= 0. {
                return Err(at("frames must increase"));
            }
            let field = |name: &str, default: f32, most: f32| match key.get(name) {
                None => Ok(default),
                Some(v) => num(v).filter(|v| (0. ..=most).contains(v)).ok_or_else(|| at(&format!("{name} is not valid"))),
            };
            let (ease, head, follow) = (field("ease", 4., f32::MAX)?.min(since), field("head", 0.5, 1.)?, field("follow", 10., f32::MAX)?);
            let target = Target::read(&key["at"]).ok_or_else(|| at("at must be camera, prop, none, a point, or eyes, prop or object with a name"))?;
            out.looks.push((Moment { frame, ease, head, follow }, target));
        }
        Ok(out)
    }

    /// The looks that count at a frame, each with the progress of the eyes and the head. What a finished look replaced does not.
    fn now(&self, frame: f32) -> impl Iterator<Item = ([f32; 2], &Moment, &Target)> {
        let first = self.looks.iter().rposition(|(m, _)| m.progress(frame) == [1.; 2]).unwrap_or(0);
        self.looks[first..].iter().map(move |(m, target)| (m.progress(frame), m, target)).filter(|(progress, ..)| progress[0] > 0.)
    }

    /// How far the head turns at a frame, towards the actor's left and up in radians. `see` gives the direction from the head to a
    /// target, seen from the head. `free` is the part of the turn that no constraint has taken.
    pub fn head(&self, frame: f32, free: f32, see: impl Fn(&Target) -> Option<Vec3>) -> Vec2 {
        blend(self.now(frame).map(|(progress, moment, target)| (progress[1], see(target).map(|to| self.limits.head(to, moment.head * free)))))
    }
}

/// The turn of a head for such angles, in its own frame.
pub fn head_turn(angles: Vec2) -> Quat {
    Quat::from_euler(glam::EulerRot::YXZ, angles.x, -angles.y, 0.)
}

impl Score {
    /// Where each eye looks at a moment, seen from the head. `see` gives the direction from the left and the right eye to a target.
    /// None if the score leaves the eyes alone.
    pub fn eye_goals(&self, now: Now, see: impl Fn(&Target) -> Option<[Vec3; 2]>) -> Option<[Vec3; 2]> {
        let gaze = self.aims()?;
        let mut looks = [vec![], vec![]];
        for (progress, _, target) in gaze.now(now.frame) {
            let to = see(target).map(|seen| gaze.limits.aim(seen));
            for i in 0..2 {
                looks[i].push((progress[0], to.map(|to| to[i])));
            }
        }
        let shared = Vec2::new(self.get("gazeX", now.frame) + self.saccade(now), self.get("gazeY", now.frame));
        Some([0, 1].map(|i| {
            let own = shared + Vec2::from_array(TRACKS[i].map(|k| self.get(k, now.frame)));
            let at = blend(std::mem::take(&mut looks[i])) + gaze.limits.part(i, own.clamp(Vec2::NEG_ONE, Vec2::ONE));
            direction(gaze.limits.clamp(i, at))
        }))
    }

    /// The lids for these goals, and the eyes that a track for one of their shapes has taken.
    pub fn lids(&self, eyes: &[EyeShapes; 2], goals: [Vec3; 2]) -> Lids {
        let keyed = ["Left", "Right"].map(|side| self.curves.keys().any(|k| k.starts_with("EyeLook") && (base(k) == k || k.ends_with(side))));
        Lids { keyed, lower: [0, 1].map(|i| if eyes[i].lid && !keyed[i] { (LID * -goals[i].y).clamp(0., 1.) } else { 0. }) }
    }
}

/// The part of its range that each eye uses for the older gaze, sideways and up. `delta` is the way from each eye to the target,
/// seen from the head joint.
pub fn old_aim(delta: [Vec3; 2]) -> [Vec2; 2] {
    delta.map(|d| {
        let depth = d.z.max(0.35);
        Vec2::new(d.x.atan2(depth) / 0.55, d.y.atan2(depth) / 0.4).clamp(Vec2::splat(-0.85), Vec2::splat(0.85))
    })
}

/// How far the lids close for an eye that looks straight down. Without it, the top of the eyeball shows.
const LID: f32 = 1.2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lids {
    /// A track for an eye's own shapes takes over that eye.
    pub keyed: [bool; 2],
    pub(super) lower: [f32; 2],
}

/// A shape that turns an eye.
#[derive(Clone, Debug, PartialEq)]
struct Shape {
    channel: String,
    /// How it changes the direction of the eye.
    turn: Vec3,
    /// It also turns the other eye.
    both: bool,
}

/// The shapes that turn one eye: to the left, to the right, up and down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EyeShapes {
    shapes: [Option<Shape>; 4],
    /// The eyeball hangs on its joint, so the joint can turn it further than the shapes.
    jointed: bool,
    /// The shape that looks down leaves the upper lid where it is, so a blink has to lower it.
    lid: bool,
}

/// An eyeball in one mesh: how its joint at rest turns the mesh, and the vertices that follow only that joint.
pub type Ball = (Quat, Vec<(usize, Vec3)>);

/// One mesh of a face.
pub struct Part<'a> {
    pub channels: &'a [String],
    pub vertices: usize,
    /// How far a shape moves a vertex.
    pub moves: &'a dyn Fn(usize, usize) -> Vec3,
    pub balls: [Option<Ball>; 2],
}

/// Measure how far the shapes of a face turn each eye. Models differ, and none turns as far as its name promises. `joints` says
/// which eyes have one.
pub fn measure(parts: &[Part], joints: [bool; 2]) -> [EyeShapes; 2] {
    let has = |channel: &str| parts.iter().any(|p| p.channels.iter().any(|n| n == channel));
    let names =
        [["EyeLookOutLeft", "EyeLookInLeft", "EyeLookUpLeft", "EyeLookDownLeft"], ["EyeLookInRight", "EyeLookOutRight", "EyeLookUpRight", "EyeLookDownRight"]];
    let both = ["EyeLookLeft", "EyeLookRight", "EyeLookUp", "EyeLookDown"];
    // The reference heads turn this far. Only for faces without an eyeball that can be measured.
    let usual = [Vec2::new(20., 0.), Vec2::new(-20., 0.), Vec2::new(0., 8.), Vec2::new(0., -10.)].map(|a| direction(a * (PI / 180.)) - Vec3::Z);
    [0, 1].map(|eye| {
        let balls: Vec<_> = parts.iter().filter_map(|p| Some((p, p.balls[eye].as_ref()?))).collect();
        let shapes = [0, 1, 2, 3].map(|k| {
            let own = names[eye][k];
            let channel = if has(own) { own } else { Some(both[k]).filter(|n| has(n))? };
            let measured = balls.iter().find_map(|(part, (turn, ball))| {
                let index = part.channels.iter().position(|n| n == channel)?;
                let vertices: Vec<_> = ball.iter().map(|(v, at)| [*at, (part.moves)(index, *v)]).collect();
                turn_of(&vertices, turn.inverse() * Vec3::Z).map(|change| *turn * change)
            });
            Some(Shape { channel: channel.to_owned(), turn: measured.unwrap_or(usual[k]), both: channel != own })
        });
        // The lid is what a blink moves most. The first number is how far, the second how far the shape that looks down moves it.
        let lids = parts.iter().filter_map(|part| {
            let at = |channel: &str| part.channels.iter().position(|n| n == channel);
            let (blink, down) = (at(BLINK[eye]).or_else(|| at("EyeBlink"))?, at(&shapes[3].as_ref()?.channel)?);
            let size = |shape: usize, v: usize| (part.moves)(shape, v).length();
            let most = (0..part.vertices).max_by(|a, b| size(blink, *a).total_cmp(&size(blink, *b)))?;
            Some([size(blink, most), size(down, most)])
        });
        let lid = lids.max_by(|a, b| a[0].total_cmp(&b[0])).is_some_and(|[blink, down]| down < blink / 5.);
        // Without shapes only the joint is left, whatever hangs on it.
        EyeShapes { lid, jointed: joints[eye] && (!balls.is_empty() || shapes.iter().all(Option::is_none)), shapes }
    })
}

impl EyeShapes {
    /// The channels and the weights that come closest to a direction. In the order side and up.
    fn towards(&self, goal: Vec3) -> [Option<(&Shape, f32)>; 2] {
        let used = [&self.shapes[usize::from(goal.x < 0.)], &self.shapes[2 + usize::from(goal.y < 0.)]];
        let found = weights(used.map(|s| s.as_ref().map(|s| s.turn)), goal);
        [0, 1].map(|i| Some((used[i].as_ref()?, found[i])))
    }
}

/// Weights for all shapes of both eyes, and the rest of the way for each eye joint, seen from the head.
pub fn pose(eyes: &[EyeShapes; 2], goals: [Vec3; 2]) -> (Vec<(&str, f32)>, [Option<Quat>; 2]) {
    let mut found = [0, 1].map(|i| eyes[i].towards(goals[i]));
    let mean = (goals[0] + goals[1]).normalize_or(Vec3::Z);
    for k in 0..2 {
        // A shape for both eyes can only take them to the middle.
        if found.iter().any(|f| f[k].is_some_and(|(s, _)| s.both)) {
            for (i, eye) in found.iter_mut().enumerate() {
                eye[k] = eyes[i].towards(mean)[k];
            }
        }
    }
    let rest = [0, 1].map(|i| {
        let used = found[i];
        let now = turned(used.map(|u| u.map(|(s, _)| s.turn)), used.map(|u| u.map_or(0., |(_, w)| w)));
        eyes[i].jointed.then(|| Quat::from_rotation_arc(now, goals[i]))
    });
    (found.into_iter().flatten().flatten().map(|(s, w)| (s.channel.as_str(), w)).collect(), rest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::performance::Plain;
    use serde_json::json;

    fn score(v: Value) -> Result<Score, String> {
        Score::parse(&v, &Plain)
    }

    #[test]
    fn looks_say_what_is_wrong_with_them() {
        for (bad, reason) in [
            (json!({"version":3,"look":[]}), "not a list"),
            (json!({"version":3,"look":[{"at":"camera"}]}), "frame is missing"),
            (json!({"version":3,"look":[{"frame":4,"at":"camera"},{"frame":4,"at":"none"}]}), "increase"),
            (json!({"version":3,"look":[{"frame":0,"at":"sky"}]}), "at must be"),
            (json!({"version":3,"look":[{"frame":0,"at":"camera","head":2}]}), "head is not valid"),
            (json!({"version":3,"look":[{"frame":0,"at":"camera"}],"gaze":"camera"}), "cannot have both"),
            (json!({"version":3,"eyes":{"left":3}}), "eyes has no left"),
            (json!({"version":3,"eyes":{"up":80}}), "up must be from 0 to 60"),
            (json!({"version":2,"look":[{"frame":0,"at":"camera"}]}), "needs version 3"),
            (json!({"version":1,"gaze":{"eyes":"A"}}), "gaze must be"),
        ] {
            let found = score(bad).unwrap_err();
            assert!(found.contains(reason), "{found}");
        }
        let names: Vec<_> = score(json!({"version":3,"look":[{"frame":0,"at":{"eyes":"A"}},{"frame":9,"at":{"prop":"B"}},{"frame":12,"at":[0,1,2]}]}))
            .unwrap()
            .targets()
            .filter_map(Target::name)
            .map(str::to_owned)
            .collect();
        assert_eq!(names, ["A", "B"]);
    }

    #[test]
    fn limits_alone_leave_the_eyes_to_the_clip() {
        let see = |_: &Target| Some([Vec3::Z; 2]);
        assert!(score(json!({"version":3,"eyes":{"up":10}})).unwrap().eye_goals(Now::default(), see).is_none());
        let one = score(json!({"version":3,"eyes":{},"tracks":{"gazeXL":[[0,0.5]]}})).unwrap();
        let [left, right] = one.eye_goals(Now::default(), see).unwrap();
        assert!((crate::gaze::angles(left).x.to_degrees() - 17.5).abs() < 1e-3 && right.distance(Vec3::Z) < 1e-6);
    }

    #[test]
    fn a_look_goes_from_one_target_to_the_next_and_back() {
        let s = score(json!({"version":3,"look":[{"frame":0,"at":[0,0,1]},{"frame":20,"at":[1,0,1],"head":1,"follow":10},{"frame":60,"at":"none"}]})).unwrap();
        let see = |t: &Target| if let Target::Point(p) = t { Some(*p) } else { None };
        let head = |f: f32| s.look().unwrap().head(f, 1., see).x.to_degrees();
        // 45 degrees, of which the eyes keep the first 8.
        assert!(head(16.).abs() < 1e-4 && (head(30.) - 37.).abs() < 1e-3 && head(70.).abs() < 1e-3, "{} {} {}", head(16.), head(30.), head(70.));
        assert_eq!(s.look().unwrap().head(40., 0., see), Vec2::ZERO, "a constraint that aims the head keeps it");
        let eyes = |f: f32| s.eye_goals(Now { frame: f, phase: 0. }, |t| see(t).map(|p| [p; 2])).unwrap()[0];
        assert!((crate::gaze::angles(eyes(20.)).x.to_degrees() - 35.).abs() < 1e-3, "an eye stops at its limit");
        assert!(eyes(16.).distance(Vec3::Z) < 1e-6 && eyes(60.).distance(Vec3::Z) < 1e-6);
    }

    #[test]
    fn shapes_and_joints_share_the_way_to_a_target() {
        let channels = ["EyeLookOutLeft", "EyeLookInLeft"].map(String::from);
        let still = |_: usize, _: usize| Vec3::ZERO;
        let part = |balls| Part { channels: &channels, vertices: 0, moves: &still, balls };
        let goal = direction(Vec2::new(0.6, 0.));
        // Without an eyeball the joint stays, and the shape does what it can.
        let eyes = measure(&[part([None, None])], [true; 2]);
        let (shapes, rest) = pose(&eyes, [goal; 2]);
        assert_eq!(shapes, [("EyeLookOutLeft", 1.)]);
        // The right eye has no shapes at all, so its joint does everything.
        assert!(rest[0].is_none() && (rest[1].unwrap() * Vec3::Z).distance(goal) < 1e-6);
    }
}
