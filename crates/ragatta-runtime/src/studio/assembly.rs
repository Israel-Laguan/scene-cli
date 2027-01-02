//! Character assemblies (T-069). A placement wears one variant per slot: a `node` component is a node of the placement's own
//! glTF whose visibility is toggled; a `skin` component is a second skinned glTF whose meshes go onto the joints of the placement.
//! It is refused when a joint is missing or its inverse bind pose differs, and then changes nothing.
//! A garment that fits hides the regions of the body that its own tag names. The next picture starts from the whole body, so
//! they are back once the garment is gone.

use super::dress::set;
use super::list::{Garment, Shape};
use super::*;
use bevy::math::Mat4;
use ragatta_capture::tree::{Material, Model, Place, Tree};
use ragatta_core::AssetDef;
use ragatta_core::assembly::{CharacterAssemblyDef, Component as Part, IBM_TOLERANCE};

/// What a placement wears: node visibility, and the files of its garments.
#[derive(Clone, Default)]
pub(super) struct Plan {
    pub(super) show: Vec<String>,
    pub(super) hide: Vec<String>,
    pub(super) skins: Vec<String>,
}

/// Worn components of `asm` for `p`.
pub(super) fn plan(asm: Option<&CharacterAssemblyDef>, p: &Placement) -> Plan {
    let mut plan = Plan::default();
    let Some(asm) = asm else { return plan };
    for (slot, def) in &asm.slots {
        let worn = asm.worn(slot, &p.assembly_choices).map(|(id, _)| id.to_string());
        for (id, part) in &def.variants {
            let on = worn.as_deref() == Some(id);
            match part {
                Part::Node { node, .. } => (if on { &mut plan.show } else { &mut plan.hide }).push(node.clone()),
                Part::Skin { source_uri, .. } if on => plan.skins.push(source_uri.trim_start_matches('/').to_string()),
                Part::Skin { .. } => {}
            }
        }
    }
    plan
}

/// Material values of the worn variants, under the asset's slots and the placement's own overrides.
pub(super) fn materials<'a>(a: &'a AssetDef, asm: Option<&'a CharacterAssemblyDef>, p: &'a Placement) -> impl Iterator<Item = (&'a String, &'a String)> {
    let worn = asm.into_iter().flat_map(|asm| asm.worn_materials(&p.assembly_choices));
    a.material_slots.iter().chain(worn).chain(p.material_overrides.iter())
}

/// Show the worn node components and hide the others (a node worn in one slot and listed in another stays shown).
pub(super) fn toggle_nodes(tree: &mut Tree, plan: &Plan) {
    let model = tree.model.clone();
    let name = |n: usize| &model.nodes[n].name;
    let worn: Vec<usize> = (1..model.nodes.len()).filter(|&n| plan.show.contains(name(n))).collect();
    for (n, hidden) in tree.hidden.iter_mut().enumerate().skip(1) {
        let shown = plan.show.contains(name(n));
        if shown || plan.hide.contains(name(n)) {
            *hidden = !shown;
        }
    }
    // A worn node under an unworn variant node would be hidden with it: show that ancestor chain too.
    // shortcut: the ancestor's other children show with it; give nested variants separate subtrees if that matters.
    for above in worn.into_iter().flat_map(|n| model.above(n).skip(1)).filter(|&n| plan.hide.contains(name(n))) {
        tree.hidden[above] = false;
    }
}

/// Hides one mesh of a generated body, for example `torso`. A name that the body lacks does nothing.
fn hide_region(tree: &mut Tree, region: &str) {
    for (node, hidden) in tree.model.nodes.iter().zip(&mut tree.hidden) {
        *hidden |= node.name.strip_prefix("body_") == Some(region);
    }
}

/// A high-poly body has two pairs of hands in one place. Show the plain one unless a slot chooses.
pub(super) fn pick_hands(tree: &mut Tree, plan: &Plan) {
    const HANDS: [&str; 2] = ["body_hands", "body_hands_fingers"];
    let chosen = plan.show.iter().chain(&plan.hide).any(|n| HANDS.contains(&n.as_str()));
    if !chosen && HANDS.iter().all(|n| tree.model.find(n).is_some()) && super::tags::body(&tree.model).is_some() {
        hide_region(tree, "hands_fingers");
    }
}

/// Puts the garments in `files` on the joints of `tree`. One that does not fit is refused and hides nothing. Returns the garments
/// that fit, and their parts with the material that each has in its file.
pub(super) fn wear(
    kept: &mut models::Kept,
    tree: &mut Tree,
    files: &[String],
    weights: &BTreeMap<String, f32>,
    refuse: &mut impl FnMut(RuntimeError),
) -> (Vec<Garment>, Vec<(Shape, Material)>) {
    let (mut garments, mut parts) = (vec![], vec![]);
    for file in files {
        let model = match kept.model(file) {
            Ok(model) => model,
            Err(e) => {
                refuse(e);
                continue;
            }
        };
        match fit(&tree.model, &model) {
            Ok(skins) => {
                let mut own = Tree::new(model.clone(), Place::IDENTITY);
                own.edit_weights(set(weights));
                for (node, joints) in skins {
                    for (part, material) in model.nodes[node].parts.iter().enumerate().rev() {
                        let shape = Shape::Worn { garment: garments.len(), node, part, joints: joints.clone(), weights: own.weights[node].clone() };
                        parts.push((shape, material.clone()));
                    }
                }
                for region in super::tags::covered(&model) {
                    hide_region(tree, &region);
                    if region == "hands" {
                        hide_region(tree, "hands_fingers");
                    }
                }
                garments.push(Garment { file: file.clone(), model });
            }
            Err(why) => refuse(RuntimeError::Asset(format!("assembly: {why}"))),
        }
    }
    (garments, parts)
}

