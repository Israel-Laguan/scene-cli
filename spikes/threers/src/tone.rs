//! Bevy's default tone curve, TonyMcMapface by Tomasz Stachowiak (MIT or Apache-2.0), from light to the pixels of the picture.

use ragatta_runtime::bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, Image, ImageSampler, ImageType},
};

/// Steps of the table on each side.
const N: usize = 48;

pub struct Tone(Vec<[f32; 3]>);

fn half(b: [u8; 2]) -> f32 {
    let v = u16::from_le_bytes(b);
    let (sign, exponent, rest) = (if v >> 15 == 1 { -1.0 } else { 1.0 }, i32::from(v >> 10 & 31), f32::from(v & 1023));
    sign * if exponent == 0 { rest * 2f32.powi(-24) } else { (1.0 + rest / 1024.0) * 2f32.powi(exponent - 15) }
}

impl Tone {
    pub fn new() -> Self {
        let bytes = include_bytes!("tony_mc_mapface.ktx2");
        let (kind, none) = (ImageType::Extension("ktx2"), CompressedImageFormats::NONE);
        let image = Image::from_buffer(bytes, kind, none, false, ImageSampler::Default, RenderAssetUsages::MAIN_WORLD).expect("the table can be read");
        // Three parts of 9 bits that share 5 bits of exponent.
        let table: Vec<_> = image
            .data
            .expect("the table has data")
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| {
                let v = u32::from_le_bytes(*b);
                let scale = 2f32.powi((v >> 27) as i32 - 24);
                [v & 511, v >> 9 & 511, v >> 18 & 511].map(|part| part as f32 * scale)
            })
            .collect();
        assert_eq!(table.len(), N * N * N);
        Self(table)
    }

    fn map(&self, light: [f32; 3]) -> [f32; 3] {
        let at = light.map(|v| {
            let v = v.max(0.0);
            v / (v + 1.0) * (N - 1) as f32
        });
        let (low, part) = (at.map(|v| (v as usize).min(N - 2)), at.map(|v| v - (v as usize).min(N - 2) as f32));
        let mut out = [0.0; 3];
        for corner in 0..8 {
            let up = [corner & 1, corner >> 1 & 1, corner >> 2];
            let weight: f32 = (0..3).map(|i| if up[i] == 1 { part[i] } else { 1.0 - part[i] }).product();
            let [r, g, b] = [0, 1, 2].map(|i| low[i] + up[i]);
            let value = self.0[(b * N + g) * N + r];
            (0..3).for_each(|i| out[i] += weight * value[i]);
        }
        out
    }

    /// From half floats with four parts to sRGB bytes with three.
    pub fn picture(&self, light: &[u8]) -> Vec<u8> {
        let srgb = |v: f32| if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        light
            .as_chunks::<8>()
            .0
            .iter()
            .flat_map(|p| self.map([half([p[0], p[1]]), half([p[2], p[3]]), half([p[4], p[5]])]))
            .map(|v| (srgb(v) * 255.0).round() as u8)
            .collect()
    }
}
