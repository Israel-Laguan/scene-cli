//! A projection without a renderer: the joints, weights and visibility that a picture would show, on machines without a GPU too.
#![allow(dead_code, reason = "each test binary uses its own part")]

use bevy::mesh::morph::MorphWeights;
use bevy::prelude::*;
use ragatta_core::{AppState, AssetDef, Diff, SceneDoc, reconcile};
use ragatta_runtime::bevy;
use ragatta_runtime::live::{Placed, Resident, apply_ready_gltfs, project};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const MAX_UPDATES: u32 = 4000;

pub struct Stage {
    pub app: App,
    pub resident: Resident,
}

impl Stage {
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
        Self { app, resident: Resident::default() }
    }

    pub fn project(&mut self, state: &AppState) {
        project(self.app.world_mut(), &mut self.resident, state).unwrap();
    }

    /// One step of loading. True once every placement stands as the picture shows it.
    pub fn step(&mut self) -> Result<bool, ragatta_runtime::RuntimeError> {
        let done = apply_ready_gltfs(self.app.world_mut())?;
        if !done {
            self.app.update();
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
        Ok(done)
    }

    pub fn settle(&mut self) -> Result<(), ragatta_runtime::RuntimeError> {
        for _ in 0..MAX_UPDATES {
            if self.step()? {
                return Ok(());
            }
        }
        panic!("the projection does not settle");
    }

    pub fn show(&mut self, state: &AppState) {
        self.project(state);
        self.settle().unwrap();
    }

    pub fn root(&mut self, id: &str) -> Entity {
        let world = self.app.world_mut();
        world.query::<(Entity, &Placed)>().iter(world).find(|(_, p)| p.id == id).unwrap_or_else(|| panic!("no {id}")).0
    }

    pub fn under(&self, root: Entity) -> Vec<Entity> {
        let world = self.app.world();
        let mut out = vec![root];
        let mut i = 0;
        while i < out.len() {
            out.extend(world.get::<Children>(out[i]).into_iter().flat_map(|c| c.iter()));
            i += 1;
        }
        out
    }

    pub fn node(&mut self, id: &str, name: &str) -> Entity {
        let root = self.root(id);
        let world = self.app.world();
        self.under(root).into_iter().find(|&e| world.get::<Name>(e).is_some_and(|n| n.as_str() == name)).unwrap_or_else(|| panic!("{id} has no {name}"))
    }

    pub fn matrix(&self, e: Entity) -> Mat4 {
        let world = self.app.world();
        let local = world.get::<Transform>(e).map_or(Mat4::IDENTITY, Transform::to_matrix);
        world.get::<ChildOf>(e).map_or(local, |c| self.matrix(c.parent()) * local)
    }

    /// Whether the node and everything above it are shown.
    pub fn shown(&self, e: Entity) -> bool {
        let world = self.app.world();
        world.get::<Visibility>(e).is_none_or(|v| *v != Visibility::Hidden) && world.get::<ChildOf>(e).is_none_or(|c| self.shown(c.parent()))
    }

    /// The weights of a placement's own face, by the names in its file.
    pub fn weights(&mut self, id: &str) -> BTreeMap<String, f32> {
        let root = self.root(id);
        let world = self.app.world();
        let mut out = BTreeMap::new();
        for e in self.under(root) {
            let Some(w) = world.get::<MorphWeights>(e) else { continue };
            let mesh = world.resource::<Assets<Mesh>>().get(w.first_mesh().unwrap()).unwrap();
            out.extend(mesh.try_morph_target_names().unwrap().unwrap().iter().cloned().zip(w.weights().iter().copied()));
        }
        out
    }
}

/// A model of this repository or a generated one, as `import_asset` reads it.
pub fn asset(id: &str, file: &Path) -> AssetDef {
    // The model is used where it is, so the store is gone again at once.
    let dir = tempfile::tempdir().unwrap();
    let blobs = ragatta_capture::blob::BlobStore::open(dir.path()).unwrap();
    let mut a = ragatta_capture::ingest::prepare_import(file, &blobs, None).unwrap().asset;
    (a.id, a.source_uri) = (id.into(), file.canonicalize().unwrap().display().to_string());
    ragatta_capture::character::read_skeleton_tag(&mut a, true).unwrap();
    ragatta_capture::character::profile_asset(&mut a).unwrap();
    a
}

pub fn avatar() -> PathBuf {
    Path::new(ROOT).join("tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb")
}

pub fn state(assets: impl IntoIterator<Item = AssetDef>, scene: serde_json::Value) -> AppState {
    let mut state = AppState::default();
    for asset in assets {
        state = reconcile(&state, Diff::ImportAsset { asset }).unwrap().0;
    }
    let mut v = serde_json::json!({"schemaVersion": 2, "id": "S", "name": "S", "fps": 30});
    v.as_object_mut().unwrap().extend(scene.as_object().unwrap().clone());
    let scene: SceneDoc = serde_json::from_value(v).unwrap();
    reconcile(&state, Diff::LoadScene { scene }).unwrap().0
}
