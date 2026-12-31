//! Draws the opaque meshes of a capture in an order that comes from the scene. Adapted from Il Teatrino.
//!
//! Bevy sorts opaque draws by ids that it gives out while models load. Where two surfaces have the same depth in a pixel, the last
//! one drawn wins, so that pixel could change from one start of the program to the next.
//! The camera needs [`bevy::render::view::NoIndirectDrawing`]. Without it, the order inside one draw call is private to Bevy.

use super::{Placed, Projected};
use bevy::{
    core_pipeline::{
        core_3d::{AlphaMask3d, Opaque3d, Opaque3dBinKey},
        prepass::OpaqueNoLightmap3dBinKey,
    },
    ecs::entity::EntityHashMap,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        batching::sort_binned_render_phase,
        render_phase::{BinnedPhaseItem, BinnedRenderPhase, BinnedRenderPhaseType, InputUniformIndex, ViewBinnedRenderPhases},
        sync_world::MainEntity,
    },
};

/// The place of a mesh in the scene: the id of its placement, then the names on the way down. A number tells equal names apart.
type Place = (Option<String>, Vec<(String, usize)>);

#[derive(Resource, Default, Clone)]
struct DrawOrder {
    views: Vec<Entity>,
    ranks: EntityHashMap<u32>,
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<DrawOrder>().add_systems(PostUpdate, rank);
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .init_resource::<DrawOrder>()
            .add_systems(ExtractSchedule, |mut out: ResMut<DrawOrder>, order: Extract<Res<DrawOrder>>| {
                if order.is_changed() {
                    out.clone_from(&order);
                }
            })
            .add_systems(
                Render,
                (sort::<Opaque3d>.after(sort_binned_render_phase::<Opaque3d>), sort::<AlphaMask3d>.after(sort_binned_render_phase::<AlphaMask3d>))
                    .in_set(RenderSystems::PhaseSort),
            );
    }
}

type Nodes<'w, 's> = Query<'w, 's, (Option<&'static Name>, Option<&'static Placed>)>;

fn rank(
    mut order: ResMut<DrawOrder>,
    views: Query<Entity, (With<Camera3d>, With<Projected>)>,
    meshes: Query<Entity, With<Mesh3d>>,
    nodes: Nodes,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
) {
    let mut places: Vec<(Place, Entity)> = meshes.iter().map(|e| (place(e, &nodes, &parents, &children), e)).collect();
    places.sort();
    order.views = views.iter().collect();
    order.ranks = places.into_iter().enumerate().map(|(i, (_, entity))| (entity, i as u32)).collect();
}

fn place(entity: Entity, nodes: &Nodes, parents: &Query<&ChildOf>, children: &Query<&Children>) -> Place {
    let name = |e: Entity| nodes.get(e).ok().and_then(|(name, _)| name).map_or("", Name::as_str);
    let mut path = vec![];
    for e in std::iter::once(entity).chain(parents.iter_ancestors(entity)) {
        if let Ok((_, Some(placed))) = nodes.get(e) {
            path.reverse();
            return (Some(placed.id.clone()), path);
        }
        let twins = parents.get(e).ok().and_then(|p| children.get(p.parent()).ok());
        let twin = twins.map_or(0, |all| all.iter().take_while(|c| *c != e).filter(|c| name(*c) == name(e)).count());
        path.push((name(e).to_owned(), twin));
    }
    path.reverse();
    (None, path)
}

/// A key of its own for each mesh, so that Bevy does not merge draws of the same model.
trait OwnKey: Sized {
    fn of(entity: MainEntity) -> Self;
    fn entity(&self) -> Option<Entity>;
}
macro_rules! own_key {
    ($key:ty) => {
        impl OwnKey for $key {
            fn of(entity: MainEntity) -> Self {
                Self { asset_id: AssetId::<DrawOrderKey>::Uuid { uuid: bevy::asset::uuid::Uuid::from_u128(entity.id().to_bits().into()) }.untyped() }
            }
            fn entity(&self) -> Option<Entity> {
                match self.asset_id {
                    bevy::asset::UntypedAssetId::Uuid { type_id, uuid } if type_id == std::any::TypeId::of::<DrawOrderKey>() => {
                        Some(Entity::from_bits(uuid.as_u128() as u64))
                    }
                    _ => None,
                }
            }
        }
    };
}
own_key!(Opaque3dBinKey);
own_key!(OpaqueNoLightmap3dBinKey);
#[derive(Asset, TypePath)]
struct DrawOrderKey;

fn sort<P: BinnedPhaseItem<BinKey: OwnKey>>(order: Res<DrawOrder>, mut phases: ResMut<ViewBinnedRenderPhases<P>>) {
    for (view, phase) in phases.iter_mut() {
        if order.views.contains(&view.main_entity.id()) {
            arrange(phase, &order.ranks);
        }
    }
}

