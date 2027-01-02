//! T-066: what sprites need from Bevy beyond the list: the outlines of their images, and facing another camera in the live view.

use super::util::camera_rotation;
use crate::RuntimeError;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use ragatta_core::CameraDef;
use std::collections::HashMap;
use std::path::Path;

/// How a sprite is turned, and the point that it turns about, from its root in metres.
#[derive(Component)]
pub(super) struct Billboard {
    pub turn: Quat,
    pub pivot: Vec3,
}

/// Alpha mattes by source texture: built once per texture and kept with the world, like the resident textures they come from.
#[derive(Resource, Default)]
struct Mattes(HashMap<AssetId<Image>, Handle<Image>>);

/// The cached matte of a loaded texture, built from its file on first use, as the image asset keeps no CPU copy (T-030).
pub(super) fn matte_of(world: &mut World, texture: &Handle<Image>, file: &str) -> Result<Handle<Image>, RuntimeError> {
    if let Some(h) = world.get_resource::<Mattes>().and_then(|m| m.0.get(&texture.id())) {
        return Ok(h.clone());
    }
    let file = Path::new("/").join(file);
    let img = image::open(&file).map_err(|e| RuntimeError::Asset(format!("sprite texture: {}: {e}", file.display())))?;
    let img = matte(img.to_rgba8());
    let h = world.resource_mut::<Assets<Image>>().add(Image::from_dynamic(image::DynamicImage::ImageRgba8(img), true, RenderAssetUsages::RENDER_WORLD));
    world.get_resource_or_insert_with(Mattes::default).0.insert(texture.id(), h.clone());
    Ok(h)
}

/// Turns every projected sprite toward `cam` about its pivot point, where its placement or socket put it. The live viewport
/// calls this each frame, so sprites follow the orbit view between projections; a capture is already built facing its camera.
pub fn face(world: &mut World, cam: &CameraDef) {
    let q = camera_rotation(cam);
    for (mut t, mut b) in world.query::<(&mut Transform, &mut Billboard)>().iter_mut(world) {
        if b.turn != q {
            t.translation += b.turn * b.pivot - q * b.pivot;
            (t.rotation, b.turn) = (q, q);
        }
    }
}

/// White texels with the source alpha: a flat colour times this is exact where alpha passes the cutoff.
fn matte(mut img: image::RgbaImage) -> image::RgbaImage {
    img.pixels_mut().for_each(|p| p.0 = [255, 255, 255, p.0[3]]);
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn face_turns_the_sprite_about_its_pivot_point() {
        let cam = |pos: [f32; 3], roll_deg: f32| -> CameraDef {
            serde_json::from_value(serde_json::json!({ "pos": pos, "target": [0.0, 1.0, 0.0], "rollDeg": roll_deg, "focalLengthMm": 35.0 })).unwrap()
        };
        let mut world = World::new();
        let q0 = camera_rotation(&cam([0.0, 1.0, 4.0], 0.0));
        let (anchor, pivot) = (Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, -0.3, 0.0));
        let e = world.spawn((Transform::from_translation(anchor - q0 * pivot).with_rotation(q0), Billboard { turn: q0, pivot })).id();
        let turned = cam([3.0, 2.0, 1.0], 25.0);
        face(&mut world, &turned);
        let t = *world.get::<Transform>(e).unwrap();
        assert_eq!(t.rotation, camera_rotation(&turned));
        assert!((t.translation + t.rotation * pivot - anchor).length() < 1e-5, "the pivot point stays where it was put");
    }

    #[test]
    fn matte_keeps_alpha_and_whitens_colour() {
        let img = image::RgbaImage::from_fn(2, 1, |x, _| image::Rgba(if x == 0 { [10, 20, 30, 0] } else { [200, 0, 0, 255] }));
        let m = matte(img);
        assert_eq!((m.get_pixel(0, 0).0, m.get_pixel(1, 0).0), ([255, 255, 255, 0], [255, 255, 255, 255]));
    }
}
