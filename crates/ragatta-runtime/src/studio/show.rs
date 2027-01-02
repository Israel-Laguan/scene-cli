//! Draws a [`Picture`] with Bevy. What is drawn, and where, is decided before: this only makes the entities of it.

use super::list::{Look, Part, Picture, Power, Rgba, Shape, Shown, Speck, Texture, Thing};
use super::util::{descendants, load_texture};
use super::*;
use bevy::gltf::GltfAssetLabel;
use bevy::mesh::morph::{MeshMorphWeights, MorphWeights};
use bevy::mesh::skinning::SkinnedMesh;
use ragatta_capture::tree::{Model, Place, Tree};

/// What a placement needs from files.
#[derive(Component)]
struct Files {
    garments: Vec<Handle<WorldAsset>>,
    textures: HashMap<String, Handle<Image>>,
}

/// A placement whose files have to load before the rest of it is drawn.
#[derive(Component)]
pub(super) struct Waits;

/// The entity of every node of a model.
#[derive(Component)]
struct Nodes(Vec<Entity>);

/// The scene of a garment, by its number in [`Thing::garments`].
#[derive(Component)]
struct GarmentRoot(usize);

/// A garment whose meshes are not on the joints of its wearer yet.
#[derive(Component)]
struct Unworn;

#[derive(Component)]
struct Dot;

fn transform(at: &Place) -> Transform {
    Transform { translation: at.translation, rotation: at.rotation, scale: at.scale }
}

pub(super) fn color([r, g, b, a]: Rgba) -> Color {
    Color::srgba(r, g, b, a)
}

/// Spawns a picture. What needs files is completed by [`apply_ready_gltfs`].
pub(super) fn spawn(world: &mut World, resident: &mut Resident, shown: Shown) {
    let picture = &shown.picture;
    world.insert_resource(GlobalAmbientLight { color: Color::WHITE, brightness: picture.ambient, ..default() });
    for l in &picture.lights {
        let (color, shadow_maps_enabled) = (color(l.color), l.shadow);
        let at = Transform::from_translation(l.from).looking_at(l.to, Vec3::Y);
        match l.power {
            Power::Lumen(intensity) => world.spawn((PointLight { color, intensity, shadow_maps_enabled, ..default() }, at, Projected)),
            Power::Lux(illuminance) => world.spawn((DirectionalLight { color, illuminance, shadow_maps_enabled, ..default() }, at, Projected)),
        };
    }
    for thing in &picture.things {
        spawn_thing(world, resident, thing, &shown.stage);
    }
    spawn_specks(world, &picture.specks);
    world.insert_resource(shown);
}

/// T-030: glTF textures are kept render-world only (no CPU copy after upload): -300 MB on the classroom, -1.3 GB with a 4k character, same PNG bytes.
fn load_scene(world: &World, resident: &mut Resident, path: &str) -> Handle<WorldAsset> {
    let settings = |s: &mut bevy::gltf::GltfLoaderSettings| {
        s.load_materials = RenderAssetUsages::RENDER_WORLD;
        // The list has the places of the joints.
        s.load_animations = false;
    };
    // A PathBuf is never parsed for `#label` syntax, so a `#` in the model path stays part of the file name.
    let file = bevy::asset::AssetPath::from_path_buf(path.into()).with_label(GltfAssetLabel::Scene(0).to_string());
    let handle = world.resource::<AssetServer>().load_builder().with_settings(settings).load(file);
    resident.entry(path.to_owned()).or_insert_with(|| handle.clone().untyped());
    handle
}

pub(super) fn spawn_thing(world: &mut World, resident: &mut Resident, thing: &Thing, stage: &stage::Stage) {
    let load = |file: &String| {
        let server = world.resource::<AssetServer>();
        (file.clone(), load_texture(server, resident, file.clone(), file, RenderAssetUsages::RENDER_WORLD))
    };
    let textures: HashMap<_, _> = thing.textures.iter().map(load).collect();
    let garments = thing.garments.iter().map(|g| load_scene(world, resident, &g.file)).collect();
    let scene = thing.file.as_ref().map(|file| load_scene(world, resident, file));
    let visibility = if thing.shown { Visibility::default() } else { Visibility::Hidden };
    let placed = Placed::clone(&stage[&thing.id].placed);
    let root = world.spawn((transform(&thing.tree.places[0]), visibility, placed, Projected)).id();
    if let Some(pivot) = thing.turns_about {
        world.entity_mut(root).insert(sprite::Billboard { turn: thing.tree.places[0].rotation, pivot });
    }
    if scene.is_some() || !textures.is_empty() {
        world.entity_mut(root).insert(Waits);
    }
    if let Some(scene) = scene {
        world.entity_mut(root).insert(WorldAssetRoot(scene));
    } else {
        thing.parts.iter().for_each(|part| spawn_part(world, root, part, &textures));
    }
    world.entity_mut(root).insert(Files { garments, textures });
}

