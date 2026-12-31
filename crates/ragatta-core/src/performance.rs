//! Silent acting: a score that moves the face, the eyes and the fingers of one placement, without sound.
//!
//! Adapted from Il Teatrino. The document is JSON of version 1, 2 or 3. [`Acting`] keeps it as it was written, and [`Score`] is
//! what it means for one model. Tracks count frames and speech counts seconds, both at [`FPS`], whatever the frame rate of the
//! scene is. Everything here is a function of the sampled time, so a frame looks the same however one got there.
//!
//! A grip moves the arms too, and one other placement: the prop.

pub mod arm;
mod bends;
pub mod edit;
pub mod face;
mod fingers;
mod gestures;
pub mod grip;
mod hands;
pub mod look;
mod missing;
mod region;

pub use bends::{Bends, HandBends};
pub use fingers::Digits;
pub use grip::Grip;
pub use hands::{Hands, Turns};
pub use missing::missing;
pub use region::{Region, without};

use crate::channels::{EXPRESSIONS, VISEMES, base, parts};
use crate::gesture::{Beat, Shown};
use look::{Gaze, Target};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Frames per second of every score.
pub const FPS: f32 = 30.;
/// Seconds that a speech shape takes to go.
const RELEASE: f32 = 0.045;

/// The score of a placement, and the moment of it that shows.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Acting {
    /// The document, never rewritten.
    pub data: Value,
    /// Second of the score that a still shows. A cut plays on from here.
    #[serde(default, skip_serializing_if = "crate::playback::is_zero")]
    pub time_sec: f32,
    /// Shifts blinks and small eye movements, so that a crowd does not move in step. 0 is no shift.
    #[serde(default, skip_serializing_if = "is_unset")]
    pub seed: u32,
    /// Id of the placement that the score's grip moves. The grip counts from where this placement has its position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prop: Option<String>,
    /// Angles that are added to fingers and wrists at all times.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bends: Bends,
    /// The turn of the actor before a cut moved it, in radians. Set by `state_at`, so that a hand never changes its side of a prop.
    #[serde(skip)]
    pub authored_rot: Option<[f32; 3]>,
}

fn is_unset(seed: &u32) -> bool {
    *seed == 0
}

impl Acting {
    /// What can be said without the model. Its own names for joints and shapes are checked when the score meets it.
    pub fn validate(&self) -> Result<(), String> {
        if !self.time_sec.is_finite() {
            return Err("score: timeSec must be finite".into());
        }
        let score = Score::parse(&self.data, &AnyModel).map_err(|e| format!("score: {e}"))?;
        bends::validate(&self.bends).map_err(|e| format!("score: {e}"))?;
        if self.prop.is_some() && score.grip.is_none() {
            return Err("score: prop needs a grip in data".into());
        }
        Ok(())
    }

    pub fn now(&self) -> Now {
        Now { frame: frame_at(self.time_sec), phase: phase(self.seed) }
    }

    /// What the actor looks at, at any time.
    pub fn looks_at(&self) -> Vec<Target> {
        Score::parse(&self.data, &AnyModel).map(|s| s.targets().cloned().collect()).unwrap_or_default()
    }

    /// Whether the picture changes with the camera.
    pub fn follows_camera(&self) -> bool {
        Score::parse(&self.data, &AnyModel).is_ok_and(|s| s.targets().any(|t| *t == Target::Camera))
    }
}

/// The placement that a score means: by its id, or by a name that only one placement has.
pub fn named<'a>(name: &str, all: impl Iterator<Item = &'a crate::Placement> + Clone) -> Option<&'a crate::Placement> {
    all.clone().find(|p| p.id == name).or_else(|| {
        let mut found = all.filter(|p| p.name == name);
        found.next().filter(|_| found.next().is_none())
    })
}

