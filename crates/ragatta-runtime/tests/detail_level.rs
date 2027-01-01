//! Does a level of detail by the size of an actor in the picture pay? Times, memory and pictures of a crowd (spike for issue #50).
//!
//! Nothing here runs by itself. Generate the bodies first, see `tools/generators/README.md`, and run one test at a time:
//! `DETAIL_MODELS=DIR/models/canonical DETAIL_OUT=DIR cargo test --workspace --test detail_level -- --ignored --nocapture a_crowd`

#[path = "common/world.rs"]
mod world;

use ragatta_core::{AppState, AssetDef, CameraDef, RenderPassMode, state_at};
use ragatta_runtime::{CaptureEngine, CaptureRequest, Capturer};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;
use world::asset;

const SIZE: (u32, u32) = (1280, 720);
const ADULT: &str = "il_teatrino_humanoid_v1";
const BODIES: [&str; 18] = [
    ADULT,
    "female",
    "old",
    "female_old",
    "young",
    "female_young",
    "herculean",
    "female_herculean",
    "pot_belly",
    "hunchback",
    "decrepit",
    "anime_young",
    "female_anime",
    "gigantism",
    "dwarfism",
    "kid",
    "chibi",
    "baby",
];
const FACE: [&str; 4] = ["eyes_standard", "mouth_standard", "nose_straight", "eyebrows"];
/// Metres from the camera to each row of the crowd.
const ROWS: [f32; 6] = [3.5, 5.5, 8., 11., 15., 20.];
const PLACES: usize = 6;

fn var(name: &str, or: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| or.into())
}

fn models() -> PathBuf {
    PathBuf::from(std::env::var("DETAIL_MODELS").expect("the folder of the generated bodies")).canonicalize().unwrap()
}

/// A body of the high-poly package at a level, dressed. Garments have one level only.
fn body(name: &str, level: u8) -> AssetDef {
    let high = models().join("highpoly");
    let (file, clothes) = if name == ADULT {
        (high.join(format!("{name}_hp_lod{level}.glb")), high.join("garments"))
    } else {
        (high.join(format!("archetypes/body_{name}_hp_lod{level}.glb")), high.join("archetypes/garments").join(name))
    };
    let mut a = asset(&format!("{name}:{level}"), &file);
    let wear = |slot: &str, variant: &str| {
        json!({"variants": {variant: {"kind": "skin", "sourceUri": clothes.join(format!("garment_{slot}_{variant}.glb")),
            "provenance": {"author": "A", "sourceUrl": "u", "version": "1", "license": "CC0-1.0"}}}})
    };
    a.assembly =
        Some(serde_json::from_value(json!({"skeleton": ADULT, "slots": {"top": wear("top", "jacket"), "bottom": wear("bottom", "trousers")}})).unwrap());
    a
}

/// Hair or a part of the face.
fn part(name: &str, level: u8) -> AssetDef {
    let folder = if name.starts_with("hair") { "hair" } else { "face" };
    asset(&format!("{name}:{level}"), &models().join(format!("highpoly/{folder}/{name}{}.glb", if level == 1 { "_lod1" } else { "" })))
}

/// How many pixels tall an actor is at the place where it stands. One beside or behind the camera counts as endless.
fn pixels(camera: &CameraDef, tall: f32, pos: [f32; 3], picture: u32) -> f32 {
    let [look, to]: [[f32; 3]; 2] = [camera.target, [pos[0], pos[1] + tall / 2., pos[2]]].map(|p| std::array::from_fn(|i| p[i] - camera.pos[i]));
    let dot = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    let depth = dot(look, to) / dot(look, look).sqrt();
    if depth < 0.05 { f32::INFINITY } else { tall * picture as f32 / (2. * depth * (camera.vertical_fov_rad() / 2.).tan()) }
}

fn sizes(s: &AppState) -> BTreeMap<String, f32> {
    let tall = |id: &str| s.library[id].bounds.as_ref().map_or(0., |b| b.max[1] - b.min[1]);
    let all = s.effective_placements();
    all.iter()
        .filter(|p| p.id.starts_with('a'))
        .map(|p| (p.id.clone(), pixels(&s.active_camera, tall(&p.asset_id) * p.transform.scale[1], p.transform.pos, SIZE.1)))
        .collect()
}

