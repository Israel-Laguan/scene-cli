//! Both hands of an actor: their bones, and what was fitted to their skin.
use super::grip::Bar;
use crate::gesture::Contact;
use crate::hold::Pose;
use crate::{Bends, Gesture, Grasp, HandProfile, Shape};
use glam::{Quat, Vec3};

/// How far the joints of each digit turn from rest.
pub type Turns = [[Quat; 3]; 5];

#[derive(Clone, Debug)]
pub struct Hands {
    pub(super) bones: [HandProfile; 2],
    /// The grips of the prop and what they were solved for, one for each place of the grip.
    solved: Vec<(Option<Bar>, Option<Grasp>)>,
    /// Gestures fitted to the skin of each hand. The others use their preset.
    gestures: [Vec<(Gesture, [Bends; 5])>; 2],
}

/// The hands of an adult whose fingers are not known.
impl Default for Hands {
    fn default() -> Self {
        Self::new([true, false].map(|left| HandProfile::measure(left, [None; 5])))
    }
}

impl Hands {
    pub fn new(bones: [HandProfile; 2]) -> Self {
        Self { bones, solved: vec![], gestures: Default::default() }
    }

    pub fn bones(&self, hand: usize) -> &HandProfile {
        &self.bones[hand]
    }

    /// Fit a grip. `solve` closes a hand (0 is left) around a bar on its own skin, or cannot.
    pub fn solve(&mut self, grip: &super::Grip, authored: Quat, mut solve: impl FnMut(usize, &Bar) -> Option<Grasp>) {
        let mut bars = grip.bars(self, authored);
        // How one hand holds the prop can decide the side of the other, so look again once.
        for _ in 0..2 {
            self.solved = bars.iter().enumerate().map(|(k, bar)| (bar.clone(), bar.as_ref().and_then(|bar| solve(grip.hand_of(k), bar)))).collect();
            let now = grip.bars(self, authored);
            if now == bars {
                break;
            }
            bars = now;
        }
    }

    pub(super) fn solved(&self, k: usize) -> Option<(&Bar, &Grasp)> {
        let (bar, grasp) = self.solved.get(k)?;
        bar.as_ref().zip(grasp.as_ref())
    }

    /// Use these angles for a gesture of a hand.
    pub fn fit(&mut self, hand: usize, gesture: Gesture, bends: [Bends; 5]) {
        self.gestures[hand].retain(|(g, _)| *g != gesture);
        self.gestures[hand].push((gesture, bends));
    }

    /// The degrees of a gesture from straight digits.
    pub(super) fn gesture(&self, hand: usize, gesture: Gesture) -> [Bends; 5] {
        self.gestures[hand].iter().find(|(g, _)| *g == gesture).map_or(gesture.bends(), |(_, bends)| *bends)
    }

    /// How deep the two hands are in each other as they hold a prop, for their places seen from it.
    pub(super) fn overlap(&self, places: [Pose; 2], turns: [&Turns; 2]) -> f32 {
        let volume = |i: usize| self.bones[i].volume(turns[i]).into_iter().map(move |(at, r)| (places[i].point(at), r)).collect::<Vec<(Vec3, f32)>>();
        let [left, right] = [0, 1].map(volume);
        left.iter().flat_map(|(a, r)| right.iter().map(move |(b, s)| r + s - a.distance(*b))).fold(f32::MIN, f32::max)
    }

    /// The digits of a hand around a prop that has this turn and grip point in it, from the bones alone.
    pub(super) fn close(&self, hand: usize, prop: Quat, point: Vec3, shape: &Shape) -> Turns {
        self.bones[hand].close(prop, point, shape)
    }
}

impl super::Score {
    /// The gestures of a hand that touch its own skin, so that a player can fit them.
    pub fn touching(&self, hand: usize) -> Vec<Gesture> {
        let mut all: Vec<_> = self.gestures[hand].iter().flat_map(|b| &b.mix).map(|m| m.0).filter(|g| g.contact() != Contact::Free).collect();
        all.sort();
        all.dedup();
        all
    }
}
