//! How an arm brings its hand to a grip: a shoulder that helps, an elbow that points where it can, and a forearm that takes half
//! of the twist.
use crate::hold::Pose;
use crate::rig::solve_two_bone_ik;
use crate::{HandProfile, WRIST_LIMITS, twist_of};
use glam::{Quat, Vec3};
use std::f32::consts::{FRAC_PI_3, PI};

/// How far the upper arm may move towards a hand target that is out of reach, as a part of its length.
const SHOULDER: f32 = 0.15;

/// The solver keeps an arm a little short of straight. Closer than this, in metres, the hand is there.
const THERE: f32 = 1e-3;

/// An arm as the pose has it. Places are in the actor's frame, in metres.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    /// Upper arm, forearm and hand.
    pub joints: [Pose; 3],
    pub right: bool,
    /// How far the chest is turned from its rest.
    pub chest: Quat,
    /// The hand at rest in the frame of the forearm.
    pub rest: Quat,
}

/// The same arm with its hand at the target, or as close as it can.
#[derive(Clone, Debug)]
pub struct Reached {
    pub joints: [Pose; 3],
    /// The target is out of reach.
    pub clamped: bool,
    /// Angles beyond what a wrist can do.
    pub problems: Vec<String>,
}

/// Where an elbow points while the hand grips, for the direction from the shoulder to the hand. Both are in the frame of the
/// chest. In front of the body it is down and outwards, beside the hip backwards, and above the head forwards. No rule works for
/// every direction, and near the one where it fails the elbow swings around. That one is behind the neck, where no hand goes.
fn elbow(reach: Vec3, right: bool) -> Vec3 {
    let mirror = Vec3::new(if right { -1. } else { 1. }, 1., 1.);
    let front = Vec3::new(0.3, -0.4, 0.85).normalize();
    let out = Vec3::new(0.15, -0.3, 0.).reject_from_normalized(front).normalize();
    (reach * mirror).try_normalize().map_or(out, |reach| Quat::from_rotation_arc(front, reach) * out) * mirror
}

