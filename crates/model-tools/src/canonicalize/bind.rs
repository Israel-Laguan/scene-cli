//! Put joints that rest in a frame of an animation back into the bind pose of their skins.
use super::detect::Rig;
use super::normalize::{BIND_TOLERANCE, measure, moving, name};
use crate::Result;
use crate::array::Array;
use crate::document::{Model, index, list, list_mut};
use crate::scene::{Tree, difference, local, set_local, trs, uniform_scale};
use glam::DMat4;
use ragatta_core::CanonicalBone as Bone;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// A joint that moves vertices of a skin.
struct Bound {
    skin: usize,
    joint: usize,
    inverse: DMat4,
}

/// The joints that do not rest in the bind pose, and the local matrices that put them there. Empty if they already stand in it.
pub fn pose(model: &Model, tree: &Tree, rig: &Rig) -> Result<Vec<(usize, DMat4)>> {
    let mut bound = vec![];
    for (s, used) in moving(model)?.iter().enumerate() {
        let skin = &model.doc["skins"][s];
        let binds = (!skin["inverseBindMatrices"].is_null()).then(|| model.array(&skin["inverseBindMatrices"])).transpose()?;
        for &k in used {
            let joint = list(skin, "joints").get(k).and_then(index).filter(|j| tree.order.contains(j));
            let joint = joint.ok_or_else(|| format!("skin {s} uses joints outside the scene"))?;
            let inverse = match binds {
                Some(a) if a.width != 16 || a.len() <= k => return Err(format!("skin {s} has too few inverse bind matrices")),
                Some(a) => DMat4::from_cols_array(&std::array::from_fn(|c| a.get(k, c))),
                None => DMat4::IDENTITY,
            };
            bound.push(Bound { skin: s, joint, inverse });
        }
    }
    let locals: Vec<_> = list(&model.doc, "nodes").iter().map(local).collect();
    let rest = tree.worlds(locals.clone());
    // In the bind pose, all joints of a skin move its vertices by the same matrix.
    let away = |world: DMat4| {
        let mut first = BTreeMap::new();
        bound.iter().any(|b| {
            let by = world * rest[b.joint] * b.inverse;
            difference(&(by * first.entry(b.skin).or_insert(by).inverse()), &DMat4::IDENTITY) > BIND_TOLERANCE
        })
    };
    if measure(&rest, rig).is_ok_and(|space| !away(space.world)) {
        return Ok(vec![]);
    }

    // Exporters write bind matrices for the place of the mesh, although a player ignores that place.
    let mut places: BTreeMap<usize, DMat4> = BTreeMap::new();
    for &i in &tree.order {
        let Some(skin) = index(&model.doc["nodes"][i]["skin"]) else { continue };
        if difference(places.entry(skin).or_insert(rest[i]), &rest[i]) > 1e-6 * rest[i].w_axis.abs().max_element().max(1.) {
            return Err(format!("the joints do not rest in the bind pose, and skin {skin} has meshes at different places. Export the model in its bind pose"));
        }
    }
    let mut goals: BTreeMap<usize, DMat4> = BTreeMap::new();
    let mut others = vec![];
    for b in &bound {
        let Some(place) = places.get(&b.skin) else { continue };
        if model.doc["skins"][b.skin]["inverseBindMatrices"].is_null() {
            return Err(format!("the joints do not rest in the bind pose, and skin {} has no bind matrices. Export the model in its bind pose", b.skin));
        }
        let goal = *place * b.inverse.inverse();
        if !goal.is_finite() {
            return Err(format!("{} has a bind matrix that cannot be inverted", name(model, b.joint)));
        }
        if uniform_scale(&goal).is_none() || uniform_scale(&rest[b.joint]).is_none() {
            return Err(format!("{} is mirrored or scaled unevenly. Apply its scale before exporting", name(model, b.joint)));
        }
        let old = *goals.entry(b.joint).or_insert(goal);
        others.push((b.joint, old, goal));
    }
    let mut new = locals.clone();
    let mut worlds = vec![DMat4::IDENTITY; locals.len()];
    for &i in &tree.order {
        let above = tree.parents[i].map_or(DMat4::IDENTITY, |p| worlds[p]);
        if let Some(goal) = goals.get(&i) {
            new[i] = above.inverse() * *goal;
        }
        worlds[i] = above * new[i];
    }
    let space = measure(&worlds, rig)?;
    if !away(space.world) {
        return Ok(vec![]);
    }
    // The joints below such a one would move away from it, and no vertex would show that.
    let idle: Vec<_> = Bone::CORE_BONES.iter().map(|b| rig.bones[b]).filter(|i| !goals.contains_key(i)).map(|i| name(model, i)).collect();
    if !idle.is_empty() {
        let idle = idle.join(", ");
        return Err(format!("the joints do not rest in the bind pose, and {idle} moves no skin that says where it belongs. Export the model in its bind pose"));
    }
    let apart = |a: &DMat4, b: &DMat4| difference(&(space.world * *a * (space.world * *b).inverse()), &DMat4::IDENTITY) > BIND_TOLERANCE;
    let split: BTreeSet<_> = others.iter().filter(|(_, a, b)| apart(a, b)).map(|(i, ..)| name(model, *i)).collect();
    if !split.is_empty() {
        let split: Vec<_> = split.into_iter().collect();
        return Err(format!("the skins disagree about the bind pose of {}. Export the model in its bind pose", split.join(", ")));
    }
    // With the place of another mesh, everything would have another size than in the clips.
    let size = |m: &DMat4| uniform_scale(m).unwrap_or(f64::NAN);
    if !goals.iter().any(|(i, goal)| (size(goal) / size(&rest[*i]) - 1.).abs() < 0.01) {
        return Err("the bind pose has another size than the rest pose. Export the model in its bind pose".into());
    }
    Ok(goals.into_keys().filter(|&i| difference(&new[i], &locals[i]) > 1e-9).map(|i| (i, new[i])).collect())
}