/// The state with the lower level for every actor, and its hair, that is smaller than `below` pixels. It depends on nothing else.
fn with_levels(s: &AppState, sizes: &BTreeMap<String, f32>, below: f32) -> AppState {
    let mut s = s.clone();
    let scene = s.scenes.get_mut(s.active_scene_id.as_ref().unwrap()).unwrap();
    for p in scene.placements.values_mut() {
        let Some(px) = p.id.get(1..3).and_then(|n| sizes.get(&format!("a{n}"))) else { continue };
        if let Some(name) = p.asset_id.strip_suffix(":0").filter(|_| *px < below) {
            p.asset_id = format!("{name}:1");
        }
    }
    s
}

fn scene(assets: Vec<AssetDef>, mut placements: serde_json::Map<String, Value>, camera: [Value; 2], frames: u32) -> AppState {
    let floor = serde_json::from_value(json!({"id": "FLOOR", "name": "floor", "sourceUri": "builtin:box"})).unwrap();
    placements.insert(
        "floor".into(),
        json!({"id": "floor", "assetId": "FLOOR", "transform": {"pos": [0, -0.1, -10], "rot": [0, 0, 0], "scale": [40, 0.1, 40]}, "materialOverrides": {"color": "#8c8073"}}),
    );
    let talk: Value = serde_json::from_slice(&std::fs::read(Path::new(world::ROOT).join("assets/poses/stand_talk.json")).unwrap()).unwrap();
    let pose = ragatta_core::CanonicalPose::from_s013_json("talk", "talk", &talk).unwrap();
    let [start, end] = camera;
    let state = world::state(
        assets.into_iter().chain([floor]),
        json!({
            "fps": 24, "placements": placements, "canonicalPoses": {"talk": pose},
            "lights": {"key": {"id": "key", "kind": "directional", "colorHex": "#fff4e6", "intensity": 2.4, "pos": [-3, 6, 5], "target": [0, 0.8, 0], "castShadow": true}},
            "cuts": [{"id": "C", "order": 1, "name": "C", "durationFrames": frames, "deterministicSeed": 1, "start": start, "end": end}],
        }),
    );
    state_at(&state, "C", 0).unwrap();
    state
}

fn actor(all: &mut serde_json::Map<String, Value>, i: usize, name: &str, pos: [f32; 3], turn: f32) {
    let (id, hair) = (format!("a{i:02}"), format!("h{i:02}"));
    all.insert(hair.clone(), json!({"id": hair, "assetId": "hair_straight:0"}));
    all.insert(
        id.clone(),
        json!({"id": id, "assetId": format!("{name}:0"), "poseOrAnim": "canonical:pose/talk", "transform": {"pos": pos, "rot": [0, turn, 0], "scale": [1, 1, 1]},
            "assemblyChoices": {"top": "jacket", "bottom": "trousers"}, "sockets": [{"joint": "head", "placementId": hair}]}),
    );
}

fn assets(names: &[&str]) -> Vec<AssetDef> {
    names.iter().flat_map(|n| [0, 1].map(|l| body(n, l))).chain([0, 1].map(|l| part("hair_straight", l))).collect()
}

/// 36 actors in six rows, who are 18 different bodies or all the same one.
fn crowd(names: &[&str]) -> AppState {
    let mut all = serde_json::Map::new();
    for i in 0..ROWS.len() * PLACES {
        let (row, place) = (i / PLACES, i % PLACES);
        let wide = 0.85 + 0.03 * ROWS[row];
        let x = (place as f32 - 2.5) * wide + if row % 2 == 1 { wide / 2. } else { 0. };
        actor(&mut all, i, names[(i * 7) % names.len()], [x, 0., -ROWS[row]], 0.2 - 0.08 * place as f32);
    }
    let camera = json!({"camera": {"pos": [0, 1.9, 0], "target": [0, 1.0, -8], "focalLengthMm": 35.}});
    scene(assets(names), all, [camera.clone(), camera], 1)
}

/// Milliseconds and hash of a picture.
fn take(engine: &CaptureEngine, state: AppState, pass: RenderPassMode, to: &Path) -> (u128, String) {
    let started = Instant::now();
    let done = engine.capture(state, CaptureRequest { width: SIZE.0, height: SIZE.1, pass, out_path: to.into() }).unwrap();
    (started.elapsed().as_millis(), done.sha256)
}

fn shot(engine: &CaptureEngine, state: AppState, pass: RenderPassMode, to: &Path) -> (image::RgbImage, String) {
    let (_, sha) = take(engine, state, pass, to);
    (image::open(to).unwrap().to_rgb8(), sha)
}

fn status(key: &str) -> u64 {
    let all = std::fs::read_to_string("/proc/self/status").unwrap();
    all.lines().find_map(|l| l.strip_prefix(key)?.trim_start_matches(':').split_whitespace().next()?.parse::<u64>().ok()).unwrap() / 1024
}

