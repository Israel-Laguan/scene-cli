//! Commands for a score: keys, expressions, looks, gestures, angles of a hand, grips, and clearing one region. Each one gives a whole
//! new score, or says why it cannot. Adapted from Il Teatrino.
use super::bends::HandBends;
use super::gestures::{self, HANDS, TRACKS};
use super::grip::edit::{self as grips, Move, Stand, Touch};
use super::{Acting, FPS, Names, Region, Score, look, num, number, upgraded, without};
use crate::channels::{EXPRESSIONS, VISEMES};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
}

#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Sides {
    Left,
    Right,
    Both,
}

impl Sides {
    fn hands(self) -> &'static [usize] {
        match self {
            Self::Left => &[0],
            Self::Right => &[1],
            Self::Both => &[0, 1],
        }
    }
}

/// One change of a score. Frames count from the start of the score, 30 a second. `ease`, `approach` and the like are lengths in frames.
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    /// Key a face channel, an expression, a viseme, a gaze track or a joint of a hand. `weight` goes from 0 to 1, and from -1 for gaze
    /// tracks and joints.
    Key { channel: String, frame: f32, weight: f32 },
    /// Remove the key of a channel at this frame. `channel` can also be `look`, `gestures.L` or `gestures.R`.
    RemoveKey { channel: String, frame: f32 },
    /// Reach a mix of expressions at this frame, in the `ease` frames before (10). All others fade out. `{"neutral": 1}` leaves none.
    /// Weights that add up to more than 1 share it.
    Expressions { mix: BTreeMap<String, f32>, frame: f32, ease: Option<f32> },
    /// Look at something from this frame on: `"camera"`, `"none"`, `"prop"`, `[x, y, z]`, `{"eyes": name}`, `{"object": name}` or
    /// `{"prop": name}`. `head` is its share of the turn (0.5). The eyes take the `ease` frames before (4), and the head is there
    /// `follow` frames after (10).
    Look { at: Value, frame: f32, head: Option<f32>, ease: Option<f32>, follow: Option<f32> },
    /// How far the eyes turn, in degrees from 0 to 60, and from 0 to 1 how far they converge on a near target. What is left out stays.
    EyeLimits { inward: Option<f32>, outward: Option<f32>, up: Option<f32>, down: Option<f32>, converge: Option<f32> },
    /// Reach a gesture at this frame, in the `ease` frames before (10): relaxed, open, fist, point, pinch, thumbUp, victory, talk,
    /// present, cylinder, precision, phone or write. In an old score with gesture tracks also grip and close.
    Gesture { side: Sides, gesture: String, frame: f32, weight: Option<f32>, ease: Option<f32> },
    /// Bend a finger in degrees on top of the pose or clip, at all times. A gesture or a grip of full weight takes its place. `base` -20 to 90, `middle` 0 to 100, `tip` 0 to 80, `spread`
    /// -30 to 30, and `oppose` 0 to 45 for the thumb. Without angles, the finger is free again.
    BendFinger {
        side: Side,
        finger: String,
        #[serde(default)]
        base: f32,
        #[serde(default)]
        middle: f32,
        #[serde(default)]
        tip: f32,
        #[serde(default)]
        spread: f32,
        #[serde(default)]
        oppose: f32,
    },
    /// Bend a wrist in degrees on top of the pose, the clip or the grip, at all times: `flexion` -70 to 80 towards the palm, `deviation` -30 to 20
    /// towards the thumb, `twist` -80 to 80. Without angles, the wrist is free again.
    BendWrist {
        side: Side,
        #[serde(default)]
        flexion: f32,
        #[serde(default)]
        deviation: f32,
        #[serde(default)]
        twist: f32,
    },
    /// Give the actor a prop that lies in front of it, with grip points measured from its model. `prop` is the id of a placement.
    AddProp { prop: String },
    /// From this frame on, a hand carries the prop. It reaches it in the `approach` frames before (15).
    PickUp { side: Side, frame: f32, approach: Option<f32>, strength: Option<f32>, point: Option<[f32; 3]> },
    /// From this frame on, a hand holds the prop and does not carry it, for `frames` or on and on. With `lift`, the arm that carries the
    /// prop brings it in front of the chest meanwhile.
    Hold {
        side: Side,
        frame: f32,
        frames: Option<f32>,
        #[serde(default)]
        lift: bool,
        approach: Option<f32>,
        release: Option<f32>,
        strength: Option<f32>,
        point: Option<[f32; 3]>,
    },
    /// Move a prop that no hand carries to this place in the scene, within `frames` (20). `rotation` in degrees, as it is if left out.
    Reposition { frame: f32, position: [f32; 3], rotation: Option<[f32; 3]>, frames: Option<f32> },
    /// A hand lets go at this frame and moves away within `frames` (10). A prop that it carried stays where it is.
    Release { side: Side, frame: f32, frames: Option<f32> },
    /// The other hand takes the prop at this frame, and the first lets go `overlap` frames later (5). With `lift`, they meet in front of
    /// the chest. Use it when the arm hangs down.
    Handoff {
        frame: f32,
        overlap: Option<f32>,
        #[serde(default)]
        lift: bool,
        approach: Option<f32>,
        strength: Option<f32>,
        point: Option<[f32; 3]>,
    },
    /// Clear one region: face, eyes, left_hand, right_hand or grip. A hand also loses its bends, and a grip lets go of `prop`. Without a
    /// region, the actor has no score any more.
    Reset { region: Option<String> },
}

