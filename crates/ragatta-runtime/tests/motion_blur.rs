//! Motion blur of a cut: an arm that swings, a camera that pans and a mouth that opens (spike for issue #49).

#[path = "common/world.rs"]
mod world;

use ragatta_core::{AppState, RenderPassMode, state_at};
use ragatta_runtime::{CaptureEngine, CaptureRequest, RuntimeError};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use world::{asset, avatar};

const CUTS: [&str; 3] = ["arm", "pan", "face"];
/// Seven frames, with the fastest part in the middle.
const FRAMES: u32 = 7;
const MIDDLE: u32 = 3;

fn state(finish: Value) -> AppState {
    let box_ = serde_json::from_value(json!({"id": "BOX", "name": "box", "sourceUri": "builtin:box"})).unwrap();
    let room = serde_json::from_value(json!({"id": "ROOM", "name": "room", "sourceUri": "builtin:room"})).unwrap();
    let camera = |pos: [f32; 3], target: [f32; 3], mm: f32| json!({"pos": pos, "target": target, "focalLengthMm": mm});
    let cut = |id: &str, order: u32, start: Value, end: Value| {
        json!({"id": id, "order": order, "name": id, "durationFrames": FRAMES, "deterministicSeed": 1, "start": start, "end": end, "postProcess": finish})
    };
    let body = camera([0., 1.3, 3.2], [0.25, 1.15, 0.], 35.);
    let close = camera([0., 1.62, 0.9], [0., 1.6, 0.], 60.);
    let (down, up) = (json!([0., 0., -0.62932, 0.777146]), json!([0., 0., 0.34202, 0.93969]));
    let down_right = json!([0., 0., 0.62932, 0.777146]);
    world::state(
        [asset("F", &avatar()), box_, room],
        json!({
            "fps": 24,
            "placements": {
                "room": {"id": "room", "assetId": "ROOM"},
                "crate": {"id": "crate", "assetId": "BOX", "transform": {"pos": [-0.9, 0., -0.8], "rot": [0, 0.4, 0], "scale": [0.5, 1.2, 0.5]}, "materialOverrides": {"color": "#b5402a"}},
                "woman": {"id": "woman", "assetId": "F", "poseOrAnim": "canonical:clip/swing"},
            },
            "lights": {"key": {"id": "key", "kind": "directional", "colorHex": "#fff4e6", "intensity": 2.4, "pos": [-3, 6, 5], "target": [0, 0.8, 0], "castShadow": true}},
            "canonicalClips": {"swing": {"id": "swing", "durationSec": 0.25, "sampleTimesSec": [0., 0.25], "looping": false,
                "boneTracks": {"upper_arm.L": [down, up], "upper_arm.R": [down_right, down_right]}}},
            "cuts": [
                cut("arm", 1, json!({"camera": body}), json!({"camera": body})),
                cut("pan", 2, json!({"camera": camera([0., 1.3, 3.2], [-1.5, 1.15, 0.], 35.)}), json!({"camera": camera([0., 1.3, 3.2], [1.5, 1.15, 0.], 35.)})),
                cut("face", 3, json!({"camera": close, "placements": {"woman": {"morphWeights": {"AK_25_JawOpen": 0.}}}}),
                    json!({"camera": close, "placements": {"woman": {"morphWeights": {"AK_25_JawOpen": 1.}}}})),
            ],
        }),
    )
}

fn shot(engine: &CaptureEngine, state: AppState, pass: RenderPassMode, size: (u32, u32), to: &Path) -> Result<String, RuntimeError> {
    engine.capture(state, CaptureRequest { width: size.0, height: size.1, pass, out_path: to.into() }).map(|r| r.sha256)
}

