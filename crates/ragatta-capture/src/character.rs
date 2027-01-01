//! File-backed preparation. Core reconciliation stays deterministic and free of IO.
use crate::{blob::BlobStore, canonical::generate_scoped_profile, rebake};
use ragatta_core::{AppState, AssetDef, AssetKind, LibraryDoc, ReconcileError, SCHEMA_VERSION, assembly::Component};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub fn profile_asset(asset: &mut AssetDef) -> Result<(), String> {
    if asset.kind != AssetKind::Character || asset.source_uri.starts_with("builtin:") {
        return Ok(());
    }
    let path = Path::new(&asset.source_uri);
    if asset.rig_profile.is_none() && path.is_file() {
        let profile = generate_scoped_profile(path, &asset.legacy_map, asset.source_node.as_deref())?;
        if !profile.bones.is_empty() {
            profile.validate()?;
            asset.rig_profile = Some(profile);
        }
    }
    asset.upgrade_poses()
}

/// Nodes of the first scene, the only one that is drawn.
pub(crate) fn drawn_nodes(doc: &gltf::Document) -> Vec<gltf::Node<'_>> {
    let mut out: Vec<_> = doc.scenes().next().into_iter().flat_map(|s| s.nodes()).collect();
    let mut i = 0;
    while i < out.len() {
        out.extend(out[i].children().collect::<Vec<_>>());
        i += 1;
    }
    out
}

/// Reads Il Teatrino's skeleton tag (`extras.il_teatrino`): a tagged humanoid is a character, and its rig bindings name the
/// fingers and eyes. The 17 body joints have standard names. Its sockets are kept if the file has their joints.
/// Modules of a version that this program does not know are an error.
pub fn read_skeleton_tag(asset: &mut AssetDef, set_kind: bool) -> Result<(), String> {
    use il_teatrino_model::{rig, tag};
    let Ok(doc) = gltf::Gltf::open(&asset.source_uri) else { return Ok(()) };
    let scenes: Vec<_> = doc.scenes().take(1).filter_map(|s| s.extras().as_ref().map(|e| e.get().to_owned())).collect();
    let nodes: Vec<_> = drawn_nodes(&doc).iter().filter_map(|n| n.extras().as_ref().map(|e| e.get().to_owned())).collect();
    let humanoid = tag::actor_tag(scenes.iter().map(String::as_str), nodes.iter().map(String::as_str))
        .and_then(|(found, _, value)| matches!(found, tag::IlTeatrinoTag::CanonicalHumanoid { .. }).then_some(value));
    // Something with modules and without all 17 controls has a kind of its own.
    let other = || scenes.iter().filter_map(|raw| tag::tag_value(raw)).find(|v| v["schema"] == 1 && v["kind"] == "modular_character");
    let Some(value) = humanoid.or_else(other) else { return Ok(()) };
    if set_kind {
        asset.kind = AssetKind::Character;
    }
    let mut bind = |bone: String, node: &str| {
        asset.legacy_map.entry(bone).or_insert_with(|| ragatta_core::BoneTarget::Node(node.to_owned()));
    };
    // `canonicalize` can add these joints above the skin's own, where a search of the skin does not see them.
    for name in ragatta_core::CanonicalBone::CORE_BONES.map(|b| b.crosswalk_name()) {
        if doc.nodes().any(|n| n.name() == Some(name)) {
            bind(name.into(), name);
        }
    }
    for s in tag::sockets(&value) {
        if drawn_nodes(&doc).iter().any(|n| n.name() == Some(&s.joint)) {
            let socket = ragatta_core::rig::ModelSocket { joint: s.joint, offset_m: s.offset_m, rot_deg: s.rot_deg, scale: s.scale };
            asset.model_sockets.entry(s.name).or_insert(socket);
        }
    }
    if let Some(found) = ragatta_core::modules::Manifest::from_tag(&value)? {
        for (name, joint) in found.joint_names() {
            if drawn_nodes(&doc).iter().any(|n| n.name() == Some(joint)) {
                bind(name, joint);
            }
        }
        asset.modules = Some(Box::new(found));
    }
    let Some(rig) = rig::RigProfile::from_tag(&value) else { return Ok(()) };
    for (finger, joints) in &rig.fingers {
        if let Some((digit, side)) = finger.split_once('.') {
            for (part, joint) in ["proximal", "intermediate", "distal"].into_iter().zip(joints) {
                bind(format!("{digit}_{part}.{side}"), joint);
            }
        }
    }
    for (bone, joint) in ["eye.L", "eye.R"].into_iter().zip(rig.eyes.iter().flatten()) {
        bind(bone.into(), joint);
    }
    Ok(())
}

