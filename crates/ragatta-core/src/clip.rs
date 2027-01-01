//! Object clips: keyed position, turn and size of a placement. A scene has them once, and a cut plays one with an `object_clip` beat,
//! from any second of it. Adapted from how Il Teatrino plays the clips of its editor's timeline.

use crate::beat::KnownBeat;
use crate::diff::ReconcileError;
use crate::group::rot_near;
use crate::keys::{Between, sample};
use crate::model::{Placement, PlacementId, Vec3Arr};
use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Key<V> {
    pub at_sec: f32,
    pub value: V,
}

#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Track<V> {
    #[serde(default)]
    pub interpolation: Between,
    /// In the order of their times.
    pub keys: Vec<Key<V>>,
}

/// What a clip does with a placement, in the space of its group. A part without a track stays as the cut has it.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObjectClip {
    pub duration_sec: f32,
    /// Below 0, it plays backwards.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub speed: f32,
    /// It starts again at its end. Otherwise it stops there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeat: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<Track<Vec3Arr>>,
    /// Quaternions as `[x, y, z, w]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rot: Option<Track<[f32; 4]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<Track<Vec3Arr>>,
}

fn one() -> f32 {
    1.0
}

fn is_one(v: &f32) -> bool {
    *v == 1.0
}

impl<V: Copy> Track<V> {
    fn at<T: crate::keys::Keyed>(&self, sec: f32, read: impl Fn(V) -> T) -> Option<T> {
        let keys: Vec<_> = self.keys.iter().map(|k| (k.at_sec, read(k.value))).collect();
        sample(&keys, sec, self.interpolation)
    }

    fn check(&self, name: &str, value: impl Fn(V) -> bool) -> Result<(), String> {
        if self.keys.is_empty() {
            return Err(format!("{name} needs at least one key"));
        }
        if !self.keys.iter().all(|k| k.at_sec.is_finite() && value(k.value)) {
            return Err(format!("{name} needs finite times and values, and a turn cannot be all zeros"));
        }
        if self.keys.windows(2).any(|w| w[0].at_sec >= w[1].at_sec) {
            return Err(format!("the keys of {name} must be in the order of their times, each at its own"));
        }
        Ok(())
    }
}

impl ObjectClip {
    pub(crate) fn validate(&self, id: &str) -> Result<(), ReconcileError> {
        let check = || -> Result<(), String> {
            if id.trim().is_empty() {
                return Err("needs a non-empty id".into());
            }
            if !(self.duration_sec.is_finite() && self.duration_sec > 0.0 && self.speed.is_finite()) {
                return Err("needs a durationSec above 0 and a finite speed".into());
            }
            if self.pos.is_none() && self.rot.is_none() && self.scale.is_none() {
                return Err("needs a track for pos, rot or scale".into());
            }
            let finite = |v: Vec3Arr| v.iter().all(|v| v.is_finite());
            self.pos.as_ref().map_or(Ok(()), |t| t.check("pos", finite))?;
            self.scale.as_ref().map_or(Ok(()), |t| t.check("scale", finite))?;
            self.rot.as_ref().map_or(Ok(()), |t| t.check("rot", |q| (1e-6..f32::INFINITY).contains(&Quat::from_array(q).length_squared())))
        };
        check().map_err(|e| ReconcileError::Invalid(format!("object clip `{id}`: {e}")))
    }

    /// Moves `p` to where the clip has it. `start_sec` is a time in the clip, and only what comes after it is faster or slower.
    pub fn pose(&self, start_sec: f32, elapsed_sec: f32, p: &mut Placement) {
        self.pose_near(start_sec, (elapsed_sec, elapsed_sec), p);
    }

    /// `pose` for a moment of a picture with motion blur. Tracks with steps take the time of the frame, which is the second one, so
    /// that the picture does not show both sides of a step.
    fn pose_near(&self, start_sec: f32, (moment, frame): (f32, f32), p: &mut Placement) {
        let time = |how| {
            let sec = start_sec + if how == Between::Step { frame } else { moment } * self.speed;
            if self.repeat { sec.rem_euclid(self.duration_sec) } else { sec.clamp(0.0, self.duration_sec) }
        };
        let t = &mut p.transform;
        if let Some(pos) = self.pos.as_ref().and_then(|k| k.at(time(k.interpolation), Vec3::from_array)) {
            t.pos = pos.to_array();
        }
        if let Some(q) = self.rot.as_ref().and_then(|k| k.at(time(k.interpolation), |q| Quat::from_array(q).normalize())) {
            t.rot = rot_near(q.normalize().to_euler(EulerRot::XYZ).into(), t.rot);
        }
        if let Some(size) = self.scale.as_ref().and_then(|k| k.at(time(k.interpolation), Vec3::from_array)) {
            t.scale = size.to_array();
        }
    }
}

/// Plays an active `object_clip` beat. Does nothing for other beats, or when the clip or the placement is missing.
pub(crate) fn play(
    clips: &BTreeMap<String, ObjectClip>,
    beat: &KnownBeat,
    (frame, part): (u32, f32),
    fps: f32,
    placements: &mut BTreeMap<PlacementId, Placement>,
) {
    let KnownBeat::ObjectClip { start_frame, end_frame, placement_id, clip_id, start_sec, .. } = beat else { return };
    if (*start_frame..=*end_frame).contains(&frame)
        && let (Some(clip), Some(p)) = (clips.get(clip_id), placements.get_mut(placement_id))
    {
        let local = (frame - start_frame) as f32;
        let moment = (local + part).clamp(0.0, (end_frame - start_frame) as f32);
        clip.pose_near(*start_sec, (moment / fps, local / fps), p);
    }
}
