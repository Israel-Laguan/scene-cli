//! Takes: numbered, frozen copies of everything a cut shows, with the photos of it. Nothing changes one later. Adapted from
//! Il Teatrino.
//!
//! A take holds the cut and what the scene gave it. The scene can change afterwards, so going back to a take writes what the scene no
//! longer gives into the cut, and says what a cut cannot set.

use crate::beat::{CutBeat, KnownBeat};
use crate::diff::ReconcileError;
use crate::model::*;
use crate::rig::RigTarget;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The takes of a cut.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutTakes {
    /// By their numbers, from 1. Shared, because every step of the history has them.
    #[serde(default)]
    pub takes: BTreeMap<u32, Arc<Take>>,
    /// The take that was picked as the good one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<u32>,
    /// The take that was photographed or loaded last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<u32>,
    /// The last number that was given out, so that none is used again.
    #[serde(default)]
    pub last: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Take {
    /// The same for the same picture, whether a value came from the cut or from the scene.
    pub print: String,
    pub fps: u32,
    /// Without its name, notes, labels and place, which are about the cut and not in its picture.
    pub cut: CutDef,
    /// What the scene said about each placement that is in the cut, or that something in it refers to.
    pub placements: BTreeMap<PlacementId, Placement>,
    /// Placements that the cut did not show.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub unseen: BTreeSet<PlacementId>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub groups: BTreeMap<GroupId, GroupDef>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lights: BTreeMap<String, LightDef>,
    /// Stands for the poses, clips, actions, characters and clothes of the scene that the cut used.
    pub rest: String,
    /// How the scene finished its pictures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_process: Option<crate::post::PostProcess>,
    #[serde(default)]
    pub photos: Vec<Photo>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Photo {
    /// Below the output directory.
    pub path: String,
    pub sha256: String,
    pub frame: u32,
    pub pass: RenderPassMode,
    pub width: u32,
    pub height: u32,
    /// Checksum of the files of each asset in the picture.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<AssetId, String>,
}

/// A short text that changes with what it stands for.
pub fn short(all: &Value) -> String {
    Sha256::digest(all.to_string()).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

impl CutTakes {
    /// The take with this picture. The current one counts first.
    pub fn with(&self, print: &str) -> Option<u32> {
        let is = |n: &u32| self.takes.get(n).is_some_and(|t| t.print == print);
        self.current.filter(is).or_else(|| self.takes.keys().copied().find(|n| is(n)))
    }

    /// Puts a frozen cut into the take with the same picture, or into a new one, and returns its number. `given` is the highest number
    /// that is known to be used: undo takes back [`Self::last`].
    pub fn keep(&mut self, frozen: Take, given: u32) -> u32 {
        let number = self.with(&frozen.print).unwrap_or_else(|| {
            self.last = self.last.max(given).max(self.takes.keys().next_back().copied().unwrap_or(0)) + 1;
            self.takes.insert(self.last, Arc::new(frozen));
            self.last
        });
        self.current = Some(number);
        number
    }

    pub fn add_photo(&mut self, number: u32, photo: Photo) {
        if let Some(take) = self.takes.get_mut(&number).map(Arc::make_mut) {
            take.photos.push(photo);
            // Someone who photographs it again wants to see it.
            take.hidden = false;
        }
    }

    /// Without the frozen settings.
    pub fn summary(&self) -> Value {
        let one = |(n, t): (&u32, &Arc<Take>)| json!({"take": n, "photos": t.photos, "hidden": t.hidden, "chosen": self.chosen == Some(*n), "current": self.current == Some(*n)});
        self.takes.iter().map(one).collect()
    }
}

/// What a cut shows of one placement at an anchor, without its name. `anim` tells a sample of the clip from its start.
fn seen(p: &Placement, sampled: bool) -> Value {
    let mut out = json!(p);
    if let Some(all) = out.as_object_mut() {
        all.remove("name");
        all.insert("sampled".into(), json!(sampled));
    }
    out
}

/// Whether this JSON may refer to a placement: by its id, by its name, or by one of its bones as `id:bone`.
fn mentions(all: &str, p: &Placement) -> bool {
    let quoted = |word: &str| !word.is_empty() && (all.contains(&json!(word).to_string()) || all.contains(&format!("\"{word}:")));
    quoted(&p.id) || quoted(&p.name)
}

/// Everything that a cut shows, whether a value comes from the cut or from the scene.
pub fn freeze(state: &AppState, cut_id: &str) -> Result<Take, ReconcileError> {
    let scene = state.active_scene().ok_or(ReconcileError::NoActiveScene)?;
    let cut = scene.cuts.iter().find(|c| c.id == cut_id).ok_or_else(|| ReconcileError::UnknownCut(cut_id.into()))?;
    let cut = CutDef { name: String::new(), order: 0, notes: String::new(), labels: vec![], ..cut.clone() };
    let one_frame = cut.duration_frames <= 1;
    let sides = |id: &str, p: &Placement| {
        let at = |a: &CutAnchor| state.overridden(scene, p, a.placements.get(id));
        let start = at(&cut.start);
        // The end of a cut of one frame never shows.
        let end = if one_frame { start.clone() } else { at(&cut.end) };
        [start, end]
    };
    let all: BTreeMap<&PlacementId, [Placement; 2]> = scene.placements.iter().map(|(id, p)| (id, sides(id, p))).collect();
    let in_shot = |id: &PlacementId| {
        let group = scene.placements[id].group.as_ref().and_then(|g| scene.groups.get(g));
        group.is_none_or(|g| g.visible) && all[id].iter().any(|p| p.visible)
    };
    let mut wanted: BTreeSet<&PlacementId> = all.keys().copied().filter(|id| in_shot(id)).collect();
    // By what it is, so that a second actor with the same pose adds nothing.
    let mut rest = BTreeMap::new();
    for beat in &cut.beats {
        match beat {
            CutBeat::Known(KnownBeat::ActionRef { action_id, .. }) => _ = rest.insert(format!("action {action_id}"), json!(scene.actions.get(action_id))),
            CutBeat::Known(KnownBeat::ObjectClip { clip_id, .. }) => _ = rest.insert(format!("object clip {clip_id}"), json!(scene.object_clips.get(clip_id))),
            _ => {}
        }
    }
    // A hidden placement can still be what someone looks at or what the camera follows.
    let mut words = json!([cut.beats, rest]).to_string();
    words += &json!(wanted.iter().map(|id| &all[*id]).collect::<Vec<_>>()).to_string();
    loop {
        // Someone who is hidden still moves what they hold.
        let holds = |id: &PlacementId| {
            all[id].iter().any(|p| {
                let prop = p.score.as_ref().and_then(|s| s.prop.as_ref());
                p.sockets.iter().map(|s| &s.placement_id).chain(prop).any(|held| wanted.contains(held))
            })
        };
        let more: Vec<_> = all.keys().copied().filter(|id| !wanted.contains(id) && (holds(id) || mentions(&words, &scene.placements[*id]))).collect();
        if more.is_empty() {
            break;
        }
        words = json!(more.iter().map(|id| &all[*id]).collect::<Vec<_>>()).to_string();
        wanted.extend(more);
    }

    let mut placements = vec![];
    for id in &wanted {
        let base = &scene.placements[*id];
        let sampled = |a: &CutAnchor| a.placements.get(*id).is_some_and(|o| o.anim_time_sec.is_some());
        let [start, end] = &all[*id];
        // A grip counts from how the actor stood before the cut.
        let stood = [start, end].iter().any(|p| p.score.as_ref().is_some_and(|s| s.prop.is_some())).then_some(base.transform.rot);
        placements.push(json!([id, seen(start, sampled(&cut.start)), seen(end, sampled(if one_frame { &cut.start } else { &cut.end })), stood]));
        let mut uses = |what: String, value: Value| {
            if !value.is_null() {
                rest.insert(what, value);
            }
        };
        let later = cut.beats.iter().filter_map(|b| match b {
            CutBeat::Known(KnownBeat::Pose { placement_id, pose_or_anim, .. }) if placement_id == *id => Some(pose_or_anim.as_str()),
            _ => None,
        });
        for pose in [start, end].into_iter().map(|p| p.pose_or_anim.as_deref().unwrap_or_default()).chain(later) {
            let asset = &base.asset_id;
            let named = match state.library.get(asset) {
                Some(a) => scene.pose(a, pose),
                None => scene.pose_overrides.get(asset).and_then(|m| m.get(pose)),
            };
            uses(format!("pose {asset}/{pose}"), json!(named));
            // It can have a shared clip of its own.
            let shared = named.and_then(|p| p.source_clip.as_deref());
            for name in [Some(pose), shared].into_iter().flatten() {
                uses(name.into(), json!(crate::canonical::parse_canonical_pose_id(name).and_then(|id| scene.canonical_poses.get(id))));
                uses(name.into(), json!(crate::canonical::parse_canonical_clip_id(name).and_then(|id| scene.canonical_clips.get(id))));
            }
        }
        for name in [start, end].into_iter().filter_map(|p| Some(p.face_clip.as_ref()?.clip.as_str())) {
            uses(format!("face {name}"), json!(crate::canonical::parse_canonical_clip_id(name).and_then(|id| scene.canonical_clips.get(id))));
        }
        uses(format!("assembly {}", base.asset_id), json!(scene.assembly_overrides.get(&base.asset_id)));
        if let Some(id) = base.character_id.as_deref() {
            uses(format!("character {id}"), json!(state.character(scene, id)));
        }
    }
    let rest = short(&json!(rest));
    let groups: BTreeMap<_, _> =
        wanted.iter().filter_map(|id| scene.placements[*id].group.as_ref()).filter_map(|g| Some((g.clone(), scene.groups.get(g)?.clone()))).collect();
    let of_groups: Vec<_> = groups.values().map(|g| json!([g.id, g.transform, g.visible, g.pose_variation])).collect();
    let lights = [CutAnchorMode::Start, CutAnchorMode::End].map(|a| scene.effective_lights(Some(&cut), a));
    let camera = |a: &CutAnchor| json!([a.camera.pos, a.camera.target, a.camera.roll_deg, a.camera.focal_length_mm, a.camera.sensor_height_mm]);
    let cameras = [camera(&cut.start), if one_frame { Value::Null } else { camera(&cut.end) }];
    let zoom = cut.zoom.filter(|z| *z != Zoom::Focal);
    // A score can look for someone by name, and then the name counts.
    let scores: Vec<_> = wanted.iter().flat_map(|id| &all[*id]).filter_map(|p| p.score.as_ref()).map(|s| s.data.to_string()).collect();
    let by_name = |p: &Placement| p.name != p.id && !p.name.is_empty() && scores.iter().any(|s| s.contains(&json!(p.name).to_string()));
    let named: Vec<_> = scene.placements.iter().filter(|(_, p)| by_name(p)).map(|(id, p)| json!([id, p.name])).collect();
    let mut picture =
        json!([scene.fps, cut.duration_frames.max(1), cut.deterministic_seed, zoom, cameras, cut.beats, placements, of_groups, lights, rest, named]);
    // Only if there is one that shows, so that takes from before keep their print.
    // Two ways to write the same finish are one. One that cannot be read counts as it is written.
    let post = cut.post_process.as_ref().or(scene.post_process.as_ref()).map(|p| p.finish().map_err(|_| p));
    if let (Some(all), Some(post)) = (picture.as_array_mut(), post.filter(|p| !p.is_ok_and(|f| f.is_off()))) {
        all.push(json!({"postProcess": post.map_or_else(|raw| json!(raw), |f| json!(f))}));
    }
    let post_process = scene.post_process.clone();
    let unseen = scene.placements.keys().filter(|id| !in_shot(id)).cloned().collect();
    let placements = wanted.into_iter().map(|id| (id.clone(), scene.placements[id].clone())).collect();
    Ok(Take {
        print: short(&picture),
        fps: scene.fps,
        cut,
        placements,
        unseen,
        groups,
        lights: scene.lights.clone(),
        rest,
        post_process,
        photos: vec![],
        hidden: false,
    })
}

/// What a cut gets when it goes back to a take.
pub struct Loaded {
    pub cut: CutDef,
    /// What the take cannot bring back.
    pub problems: Vec<String>,
}

/// Writes what the scene said then into both anchors, where the cut said nothing.
fn pin(then: &Placement, now: &Placement, o: &mut PlacementOverride) {
    fn put<T: Clone + PartialEq>(then: &T, now: &T, slot: &mut Option<T>) {
        if then != now && slot.is_none() {
            *slot = Some(then.clone());
        }
    }
    put(&then.visible, &now.visible, &mut o.visible);
    put(&then.transform, &now.transform, &mut o.transform);
    put(&then.sockets, &now.sockets, &mut o.sockets);
    put(&then.look_at, &now.look_at, &mut o.look_at);
    put(&then.aim_at, &now.aim_at, &mut o.aim_at);
    put(&then.contacts, &now.contacts, &mut o.contacts);
    put(&then.morph_weights, &now.morph_weights, &mut o.morph_weights);
    put(&then.face_clip, &now.face_clip, &mut o.face_clip);
    put(&then.score, &now.score, &mut o.score);
    put(&then.pose_variation, &now.pose_variation, &mut o.pose_variation);
    if then.pose_or_anim != now.pose_or_anim && o.pose_or_anim.is_none() {
        o.pose_or_anim.clone_from(&then.pose_or_anim);
    }
    for (then, now, slots) in [
        (&then.material_overrides, &now.material_overrides, &mut o.material_overrides),
        (&then.assembly_choices, &now.assembly_choices, &mut o.assembly_choices),
    ] {
        for (slot, value) in then.iter().filter(|(slot, value)| now.get(*slot) != Some(value)) {
            slots.get_or_insert_default().entry(slot.clone()).or_insert_with(|| value.clone());
        }
    }
}

/// Takes out of a cut what the scene cannot play any more, such as a socket for a prop that is gone, and says what that was.
fn fit(state: &AppState, scene: &SceneDoc, cut: &mut CutDef, problems: &mut Vec<String>) {
    let mut lost = BTreeSet::new();
    let gone = |t: &RigTarget| t.bone().is_some_and(|(id, _)| !scene.placements.contains_key(id));
    for anchor in [&mut cut.start, &mut cut.end] {
        for (id, o) in &mut anchor.placements {
            let Some(p) = scene.placements.get(id) else { continue };
            if let Some(sockets) = &mut o.sockets {
                let before = sockets.len();
                sockets.retain(|s| scene.placements.contains_key(&s.placement_id));
                if sockets.len() != before {
                    lost.insert((id.clone(), "sockets"));
                }
            }
            if o.look_at.as_ref().is_some_and(|l| l.as_ref().is_some_and(|l| gone(&l.target))) {
                o.look_at = None;
                lost.insert((id.clone(), "lookAt"));
            }
            if o.aim_at.as_ref().is_some_and(|a| a.as_ref().is_some_and(|a| gone(&a.target))) {
                o.aim_at = None;
                lost.insert((id.clone(), "aimAt"));
            }
            if let Some(contacts) = &mut o.contacts {
                let before = contacts.len();
                contacts.retain(|c| !c.target.as_ref().is_some_and(gone));
                if contacts.len() != before {
                    lost.insert((id.clone(), "contacts"));
                }
            }
            if o.face_clip.as_ref().and_then(Option::as_ref).is_some_and(|f| scene.face(f).is_err()) {
                o.face_clip = None;
                lost.insert((id.clone(), "faceClip"));
            }
            if let Some(Some(score)) = &mut o.score
                && score.prop.as_ref().is_some_and(|prop| !scene.placements.contains_key(prop))
            {
                score.prop = None;
                lost.insert((id.clone(), "prop of the score"));
            }
            if let (Some(asset), Some(choices)) = (state.library.get(&p.asset_id), &mut o.assembly_choices) {
                let before = choices.len();
                choices.retain(|slot, v| crate::assembly::validate_choices(scene, asset, &[(slot.clone(), v.clone())].into()).is_ok());
                if choices.len() != before {
                    lost.insert((id.clone(), "assembly slots"));
                }
                o.assembly_choices = o.assembly_choices.take().filter(|c| !c.is_empty());
            }
        }
        anchor.placements.retain(|_, o| *o != PlacementOverride::default());
    }
    let mut probe = scene.clone();
    let mut plays = |cut: &CutDef| {
        probe.cuts = vec![cut.clone()];
        crate::rig::validate(&probe, &state.library).is_ok()
    };
    // Contacts of beats come last, each on its own.
    let mut held = vec![];
    for (i, beat) in cut.beats.iter_mut().enumerate() {
        if let CutBeat::Known(KnownBeat::Pose { placement_id, contacts: Some(contacts), .. }) = beat {
            held.extend(std::mem::take(contacts).into_iter().map(|c| (i, placement_id.clone(), c)));
        }
    }
    if !plays(cut) {
        // Something else holds the prop by now, or a model lost a joint. Start from what the scene has, and put back what goes, each
        // setting on its own.
        type Put = fn(&PlacementOverride, &mut PlacementOverride);
        let settings: [(&'static str, Put); 5] = [
            ("sockets", |from, to| to.sockets.clone_from(&from.sockets)),
            ("lookAt", |from, to| to.look_at.clone_from(&from.look_at)),
            ("aimAt", |from, to| to.aim_at.clone_from(&from.aim_at)),
            ("contacts", |from, to| to.contacts.clone_from(&from.contacts)),
            ("prop of the score", |from, to| {
                if let (Some(Some(from)), Some(Some(to))) = (&from.score, &mut to.score) {
                    to.prop.clone_from(&from.prop);
                }
            }),
        ];
        let whole = cut.clone();
        let mut left = vec![];
        for (end, anchor) in [(false, &mut cut.start), (true, &mut cut.end)] {
            for (id, o) in anchor.placements.iter_mut().filter(|(_, o)| o.has_rig()) {
                (o.sockets, o.look_at, o.aim_at, o.contacts) = (None, None, None, None);
                if let Some(Some(score)) = &mut o.score {
                    score.prop = None;
                }
                left.extend(settings.iter().map(|(what, put)| (end, id.clone(), *what, *put)));
            }
        }
        // One may need another one first: a prop has to leave one hand before it is in the other.
        loop {
            let before = left.len();
            left.retain(|(end, id, _, put)| {
                let mut with = cut.clone();
                let (from, to) = if *end { (&whole.end, &mut with.end) } else { (&whole.start, &mut with.start) };
                if let (Some(from), Some(to)) = (from.placements.get(id), to.placements.get_mut(id)) {
                    put(from, to);
                }
                let goes = plays(&with);
                if goes {
                    *cut = with;
                }
                !goes
            });
            if left.len() == before {
                break;
            }
        }
        lost.extend(left.into_iter().map(|(_, id, what, _)| (id, what)));
        for anchor in [&mut cut.start, &mut cut.end] {
            anchor.placements.retain(|_, o| *o != PlacementOverride::default());
        }
    }
    for (i, id, contact) in held {
        let mut with = cut.clone();
        if let CutBeat::Known(KnownBeat::Pose { contacts: Some(contacts), .. }) = &mut with.beats[i] {
            contacts.push(contact);
        }
        if plays(&with) {
            *cut = with;
        } else {
            lost.insert((id, "contacts of a beat"));
        }
    }
    problems.extend(lost.into_iter().map(|(id, what)| format!("placement `{id}` cannot get all of its {what} back: what they need is gone or taken")));
}

/// The settings of a take for the cut that has it, and what differs all the same. The cut keeps its name, notes, labels and place.
pub fn thaw(state: &AppState, cut_id: &str, take: &Take) -> Result<Loaded, ReconcileError> {
    let scene = state.active_scene().ok_or(ReconcileError::NoActiveScene)?;
    let own = scene.cuts.iter().find(|c| c.id == cut_id).ok_or_else(|| ReconcileError::UnknownCut(cut_id.into()))?;
    let mut cut =
        CutDef { id: own.id.clone(), name: own.name.clone(), order: own.order, notes: own.notes.clone(), labels: own.labels.clone(), ..take.cut.clone() };
    let mut problems = vec![];
    if cut.post_process.is_none() && take.post_process != scene.post_process {
        // Without one then, this is how a cut says so.
        cut.post_process = Some(take.post_process.clone().unwrap_or_default());
    }
    for (id, then) in &take.placements {
        let Some(now) = scene.placements.get(id) else {
            problems.push(format!("placement `{id}` is no longer in the scene"));
            continue;
        };
        for anchor in [&mut cut.start, &mut cut.end] {
            let mut o = anchor.placements.get(id).cloned().unwrap_or_default();
            pin(then, now, &mut o);
            if o != PlacementOverride::default() {
                anchor.placements.insert(id.clone(), o);
            }
        }
        let mut other = vec![];
        for (what, differs) in [
            ("name", then.name != now.name),
            ("asset", then.asset_id != now.asset_id),
            ("character", then.character_id != now.character_id),
            ("group", then.group != now.group),
            ("clip time", then.anim_time_sec != now.anim_time_sec),
            ("pose, which was none", then.pose_or_anim.is_none() && now.pose_or_anim.is_some()),
            ("active tags", then.active_tags != now.active_tags),
        ] {
            if differs {
                other.push(what.to_owned());
            }
        }
        for (what, then, now) in
            [("material", &then.material_overrides, &now.material_overrides), ("assembly slot", &then.assembly_choices, &now.assembly_choices)]
        {
            other.extend(now.keys().filter(|slot| !then.contains_key(*slot)).map(|slot| format!("{what} {slot}")));
        }
        if !other.is_empty() {
            problems.push(format!("placement `{id}` has another {} since the take", other.join(", ")));
        }
    }
    let in_scene = |p: &Placement| p.visible && p.group.as_ref().and_then(|g| scene.groups.get(g)).is_none_or(|g| g.visible);
    for id in take.unseen.iter().filter(|id| scene.placements.get(*id).is_some_and(in_scene)) {
        for anchor in [&mut cut.start, &mut cut.end] {
            anchor.placements.entry(id.clone()).or_default().visible.get_or_insert(false);
        }
    }
    for (id, _) in scene.placements.iter().filter(|(id, p)| in_scene(p) && !take.placements.contains_key(*id) && !take.unseen.contains(*id)) {
        problems.push(format!("placement `{id}` is new since the take"));
    }
    for (id, then) in &take.groups {
        if scene.groups.get(id).is_none_or(|now| (&now.transform, now.visible, &now.pose_variation) != (&then.transform, then.visible, &then.pose_variation)) {
            problems.push(format!("group `{id}` was moved, changed or removed since the take"));
        }
    }
    for (id, then) in &take.lights {
        let Some(now) = scene.lights.get(id) else {
            problems.push(format!("light `{id}` is no longer in the scene"));
            continue;
        };
        for anchor in [&mut cut.start, &mut cut.end] {
            let mut o = anchor.lights.get(id).cloned().unwrap_or_default();
            if then.intensity != now.intensity {
                o.intensity.get_or_insert(then.intensity);
            }
            if then.color_hex != now.color_hex {
                o.color_hex.get_or_insert_with(|| then.color_hex.clone());
            }
            if o != LightOverride::default() {
                anchor.lights.insert(id.clone(), o);
            }
        }
        if *now != (LightDef { intensity: now.intensity, color_hex: now.color_hex.clone(), ..then.clone() }) {
            problems.push(format!("light `{id}` has another kind, place, target or shadow since the take"));
        }
    }
    for id in scene.lights.keys().filter(|id| !take.lights.contains_key(*id)) {
        problems.push(format!("light `{id}` is new since the take"));
    }
    if take.fps != scene.fps {
        problems.push(format!("the scene has {} frames a second, and {} in the take", scene.fps, take.fps));
    }
    fit(state, scene, &mut cut, &mut problems);
    let mut then = state.clone();
    if let Some(slot) = then.active_scene_id.as_ref().and_then(|id| then.scenes.get_mut(id)).and_then(|s| s.cuts.iter_mut().find(|c| c.id == cut_id)) {
        *slot = cut.clone();
    }
    let now = freeze(&then, cut_id)?;
    if now.print == take.print {
        // What differs does not show.
        problems.clear();
    } else if now.rest != take.rest && now.placements.keys().eq(take.placements.keys()) {
        // Who is new or gone brings or takes along what only they used.
        problems.push("poses, clips, actions, characters or clothes of the scene that the cut uses changed since the take".into());
    } else if problems.is_empty() {
        problems.push("something else of the scene changed since the take".into());
    }
    problems.sort();
    Ok(Loaded { cut, problems })
}

/// The cut with only who is in shot, so that everything else comes from the scene again. Camera, beats and lights stay.
pub fn bare(cut: &CutDef) -> CutDef {
    let mut out = CutDef { post_process: None, ..cut.clone() };
    for anchor in [&mut out.start, &mut out.end] {
        anchor.placements.values_mut().for_each(|o| *o = PlacementOverride { visible: o.visible, ..Default::default() });
        anchor.placements.retain(|_, o| o.visible.is_some());
    }
    out
}

/// One line for each setting that differs. `anchor` is null for what belongs to the whole cut.
fn compare(out: &mut Vec<Value>, about: Value, anchor: Option<&str>, a: &Value, b: &Value) {
    let keys: BTreeSet<_> = [a, b].into_iter().filter_map(Value::as_object).flat_map(|o| o.keys()).collect();
    for key in keys.into_iter().filter(|k| a[k.as_str()] != b[k.as_str()]) {
        let mut row = json!({"anchor": anchor, "setting": key, "a": a[key], "b": b[key]});
        for (k, v) in about.as_object().into_iter().flatten() {
            row[k] = v.clone();
        }
        out.push(row);
    }
}

/// Every setting that differs between two takes. What a take does not have is null.
pub fn differences(a: &Take, b: &Take) -> Vec<Value> {
    let mut out = vec![];
    let whole = |t: &Take| {
        let c = &t.cut;
        json!({"fps": t.fps, "durationFrames": c.duration_frames, "deterministicSeed": c.deterministic_seed, "zoom": c.zoom, "postProcess": c.post_process.as_ref().or(t.post_process.as_ref()), "beats": c.beats, "usedFromTheScene": t.rest})
    };
    compare(&mut out, json!({}), None, &whole(a), &whole(b));
    // A placement that a take does not show has no settings in it, and only that is told.
    let placement = |t: &Take, id: &str, anchor: &CutAnchor| -> Value {
        let Some(p) = t.placements.get(id) else { return json!({"visible": false}) };
        let state = AppState::default();
        // A scene without characters: what a character adds is in `rest`.
        let mut shown = json!(state.overridden(&bare_scene(), p, anchor.placements.get(id)));
        let hidden = shown["visible"] == false;
        if let Some(all) = shown.as_object_mut() {
            all.retain(|k, _| k != "id" && k != "name" && (!hidden || k == "visible"));
        }
        shown
    };
    let light = |t: &Take, id: &str, anchor: &CutAnchor| -> Value {
        let Some(l) = t.lights.get(id) else { return Value::Null };
        let mut l = l.clone();
        let o = anchor.lights.get(id).cloned().unwrap_or_default();
        l.intensity = o.intensity.unwrap_or(l.intensity);
        l.color_hex = o.color_hex.unwrap_or(l.color_hex);
        json!(l)
    };
    let mut both = |about: Value, rows: [(Value, Value); 2]| {
        let [start, end] = rows.map(|(a, b)| {
            let mut out = vec![];
            compare(&mut out, about.clone(), None, &a, &b);
            out
        });
        // Most settings are the same at both anchors, and then one line says so.
        for (name, rows, other) in [("start", &start, &end), ("end", &end, &start)] {
            for row in rows {
                let same = other.contains(row);
                if !same || name == "start" {
                    let mut row = row.clone();
                    row["anchor"] = json!(if same { "both" } else { name });
                    out.push(row);
                }
            }
        }
    };
    let anchors: [fn(&Take) -> CutAnchor; 2] = [|t| t.cut.start.clone(), |t| t.cut.end.clone()];
    let camera = |c: &CutAnchor| json!({"pos": c.camera.pos, "target": c.camera.target, "rollDeg": c.camera.roll_deg, "focalLengthMm": c.camera.focal_length_mm, "sensorHeightMm": c.camera.sensor_height_mm});
    both(json!({"camera": true}), anchors.map(|at| (camera(&at(a)), camera(&at(b)))));
    let ids: BTreeSet<_> = a.placements.keys().chain(b.placements.keys()).collect();
    for id in ids {
        both(json!({"placementId": id}), anchors.map(|at| (placement(a, id, &at(a)), placement(b, id, &at(b)))));
    }
    let ids: BTreeSet<_> = a.lights.keys().chain(b.lights.keys()).collect();
    for id in ids {
        both(json!({"lightId": id}), anchors.map(|at| (light(a, id, &at(a)), light(b, id, &at(b)))));
    }
    let ids: BTreeSet<_> = a.groups.keys().chain(b.groups.keys()).collect();
    for id in ids {
        let of =
            |t: &Take| t.groups.get(id).map_or(Value::Null, |g| json!({"transform": g.transform, "visible": g.visible, "poseVariation": g.pose_variation}));
        compare(&mut out, json!({"groupId": id}), None, &of(a), &of(b));
    }
    out
}

fn bare_scene() -> SceneDoc {
    serde_json::from_value(json!({"schemaVersion": crate::SCHEMA_VERSION, "id": "", "name": ""})).expect("the smallest scene")
}
