//! How a picture is finished after the lights: depth of field, bloom, vignette and colour fringes. And the sheen of a material.
//! Adapted from Il Teatrino.

use serde::{Deserialize, Serialize};

/// The finish of a scene or a cut. A field that is not set comes from the preset.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PostProcess {
    /// none (default) | portrait | cinematic | action | stylized
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// Aperture of the depth of field, from 0.5 up. A small number blurs more. 0 turns it off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aperture_f_stops: Option<f32>,
    /// Metres from the camera to what is sharp. The target of the camera if omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_m: Option<f32>,
    /// Glow of bright parts, 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bloom: Option<f32>,
    /// Darker corners, 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vignette: Option<f32>,
    /// How softly the corners get darker, 0.05 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vignette_smoothness: Option<f32>,
    /// Colour fringes at the edges, 0 to 0.05.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chromatic_aberration: Option<f32>,
    /// Motion blur of a cut: how long the shutter is open, in degrees. 360 is a whole frame, 180 is usual in films and 0 is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutter_deg: Option<f32>,
    /// How many moments of that time are drawn and averaged, 2 to 64 (default 16). Each one takes as long as a picture without blur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutter_samples: Option<u32>,
}

/// A finish with every value. 0 is off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finish {
    pub aperture_f_stops: f32,
    pub focus_m: Option<f32>,
    pub bloom: f32,
    pub vignette: f32,
    pub vignette_smoothness: f32,
    pub chromatic_aberration: f32,
    /// Left out if there is none, so that the prints of older takes stay.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shutter: Option<Shutter>,
}

/// The time that a picture shows.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Shutter {
    pub deg: f32,
    pub samples: u32,
}

impl Shutter {
    /// The moments to draw for `frame` of a cut with `frames`, in frames from it. They lie evenly around the frame, and none is
    /// outside of the cut, so the blur at its two ends is half as long.
    pub fn moments(&self, frame: u32, frames: u32) -> Vec<f32> {
        let half = self.deg / 720.;
        let (from, to) = (if frame == 0 { 0. } else { -half }, if frame + 1 >= frames { 0. } else { half });
        if from == to {
            return vec![];
        }
        (0..self.samples).map(|i| from + (to - from) * (i as f32 + 0.5) / self.samples as f32).collect()
    }
}

impl Finish {
    /// Whether it changes nothing in the picture.
    pub fn is_off(&self) -> bool {
        [self.aperture_f_stops, self.bloom, self.vignette, self.chromatic_aberration] == [0.; 4] && self.shutter.is_none()
    }
}

const PRESETS: [&str; 5] = ["none", "portrait", "cinematic", "action", "stylized"];

fn preset(name: &str) -> Option<Finish> {
    let of = |aperture_f_stops, bloom, vignette, vignette_smoothness, chromatic_aberration| {
        Some(Finish { aperture_f_stops, focus_m: None, bloom, vignette, vignette_smoothness, chromatic_aberration, shutter: None })
    };
    match name {
        "none" => of(0., 0., 0., 0.6, 0.),
        "portrait" => of(2.8, 0.08, 0.28, 0.65, 0.),
        "cinematic" => of(1.8, 0.14, 0.42, 0.55, 0.006),
        "action" => of(0., 0.12, 0.25, 0.6, 0.01),
        "stylized" => of(0., 0.2, 0.38, 0.45, 0.012),
        _ => None,
    }
}