/// What only the scene and the renderer know about an actor at a frame.
pub trait Surroundings {
    /// The prop and the arms at a frame, with the score as it is by now.
    fn stand(&self, now: &Acting, frame: f32) -> Result<Stand, String>;
    /// The boxes that stand for a placement as a prop, the longest first, and a name for its model.
    fn blocks(&self, prop: &str) -> Result<(String, Vec<grips::Block>), String>;
}

fn fresh() -> Value {
    json!({"version": 3, "faceLimits": true})
}

/// Adds an entry to a list in the order of its frames, or replaces the one at its frame.
fn put(list: &mut Value, frame: f32, entry: Value, at: impl Fn(&Value) -> Option<f32>) -> Result<(), String> {
    if list.is_null() {
        *list = json!([]);
    }
    let list = list.as_array_mut().ok_or("the score has something else in place of a list")?;
    list.retain(|k| at(k) != Some(frame));
    list.push(entry);
    list.sort_by(|a, b| at(a).unwrap_or_default().total_cmp(&at(b).unwrap_or_default()));
    Ok(())
}

fn expressions() -> String {
    EXPRESSIONS.iter().map(|e| e.0).collect::<Vec<_>>().join(", ")
}

fn key(v: &mut Value, channel: &str, frame: f32, weight: f32) -> Result<(), String> {
    // The tracks of one eye belong to the new gaze.
    if look::TRACKS.as_flattened().contains(&channel) && v.get("look").is_none() && v.get("eyes").is_none() {
        v["eyes"] = json!({});
        v["version"] = json!(3);
    }
    put(&mut v["tracks"][channel], frame, json!([number(frame), number(weight)]), |k| num(&k[0]))
}

fn remove_key(v: &mut Value, channel: &str, frame: f32) -> Result<(), String> {
    let gone = || format!("{channel} has no key at frame {frame}");
    // Gestures have a list for each hand.
    let (group, name) = channel.split_once('.').filter(|(g, hand)| *g == "gestures" && HANDS.contains(hand)).unwrap_or(("tracks", channel));
    let list = if channel == "look" { v.get_mut("look") } else { v.get_mut(group).and_then(|g| g.get_mut(name)) };
    let keys = list.and_then(Value::as_array_mut).ok_or_else(gone)?;
    let before = keys.len();
    keys.retain(|k| num(k.get("frame").unwrap_or(&k[0])) != Some(frame));
    if keys.len() == before {
        return Err(gone());
    }
    if !keys.is_empty() {
        return Ok(());
    }
    let all = v.as_object_mut().ok_or_else(gone)?;
    if channel == "look" {
        all.remove("look");
        // Tracks of one eye need one of the two fields.
        if v["eyes"].is_null() && look::TRACKS.as_flattened().iter().any(|k| v["tracks"].get(*k).is_some()) {
            v["eyes"] = json!({});
        } else if v["eyes"].is_null() {
            v.as_object_mut().map(|all| all.remove("eyes"));
        }
    } else if let Some(own) = all.get_mut(group).and_then(Value::as_object_mut) {
        own.remove(name);
        // A mirror of nothing does not wait for the next gesture.
        if group == "gestures" {
            own.retain(|_, list| *list != "mirror");
        }
        if own.is_empty() {
            all.remove(group);
        }
    }
    Ok(())
}

