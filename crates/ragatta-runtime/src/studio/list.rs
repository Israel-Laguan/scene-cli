//! What a picture shows, as a list of things to draw: meshes, places, skins, face weights, materials and lights. It is made from the
//! state and the model files alone, so nothing of it depends on the renderer, which decides nothing and needs to know nothing else
//! but the camera and its finish.

use super::dress::dress;
use super::stage::{Stage, Stand};
use super::util::{box_color, camera_rotation, hex_color, looking, texture_asset_path};
use super::*;
use bevy::math::{EulerRot, Quat, Vec3};
use ragatta_capture::tree::{Model, Place, Tree};
use ragatta_core::{AssetDef, post::Sheen};

/// sRGB and alpha.
pub(super) type Rgba = [f32; 4];

pub(super) struct Picture {
    pub background: Rgba,
    /// White light from everywhere, in cd/m².
    pub ambient: f32,
    pub lights: Vec<Light>,
    pub things: Vec<Thing>,
    pub specks: Vec<Speck>,
}

pub(super) struct Light {
    pub from: Vec3,
    pub to: Vec3,
    pub color: Rgba,
    pub power: Power,
    pub shadow: bool,
}

pub(super) enum Power {
    /// A point that shines in all directions, in lumens.
    Lumen(f32),
    /// Parallel light, in lux.
    Lux(f32),
}

/// A particle: a flat [`Shape::Card`] of one colour that faces the camera.
#[derive(PartialEq)]
pub(super) struct Speck {
    pub at: Place,
    pub color: Rgba,
}

/// A placement.
#[derive(PartialEq)]
pub(super) struct Thing {
    pub id: String,
    /// Where its nodes are and which are hidden. It is only the root for what has no model file.
    pub tree: Tree,
    /// False for one that is here because another one needs it.
    pub shown: bool,
    /// The model file, as `/` and the files in it see it.
    pub file: Option<String>,
    /// Files with more skinned meshes on the joints of this model.
    pub garments: Vec<Garment>,
    /// What is drawn of it. Parts of hidden nodes are left out.
    pub parts: Vec<Part>,
    /// A node whose own meshes and lights are not drawn, but the nodes below it are.
    pub bare: Option<usize>,
    /// Image files that must be there, also if no part shows them.
    pub textures: Vec<String>,
    /// For one that turns with the camera: the point that it turns about, from its root in metres.
    pub turns_about: Option<Vec3>,
}

pub(super) struct Garment {
    pub file: String,
    pub model: Arc<Model>,
}

