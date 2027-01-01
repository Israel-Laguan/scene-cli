//! Motion blur: a picture is the average of several moments around its frame.
use super::*;
use bevy::{diagnostic::FrameCount, mesh::morph::MorphWeights, post_process::motion_blur::MotionBlur};
use ragatta_core::post::Shutter;

/// Spike: local places and face weights of everything that a projection has, in an order that is the same for two of them.
pub(super) type Places = Vec<(Transform, Option<Vec<f32>>)>;

/// Spike: compare with Bevy's effect, which smears one picture along what moved since the one before.
pub(super) fn by_bevy() -> bool {
    std::env::var_os("SPIKE_BEVY_MOTION_BLUR").is_some()
}

/// The moment before is half of the shutter time away, and Bevy spreads the blur around the picture.
pub(super) fn bevy_blur(shutter: Shutter) -> MotionBlur {
    let n = shutter.samples as f32;
    MotionBlur { shutter_angle: 2. * n / (n - 1.), samples: shutter.samples / 2 }
}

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
        if by_bevy() {
            return self.render_by_bevy(state, req);
        }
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

    fn render_by_bevy(&mut self, state: &AppState, req: &CaptureRequest) -> Result<Vec<u8>, RuntimeError> {
        self.render(&state.moments[0], req)?;
        self.before = Some(self.places());
        self.render(state, req)
    }

    fn movers(&mut self) -> Vec<Entity> {
        let world = self.world();
        let mut roots: Vec<_> = world.query::<(Entity, &Placed)>().iter(world).map(|(e, p)| (p.id.clone(), e)).collect();
        roots.sort();
        let cameras: Vec<_> = world.query_filtered::<Entity, (With<Camera3d>, With<Projected>)>().iter(world).collect();
        cameras.into_iter().chain(roots.into_iter().flat_map(|(_, e)| [vec![e], util::descendants(world, e)].concat())).collect()
    }

    fn places(&mut self) -> Places {
        let all = self.movers();
        let world = self.world();
        all.into_iter()
            .map(|e| (world.get::<Transform>(e).copied().unwrap_or_default(), world.get::<MorphWeights>(e).map(|w| w.weights().to_vec())))
            .collect()
    }

    fn put(&mut self, places: &Places) {
        let all = self.movers();
        assert_eq!(all.len(), places.len());
        let world = self.world();
        for (e, (at, weights)) in all.into_iter().zip(places) {
            if let Some(mut t) = world.get_mut::<Transform>(e) {
                *t = *at;
            }
            if let (Some(mut to), Some(from)) = (world.get_mut::<MorphWeights>(e), weights) {
                to.weights_mut().copy_from_slice(from);
            }
        }
    }

    /// Draws everything where it was, and puts it back for the next frame, which then knows what moved.
    pub(super) fn move_from(&mut self, before: &Places) {
        let now = self.places();
        self.put(before);
        self.update();
        self.put(&now);
        // The noise of the effect depends on the number of the frame.
        if std::env::var_os("SPIKE_KEEP_FRAME_COUNT").is_none() {
            self.world().resource_mut::<FrameCount>().0 = 0;
        }
    }
}