/// Id of the placement that `p` holds: the prop of its grip, or the one in the first socket on a hand. `sockets` are those of its
/// model.
pub fn held<'a>(p: &'a crate::Placement, sockets: &BTreeMap<String, crate::rig::ModelSocket>) -> Option<&'a str> {
    let joint = |s: &'a crate::Socket| sockets.get(&s.joint).map_or(s.joint.clone(), |own| own.joint.clone());
    let gripped = p.score.as_ref().and_then(|s| s.prop.as_deref());
    gripped.or_else(|| p.sockets.iter().find(|s| joint(s).starts_with("hand.")).map(|s| s.placement_id.as_str()))
}

/// A moment of a score.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Now {
    pub frame: f32,
    /// From 0 to 1, see [`Acting::seed`].
    pub phase: f32,
}

/// The frame of a score at a second. Seconds that stand for a whole frame give exactly that one, or a hard change would come a
/// frame late.
pub fn frame_at(sec: f32) -> f32 {
    let frame = sec * FPS;
    let whole = frame.round();
    if (frame - whole).abs() < 1e-3 { whole } else { frame }
}

/// Where the blinks of an actor start, from 0 to 1, so that two do not blink together.
pub fn phase(seed: u32) -> f32 {
    if seed == 0 {
        return 0.;
    }
    let mut x = seed;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^= x >> 16;
    (x >> 8) as f32 / 16777216.
}

/// What a model calls its shapes and joints. The defaults are those of a model that says nothing.
pub trait Names {
    /// The channel that a shape plays.
    fn channel<'a>(&'a self, name: &'a str) -> &'a str {
        name
    }
    /// The hand that a joint belongs to: left (0) or right (1). Tracks of those can be negative.
    fn hand_of(&self, joint: &str) -> Option<usize> {
        ["hand.L", "hand.R"].iter().position(|n| *n == joint)
    }
    /// The three joints of a digit, from the thumb (0) to the little finger.
    fn finger(&self, _hand: usize, _digit: usize) -> Option<&[String; 3]> {
        None
    }
    /// The joints of the left and the right eye.
    fn eyes(&self) -> Option<&[String; 2]> {
        None
    }
    /// Channels that make the same movement.
    fn exclusive(&self) -> &[Vec<String>] {
        &[]
    }
}

/// A model without a tag.
pub struct Plain;
impl Names for Plain {}

/// A model that is not known yet: whatever is no channel can be a joint.
struct AnyModel;
impl Names for AnyModel {
    fn hand_of(&self, name: &str) -> Option<usize> {
        let channel = VISEMES.contains(&name) || EXPRESSIONS.iter().any(|e| e.0 == name) || crate::channels::GAZE.contains(&name);
        (!channel).then_some(0)
    }
}

type Curve = Vec<(f32, f32)>;

/// A silent cue: from and to in seconds, the viseme and its weight.
type Cue = (f32, f32, usize, f32);

/// A score that has met its model.
#[derive(Debug, Clone, Default)]
pub struct Score {
    grip: Option<Grip>,
    gaze: Option<Target>,
    /// Replaces `gaze`, with its own system.
    look: Option<Gaze>,
    curves: BTreeMap<String, Curve>,
    cues: Vec<Cue>,
    offset: f32,
    lead: f32,
    volume: f32,
    /// Poses of both hands, instead of tracks.
    gestures: [Vec<Beat>; 2],
    /// Keep channels that work against each other apart.
    limited: bool,
}

/// A number as somebody would write it: 0.6, and not all digits of its 32 bits.
pub(crate) fn number(v: f32) -> Value {
    v.to_string().parse::<f64>().map_or(Value::Null, |v| json!(v))
}

pub(crate) fn num(v: &Value) -> Option<f32> {
    let x = v.as_f64()? as f32;
    x.is_finite().then_some(x)
}

