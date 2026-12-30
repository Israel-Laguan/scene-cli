//! How a score sets the weights of a face.
use super::look::Lids;
use super::{Names, Now, Score, presets, sample};
use crate::channels::{EXPRESSIONS, VISEMES, base};
use crate::limits::{self, Limits, Lips};
use glam::{Vec2, Vec3};

/// One primitive of a face, as far as its shapes are measured.
pub struct Part<'a> {
    pub rest: Vec<Vec3>,
    /// How far a shape moves a vertex.
    pub moves: &'a dyn Fn(usize, usize) -> Vec3,
}

/// The shapes of one mesh, by the channels that they play.
#[derive(Clone, Debug)]
pub struct Face {
    channels: Vec<String>,
    /// Factors that let both sides move as far. All 1 without limits.
    balance: Vec<f32>,
    limits: Option<Limits>,
    exclusive: Vec<Vec<String>>,
}

impl Face {
    /// `shapes` are the model's names in the order of the weights. `parts` share those weights, and are only measured for a score
    /// with limits.
    pub fn new(shapes: &[String], names: &dyn Names, limited: bool, parts: &[Part]) -> Self {
        let channels: Vec<_> = shapes.iter().map(|n| names.channel(n).to_owned()).collect();
        let exclusive = names.exclusive().to_vec();
        let mut face = Self { balance: vec![1.; channels.len()], limits: None, exclusive, channels };
        if limited {
            face.limits = Some(face.measured(parts));
            face.level(parts);
        }
        face
    }

    pub fn channels(&self) -> &[String] {
        &self.channels
    }

    fn measured(&self, parts: &[Part]) -> Limits {
        let mut limits = Limits::new(&self.channels, &self.exclusive);
        // Several shapes can play a channel. The limits count each of them, so their mean is what one counts for.
        let moves = |channel: &str| {
            let shapes: Vec<_> = (0..self.channels.len()).filter(|i| self.channels[*i] == channel).collect();
            let mean = |part: &Part, v: usize| (shapes.iter().map(|i| (part.moves)(*i, v)).sum::<Vec3>() / shapes.len() as f32).to_array();
            (!shapes.is_empty()).then(|| parts.iter().flat_map(|part| (0..part.rest.len()).map(move |v| mean(part, v))).collect::<Vec<_>>())
        };
        let Some(jaw) = moves("JawOpen") else { return limits };
        let rest: Vec<_> = parts.iter().flat_map(|p| &p.rest).map(Vec3::to_array).collect();
        let lips = moves("MouthPucker").and_then(|pucker| Lips::find(&rest, &jaw, &pucker));
        if let Some(close) = moves("MouthClose")
            && let Some(share) = limits::closing(&close.iter().zip(&jaw).map(|(c, j)| [c[1], j[1]]).collect::<Vec<_>>())
        {
            limits = limits.with_closing(lips.as_ref().map_or(share, |lips| lips.closing(share, &rest, &jaw, &close)));
        }
        if let (Some(lips), Some(pp)) = (lips, moves("PP")) {
            limits = limits.with_room(lips.room(&rest, &jaw, &pp));
        }
        limits
    }

    fn level(&mut self, parts: &[Part]) {
        let size = |i: usize| parts.iter().map(|p| (0..p.rest.len()).map(|v| (p.moves)(i, v).length_squared()).sum::<f32>()).sum::<f32>().sqrt();
        for (left, name) in self.channels.iter().enumerate().filter(|(_, n)| base(n) != n.as_str()) {
            let Some(other) = name.strip_suffix("Left").map(|b| format!("{b}Right")) else { continue };
            if let Some(right) = self.channels.iter().position(|n| *n == other) {
                [self.balance[left], self.balance[right]] = limits::balance(size(left), size(right));
            }
        }
    }

