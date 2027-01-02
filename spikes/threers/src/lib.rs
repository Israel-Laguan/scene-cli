//! Spike for issue #1: a second `Capturer` that draws with threers 0.1.8 instead of Bevy.
//! It draws glTF models, `builtin:box` and `builtin:room`. Material overrides, sprites, garments, particles, tags, hidden nodes and the
//! finish of a cut are not here, see the issue.

#[path = "../../../crates/ragatta-runtime/src/studio/cel.rs"]
#[allow(dead_code)]
mod cel;
mod model;
mod pose;
pub mod scene;
mod tone;

use pose::{Posed, Poser};
use ragatta_capture::{CaptureRequest, CaptureResult, Capturer, RuntimeError, blob::sha256_hex, frame::mask_rgb, publish};
use ragatta_core::{AppState, RenderPassMode};
use ragatta_runtime::bevy::{math::Mat4, prelude::Transform};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use threers::core::{Object3D, ObjectKind};
use threers::loaders::gltf_parser::sanitize_node_name;
use threers::prelude::*;
use threers::wgpu;

/// The same as in `ragatta-runtime`.
const DEPTH_FAR_M: f32 = 30.0;
const NEAR: f32 = 0.05;
const FAR: f32 = 500.0;
/// Bevy's default exposure, 2^-9.7 / 1.2, which turns lux into what the shader adds up.
const EXPOSURE: f32 = 0.001_002;

pub struct ThreersEngine(Mutex<Option<Studio>>);

struct Studio {
    poser: Poser,
    models: HashMap<String, model::Model>,
    renderer: Option<HeadlessRenderer>,
    /// The same with a float target, for lit pictures.
    light: Option<HeadlessRenderer>,
    tone: tone::Tone,
}

impl ThreersEngine {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self(Mutex::new(Some(Studio { poser: Poser::new(), models: HashMap::new(), renderer: None, light: None, tone: tone::Tone::new() })))
    }

    /// What threers could not read in the models drawn so far.
    pub fn refused(&self) -> Vec<String> {
        self.0.lock().unwrap().iter().flat_map(|s| s.models.values()).flat_map(|m| m.refused.clone()).collect()
    }

    /// Milliseconds that the last picture spent on poses, so that the rest is threers.
    pub fn pose_ms(&self, state: &AppState) -> Result<f64, RuntimeError> {
        let started = std::time::Instant::now();
        self.0.lock().unwrap().as_mut().ok_or_else(stopped)?.poser.pose(state)?;
        Ok(started.elapsed().as_secs_f64() * 1e3)
    }
}

fn stopped() -> RuntimeError {
    RuntimeError::EngineDied("shut down".into())
}

impl Capturer for ThreersEngine {
    fn capture(&self, state: AppState, req: CaptureRequest) -> Result<CaptureResult, RuntimeError> {
        if !(16..=8192).contains(&req.width) || !(16..=8192).contains(&req.height) {
            return Err(RuntimeError::InvalidSize(req.width, req.height));
        }
        let png = self.0.lock().unwrap().as_mut().ok_or_else(stopped)?.capture(&state, &req)?;
        if let Some(dir) = req.out_path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        publish::write(&req.out_path, &png)?;
        Ok(CaptureResult { path: req.out_path, width: req.width, height: req.height, pass: req.pass, sha256: sha256_hex(&png) })
    }
    fn shutdown(&self) {
        self.0.lock().unwrap().take();
    }
}

fn png(image: impl Into<image::DynamicImage>) -> Result<Vec<u8>, RuntimeError> {
    let mut out = std::io::Cursor::new(vec![]);
    image.into().write_to(&mut out, image::ImageFormat::Png).map_err(|e| RuntimeError::Encode(e.to_string()))?;
    Ok(out.into_inner())
}

fn matrix(m: Mat4) -> Matrix4 {
    Matrix4 { elements: m.to_cols_array() }
}

