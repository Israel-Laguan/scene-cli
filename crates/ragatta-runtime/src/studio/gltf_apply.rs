//! Applying node selection, pose and materials to glTF placements once their scene has spawned.

use super::stage::Stand;
use super::util::{SlotValue, accumulated_scale, add_variation, descendants, euler_deg, hex_color, resolve_bones, slot_values, tag_mesh};
use super::*;
use bevy::mesh::morph::MorphWeights;
use ragatta_capture::tree::{Place, Tree, edit_weights};
use ragatta_core::{AssetDef, FaceBlend};

/// A glTF placement whose node-selection / pose / materials still need applying after spawn.
#[derive(Component, Clone)]
pub(super) struct PendingGltf {
    pub(super) handle: UntypedHandle,
    /// The file, from the root of the file system.
    pub(super) path: String,
    pub(super) source_node: Option<String>,
    pub(super) pose: BTreeMap<String, Quat>,
    pub(super) root_offset: Vec3Arr,
    pub(super) colors: BTreeMap<String, SlotValue>,
    pub(super) mask: Option<Color>,
    pub(super) bind_reset: bool,
    /// Active bone tags, each with the name of the node it sits on (B-018).
    pub(super) tags: Vec<(BoneTag, String)>,
    /// A baked clip to show and the time in seconds.
    pub(super) clip: Option<(String, f32)>,
    /// What the placement wears (T-069).
    pub(super) assembly: super::assembly::Plan,
    /// Morph target weights applied to base and rebound garment meshes (T-089).
    pub(super) morph_weights: BTreeMap<String, f32>,
    /// Weights of a shared face clip by channel, under `face`.
    pub(super) face_clip: BTreeMap<String, f32>,
    /// Face shapes changed by the pose's keys, under `morph_weights`.
    pub(super) face: BTreeMap<String, FaceBlend>,
    /// Joints named by the pose's keys; the model must have them.
    pub(super) key_nodes: Vec<String>,
    /// Canonical pose/clip evaluated to absolute raw local rotations per node name (T-091/T-092).
    pub(super) canonical_pose: Option<BTreeMap<String, Quat>>,
    /// The shared pose behind `canonical_pose`, with its variation, to measure how well the rig takes it.
    pub(super) wanted: Option<(ragatta_core::CanonicalPose, ragatta_core::RigProfile)>,
    /// Pelvis node name + local translation delta for canonical root motion (T-092).
    pub(super) canonical_root_delta: Option<(String, Vec3)>,
}

/// T-030: glTF textures are kept render-world only (no CPU copy after upload): -300 MB on the classroom, -1.3 GB with a 4k character, same PNG bytes.
fn gltf_settings(s: &mut bevy::gltf::GltfLoaderSettings) {
    s.load_materials = RenderAssetUsages::RENDER_WORLD;
    // `models` reads the clips.
    s.load_animations = false;
}