pub(crate) fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn sample(keys: &[(f32, f32)], f: f32) -> f32 {
    let i = keys.partition_point(|p| p.0 <= f);
    if i == 0 {
        return keys[0].1;
    }
    let (a, x) = keys[i - 1];
    let Some(&(b, y)) = keys.get(i) else { return x };
    x + (y - x) * smooth((f - a) / (b - a))
}

/// The path of a prop inside a project.
fn is_model(path: &str) -> bool {
    let end = path.rsplit('.').next().unwrap_or_default();
    !path.contains(['\\', ':', '\0', '#'])
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
        && (end.eq_ignore_ascii_case("glb") || end.eq_ignore_ascii_case("gltf"))
}

/// The document as the newest version that its fields need. Only the grips of the first version change.
pub fn upgraded(data: &Value) -> Result<Value, String> {
    let mut v = data.clone();
    if (v.get("version").is_none() || v["version"] == 1) && v.get("grip").is_some() {
        let path = v["grip"]["path"].as_str().filter(|p| !p.starts_with('/') && !p.ends_with('/')).ok_or("grip: path must name a model in the project")?;
        // Older files allowed redundant separators and current-directory segments. `..` stays, and is refused below.
        let path = path.split('/').filter(|s| !matches!(*s, "" | ".")).collect::<Vec<_>>().join("/");
        v["grip"]["path"] = Value::String(path);
        v["version"] = json!(2);
    }
    Ok(v)
}

impl Score {
    /// Read a score of version 1, 2 or 3, or say what is wrong with it.
    pub fn parse(data: &Value, names: &dyn Names) -> Result<Self, String> {
        let v = &upgraded(data)?;
        v.as_object().ok_or("a performance is a JSON object")?;
        let mut s = Self::default();
        let needs = |field: &str| format!("{field} needs version 3");
        if v.get("version").is_some() && ![1, 2, 3].iter().any(|n| v["version"] == *n) {
            return Err("version must be 1, 2 or 3".into());
        }
        let third = v["version"] == 3;
        if let Some(target) = v.get("gaze") {
            s.gaze = Some(Target::old(target).ok_or("gaze must be camera, a name or three numbers")?);
        }
        if let Some(g) = v.get("grip") {
            if !third && (v["version"] != 2 || ["shapes", "holds", "carry"].iter().any(|k| g.get(*k).is_some())) {
                return Err(needs("a grip with shapes, holds or carry"));
            }
            s.grip = Some(Grip::parse(g).map_err(|e| format!("grip: {e}"))?);
        }
        if v.get("look").is_some() || v.get("eyes").is_some() {
            if !third {
                return Err(needs("look or eyes"));
            }
            s.look = Some(Gaze::parse(v.get("look"), v.get("eyes"), s.gaze.clone())?);
        }
        if let Some(limited) = v.get("faceLimits") {
            if !third {
                return Err(needs("faceLimits"));
            }
            s.limited = limited.as_bool().ok_or("faceLimits must be true or false")?;
        }
        if let Some(g) = v.get("gestures") {
            if !third {
                return Err(needs("gestures"));
            }
            s.gestures = gestures::parse(g).map_err(|e| format!("gestures: {e}"))?;
        }
        let opt = |k: &str, d| v.get(k).map_or(Ok(d), |v| num(v).ok_or_else(|| format!("{k} is not a number")));
        s.offset = opt("offsetSec", 0.)?;
        s.lead = opt("anticipation", 0.04)?.clamp(0., 0.2);
        s.volume = opt("intensity", 1.)?.clamp(0., 1.);
        if let Some(all) = v.get("visemes") {
            s.cues = cues(all, opt("durationSec", f32::MAX)?)?;
        } else {
            opt("durationSec", f32::MAX)?;
        }
        if let Some(all) = v.get("tracks") {
            s.curves = curves(all, names)?;
        }
        // A hand has either kind of gesture.
        if (0..2).any(|i| !s.gestures[i].is_empty() && gestures::has_tracks(|k| s.curves.contains_key(k), i)) {
            return Err("a hand cannot have gestures and old gesture tracks".into());
        }
        // Holds and tracks would both move the hand.
        if s.grip.as_ref().is_some_and(Grip::timed) && ["gripL", "gripR"].iter().any(|k| s.curves.contains_key(*k)) {
            return Err("a grip cannot have holds or carry and gripL or gripR tracks".into());
        }
        Ok(s)
    }