    /// Play a score on top of `weights`. `aim` is where the older gaze turns each eye, see [`super::look::old_aim`]. Returns how
    /// far the jaw is open, for a joint that opens it too. That is 0 without limits.
    pub fn play(&self, score: &Score, now: Now, aim: Option<[Vec2; 2]>, weights: &mut [f32]) -> f32 {
        let f = now.frame;
        let get = |k: &str| score.get(k, f);
        let speech = score.speech(f);
        let speaks = !score.cues.is_empty() || VISEMES.iter().any(|v| score.has(v));
        let (strength, closure) = (speech[1..].iter().sum::<f32>(), speech[1]);
        let expressions: Vec<f32> = EXPRESSIONS.iter().map(|(name, _)| get(name).max(0.)).collect();
        let total = expressions.iter().sum::<f32>().max(1.);
        let blink = score.blink(now);
        let shift = score.saccade(now);
        for ((name, slot), side) in self.channels.iter().zip(weights.iter_mut()).zip(&self.balance) {
            let n = name.as_str();
            let mut x = *slot;
            for &(j, v, both) in presets().get(n).into_iter().flatten() {
                let weight = expressions[j] * v / total;
                x += if both { limits::balanced(weight, *side) } else { weight };
            }
            if n.starts_with("EyeBlink") {
                x = x.max(blink);
            }
            let look = aim.map_or(Vec2::ZERO, |a| a[usize::from(n.ends_with("Right"))]);
            let (gx, gy) = (get("gazeX") + shift + look.x, get("gazeY") + look.y);
            x += match n {
                "EyeLookOutLeft" | "EyeLookInRight" | "EyeLookLeft" => gx.max(0.),
                "EyeLookInLeft" | "EyeLookOutRight" | "EyeLookRight" => (-gx).max(0.),
                "EyeLookUpLeft" | "EyeLookUpRight" | "EyeLookUp" => gy.max(0.),
                "EyeLookDownLeft" | "EyeLookDownRight" | "EyeLookDown" => (-gy).max(0.),
                _ => 0.,
            };
            // Without speech of its own, a score leaves the mouth of the pose alone.
            if let Some(j) = VISEMES.iter().position(|v| *v == n).filter(|_| speaks) {
                x = speech[j];
            } else if let Some(keys) = score.curves.get(n) {
                x = sample(keys, f);
            } else if let Some(keyed) = score.both_sides(n, f) {
                x = keyed;
            }
            if n.starts_with("Jaw") || n == "TongueOut" {
                x *= 1. - strength.min(1.);
            }
            if n.starts_with("Mouth") {
                x *= 1. - strength * 0.35 - closure * 0.65;
            }
            // With limits, any blink counts, not only a keyed one.
            if let ("EyeWideLeft" | "EyeWideRight", None) = (n, &self.limits) {
                x *= 1. - blink.max(get(if n.ends_with("Left") { "EyeBlinkLeft" } else { "EyeBlinkRight" }));
            }
            let other = |group: &Vec<String>| group.iter().any(|k| k == n) && group.iter().find(|k| get(k) > 0.).is_some_and(|active| active != n);
            if x > 0. && self.exclusive.iter().any(other) {
                x = 0.;
            }
            *slot = x.clamp(0., 1.);
        }
        self.limits.as_ref().map_or(0., |limits| limits.apply(weights))
    }

    /// Set the shapes that turn the eyes, and bring the lids down with them.
    pub fn look(&self, shapes: &[(&str, f32)], lids: Lids, weights: &mut [f32]) {
        for (name, slot) in self.channels.iter().zip(weights.iter_mut()) {
            // A shape for both eyes belongs to a track for either of them.
            let keyed = match name.strip_prefix(base(name)) {
                Some("Left") => lids.keyed[0],
                Some("Right") => lids.keyed[1],
                _ => lids.keyed[0] || lids.keyed[1],
            };
            if name.starts_with("EyeLook") && !keyed {
                *slot = shapes.iter().filter(|(n, _)| n == name).map(|(_, w)| *w).fold(0., f32::max);
            }
        }
        let most = lids.lower[0].max(lids.lower[1]);
        // A blink without a side closes both eyes.
        let shared = self.channels.iter().any(|n| n == "EyeBlink");
        for (name, slot) in self.channels.iter().zip(weights) {
            let base = base(name);
            let own = match name.strip_prefix(base) {
                Some("Left") => lids.lower[0],
                Some("Right") => lids.lower[1],
                _ => most,
            };
            match base {
                "EyeBlink" => *slot += (1. - *slot) * own,
                // As any other blink does.
                "EyeWide" | "EyeSquint" if self.limits.is_some() => *slot *= 1. - if shared { most } else { own },
                _ => {}
            }
        }
    }
}