impl Arm {
    /// None if the arm has no length or the target is in the shoulder. `weight` is how much of the way is the grip's.
    pub fn reach(&self, to: Pose, weight: f32, hand: &HandProfile) -> Option<Reached> {
        let [mut upper, mut lower, mut wrist] = self.joints;
        let length = upper.at.distance(lower.at);
        let far = to.at - upper.at;
        let missing = far.length() - length - lower.at.distance(wrist.at);
        let shoulder = far.normalize_or_zero() * missing.clamp(0., SHOULDER * length);
        for joint in [&mut upper, &mut lower, &mut wrist] {
            joint.at += shoulder;
        }
        let down = upper.at + self.chest * elbow(self.chest.inverse() * (to.at - upper.at), self.right) * 0.3;
        let guide = lower.at.lerp(down, weight) - upper.at;
        let bend = guide.reject_from((to.at - upper.at).try_normalize()?);
        let pole = if bend.length_squared() > 1e-6 { bend } else { Vec3::NEG_Z };
        let (first, second, _, degenerate) = solve_two_bone_ik(upper.at, lower.at, wrist.at, to.at, pole);
        if degenerate {
            return None;
        }
        let elbow = upper.at + first * (lower.at - upper.at);
        let end = elbow + second * first * (wrist.at - lower.at);
        let above = second * first * lower.turn;
        // A forearm takes half of the twist that a grip needs. The skin would fold if the wrist took it all.
        // The share grows with the weight, or a twist from the clip would jump to the forearm when a grip starts.
        // It fades out before half a turn. There the twist changes sides, and the forearm would flip with it.
        let (mut half, mut problems) = (Quat::IDENTITY, vec![]);
        if let Some(axis) = (lower.turn.inverse() * (wrist.at - lower.at)).try_normalize() {
            let turn = (above.inverse() * to.turn).normalize() * self.rest.inverse();
            let twist = twist_of(turn, axis);
            let fade = ((PI - twist.angle_between(Quat::IDENTITY)) / FRAC_PI_3).min(1.);
            half = Quat::IDENTITY.slerp(twist, 0.5 * weight * fade);
            // The limits are for the whole twist, wherever it is. The palm is known in the frame of the hand.
            let own = self.rest.inverse();
            let angles = hand.wrist_angles(own * axis, own * turn * self.rest).map(f32::to_degrees);
            for ((name, angle), [low, high]) in ["flexion", "deviation", "twist"].into_iter().zip(angles).zip(WRIST_LIMITS) {
                if angle < low - 0.5 || angle > high + 0.5 {
                    problems.push(format!("the grip needs a wrist {name} of {angle:.0} degrees, beyond {low} to {high}"));
                }
            }
        }
        let joints = [
            Pose { at: upper.at, turn: (first * upper.turn).normalize() },
            Pose { at: elbow, turn: (above * half).normalize() },
            Pose { at: end, turn: to.turn.normalize() },
        ];
        Some(Reached { joints, clamped: end.distance(to.at) > THERE, problems })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Upper arm and forearm of 1 m along X.
    fn arm() -> Arm {
        let joints = [0., 1., 2.].map(|x| Pose { at: Vec3::X * x, turn: Quat::IDENTITY });
        Arm { joints, right: false, chest: Quat::IDENTITY, rest: Quat::IDENTITY }
    }
    fn hand() -> HandProfile {
        HandProfile::measure(true, [None; 5])
    }

    #[test]
    fn elbows_point_where_arms_can_bend() {
        let near = |reach: Vec3, expected: Vec3| {
            for (right, mirror) in [(false, Vec3::ONE), (true, Vec3::new(-1., 1., 1.))] {
                let found = elbow(reach * mirror, right) * mirror;
                assert!(found.dot(expected.normalize()) > 0.85 && found.dot(reach.normalize()).abs() < 1e-5, "{found} for {reach}");
            }
        };
        near(Vec3::Z, Vec3::new(0.3, -1., 0.));
        near(Vec3::X, Vec3::new(0., -1., -0.3));
        near(Vec3::NEG_Y, Vec3::new(0.3, 0., -1.));
        near(Vec3::Y, Vec3::new(0.8, 0., 0.7));
    }

    #[test]
    fn a_shoulder_helps_a_little_and_the_rest_is_a_miss() {
        for (x, shoulder, clamped) in [(1.9, 0., false), (2.1, 0.1, false), (3., 0.15, true), (1e6, 0.15, true)] {
            let to = Pose { at: Vec3::X * x, turn: Quat::IDENTITY };
            let found = arm().reach(to, 1., &hand()).unwrap();
            let [upper, lower, wrist] = found.joints;
            assert!((upper.at.x - shoulder).abs() < 1e-3 && upper.at.is_finite(), "{x}: {upper:?}");
            let end = if clamped { 2.15 } else { x };
            assert!(wrist.at.distance(Vec3::X * end) < 1e-3, "{x}: {wrist:?}");
            assert!((upper.at.distance(lower.at) - 1.).abs() < 1e-4 && (lower.at.distance(wrist.at) - 1.).abs() < 1e-4, "bones keep their length");
            assert_eq!(found.clamped, clamped, "{x}");
        }
        assert!(arm().reach(Pose::IDENTITY, 1., &hand()).is_none(), "a target in the shoulder");
        let mut short = arm();
        short.joints[2].at = short.joints[1].at;
        assert!(short.reach(Pose { at: Vec3::new(1., 1., 0.), turn: Quat::IDENTITY }, 1., &hand()).is_none());
    }

    #[test]
    fn wrist_limits_do_not_depend_on_the_axes_of_the_hand() {
        // 60 degrees towards the palm, which is fine, and 60 to the side, which is not.
        let bends = [Quat::from_rotation_z(-60f32.to_radians()), Quat::from_rotation_y(60f32.to_radians())];
        for rest in [Quat::IDENTITY, Quat::from_rotation_x(1.5), Quat::from_euler(glam::EulerRot::XYZ, 0.4, 1.2, -2.)] {
            // The same palm in the frame of a hand that is modelled another way.
            let HandProfile { palm, normal, along, across, .. } = hand();
            let [palm, normal, along, across] = [palm, normal, along, across].map(|v| rest.inverse() * v);
            let hand = HandProfile { palm, normal, along, across, ..hand() };
            let found = bends.map(|bend| {
                let mut arm = arm();
                arm.rest = rest;
                arm.joints[2].turn = rest;
                // Already there, so that only the wrist turns.
                arm.reach(Pose { at: Vec3::X * 1.9999, turn: bend * rest }, 0., &hand).unwrap().problems
            });
            assert!(found[0].is_empty(), "{rest}: {found:?}");
            assert!(found[1].len() == 1 && found[1][0].contains("wrist deviation of"), "{rest}: {found:?}");
        }
    }

    #[test]
    fn a_forearm_shares_the_twist_and_never_flips() {
        let along = |found: &Reached| (found.joints[2].at - found.joints[1].at).normalize();
        let mut last = None;
        for step in 0..=72 {
            let turn = Quat::from_rotation_z((step as f32 * 5.).to_radians());
            let found = arm().reach(Pose { at: Vec3::new(0.6, 0., 1.2), turn }, 1., &hand()).unwrap();
            assert!(found.joints[2].turn.angle_between(turn) < 1e-3, "the palm is where it has to be");
            let now = found.joints[1].turn;
            let moved = now.angle_between(last.replace(now).unwrap_or(now)).to_degrees();
            assert!(moved < 20., "{moved} degrees at once");
        }
        // 60 degrees around the forearm: half are on each joint.
        let to = |angle: f32| {
            let level = arm().reach(Pose { at: Vec3::new(0.6, 0., 1.2), turn: Quat::IDENTITY }, 0., &hand()).unwrap();
            Pose { at: Vec3::new(0.6, 0., 1.2), turn: Quat::from_axis_angle(along(&level), angle.to_radians()) * level.joints[1].turn }
        };
        let shared = |weight: f32| {
            let found = arm().reach(to(60.), weight, &hand()).unwrap();
            twist_of(found.joints[1].turn.inverse() * found.joints[2].turn, Vec3::X).angle_between(Quat::IDENTITY).to_degrees()
        };
        assert!((shared(0.) - 60.).abs() < 0.1, "{}", shared(0.));
        assert!(shared(1.) < 45., "{}", shared(1.));
        let far = arm().reach(to(120.), 0., &hand()).unwrap();
        assert!(far.problems.iter().any(|p| p.contains("wrist twist of")), "{:?}", far.problems);
    }
}
