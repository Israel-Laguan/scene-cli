//! Name what a score asks for and a model cannot play.
use super::gestures::{DIGITS, TRACKS};
use super::look::TRACKS as EYES;
use super::{Names, Score};
use crate::channels::{BLINK, BOTH_EYES, EXPRESSIONS, GAZE, VISEMES, base, covers, parts};

/// `shapes` are the names of the model's morph targets, and `has_joint` tells whether it has a joint. Each entry reads
/// `control: what is missing`.
pub fn missing(s: &Score, names: &dyn Names, shapes: &[String], has_joint: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    // A shape without a side serves both, and one for both eyes each of them.
    let own = |k: &str| shapes.iter().any(|n| names.channel(n) == k);
    let has = |k: &str| own(k) || own(base(k));
    // Only gaze turns both eyes with one shape. A track for one eye does not.
    let turns = |k: &str| has(k) || BOTH_EYES.iter().any(|(both, each)| each.contains(&k) && own(both));
    let joints = [0, 1].map(|eye| names.eyes().is_some_and(|eyes| has_joint(&eyes[eye])));
    let jointed = joints == [true; 2];
    // The new gaze also turns the eye joints.
    let turned = jointed && s.look.is_some();
    let mut need = |control: &str, channels: &[&str]| {
        let absent: Vec<_> = channels.iter().copied().filter(|k| if channels == GAZE { !turns(k) } else { !has(k) }).collect();
        if !absent.is_empty() {
            out.push(format!("{control}: {}", absent.join(", ")));
        }
    };
    for (i, name) in VISEMES.iter().enumerate() {
        if s.cues.iter().any(|cue| cue.2 == i) {
            need("viseme", &[name]);
        }
    }
    let fingers = |hand: usize| (0..DIGITS.len()).any(|digit| names.finger(hand, digit).is_some_and(|chain| chain.iter().any(|n| has_joint(n))));
    for k in s.curves.keys().map(String::as_str) {
        match k {
            "autoBlink" => need(k, &BLINK),
            "gazeX" | "gazeY" | "saccade" => {
                if !turned {
                    need(k, &GAZE);
                }
            }
            _ if EYES.as_flattened().contains(&k) => {
                let eye = usize::from(k.ends_with('R'));
                let side = ["Left", "Right"][eye];
                if s.look.is_none() {
                    need(k, &["eyes or look in the performance"]);
                } else if !joints[eye] && !GAZE.iter().filter(|shape| shape.ends_with(side)).all(|shape| own(shape)) {
                    need(k, &["eye joints, or shapes for each eye"]);
                }
            }
            _ if names.hand_of(k).is_some() => {
                if !has_joint(k) {
                    need(k, &["joint"]);
                }
            }
            _ if has(k) => {}
            "gripL" | "gripR" | "closeL" | "closeR" => {
                let hand = usize::from(k.ends_with('R'));
                if !s.grip.as_ref().is_some_and(|g| g.has(hand)) {
                    need(k, &["grip target"]);
                } else if !fingers(hand) {
                    need(k, &["finger joints"]);
                }
            }
            _ => {
                if let Some((_, spec)) = EXPRESSIONS.iter().find(|e| e.0 == k) {
                    let absent: Vec<_> = parts(spec).map(|p| p.0).filter(|k| !covers(own, k)).collect();
                    need(k, &absent);
                } else if let Some(hand) = ['L', 'R'].iter().position(|end| k.strip_suffix(*end).is_some_and(|base| TRACKS.contains(&base))) {
                    if !fingers(hand) {
                        need(k, &["finger joints"]);
                    }
                } else {
                    need(k, &[k]);
                }
            }
        }
    }
    for (hand, side) in ["left", "right"].into_iter().enumerate() {
        if !s.gestures[hand].is_empty() && !fingers(hand) {
            out.push(format!("{side} gestures: finger joints"));
        }
    }
    for side in ["L", "R"].into_iter().enumerate().filter(|(i, _)| s.grip.as_ref().is_some_and(|g| g.has(*i))).map(|(_, side)| side) {
        let absent: Vec<_> = ["upper_arm", "forearm", "hand"].map(|part| format!("{part}.{side}")).into_iter().filter(|n| !has_joint(n)).collect();
        if !absent.is_empty() {
            out.push(format!("grip: {}", absent.join(", ")));
        }
    }
    let mut need = |control: &str, channels: &[&str]| out.push(format!("{control}: {}", channels.join(", ")));
    // Limits alone leave the eyes to the clip.
    if let Some(gaze) = s.aims() {
        if !has_joint("head") {
            need("look", &["head joint"]);
        }
        let absent: Vec<_> = GAZE.into_iter().filter(|k| !joints[usize::from(k.ends_with("Right"))] && !turns(k)).collect();
        if !absent.is_empty() {
            need("look", &absent);
        }
        // The shapes of one eye, not of both.
        if !jointed && gaze.limits.converge > 0. && !GAZE[4..].iter().all(|k| own(k)) {
            need("converge", &["eye joints, or shapes for each eye"]);
        }
    } else if s.old_target().is_some() {
        let absent: Vec<_> = GAZE.into_iter().filter(|k| !turns(k)).collect();
        if !absent.is_empty() {
            need("gaze target", &absent);
        }
        if !jointed || !has_joint("head") {
            out.push("gaze target: head or eye joints".into());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::performance::Plain;
    use serde_json::json;

    struct Model {
        eyes: Option<[String; 2]>,
        index: Option<[String; 3]>,
        aliases: &'static [(&'static str, &'static str)],
    }
    impl Names for Model {
        fn channel<'a>(&'a self, name: &'a str) -> &'a str {
            self.aliases.iter().find(|a| a.0 == name).map_or(name, |a| a.1)
        }
        fn hand_of(&self, joint: &str) -> Option<usize> {
            self.index.iter().flatten().any(|n| n == joint).then_some(1)
        }
        fn finger(&self, hand: usize, digit: usize) -> Option<&[String; 3]> {
            self.index.as_ref().filter(|_| (hand, digit) == (1, 1))
        }
        fn eyes(&self) -> Option<&[String; 2]> {
            self.eyes.as_ref()
        }
    }

    #[test]
    fn missing_channels_are_named_per_control() {
        let model = Model {
            eyes: Some(["eye.a", "eye.b"].map(String::from)),
            index: Some(["i0", "i1", "i2"].map(String::from)),
            aliases: &[("AK_44_MouthSmileLeft", "MouthSmileLeft"), ("AK_25_JawOpen", "JawOpen")],
        };
        let shapes = ["AK_44_MouthSmileLeft", "AK_25_JawOpen", "EyeBlinkLeft"].map(String::from);
        let run = |v: serde_json::Value, model: &Model, shapes: &[String], joints: &[&str]| {
            missing(&Score::parse(&v, model).unwrap(), model, shapes, &|n| joints.contains(&n))
        };
        let old = json!({"version":1,"gaze":"camera",
            "tracks":{"JawOpen":[[0,1]],"broad_smile":[[0,1]],"fistR":[[0,1]],"fistL":[[0,1]],"gripR":[[0,1]],"i2":[[0,1]],"jaw":[[0,1]],"Dimple":[[0,1]]},
            "visemes":[{"startSec":0,"endSec":1,"viseme":"PP","weight":1}]});
        let found = run(old, &model, &shapes, &["i0", "jaw"]);
        assert_eq!(
            found[..7],
            ["viseme: PP", "Dimple: Dimple", "broad_smile: CheekSquint", "fistL: finger joints", "gripR: grip target", "i2: joint", "jaw: jaw"]
        );
        assert!(found[7].starts_with("gaze target: EyeLookUpLeft") && found[8] == "gaze target: head or eye joints");
        // The new gaze also turns eye joints, but one shape for both eyes cannot make them converge.
        let one = json!({"version":3,"eyes":{},"tracks":{"gazeXL":[[0,1]]}});
        let both = ["EyeLookLeft", "EyeLookRight", "EyeLookUp", "EyeLookDown"].map(String::from);
        let each = "eye joints, or shapes for each eye";
        assert_eq!(run(one.clone(), &model, &both, &["head"]), [format!("gazeXL: {each}"), format!("converge: {each}")]);
        assert!(run(one, &model, &[], &["head", "eye.a", "eye.b"]).is_empty());
        assert!(run(json!({"version":3,"eyes":{"up":9},"tracks":{"JawOpen":[[0,1]]}}), &model, &shapes, &[]).is_empty(), "limits without a look move nothing");
        let alone = json!({"version":3,"tracks":{"gazeXL":[[0,1]]}});
        assert_eq!(run(alone, &model, &shapes, &["head", "eye.a", "eye.b"]), ["gazeXL: eyes or look in the performance"]);
    }

    #[test]
    fn a_grip_needs_an_arm_and_fingers() {
        let v = json!({"version":2,"grip":{"path":"a.glb","half":[1,1,1],"L":[0,0,0],"position":[0,1,0]},"tracks":{"gripL":[[0,1]]}});
        let score = Score::parse(&v, &Plain).unwrap();
        assert_eq!(missing(&score, &Plain, &[], &|_| true), ["gripL: finger joints"]);
        assert_eq!(missing(&score, &Plain, &[], &|n| n == "hand.L")[1..], ["grip: upper_arm.L, forearm.L"]);
        let other = json!({"version":2,"grip":v["grip"],"tracks":{"closeR":[[0,1]]}});
        assert_eq!(missing(&Score::parse(&other, &Plain).unwrap(), &Plain, &[], &|_| true), ["closeR: grip target"]);
    }
}
