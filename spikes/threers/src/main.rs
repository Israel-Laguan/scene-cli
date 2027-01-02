//! `threers-spike bevy|threers OUT [WIDTHxHEIGHT]` draws the scene in the four passes and prints hashes, times and memory.

use ragatta_capture::{CaptureRequest, Capturer};
use ragatta_core::RenderPassMode::{CelOutline, Depth, PbrLit, SemanticMask};
use std::path::PathBuf;
use std::time::Instant;
use threers_spike::{ThreersEngine, scene};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let (which, out) = (args[1].as_str(), PathBuf::from(&args[2]));
    let (width, height) = args.get(3).and_then(|s| s.split_once('x')).map_or((640, 360), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let started = Instant::now();
    let threers = (which == "threers").then(ThreersEngine::new);
    let bevy = (which == "bevy").then(|| ragatta_runtime::CaptureEngine::spawn(24));
    let engine: &dyn Capturer = threers.as_ref().map_or_else(|| bevy.as_ref().expect("bevy or threers") as _, |t| t as _);
    let shot = |state, pass, name: &str| {
        let before = Instant::now();
        let done = engine.capture(state, CaptureRequest { width, height, pass, out_path: out.join(format!("{which}-{name}.png")) }).unwrap();
        (before.elapsed().as_secs_f64() * 1e3, done.sha256)
    };
    let face = [("AK_25_JawOpen", 0.6), ("AK_44_MouthSmileLeft", 0.8)];
    let state = scene::walkers(0.5, &face);
    for (pass, name) in [(PbrLit, "pbr"), (CelOutline, "cel"), (Depth, "depth"), (SemanticMask, "mask")] {
        let (ms, hash) = shot(state.clone(), pass, name);
        println!("{which} {name}: {ms:.0} ms, {}", &hash[..16]);
        if name == "pbr" {
            println!("{which} start to first picture: {:.0} ms", started.elapsed().as_secs_f64() * 1e3);
        }
    }
    shot(scene::close_up(state.clone()), PbrLit, "face");
    // Every time another moment, so that nothing of the last picture can be used again.
    let mut ms: Vec<_> = (0..11).map(|i| shot(scene::walkers(i as f32 * 0.17, &face), PbrLit, "time").0).collect();
    ms.sort_by(f64::total_cmp);
    println!("{which} later pictures: median {:.0} ms, {:.0} to {:.0}", ms[5], ms[0], ms[10]);
    if let Some(t) = &threers {
        let mut ms: Vec<_> = (0..11).map(|i| t.pose_ms(&scene::walkers(i as f32 * 0.17, &face)).unwrap()).collect();
        ms.sort_by(f64::total_cmp);
        println!("threers of which poses, in Bevy: median {:.0} ms", ms[5]);
        t.refused().iter().for_each(|r| println!("threers cannot read {r}"));
    }
    engine.shutdown();
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status.lines().filter(|l| l.starts_with("VmHWM")).for_each(|l| println!("{which} most memory: {l}"));
}