fn hex(s: &str) -> Color {
    Color::from_hex(u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0xff_ffff))
}

/// From sRGB parts, as the colours of the builtin models are written.
fn srgb(rgb: [f32; 3]) -> Color {
    let linear = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    Color { r: linear(rgb[0]), g: linear(rgb[1]), b: linear(rgb[2]) }
}

fn rough(color: Color) -> Material {
    let mut m = StandardMaterial::new(color);
    (m.roughness, m.metalness) = (0.9, 0.0);
    m.into()
}

impl Studio {
    fn capture(&mut self, state: &AppState, req: &CaptureRequest) -> Result<Vec<u8>, RuntimeError> {
        let posed = self.poser.pose(state)?;
        match req.pass {
            RenderPassMode::PbrLit => png(self.colour(state, &posed, req, false)?),
            RenderPassMode::SemanticMask => png(self.colour(state, &posed, req, true)?),
            RenderPassMode::Depth => png(self.depth(state, &posed, req)?),
            RenderPassMode::CelOutline => {
                let (lit, depth, mask) = (self.colour(state, &posed, req, false)?, self.depth(state, &posed, req)?, self.colour(state, &posed, req, true)?);
                png(cel::compose(&lit, &depth, &mask))
            }
        }
    }

    /// threers fixes the size of the target when the renderer is made.
    fn renderer(&mut self, width: u32, height: u32, light: bool) -> Result<&mut HeadlessRenderer, RuntimeError> {
        let slot = if light { &mut self.light } else { &mut self.renderer };
        if slot.as_ref().is_none_or(|r| r.render_size() != (width, height)) {
            *slot = None;
            let format = if light { wgpu::TextureFormat::Rgba16Float } else { wgpu::TextureFormat::Rgba8UnormSrgb };
            let made = HeadlessRenderer::builder().size(width, height).color_format(format).lazy(true).build();
            *slot = Some(made.map_err(RuntimeError::EngineUnavailable)?);
        }
        Ok(slot.as_mut().unwrap())
    }

    fn colour(&mut self, state: &AppState, posed: &HashMap<String, Posed>, req: &CaptureRequest, flat: bool) -> Result<image::RgbImage, RuntimeError> {
        let (mut scene, camera) = self.scene(state, posed, req, flat)?;
        let renderer = self.renderer(req.width, req.height, !flat)?;
        let rgb = if flat {
            renderer.render_to_rgba(&mut scene, &camera).as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect()
        } else {
            renderer.render(&mut scene, &camera);
            let light = read_back(renderer, &renderer.target().color_texture, wgpu::TextureAspect::All, req.width, req.height, 8);
            self.tone.picture(&light)
        };
        Ok(image::RgbImage::from_raw(req.width, req.height, rgb).expect("the target has the size asked for"))
    }

    /// From the depth buffer, as the distance along the ray.
    fn depth(
        &mut self,
        state: &AppState,
        posed: &HashMap<String, Posed>,
        req: &CaptureRequest,
    ) -> Result<image::ImageBuffer<image::Luma<u16>, Vec<u16>>, RuntimeError> {
        let (mut scene, camera) = self.scene(state, posed, req, true)?;
        let renderer = self.renderer(req.width, req.height, false)?;
        renderer.render(&mut scene, &camera);
        let z = read_depth(renderer, req.width, req.height);
        let (w, h) = (req.width as f32, req.height as f32);
        let up = (camera.fov / 2.0).tan();
        Ok(image::ImageBuffer::from_fn(req.width, req.height, |x, y| {
            let z = z[(y * req.width + x) as usize];
            let along = NEAR * FAR / (FAR - z * (FAR - NEAR));
            let (dx, dy) = (((x as f32 + 0.5) / w * 2.0 - 1.0) * up * w / h, ((y as f32 + 0.5) / h * 2.0 - 1.0) * up);
            let distance = along * (1.0 + dx * dx + dy * dy).sqrt();
            image::Luma([((1.0 - distance / DEPTH_FAR_M).clamp(0.0, 1.0) * 65535.0).round() as u16])
        }))
    }

