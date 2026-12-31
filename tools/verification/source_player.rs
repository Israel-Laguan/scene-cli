//! Plays the ten demo scenes in Il Teatrino itself and writes where every joint, face weight and prop is at the checkpoints.
//! `demos.py source` puts this file into a checkout of Il Teatrino, because its systems are private. Nothing here is built by scene-cli.
//! Adapted from tools/verification/old_scores.rs of that repository.
use super::*;
use jackdaw_extension::scene::SceneNodeId;

fn stage(assets: &str) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin { file_path: assets.into(), ..default() },
        bevy::world_serialization::WorldSerializationPlugin,
        bevy::mesh::MeshPlugin,
        bevy::image::ImagePlugin::default(),
        bevy::animation::AnimationPlugin,
        bevy::gltf::GltfPlugin::default(),
    ))
    .init_resource::<Assets<StandardMaterial>>()
    .init_resource::<stage::preview::PreviewLayer>()
    .init_resource::<stage::GraphCache>()
    .init_resource::<humanoid::Transport>()
    .insert_resource(ActiveCutState { cut_name: Some("c".into()), t: 0. })
    .add_observer(canonical::detect_canonical_actors)
    .add_systems(First, stage::preview::restore)
    .add_systems(Update, (humanoid::index_rigs, learn, hands::measure, bind, hands::skin::fit, hands::sync, stage::stage_tracks).chain())
    .add_systems(PostUpdate, (gaze::restore, stage::restore, performance::restore, constraints::restore).chain().before(bevy::app::AnimationSystems))
    .add_systems(
        PostUpdate,
        (constraints::apply, detail::expressions, performance::apply, stage::pose, hands::place, stage::preview::apply, gaze::apply)
            .chain()
            .after(bevy::app::AnimationSystems)
            .before(TransformSystems::Propagate),
    );
    cuts::resolve_in(&mut app, PreUpdate);
    app.finish();
    app.cleanup();
    app
}