/// Pictures and times for the issue: `MOTION_BLUR_PICTURES=DIR cargo test --workspace --test motion_blur -- --ignored --nocapture`.
#[test]
#[ignore = "draws pictures to look at"]
fn pictures() {
    let dir = PathBuf::from(std::env::var("MOTION_BLUR_PICTURES").expect("a directory"));
    let samples: Vec<u32> = std::env::var("SAMPLES").unwrap_or("16".into()).split(',').map(|n| n.parse().unwrap()).collect();
    let engine = CaptureEngine::spawn(24);
    let size = (640, 360);
    let (plain, tag) = (state(Value::Null), std::env::var("TAG").unwrap_or("mean".into()));
    for cut in CUTS {
        // The first picture of an engine also builds its pipelines.
        shot(&engine, state_at(&plain, cut, 0).unwrap(), RenderPassMode::PbrLit, size, &dir.join("warm.png")).unwrap();
        let time = |name: String, s: &AppState| {
            let mut ms: Vec<_> = (0..5)
                .map(|_| {
                    let started = std::time::Instant::now();
                    shot(&engine, state_at(s, cut, MIDDLE).unwrap(), RenderPassMode::PbrLit, size, &dir.join(format!("{cut}-{name}.png"))).unwrap();
                    started.elapsed().as_millis()
                })
                .collect();
            ms.sort();
            println!("{cut} {name}: {} ms, {} to {}", ms[2], ms[0], ms[4]);
        };
        time("sharp".into(), &plain);
        for n in &samples {
            time(format!("{tag}-{n}"), &state(json!({"shutterDeg": 180, "shutterSamples": n})));
        }
    }
    engine.shutdown();
}

#[test]
fn a_blurred_frame_is_the_same_whatever_was_drawn_before_and_other_passes_stay_sharp() {
    use RenderPassMode::{CelOutline, Depth, PbrLit, SemanticMask};
    let dir = tempfile::tempdir().unwrap();
    let (plain, blurred) = (state(Value::Null), state(json!({"shutterDeg": 180, "shutterSamples": 4})));
    let draw = |engine: &CaptureEngine, s: &AppState, cut: &str, frame: u32, pass| {
        shot(engine, state_at(s, cut, frame).unwrap(), pass, (160, 90), &dir.path().join("a.png"))
    };
    let engine = CaptureEngine::spawn(24);
    if let Err(RuntimeError::EngineUnavailable(m)) = draw(&engine, &plain, "arm", 0, PbrLit) {
        eprintln!("SKIP: no render engine: {m}");
        return engine.shutdown();
    }
    let all: Vec<_> = CUTS.iter().flat_map(|cut| [1, MIDDLE, FRAMES - 1].map(|f| (*cut, f))).collect();
    let forward: Vec<_> = all.iter().map(|(cut, f)| draw(&engine, &blurred, cut, *f, PbrLit).unwrap()).collect();
    let mut backward: Vec<_> = all.iter().rev().map(|(cut, f)| draw(&engine, &blurred, cut, *f, PbrLit).unwrap()).collect();
    backward.reverse();
    let sharp: Vec<_> = all.iter().map(|(cut, f)| draw(&engine, &plain, cut, *f, PbrLit).unwrap()).collect();
    let others = [Depth, SemanticMask, CelOutline].map(|pass| [&plain, &blurred].map(|s| draw(&engine, s, "pan", MIDDLE, pass).unwrap()));
    // Nothing moves here.
    let mut still = state_at(&blurred, "arm", MIDDLE).unwrap();
    let here = AppState { moments: vec![], ..still.clone() };
    still.moments.iter_mut().for_each(|m| *m = here.clone());
    let still = shot(&engine, still, PbrLit, (160, 90), &dir.path().join("a.png")).unwrap();
    engine.shutdown();
    // A new renderer that has drawn nothing else.
    let engine = CaptureEngine::spawn(24);
    let alone = draw(&engine, &blurred, "pan", MIDDLE, PbrLit).unwrap();
    engine.shutdown();
    assert_eq!(forward, backward);
    assert_eq!(alone, forward[4]);
    assert!(forward.iter().zip(&sharp).all(|(a, b)| a != b), "every frame is blurred, also the last one");
    assert!(others.iter().all(|[a, b]| a == b), "depth, mask and cel stay sharp");
    assert_eq!(still, sharp[1]);
}
