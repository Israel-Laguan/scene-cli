//! Draw a USD stage of the street kit with threers, from the cameras that the stage has.
//!
//!     cargo run --release -- STAGE.usda OUT_FOLDER [--camera NAME]... [--size 1600x900]
//!
//! threers opens the stage and turns its PointInstancer into instanced meshes, but leaves their textures to the caller.
//! It also points a DistantLight down where USD has it look along -Z. Both are put right here.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use threers::core::ObjectKind;
use threers::lights::{Light, ShadowType};
use threers::loaders::UsdLoader;
use threers::loaders::usd::{ComposeOptions, FileResolver, UsdLayer, UsdPrim, to_scene};
use threers::prelude::*;

type Fail = Box<dyn std::error::Error>;

/// The textures of a material, by the names that tools/usd_city/assets.py gives the nodes.
struct Maps {
    colour: Option<Arc<Texture>>,
    normal: Option<Arc<Texture>>,
    orm: Option<Arc<Texture>>,
    glow: Option<Arc<Texture>>,
}

struct Library {
    /// Every picture below the stage, by its file name. threers does not say which folder an asset's path starts from.
    files: HashMap<String, PathBuf>,
    loaded: HashMap<(PathBuf, bool), Arc<Texture>>,
}

impl Library {
    fn texture(&mut self, file: &Path, colour: bool) -> Result<Arc<Texture>, Fail> {
        if let Some(t) = self.loaded.get(&(file.to_path_buf(), colour)) {
            return Ok(t.clone());
        }
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let image = threers::utils::jpeg::decode_jpeg(&bytes).map_err(|e| format!("{}: {e:?}", file.display()))?;
        let format = if colour { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
        let texture = Arc::new(Texture::new(image.width, image.height, format, image.rgba));
        self.loaded.insert((file.to_path_buf(), colour), texture.clone());
        Ok(texture)
    }

    /// The maps of a prototype: follow its material binding, and read the file of each texture node.
    fn maps(&mut self, layer: &UsdLayer, prototype: &UsdPrim, path: &str) -> Result<Maps, Fail> {
        let bound = prototype.value("material:binding").map(|v| v.flat_tokens().join("")).ok_or_else(|| format!("{path} has no material"))?;
        // Composition keeps the path in the city, or the one inside the asset.
        let look = bound.rsplit("/Looks/").next().unwrap_or_default().to_string();
        let material = layer.prim_at(&bound).or_else(|| layer.prim_at(&format!("{path}/Looks/{look}"))).ok_or_else(|| format!("no material at {bound}"))?;
        let mut get = |node: &str, colour: bool| -> Result<Option<Arc<Texture>>, Fail> {
            let Some(shader) = material.children.iter().find(|c| c.name == node) else { return Ok(None) };
            let Some(file) = shader.value("inputs:file").and_then(|v| v.as_str().map(str::to_string)) else { return Ok(None) };
            let short = file.trim_matches('@').rsplit('/').next().unwrap_or_default();
            let full = self.files.get(short).cloned().ok_or_else(|| format!("{path} wants {file}, which is not there"))?;
            self.texture(&full, colour).map(Some)
        };
        Ok(Maps { colour: get("Colour", true)?, normal: get("Normal", false)?, orm: get("Orm", false)?, glow: get("Glow", true)? })
    }
}

fn find_pictures(folder: &Path, files: &mut HashMap<String, PathBuf>) -> Result<(), Fail> {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            find_pictures(&path, files)?;
        } else if path.extension().is_some_and(|e| e == "jpg")
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
        {
            files.insert(name.to_string(), path.clone());
        }
    }
    Ok(())
}