/// Spawns a glTF placement's scene root; node selection, pose, clip and materials land in `apply_ready_gltfs` once it loads.
pub(super) fn spawn(
    world: &mut World,
    resident: &mut Resident,
    scene: &SceneDoc,
    a: &AssetDef,
    p: &Placement,
    (tf, vis, placed): (Transform, Visibility, Placed),
    mask_c: Option<Color>,
) -> Result<(), RuntimeError> {
    let mask = mask_c.is_some();
    let path = a.source_uri.trim_start_matches('/').to_string();
    // T-030: glTF textures are kept render-world only (no CPU copy after upload): -300 MB on the classroom, -1.3 GB with a 4k character, same PNG bytes.
    let handle: Handle<_> = world
        .resource::<AssetServer>()
        .load_builder()
        .with_settings(gltf_settings)
        // A PathBuf is never parsed for `#label` syntax, so a `#` in the model path stays part of the file name.
        .load(bevy::asset::AssetPath::from_path_buf(std::path::PathBuf::from(&path)).with_label(GltfAssetLabel::Scene(0).to_string()));
    let named = p.pose_or_anim.as_ref().and_then(|id| scene.pose_overrides.get(&p.asset_id).and_then(|poses| poses.get(id)).or_else(|| a.poses.get(id)));
    // Seconds into the clip that a pose with a `sourceClip` shows; its keys are placed on this time.
    let mut key_sec = 0.0;
    let canonical_resolved = if let Some((np, cid)) = named.and_then(|np| Some((np, np.shared_clip()?))) {
        let clip = scene.canonical_clips.get(cid).ok_or_else(|| RuntimeError::Asset(format!("unknown canonical clip `{cid}`")))?;
        key_sec = np.clip_sec(p.anim_time_sec.unwrap_or(0.0), clip.duration_sec);
        Some(clip.sample(key_sec))
    } else if let Some(sel) = p.pose_or_anim.as_deref() {
        if let Some(pid) = ragatta_core::parse_canonical_pose_id(sel) {
            Some(scene.canonical_poses.get(pid).cloned().ok_or_else(|| RuntimeError::Asset(format!("unknown canonical pose `{pid}`")))?)
        } else if let Some(cid) = ragatta_core::parse_canonical_clip_id(sel) {
            let clip = scene.canonical_clips.get(cid).ok_or_else(|| RuntimeError::Asset(format!("unknown canonical clip `{cid}`")))?;
            Some(clip.sample(p.anim_time_sec.unwrap_or(0.0)))
        } else {
            None
        }
    } else {
        None
    };
    let (canonical_pose, canonical_root_delta, wanted) = if let Some(mut cpose) = canonical_resolved {
        let profile = a.rig_profile.as_ref().ok_or_else(|| RuntimeError::Asset(format!("asset `{}` has no rigProfile for canonical playback", a.id)))?;
        profile.rest_feet(&mut cpose);
        let var = scene.pose_variation(p);
        let mut raw_map = BTreeMap::new();
        for (&bone, bp) in &profile.bones {
            let mut q = cpose.rotations.get(&bone).map(|arr| Quat::from_array(*arr).normalize()).unwrap_or(Quat::IDENTITY);
            if let Some(euler) = var.get(bone.crosswalk_name()) {
                q = (q * euler_deg(*euler)).normalize();
                cpose.rotations.insert(bone, q.to_array());
            }
            if let Some(q_raw) = profile.to_raw_local_rotation(bone, q) {
                raw_map.insert(bp.node_name.clone(), q_raw);
            }
        }
        let root_delta = profile
            .bones
            .get(&ragatta_core::CanonicalBone::Pelvis)
            .and_then(|bp| profile.root_translation_in_parent(cpose.root_translation_hip_units).map(|d| (bp.node_name.clone(), d)));
        (Some(raw_map), root_delta, Some((cpose, profile.clone())))
    } else {
        (None, None, None)
    };
    // A baked clip to show: the placement's own, or a pose's `sourceClip` (T-051): frozen at `sampleTimeSec`, else at the
    // placement's `animTimeSec`, which `state_at` advances through a cut.
    let clip = match named {
        Some(np) => np.source_clip.as_ref().filter(|_| np.shared_clip().is_none()).map(|id| (id, Some(np))),
        None => p.pose_or_anim.as_ref().filter(|id| a.clips.contains(*id)).map(|id| (id, None)),
    };
    let clip = match clip {
        Some((id, np)) => {
            let model = models::model(world, &path, handle.id().untyped())?;
            let duration = model.clip(id).map_err(|e| RuntimeError::Asset(format!("`{path}`: {e}")))?.duration_sec;
            let seconds = p.anim_time_sec.unwrap_or(0.0);
            if let Some(np) = np {
                key_sec = np.clip_sec(seconds, duration);
            }
            Some((id.clone(), if np.is_some() { key_sec } else { seconds }))
        }
        None => None,
    };
    resident.entry(path.clone()).or_insert_with(|| handle.clone().untyped());
    let server = world.resource::<AssetServer>().clone();
    // Masks are flat colours: skip slot parsing and texture loads.
    let colors = if mask {
        BTreeMap::new()
    } else {
        slot_values(super::assembly::materials(a, scene.assembly(a), p), |tex| {
            util::load_texture(&server, resident, tex.to_string(), tex, RenderAssetUsages::RENDER_WORLD)
        })?
    };
    let nodes = a.joint_nodes();
    let mut pose = named.map(|np| resolve_bones(&np.legacy_euler, &nodes)).unwrap_or_default();
    // T-063: seeded offsets add to the pose's own rotation per axis, on top of a clip too (clip time is untouched).
    let variation = scene.pose_variation(p);
    let mut deltas = named.map(|np| np.local_deltas(a)).unwrap_or_default();
    // A shared clip already has the variation in its joints.
    let variation = if canonical_pose.is_some() { Default::default() } else { variation };
    if !variation.is_empty()
        && let Some(np) = named
    {
        // Migrated poses added offsets on the original Euler axes, including at gimbal lock.
        for (key, angles) in np.euler_overrides(a) {
            if !np.euler_hints.contains_key(&key) {
                continue;
            }
            let target = nodes.get(&key);
            let node = target.map_or(key.as_str(), |t| t.node());
            if deltas.remove(node).is_some() {
                pose.insert(node.into(), target.map_or(angles, |t| t.apply(angles)));
            }
        }
    }
    add_variation(&mut pose, &variation, &nodes);
    let mut pose: BTreeMap<_, _> = pose.into_iter().map(|(n, r)| (n, euler_deg(r))).collect();
    for (n, q) in deltas {
        let v = pose.entry(n).or_insert(Quat::IDENTITY);
        *v = Quat::from_array(q).normalize() * *v;
    }
    let keyed = named.map(|np| np.keyed_joints(a, key_sec)).unwrap_or_default();
    let key_nodes = keyed.keys().cloned().collect();
    for (n, q) in keyed.into_iter().filter(|(_, q)| *q != Quat::IDENTITY) {
        *pose.entry(n).or_insert(Quat::IDENTITY) *= q;
    }
    let face = named.map(|np| np.keyed_face(key_sec)).unwrap_or_default();
    let face_clip = match &p.face_clip {
        Some(f) => scene.face(f).map_err(RuntimeError::Asset)?.sample_face(f.time_sec),
        None => BTreeMap::new(),
    };
    let root_offset = named.map(|np| np.root_offset).unwrap_or_default();
    let tf = Transform { scale: tf.scale * a.unit_scale, ..tf };
    let assembly = super::assembly::plan(scene.assembly(a), p, |uri| {
        let path = uri.trim_start_matches('/').to_string();
        let handle: Handle<WorldAsset> = world
            .resource::<AssetServer>()
            .load_builder()
            .with_settings(gltf_settings)
            .load(bevy::asset::AssetPath::from_path_buf(std::path::PathBuf::from(&path)).with_label(GltfAssetLabel::Scene(0).to_string()));
        resident.entry(path).or_insert_with(|| handle.clone().untyped()).clone()
    });
    world.spawn((
        tf,
        vis,
        WorldAssetRoot(handle.clone()),
        PendingGltf {
            handle: handle.untyped(),
            path,
            source_node: a.source_node.clone(),
            pose,
            root_offset,
            colors,
            mask: mask_c,
            bind_reset: a.reset_to_bind_pose,
            // Masks are flat colours per placement: tags would only add noise.
            tags: if mask {
                vec![]
            } else {
                let node = |t: &BoneTag| nodes.get(&t.bone_name).map_or(t.bone_name.clone(), |b| b.node().to_string());
                a.bone_tags.iter().filter(|t| p.active_tags.contains(&t.id)).map(|t| (t.clone(), node(t))).collect()
            },
            clip,
            assembly,
            morph_weights: p.morph_weights.clone(),
            face_clip,
            face,
            key_nodes,
            canonical_pose,
            wanted,
            canonical_root_delta,
        },
        Placed {
            landmarks: observed_landmarks()
                .map(|name| {
                    let node = a
                        .legacy_map
                        .get(name)
                        .map(|target| target.node())
                        .or_else(|| {
                            ragatta_core::CanonicalBone::from_str_any(name)
                                .and_then(|bone| a.rig_profile.as_ref()?.bones.get(&bone).map(|profile| profile.node_name.as_str()))
                        })
                        .unwrap_or(name);
                    (name, node.to_string())
                })
                .collect(),
            ..placed
        },
        Projected,
    ));
    Ok(())
}