/// Keys a mix of expressions at a frame, and lets the others go.
fn blend(v: &mut Value, names: &dyn Names, mix: &BTreeMap<String, f32>, frame: f32, ease: f32) -> Result<(), String> {
    if !(0. ..f32::INFINITY).contains(&ease) {
        return Err("ease must be 0 or more frames".into());
    }
    if mix.is_empty() {
        return Err("mix names no expression. Use neutral: 1 for none".into());
    }
    for (name, weight) in mix {
        if !EXPRESSIONS.iter().any(|e| e.0 == name) {
            return Err(format!("there is no expression {name}. Use {}", expressions()));
        }
        if !(0.0..=1.).contains(weight) {
            return Err(format!("the weight of {name} must be from 0 to 1"));
        }
    }
    let score = Score::parse(v, names)?;
    for (name, _) in EXPRESSIONS {
        let given = mix.get(*name).copied();
        let mut keys = score.curves.get(*name).cloned().unwrap_or_default();
        // Start from what plays now, but not before a key that is already in between.
        let last = keys.iter().rev().map(|k| k.0).find(|f| *f < frame);
        let start = (frame - ease).max(last.unwrap_or(0.)).clamp(0., frame);
        let [from, now] = [start, frame].map(|f| score.get(name, f));
        if given.is_none() && from == 0. && now == 0. {
            continue;
        }
        keys.retain(|k| k.0 != frame);
        if start < frame && !keys.iter().any(|k| k.0 == start) {
            keys.push((start, from));
        }
        keys.push((frame, given.unwrap_or(0.)));
        keys.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The document may name the channel in another way.
        let track = v["tracks"].as_object().and_then(|t| t.keys().find(|k| names.channel(k) == *name)).cloned().unwrap_or_else(|| (*name).to_owned());
        v["tracks"][track] = keys.into_iter().map(|(f, w)| json!([number(f), number(w)])).collect();
    }
    Ok(())
}

fn look_at(v: &mut Value, frame: f32, mut entry: Value) -> Result<(), String> {
    // The older `gaze` becomes the look at frame 0.
    if let Some(gaze) = v.as_object_mut().and_then(|v| v.remove("gaze")) {
        let at = gaze.as_str().filter(|name| *name != "camera").map_or(gaze.clone(), |name| json!({"object": name}));
        v["look"] = json!([{"frame": 0, "at": at, "head": 0}]);
    }
    entry["frame"] = number(frame);
    v["version"] = json!(3);
    put(&mut v["look"], frame, entry, |k| num(&k["frame"]))
}

/// A hand that already has gesture tracks keeps them, so that an old score looks the same.
fn gesture(v: &mut Value, side: Sides, name: &str, frame: f32, weight: f32, ease: Option<f32>) -> Result<(), String> {
    for &hand in side.hands() {
        let own = HANDS[hand];
        // These two belong to the grip.
        if matches!(name, "grip" | "close") || gestures::has_tracks(|k| v["tracks"].get(k).is_some(), hand) {
            if ease.is_some() || !(TRACKS.contains(&name) || matches!(name, "grip" | "close")) {
                return Err(format!("the {} hand has gesture tracks. Remove their keys to use {name} or ease", ["left", "right"][hand]));
            }
            key(v, &format!("{name}{own}"), frame, weight)?;
            continue;
        }
        crate::Gesture::parse(name).ok_or_else(|| format!("there is no gesture {name}"))?;
        if v["gestures"][own] == "mirror" {
            v["gestures"][own] = v["gestures"][HANDS[1 - hand]].clone();
        }
        let mut beat = json!({"frame": number(frame), "pose": name, "weight": number(weight)});
        if let Some(ease) = ease {
            beat["ease"] = number(ease);
        }
        put(&mut v["gestures"][own], frame, beat, |k| num(&k["frame"]))?;
        v["version"] = json!(3);
    }
    Ok(())
}

fn bend(acting: &mut Acting, side: Side, change: impl FnOnce(&mut HandBends)) {
    let own = HANDS[side as usize];
    let mut bends = acting.bends.remove(own).unwrap_or_default();
    change(&mut bends);
    if !bends.is_empty() {
        acting.bends.insert(own.into(), bends);
    }
}