pub(super) fn spawn_specks(world: &mut World, specks: &[Speck]) {
    if specks.is_empty() {
        return;
    }
    // One mesh and one material for each colour, so that Bevy batches them.
    let card = mesh(&Shape::Card).map(|card| world.resource_mut::<Assets<Mesh>>().add(card)).expect("a card is no part of a file");
    let mut materials: HashMap<[u32; 4], Handle<StandardMaterial>> = HashMap::new();
    for speck in specks {
        let material = materials.entry(speck.color.map(f32::to_bits)).or_insert_with(|| {
            let look = Look { both_sides: true, ..Look::flat(speck.color) };
            world.resource_mut::<Assets<StandardMaterial>>().add(restyle(StandardMaterial::default(), &look, None))
        });
        world.spawn((Mesh3d(card.clone()), MeshMaterial3d(material.clone()), transform(&speck.at), Dot, Projected));
    }
}

/// The mesh of a shape that is not in a file.
fn mesh(shape: &Shape) -> Option<Mesh> {
    Some(match *shape {
        Shape::Floor([x, z]) => Plane3d::default().mesh().size(x, z).into(),
        Shape::Box([x, y, z]) => Cuboid::new(x, y, z).into(),
        Shape::Ball { radius } => Sphere::new(radius).into(),
        Shape::Capsule { radius, length } => Capsule3d::new(radius, length).into(),
        Shape::Card => Rectangle::new(1.0, 1.0).into(),
        Shape::Own(_) | Shape::Worn { .. } => return None,
    })
}

/// Spawns a part that is not in a file. One with the outline of an image is a whole card until the image is there.
fn spawn_part(world: &mut World, parent: Entity, part: &Part, textures: &HashMap<String, Handle<Image>>) {
    let Some(mesh) = mesh(&part.shape) else { return };
    let texture = if let Texture::File(file) = &part.look.texture { textures.get(file).cloned() } else { None };
    let material = restyle(StandardMaterial { perceptual_roughness: 0.9, ..default() }, &part.look, texture);
    let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(material);
    world.spawn((Mesh3d(mesh), MeshMaterial3d(material), transform(&part.at), ChildOf(parent)));
}

/// The material with a look on it. `texture` is the one that the look names, if it has loaded.
fn restyle(mut m: StandardMaterial, look: &Look, texture: Option<Handle<Image>>) -> StandardMaterial {
    if let Some(c) = look.color {
        m.base_color = color(c);
    }
    if look.texture != Texture::Kept {
        m.base_color_texture = texture;
    }
    if look.blend {
        m.alpha_mode = AlphaMode::Blend;
    } else if matches!(look.texture, Texture::Outline(_)) && m.base_color_texture.is_some() {
        m.alpha_mode = AlphaMode::Mask(0.5);
    }
    if look.both_sides {
        (m.double_sided, m.cull_mode) = (true, None);
    }
    m.unlit |= look.unlit;
    m
}

/// Gives a mesh that is there its look.
fn paint(world: &mut World, e: Entity, look: &Look, textures: &HashMap<String, Handle<Image>>) -> Result<(), RuntimeError> {
    let texture = match &look.texture {
        Texture::File(file) => textures.get(file).cloned(),
        Texture::Outline(file) => textures.get(file).map(|t| sprite::matte_of(world, t, file)).transpose()?,
        Texture::Kept | Texture::Gone => None,
    };
    let Some(current) = world.get::<MeshMaterial3d<StandardMaterial>>(e).map(|m| m.0.clone()) else { return Ok(()) };
    if (Look { sheen: None, ..look.clone() }) != Look::default() {
        let mut all = world.resource_mut::<Assets<StandardMaterial>>();
        let material = restyle(all.get(&current).cloned().unwrap_or_default(), look, texture);
        let material = all.add(material);
        world.entity_mut(e).insert(MeshMaterial3d(material));
    }
    if let Some(sheen) = &look.sheen {
        sheen::put(world, e, sheen);
    }
    Ok(())
}

/// Completes the placements whose files have loaded. True once all are complete. A placement whose file failed to load is given up,
/// so the others are still completed and later calls do not repeat the error; the first such error is returned.
pub fn apply_ready_gltfs(world: &mut World) -> Result<bool, RuntimeError> {
    let Some(mut shown) = world.remove_resource::<Shown>() else { return Ok(true) };
    let done = complete(world, &mut shown);
    world.insert_resource(shown);
    done
}