    fn scene(
        &mut self,
        state: &AppState,
        posed: &HashMap<String, Posed>,
        req: &CaptureRequest,
        flat: bool,
    ) -> Result<(Scene, PerspectiveCamera), RuntimeError> {
        let doc = state.active_scene().ok_or(RuntimeError::NoActiveScene)?;
        let mut scene = Scene::new();
        scene.background = if flat { Color::BLACK } else { srgb([0.62, 0.68, 0.74]) };
        if !flat {
            scene.add_light(AmbientLight::new(Color::WHITE, 400.0 * EXPOSURE * std::f32::consts::PI));
            for l in doc.effective_lights(state.active_cut(), state.active_anchor).values() {
                let (from, to) = (Vector3::new(l.pos[0], l.pos[1], l.pos[2]), Vector3::new(l.target[0], l.target[1], l.target[2]));
                if l.kind == "point" {
                    let mut light = PointLight::new(hex(&l.color_hex), l.intensity * 100_000.0 * EXPOSURE / (4.0 * std::f32::consts::PI));
                    light.cast_shadow = l.cast_shadow;
                    let mut light = Object3D::light(light);
                    light.position = from;
                    scene.add(light);
                } else {
                    let mut light = DirectionalLight::new(hex(&l.color_hex), l.intensity * 4_000.0 * EXPOSURE);
                    light.direction = (to - from).normalize();
                    light.cast_shadow = l.cast_shadow;
                    (light.shadow.map_size, light.shadow.cascades, light.shadow.cascade_distance) = (2048, 4, 30.0);
                    light.shadow.normal_bias = 0.02;
                    scene.add_light(light);
                }
            }
        }
        for p in state.effective_placements().iter().filter(|p| p.visible) {
            let Some(at) = posed.get(&p.id).filter(|at| at.shown) else { continue };
            let asset = state.compiled.get(&p.id).or_else(|| state.library.get(&p.asset_id));
            let paint = flat.then(|| {
                let [r, g, b] = mask_rgb(&p.id);
                let mut m = BasicMaterial::new(Color::from_hex(u32::from_be_bytes([0, r, g, b])));
                m.tone_mapped = false;
                Arc::new(Material::Basic(m))
            });
            let mut part = |geometry: BufferGeometry, color: Color, local: Mat4| {
                let material = paint.clone().unwrap_or_else(|| Arc::new(rough(color)));
                let mut mesh = Object3D::mesh(Mesh::from_arc(Arc::new(geometry), material));
                mesh.set_matrix(matrix(at.root * local));
                (mesh.cast_shadow, mesh.receive_shadow) = (true, true);
                scene.add(mesh);
            };
            let wall = srgb([0.85, 0.83, 0.78]);
            match asset.map(|a| a.source_uri.as_str()) {
                Some("builtin:room") => {
                    let flat = Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2);
                    part(PlaneGeometry::new(14.0, 14.0), srgb([0.55, 0.5, 0.45]), flat);
                    part(BoxGeometry::new(14.0, 4.0, 0.1), wall, Mat4::from_translation([0.0, 2.0, -4.5].into()));
                }
                Some("builtin:box") => {
                    let color = p.material_overrides.get("color").map_or(wall, |c| hex(c));
                    part(BoxGeometry::new(1.0, 1.0, 1.0), color, Mat4::from_translation([0.0, 0.5, 0.0].into()));
                }
                Some(uri) if !uri.starts_with("builtin:") => self.place(&mut scene, uri, at, paint)?,
                _ => return Err(RuntimeError::Asset(format!("`{}` is not in this spike", p.asset_id))),
            }
        }
        let cam = &state.active_camera;
        let mut camera = PerspectiveCamera::new(cam.vertical_fov_rad().to_degrees(), req.width as f32 / req.height as f32, NEAR, FAR);
        camera.position = Vector3::new(cam.pos[0], cam.pos[1], cam.pos[2]);
        camera.look_at(Vector3::new(cam.target[0], cam.target[1], cam.target[2]));
        let mut turned = Transform::from_translation(cam.pos.into()).looking_at(cam.target.into(), ragatta_runtime::bevy::math::Vec3::Y);
        turned.rotate_local_z(-cam.roll_deg.to_radians());
        let up = turned.up();
        camera.up = Vector3::new(up.x, up.y, up.z);
        Ok((scene, camera))
    }

    fn place(&mut self, scene: &mut Scene, uri: &str, at: &Posed, paint: Option<Arc<Material>>) -> Result<(), RuntimeError> {
        if !self.models.contains_key(uri) {
            let model = model::load(&PathBuf::from(uri)).map_err(|e| RuntimeError::Asset(format!("{uri}: {e}")))?;
            self.models.insert(uri.into(), model);
        }
        // three.js takes some signs out of names.
        let by_name: HashMap<_, _> = at.nodes.iter().map(|(name, at)| (sanitize_node_name(name), *at)).collect();
        for id in model::instance(&self.models[uri], &mut scene.arena) {
            scene.arena.add_child(scene.root, id);
            let node = scene.arena.get_mut(id).unwrap();
            // Joints stand on their own here, each at its place in the scene.
            node.set_matrix(matrix(by_name.get(&node.name).copied().unwrap_or(at.root)));
            node.matrix_auto_update = false;
            (node.cast_shadow, node.receive_shadow) = (true, true);
            let (material, influences, names) = match &mut node.kind {
                ObjectKind::SkinnedMesh(m) => (&mut m.material, &mut m.morph_influences, &m.morph_target_dictionary),
                ObjectKind::Mesh(m) => (&mut m.material, &mut m.morph_influences, &m.morph_target_dictionary),
                _ => continue,
            };
            if let Some(paint) = &paint {
                *material = paint.clone();
            }
            for (name, i) in names {
                influences[*i] = at.weights.get(name).copied().unwrap_or(0.0);
            }
            if let ObjectKind::SkinnedMesh(mesh) = &mut node.kind
                && mesh.morph_influences.len() > 64
            {
                only_used_shapes(mesh);
            }
        }
        Ok(())
    }
}

