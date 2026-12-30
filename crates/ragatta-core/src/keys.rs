//! Values between keys: straight, curved or stepped. Adapted from the timeline sampling of Il Teatrino.

use glam::{Quat, Vec3, Vec4};
use serde::{Deserialize, Serialize};

/// How a track goes from key to key.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Between {
    #[default]
    Linear,
    /// Through the keys, with the slope between the neighbours of each key.
    Cubic,
    Step,
}

/// A value that a track can hold. Turns take the short way and stay turns.
pub trait Keyed: Copy {
    fn mix(self, to: Self, t: f32) -> Self;
    /// The sum of parts of values: start, its slope, end, its slope.
    fn sum(parts: [(Self, f32); 6]) -> Self;
}

impl Keyed for Vec3 {
    fn mix(self, to: Self, t: f32) -> Self {
        self.lerp(to, t)
    }
    fn sum(parts: [(Self, f32); 6]) -> Self {
        parts.into_iter().map(|(v, k)| v * k).sum()
    }
}

impl Keyed for Quat {
    fn mix(self, to: Self, t: f32) -> Self {
        self.slerp(to, t)
    }
    fn sum(parts: [(Self, f32); 6]) -> Self {
        // The signs of the keys count. Opposite ones can meet at zero, which is no turn.
        let sum: Vec4 = parts.into_iter().map(|(q, k)| Vec4::from(q) * k).sum();
        sum.try_normalize().map_or(parts[0].0, Quat::from_vec4)
    }
}

/// The value of sorted keys at a time. The first and last keys hold before and after.
pub fn sample<T: Keyed>(keys: &[(f32, T)], time: f32, how: Between) -> Option<T> {
    let next = keys.partition_point(|k| k.0 <= time);
    let Some(&(b, y)) = keys.get(next) else { return keys.last().map(|k| k.1) };
    let Some(i) = next.checked_sub(1) else { return Some(y) };
    let (a, x) = keys[i];
    let (span, t) = (b - a, (time - a) / (b - a));
    Some(match how {
        Between::Step => x,
        Between::Linear => x.mix(y, t),
        Between::Cubic => {
            // The slope at a key goes from the key before to the one after. At the ends, the key itself stands in.
            let [before, after] = [keys[i.saturating_sub(1)], keys[(next + 1).min(keys.len() - 1)]];
            let slope = |from: f32, to: f32| if to - from > f32::EPSILON { span / (to - from) } else { 0.0 };
            let (out, into) = (slope(before.0, b), slope(a, after.0));
            let (s, c) = (t * t, t * t * t);
            let (leave, arrive) = ((c - 2.0 * s + t) * out, (c - s) * into);
            T::sum([(x, 2.0 * c - 3.0 * s + 1.0), (y, leave), (before.1, -leave), (y, 3.0 * s - 2.0 * c), (after.1, arrive), (x, -arrive)])
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_hold_step_and_curve() {
        let keys = [(1.0, Vec3::ZERO), (2.0, Vec3::X), (4.0, Vec3::X * 3.0)];
        let x = |t, how| sample(&keys, t, how).unwrap().x;
        assert_eq!((x(0.0, Between::Linear), x(9.0, Between::Linear), x(3.0, Between::Linear)), (0.0, 3.0, 2.0));
        assert_eq!((x(1.9, Between::Step), x(2.0, Between::Step)), (0.0, 1.0));
        // A straight line stays one, and a curve passes through its keys.
        assert!((x(3.0, Between::Cubic) - 2.0).abs() < 1e-6 && x(2.0, Between::Cubic) == 1.0);
        let bend = [(0.0, Vec3::ZERO), (1.0, Vec3::X), (2.0, Vec3::ZERO)];
        assert!((sample(&bend, 0.5, Between::Cubic).unwrap().x - 0.625).abs() < 1e-6);
        let turns = [(0.0, Quat::IDENTITY), (1.0, Quat::from_rotation_y(1.0)), (2.0, Quat::from_rotation_y(1.5))];
        assert!((sample(&turns, 0.4, Between::Cubic).unwrap().length() - 1.0).abs() < 1e-6);
        let flip = [(0.0, Quat::IDENTITY), (1.0, -Quat::IDENTITY)];
        assert!(sample(&flip, 0.5, Between::Cubic).unwrap().is_normalized());
        assert_eq!(sample::<Vec3>(&[], 0.0, Between::Linear), None);
    }
}
