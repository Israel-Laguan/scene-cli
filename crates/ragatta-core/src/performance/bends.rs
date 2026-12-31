//! Angles that somebody adds to the fingers and wrists of one actor, on top of the pose or clip. A gesture of full weight
//! replaces those of the fingers, and the wrist also turns on a grip.
use super::gestures::{DIGITS, HANDS};
use crate::{HandProfile, WRIST_LIMITS};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Degrees by hand, `L` or `R`.
pub type Bends = BTreeMap<String, HandBends>;

#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HandBends {
    /// `thumb`, `index`, `middle`, `ring` or `little`: how far its base, middle and tip bend, how far it spreads, and how far the
    /// thumb swings in front of the palm.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fingers: BTreeMap<String, [f32; 5]>,
    /// Towards the palm, towards the thumb, and the turn of a lowered palm forward and up. The forearm takes half of the turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrist: Option<[f32; 3]>,
}

impl HandBends {
    pub(super) fn is_empty(&self) -> bool {
        self.fingers.is_empty() && self.wrist.is_none()
    }

    /// Turns of the three joints of a finger, limited to what this hand can do.
    pub fn finger(&self, digit: usize, hand: &HandProfile) -> Option<[Quat; 3]> {
        let own = self.fingers.get(DIGITS[digit])?;
        let limits = hand.finger_limits(digit);
        let [base, middle, tip, spread, oppose]: [f32; 5] = std::array::from_fn(|i| own[i].clamp(limits[i][0], limits[i][1]).to_radians());
        let swing = if digit == 0 { hand.oppose(oppose) } else { Quat::IDENTITY };
        Some([swing * Quat::from_rotation_y(spread) * Quat::from_rotation_z(base), Quat::from_rotation_z(middle), Quat::from_rotation_z(tip)])
    }

    /// Turns of the forearm and of the hand. `along` is the way from the elbow to the wrist, in the frame of the forearm.
    pub fn wrist(&self, along: Vec3, hand: &HandProfile) -> Option<[Quat; 2]> {
        let own = self.wrist?;
        let [flexion, deviation, twist]: [f32; 3] = std::array::from_fn(|i| own[i].clamp(WRIST_LIMITS[i][0], WRIST_LIMITS[i][1]).to_radians());
        let axis = along.normalize_or(hand.along);
        let half = hand.twist(axis, twist / 2.);
        Some([half, half * hand.bend_wrist(axis, flexion, deviation)])
    }
}

pub(super) fn validate(all: &Bends) -> Result<(), String> {
    for (hand, bends) in all {
        if !HANDS.contains(&hand.as_str()) {
            return Err(format!("bends: `{hand}` is not a hand. Use L and R"));
        }
        if let Some(name) = bends.fingers.keys().find(|n| !DIGITS.contains(&n.as_str())) {
            return Err(format!("bends: `{name}` is not a finger. Use {}", DIGITS.join(", ")));
        }
        if !bends.fingers.values().flatten().chain(bends.wrist.iter().flatten()).all(|v| v.is_finite() && v.abs() <= 180.) {
            return Err("bends: angles must be from -180 to 180 degrees".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_beyond_a_hand_are_limited_and_a_twist_is_shared() {
        for left in [true, false] {
            let hand = HandProfile::measure(left, [None; 5]);
            let bends = |wrist: [f32; 3]| HandBends { wrist: Some(wrist), ..HandBends::default() };
            let along = hand.along;
            let [forearm, wrist] = bends([0., 0., 60.]).wrist(along, &hand).unwrap();
            assert!((forearm.angle_between(Quat::IDENTITY).to_degrees() - 30.).abs() < 1e-3 && forearm.angle_between(wrist) < 1e-3);
            assert_eq!(bends([500., 0., 0.]).wrist(along, &hand), bends([WRIST_LIMITS[0][1], 0., 0.]).wrist(along, &hand));
            // Flexion goes towards the palm.
            let [_, bent] = bends([40., 0., 0.]).wrist(along, &hand).unwrap();
            assert!((bent * along).dot(hand.normal) > 0.5);
            let finger = HandBends { fingers: [("index".to_string(), [900., 10., 0., 0., 0.])].into(), wrist: None };
            let [base, middle, _] = finger.finger(1, &hand).unwrap();
            assert!(
                (base.angle_between(Quat::IDENTITY).to_degrees() - 90.).abs() < 1e-2 && (middle.angle_between(Quat::IDENTITY).to_degrees() - 10.).abs() < 1e-2
            );
            assert_eq!(finger.finger(2, &hand), None);
        }
    }
}