fn complete(world: &mut World, shown: &mut Shown) -> Result<bool, RuntimeError> {
    let picture = &shown.picture;
    let mut error = None;
    // T-069: the scenes of garments that an earlier call spawned.
    let mut done = wear(world, picture, &mut error);
    let waiting: Vec<(Entity, String)> = world.query_filtered::<(Entity, &Placed), With<Waits>>().iter(world).map(|(e, p)| (e, p.id.clone())).collect();
    for (root, id) in waiting {
        let Some(thing) = picture.things.iter().find(|t| t.id == id) else { continue };
        match complete_thing(world, root, thing) {
            Ok(false) => done = false,
            result => {
                world.entity_mut(root).remove::<Waits>();
                done &= thing.garments.is_empty();
                error = error.or(result.err());
            }
        }
    }
    if let Some(e) = error {
        return Err(e);
    }
    if !done || put_back(world, picture) {
        return Ok(false);
    }
    // What waits for a node that its file lacks waits for good, so an error goes first.
    shown.error.take().map_or(Ok(shown.waits.is_empty()), Err)
}

/// False while its files are not there.
fn complete_thing(world: &mut World, root: Entity, thing: &Thing) -> Result<bool, RuntimeError> {
    let (files, scene) = (world.get::<Files>(root).expect("spawned with it"), world.get::<WorldAssetRoot>(root));
    let server = world.resource::<AssetServer>();
    let images = files.textures.values().map(|t| t.id().untyped());
    let needed: Vec<_> = images.chain(files.garments.iter().map(|g| g.id().untyped())).map(|id| server.get_load_state(id)).collect();
    for state in scene.map(|s| server.get_load_state(s.0.id())).iter().chain(&needed) {
        if let Some(LoadState::Failed(e)) = state {
            return Err(RuntimeError::Asset(e.to_string()));
        }
    }
    if needed.iter().any(|state| !matches!(state, Some(LoadState::Loaded))) {
        return Ok(false);
    }
    let textures = files.textures.clone();
    let Some(file) = &thing.file else {
        let cards: Vec<Entity> = children(world, root);
        for (part, card) in thing.parts.iter().zip(cards).filter(|(p, _)| matches!(p.look.texture, Texture::Outline(_))) {
            paint(world, card, &part.look, &textures)?;
        }
        return Ok(true);
    };
    if scene_of(world, root).is_none() {
        return Ok(false);
    }
    let changed = || RuntimeError::Asset(format!("`{file}` changed while it was loaded"));
    let nodes = entities(world, root, &thing.tree.model).ok_or_else(changed)?;
    write(world, &thing.tree, &nodes);
    for (&e, &hidden) in nodes.iter().zip(&thing.tree.hidden).skip(1) {
        world.entity_mut(e).insert(if hidden { Visibility::Hidden } else { Visibility::Inherited });
    }
    if let Some(bare) = thing.bare {
        let own = children(world, nodes[bare]);
        for e in own.into_iter().filter(|e| !nodes.contains(e)) {
            world.entity_mut(e).insert(Visibility::Hidden);
        }
    }
    for part in &thing.parts {
        match part.shape {
            Shape::Own(i) => paint(world, *children(world, nodes[part.node]).get(i).ok_or_else(changed)?, &part.look, &textures)?,
            _ => spawn_part(world, nodes[part.node], part, &textures),
        }
    }
    // A model that was spawned again must get new garments, not more.
    let old: Vec<Entity> = children(world, root).into_iter().filter(|&e| world.get::<GarmentRoot>(e).is_some()).collect();
    old.into_iter().for_each(|e| world.entity_mut(e).despawn());
    let garments = world.get::<Files>(root).expect("spawned with it").garments.clone();
    for (i, scene) in garments.into_iter().enumerate() {
        world.spawn((WorldAssetRoot(scene), GarmentRoot(i), Unworn, ChildOf(root)));
    }
    world.entity_mut(root).insert(Nodes(nodes));
    Ok(true)
}

/// Moves the meshes of garments whose scene has spawned to the joints of their wearer. False while some have not.
fn wear(world: &mut World, picture: &Picture, error: &mut Option<RuntimeError>) -> bool {
    let mut done = true;
    for root in world.query_filtered::<Entity, With<Unworn>>().iter(world).collect::<Vec<_>>() {
        if scene_of(world, root).is_none() {
            done = false;
            continue;
        }
        world.entity_mut(root).remove::<Unworn>();
        if let Err(e) = wear_one(world, picture, root) {
            world.entity_mut(root).despawn();
            error.get_or_insert(e);
        }
    }
    done
}