pub fn libraries(paths: &[PathBuf]) -> Result<LibraryDoc, String> {
    let mut all = LibraryDoc { schema_version: SCHEMA_VERSION, assets: vec![], characters: vec![] };
    let mut ids = BTreeSet::new();
    let mut characters = BTreeSet::new();
    for path in paths {
        let doc = ragatta_core::load_library_document(path).map_err(|e| e.to_string())?;
        for a in doc.assets {
            if !ids.insert(a.id.clone()) {
                return Err(format!("duplicate asset {}", a.id));
            }
            all.assets.push(a);
        }
        for c in doc.characters {
            if !characters.insert(c.id.clone()) {
                return Err(format!("duplicate character {}", c.id));
            }
            all.characters.push(c);
        }
    }
    for a in &mut all.assets {
        if a.rig_profile.is_some() || !a.legacy_map.is_empty() || !a.poses.is_empty() || all.characters.iter().any(|c| c.asset_id == a.id) {
            profile_asset(a).map_err(|e| format!("asset {}: {e}", a.id))?;
        }
    }
    Ok(all)
}

/// A frame from `state_at` with the clothes that its cut chooses. What the live scene wears was compiled for the selected cut.
pub fn dress(mut at: AppState, blobs: &BlobStore) -> Result<AppState, ReconcileError> {
    let chooses = |scene: &ragatta_core::SceneDoc| {
        scene.cuts.iter().flat_map(|c| [&c.start, &c.end]).flat_map(|a| a.placements.values()).any(|o| o.assembly_choices.is_some())
    };
    if at.active_scene().is_some_and(chooses) {
        prepare(&mut at, blobs)?;
        // Clothes switch with the frame, so they are the same in all its moments.
        let compiled = &at.compiled;
        at.moments.iter_mut().for_each(|m| m.compiled.clone_from(compiled));
    }
    Ok(at)
}

/// The libraries, and the models that were imported earlier into this blob directory, as far as the scene uses them and no library has
/// them. So `photo`, `cuts` and `sequence` find what an agent imported.
pub fn libraries_for(paths: &[PathBuf], blob_dir: &Path, scene: &ragatta_core::SceneDoc) -> Result<LibraryDoc, String> {
    let mut all = libraries(paths)?;
    // Every character of a library is checked against its model, also one that the scene does not use.
    let characters = scene.character_overrides.values().chain(&all.characters).map(|c| &c.asset_id);
    let mut missing: BTreeSet<String> = scene.placements.values().map(|p| &p.asset_id).chain(characters).cloned().collect();
    missing.retain(|id| !all.assets.iter().any(|a| a.id == *id));
    if !missing.is_empty() {
        let imported = rebake::load_generated_library(blob_dir).map_err(|e| e.to_string())?;
        all.assets.extend(imported.into_iter().filter(|a| missing.contains(&a.id)));
    }
    Ok(all)
}