    pub fn grip(&self) -> Option<&Grip> {
        self.grip.as_ref()
    }

    pub fn limited(&self) -> bool {
        self.limited
    }

    /// The new gaze.
    pub fn look(&self) -> Option<&Gaze> {
        self.look.as_ref()
    }

    /// The new gaze, if anything moves the eyes. Limits alone leave them to the clip.
    pub fn aims(&self) -> Option<&Gaze> {
        let moved = || ["gazeX", "gazeY", "saccade"].iter().chain(look::TRACKS.as_flattened()).any(|k| self.curves.contains_key(*k));
        self.look.as_ref().filter(|gaze| !gaze.looks.is_empty() || moved())
    }

    /// The target of the older gaze, unless the new one plays.
    pub fn old_target(&self) -> Option<&Target> {
        self.gaze.as_ref().filter(|_| self.look.is_none())
    }

    /// Whether the score, and not the clip, turns the eye joints.
    pub fn turns_eyes(&self) -> bool {
        self.gaze.is_some() || self.aims().is_some() || self.has("gazeX") || self.has("gazeY")
    }

    /// Everything that is looked at, at any time.
    pub fn targets(&self) -> impl Iterator<Item = &Target> {
        let looks = self.look.iter().flat_map(|gaze| &gaze.looks).map(|(_, target)| target);
        self.gaze.iter().chain(looks)
    }

    fn has(&self, track: &str) -> bool {
        self.curves.contains_key(track)
    }

    /// The weight of a track at a frame. 0 without one.
    pub fn get(&self, track: &str, frame: f32) -> f32 {
        self.curves.get(track).map_or(0., |c| sample(c, frame))
    }

    /// The mean of both sides, for a shape that has none. None if neither is keyed.
    fn both_sides(&self, name: &str, frame: f32) -> Option<f32> {
        if !name.starts_with(char::is_uppercase) || base(name) != name {
            return None;
        }
        let sides = ["Left", "Right"].map(|side| self.curves.get(&format!("{name}{side}")).map(|keys| sample(keys, frame)));
        (sides != [None; 2]).then(|| sides.map(|v| v.unwrap_or(0.)).iter().sum::<f32>() / 2.)
    }

    /// The gesture of a hand at a frame, or none if it has no beats.
    pub fn gesture(&self, hand: usize, frame: f32) -> Option<Shown> {
        crate::gesture::at(&self.gestures[hand], frame, crate::Gesture::bends)
    }

    /// The weight of every viseme at a frame, in the order of [`VISEMES`]. Together they are at most 1.
    pub fn speech(&self, frame: f32) -> [f32; 15] {
        let mut out = [0f32; 15];
        let t = frame / FPS - self.offset;
        let i = self.cues.partition_point(|p| p.1 + RELEASE < t);
        for &(a, b, j, w) in &self.cues[i..] {
            if a > t + self.lead {
                break;
            }
            let x = if t < a { smooth(1. + (t - a) / self.lead.max(0.001)) } else { smooth(1. + (b - t) / RELEASE) };
            out[j] = out[j].max(x * w * self.volume);
        }
        for (to, name) in out.iter_mut().zip(VISEMES) {
            *to = to.max(self.get(name, frame));
        }
        let sum = out.iter().sum::<f32>().max(1.);
        out.map(|v| v / sum)
    }

    /// Small jumps of both eyes, as a part of their range.
    fn saccade(&self, now: Now) -> f32 {
        self.get("saccade", now.frame) * (((now.frame / FPS + now.phase * 5.) * 2.4).floor() * 72.13).sin() * 0.045
    }

