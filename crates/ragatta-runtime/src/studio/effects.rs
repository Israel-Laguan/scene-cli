//! Incremental live PBR projection: only what is another thing than before is drawn anew.
use super::*;
use ragatta_core::SideEffect;
use std::collections::HashSet;

/// Returns whether the caller should poll asset readiness. The live camera belongs to the app.
/// Capture pass changes have no effect on the PBR viewport.
pub fn apply_effects(world: &mut World, resident: &mut Resident, state: &AppState, effects: &[SideEffect]) -> Result<bool, RuntimeError> {
    if effects.contains(&SideEffect::RebuildProjection) || !world.contains_resource::<list::Shown>() {
        project(world, resident, state)?;
        return Ok(true);
    }
    let next = listed(world, resident, state, RenderPassMode::PbrLit, None)?;
    let before = world.remove_resource::<list::Shown>().expect("checked above");
    let stays: HashSet<&str> = {
        let old: HashMap<&str, &list::Thing> = before.picture.things.iter().map(|t| (t.id.as_str(), t)).collect();
        next.picture.things.iter().filter(|t| old.get(t.id.as_str()) == Some(t)).map(|t| t.id.as_str()).collect()
    };
    let gone: Vec<Entity> = world.query::<(Entity, &Placed)>().iter(world).filter(|(_, p)| !stays.contains(p.id.as_str())).map(|(e, _)| e).collect();
    let changed = !gone.is_empty() || stays.len() < next.picture.things.len() || next.error.is_some();
    for e in gone {
        world.entity_mut(e).despawn();
    }
    for thing in next.picture.things.iter().filter(|t| !stays.contains(t.id.as_str())) {
        show::spawn_thing(world, resident, thing, &next.stage);
    }
    if next.picture.specks != before.picture.specks {
        show::replace_specks(world, &next.picture.specks);
    }
    if effects.contains(&SideEffect::SyncCamera) {
        face_sprites(world, &state.active_camera);
    }
    world.insert_resource(next);
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ragatta_core::{Diff, load_library_file, load_scene_file, reconcile};

    #[test]
    fn pending_rig_and_hidden_socket_parent_match_a_rebuild() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/test");
        let mut state = AppState::default();
        for asset in load_library_file(&dir.join("test-library.json")).unwrap() {
            state = reconcile(&state, Diff::ImportAsset { asset }).unwrap().0;
        }
        let mut scene = load_scene_file(&dir.join("scene.json")).unwrap();
        let mut parent = scene.placements["pl_fig"].clone();
        parent.visible = false;
        parent.sockets = serde_json::from_value(serde_json::json!([{"joint":"thigh.L","placementId":"pl_man"}])).unwrap();
        scene.placements.insert(parent.id.clone(), parent.clone());
        state = reconcile(&state, Diff::LoadScene { scene }).unwrap().0;
        let mut studio = {
            let _lock = crate::device_lifecycle();
            let Ok(studio) = std::panic::catch_unwind(|| Studio::new(24, TIMEOUT)) else { return eprintln!("SKIP: no render engine") };
            studio
        };
        let mut cache = Resident::default();
        project(studio.world(), &mut cache, &state).unwrap();
        let settled = |studio: &mut Studio| {
            for _ in 0..2000 {
                if apply_ready_gltfs(studio.world()).unwrap() {
                    let w = studio.world();
                    return w.query::<(&Placed, &Transform, &Visibility)>().iter(w).map(|(p, t, v)| (p.id.clone(), (*t, *v))).collect::<BTreeMap<_, _>>();
                }
                studio.update();
            }
            panic!("rig did not settle")
        };
        for detach in [false, true] {
            parent.transform.pos[0] += 1.;
            if detach {
                parent.sockets.clear();
            }
            let diff = Diff::UpsertPlacement { scene_id: state.active_scene_id.clone().unwrap(), placement: parent.clone() };
            let (next, fx) = reconcile(&state, diff).unwrap();
            state = next;
            apply_effects(studio.world(), &mut cache, &state, &fx).unwrap();
            let actual = settled(&mut studio);
            project(studio.world(), &mut cache, &state).unwrap();
            assert_eq!(actual, settled(&mut studio));
            assert_eq!(actual.contains_key("pl_fig"), !detach);
        }
        let _lock = crate::device_lifecycle();
        drop(studio);
    }
}
