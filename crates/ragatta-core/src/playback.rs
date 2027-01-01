//! How a pose plays its clip: once or in a loop, at a speed, and with keyframes changed on top (joints and face shapes that
//! fade in and out around one moment). The clip itself is never edited, so a new export from Blender keeps these changes.

use crate::canonical::parse_canonical_clip_id;
use crate::model::{AssetDef, NamedPose, Vec3Arr};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One changed moment of a clip.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PoseKey {
    /// Second of the clip where the change is full.
    pub at_sec: f32,
    /// Seconds before `atSec` over which it fades in. 0 starts at once.
    #[serde(default)]
    pub blend_in_sec: f32,
    /// Seconds after `atSec` over which it fades out.
    #[serde(default)]
    pub blend_out_sec: f32,
    /// Joint -> Euler XYZ degrees added to what the clip does. Names as in a pose's bone overrides.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub joints: BTreeMap<String, Vec3Arr>,
    /// Face shape -> the weight it reaches.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub face: BTreeMap<String, f32>,
}

impl PoseKey {
    /// 1 at `at_sec`, 0 at the ends of the fade, smooth between.
    pub fn weight(&self, sec: f32) -> f32 {
        let away = sec - self.at_sec;
        let fade = if away < 0.0 { self.blend_in_sec } else { self.blend_out_sec };
        if away == 0.0 {
            return 1.0;
        }
        if away.abs() >= fade {
            return 0.0;
        }
        smooth(1.0 - away.abs() / fade)
    }
}

/// What the keys do to a face shape: `value * keep + add`, where `value` is the clip's own weight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceBlend {
    pub keep: f32,
    pub add: f32,
}

/// From 0 to 1 without a jolt at either end.
pub(crate) fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

pub(crate) fn one() -> f32 {
    1.0
}

pub(crate) fn is_one(v: &f32) -> bool {
    *v == 1.0
}