impl PartialEq for Garment {
    fn eq(&self, other: &Self) -> bool {
        self.file == other.file && Arc::ptr_eq(&self.model, &other.model)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Part {
    /// The node that it hangs on.
    pub node: usize,
    /// Where it is there.
    pub at: Place,
    pub shape: Shape,
    pub look: Look,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Shape {
    /// Lies flat and faces up.
    Floor([f32; 2]),
    Box([f32; 3]),
    Ball {
        radius: f32,
    },
    /// Stands upright. The length is without the round ends.
    Capsule {
        radius: f32,
        length: f32,
    },
    /// A square metre that stands upright and faces +Z.
    Card,
    /// This part of the mesh of the node, counted as in the file. The model knows its skin, and the tree its face weights.
    Own(usize),
    /// A part of a garment, moved by the joints of the one that wears it.
    Worn {
        garment: usize,
        /// The node and the part in the model of the garment, which also has the inverse bind matrices.
        node: usize,
        part: usize,
        /// The node of the wearer for each joint of the skin.
        joints: Vec<usize>,
        weights: Vec<f32>,
    },
}

/// What is different from the material of the file. A shape without a file has a white, rough and opaque one.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Look {
    pub color: Option<Rgba>,
    pub texture: Texture,
    /// The colour as it is, without light and shadow.
    pub unlit: bool,
    /// Visible through the alpha of its texture.
    pub blend: bool,
    pub both_sides: bool,
    pub sheen: Option<Sheen>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) enum Texture {
    #[default]
    Kept,
    Gone,
    /// This image file, tiled.
    File(String),
    /// Only the outline of this image file: what has an alpha of at least one half.
    Outline(String),
}

impl Look {
    pub fn plain(color: Rgba) -> Self {
        Self { color: Some(color), ..Self::default() }
    }

    /// One colour in place of everything that the material has.
    pub fn flat(color: Rgba) -> Self {
        Self { texture: Texture::Gone, unlit: true, ..Self::plain(color) }
    }
}

/// A picture as it is drawn, and what else is known of it.
#[derive(Resource)]
pub(super) struct Shown {
    pub picture: Picture,
    /// How the placements stand, for whoever measures them.
    pub stage: Stage,
    /// Placements whose model file lacks the node that their asset names.
    pub waits: Vec<String>,
    /// The first thing that the models do not allow. The rest of the picture is as if it was not asked for.
    pub error: Option<RuntimeError>,
}

const fn rgb(r: f32, g: f32, b: f32) -> Rgba {
    [r, g, b, 1.]
}

const WHITE: Rgba = rgb(1., 1., 1.);

/// Lists the active scene for `pass`. With `only`, one placement is shown alone.
pub(super) fn list(kept: &mut models::Kept, state: &AppState, pass: RenderPassMode, only: Option<&str>) -> Result<Shown, RuntimeError> {
    // Mask and depth are both flat unlit passes: no lights, no textures and a black background.
    let flat = matches!(pass, RenderPassMode::SemanticMask | RenderPassMode::Depth);
    let eye = Vec3::from(state.active_camera.pos);
    let background = if flat { rgb(0., 0., 0.) } else { rgb(0.62, 0.68, 0.74) };
    let mut picture = Picture { background, ambient: if flat { 0. } else { 400. }, lights: vec![], things: vec![], specks: vec![] };
    let mut stage = Stage { stands: BTreeMap::new(), camera: Some(eye), fitted: std::mem::take(&mut kept.fitted) };
    let (mut waits, mut error) = (vec![], None);
    let Some(scene) = state.active_scene() else { return Ok(Shown { picture, stage, waits, error }) };
    if !flat {
        picture.lights = scene.effective_lights(state.active_cut(), state.active_anchor).values().map(light).collect();
        picture.specks = state.particles.iter().map(|p| speck(p, eye)).collect();
    }
    let all = state.effective_placements();
    let shown: Vec<bool> = all.iter().map(|p| p.visible && only.is_none_or(|id| id == p.id)).collect();
    let needed = closure(&all, &shown);
    for ((p, shown), _) in all.iter().zip(shown).zip(needed).filter(|(_, needed)| *needed) {
        let paint = flat.then(|| if pass == RenderPassMode::Depth { WHITE } else { mask_color(&p.id) });
        let Some((stand, thing)) = thing(kept, state, scene, p, paint, &mut error)? else {
            waits.push(p.id.clone());
            continue;
        };
        picture.things.push(Thing { shown, ..thing });
        stage.stands.insert(p.id.clone(), stand);
    }
    // Once every pose and clip is in the joints, constraints, sockets and scores move them.
    if waits.is_empty()
        && stage.stands.values().any(|s| constrained(&s.placed.placement))
        && let Err(e) = performance::play(&mut stage)
    {
        error.get_or_insert(e);
    }
    for thing in &mut picture.things {
        thing.tree = stage[&thing.id].tree.clone();
        let size = stage[&thing.id].socket_size();
        thing.turns_about = thing.turns_about.map(|pivot| pivot * size);
    }
    kept.fitted = std::mem::take(&mut stage.fitted);
    Ok(Shown { picture, stage, waits, error })
}

fn light(l: &ragatta_core::LightDef) -> Light {
    Light {
        from: l.pos.into(),
        to: l.target.into(),
        color: hex_color(&l.color_hex).unwrap_or(WHITE),
        power: if l.kind == "point" { Power::Lumen(l.intensity * 100_000.) } else { Power::Lux(l.intensity * 4_000.) },
        shadow: l.cast_shadow,
    }
}

/// shortcut: mask and depth have no particles, so the cel outline ignores them (they are not scene objects), and they have neither
/// soft edges nor an order; upgrade if a scene needs alpha-blended smoke.
fn speck(p: &ragatta_core::Particle, eye: Vec3) -> Speck {
    let ([r, g, b], at) = (p.color, Vec3::from(p.pos));
    // A card faces +Z; looking away from the camera turns that face towards it.
    let away = at + (at - eye) - at;
    Speck { at: Place { translation: at, rotation: looking(away), scale: Vec3::splat(p.size_m) }, color: rgb(r, g, b) }
}

pub(super) fn mask_color(id: &str) -> Rgba {
    let [r, g, b] = mask_rgb(id).map(|v| f32::from(v) / 255.);
    rgb(r, g, b)
}

/// Whether constraints, sockets or a score move a placement or what hangs on it.
fn constrained(p: &Placement) -> bool {
    p.score.is_some() || !p.sockets.is_empty() || p.look_at.is_some() || p.aim_at.is_some() || !p.contacts.is_empty()
}

/// The shown placements plus, transitively, every socket parent, grip and lookAt/aimAt/score target they depend on (projected hidden),
/// so a socketed prop still finds its hand in a silhouette pass or under a hidden parent.
fn closure(all: &[Placement], shown: &[bool]) -> Vec<bool> {
    let index: HashMap<&str, usize> = all.iter().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect();
    let mut needed = shown.to_vec();
    let mut stack: Vec<usize> = (0..all.len()).filter(|&i| shown[i]).collect();
    while let Some(i) = stack.pop() {
        let p = &all[i];
        let parents =
            all.iter().filter(|q| q.sockets.iter().any(|s| s.placement_id == p.id) || q.score.as_ref().is_some_and(|s| s.prop.as_ref() == Some(&p.id)));
        let parents = parents.map(|q| q.id.as_str());
        let targets = p.look_at.iter().map(|l| &l.target).chain(p.aim_at.iter().map(|a| &a.target)).filter_map(|t| t.bone()).map(|(id, _)| id);
        let watched = performance::watched(p, all);
        for j in parents.chain(targets).chain(watched.iter().map(String::as_str)).filter_map(|id| index.get(id).copied()).collect::<Vec<_>>() {
            if !needed[j] {
                needed[j] = true;
                stack.push(j);
            }
        }
    }
    needed
}

/// A placement before constraints, sockets and scores. `paint` is the one colour that a mask or depth pass gives it. What its model
/// does not allow goes to `error`. None if the model lacks the node that the asset names.
fn thing(
    kept: &mut models::Kept,
    state: &AppState,
    scene: &SceneDoc,
    p: &Placement,
    paint: Option<Rgba>,
    error: &mut Option<RuntimeError>,
) -> Result<Option<(Stand, Thing)>, RuntimeError> {
    let asset = state.compiled.get(&p.id).or_else(|| state.library.get(&p.asset_id));
    let t = &p.transform;
    let rotation = Quat::from_euler(EulerRot::XYZ, t.rot[0], t.rot[1], t.rot[2]);
    // T-049: the asset's pivot point lands on the placement position, turned and scaled with the placement (every asset kind).
    let pivot = asset.map_or(Vec3::ZERO, |a| Vec3::from(a.pivot));
    let at = Place { translation: Vec3::from(t.pos) - rotation * (pivot * Vec3::from(t.scale)), rotation, scale: Vec3::from(t.scale) };
    let placed = Placed {
        id: p.id.clone(),
        landmarks: vec![],
        pivot: pivot * Vec3::from(t.scale),
        forward: asset.and_then(|a| a.forward_axis).map_or(Vec3::Z, Vec3::from),
        bone_map: asset.map(|a| a.joint_nodes()).unwrap_or_default(),
        rig_profile: asset.and_then(|a| a.rig_profile.clone()),
        sockets: asset.map(|a| a.model_sockets.clone()).unwrap_or_default(),
        unit_scale: asset.map_or(1.0, |a| a.unit_scale),
        placement: p.clone(),
    };
    // Mask and depth passes paint their own colour.
    let plain = |r, g, b| paint.map_or(Look::plain(rgb(r, g, b)), Look::flat);
    let part = |shape, y, z, look| Part { node: 0, at: Place { translation: Vec3::new(0., y, z), ..Place::IDENTITY }, shape, look };
    let (at, parts) = match asset {
        Some(a) if a.source_uri == "builtin:room" => {
            let (floor, wall) = (plain(0.55, 0.5, 0.45), plain(0.85, 0.83, 0.78));
            (at, vec![part(Shape::Floor([14., 14.]), 0., 0., floor), part(Shape::Box([14., 4., 0.1]), 2., -4.5, wall)])
        }
        // F-010: unit cube resting on y=0; the placement's scale is its size in metres (furniture stand-ins).
        Some(a) if a.source_uri == "builtin:box" => {
            // A bad `color` must not fail the passes that do not show it.
            let own = if paint.is_none() { box_color(a, p)? } else { None };
            (at, vec![part(Shape::Box([1.; 3]), 0.5, 0., own.map_or_else(|| plain(0.85, 0.83, 0.78), Look::plain))])
        }
        Some(a) if a.source_uri == SPRITE => {
            let (facing, look) = (camera_rotation(&state.active_camera), sprite(a, p, paint)?);
            let textures = match &look.texture {
                Texture::File(file) | Texture::Outline(file) => vec![file.clone()],
                _ => vec![],
            };
            // The placement's own rotation is replaced by the camera's; the pivot turns with it.
            let at = Place { translation: Vec3::from(t.pos) - facing * placed.pivot, rotation: facing, ..at };
            let about = placed.pivot;
            let (stand, thing) = bare(placed, at, vec![part(Shape::Card, 0., 0., look)]);
            return Ok(Some((Stand { facing: Some(facing), ..stand }, Thing { textures, turns_about: Some(about), ..thing })));
        }
        Some(a) if !a.source_uri.starts_with("builtin:") => return dress(kept, scene, a, p, (at, placed), paint, error),
        // Unknown asset id: visible placeholder instead of silently dropping it.
        _ => (at, vec![part(Shape::Capsule { radius: 0.25, length: 1.2 }, 0.85, 0., plain(1., 0., 1.))]),
    };
    Ok(Some(bare(placed, at, parts)))
}

/// One without a model file.
pub(super) fn bare(placed: Placed, at: Place, parts: Vec<Part>) -> (Stand, Thing) {
    let mut stand = Stand::bare(placed);
    stand.tree.places[0] = at;
    let (id, tree) = (stand.placed.id.clone(), stand.tree.clone());
    (stand, Thing { id, tree, shown: true, file: None, garments: vec![], parts, bare: None, textures: vec![], turns_about: None })
}

/// T-066: a camera-facing textured quad placed like any other asset, so cut overrides, history and sockets apply.
const SPRITE: &str = "builtin:sprite";

/// The `color` slot of a sprite is a PNG path (alpha-blended in pbr) or a `#hex` flat colour. Mask and depth passes keep only the
/// texels with alpha >= 0.5, painted flat, so transparent texels neither count toward the silhouette nor occlude depth.
fn sprite(asset: &AssetDef, p: &Placement, paint: Option<Rgba>) -> Result<Look, RuntimeError> {
    let slot = p.material_overrides.get("color").or_else(|| asset.material_slots.get("color"));
    let look = Look { both_sides: true, ..Look::flat(paint.unwrap_or(WHITE)) };
    Ok(match slot {
        // A bad `#` value must not fail the passes that do not show it (as for `builtin:box`).
        Some(v) if v.starts_with('#') && paint.is_none() => {
            let color = hex_color(v).ok_or_else(|| RuntimeError::Asset(format!("{SPRITE} slot `color`: invalid colour `{v}`")))?;
            Look { color: Some(color), ..look }
        }
        Some(v) if !v.starts_with('#') => {
            let file = texture_asset_path(v);
            Look { texture: if paint.is_some() { Texture::Outline(file) } else { Texture::File(file) }, blend: paint.is_none(), ..look }
        }
        _ => look,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Mat4;
    use ragatta_core::{Diff, reconcile};
    use serde_json::{Value, json};
    use std::path::Path;

    /// Writes a model with one skinned triangle that has two face shapes. Every node in `nodes` can use it as mesh 0 and skin 0,
    /// whose joint is node 0.
    fn write(dir: &Path, name: &str, nodes: Value, top: Value) -> String {
        let floats = |v: &[f32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
        let points = floats(&[0., 0., 0., 1., 0., 0., 0., 1., 0.]);
        let bin = [points, floats(&[1., 0., 0., 0.].repeat(3)), floats(&Mat4::IDENTITY.to_cols_array()), vec![0; 12]].concat();
        std::fs::write(dir.join("one.bin"), &bin).unwrap();
        let view = |from: usize, bytes: usize| json!({"buffer": 0, "byteOffset": from, "byteLength": bytes});
        let accessor = |view: usize, of: u32, count: usize, kind: &str| json!({"bufferView": view, "componentType": of, "count": count, "type": kind});
        let mut points = accessor(0, 5126, 3, "VEC3");
        (points["min"], points["max"]) = (json!([0, 0, 0]), json!([1, 1, 0]));
        let doc = json!({
            "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": top}], "nodes": nodes,
            "materials": [{"name": "cloth"}, {"name": "lace", "alphaMode": "BLEND", "pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 0.5]}}],
            "meshes": [{"weights": [0, 0.25], "extras": {"targetNames": ["wide", "tall"]}, "primitives": [
                {"material": 0, "attributes": {"POSITION": 0, "JOINTS_0": 3, "WEIGHTS_0": 1}, "targets": [{"POSITION": 0}, {"POSITION": 0}]},
                {"material": 1, "attributes": {"POSITION": 0, "JOINTS_0": 3, "WEIGHTS_0": 1}, "targets": [{"POSITION": 0}, {"POSITION": 0}]}]}],
            "skins": [{"joints": [0], "inverseBindMatrices": 2}],
            "buffers": [{"uri": "one.bin", "byteLength": bin.len()}],
            "bufferViews": [view(0, 36), view(36, 48), view(84, 64), view(148, 12)],
            "accessors": [points, accessor(1, 5126, 3, "VEC4"), accessor(2, 5126, 1, "MAT4"), accessor(3, 5121, 3, "VEC4")],
        });
        let path = dir.join(name);
        std::fs::write(&path, doc.to_string()).unwrap();
        path.display().to_string()
    }

    fn listed(asset: Value, placement: Value, pass: RenderPassMode) -> Shown {
        let asset = serde_json::from_value(asset).unwrap();
        let scene = serde_json::from_value(json!({"schemaVersion": 2, "id": "S", "name": "S", "placements": {"a": placement}})).unwrap();
        let state = reconcile(&AppState::default(), Diff::ImportAsset { asset }).unwrap().0;
        let state = reconcile(&state, Diff::LoadScene { scene }).unwrap().0;
        list(&mut Default::default(), &state, pass, None).unwrap()
    }

    #[test]
    fn a_garment_is_listed_on_the_joints_of_its_wearer_with_its_own_materials_and_weights() {
        let dir = tempfile::tempdir().unwrap();
        let skinned = |name: &str| json!({"name": name, "mesh": 0, "skin": 0});
        let body = write(dir.path(), "body.gltf", json!([{"name": "hip"}, skinned("skin"), {"name": "hat"}]), json!([2, 0, 1]));
        // The joint has another number here.
        let coat = write(dir.path(), "coat.gltf", json!([{"name": "hip"}, skinned("coat")]), json!([0, 1]));
        let provenance = json!({"author": "A", "sourceUrl": "u", "version": "1", "license": "CC0-1.0"});
        let variants = json!({"coat": {"kind": "skin", "sourceUri": coat, "provenance": provenance}});
        let asset = json!({"id": "A", "name": "a", "sourceUri": body, "assembly": {"skeleton": "s", "slots": {"top": {"variants": variants}}}});
        let placement = json!({"id": "a", "assetId": "A", "morphWeights": {"wide": 0.65}, "materialOverrides": {"cloth": "#ff0000", "lace": "#00ff00"}});
        let shown = listed(asset.clone(), placement.clone(), RenderPassMode::PbrLit);
        assert!(shown.error.is_none(), "{:?}", shown.error);
        let thing = &shown.picture.things[0];
        let (hip, skin) = (thing.tree.model.find("hip").unwrap(), thing.tree.model.find("skin").unwrap());
        let (red, green) = (Look { texture: Texture::Gone, ..Look::plain([1., 0., 0., 1.]) }, Look::plain([0., 1., 0., 0.5]));
        let worn = |part| Shape::Worn { garment: 0, node: 1, part, joints: vec![hip], weights: vec![0.65, 0.25] };
        let parts: Vec<_> = thing.parts.iter().map(|p| (p.node, p.shape.clone(), p.look.clone())).collect();
        assert_eq!(parts, [(skin, Shape::Own(0), red.clone()), (skin, Shape::Own(1), green.clone()), (0, worn(1), green), (0, worn(0), red)]);
        assert_eq!(thing.tree.weights[skin], [0.65, 0.25]);
        let mask = listed(asset, placement, RenderPassMode::SemanticMask).picture;
        assert!(mask.lights.is_empty() && mask.things[0].parts.iter().all(|p| p.look == Look::flat(mask_color("a"))));
    }

    #[test]
    fn a_node_of_a_model_is_listed_without_the_mesh_that_it_hangs_on() {
        let dir = tempfile::tempdir().unwrap();
        let mesh = |name: &str, children: Value| json!({"name": name, "mesh": 0, "children": children});
        let nodes = json!([mesh("shelf", json!([1, 2])), {"name": "cup", "mesh": 0}, {"name": "book", "mesh": 0}]);
        let shelf = write(dir.path(), "shelf.gltf", nodes, json!([0]));
        let asset = |node: &str| json!({"id": "A", "name": "a", "sourceUri": shelf, "sourceNode": node});
        let shown = listed(asset("cup"), json!({"id": "a", "assetId": "A"}), RenderPassMode::PbrLit);
        let (thing, find) = (&shown.picture.things[0], |name| shown.picture.things[0].tree.model.find(name));
        assert!(thing.parts.iter().all(|p| Some(p.node) == find("cup")) && thing.parts.len() == 2);
        assert_eq!(thing.bare, find("shelf"));
        let whole = listed(asset("shelf"), json!({"id": "a", "assetId": "A"}), RenderPassMode::PbrLit);
        assert!(whole.picture.things[0].parts.len() == 6 && whole.picture.things[0].bare.is_none(), "nothing hangs on the root itself");
        let none = listed(asset("plate"), json!({"id": "a", "assetId": "A"}), RenderPassMode::PbrLit);
        assert!(none.picture.things.is_empty() && none.waits == ["a"]);
    }
}