/// Prepare only the active scene. Cache artifact paths never become authored asset IDs.
pub fn prepare(state: &mut AppState, blobs: &BlobStore) -> Result<(), ReconcileError> {
    let mut compiled = BTreeMap::new();
    let mut shared = BTreeMap::new();
    let Some(scene) = state.active_scene() else {
        state.compiled.clear();
        return Ok(());
    };
    for p in state.effective_placements() {
        let Some(a) = state.library.get(&p.asset_id) else { continue };
        let character = p.character_id.as_ref().and_then(|id| state.character(scene, id));
        let mut asm = scene.assembly(a).cloned();
        let mut hidden = vec![];
        if let Some(asm) = &mut asm {
            for (slot, def) in &mut asm.slots {
                let Some(chosen) = p.assembly_choices.get(slot).or_else(|| def.variants.keys().next()).cloned() else { continue };
                if let Some(part) = def.variants.get(&chosen) {
                    for name in part.hidden() {
                        hidden.extend(asm.body_regions.get(name).into_iter().flatten().cloned());
                    }
                }
                // Keep all node switches so the renderer can hide unworn bundled meshes.
                def.variants.retain(|id, part| id == &chosen || matches!(part, Component::Node { .. }));
            }
        }
        if character.is_none() && hidden.is_empty() {
            continue;
        }
        let key = (&a.id, p.character_id.clone(), p.assembly_choices.clone());
        let baked = match shared.entry(key) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                let mut base = a.clone();
                base.assembly = asm;
                let props = character.map(|c| c.proportions).unwrap_or_default();
                let result = rebake::compile(blobs, &blobs.root().join("characters"), &base, props, None, &hidden)
                    .map_err(|e| ReconcileError::Invalid(format!("compiling placement {}: {e}", p.id)))?;
                e.insert(result.asset)
            }
        };
        compiled.insert(p.id, baked.clone());
    }
    state.compiled = compiled;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_in_another_document_triggers_profiling_in_either_order() {
        let dir = tempfile::tempdir().unwrap();
        let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/test/CesiumMan.glb");
        let assets = dir.path().join("assets.json");
        let cast = dir.path().join("cast.json");
        std::fs::write(&assets, serde_json::json!([{"id":"man","name":"Man","kind":"Character","sourceUri":model}]).to_string()).unwrap();
        std::fs::write(&cast, r#"{"schemaVersion":2,"assets":[],"characters":[{"id":"guest","assetId":"man"}]}"#).unwrap();
        let mut paths = [assets, cast];
        for _ in 0..2 {
            assert!(libraries(&paths).unwrap().assets[0].rig_profile.is_some());
            paths.reverse();
        }
    }

    #[test]
    fn earlier_imports_fill_only_what_the_scene_needs_and_the_libraries_lack() {
        let dir = tempfile::tempdir().unwrap();
        let asset =
            |id: &str, name: &str| -> AssetDef { serde_json::from_value(serde_json::json!({"id": id, "name": name, "sourceUri": "builtin:box"})).unwrap() };
        for (id, name) in [("A", "import"), ("B", "import"), ("C", "import")] {
            rebake::upsert_generated_library(dir.path(), &asset(id, name)).unwrap();
        }
        let library = dir.path().join("library.json");
        std::fs::write(&library, serde_json::to_string(&[asset("A", "library")]).unwrap()).unwrap();
        let place = |id: &str| serde_json::json!({"id": id, "assetId": id});
        let scene = |ids: &[&str]| -> ragatta_core::SceneDoc {
            let all: BTreeMap<_, _> = ids.iter().map(|id| (*id, place(id))).collect();
            serde_json::from_value(serde_json::json!({"schemaVersion": 2, "id": "s", "name": "s", "placements": all})).unwrap()
        };
        let found = |ids: &[&str]| {
            libraries_for(std::slice::from_ref(&library), dir.path(), &scene(ids)).map(|d| d.assets.into_iter().map(|a| (a.id, a.name)).collect::<Vec<_>>())
        };
        let pair = |id: &str, name: &str| (id.to_string(), name.to_string());
        assert_eq!(found(&["A", "B", "nowhere"]).unwrap(), [pair("A", "library"), pair("B", "import")]);
        // A cast in a library can have a model that was imported.
        let cast = dir.path().join("cast.json");
        std::fs::write(&cast, r#"{"schemaVersion":2,"assets":[],"characters":[{"id":"guest","assetId":"C"}]}"#).unwrap();
        assert_eq!(libraries_for(&[cast], dir.path(), &scene(&["B"])).unwrap().assets.len(), 2);
        // A broken list of imports matters only to a scene that needs it.
        std::fs::write(dir.path().join("generated-library.json"), "{").unwrap();
        assert_eq!(found(&["A"]).unwrap(), [pair("A", "library")]);
        assert!(found(&["B"]).is_err());
    }

    /// Il Teatrino's tag makes a model a character, and names the finger and eye joints of one with its own names.
    #[test]
    fn the_skeleton_tag_gives_a_full_rig() {
        let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/assets/models");
        for (file, fingers) in [("canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb", false), ("rocketbox/v2/Female_Adult_01.low.glb", true)] {
            let uri = models.join(file).display().to_string();
            let mut asset: AssetDef = serde_json::from_value(serde_json::json!({"id":"a","name":"a","sourceUri":uri})).unwrap();
            read_skeleton_tag(&mut asset, true).unwrap();
            assert_eq!(asset.kind, AssetKind::Character, "{file}");
            profile_asset(&mut asset).unwrap();
            let profile = asset.rig_profile.unwrap();
            assert!(profile.missing_core_bones.is_empty(), "{file}: {:?}", profile.missing_core_bones);
            assert_eq!(profile.bones.contains_key(&ragatta_core::CanonicalBone::RightIndexDistal), fingers, "{file}");
            assert_eq!(profile.bones.contains_key(&ragatta_core::CanonicalBone::LeftEye), fingers, "{file}");
        }
    }
}