/// Every node with a skinned mesh, in the order of [`Model::from_below`].
fn skinned(model: &Model) -> impl Iterator<Item = usize> {
    model.from_below().into_iter().filter(|&n| !model.skin(n).is_empty() && !model.nodes[n].parts.is_empty())
}

/// The joints of the wearer for every skinned node of a garment. Each must have the name and the inverse bind pose that the
/// garment was made for.
fn fit(wearer: &Model, garment: &Model) -> Result<Vec<(usize, Vec<usize>)>, String> {
    let base: HashMap<&str, (usize, Mat4)> =
        skinned(wearer).flat_map(|n| wearer.skin(n)).flatten().map(|&(joint, bind)| (wearer.nodes[joint].name.as_str(), (joint, bind))).collect();
    let skins = skinned(garment).map(|node| {
        let joints = garment.skin(node).iter().map(|joint| {
            let (joint, bind) = joint.ok_or("a garment joint has no node or no inverse bind pose")?;
            let name = &garment.nodes[joint].name;
            let (target, own) = base.get(name.as_str()).ok_or_else(|| format!("missing base joint `{name}`"))?;
            if own.abs_diff_eq(bind, IBM_TOLERANCE) { Ok(*target) } else { Err(format!("inverse bind pose mismatch on joint `{name}`")) }
        });
        Ok((node, joints.collect::<Result<_, String>>()?))
    });
    let skins = skins.collect::<Result<Vec<_>, String>>()?;
    if skins.is_empty() { Err("garment has no skinned mesh".into()) } else { Ok(skins) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn asset() -> AssetDef {
        let c = |kind: serde_json::Value| {
            let mut c = kind;
            c["provenance"] = json!({"author":"A","sourceUrl":"u","version":"1","license":"CC0-1.0"});
            c
        };
        serde_json::from_value(json!({ "id": "H", "name": "h", "sourceUri": "h.glb", "materialSlots": {"skin": "#111111"}, "assembly": {
            "skeleton": "rig",
            "slots": {
                "top": {"variants": {"jacket": c(json!({"kind":"node","node":"Jacket"})), "shirt": c(json!({"kind":"node","node":"Shirt"}))}},
                "legs": {"variants": {"jeans": c(json!({"kind":"skin","sourceUri":"jeans.glb"}))}}},
            "materials": {"hair": {"black": "#000000", "red": "#ff0000"}} } }))
        .unwrap()
    }

    #[test]
    fn each_placement_wears_its_own_variants() {
        let a = asset();
        let placement =
            |choices: serde_json::Value| -> Placement { serde_json::from_value(json!({"id":"p","assetId":"H","assemblyChoices":choices})).unwrap() };
        let plan_of = |p: &Placement| plan(a.assembly.as_ref(), p);
        let first = plan_of(&placement(json!({})));
        assert_eq!((first.show, first.hide), (vec!["Jacket".to_string()], vec!["Shirt".to_string()]), "the first variant is the default");
        let second = plan_of(&placement(json!({"top":"shirt"})));
        assert_eq!((second.show, second.hide), (vec!["Shirt".to_string()], vec!["Jacket".to_string()]));
        assert_eq!([first.skins, second.skins], [["jeans.glb"]; 2], "the worn skin loads");

        let value = |choices: serde_json::Value, slot: &str| {
            let p = placement(choices);
            materials(&a, a.assembly.as_ref(), &p).filter(|(s, _)| s.as_str() == slot).map(|(_, v)| v.clone()).last()
        };
        assert_eq!(value(json!({}), "hair").as_deref(), Some("#000000"));
        assert_eq!(value(json!({"hair":"red"}), "hair").as_deref(), Some("#ff0000"));
        assert_eq!(value(json!({}), "skin").as_deref(), Some("#111111"));
        let mut p = placement(json!({"hair":"red"}));
        p.material_overrides.insert("hair".into(), "#00ff00".into());
        assert_eq!(
            materials(&a, a.assembly.as_ref(), &p).filter(|(s, _)| s.as_str() == "hair").map(|(_, v)| v.as_str()).last(),
            Some("#00ff00"),
            "an override wins"
        );
    }

    fn toggled(nodes: &[(&str, usize)], show: &str, hide: &str) -> Vec<bool> {
        let model = Model::of_nodes(nodes.iter().map(|(name, above)| (name.to_string(), *above, Place::IDENTITY)));
        let mut tree = Tree::new(Arc::new(model), Place::IDENTITY);
        toggle_nodes(&mut tree, &Plan { show: vec![show.into()], hide: vec![hide.into()], skins: vec![] });
        tree.hidden[1..].to_vec()
    }

    #[test]
    fn node_slots_toggle_independently() {
        assert_eq!(toggled(&[("Jacket", 0), ("Shirt", 0), ("Other", 0)], "Shirt", "Jacket"), [true, false, false]);
    }

    #[test]
    fn a_worn_node_under_an_unworn_variant_node_is_shown_with_it() {
        assert_eq!(toggled(&[("Parent", 0), ("Child", 1)], "Child", "Parent"), [false, false]);
    }
}