/// threers blends the first 64 shapes of a mesh and ignores the rest, so it gets a mesh that has only the shapes in use.
fn only_used_shapes(mesh: &mut threers::core::SkinnedMesh) {
    let used: Vec<_> = (0..mesh.morph_influences.len()).filter(|i| mesh.morph_influences[*i] != 0.0).collect();
    let mut geometry = (*mesh.geometry).clone();
    for targets in geometry.morph_attributes.values_mut() {
        *targets = used.iter().map(|i| targets[*i].clone()).collect();
    }
    geometry.morph_attributes.retain(|_, targets| !targets.is_empty());
    geometry.bump_version();
    mesh.morph_influences = used.iter().map(|i| mesh.morph_influences[*i]).collect();
    mesh.geometry = Arc::new(geometry);
}

/// The depth buffer of the last picture, row by row. threers has no call for it.
fn read_depth(renderer: &HeadlessRenderer, width: u32, height: u32) -> Vec<f32> {
    let bytes = read_back(renderer, &renderer.target().depth_texture, wgpu::TextureAspect::DepthOnly, width, height, 4);
    bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

fn read_back(renderer: &HeadlessRenderer, texture: &wgpu::Texture, aspect: wgpu::TextureAspect, width: u32, height: u32, size: u32) -> Vec<u8> {
    let (device, queue) = (renderer.device(), renderer.queue());
    let row = (width * size).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect },
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("the texture can be read"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("the device answers");
    let bytes = buffer.slice(..).get_mapped_range().expect("it is mapped");
    bytes.chunks(row as usize).flat_map(|r| &r[..(width * size) as usize]).copied().collect()
}
