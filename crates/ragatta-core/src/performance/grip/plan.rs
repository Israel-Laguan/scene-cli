//! What the arms and the prop do at one frame.
use super::{Grip, Timing};
use crate::hold::{Carried, Pose};
use crate::performance::hands::{Hands, Turns};
use crate::{HandProfile, Hold, Part, Phase, Shape};
use glam::{Mat3, Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

/// Bars up to twice this thick, in distances from wrist to knuckles, are held as a handle.
const HANDLE: f32 = 0.35;
/// How far the palm stays off a prop before it touches, in distances from wrist to knuckles.
const STANDOFF: f32 = 0.6;
/// Hands whose rough volumes overlap less than this can still pass, in metres.
const OVERLAP: f32 = 0.004;

/// What the solver fits a hand to: a bar with its long side along Z, its head at the thumb and the palm on its -Y side, or any
/// other prop as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    /// In the frame of the prop.
    pub turn: Quat,
    /// The middle of the bar at the grip point, seen from that point.
    at: Vec3,
    pub half: Vec3,
    /// The whole prop, seen from the bar.
    pub shape: Shape,
    /// For other props: the turn in the hand, which stays, and where the grip point is before the skin is known.
    pub wide: Option<(Quat, Vec3)>,
}

impl Bar {
    /// Close a hand around it.
    pub fn grasp(&self, skin: &crate::Skin) -> Option<crate::Grasp> {
        match self.wide {
            Some((turn, at)) => skin.wrap(turn, at, &self.shape),
            None => skin.grasp(self.half, &self.shape),
        }
    }

    /// Whether the same grasp fits both.
    pub fn fits(&self, other: &Self) -> bool {
        self.half == other.half && self.shape == other.shape && self.wide == other.wide
    }
}

/// What the arms do at one frame, in the actor's frame.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// Where each wrist goes, and how much of the grip that is.
    pub wrists: [Option<(Pose, f32)>; 2],
    /// Where the prop is, and the hand that has it. None without the arm that should have it.
    pub prop: Option<(Pose, Option<Carrier>)>,
    pub problem: Option<String>,
}

/// The hand that carries a prop.
#[derive(Clone, Copy, Debug)]
pub struct Carrier {
    pub hand: usize,
    /// The prop in that hand.
    pub held: Pose,
    /// How much the prop follows what still moves the hand after the grip. Not at all where the hand takes or leaves it.
    pub free: f32,
}

impl Grip {
    /// The held part and the whole prop, seen from a grip point.
    fn seen(&self, k: usize) -> (Part, Shape) {
        let origin = if self.plain { Vec3::ZERO } else { self.places[k].point };
        (self.shape.nearest(origin).seen_from(origin, Quat::IDENTITY), self.shape.seen_from(origin, Quat::IDENTITY))
    }

    /// The turn of the prop in the actor's frame that a hand takes hold of. `authored` is the turn of the actor outside of any
    /// cut, so this never changes while a cut plays, and a grip never flips.
    fn facing(&self, k: usize, hands: &Hands, authored: Quat) -> Quat {
        // The other arm brings it there.
        if let Some(meet) = self.places[k].meet {
            return meet.turn;
        }
        // The other hand moves a driven prop. Both reach forward, so that is how the driver holds it for this choice.
        if let Some(driver) = self.driver {
            // Its own hand keeps the authored turn.
            if self.places[k].hand == driver {
                return Quat::IDENTITY;
            }
            return (forward(driver, &hands.bones[driver]) * self.driven(hands).turn).normalize();
        }
        let meeting = self.timing.as_ref().and_then(|t| t.carry.as_ref()?.meeting(t.holds[k].hand, t.holds[k].start));
        meeting.map_or(self.pose.turn, |pose| authored.inverse() * pose.turn)
    }

