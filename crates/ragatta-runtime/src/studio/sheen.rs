//! A rim light and a soft scatter on top of the lit material of a slot (IT-CAPTURE-012 and 013). Adapted from Il Teatrino.
use bevy::{
    asset::uuid_handle,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::{Shader, ShaderRef},
};

const SHADER: Handle<Shader> = uuid_handle!("6a4f3c0e-52d1-4b7e-9b0f-1a9f5d2c7e31");

#[derive(ShaderType, Debug, Clone)]
struct SheenUniform {
    rim: Vec4,
    scatter: Vec4,
    /// The first is the power of the rim. A uniform fills up to four.
    power: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub(super) struct Sheen {
    #[uniform(100)]
    uniform: SheenUniform,
}

impl MaterialExtension for Sheen {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

type Shiny = ExtendedMaterial<StandardMaterial, Sheen>;

pub(super) fn install(app: &mut App) {
    // Part of the program, so no picture waits for it.
    let shader = Shader::from_wesl(include_str!("sheen.wesl"), "embedded://ragatta_runtime/studio/sheen.wesl");
    app.world_mut().resource_mut::<Assets<Shader>>().insert(SHADER.id(), shader).expect("the id is fixed");
    app.add_plugins(MaterialPlugin::<Shiny>::default());
}

/// Replaces the material of a mesh with the same one and a sheen on it.
pub(super) fn put(world: &mut World, e: Entity, sheen: &ragatta_core::post::Sheen) {
    let Some(base) = world.get::<MeshMaterial3d<StandardMaterial>>(e).map(|m| m.0.clone()) else { return };
    let Some(base) = world.resource::<Assets<StandardMaterial>>().get(&base).cloned() else { return };
    // The live view has no such material, and keeps the plain one.
    let Some(mut all) = world.get_resource_mut::<Assets<Shiny>>() else { return };
    let uniform = SheenUniform { rim: sheen.rim.into(), scatter: sheen.scatter.into(), power: Vec4::new(sheen.rim_power, 0., 0., 0.) };
    let shiny = all.add(Shiny { base, extension: Sheen { uniform } });
    world.entity_mut(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(shiny));
}