pub(crate) fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl NamedPose {
    /// The clip time shown when the placement has played for `placement_sec`. `duration` is the clip's length.
    pub fn clip_sec(&self, placement_sec: f32, duration: f32) -> f32 {
        if let Some(frozen) = self.sample_time_sec {
            return frozen;
        }
        let sec = self.start_sec + placement_sec * self.speed;
        if duration <= 0.0 {
            0.0
        } else if self.play_once {
            // At exactly its length a clip shows its first frame again.
            sec.clamp(0.0, duration.next_down())
        } else {
            sec.rem_euclid(duration)
        }
    }

    fn key_node<'a>(&self, asset: &'a AssetDef, name: &'a str) -> &'a str {
        let node = asset.legacy_map.get(name).map_or(name, |t| t.node());
        let bone = asset.resolve_joint(node).and_then(|b| asset.rig_profile.as_ref()?.bones.get(&b));
        bone.map_or(node, |b| b.node_name.as_str())
    }

    /// Node -> rotation the keys add at `sec`, on the right of the joint's own. Every keyed node is listed, also when faded
    /// out, so a renderer can refuse a joint that the model lacks.
    pub fn keyed_joints(&self, asset: &AssetDef, sec: f32) -> BTreeMap<String, glam::Quat> {
        let mut out = BTreeMap::new();
        for key in &self.keys {
            let weight = key.weight(sec);
            for (name, degrees) in &key.joints {
                let [x, y, z] = asset.legacy_map.get(name).map_or(*degrees, |t| t.apply(*degrees)).map(f32::to_radians);
                let turn = glam::Quat::from_euler(glam::EulerRot::XYZ, x, y, z);
                let q = out.entry(self.key_node(asset, name).to_owned()).or_insert(glam::Quat::IDENTITY);
                *q = (*q * glam::Quat::IDENTITY.slerp(turn, weight)).normalize();
            }
        }
        out
    }

    /// Face shape -> blend at `sec`. Every keyed shape is listed, as for joints.
    pub fn keyed_face(&self, sec: f32) -> BTreeMap<String, FaceBlend> {
        let mut out: BTreeMap<String, FaceBlend> = BTreeMap::new();
        for key in &self.keys {
            let weight = key.weight(sec);
            for (name, target) in &key.face {
                let b = out.entry(name.clone()).or_insert(FaceBlend { keep: 1.0, add: 0.0 });
                *b = FaceBlend { keep: b.keep * (1.0 - weight), add: b.add * (1.0 - weight) + target * weight };
            }
        }
        out
    }

    pub(crate) fn validate_playback(&self) -> Result<(), String> {
        let bad = |what: String| Err(format!("pose `{}`: {what}", self.id));
        if !(self.speed.is_finite() && self.speed > 0.0 && self.start_sec.is_finite()) {
            return bad("speed must be positive and startSec finite".into());
        }
        if self.source_clip.is_none() && (self.play_once || self.speed != 1.0 || self.start_sec != 0.0 || !self.keys.is_empty()) {
            return bad("playOnce, speed, startSec and keys need a sourceClip".into());
        }
        for (i, key) in self.keys.iter().enumerate() {
            let at = key.at_sec;
            if ![at, key.blend_in_sec, key.blend_out_sec].iter().all(|v| v.is_finite() && *v >= 0.0) {
                return bad(format!("the times of the key at {at} s must be finite and not negative"));
            }
            if !key.joints.values().flatten().chain(key.face.values()).all(|v| v.is_finite()) {
                return bad(format!("non-finite value in the key at {at} s"));
            }
            if self.keys[..i].iter().any(|k| k.at_sec == at) {
                return bad(format!("two keys at {at} s"));
            }
        }
        Ok(())
    }

    /// Keys that no longer fit the model, for example after a new export: a joint or face shape it lacks, or a moment past the
    /// end of the clip. Empty while the model's nodes are not known.
    pub fn key_problems(&self, asset: &AssetDef) -> Vec<String> {
        let mut out = Vec::new();
        let length = self.source_clip.as_ref().and_then(|c| asset.clip_durations_sec.get(c));
        for key in &self.keys {
            let at = key.at_sec;
            if let Some(length) = length.filter(|l| at > **l) {
                out.push(format!("the key at {at} s is past the end of the clip ({length} s)"));
            }
            if asset.nodes.is_empty() {
                continue;
            }
            let joints = key.joints.keys().filter(|n| !asset.nodes.iter().any(|node| node.name == self.key_node(asset, n)));
            out.extend(joints.map(|n| format!("the key at {at} s names the joint `{n}`, which the model lacks")));
            let shapes = key.face.keys().filter(|n| !asset.morph_targets.contains(n));
            out.extend(shapes.map(|n| format!("the key at {at} s names the face shape `{n}`, which the model lacks")));
        }
        out
    }

    /// The shared clip this pose plays, if it does not play one of the model's own.
    pub fn shared_clip(&self) -> Option<&str> {
        self.source_clip.as_deref().and_then(parse_canonical_clip_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(json: serde_json::Value) -> NamedPose {
        let mut v = serde_json::json!({"id":"p","label":"p","sourceClip":"walk"});
        v.as_object_mut().unwrap().extend(json.as_object().unwrap().clone());
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn a_clip_loops_or_stops_before_its_end() {
        let looping = pose(serde_json::json!({"speed":2.0,"startSec":0.5}));
        assert_eq!(looping.clip_sec(1.0, 2.0), 0.5);
        let once = pose(serde_json::json!({"playOnce":true}));
        assert_eq!(once.clip_sec(1.5, 2.0), 1.5);
        let end = once.clip_sec(9.0, 2.0);
        assert!(end < 2.0 && end > 1.999, "{end}");
    }

    #[test]
    fn a_key_is_full_at_its_moment_and_gone_outside_its_fade() {
        let key = PoseKey { at_sec: 1.0, blend_in_sec: 0.4, blend_out_sec: 0.2, ..Default::default() };
        assert_eq!(key.weight(1.0), 1.0);
        assert!([0.0, 0.6, 1.2, 2.0].iter().all(|&t| key.weight(t) < 1e-6));
        assert!((key.weight(0.8) - 0.5).abs() < 1e-5);
        let hard = PoseKey { at_sec: 1.0, ..Default::default() };
        assert_eq!([0.99, 1.0, 1.01].map(|t| hard.weight(t)), [0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_face_key_blends_from_the_clip_to_its_weight() {
        let p = pose(serde_json::json!({"keys":[{"atSec":1.0,"blendInSec":0.4,"face":{"JawOpen":1.0}}]}));
        assert_eq!(p.keyed_face(1.0)["JawOpen"], FaceBlend { keep: 0.0, add: 1.0 });
        assert_eq!(p.keyed_face(0.0)["JawOpen"], FaceBlend { keep: 1.0, add: 0.0 });
    }

    #[test]
    fn keys_need_a_clip_and_their_own_moment() {
        let key = serde_json::json!({"atSec":1.0,"joints":{"head":[0,0,25]}});
        assert!(pose(serde_json::json!({"keys":[key]})).validate_playback().is_ok());
        assert!(pose(serde_json::json!({"keys":[key,key]})).validate_playback().is_err());
        assert!(pose(serde_json::json!({"keys":[key],"sourceClip":null})).validate_playback().is_err());
        assert!(pose(serde_json::json!({"speed":0.0})).validate_playback().is_err());
    }
}