    /// How far the lids are closed by blinks that nobody keyed.
    fn blink(&self, now: Now) -> f32 {
        let since = now.frame / FPS + now.phase * 5.;
        self.get("autoBlink", now.frame) * smooth(1. - ((since + 0.12).rem_euclid(3.9) - 0.3).abs() / 0.115)
    }

    /// How far a jaw joint goes back to its rest, because the shapes open the mouth. `jaw` is how far they do.
    pub fn jaw_rest(&self, frame: f32, jaw: f32) -> f32 {
        if !self.cues.is_empty() {
            return 1.;
        }
        // The jaw of the clip and the shapes would add up. A quarter open is enough for the shapes to take over.
        let strength = self.speech(frame)[1..].iter().sum::<f32>();
        strength.max(self.get("JawOpen", frame)).max(jaw * 4.).clamp(0., 1.)
    }
}

fn cues(v: &Value, duration: f32) -> Result<Vec<Cue>, String> {
    let mut out: Vec<Cue> = vec![];
    for (i, c) in v.as_array().ok_or("visemes is not a list")?.iter().enumerate() {
        let at = |e: &str| format!("viseme {i}: {e}");
        let start = num(&c["startSec"]).ok_or_else(|| at("startSec is missing"))?;
        let end = num(&c["endSec"]).ok_or_else(|| at("endSec is missing"))?;
        if start < 0. || end <= start || end > duration || out.last().is_some_and(|x| x.1 > start) {
            return Err(at("it overlaps the one before, ends before it starts or is beyond durationSec"));
        }
        let shape = VISEMES.iter().position(|n| Some(*n) == c["viseme"].as_str());
        let shape = shape.ok_or_else(|| at(&format!("viseme must be one of {}", VISEMES.join(", "))))?;
        let weight = num(&c["weight"]).filter(|w| (0.0..=1.).contains(w)).ok_or_else(|| at("weight must be from 0 to 1"))?;
        out.push((start, end, shape, weight));
    }
    Ok(out)
}

fn curves(v: &Value, names: &dyn Names) -> Result<BTreeMap<String, Curve>, String> {
    let mut out = BTreeMap::<String, Curve>::new();
    for (k, keys) in v.as_object().ok_or("tracks is not an object")? {
        let at = |e: &str| format!("track {k}: {e}");
        let name = names.channel(k);
        if name.is_empty() || out.contains_key(name) {
            return Err(at("another track plays the same channel, or it has no name"));
        }
        let signed = k.starts_with("gaze") || names.hand_of(k).is_some();
        let mut curve: Curve = vec![];
        for pair in keys.as_array().ok_or_else(|| at("it is not a list of keys"))? {
            let (Some(f), Some(x)) = (num(&pair[0]), num(&pair[1])) else { return Err(at("a key is a frame and a weight")) };
            if x.abs() > 1. || (x < 0. && !signed) {
                return Err(at(&format!("the weight {x} must be from {} to 1", if signed { -1 } else { 0 })));
            }
            if f < 0. || curve.last().is_some_and(|p| p.0 >= f) {
                return Err(at("frames must increase, from 0 on"));
            }
            curve.push((f, x));
        }
        if curve.is_empty() {
            return Err(at("it has no keys"));
        }
        out.insert(name.into(), curve);
    }
    Ok(out)
}

/// By channel: the expression, its weight there, and whether it plays on both sides alike.
type Presets = BTreeMap<String, Vec<(usize, f32, bool)>>;
fn presets() -> &'static Presets {
    static MAP: OnceLock<Presets> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = Presets::new();
        for (i, (_, spec)) in EXPRESSIONS.iter().enumerate() {
            for (k, v) in parts(spec) {
                for side in ["", "Left", "Right"] {
                    map.entry(format!("{k}{side}")).or_default().push((i, v, base(k) == k));
                }
            }
        }
        map
    })
}