    /// A part that this hand can wrap. It grips it palm first.
    fn bar(&self, k: usize, hands: &Hands, authored: Quat) -> Option<Bar> {
        let i = self.places[k].hand;
        // An authored turn stays, whatever the prop is.
        if self.driver == Some(i) && self.turned {
            return None;
        }
        let (part, shape) = self.seen(k);
        let size = part.solid.half();
        let long = (0..3).max_by(|a, b| size[*a].total_cmp(&size[*b]))?;
        let [a, b] = [(long + 1) % 3, (long + 2) % 3];
        let thick = size[a].max(size[b]);
        if size[long] <= thick || !hands.bones[i].measured || thick > HANDLE * hands.bones[i].size() {
            return None;
        }
        // Where the thumb and the palm look, in the frame of the part.
        let (thumb, palm, other) = if let Some(driver) = self.driver {
            let (hand, turn) = (hands.bones[driver], (self.pose.turn * part.turn).inverse());
            (turn * -hand.across, turn * hand.normal, driver != i)
        } else {
            let turn = wrist(i, size, self.facing(k, hands, authored) * part.turn);
            (turn * Vec3::Z, turn * Vec3::NEG_Y, false)
        };
        // The thumbs of two hands point at each other.
        let head = if (thumb[long] < -0.01) == other { 1. } else { -1. };
        let face = if palm[a].abs() > palm[b].abs() { a } else { b };
        let z = Vec3::AXES[long] * head;
        let y = Vec3::AXES[face] * if palm[face] < 0. { -1. } else { 1. };
        let turn = (part.turn * Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))).normalize();
        let axis = turn * Vec3::Z;
        // The grip point may be on the surface, or past the end.
        let at = part.at + axis * (-part.at.dot(axis)).clamp(-size[long], size[long]);
        Some(Bar { turn, at, half: Vec3::new(size[a + b - face], size[face], size[long]), shape: shape.seen_from(at, turn), wide: None })
    }

    /// A prop that this hand cannot wrap. Its turn in the hand never changes.
    fn wide(&self, k: usize, hands: &Hands, authored: Quat) -> Option<Bar> {
        let bones = &hands.bones[self.places[k].hand];
        if !bones.measured {
            return None;
        }
        let (part, shape) = self.seen(k);
        let turn = self.turn_in_hand(k, &part, hands, self.facing(k, hands, authored));
        let at = bones.contact(turn, &part);
        Some(Bar { turn: Quat::IDENTITY, at: Vec3::ZERO, half: Vec3::ZERO, shape, wide: Some((turn, at)) })
    }

    fn wanted(&self, k: usize, hands: &Hands, authored: Quat) -> Option<Bar> {
        self.bar(k, hands, authored).or_else(|| self.wide(k, hands, authored))
    }

    /// What the solver has to fit, for each place.
    pub(in crate::performance) fn bars(&self, hands: &Hands, authored: Quat) -> Vec<Option<Bar>> {
        (0..self.places.len()).map(|k| self.wanted(k, hands, authored)).collect()
    }

    /// How the prop is turned in the hand if the solver does not decide it.
    fn turn_in_hand(&self, k: usize, part: &Part, hands: &Hands, facing: Quat) -> Quat {
        let i = self.places[k].hand;
        if self.driver == Some(i) {
            return self.pose.turn;
        }
        let hand = &hands.bones[i];
        // From the measured palm to the one that `wrist` assumes.
        let side = if i == 0 { 1. } else { -1. };
        let level = Quat::from_mat3(&Mat3::from_cols(hand.along * side, -hand.normal, -hand.across)).inverse();
        (part.turn * wrist(i, part.solid.half(), facing * part.turn) * level).inverse().normalize()
    }

    /// The prop in the frame of the hand that holds it, and the digits if the solver has them.
    fn in_hand(&self, k: usize, hands: &Hands, authored: Quat) -> (Pose, Option<Turns>) {
        let super::Place { hand, point, .. } = self.places[k];
        if let Some((bar, grasp)) = hands.solved(k)
            && self.wanted(k, hands, authored).as_ref() == Some(bar)
        {
            let turn = (grasp.handle * bar.turn.inverse()).normalize();
            return (Pose { at: grasp.middle - turn * (point + bar.at), turn }, Some(grasp.turns));
        }
        let (part, _) = self.seen(k);
        let turn = self.turn_in_hand(k, &part, hands, self.facing(k, hands, authored));
        (Pose { at: hands.bones[hand].contact(turn, &part) - turn * point, turn }, None)
    }

    /// A driven prop in the hand that has it.
    fn driven(&self, hands: &Hands) -> Pose {
        self.driver.and_then(|i| self.place(i, 0.)).map_or(self.pose, |k| self.in_hand(k, hands, Quat::IDENTITY).0)
    }

    /// The digits of both hands around the prop at a frame. None for a hand that is not near it.
    pub fn digits(&self, hands: &Hands, frame: f32, authored: Quat) -> [Option<Turns>; 2] {
        [0, 1].map(|i| {
            let k = self.place(i, frame)?;
            let (prop, turns) = self.in_hand(k, hands, authored);
            Some(turns.unwrap_or_else(|| hands.close(i, prop.turn, prop.point(self.places[k].point), &self.seen(k).1)))
        })
    }

    /// Where the arm that carries the prop brings it for the other hand, and how far it is on the way. After a handoff, it stays
    /// there until the hand that gave the prop is off it.
    fn lifted(&self, carrier: usize, frame: f32) -> Option<(Pose, f32)> {
        let Timing { holds, carry } = self.timing.as_ref()?;
        let own = self.place(carrier, frame).and_then(|k| Some((self.places[k].meet?, carry.as_ref()?.since(frame))));
        let other = |(p, h): (&super::Place, &Hold)| {
            // Only the hand that gave the prop away. One that comes back later asks for itself.
            let given = own.filter(|(_, taken)| h.start < *taken).map(|(to, _)| to);
            Some((p.meet.or(given).filter(|_| p.hand != carrier)?, h.lift(frame)))
        };
        // Of two holds shortly after each other, the first fades out while the second comes. A place that is reached counts alone.
        let odds = |w: f32| w / (1. - w).max(1e-6);
        let mut sum = 0.;
        self.places.iter().zip(holds).filter_map(other).filter(|(_, w)| *w > 0.).reduce(|(a, wa), (b, wb)| {
            sum += if sum == 0. { odds(wa) } else { 0. };
            let share = odds(wb) / (sum + odds(wb));
            sum += odds(wb);
            (a.towards(b, share, share), wa.max(wb))
        })
    }

    /// Fit both arms to the prop at a frame. `scene` is the actor's place in the scene at this frame, `authored` its turn outside of
    /// any cut, and `wrists` are the hands without the grip, in the actor's frame.
    pub fn plan(&self, hands: &Hands, phases: [Phase; 2], frame: f32, scene: Pose, authored: Quat, wrists: [Option<Pose>; 2]) -> Plan {
        let mut plan = Plan::default();
        let inside = |p: Pose| scene.inverse().then(p);
        let mut carrier = self.driver;
        let prop = if let Some(hand) = self.driver {
            let held = self.driven(hands);
            wrists[hand].map(|w| {
                plan.prop = Some((w.then(held), Some(Carrier { hand, held, free: 1. })));
                w.then(held)
            })
        } else {
            match self.timing.as_ref().and_then(|t| t.carry.as_ref()).map(|c| c.at(frame)) {
                None => Some(self.pose),
                Some(Carried::Still(pose)) => Some(inside(pose)),
                Some(Carried::By { hand, towards }) => {
                    carrier = Some(hand);
                    // Every carry has a hold.
                    self.place(hand, frame).zip(wrists[hand]).map(|(k, base)| {
                        let held = self.in_hand(k, hands, authored).0;
                        let mut wrist = base;
                        if let Some((to, weight)) = self.lifted(hand, frame) {
                            wrist = base.towards(to.then(held.inverse()), weight, weight);
                            plan.wrists[hand] = Some((wrist, weight));
                        }
                        if let Some((pose, weight)) = towards {
                            wrist = wrist.towards(inside(pose).then(held.inverse()), weight, weight);
                            let up = plan.wrists[hand].map_or(0., |(_, up)| up);
                            plan.wrists[hand] = Some((wrist, up.max(weight)));
                        }
                        plan.prop = Some((wrist.then(held), Some(Carrier { hand, held, free: 1. - towards.map_or(0., |(_, weight)| weight) })));
                        wrist.then(held)
                    })
                }
            }
        };
        let Some(prop) = prop else { return plan };
        plan.prop.get_or_insert((prop, None));
        let mut held_by = [None; 2];
        for i in 0..2 {
            let phase = phases[i];
            let Some(k) = self.place(i, frame).filter(|_| phase.reach > 0. || phase.orient > 0.) else { continue };
            let hand_in_prop = self.in_hand(k, hands, authored).0.inverse();
            if carrier != Some(i) {
                let mut to = prop.then(hand_in_prop);
                let hand = &hands.bones[i];
                to.at -= to.turn * hand.normal * phase.away * STANDOFF * hand.size();
                if let Some(base) = wrists[i] {
                    plan.wrists[i] = Some((base.towards(to, phase.reach, phase.orient), phase.reach));
                }
            }
            if phase.reach >= 1. && phase.away <= 0. {
                held_by[i] = Some(hand_in_prop);
            }
        }
        if let [Some(left), Some(right)] = held_by
            && hands.bones.iter().all(|h| h.measured)
            && let [Some(l), Some(r)] = self.digits(hands, frame, authored)
        {
            let deep = hands.overlap([left, right], [&l, &r]);
            if deep > OVERLAP {
                plan.problem = Some(format!("the hands overlap by about {:.0} mm. Move their grip points apart", deep * 1000.));
            }
        }
        plan
    }
}

