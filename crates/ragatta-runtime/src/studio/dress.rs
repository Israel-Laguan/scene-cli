//! A placement of a model file: which node, pose, clip, face and clothes it has, and how its materials change.

use super::assembly;
use super::list::{Look, Part, Rgba, Shape, Texture, Thing, bare};
use super::stage::Stand;
use super::util::{SlotValue, add_variation, euler_deg, hex_color, resolve_bones, slot_values};
use super::*;
use bevy::math::{Quat, Vec3};
use ragatta_capture::frame::observed_landmarks;
use ragatta_capture::tree::{Material, Place, Tree};
use ragatta_core::{AssetDef, BoneTag, FaceBlend};

/// A placement of a model file before constraints, sockets and scores. What the model does not allow goes to `error`, and the rest
/// is as if that was not asked for. None if the model lacks the node that the asset names.
pub(super) fn dress(
    kept: &mut models::Kept,
    scene: &SceneDoc,
    a: &AssetDef,
    p: &Placement,
    (at, placed): (Place, Placed),
    paint: Option<Rgba>,
    error: &mut Option<RuntimeError>,
) -> Result<Option<(Stand, Thing)>, RuntimeError> {
    let mut refuse = |why: RuntimeError| {
        error.get_or_insert(why);
    };
    let path = a.source_uri.trim_start_matches('/').to_string();
    let placed = Placed {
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
    };
    let at = Place { scale: at.scale * a.unit_scale, ..at };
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
    let model = match kept.model(&path) {
        Ok(model) => model,
        Err(e) => {
            refuse(e);
            return Ok(Some(bare(placed, at, vec![])));
        }
    };
    let clip = match clip {
        Some((id, np)) => {
            let duration = model.clip(id).map_err(|e| RuntimeError::Asset(format!("`{path}`: {e}")))?.duration_sec;
            let seconds = p.anim_time_sec.unwrap_or(0.0);
            if let Some(np) = np {
                key_sec = np.clip_sec(seconds, duration);
            }
            Some((id, if np.is_some() { key_sec } else { seconds }))
        }
        None => None,
    };
    // Masks are flat colours: skip slot parsing and textures.
    let slots = if paint.is_some() { BTreeMap::new() } else { slot_values(assembly::materials(a, scene.assembly(a), p))? };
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
    if let Some(joint) = keyed.keys().find(|n| model.find(n).is_none()) {
        refuse(RuntimeError::Asset(format!("a keyframe names the joint `{joint}`, which the model lacks")));
    }
    for (n, q) in keyed.into_iter().filter(|(_, q)| *q != Quat::IDENTITY) {
        *pose.entry(n).or_insert(Quat::IDENTITY) *= q;
    }
    let face = named.map(|np| np.keyed_face(key_sec)).unwrap_or_default();
    let face_clip = match &p.face_clip {
        Some(f) => scene.face(f).map_err(RuntimeError::Asset)?.sample_face(f.time_sec),
        None => BTreeMap::new(),
    };
    let root_offset = named.map(|np| np.root_offset).unwrap_or_default();
    let Some(node) = a.source_node.as_ref().map_or(Some(0), |n| model.find(n)) else { return Ok(None) };

    let mut stand = Stand::new(placed, Tree::new(model.clone(), at));
    // Reset first: it puts every joint, which would undo the node placement and root offset below if one is a joint.
    if a.reset_to_bind_pose {
        stand.tree.reset_to_bind();
    }
    // Before any pose or clip lands: lookAt measures its head turn from the rest gaze.
    stand.gaze = super::rig::rest_gaze(&stand);
    stand.rest = Some(stand.tree.places.iter().map(|p| p.rotation).collect());
    let tree = &mut stand.tree;
    let above = a.source_node.as_ref().map(|_| model.nodes[node].parent.unwrap_or(0));
    if let Some(above) = above {
        model.nodes[above].children.iter().filter(|&&n| n != node).for_each(|&n| tree.hidden[n] = true);
        // The placement transform positions the model; keep its authored height/scale.
        let at = &mut tree.places[node].translation;
        (at.x, at.z) = (0.0, 0.0);
    }
    tree.places[node].translation += Vec3::from(root_offset);
    // Masks are flat colours per placement: tags would only add noise.
    let mut tags = vec![];
    for t in a.bone_tags.iter().filter(|t| paint.is_none() && p.active_tags.contains(&t.id)) {
        match tag(tree, t, nodes.get(&t.bone_name).map_or(&t.bone_name, |b| b.node())) {
            Ok(part) => tags.push(part),
            Err(e) => refuse(e),
        }
    }
    if let Some((clip, seconds)) = clip
        && let Err(e) = tree.play(clip, seconds)
    {
        refuse(RuntimeError::Asset(e));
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
        refuse(e);
    }
    tree.edit_weights(set(&p.morph_weights));

    let plan = assembly::plan(scene.assembly(a), p);
    assembly::toggle_nodes(tree, &plan);
    assembly::pick_hands(tree, &plan);
    let (garments, worn) = assembly::wear(kept, tree, &plan.skins, &p.morph_weights, &mut refuse);
    let look = |material: &Material| look(material, &slots, paint);
    let own = (0..model.nodes.len()).filter(|&n| Some(n) != above && tree.drawn(n)).flat_map(|n| {
        let part = |(i, material)| Part { node: n, at: Place::IDENTITY, shape: Shape::Own(i), look: look(material) };
        model.nodes[n].parts.iter().enumerate().map(part).collect::<Vec<_>>()
    });
    let worn = worn.into_iter().map(|(shape, material)| Part { node: 0, at: Place::IDENTITY, shape, look: look(&material) });
    let parts = own.chain(tags.into_iter().filter(|t| tree.drawn(t.node))).chain(worn).collect();
    let textures = slots.values().filter_map(|v| if let SlotValue::Texture(file) = v { Some(file.clone()) } else { None }).collect();
    let thing = Thing {
        id: p.id.clone(),
        tree: tree.clone(),
        shown: true,
        file: Some(path),
        garments,
        parts,
        bare: above.filter(|&n| n > 0),
        textures,
        turns_about: None,
    };
    Ok(Some((stand, thing)))
}