/// Applies node selection, pose and materials to glTF placements whose scene has spawned.
/// Returns true once none are pending. A placement whose file or texture failed to load stops being pending
/// (so the others still get applied and later calls do not repeat the error); the first such error is returned.
pub fn apply_ready_gltfs(world: &mut World) -> Result<bool, RuntimeError> {
    let pending: Vec<Entity> = world.query_filtered::<Entity, With<PendingGltf>>().iter(world).collect();
    // T-066: sprites wait for their texture like glTF placements do.
    let (mut all_done, mut first_error) = super::sprite::apply_ready(world);
    // T-069: garments spawned by an earlier call are rebound once their scene has spawned.
    let (garments_waiting, garment_error) = super::assembly::apply_garments(world);
    all_done &= !garments_waiting;
    first_error = first_error.or(garment_error);
    for root in pending {
        let p = world.get::<PendingGltf>(root).expect("queried");
        let server = world.resource::<AssetServer>();
        let textures = p.colors.values().filter_map(|v| if let SlotValue::Texture(h) = v { Some(h.id().untyped()) } else { None });
        let skins = p.assembly.skins.iter().map(|(_, h)| h.id());
        let deps: Vec<_> = std::iter::once(p.handle.id()).chain(textures).chain(skins).collect();
        let failed = deps.iter().find_map(|&id| if let Some(LoadState::Failed(err)) = server.get_load_state(id) { Some(err.to_string()) } else { None });
        if let Some(err) = failed {
            world.entity_mut(root).remove::<PendingGltf>();
            first_error.get_or_insert(RuntimeError::Asset(err));
            continue;
        }
        // The root scene is checked by the node lookup below; textures must be loaded first.
        let textures_pending = deps[1..].iter().any(|&id| !matches!(server.get_load_state(id), Some(LoadState::Loaded)));
        if textures_pending {
            all_done = false;
            continue;
        }
        // GarmentRoot children are replaced on each assembly retry. Keeping them in this
        // deferred pose snapshot would make the next retry invalidate its own entity list.
        let all: Vec<_> = descendants(world, root)
            .into_iter()
            .filter(|&e| {
                let mut cur = Some(e);
                while let Some(at) = cur {
                    if at != root && world.get::<super::assembly::GarmentRoot>(at).is_some() {
                        return false;
                    }
                    cur = world.get::<ChildOf>(at).map(|parent| parent.parent());
                }
                true
            })
            .collect();
        if all.len() == 1 {
            all_done = false;
            continue;
        }
        let (path, scene) = (p.path.clone(), p.handle.id());
        let found = models::model(world, &path, scene).and_then(|model| {
            let entities = models::entities(world, root, &model).ok_or_else(|| RuntimeError::Asset(format!("`{path}` changed while it was loaded")))?;
            Ok((model, entities))
        });
        let (model, nodes) = match found {
            Ok(found) => found,
            Err(e) => {
                world.entity_mut(root).remove::<PendingGltf>();
                first_error.get_or_insert(e);
                continue;
            }
        };
        let p = world.get::<PendingGltf>(root).expect("queried");
        let Some(node) = p.source_node.as_ref().map_or(Some(0), |n| model.find(n)) else {
            all_done = false;
            continue;
        };
        let missing = p.key_nodes.iter().find(|n| model.find(n).is_none()).cloned();
        let pending = world.entity_mut(root).take::<PendingGltf>().expect("queried");
        if let Some(joint) = missing {
            first_error.get_or_insert(RuntimeError::Asset(format!("a keyframe names the joint `{joint}`, which the model lacks")));
            continue;
        }
        // A retry must not add the root offset twice to a root that survives the respawn.
        let retry = Box::new(PendingGltf { root_offset: if node == 0 { [0.0; 3] } else { pending.root_offset }, ..pending.clone() });
        // A model that is loaded again keeps the size that its socket gave it: that is in its root already.
        let size = world.get::<Stand>(root).and_then(|s| s.size);
        let PendingGltf {
            pose,
            root_offset,
            colors,
            mask,
            source_node,
            bind_reset,
            tags,
            clip,
            assembly,
            morph_weights,
            face_clip,
            face,
            canonical_pose,
            wanted,
            canonical_root_delta,
            ..
        } = pending;
        world.entity_mut(root).insert(Applied { retry, entities: all.clone() });
        let placed = world.get::<Placed>(root).expect("every projected model is a placement").clone();
        let at = world.get::<Transform>(root).map_or(Place::IDENTITY, models::place);
        let mut stand = Stand { size, ..Stand::new(placed, Tree::new(model.clone(), at)) };
        // Reset first: it puts every joint, which would undo the node placement and root offset below if one is a joint.
        if bind_reset {
            stand.tree.reset_to_bind();
            // The tags below are as large as the joints that they sit on.
            models::write(world, &stand.tree, &nodes);
        }
        // Before any pose or clip lands: lookAt measures its head turn from the rest gaze.
        stand.gaze = super::rig::rest_gaze(&stand);
        stand.rest = Some(stand.tree.places.iter().map(|p| p.rotation).collect());
        let tree = &mut stand.tree;

        if source_node.is_some() {
            let parent = world.get::<ChildOf>(nodes[node]).map(|c| c.parent());
            let siblings = parent.and_then(|pa| world.get::<Children>(pa)).map(|c| c.iter().filter(|&e| e != nodes[node]).collect());
            let siblings: Vec<Entity> = siblings.unwrap_or_default();
            for s in siblings {
                world.entity_mut(s).insert(Visibility::Hidden);
            }
            let parent = model.nodes[node].parent.unwrap_or(0);
            model.nodes[parent].children.iter().filter(|&&n| n != node).for_each(|&n| tree.hidden[n] = true);
            // The placement transform positions the model; keep its authored height/scale.
            let at = &mut tree.places[node].translation;
            (at.x, at.z) = (0.0, 0.0);
        }
        tree.places[node].translation += Vec3::from(root_offset);
        for (tag, node_name) in &tags {
            if let Err(e) = spawn_tag(world, &all, tag, node_name) {
                first_error.get_or_insert(e);
            }
        }
        if let Some((clip, seconds)) = &clip
            && let Err(e) = tree.play(clip, *seconds)
        {
            first_error.get_or_insert(RuntimeError::Asset(e));
        }
        if let Some(turns) = &canonical_pose {
            for (node, place) in tree.model.nodes.iter().zip(&mut tree.places) {
                if let Some(turn) = turns.get(&node.name) {
                    place.rotation = *turn;
                }
                if let Some((_, delta)) = canonical_root_delta.as_ref().filter(|(pelvis, _)| *pelvis == node.name) {
                    place.translation += *delta;
                }
            }
        }
        if let Some((pose, profile)) = &wanted {
            stand.accuracy = Some(super::tags::measure_pose(tree, pose, profile));
        }
        tree.turn(&pose);
        if !face_clip.is_empty() {
            let names = super::performance::model_names(tree);
            play_face(tree, &names, &face_clip);
        }
        if let Err(e) = blend_face(tree, &face) {
            first_error.get_or_insert(e);
        }
        tree.edit_weights(set(&morph_weights));
        models::write(world, tree, &nodes);
        world.entity_mut(root).insert((stand, super::stage::Nodes(nodes)));
        restyle(world, &all, &colors, mask);
        super::assembly::toggle_nodes(world, &all, &assembly);
        super::assembly::pick_hands(world, &all, &model, &assembly);
        if !assembly.skins.is_empty() {
            all_done = false;
            super::assembly::spawn_garments(world, root, &assembly, &colors, mask, &morph_weights);
        }
    }
    if let Some(e) = first_error {
        return Err(e);
    }
    // A model whose instance was replaced after its turn lost its pose, and its garments are bound to joints that are gone.
    if all_done && restart_replaced(world) {
        return Ok(false);
    }
    // T-057/T-062: once every pose and clip is in the joints, solve constraints and sockets (once per projection).
    if all_done && world.remove_resource::<super::stage::RigPending>().is_some() {
        let subset = world.remove_resource::<super::stage::RigSubset>().map(|s| s.0);
        super::stage::with(world, |stage| super::performance::play(stage, subset))?;
    }
    Ok(all_done)
}

