//! Motion blur: a picture is the average of several moments around its frame.
use super::*;

fn srgb_to_linear(v: u8) -> f32 {
    let v = f32::from(v) / 255.;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(v: f32) -> u8 {
    let v = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 };
    (v * 255.).round() as u8
}

impl Studio {
    /// The mean of the moments, as light and not as pixel values. Moments in which nothing moved are drawn once.
    pub(super) fn render_moments(&mut self, state: &AppState, req: &CaptureRequest) -> Result<Vec<u8>, RuntimeError> {
        let encode = |e: image::ImageError| RuntimeError::Encode(e.to_string());
        let linear: Vec<f32> = (0..=255).map(srgb_to_linear).collect();
        let mut sum = vec![0f32; req.width as usize * req.height as usize * 3];
        let mut last: Option<(&AppState, image::RgbImage)> = None;
        for moment in &state.moments {
            let picture = match last.take() {
                Some((before, picture)) if before == moment => picture,
                _ => image::load_from_memory(&self.render(moment, req)?).map_err(encode)?.to_rgb8(),
            };
            sum.iter_mut().zip(picture.as_raw()).for_each(|(sum, v)| *sum += linear[usize::from(*v)]);
            last = Some((moment, picture));
        }
        let n = state.moments.len() as f32;
        let mean = sum.into_iter().map(|v| linear_to_srgb(v / n)).collect();
        let picture = image::RgbImage::from_raw(req.width, req.height, mean).expect("one value for each channel");
        let mut out = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut out, image::ImageFormat::Png).map_err(encode)?;
        Ok(out.into_inner())
    }
}