fn vec(v: &Value) -> Vec3 {
    serde_json::from_value::<[f32; 3]>(v.clone()).unwrap().into()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn world(app: &App, e: Entity) -> Transform {
    std::iter::successors(Some(e), |e| app.world().get::<ChildOf>(*e).map(ChildOf::parent))
        .skip(1)
        .fold(*app.world().get::<Transform>(e).unwrap(), |t, e| app.world().get::<Transform>(e).unwrap().mul_transform(t))
}

fn play(assets: &str, demo: &Value) -> Value {
    let mut app = stage(assets);
    let length = demo["length"].as_u64().unwrap() as u32;
    let fov = demo["fov"].as_f64().unwrap() as f32;
    app.world_mut().spawn((
        SceneNodeId(1),
        IlTeatrinoCut {
            name: "c".into(),
            duration_frames: length,
            start_eye: vec(&demo["eye"]),
            end_eye: vec(&demo["endEye"]),
            start_target: vec(&demo["target"]),
            end_target: vec(&demo["endTarget"]),
            start_fov: fov,
            end_fov: fov,
            ..default()
        },
    ));
    if let Some(at) = demo.get("sign").filter(|s| !s.is_null()) {
        app.world_mut().spawn((Name::new("Sign"), Transform::from_translation(vec(at)), Visibility::default()));
    }
    let mut actors = vec![];
    for (i, a) in demo["actors"].as_array().unwrap().iter().enumerate() {
        let character = Character {
            clip: text(&a["clip"]),
            layer: text(&a["layer"]),
            mask: text(&a["mask"]),
            performance: a["performance"].to_string(),
            seed: a["seed"].as_u64().unwrap() as u32,
            in_place: true,
            ..default()
        };
        let [from, to]: [f32; 2] = serde_json::from_value(a["seconds"].clone()).unwrap();
        let track = IlTeatrinoTrack { cut: "c".into(), start: vec(&a["at"]), end: vec(&a["to"]), start_sec: from, end_sec: to, ..default() };
        let scene = WorldAssetRoot(app.world().resource::<AssetServer>().load(format!("{}#Scene0", text(&a["file"]))));
        let turn = Quat::from_rotation_y((a["turn"].as_f64().unwrap() as f32).to_radians());
        let pose = IlTeatrinoPose { preset: "clip".into(), bone_overrides: text(&a["pose"]) , ..default() };
        let name = Name::new(format!("Actor{i}"));
        let place = Transform::from_translation(vec(&a["at"])).with_rotation(turn);
        let e = app.world_mut().spawn((SceneNodeId(10 + i as u64), scene, name, place, Visibility::default(), character, track, pose)).id();
        actors.push((e, a["performance"].get("grip").is_some()));
    }
    for m in cuts::migration(app.world_mut()) {
        match m {
            cuts::Move::Settings(e, v) => _ = app.world_mut().entity_mut(e).insert(v),
            cuts::Move::Track(e) => _ = app.world_mut().entity_mut(e).insert(IlTeatrinoTrack::default()),
            _ => unreachable!(),
        }
    }
    let start = std::time::Instant::now();
    loop {
        app.update();
        let held: Vec<Entity> = app.world_mut().query::<&hands::Held>().iter(app.world()).map(|h| h.root).collect();
        let w = app.world();
        if actors.iter().all(|&(e, grips)| {
            w.get::<RigBindings>(e).is_some()
                && w.get::<RigProfile>(e).is_some()
                && w.get::<stage::BoundTrack>(e).is_some()
                && w.get::<Score>(e).is_some()
                && held.contains(&e) == grips
        }) {
            break;
        }
        assert!(start.elapsed().as_secs() < 60, "{} does not load", demo["name"]);
        std::thread::yield_now();
    }
    (0..5).for_each(|_| app.update());
    let mut out: Vec<Value> = vec![];
    for frame in demo["frames"].as_array().unwrap() {
        let t = frame.as_u64().unwrap() as f32 / (length - 1) as f32;
        *app.world_mut().resource_mut::<ActiveCutState>() = ActiveCutState { cut_name: Some("c".into()), t };
        // Eyes look at other eyes, so a frame needs more than one update to settle.
        (0..4).for_each(|_| app.update());
        let place = |app: &App, e: Entity| {
            let t = world(app, e);
            json!([t.translation.to_array().to_vec(), t.rotation.to_array().to_vec()].concat())
        };
        let mut now = vec![];
        for &(actor, _) in &actors {
            let rig = app.world().get::<RigBindings>(actor).unwrap();
            let (faces, mut bones) = (rig.faces.clone(), rig.named_bones.iter().map(|(_, e)| *e).filter(|e| *e != actor).collect::<Vec<_>>());
            bones.sort();
            bones.dedup();
            let joints: BTreeMap<String, Value> =
                bones.iter().filter_map(|&e| Some((app.world().get::<Name>(e)?.to_string(), place(&app, e)))).collect();
            let mut weights = BTreeMap::new();
            for e in faces {
                let w = app.world().get::<MorphWeights>(e).unwrap();
                let mesh = app.world().resource::<Assets<Mesh>>().get(w.first_mesh().unwrap()).unwrap();
                for (n, w) in mesh.try_morph_target_names().ok().flatten().unwrap().iter().zip(w.weights()) {
                    if *w != 0. {
                        weights.insert(n.clone(), *w);
                    }
                }
            }
            let held = app.world_mut().query::<(Entity, &hands::Held)>().iter(app.world()).find(|(_, h)| h.root == actor).map(|(e, _)| e);
            now.push(json!({"joints": joints, "weights": weights, "prop": held.map(|e| place(&app, e))}));
        }
        out.push(json!({"frame": frame, "actors": now}));
    }
    json!(out)
}

#[test]
#[ignore = "demos.py runs it"]
fn dump() {
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} is not set"));
    let demos: BTreeMap<String, Value> = serde_json::from_slice(&std::fs::read(var("DEMOS")).unwrap()).unwrap();
    let played: BTreeMap<_, _> = demos.iter().map(|(name, demo)| (name, play(&var("DEMOS_ASSETS"), demo))).collect();
    std::fs::write(var("DEMOS_OUT"), serde_json::to_vec(&played).unwrap()).unwrap();
}