/// What was applied to a placement, and the entities that it was applied to.
#[derive(Component)]
struct Applied {
    retry: Box<PendingGltf>,
    entities: Vec<Entity>,
}

/// Queues every placement again whose scene instance was replaced since. True if there was one.
fn restart_replaced(world: &mut World) -> bool {
    let all: Vec<_> = world.query::<(Entity, &Applied)>().iter(world).map(|(e, a)| (e, a.entities.iter().any(|&e| world.get_entity(e).is_err()))).collect();
    let replaced: Vec<_> = all.into_iter().filter(|(_, gone)| *gone).map(|(e, _)| e).collect();
    let mut unsolved = std::collections::HashSet::new();
    for &root in &replaced {
        let applied = world.entity_mut(root).take::<Applied>().expect("queried");
        world.entity_mut(root).insert(*applied.retry);
        unsolved.extend(world.get::<Placed>(root).filter(|p| effects::constrained(&p.placement)).map(|p| p.id.clone()));
    }
    if !unsolved.is_empty() {
        if !world.contains_resource::<stage::RigPending>() {
            // The rig pass was over: solve these placements again, and no other.
            world.insert_resource(stage::RigPending);
            world.insert_resource(stage::RigSubset(unsolved));
        } else if let Some(mut pending) = world.get_resource_mut::<stage::RigSubset>() {
            pending.0.extend(unsolved);
        }
    }
    !replaced.is_empty()
}