fn arrange<P: BinnedPhaseItem<BinKey: OwnKey>>(phase: &mut BinnedRenderPhase<P>, ranks: &EntityHashMap<u32>) {
    let mut shared = vec![];
    for ((set, key), bin) in &phase.batchable_meshes {
        if key.entity().is_none() {
            shared.extend(bin.entities().iter().map(|(&e, &uniform)| (set.clone(), e, uniform, BinnedRenderPhaseType::BatchableMesh)));
        }
    }
    for ((set, key), bin) in &phase.unbatchable_meshes {
        if key.entity().is_none() {
            shared.extend(bin.entities.keys().map(|&e| (set.clone(), e, InputUniformIndex::default(), BinnedRenderPhaseType::UnbatchableMesh)));
        }
    }
    for (set, entity, uniform, kind) in shared {
        phase.remove(entity);
        phase.add(set, P::BinKey::of(entity), (Entity::PLACEHOLDER, entity), uniform, kind);
    }
    let rank = |key: &P::BinKey| key.entity().and_then(|e| ranks.get(&e)).copied().unwrap_or(u32::MAX);
    phase.batchable_meshes.sort_by(|(_, a), _, (_, b), _| rank(a).cmp(&rank(b)));
    phase.unbatchable_meshes.sort_by(|(_, a), _, (_, b), _| rank(a).cmp(&rank(b)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        core_pipeline::core_3d::Opaque3dBatchSetKey,
        render::{
            batching::gpu_preprocessing::GpuPreprocessingMode, render_phase::DrawFunctionId, render_resource::CachedRenderPipelineId, view::RetainedViewEntity,
        },
    };

    fn placed(id: usize) -> Placed {
        Placed {
            id: format!("p{id}"),
            landmarks: vec![],
            pivot: Vec3::ZERO,
            forward: Vec3::Z,
            bone_map: default(),
            rig_profile: None,
            sockets: default(),
            unit_scale: 1.,
            placement: serde_json::from_value(
                serde_json::json!({"id": "p", "assetId": "a", "name": "", "transform": {"pos": [0, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]}}),
            )
            .unwrap(),
        }
    }

    /// The order in which a session draws the meshes of placements 1 to 4. `loaded` is the order in which their models arrive,
    /// which decides their entities, meshes and material groups. Placements 3 and 4 show the same model.
    fn drawn(loaded: [usize; 4], sorted: bool) -> Vec<usize> {
        let mut app = App::new();
        app.init_resource::<DrawOrder>().add_systems(PostUpdate, rank);
        let world = app.world_mut();
        let camera = world.spawn((Camera3d::default(), Projected)).id();
        let mut nodes = vec![];
        for id in loaded {
            let node = world.spawn(placed(id)).id();
            nodes.push((world.spawn((Name::new("box"), Mesh3d::default(), ChildOf(node))).id(), id));
        }
        app.update();
        let order = app.world().resource::<DrawOrder>().clone();
        assert_eq!(order.views, [camera]);

        let mut phases = ViewBinnedRenderPhases::<Opaque3d>::default();
        let view = RetainedViewEntity { main_entity: camera.into(), auxiliary_entity: None, subview_index: 0 };
        phases.prepare_for_new_frame(view, GpuPreprocessingMode::PreprocessingOnly);
        let phase = phases.get_mut(&view).unwrap();
        for (i, &(entity, id)) in nodes.iter().enumerate() {
            let model = nodes.iter().position(|(_, other)| (*other).min(3) == id.min(3)).unwrap();
            let set = Opaque3dBatchSetKey {
                pipeline: CachedRenderPipelineId::INVALID,
                draw_function: DrawFunctionId(0),
                material_bind_group_index: Some(model as u32),
                slabs: default(),
                lightmap_slab: None,
            };
            let mesh = AssetId::<Mesh>::Uuid { uuid: bevy::asset::uuid::Uuid::from_u128(model as u128) };
            phase.add(
                set,
                Opaque3dBinKey { asset_id: mesh.untyped() },
                (Entity::PLACEHOLDER, entity.into()),
                InputUniformIndex(i as u32),
                BinnedRenderPhaseType::BatchableMesh,
            );
        }
        // Later frames find the order of the frame before.
        for _ in 0..2 {
            phase.batchable_meshes.sort_unstable_keys();
            if sorted {
                arrange(phase, &order.ranks);
            }
        }
        let entities = phase.batchable_meshes.values().flat_map(|bin| bin.entities().keys());
        entities.map(|e| nodes.iter().find(|(n, _)| *n == e.id()).unwrap().1).collect()
    }

    #[test]
    fn draws_do_not_depend_on_the_order_of_loading() {
        assert_ne!(drawn([1, 2, 3, 4], false), drawn([4, 2, 1, 3], false), "Bevy has a stable order of its own now, so this module can go");
        for loaded in [[1, 2, 3, 4], [4, 3, 2, 1], [2, 4, 1, 3], [3, 1, 4, 2]] {
            assert_eq!(drawn(loaded, true), [1, 2, 3, 4], "{loaded:?}");
        }
    }

    #[test]
    fn meshes_of_one_model_keep_the_order_of_their_names() {
        let mut app = App::new();
        app.init_resource::<DrawOrder>().add_systems(PostUpdate, rank);
        let world = app.world_mut();
        let node = world.spawn(placed(7)).id();
        let [b, a, twin] = ["b", "a", "a"].map(|name| world.spawn((Name::new(name), Mesh3d::default(), ChildOf(node))).id());
        app.update();
        let ranks = &app.world().resource::<DrawOrder>().ranks;
        assert!(ranks[&a] < ranks[&twin] && ranks[&twin] < ranks[&b]);
    }
}