/// The score of an actor after one change. None if nothing is left of it.
pub fn edit(old: Option<&Acting>, names: &dyn Names, change: &Edit, around: &dyn Surroundings) -> Result<Option<Acting>, String> {
    let mut acting = old.cloned().unwrap_or_else(|| Acting { data: fresh(), ..Acting::default() });
    let mut v = upgraded(&acting.data)?;
    Score::parse(&v, names)?;
    let carried = |what: Move, touch: Touch, frame: f32, acting: &mut Acting, v: &mut Value| {
        if ["gripL", "gripR"].iter().any(|k| v["tracks"].get(*k).is_some()) {
            return Err("this grip uses gripL and gripR tracks. Remove their keys first".to_owned());
        }
        if v.get("grip").is_none() || acting.prop.is_none() {
            return Err("the actor has no prop. Use add_prop first".into());
        }
        let stand = around.stand(acting, frame)?;
        grips::apply(&mut v["grip"], frame, &what, touch, &stand)?;
        v["version"] = json!(3);
        Ok(())
    };
    let finite = |frame: f32| if frame.is_finite() && frame >= 0. { Ok(frame) } else { Err("frame must be 0 or more".to_owned()) };
    match change {
        Edit::Key { channel, frame, weight } => key(&mut v, channel, finite(*frame)?, *weight)?,
        Edit::RemoveKey { channel, frame } => remove_key(&mut v, channel, *frame)?,
        Edit::Expressions { mix, frame, ease } => blend(&mut v, names, mix, finite(*frame)?, ease.unwrap_or(10.))?,
        Edit::Look { at, frame, head, ease, follow } => {
            let mut entry = json!({"at": at});
            for (name, value) in [("head", head), ("ease", ease), ("follow", follow)] {
                if let Some(value) = value {
                    entry[name] = number(*value);
                }
            }
            look_at(&mut v, finite(*frame)?, entry)?;
        }
        Edit::EyeLimits { inward, outward, up, down, converge } => {
            for (name, value) in [("in", inward), ("out", outward), ("up", up), ("down", down), ("converge", converge)] {
                if let Some(value) = value {
                    v["eyes"][name] = number(*value);
                }
            }
            v["version"] = json!(3);
        }
        Edit::Gesture { side, gesture: name, frame, weight, ease } => gesture(&mut v, *side, name, finite(*frame)?, weight.unwrap_or(1.), *ease)?,
        Edit::BendFinger { side, finger, base, middle, tip, spread, oppose } => {
            let angles = [*base, *middle, *tip, *spread, *oppose];
            if *oppose != 0. && finger != "thumb" {
                return Err("only a thumb can oppose".into());
            }
            if !gestures::DIGITS.contains(&finger.as_str()) {
                return Err(format!("finger must be one of {}", gestures::DIGITS.join(", ")));
            }
            bend(&mut acting, *side, |b| {
                if angles == [0.; 5] {
                    b.fingers.remove(finger)
                } else {
                    b.fingers.insert(finger.clone(), angles)
                };
            });
        }
        Edit::BendWrist { side, flexion, deviation, twist } => {
            let angles = [*flexion, *deviation, *twist];
            bend(&mut acting, *side, |b| b.wrist = (angles != [0.; 3]).then_some(angles));
        }
        Edit::AddProp { prop } => {
            if v.get("grip").is_some() {
                return Err("the actor has a prop already. Reset the region grip first".into());
            }
            // Without a prop, keys of an older one did nothing. Now they would move the hands.
            if ["gripL", "gripR", "closeL", "closeR"].iter().any(|k| v["tracks"].get(*k).is_some()) {
                return Err("the score has gripL, gripR, closeL or closeR tracks of another prop. Remove their keys first".into());
            }
            let (path, blocks) = around.blocks(prop)?;
            // A cut can start in the middle of the score, and has nothing before.
            let arms = around.stand(&acting, acting.time_sec * FPS)?.arms.ok_or("the actor has no shoulders and arms to hold a prop with")?;
            v["grip"] = grips::lying_grip(&path, &blocks, arms.waist(), arms.scale)?;
            v["version"] = json!(3);
            acting.prop = Some(prop.clone());
        }
        Edit::PickUp { side, frame, approach, strength, point } => {
            let touch = Touch { approach: *approach, strength: *strength, point: *point, release: None };
            carried(Move::PickUp { hand: *side as usize }, touch, finite(*frame)?, &mut acting, &mut v)?;
        }
        Edit::Hold { side, frame, frames, lift, approach, release, strength, point } => {
            let touch = Touch { approach: *approach, strength: *strength, point: *point, release: *release };
            carried(Move::Hold { hand: *side as usize, frames: *frames, lift: *lift }, touch, finite(*frame)?, &mut acting, &mut v)?;
        }
        Edit::Reposition { frame, position, rotation, frames } => {
            let what = Move::Reposition { position: *position, rotation: *rotation, frames: frames.unwrap_or(20.) };
            carried(what, Touch::default(), finite(*frame)?, &mut acting, &mut v)?;
        }
        Edit::Release { side, frame, frames } => {
            carried(Move::Release { hand: *side as usize, frames: frames.unwrap_or(10.) }, Touch::default(), finite(*frame)?, &mut acting, &mut v)?;
        }
        Edit::Handoff { frame, overlap, lift, approach, strength, point } => {
            let touch = Touch { approach: *approach, strength: *strength, point: *point, release: None };
            carried(Move::Handoff { overlap: overlap.unwrap_or(5.), lift: *lift }, touch, finite(*frame)?, &mut acting, &mut v)?;
        }
        Edit::Reset { region: None } => return Ok(None),
        Edit::Reset { region: Some(name) } => {
            let region = Region::parse(name).ok_or_else(|| format!("{name} is not a region. Use {}", Region::NAMES.join(", ")))?;
            let left = without(&v, names, region)?;
            match region {
                Region::Hand(hand) => _ = acting.bends.remove(HANDS[hand]),
                Region::Grip => acting.prop = None,
                _ => {}
            }
            if left.is_none() && acting.bends.is_empty() {
                return Ok(None);
            }
            v = left.unwrap_or_else(|| json!({"version": 3}));
        }
    }
    Score::parse(&v, names)?;
    acting.data = v;
    acting.validate()?;
    Ok(Some(acting))
}

