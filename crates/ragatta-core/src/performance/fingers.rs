//! How a score turns the joints of the hands.
use super::Score;
use super::hands::{Hands, Turns};
use crate::Phase;
use crate::gesture::Shown;
use glam::Quat;

/// Both hands at one frame.
pub struct Digits<'a> {
    score: &'a Score,
    frame: f32,
    hands: &'a Hands,
    poses: [Option<Shown>; 2],
    grips: [(Phase, Option<Turns>); 2],
}

impl Score {
    /// `authored` is the turn of the actor outside of any cut, as for [`super::Grip::plan`].
    pub fn digits<'a>(&'a self, hands: &'a Hands, frame: f32, authored: Quat) -> Digits<'a> {
        let around = self.grip.as_ref().map(|g| g.digits(hands, frame, authored)).unwrap_or_default();
        let poses = [0, 1].map(|i| crate::gesture::at(&self.gestures[i], frame, |g| hands.gesture(i, g)));
        let mut grips = around.map(|turns| (Phase::default(), turns));
        grips.iter_mut().enumerate().for_each(|(i, grip)| grip.0 = self.grip_phase(i, frame));
        Digits { score: self, frame, hands, poses, grips }
    }

    /// Whether the score does anything to a hand. If not, its joints stay exactly as they are.
    pub fn moves(&self, hand: usize, names: &dyn super::Names) -> bool {
        let old = super::gestures::has_tracks(|k| self.has(k), hand);
        let grips = self.grip.as_ref().is_some_and(|g| g.has(hand));
        !self.gestures[hand].is_empty() || old || grips || self.curves.keys().any(|k| names.hand_of(k) == Some(hand))
    }
}

impl Digits<'_> {
    /// The rotation of a finger joint. `now` is what the pose and its keys give, `rest` how the model stands without them, and
    /// `name` the joint, for a track of its own.
    pub fn finger(&self, [hand, digit, segment]: [usize; 3], name: &str, now: Quat, rest: Quat) -> Quat {
        let (phase, turns) = &self.grips[hand];
        // Only the base of the thumb swings around the prop first.
        let part = if (digit, segment) == (0, 0) { phase.oppose } else { phase.close };
        let held = turns.map_or(Quat::IDENTITY, |turns| Quat::IDENTITY.slerp(turns[digit][segment], part));
        let own = Quat::from_rotation_z(self.score.get(name, self.frame));
        if let Some(pose) = &self.poses[hand] {
            let (weight, bends) = pose[digit];
            return now.slerp(rest * self.hands.bones(hand).digit(digit, bends)[segment], weight).slerp(rest, phase.open) * held * own;
        }
        let track = |gesture: &str| self.score.get(&format!("{gesture}{}", super::gestures::HANDS[hand]), self.frame);
        let [fist, point, open, pinch] = ["fist", "point", "open", "pinch"].map(track);
        let [victory, thumb, relaxed, talk] = ["victory", "thumbUp", "relaxed", "talk"].map(track);
        let unless = |on: bool, weight: f32| if on { 0. } else { weight };
        let curl = relaxed * 0.22
            + talk * digit as f32 * 0.08
            + unless(digit == 0, thumb)
            + unless(digit == 1 || digit == 2, victory)
            + fist
            + unless(digit == 1, point)
            + unless(digit > 1, pinch * 0.55);
        let angle = match (digit, segment) {
            (0, _) => 0.55,
            (_, 1) => 1.48,
            _ => 1.05,
        };
        let spread = match (digit, segment) {
            (1, 0) => 0.14 * victory,
            (2, 0) => -0.14 * victory,
            (0, 0) => 0.3 * pinch,
            _ => 0.,
        };
        let mix = (thumb + victory + relaxed + talk + fist + point + open + pinch).clamp(0., 1.);
        let bend = curl.min(1.) * angle * (1. - phase.open) + self.score.get(name, self.frame);
        now.slerp(rest, mix.max(phase.open)) * held * Quat::from_rotation_y(spread * (1. - phase.open)) * Quat::from_rotation_z(bend)
    }

    /// The rotation of a wrist, which only has a track of its own.
    pub fn wrist(&self, name: &str, now: Quat) -> Quat {
        now * Quat::from_rotation_z(self.score.get(name, self.frame))
    }
}