/// One way in one process, so that memory and load time are its own. `DETAIL_WAY`: high, size, low, empty, or both for a film that shows every body at both levels. `DETAIL_BODIES`: 18 or 1.
#[test]
#[ignore = "measures, and needs generated bodies"]
fn a_crowd() {
    let (way, bodies, below) = (var("DETAIL_WAY", "size"), var("DETAIL_BODIES", "18").parse().unwrap(), var("DETAIL_BELOW", "250").parse().unwrap());
    let out = PathBuf::from(var("DETAIL_OUT", "/tmp")).join(format!("crowd-{bodies}-{way}.png"));
    let mut s = state_at(&crowd(&BODIES[..bodies]), "C", 0).unwrap();
    let sizes = sizes(&s);
    match way.as_str() {
        "high" | "both" => {}
        "size" => s = with_levels(&s, &sizes, below),
        "low" => s = with_levels(&s, &sizes, f32::INFINITY),
        _ => s.scenes.values_mut().for_each(|scene| scene.placements.retain(|id, _| id == "floor")),
    }
    let before = status("VmRSS");
    let engine = CaptureEngine::spawn(24);
    // The engine and its pipelines are the same for every way.
    let mut warm = s.clone();
    warm.scenes.values_mut().for_each(|scene| scene.placements.retain(|id, _| id == "floor"));
    take(&engine, warm, RenderPassMode::PbrLit, &out);
    let (first, _) = take(&engine, s.clone(), RenderPassMode::PbrLit, &out);
    let mut ms: Vec<_> = (0..5).map(|_| take(&engine, s.clone(), RenderPassMode::PbrLit, &out).0).collect();
    ms.sort();
    if way == "both" {
        take(&engine, with_levels(&s, &sizes, f32::INFINITY), RenderPassMode::PbrLit, &out);
    }
    let low = s.active_scene().unwrap().placements.values().filter(|p| p.id.starts_with('a') && p.asset_id.ends_with(":1")).count();
    println!(
        "RESULT {way} bodies={bodies} low={low} first={first}ms picture={}ms ({} to {}) rss={}MB (start {before}) peak={}MB gpu={:?}",
        ms[2],
        ms[0],
        ms[4],
        status("VmRSS"),
        status("VmHWM"),
        engine.gpu_memory_mb()
    );
    engine.shutdown();
}

/// How far two pictures of one actor are apart, over the pixels of `mask` in either: the mean step and the share with a step over 16 of 255.
fn apart(a: &image::RgbImage, b: &image::RgbImage, masks: [&image::RgbImage; 2]) -> (f32, f32) {
    let (mut n, mut sum, mut far) = (0u32, 0f32, 0u32);
    for (x, y, p) in a.enumerate_pixels() {
        if masks.iter().all(|m| m.get_pixel(x, y).0 == [0; 3]) {
            continue;
        }
        let step = p.0.iter().zip(b.get_pixel(x, y).0).map(|(a, b)| a.abs_diff(b)).max().unwrap();
        n += 1;
        sum += f32::from(step);
        far += u32::from(step > 16);
    }
    (sum / n as f32, 100. * far as f32 / n as f32)
}

/// One actor at several sizes, at both levels. The first size shows its head only. Here it has a face.
#[test]
#[ignore = "measures, and needs generated bodies"]
fn one_actor_by_size() {
    use RenderPassMode::{PbrLit, SemanticMask};
    let out = PathBuf::from(var("DETAIL_OUT", "/tmp"));
    let engine = CaptureEngine::spawn(24);
    for px in [2800f32, 600., 400., 300., 250., 200., 150., 100., 60., 30.] {
        let mut all = serde_json::Map::new();
        actor(&mut all, 0, ADULT, [0., 0., -1837. / px], 0.3);
        for (i, name) in FACE.iter().enumerate() {
            all.insert(format!("f00{i}"), json!({"id": format!("f00{i}"), "assetId": format!("{name}:0")}));
            all["a00"]["sockets"].as_array_mut().unwrap().push(json!({"joint": "head", "placementId": format!("f00{i}")}));
        }
        let y = if px > 1000. { 1.6 } else { 0.9 };
        let camera = json!({"camera": {"pos": [0, y, 0], "target": [0, y, -1], "focalLengthMm": 35.}});
        let models = assets(&[ADULT]).into_iter().chain(FACE.iter().flat_map(|n| [0, 1].map(|l| part(n, l)))).collect();
        let s = state_at(&scene(models, all, [camera.clone(), camera], 1), "C", 0).unwrap();
        let sizes = sizes(&s);
        let low = with_levels(&s, &sizes, f32::INFINITY);
        let draw = |s: &AppState, name: &str| {
            let mut only = s.clone();
            only.scenes.values_mut().for_each(|scene| {
                scene.placements.remove("floor");
            });
            (shot(&engine, s.clone(), PbrLit, &out.join(format!("one-{px}-{name}.png"))).0, shot(&engine, only, SemanticMask, &out.join("mask.png")).0)
        };
        let ((a, ma), (b, mb)) = (draw(&s, "high"), draw(&low, "low"));
        println!("RESULT {:.0} px: apart {:?}", sizes["a00"], apart(&a, &b, [&ma, &mb]));
    }
    engine.shutdown();
}