/// Gives each weight its value in `weights`, by name or as `target<index>` (T-089).
pub(super) fn set(weights: &BTreeMap<String, f32>) -> impl FnMut(&str, &mut f32) -> bool {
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

/// What the slots make of a material. B-021: a `#` colour replaces the texture of an opaque material (it does not tint it); a
/// texture file is shown as is on a white base; the mask colour replaces both, unlit.
fn look(material: &Material, slots: &BTreeMap<String, SlotValue>, paint: Option<Rgba>) -> Look {
    if let Some(color) = paint {
        return Look::flat(color);
    }
    let Some(name) = &material.name else { return Look::default() };
    let see_through = |[r, g, b, a]: Rgba| Some([r, g, b, a * material.alpha]);
    let (color, texture) = match slots.get(name) {
        // The texture of a cutout or a blended material holds the shape (hair, lashes), so a colour tints it instead.
        Some(SlotValue::Color(c)) => (see_through(*c), if material.opaque { Texture::Gone } else { Texture::Kept }),
        Some(SlotValue::Texture(file)) => (see_through([1.; 4]), Texture::File(file.clone())),
        _ => (None, Texture::Kept),
    };
    let sheen = if let Some(SlotValue::Sheen(sheen)) = slots.get(&format!("{name}:sheen")) { *sheen } else { None };
    Look { color, texture, sheen, ..Look::default() }
}

/// B-018: a marker on the tagged joint. Its offset and size are in metres: the joint's accumulated scale is divided out.
fn tag(tree: &Tree, tag: &BoneTag, node_name: &str) -> Result<Part, RuntimeError> {
    let bad = |what: String| RuntimeError::Asset(format!("bone tag `{}`: {what}", tag.id));
    let node = tree.model.find(node_name).ok_or_else(|| bad(format!("the model has no node `{node_name}`")))?;
    let shape = match tag.shape.as_str() {
        "sphere" => Shape::Ball { radius: 0.5 },
        "cube" | "box" => Shape::Box([1.; 3]),
        other => return Err(bad(format!("unknown shape `{other}` (sphere | cube)"))),
    };
    let color = hex_color(&tag.color_hex).ok_or_else(|| bad(format!("invalid colour `{}`", tag.color_hex)))?;
    // Keep the sign (mirrored joints) and only guard the magnitude. shortcut: component-wise product, so a rotated joint under
    // non-uniform scale is approximate; compose the full transform if a rig needs it.
    let scale = tree.model.above(node).fold(Vec3::ONE, |scale, n| scale * tree.places[n].scale);
    let inv = Vec3::ONE / scale.map(|s| if s.abs() < 1e-6 { 1e-6_f32.copysign(s) } else { s });
    let at = Place { translation: Vec3::from(tag.offset) * inv, scale: Vec3::from(tag.scale) * inv, ..Place::IDENTITY };
    Ok(Part { node, at, shape, look: Look::flat(color) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots(value: SlotValue) -> BTreeMap<String, SlotValue> {
        [("m".to_string(), value)].into()
    }

    #[test]
    fn a_colour_replaces_the_texture_and_a_texture_the_colour() {
        let skin = Material { name: Some("m".into()), alpha: 1., opaque: true };
        let red = [1., 0., 0., 1.];
        assert_eq!(look(&skin, &slots(SlotValue::Color(red)), None), Look { texture: Texture::Gone, ..Look::plain(red) });
        let file = Texture::File("a.png".into());
        assert_eq!(look(&skin, &slots(SlotValue::Texture("a.png".into())), None), Look { texture: file, ..Look::plain([1.; 4]) });
        assert_eq!(look(&skin, &BTreeMap::new(), None), Look::default());
        assert_eq!(look(&Material { name: None, ..skin }, &slots(SlotValue::Color(red)), Some(red)), Look::flat(red), "a mask paints all");
    }

    #[test]
    fn a_colour_keeps_the_shape_of_a_cutout() {
        let hair = Material { name: Some("m".into()), alpha: 0.5, opaque: false };
        assert_eq!(look(&hair, &slots(SlotValue::Color([1., 0., 0., 1.])), None), Look::plain([1., 0., 0., 0.5]));
        let other = look(&hair, &slots(SlotValue::Texture("b.png".into())), None);
        assert_eq!(other, Look { texture: Texture::File("b.png".into()), ..Look::plain([1., 1., 1., 0.5]) }, "another texture keeps the opacity");
    }

    #[test]
    fn a_tag_has_its_size_whatever_the_scales_above_it() {
        let scaled = |x, y, z| Place { scale: Vec3::new(x, y, z), ..Place::IDENTITY };
        let model = ragatta_capture::tree::Model::of_nodes([("mid".into(), 0, scaled(0.5, 0.5, 0.5)), ("leaf".into(), 1, scaled(1., 4., 1.))]);
        let tree = Tree::new(Arc::new(model), scaled(2., 1., -1.));
        let t: BoneTag = serde_json::from_value(
            serde_json::json!({"id": "t", "boneName": "leaf", "shape": "cube", "colorHex": "#ff0000", "scale": [1, 1, 1], "offset": [0, 1, 0]}),
        )
        .unwrap();
        let part = tag(&tree, &t, "leaf").unwrap();
        assert_eq!((part.node, part.at.scale, part.at.translation), (2, Vec3::new(1., 0.5, -2.), Vec3::new(0., 0.5, 0.)));
    }
}