/// Gives each weight its value in `weights`, by name or as `target<index>` (T-089).
fn set(weights: &BTreeMap<String, f32>) -> impl FnMut(&str, &mut f32) -> bool {
    |name, slot| weights.get(name).inspect(|w| *slot = **w).is_some()
}

/// Puts the weights of a shared face clip on the shapes that play its channels. Other shapes stay as they are.
fn play_face(tree: &mut Tree, names: &il_teatrino_model::rig::RigProfile, face: &BTreeMap<String, f32>) {
    tree.edit_weights(|name, slot| {
        let weight = ragatta_core::canonical::face_weight(face, names.channel(name));
        *slot = weight.unwrap_or(*slot);
        weight.is_some()
    });
}

/// Moves face shapes from the clip's weights toward those of the pose's keys. A shape that no mesh has is an error.
fn blend_face(tree: &mut Tree, face: &BTreeMap<String, FaceBlend>) -> Result<(), RuntimeError> {
    let mut found = std::collections::BTreeSet::new();
    tree.edit_weights(|name, slot| {
        let Some(b) = face.get(name) else { return false };
        *slot = *slot * b.keep + b.add;
        found.insert(name.to_owned());
        true
    });
    match face.keys().find(|n| !found.contains(*n)) {
        Some(name) => Err(RuntimeError::Asset(format!("a keyframe names the face shape `{name}`, which the model lacks"))),
        None => Ok(()),
    }
}