/// An actor that comes closer for two seconds, with a level for each frame: how large the jump is at the switch, and that order does not matter.
#[test]
#[ignore = "measures, and needs generated bodies"]
fn a_walk_to_the_camera() {
    let out = PathBuf::from(var("DETAIL_OUT", "/tmp"));
    let below: f32 = var("DETAIL_BELOW", "250").parse().unwrap();
    let mut all = serde_json::Map::new();
    actor(&mut all, 0, ADULT, [0., 0., -12.], 0.3);
    let camera = json!({"pos": [0, 0.9, 0], "target": [0, 0.9, -1], "focalLengthMm": 35.});
    let end = json!({"camera": camera, "placements": {"a00": {"transform": {"pos": [0, 0, -4], "rot": [0, 0.3, 0], "scale": [1, 1, 1]}}}});
    let film = scene(assets(&[ADULT]), all, [json!({"camera": camera}), end], 48);
    let at = |frame: u32| state_at(&film, "C", frame).unwrap();
    let chosen = |frame: u32| {
        let s = at(frame);
        with_levels(&s, &sizes(&s), below)
    };
    let switch = (1..48).find(|f| sizes(&at(*f))["a00"] >= below).unwrap();
    let engine = CaptureEngine::spawn(24);
    let mut seen = HashMap::new();
    let mut before: Option<[image::RgbImage; 2]> = None;
    for frame in switch - 4..switch + 4 {
        let (by_size, sha) = shot(&engine, chosen(frame), RenderPassMode::PbrLit, &out.join(format!("walk-{frame:02}.png")));
        let (high, _) = shot(&engine, at(frame), RenderPassMode::PbrLit, &out.join("high.png"));
        if let Some([was, was_high]) = &before {
            // No mask: everything else stands still.
            let whole = |a: &image::RgbImage, b: &image::RgbImage| a.as_raw().iter().zip(b.as_raw()).map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>();
            println!(
                "RESULT frame {frame}{}: step by size {}, step at the highest level {}",
                if frame == switch { " SWITCH" } else { "" },
                whole(was, &by_size),
                whole(was_high, &high)
            );
        }
        before = Some([by_size, high]);
        seen.insert(frame, sha);
    }
    for frame in (switch - 4..switch + 4).rev() {
        assert_eq!(shot(&engine, chosen(frame), RenderPassMode::PbrLit, &out.join("again.png")).1, seen[&frame]);
    }
    engine.shutdown();
}

/// A camera that shakes moves an actor over the limit and back. Without the level of the last frame there is no margin against that.
#[test]
#[ignore = "needs generated bodies"]
fn a_shaking_camera() {
    let mut all = serde_json::Map::new();
    actor(&mut all, 0, ADULT, [0., 0., -7.35], 0.3);
    let camera = json!({"camera": {"pos": [0, 0.9, 0], "target": [0, 0.9, -1], "focalLengthMm": 35.}});
    let mut film = scene(assets(&[ADULT]), all, [camera.clone(), camera], 48);
    let sizes_of = |film: &AppState| (0..48).map(|f| sizes(&state_at(film, "C", f).unwrap())["a00"]).collect::<Vec<_>>();
    let limit = sizes_of(&film)[0];
    let beat = json!({"kind": "camera_shake", "id": "s", "startFrame": 0, "endFrame": 47, "amplitudeM": 0.03, "frequencyHz": 3.});
    film.scenes.values_mut().for_each(|s| s.cuts[0].beats.push(serde_json::from_value(beat.clone()).unwrap()));
    let all = sizes_of(&film);
    let switches = all.windows(2).filter(|w| (w[0] < limit) != (w[1] < limit)).count();
    println!(
        "RESULT limit {limit:.1} px, actor {:.1} to {:.1} px, {switches} switches in 48 frames",
        all.iter().copied().fold(f32::MAX, f32::min),
        all.iter().copied().fold(0., f32::max)
    );
}