/// What a score does at a frame, for someone who wants to change it. `grip` is what the renderer adds to that.
pub fn inspect(score: &Score, acting: &Acting, frame: f32) -> Value {
    let data = &acting.data;
    let hands: serde_json::Map<_, _> = HANDS
        .iter()
        .enumerate()
        .map(|(i, own)| {
            let beats = &score.gestures[i];
            // The first key counts before its frame too.
            let beat = beats.iter().rfind(|b| b.frame <= frame).or(beats.first()).map(|b| {
                let mix: serde_json::Map<_, _> = b.mix.iter().map(|(g, w)| (g.name().to_owned(), number(*w))).collect();
                json!({"frame": number(b.frame), "pose": mix, "weight": number(b.weight)})
            });
            let next = beats.iter().find(|b| b.frame > frame).map(|b| number(b.frame));
            let tracks: serde_json::Map<_, _> =
                TRACKS.iter().map(|t| format!("{t}{own}")).filter(|t| score.get(t, frame) > 0.).map(|t| (t.clone(), number(score.get(&t, frame)))).collect();
            let p = score.grip_phase(i, frame);
            let holds = data["grip"]["holds"].as_array().into_iter().flatten().filter(|h| h["hand"] == *own);
            let from = |h: &Value, key: &str, default: f32| h[key].as_f64().map_or(default, |v| v as f32);
            let hold = holds
                .filter(|h| from(h, "start", 0.) - from(h, "approach", 15.) <= frame && from(h, "end", f32::INFINITY) + from(h, "release", 10.) >= frame)
                .max_by(|a, b| from(a, "start", 0.).total_cmp(&from(b, "start", 0.)));
            let grip = score.grip().filter(|g| g.has(i)).map(|_| {
                json!({"touches": p.reach >= 1. && p.away <= 0., "reach": number(p.reach), "offTheProp": number(p.away), "close": number(p.close), "hold": hold})
            });
            let hand = json!({"gesture": beat, "nextGestureFrame": next, "gestureTracks": tracks, "bends": acting.bends.get(*own), "grip": grip});
            ((*own).to_owned(), hand)
        })
        .collect();
    let speech: serde_json::Map<_, _> = VISEMES.iter().zip(score.speech(frame)).filter(|(_, w)| *w > 0.).map(|(n, w)| ((*n).to_owned(), number(w))).collect();
    let tracks: serde_json::Map<_, _> = score.curves.keys().map(|k| (k.clone(), number(score.get(k, frame)))).collect();
    let look = data["look"].as_array().and_then(|all| all.iter().rfind(|l| num(&l["frame"]).is_some_and(|f| f <= frame)));
    let carried = score.grip().map(|_| match grips::carrier(&data["grip"], frame) {
        Some((hand, ..)) => json!(hand.map_or("world", |h| HANDS[h])),
        // Without keys, the prop stays with the actor or its driver.
        None => data["grip"].get("driver").cloned().unwrap_or(json!("actor")),
    });
    json!({"frame": number(frame), "tracks": tracks, "speech": speech, "look": look, "hands": hands, "carriedBy": carried})
}

#[cfg(test)]
mod tests;