/// Sets the weights of a garment, which is not in the tree of its wearer.
pub(super) fn apply_morph_weights(world: &mut World, entities: &[Entity], weights: &BTreeMap<String, f32>) {
    for &e in entities {
        let Some(first) = world.get::<MorphWeights>(e).map(|w| w.first_mesh().cloned()) else { continue };
        let mesh = first.and_then(|m| world.get_resource::<Assets<Mesh>>()?.get(&m));
        let names = mesh.and_then(|m| m.try_morph_target_names().ok().flatten()).map(<[String]>::to_vec).unwrap_or_default();
        edit_weights(world.get_mut::<MorphWeights>(e).expect("seen above").weights_mut(), &names, set(weights));
    }
}

/// Apply slot colours/textures and the mask colour to the materials of `entities`.
pub(super) fn restyle(world: &mut World, entities: &[Entity], colors: &BTreeMap<String, SlotValue>, mask: Option<Color>) {
    for &e in entities {
        let slot = world.get::<GltfMaterialName>(e).map(|m| m.0.clone());
        let Some(current) = world.get::<MeshMaterial3d<StandardMaterial>>(e).map(|m| m.0.clone()) else { continue };
        let sheen = slot.as_ref().and_then(|s| colors.get(&format!("{s}:sheen")));
        let value = slot.as_ref().and_then(|s| colors.get(s).cloned());
        if mask.is_some() || value.is_some() {
            let mut mats = world.resource_mut::<Assets<StandardMaterial>>();
            let m = edit_material(mats.get(&current).cloned().unwrap_or_default(), mask, value);
            let h = mats.add(m);
            world.entity_mut(e).insert(MeshMaterial3d(h));
        }
        if let (None, Some(SlotValue::Sheen(Some(sheen)))) = (mask, sheen) {
            super::sheen::put(world, e, sheen);
        }
    }
}

