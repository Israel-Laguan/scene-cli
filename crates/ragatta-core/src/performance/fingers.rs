//! How a score turns the joints of the hands.
use super::Score;
use crate::HandProfile;
use crate::gesture::Shown;
use glam::Quat;

/// Both hands at one frame.
pub struct Digits<'a> {
    score: &'a Score,
    frame: f32,
    poses: [Option<Shown>; 2],
}

impl Score {
    pub fn digits(&self, frame: f32) -> Digits<'_> {
        Digits { score: self, frame, poses: [0, 1].map(|i| self.gesture(i, frame)) }
    }
}

impl Digits<'_> {
    /// Whether the score does anything to a hand. If not, its joints stay exactly as they are.
    pub fn moves(&self, hand: usize, names: &dyn super::Names) -> bool {
        let old = super::gestures::has_tracks(|k| self.score.has(k), hand);
        self.poses[hand].is_some() || old || self.score.curves.keys().any(|k| names.hand_of(k) == Some(hand))
    }

    /// The rotation of a finger joint. `now` is what the pose and its keys give, `rest` how the model stands without them, and
    /// `name` the joint, for a track of its own.
    pub fn finger(&self, [hand, digit, segment]: [usize; 3], name: &str, now: Quat, rest: Quat, profile: &HandProfile) -> Quat {
        let own = Quat::from_rotation_z(self.score.get(name, self.frame));
        if let Some(pose) = &self.poses[hand] {
            let (weight, bends) = pose[digit];
            return now.slerp(rest * profile.digit(digit, bends)[segment], weight) * own;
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
        now.slerp(rest, mix) * Quat::from_rotation_y(spread) * Quat::from_rotation_z(curl.min(1.) * angle + self.score.get(name, self.frame))
    }

    /// The rotation of a wrist, which only has a track of its own.
    pub fn wrist(&self, name: &str, now: Quat) -> Quat {
        now * Quat::from_rotation_z(self.score.get(name, self.frame))
    }
}