fn dress(material: &mut Arc<Material>, maps: Maps, glow: f32) {
    let mut m = StandardMaterial::new(Color::WHITE);
    m.roughness = 1.0;
    m.metalness = 1.0;
    m.map = maps.colour;
    m.normal_map = maps.normal;
    m.ao_map = maps.orm.clone();
    m.roughness_map = maps.orm.clone();
    m.metalness_map = maps.orm;
    if let Some(t) = maps.glow {
        m.emissive = Color::WHITE;
        m.emissive_intensity = glow;
        m.emissive_map = Some(t);
    }
    *material = Arc::new(Material::Standard(m));
}

fn main() -> Result<(), Fail> {
    let mut words = std::env::args().skip(1);
    let (mut names, mut plain, mut size) = (Vec::new(), Vec::new(), (1600u32, 900u32));
    while let Some(w) = words.next() {
        match w.as_str() {
            "--camera" => names.push(words.next().ok_or("--camera needs a name")?),
            "--size" => {
                let s = words.next().ok_or("--size needs WIDTHxHEIGHT")?;
                let (a, b) = s.split_once('x').ok_or("--size needs WIDTHxHEIGHT")?;
                size = (a.parse()?, b.parse()?);
            }
            _ => plain.push(w),
        }
    }
    let [stage, out] = plain.as_slice() else { return Err("usage: usd-city STAGE.usda OUT_FOLDER [--camera NAME]... [--size 1600x900]".into()) };
    let (stage, out) = (Path::new(stage), Path::new(out));
    std::fs::create_dir_all(out)?;
    let title = stage.file_stem().and_then(|s| s.to_str()).unwrap_or("stage").to_string();
    let night = title.contains("night");

    let began = Instant::now();
    let layer = UsdLoader::open_layer(&std::fs::read(stage)?, stage.to_str().ok_or("the path is not text")?, &FileResolver, &ComposeOptions::default())?;
    let mut usd = to_scene(&layer);
    println!("composed {title} in {:.1} s", began.elapsed().as_secs_f32());

    let mut library = Library { files: HashMap::new(), loaded: HashMap::new() };
    find_pictures(stage.parent().unwrap_or(Path::new(".")), &mut library.files)?;
    let root = layer.prims.first().ok_or("the stage is empty")?;
    let mut scene = Scene::new();
    scene.arena = std::mem::take(&mut usd.arena);
    scene.root = scene.arena.insert(Object3D::group());
    for &r in &usd.roots {
        scene.arena.add_child(scene.root, r);
    }
    let mut ids = Vec::new();
    scene.arena.traverse(scene.root, &mut |id, _| ids.push(id));
    let mut dome = None;
    let (mut pieces, mut kinds, mut triangles, mut lamps) = (0, 0, 0, 0);
    for id in ids {
        let Some(object) = scene.arena.get_mut(id) else { continue };
        object.cast_shadow = true;
        object.receive_shadow = true;
        let name = object.name.clone();
        match &mut object.kind {
            ObjectKind::InstancedMesh(mesh) => {
                let path = format!("/{}/Kit/{name}", root.name);
                // The lit windows of the night have a plain material, which threers already made.
                let Some(prototype) = layer.prim_at(&path) else { continue };
                let maps = library.maps(&layer, prototype, &path)?;
                dress(&mut mesh.material, maps, if night { 1.5 } else { 0.25 });
                mesh.instance_version = Some(1);
                pieces += mesh.transforms.len();
                triangles += mesh.transforms.len() * mesh.geometry.index.as_ref().map_or(0, |i| i.len() / 3);
                kinds += 1;
            }
            ObjectKind::Mesh(mesh) if name == "SkyDome" => {
                let file = library.files.get(&format!("sky-{title}.jpg")).cloned().ok_or("the stage has no sky picture")?;
                let mut m = BasicMaterial::new(Color::WHITE);
                m.map = Some(library.texture(&file, true)?);
                m.side = 2;
                m.render_state.depth_test = false;
                m.render_state.depth_write = Some(false);
                mesh.material = Arc::new(Material::Basic(m));
                object.cast_shadow = false;
                object.receive_shadow = false;
                object.render_order = -1;
                dome = Some(id);
            }
            ObjectKind::Light(light) => match light {
                Light::Directional(sun) => {
                    sun.direction = Vector3::new(0.0, 0.0, -1.0);
                    sun.cast_shadow = !night;
                    sun.shadow.map_size = 2048;
                    sun.shadow.cascades = 4;
                    sun.shadow.cascade_distance = 320.0;
                    sun.shadow.normal_bias = 0.04;
                }
                Light::Point(lamp) => {
                    // A range lets the renderer skip a lamp that is too far away to matter.
                    lamp.distance = if lamp.intensity > 20.0 { 24.0 } else { 9.0 };
                    lamps += 1;
                }
                _ => {}
            },
            _ => {}
        }
    }
    println!("{pieces} pieces of {kinds} kinds, {:.1} million triangles, {} textures, {lamps} lamps", triangles as f32 / 1e6, library.loaded.len());

    let haze = if night { Color::new(0.030, 0.027, 0.034) } else { Color::new(0.56, 0.62, 0.68) };
    scene.background = haze;
    scene.fog.color = haze;
    scene.fog.near = if night { 110.0 } else { 190.0 };
    scene.fog.far = if night { 620.0 } else { 1150.0 };
    scene.fog.mode = 1;
    scene.add_light(HemisphereLight::new(
        if night { Color::new(0.20, 0.26, 0.45) } else { Color::new(0.80, 0.88, 1.0) },
        if night { Color::new(0.10, 0.07, 0.04) } else { Color::new(0.42, 0.36, 0.28) },
        if night { 0.42 } else { 0.9 },
    ));

    let mut renderer = HeadlessRenderer::builder().size(size.0, size.1).build()?;
    println!("drawing on {}", renderer.adapter_info().name);
    renderer.set_msaa(4);
    renderer.renderer().set_tone_mapping(ToneMapping::AcesFilmic, if night { 1.35 } else { 1.2 });
    renderer.renderer().set_shadow_type(ShadowType::PcfSoft);
    renderer.renderer().set_max_lights(1024, 8).ok();
    if night {
        renderer.set_bloom(0.55, 0.9, 1.0);
    }
    renderer.set_ssao(0.9, 0.9);

    for camera in &usd.cameras {
        let wanted = names.is_empty() || names.iter().any(|n| n.eq_ignore_ascii_case(&camera.name));
        let (true, Some(lens)) = (wanted, camera.perspective.clone()) else { continue };
        let prim = layer.prim_at(&format!("/{}/Cameras/{}", root.name, camera.name)).ok_or("a camera without a prim")?;
        let m = prim.value("xformOp:transform").map(|v| v.flat_f32()).filter(|m| m.len() == 16).ok_or("a camera without a matrix")?;
        // USD writes a matrix row by row, and the last row is the place.
        let (eye, back) = (Vector3::new(m[12], m[13], m[14]), Vector3::new(m[8], m[9], m[10]));
        let mut view = lens;
        view.aspect = size.0 as f32 / size.1 as f32;
        view.position = eye;
        view.look_at(Vector3::new(eye.x - back.x, eye.y - back.y, eye.z - back.z));
        // Haze hides everything as far as the dome, so a small one goes with the camera, behind the rest.
        if let Some(sky) = dome.and_then(|id| scene.arena.get_mut(id)) {
            let small = 0.04;
            sky.scale = Vector3::new(small, small, small);
            sky.position = Vector3::new(eye.x - 90.0 * small, eye.y, eye.z - 90.0 * small);
        }
        let began = Instant::now();
        // Textures and light lists settle in the first frame.
        renderer.render(&mut scene, &view);
        let pixels = renderer.render_to_rgba_resolved(&mut scene, &view);
        let file = out.join(format!("{title}-{}.png", camera.name.to_lowercase()));
        std::fs::write(&file, encode_png(size.0, size.1, &pixels))?;
        println!("{} in {:.1} s", file.display(), began.elapsed().as_secs_f32());
    }
    Ok(())
}