impl PostProcess {
    pub fn finish(&self) -> Result<Finish, String> {
        let name = self.preset.as_deref().unwrap_or("none");
        let mut out = preset(name).ok_or_else(|| format!("postProcess: there is no preset `{name}`. Use {}", PRESETS.join(", ")))?;
        let within = |what: &str, v: Option<f32>, low: f32, high: f32, to: &mut f32| match v {
            Some(v) if !(low..=high).contains(&v) => Err(format!("postProcess: {what} must be from {low} to {high}")),
            v => {
                *to = v.unwrap_or(*to);
                Ok(())
            }
        };
        if self.aperture_f_stops != Some(0.) {
            within("apertureFStops", self.aperture_f_stops, 0.5, 64., &mut out.aperture_f_stops)?;
        } else {
            out.aperture_f_stops = 0.;
        }
        within("bloom", self.bloom, 0., 1., &mut out.bloom)?;
        within("vignette", self.vignette, 0., 1., &mut out.vignette)?;
        within("vignetteSmoothness", self.vignette_smoothness, 0.05, 1., &mut out.vignette_smoothness)?;
        within("chromaticAberration", self.chromatic_aberration, 0., 0.05, &mut out.chromatic_aberration)?;
        if self.focus_m.is_some_and(|m| !(0.05..=500.).contains(&m)) {
            return Err("postProcess: focusM must be from 0.05 to 500".into());
        }
        out.focus_m = self.focus_m;
        let mut deg = 0.;
        within("shutterDeg", self.shutter_deg, 0., 360., &mut deg)?;
        let samples = self.shutter_samples.unwrap_or(16);
        if !(2..=64).contains(&samples) {
            return Err("postProcess: shutterSamples must be from 2 to 64".into());
        }
        out.shutter = (deg > 0.).then_some(Shutter { deg, samples });
        Ok(out)
    }
}

/// A light that seems to lie on the skin: at the edges, and from above. Set it with the material slot `<slot>:sheen`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sheen {
    /// Colour and strength.
    pub rim: [f32; 4],
    pub scatter: [f32; 4],
    pub rim_power: f32,
}

pub const SHEENS: [&str; 4] = ["none", "studio_matte", "warm_sss", "rim_hero"];

/// The slot whose sheen this entry of `materialOverrides` sets.
pub fn sheen_slot(slot: &str) -> Option<&str> {
    slot.strip_suffix(":sheen")
}

/// None for `none`, and an error for a name that is not there.
pub fn sheen(name: &str) -> Result<Option<Sheen>, String> {
    let of = |rim, scatter, rim_power| Ok(Some(Sheen { rim, scatter, rim_power }));
    match name {
        "none" => Ok(None),
        "studio_matte" => of([0.92, 0.95, 1., 0.22], [1., 0.94, 0.88, 0.14], 3.2),
        "warm_sss" => of([1., 0.92, 0.82, 0.16], [1., 0.72, 0.56, 0.28], 2.8),
        "rim_hero" => of([0.88, 0.94, 1., 0.48], [1., 0.92, 0.86, 0.1], 2.6),
        _ => Err(format!("there is no sheen `{name}`. Use {}", SHEENS.join(", "))),
    }
}

/// The texture file that a material slot names, if it is one.
pub fn slot_file<'a>((slot, value): (&'a String, &'a String)) -> Option<&'a String> {
    (!value.starts_with('#') && sheen_slot(slot).is_none()).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_can_be_changed_value_by_value() {
        let read = |v: serde_json::Value| serde_json::from_value::<PostProcess>(v).unwrap().finish();
        assert_eq!(read(serde_json::json!({})).unwrap(), Finish { vignette_smoothness: 0.6, ..Finish::default() });
        let own = read(serde_json::json!({"preset": "cinematic", "apertureFStops": 0, "bloom": 0.3, "focusM": 2})).unwrap();
        assert_eq!(own, Finish { aperture_f_stops: 0., focus_m: Some(2.), bloom: 0.3, ..preset("cinematic").unwrap() });
        assert!(PRESETS.iter().all(|p| preset(p).is_some()) && SHEENS.iter().all(|s| sheen(s).is_ok()));
        for (bad, why) in [
            (serde_json::json!({"preset": "sepia"}), "no preset"),
            (serde_json::json!({"apertureFStops": 0.1}), "apertureFStops"),
            (serde_json::json!({"bloom": 2}), "bloom"),
            (serde_json::json!({"focusM": 0}), "focusM"),
            (serde_json::json!({"shutterDeg": 400}), "shutterDeg"),
            (serde_json::json!({"shutterDeg": 180, "shutterSamples": 1}), "shutterSamples"),
        ] {
            assert!(read(bad).unwrap_err().contains(why));
        }
        assert!(sheen("glitter").is_err() && sheen_slot("skin:sheen") == Some("skin") && sheen_slot("skin").is_none());
    }
}
