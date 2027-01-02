//! Where the joints and face shapes are. This is the pose code of `ragatta-runtime`, which is written against Bevy's world, so the
//! second renderer still needs Bevy for it, without Bevy's renderer.

use bevy::app::SubApps;
use bevy::mesh::morph::MorphWeights;
use bevy::prelude::*;
use ragatta_capture::RuntimeError;
use ragatta_core::AppState;
use ragatta_runtime::bevy;
use ragatta_runtime::live::{Placed, Resident, apply_ready_gltfs, project};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// One placement as the picture shows it.
pub struct Posed {
    pub root: Mat4,
    pub shown: bool,
    /// World matrix of every named node.
    pub nodes: HashMap<String, Mat4>,
    pub weights: HashMap<String, f32>,
}

pub struct Poser {
    /// Without the `App` around it, which cannot go to another thread.
    apps: SubApps,
    resident: Resident,
}

impl Poser {
    pub fn new() -> Self {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin { file_path: "/".into(), ..default() },
            bevy::world_serialization::WorldSerializationPlugin,
            bevy::mesh::MeshPlugin,
            bevy::image::ImagePlugin::default(),
            bevy::animation::AnimationPlugin,
            bevy::gltf::GltfPlugin::default(),
        ))
        .init_resource::<Assets<StandardMaterial>>();
        app.finish();
        app.cleanup();
        Self { apps: std::mem::take(app.sub_apps_mut()), resident: Resident::default() }
    }

    pub fn pose(&mut self, state: &AppState) -> Result<HashMap<String, Posed>, RuntimeError> {
        project(self.apps.main.world_mut(), &mut self.resident, state)?;
        let started = Instant::now();
        while !apply_ready_gltfs(self.apps.main.world_mut())? {
            if started.elapsed() > ragatta_runtime::TIMEOUT {
                return Err(RuntimeError::Timeout("the models of the scene".into()));
            }
            self.apps.update();
            std::thread::sleep(Duration::from_micros(200));
        }
        let world = self.apps.main.world_mut();
        let roots: Vec<_> = world.query::<(Entity, &Placed)>().iter(world).map(|(e, p)| (e, p.id.clone())).collect();
        Ok(roots.into_iter().map(|(root, id)| (id, read(world, root))).collect())
    }
}

fn read(world: &World, root: Entity) -> Posed {
    let local = |e| world.get::<Transform>(e).map_or(Mat4::IDENTITY, Transform::to_matrix);
    let mut out = Posed {
        root: local(root),
        shown: world.get::<Visibility>(root).is_none_or(|v| *v != Visibility::Hidden),
        nodes: HashMap::new(),
        weights: HashMap::new(),
    };
    let mut todo = vec![(root, out.root)];
    while let Some((e, at)) = todo.pop() {
        if let Some(name) = world.get::<Name>(e) {
            out.nodes.entry(name.to_string()).or_insert(at);
        }
        if let Some(w) = world.get::<MorphWeights>(e)
            && let Some(mesh) = w.first_mesh().and_then(|m| world.resource::<Assets<Mesh>>().get(m))
            && let Ok(Some(names)) = mesh.try_morph_target_names()
        {
            out.weights.extend(names.iter().cloned().zip(w.weights().iter().copied()));
        }
        todo.extend(world.get::<Children>(e).into_iter().flat_map(|c| c.iter()).map(|c| (c, at * local(c))));
    }
    out
}