/// The edited copy of a slot's material. B-021: a `#` colour replaces the texture of an opaque
/// material (it does not tint it); a texture file is
/// shown as is on a white base; the mask colour replaces both, unlit.
fn edit_material(mut m: StandardMaterial, mask: Option<Color>, value: Option<SlotValue>) -> StandardMaterial {
    match (mask, value) {
        (Some(c), _) => {
            m.base_color = c;
            m.base_color_texture = None;
            m.unlit = true;
        }
        // The texture of a cutout or a blended material holds the shape (hair, lashes), so a colour tints it instead.
        (None, Some(SlotValue::Color(c))) => {
            m.base_color = c.with_alpha(c.alpha() * m.base_color.alpha());
            if m.alpha_mode == AlphaMode::Opaque {
                m.base_color_texture = None;
            }
        }
        (None, Some(SlotValue::Texture(h))) => {
            m.base_color = Color::WHITE.with_alpha(m.base_color.alpha());
            m.base_color_texture = Some(h);
        }
        (None, None | Some(SlotValue::Sheen(_))) => {}
    }
    m
}

/// B-018: a marker child of the tagged joint. Its offset and size are in metres: the joint's accumulated scale is divided out.
fn spawn_tag(world: &mut World, all: &[Entity], tag: &BoneTag, node_name: &str) -> Result<(), RuntimeError> {
    let bad = |what: String| RuntimeError::Asset(format!("bone tag `{}`: {what}", tag.id));
    let joint = all
        .iter()
        .copied()
        .find(|&e| world.get::<Name>(e).is_some_and(|n| n.as_str() == node_name))
        .ok_or_else(|| bad(format!("the model has no node `{node_name}`")))?;
    let mesh = tag_mesh(&tag.shape).ok_or_else(|| bad(format!("unknown shape `{}` (sphere | cube)", tag.shape)))?;
    let color = hex_color(&tag.color_hex).ok_or_else(|| bad(format!("invalid colour `{}`", tag.color_hex)))?;
    // Keep the sign (mirrored joints) and only guard the magnitude. shortcut: component-wise product, so a rotated joint under
    // non-uniform scale is approximate; compose the full transform if a rig needs it.
    let inv = Vec3::ONE / accumulated_scale(world, joint).map(|s| if s.abs() < 1e-6 { 1e-6_f32.copysign(s) } else { s });
    let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { base_color: color, unlit: true, ..default() });
    let transform = Transform { translation: Vec3::from(tag.offset) * inv, scale: Vec3::from(tag.scale) * inv, ..default() };
    world.spawn((Mesh3d(mesh), MeshMaterial3d(material), transform, ChildOf(joint)));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replaced_model_joins_the_rig_pass_that_is_waiting() {
        let mut world = World::new();
        let gone = world.spawn_empty().id();
        world.entity_mut(gone).despawn();
        let placement: Placement = serde_json::from_value(serde_json::json!({"id": "a", "assetId": "A", "lookAt": {"target": [0, 1, 1]}})).unwrap();
        let retry = PendingGltf {
            handle: UntypedHandle::Uuid { type_id: std::any::TypeId::of::<WorldAsset>(), uuid: bevy::asset::uuid::Uuid::nil() },
            path: String::new(),
            source_node: None,
            pose: BTreeMap::new(),
            root_offset: [0.0; 3],
            colors: BTreeMap::new(),
            mask: None,
            bind_reset: false,
            tags: vec![],
            clip: None,
            assembly: Default::default(),
            morph_weights: BTreeMap::new(),
            face_clip: BTreeMap::new(),
            face: BTreeMap::new(),
            key_nodes: vec![],
            canonical_pose: None,
            wanted: None,
            canonical_root_delta: None,
        };
        let placed = Placed {
            id: "a".into(),
            landmarks: vec![],
            pivot: Vec3::ZERO,
            forward: Vec3::Z,
            bone_map: BTreeMap::new(),
            rig_profile: None,
            sockets: BTreeMap::new(),
            unit_scale: 1.0,
            placement,
        };
        let lose = |world: &mut World| {
            world.spawn((Applied { retry: Box::new(retry.clone()), entities: vec![gone] }, placed.clone()));
            assert!(restart_replaced(world) && !restart_replaced(world));
        };
        let subset = |world: &World| world.get_resource::<stage::RigSubset>().map(|s| s.0.iter().cloned().collect::<std::collections::BTreeSet<_>>());
        // Another placement waits already.
        world.insert_resource(stage::RigPending);
        world.insert_resource(stage::RigSubset(["b".to_string()].into()));
        lose(&mut world);
        assert_eq!(subset(&world), Some(["a", "b"].map(String::from).into()));
        // A pass for everything has no list, and needs none.
        world.remove_resource::<stage::RigSubset>();
        lose(&mut world);
        assert_eq!(subset(&world), None);
        world.remove_resource::<stage::RigPending>();
        lose(&mut world);
        assert_eq!(subset(&world), Some(["a".to_string()].into()));
    }

    #[test]
    fn a_colour_replaces_dark_and_light_textures_alike() {
        let mut images = Assets::<Image>::default();
        let mut textured = |rgba: [u8; 4]| StandardMaterial {
            base_color: Color::srgb(0.3, 0.3, 0.3),
            base_color_texture: Some(images.add(Image::new_fill(
                bevy::render::render_resource::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                bevy::render::render_resource::TextureDimension::D2,
                &rgba,
                bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            ))),
            ..default()
        };
        let (dark, light) = (textured([10, 10, 10, 255]), textured([240, 240, 240, 255]));
        let red = Color::srgb(1.0, 0.0, 0.0);
        for m in [dark, light] {
            let out = edit_material(m, None, Some(SlotValue::Color(red)));
            assert_eq!((out.base_color, out.base_color_texture), (red, None), "the colour replaces the texture, whatever its brightness");
        }
        let tex = textured([0; 4]).base_color_texture.unwrap();
        let out = edit_material(StandardMaterial::default(), None, Some(SlotValue::Texture(tex.clone())));
        assert_eq!((out.base_color, out.base_color_texture), (Color::WHITE, Some(tex)));
    }

    #[test]
    fn a_colour_keeps_the_shape_of_a_cutout() {
        let texture = Assets::<Image>::default().add(Image::default());
        let hair =
            |alpha_mode| StandardMaterial { base_color: Color::srgba(1.0, 1.0, 1.0, 0.5), base_color_texture: Some(texture.clone()), alpha_mode, ..default() };
        let red = Color::srgb(1.0, 0.0, 0.0);
        for mode in [AlphaMode::Mask(0.5), AlphaMode::Blend] {
            let out = edit_material(hair(mode), None, Some(SlotValue::Color(red)));
            assert_eq!((out.base_color, out.base_color_texture), (red.with_alpha(0.5), Some(texture.clone())), "{mode:?}");
        }
        let other = Assets::<Image>::default().add(Image::default());
        let out = edit_material(hair(AlphaMode::Blend), None, Some(SlotValue::Texture(other.clone())));
        assert_eq!((out.base_color, out.base_color_texture), (Color::WHITE.with_alpha(0.5), Some(other)), "another texture keeps the opacity");
    }
}