fn wear_one(world: &mut World, picture: &Picture, root: Entity) -> Result<(), RuntimeError> {
    let number = world.get::<GarmentRoot>(root).expect("queried").0;
    let wearer = world.get::<ChildOf>(root).expect("a garment has a wearer").parent();
    let id = &world.get::<Placed>(wearer).expect("it is a placement").id;
    let thing = picture.things.iter().find(|t| t.id == *id).expect("it is in the picture");
    let (joints_of, textures) =
        (world.get::<Nodes>(wearer).expect("complete").0.clone(), world.get::<Files>(wearer).expect("spawned with it").textures.clone());
    let garment = &thing.garments[number];
    let changed = || RuntimeError::Asset(format!("`{}` changed while it was loaded", garment.file));
    let nodes = entities(world, root, &garment.model).ok_or_else(changed)?;
    let mut meshes = vec![];
    for p in &thing.parts {
        let Shape::Worn { garment, node, part, joints, weights } = &p.shape else { continue };
        if *garment != number {
            continue;
        }
        let e = *children(world, nodes[*node]).get(*part).ok_or_else(changed)?;
        world.get_mut::<SkinnedMesh>(e).ok_or_else(changed)?.joints = joints.iter().map(|&j| joints_of[j]).collect();
        // They are on a node that goes.
        if world.get::<MeshMorphWeights>(e).is_some() {
            world.entity_mut(e).insert(MeshMorphWeights::Value { weights: weights.clone() });
        }
        meshes.push((e, &p.look));
    }
    let rest = descendants(world, root);
    for (e, look) in &meshes {
        world.entity_mut(*e).insert(ChildOf(root));
        paint(world, *e, look, &textures)?;
    }
    for e in rest.into_iter().filter(|e| *e != root && meshes.iter().all(|(mesh, _)| mesh != e)) {
        if let Ok(e) = world.get_entity_mut(e) {
            e.despawn();
        }
    }
    Ok(())
}

/// Bevy spawns the scene of a file that it loads again anew. Then everything goes back to where the picture has it, and those models
/// have to be completed again. True if there was one.
fn put_back(world: &mut World, picture: &Picture) -> bool {
    let all: Vec<(Entity, String)> = world.query::<(Entity, &Placed)>().iter(world).map(|(e, p)| (e, p.id.clone())).collect();
    let gone = |world: &World, root| world.get::<Nodes>(root).is_some_and(|n| n.0.iter().any(|&e| world.get_entity(e).is_err()));
    let replaced: Vec<Entity> = all.iter().map(|(root, _)| *root).filter(|&root| gone(world, root)).collect();
    if replaced.is_empty() {
        return false;
    }
    for root in replaced {
        world.entity_mut(root).remove::<Nodes>().insert(Waits);
    }
    for (root, id) in all {
        if let Some(thing) = picture.things.iter().find(|t| t.id == id) {
            let nodes = world.get::<Nodes>(root).map_or_else(|| vec![root], |n| n.0.clone());
            write(world, &thing.tree, &nodes);
            // The live camera may have turned it since.
            if let Some(mut b) = world.get_mut::<sprite::Billboard>(root) {
                b.turn = thing.tree.places[0].rotation;
            }
        }
    }
    true
}

/// Turns the specks to where the list has them now.
pub(super) fn replace_specks(world: &mut World, specks: &[Speck]) {
    for e in world.query_filtered::<Entity, With<Dot>>().iter(world).collect::<Vec<_>>() {
        world.entity_mut(e).despawn();
    }
    spawn_specks(world, specks);
}

fn children(world: &World, e: Entity) -> Vec<Entity> {
    world.get::<Children>(e).into_iter().flat_map(|c| c.iter()).collect()
}

/// What Bevy spawned from the file of a placement or a garment.
fn scene_of(world: &World, root: Entity) -> Option<Entity> {
    children(world, root).into_iter().find(|&e| world.get::<GarmentRoot>(e).is_none())
}

/// The entity of every node, once the scene has spawned. None if the scene is not the one of the model.
fn entities(world: &World, root: Entity, model: &Model) -> Option<Vec<Entity>> {
    let mut out = vec![Entity::PLACEHOLDER; model.nodes.len()];
    out[0] = root;
    for (i, node) in model.nodes.iter().enumerate() {
        // Meshes and lights are entities of their own between the nodes, and can have the same names. They come first.
        let under = children(world, if i == 0 { scene_of(world, root)? } else { out[i] });
        let first = under.len().checked_sub(node.children.len())?;
        for (&child, &e) in node.children.iter().zip(&under[first..]) {
            if world.get::<Name>(e)?.as_str() != model.nodes[child].name {
                return None;
            }
            out[child] = e;
        }
    }
    Some(out)
}

/// Puts the entities where the tree has their nodes.
fn write(world: &mut World, tree: &Tree, entities: &[Entity]) {
    for ((&e, place), weights) in entities.iter().zip(&tree.places).zip(&tree.weights) {
        if let Some(mut t) = world.get_mut::<Transform>(e) {
            *t = transform(place);
        }
        if let Some(mut w) = world.get_mut::<MorphWeights>(e) {
            w.weights_mut().copy_from_slice(weights);
        }
    }
}