/// The turn of a wrist that reaches forward and a little inward with the palm down, in the actor's frame.
pub(super) fn forward(i: usize, hand: &HandProfile) -> Quat {
    let ahead = Vec3::new(if i == 0 { -0.5 } else { 0.5 }, 0., 1.).normalize();
    let held = Quat::from_mat3(&Mat3::from_cols(hand.along, hand.normal, hand.along.cross(hand.normal)));
    let reach = Quat::from_mat3(&Mat3::from_cols(ahead, Vec3::NEG_Y, ahead.cross(Vec3::NEG_Y)));
    reach * held.inverse()
}

/// Turn a hand in a box's frame so that its palm crosses the longest side. At rest the fingers point along X, away from the
/// body, the palm faces down and the thumb is on the +Z side.
fn wrist(i: usize, half: Vec3, prop: Quat) -> Quat {
    let side = if i == 0 { 1. } else { -1. };
    let quarter = |n: f32| Quat::from_rotation_y(n * FRAC_PI_2);
    // Along X, and for props without a longest side, the palm comes from above.
    let (base, turns): (_, &[f32]) = if half.z > half.x.max(half.y) {
        (Quat::IDENTITY, &[0., 2.])
    } else if half.y > half.x.max(half.z) {
        // Upright, with the thumb at the top and the palm on any of the four sides.
        (Quat::from_mat3(&Mat3::from_cols(Vec3::Z * side, Vec3::X * side, Vec3::Y)), &[0., 1., 2., 3.])
    } else {
        return quarter(-side);
    };
    // Fingers point forward and a little inward, as the arms reach. Fixed to the actor, so a grip never flips while it moves.
    let ahead = |q: Quat| (prop * q * (Vec3::X * side)).dot(Vec3::new(-0.5 * side, 0., 1.));
    turns.iter().map(|n| quarter(*n) * base).max_by(|a, b| ahead(*a).total_cmp(&ahead(*b))).unwrap_or(base)
}