/// Gives the joints these matrices. Clips that left one of them alone get its old place as a key, so that they show the same as before.
pub fn apply(model: &mut Model, posed: &[(usize, DMat4)]) -> Result<()> {
    let mut old = vec![];
    for (i, _) in posed {
        let node = &model.doc["nodes"][*i];
        let (t, r, s) = trs(node);
        let whole = local(node);
        if difference(&DMat4::from_scale_rotation_translation(s, r, t), &whole) > 1e-6 * whole.w_axis.abs().max_element().max(1.) {
            return Err(format!("{} is sheared, which no clip can play. Export the model in its bind pose", name(model, *i)));
        }
        old.push((*i, t, r, s));
    }
    for a in 0..list(&model.doc, "animations").len() {
        let has: BTreeSet<_> = list(&model.doc["animations"][a], "channels")
            .iter()
            .filter_map(|c| Some((index(&c["target"]["node"])?, c["target"]["path"].as_str()?.to_owned())))
            .collect();
        let mut input = None;
        for (i, t, r, s) in &old {
            for (path, value) in [("translation", t.to_array().to_vec()), ("rotation", r.to_array().to_vec()), ("scale", s.to_array().to_vec())] {
                if has.contains(&(*i, path.to_owned())) {
                    continue;
                }
                let input = *input.get_or_insert_with(|| {
                    let input = model.push("SCALAR", Array::floats(1, vec![0.]));
                    model.doc["accessors"][input]["min"] = json!([0.]);
                    input
                });
                let value: Vec<_> = value.iter().map(|v| *v as f32).collect();
                let output = model.push(if value.len() == 4 { "VEC4" } else { "VEC3" }, Array::floats(value.len(), value));
                let clip = &mut model.doc["animations"][a];
                let sampler = list(clip, "samplers").len();
                list_mut(clip, "samplers").push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
                list_mut(clip, "channels").push(json!({"sampler": sampler, "target": {"node": i, "path": path}}));
            }
        }
    }
    for (i, place) in posed {
        set_local(&mut model.doc["nodes"][*i], place);
    }
    Ok(())
}
