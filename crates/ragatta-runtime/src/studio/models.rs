//! The node trees behind the scenes that Bevy spawns. Poses and clips move the tree, and Bevy's joints follow it.

use crate::RuntimeError;
use bevy::{asset::UntypedAssetId, mesh::morph::MorphWeights, prelude::*};
use ragatta_capture::tree::{Model, Place, Tree};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// By the path of the file, with the scene that Bevy loaded from it. A file that is loaded again is a new scene, and is read again.
#[derive(Resource, Default)]
struct Models(HashMap<String, (UntypedAssetId, Arc<Model>)>);

/// The tree of the file at `path`, which `scene` was loaded from.
pub(super) fn model(world: &mut World, path: &str, scene: UntypedAssetId) -> Result<Arc<Model>, RuntimeError> {
    let mut models = world.get_resource_or_init::<Models>();
    if let Some((_, model)) = models.0.get(path).filter(|(of, _)| *of == scene) {
        return Ok(model.clone());
    }
    let model = Arc::new(Model::read(&Path::new("/").join(path)).map_err(RuntimeError::Asset)?);
    models.0.insert(path.to_owned(), (scene, model.clone()));
    Ok(model)
}

pub(super) fn place(t: &Transform) -> Place {
    Place { translation: t.translation, rotation: t.rotation, scale: t.scale }
}

/// The entity of every node, for a placement whose scene has spawned. None if the scene is not the one of the model.
pub(super) fn entities(world: &World, root: Entity, model: &Model) -> Option<Vec<Entity>> {
    let children = |e: Entity| world.get::<Children>(e).into_iter().flat_map(|c| c.iter());
    let scene = children(root).find(|&e| world.get::<super::assembly::GarmentRoot>(e).is_none())?;
    let mut out = vec![Entity::PLACEHOLDER; model.nodes.len()];
    out[0] = root;
    for (i, node) in model.nodes.iter().enumerate() {
        // Meshes and lights are entities of their own between the nodes, and can have the same names. They come first.
        let under: Vec<Entity> = children(if i == 0 { scene } else { out[i] }).collect();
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
pub(super) fn write(world: &mut World, tree: &Tree, entities: &[Entity]) {
    for ((&e, place), weights) in entities.iter().zip(&tree.places).zip(&tree.weights) {
        if let Some(mut t) = world.get_mut::<Transform>(e) {
            *t = Transform { translation: place.translation, rotation: place.rotation, scale: place.scale };
        }
        if let Some(mut w) = world.get_mut::<MorphWeights>(e) {
            w.weights_mut().copy_from_slice(weights);
        }
    }
}
