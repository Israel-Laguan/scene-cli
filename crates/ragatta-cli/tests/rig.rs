//! `scene-cli rig`: a plan first, then a copy of the model, and never a changed source.
use serde_json::Value;
use std::path::Path;
use std::process::{Command, Output};

const TAILED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/assets/models/creatures/tailed.glb");

fn rig(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_scene-cli")).arg("rig").args(args).output().unwrap()
}

#[test]
fn a_plan_is_printed_and_then_made() {
    let dir = tempfile::tempdir().unwrap();
    let options = dir.path().join("options.json");
    std::fs::write(&options, r#"{"modules": {"tail.0": {"limitDeg": 30}}}"#).unwrap();
    let options = options.to_str().unwrap();
    let text = String::from_utf8(rig(&[TAILED]).stdout).unwrap();
    assert!(text.contains("tail.0       supported   offers chain") && text.contains("hand.L       approximate offers wrist"), "{text}");
    let plan: Value = serde_json::from_slice(&rig(&[TAILED, "--options", options, "--json"]).stdout).unwrap();
    let (id, out) = (plan["planId"].as_str().unwrap(), dir.path().join("made"));
    let out = out.to_str().unwrap();
    // The id of the plan without the options is another one.
    let stale = rig(&[TAILED, "--plan", id, "--out-dir", out]);
    assert!(!stale.status.success() && String::from_utf8_lossy(&stale.stderr).contains("changed") && !Path::new(out).exists());
    let source = std::fs::read(TAILED).unwrap();
    let made = rig(&[TAILED, "--options", options, "--plan", id, "--out-dir", out]);
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let made: Value = serde_json::from_slice(&made.stdout).unwrap();
    assert!(Path::new(made["path"].as_str().unwrap()).is_file() && made["comparison"]["differs"].as_array().unwrap().is_empty());
    assert_eq!(std::fs::read(TAILED).unwrap(), source);
    // A file that is there is not replaced.
    assert!(!rig(&[TAILED, "--options", options, "--plan", id, "--out-dir", out]).status.success());
}
