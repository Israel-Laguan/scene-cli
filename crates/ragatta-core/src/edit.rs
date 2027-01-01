//! Several changes of one cut at once, and settings of one cut for others. Adapted from Il Teatrino.
//!
//! Both are lists of places in the JSON of a cut with new values. Placements are named by id, or by a name that only one has, and are
//! stored by id. A value that is taken away comes from the scene again.

use crate::diff::ReconcileError;
use crate::model::*;
use serde_json::{Map, Value, json};

const WHOLE: [&str; 8] = ["name", "durationFrames", "deterministicSeed", "zoom", "postProcess", "notes", "labels", "beats"];
const CAMERA: [&str; 5] = ["pos", "target", "rollDeg", "focalLengthMm", "sensorHeightMm"];
const LIGHT: [&str; 2] = ["intensity", "colorHex"];
const PLACEMENT: [&str; 14] = [
    "visible",
    "transform",
    "poseOrAnim",
    "animTimeSec",
    "sockets",
    "lookAt",
    "aimAt",
    "contacts",
    "morphWeights",
    "faceClip",
    "score",
    "poseVariation",
    "materialOverrides",
    "assemblyChoices",
];
/// Fields whose own entries are settings.
const MAPS: [&str; 3] = ["morphWeights", "materialOverrides", "assemblyChoices"];

fn bad<T>(m: impl Into<String>) -> Result<T, ReconcileError> {
    Err(ReconcileError::Invalid(m.into()))
}

fn object<'a>(v: &'a Value, what: &str) -> Result<&'a Map<String, Value>, ReconcileError> {
    v.as_object().ok_or_else(|| ReconcileError::Invalid(format!("{what} must be an object")))
}

fn known(name: &str, all: &[&str], what: &str) -> Result<(), ReconcileError> {
    if all.contains(&name) { Ok(()) } else { bad(format!("{what}: there is no setting `{name}`. Use one of {}", all.join(", "))) }
}

/// The entry in an object, which is made if it is missing.
fn entry<'a>(v: &'a mut Value, key: &str) -> &'a mut Value {
    if !v.is_object() {
        *v = json!({});
    }
    v.as_object_mut().expect("made above").entry(key).or_insert(Value::Null)
}

fn put(v: &mut Value, key: &str, value: Option<Value>) {
    match value {
        Some(value) => *entry(v, key) = value,
        None => _ = v.as_object_mut().map(|o| o.remove(key)),
    }
}

/// Null takes a value away.
fn given(v: &Value) -> Option<Value> {
    Some(v.clone()).filter(|v| !v.is_null())
}

fn read(mut cut: Value) -> Result<CutDef, ReconcileError> {
    for (anchor, group) in [("start", "placements"), ("start", "lights"), ("end", "placements"), ("end", "lights")] {
        // Taking a value away from an entry that was not there leaves nothing.
        if let Some(all) = cut[anchor].get_mut(group).and_then(Value::as_object_mut) {
            all.retain(|_, v| !v.is_null());
        }
        if cut[anchor].get(group).is_some_and(Value::is_null) {
            put(&mut cut[anchor], group, None);
        }
    }
    let mut cut: CutDef = serde_json::from_value(cut).or_else(|e| bad(format!("the cut would not be valid: {e}")))?;
    for anchor in [&mut cut.start, &mut cut.end] {
        for o in anchor.placements.values_mut() {
            // These add to the scene's own, so an empty one says nothing.
            o.material_overrides = o.material_overrides.take().filter(|m| !m.is_empty());
            o.assembly_choices = o.assembly_choices.take().filter(|m| !m.is_empty());
        }
        anchor.placements.retain(|_, o| *o != PlacementOverride::default());
        anchor.lights.retain(|_, o| *o != LightOverride::default());
    }
    Ok(cut)
}

fn change_camera(camera: &mut Value, changes: &Value) -> Result<(), ReconcileError> {
    let changes = object(changes, "camera")?;
    for (name, value) in changes.iter().filter(|(name, _)| *name != "verticalFovDeg") {
        known(name, &CAMERA, "camera")?;
        if value.is_null() {
            return bad(format!("camera: `{name}` belongs to the cut and cannot come from the scene"));
        }
        camera[name] = value.clone();
    }
    if let Some(angle) = changes.get("verticalFovDeg") {
        if changes.contains_key("focalLengthMm") {
            return bad("camera: give focalLengthMm or verticalFovDeg, not both");
        }
        let angle = angle.as_f64().filter(|a| *a > 0.0 && *a < 180.0).map_or_else(|| bad("camera: verticalFovDeg must be above 0 and below 180"), Ok)?;
        // On the sensor that the change gives, if it gives one.
        let sensor = camera["sensorHeightMm"].as_f64().unwrap_or(24.0) as f32;
        camera["focalLengthMm"] = json!(CameraDef::focal_for_fov((angle as f32).to_radians(), sensor));
    }
    Ok(())
}

fn change_placement(scene: &SceneDoc, id: &str, o: &mut Value, changes: &Value) -> Result<(), ReconcileError> {
    for (name, value) in object(changes, &format!("placement `{id}`"))? {
        known(name, &PLACEMENT, &format!("placement `{id}`"))?;
        match value.as_object() {
            Some(parts) if name == "transform" => {
                // The parts that are not given stay where the cut or the scene has them.
                if o[name].is_null() {
                    *entry(o, name) = json!(scene.placements[id].transform);
                }
                for (part, value) in parts {
                    known(part, &["pos", "rot", "scale"], &format!("placement `{id}`: transform"))?;
                    if value.is_null() {
                        return bad(format!("placement `{id}`: transform is taken from the scene as a whole, with \"transform\": null"));
                    }
                    o[name][part] = value.clone();
                }
            }
            Some(parts) if MAPS.contains(&name.as_str()) => {
                // An empty one says that there are none, where the field can say that.
                let mut all = if parts.is_empty() || o[name].is_null() { json!({}) } else { o[name].clone() };
                parts.iter().for_each(|(k, v)| put(&mut all, k, given(v)));
                let gone = all.as_object().is_some_and(Map::is_empty) && !parts.is_empty();
                put(o, name, (!gone).then_some(all));
            }
            _ => put(o, name, given(value)),
        }
    }
    Ok(())
}

/// The cut with these changes. They look like the JSON of a cut, with only what changes: `null` takes a value from the scene again,
/// `both` stands for `start` and `end`, and a camera also takes `verticalFovDeg`.
pub fn change(scene: &SceneDoc, cut: &CutDef, changes: &Value) -> Result<CutDef, ReconcileError> {
    let changes = object(changes, "changes")?;
    let mut out = json!(cut);
    // `both` first, so that an anchor can still differ from it.
    let mut order: Vec<_> = changes.iter().collect();
    order.sort_by_key(|(name, _)| *name != "both");
    for (name, value) in order {
        let anchors: &[&str] = match name.as_str() {
            "both" => &["start", "end"],
            "start" => &["start"],
            "end" => &["end"],
            "id" | "order" => return bad(format!("`{name}` is not changed here: a cut keeps its id, and move_cut changes the order")),
            _ => {
                known(name, &WHOLE, "cut")?;
                if value.is_null() && !["zoom", "postProcess", "notes", "labels", "beats"].contains(&name.as_str()) {
                    return bad(format!("cut: `{name}` cannot be null"));
                }
                put(&mut out, name, given(value));
                continue;
            }
        };
        for (part, value) in object(value, name)? {
            for anchor in anchors {
                let at = &mut out[*anchor];
                match part.as_str() {
                    "camera" => change_camera(&mut at["camera"], value)?,
                    "placements" => {
                        for (key, value) in object(value, "placements")? {
                            if value.is_null() {
                                // Also for a placement that is gone.
                                let id = match scene.placement_named(key) {
                                    Err(ReconcileError::UnknownPlacement(_)) => key.clone(),
                                    found => found?.id.clone(),
                                };
                                put(entry(at, "placements"), &id, None);
                                continue;
                            }
                            let id = scene.placement_named(key)?.id.clone();
                            change_placement(scene, &id, entry(entry(at, "placements"), &id), value)?;
                        }
                    }
                    "lights" => {
                        for (id, value) in object(value, "lights")? {
                            if value.is_null() {
                                put(entry(at, "lights"), id, None);
                                continue;
                            }
                            if !scene.lights.contains_key(id) {
                                return bad(format!("the scene has no light `{id}`"));
                            }
                            for (field, value) in object(value, &format!("light `{id}`"))? {
                                known(field, &LIGHT, &format!("light `{id}`"))?;
                                put(entry(entry(at, "lights"), id), field, given(value));
                            }
                        }
                    }
                    _ => return bad(format!("{name}: there is no `{part}`. Use camera, placements or lights")),
                }
            }
        }
    }
    read(out)
}

/// A setting of a cut that others can get.
#[derive(Debug, Clone, PartialEq)]
enum Place {
    Whole(String),
    Camera(String),
    Placement(PlacementId, String),
    Light(String, String),
}

fn names(v: &Value, what: &str) -> Result<Vec<String>, ReconcileError> {
    let all: Option<Vec<String>> = v.as_array().and_then(|a| a.iter().map(|v| v.as_str().map(str::to_owned)).collect());
    all.filter(|a| !a.is_empty()).ok_or_else(|| {
        ReconcileError::Invalid(format!("{what} must be a list of names, as in {{\"camera\":[\"rollDeg\"],\"placements\":{{\"actor\":[\"poseOrAnim\"]}}}}"))
    })
}

fn places(scene: &SceneDoc, settings: &Value) -> Result<Vec<Place>, ReconcileError> {
    let mut out = vec![];
    for (group, value) in object(settings, "settings")? {
        match group.as_str() {
            "cut" => {
                for name in names(value, "cut")? {
                    if name == "name" {
                        return bad("cut: each cut has a name of its own");
                    }
                    known(&name, &WHOLE, "cut")?;
                    out.push(Place::Whole(name));
                }
            }
            "camera" => {
                for name in names(value, "camera")? {
                    known(&name, &CAMERA, "camera")?;
                    out.push(Place::Camera(name));
                }
            }
            "placements" => {
                for (key, list) in object(value, "placements")? {
                    let id = scene.placement_named(key)?.id.clone();
                    for name in names(list, &format!("placement `{key}`"))? {
                        known(&name, &PLACEMENT, &format!("placement `{key}`"))?;
                        out.push(Place::Placement(id.clone(), name));
                    }
                }
            }
            "lights" => {
                for (id, list) in object(value, "lights")? {
                    if !scene.lights.contains_key(id) {
                        return bad(format!("the scene has no light `{id}`"));
                    }
                    for name in names(list, &format!("light `{id}`"))? {
                        known(&name, &LIGHT, &format!("light `{id}`"))?;
                        out.push(Place::Light(id.clone(), name));
                    }
                }
            }
            _ => return bad(format!("settings: `{group}` is not cut, camera, placements or lights")),
        }
    }
    if out.is_empty() { bad("settings: name at least one setting") } else { Ok(out) }
}

/// One setting that another cut would get.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub cut_id: CutId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement_id: Option<PlacementId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<&'static str>,
    pub setting: String,
    /// What the cut shows now, whether it sets it or the scene does.
    pub old: Value,
    pub new: Value,
    /// The value is taken away, so that the cut follows the scene as the first one does.
    pub from_the_scene: bool,
}

/// Gives settings of one cut to others. The start of the first goes to the start of the others, and the end to the end. Returns the
/// cuts that change, and everything that differs.
pub fn spread(scene: &SceneDoc, from: &CutDef, settings: &Value, to: &[&CutDef]) -> Result<(Vec<CutDef>, Vec<Row>), ReconcileError> {
    let places = places(scene, settings)?;
    let source = json!(from);
    let (mut cuts, mut rows) = (vec![], vec![]);
    for cut in to {
        let mut out = json!(cut);
        let known = rows.len();
        for place in &places {
            let (group, id, name): (&str, &str, &String) = match place {
                Place::Whole(name) => {
                    let new = source.get(name).cloned();
                    if out.get(name) != new.as_ref() {
                        // The one setting of a whole cut that a scene can have as well.
                        let of_scene = name == "postProcess";
                        let base = if of_scene { json!(scene.post_process) } else { Value::Null };
                        let old = out.get(name).unwrap_or(&base).clone();
                        let shown = new.clone().unwrap_or(base);
                        rows.push(Row {
                            cut_id: cut.id.clone(),
                            placement_id: None,
                            light_id: None,
                            anchor: None,
                            setting: name.clone(),
                            old,
                            from_the_scene: of_scene && new.is_none(),
                            new: shown,
                        });
                        put(&mut out, name, new);
                    }
                    continue;
                }
                Place::Camera(name) => ("camera", "", name),
                Place::Placement(id, name) => ("placements", id, name),
                Place::Light(id, name) => ("lights", id, name),
            };
            let scene_value = match group {
                "placements" => json!(scene.placements[id])[name].clone(),
                "lights" => json!(scene.lights[id])[name].clone(),
                _ => Value::Null,
            };
            // Slots that the cut does not name keep those of the scene, so what it shows has both.
            let shown = |own: &Option<Value>| match (own.as_ref().and_then(Value::as_object), scene_value.as_object()) {
                (Some(own), Some(base)) if ["materialOverrides", "assemblyChoices"].contains(&name.as_str()) => {
                    let mut all = base.clone();
                    all.extend(own.clone());
                    Value::Object(all)
                }
                _ => own.clone().unwrap_or_else(|| scene_value.clone()),
            };
            for anchor in ["start", "end"] {
                let find = |v: &Value| if id.is_empty() { v[anchor][group].get(name).cloned() } else { v[anchor][group][id].get(name).cloned() };
                let (old, new) = (find(&out), find(&source));
                if old == new {
                    continue;
                }
                rows.push(Row {
                    cut_id: cut.id.clone(),
                    placement_id: (group == "placements").then(|| id.to_owned()),
                    light_id: (group == "lights").then(|| id.to_owned()),
                    anchor: Some(anchor),
                    setting: name.clone(),
                    old: shown(&old),
                    from_the_scene: new.is_none(),
                    new: shown(&new),
                });
                let slot = entry(&mut out[anchor], group);
                put(if id.is_empty() { slot } else { entry(slot, id) }, name, new);
            }
        }
        if rows.len() > known {
            cuts.push(read(out)?);
        }
    }
    Ok((cuts, rows))
}

/// A placement's copy in every cut, as far as cuts say something about it: overrides and paths move along by `offset` metres in the
/// world. Returns the cuts that change, and the beats that still play only on the first one.
pub fn copy_in_cuts(scene: &SceneDoc, id: &str, copy: &str, offset: Vec3Arr) -> (Vec<CutDef>, Vec<Value>) {
    use crate::beat::{CutBeat, KnownBeat};
    let Some(source) = scene.placements.get(id) else { return (vec![], vec![]) };
    let (mut cuts, mut left) = (vec![], vec![]);
    for cut in &scene.cuts {
        let mut new = cut.clone();
        for anchor in [&mut new.start, &mut new.end] {
            // An override that a deleted placement of this id left behind would show in the copy.
            anchor.placements.remove(copy);
            let Some(mut o) = anchor.placements.get(id).cloned() else { continue };
            if let Some(t) = &mut o.transform {
                t.pos = scene.moved(source, t.pos, offset);
            }
            // A prop has one holder, as in `placement_copy`.
            o.sockets = None;
            if let Some(Some(score)) = &mut o.score {
                score.prop = None;
            }
            if o != PlacementOverride::default() {
                anchor.placements.insert(copy.into(), o);
            }
        }
        let mut taken: std::collections::BTreeSet<String> = cut.beats.iter().filter_map(|b| b.id().map(str::to_owned)).collect();
        let paths = cut.beats.iter().filter_map(|b| match b {
            CutBeat::Known(KnownBeat::PlacementPath { id: beat, start_frame, end_frame, placement_id, waypoints, speed_m_s, extra }) if placement_id == id => {
                let free = (1..).map(|n| if n == 1 { format!("{beat}_{copy}") } else { format!("{beat}_{copy}_{n}") });
                let beat = free.into_iter().find(|f| !taken.contains(f)).expect("unbounded");
                taken.insert(beat.clone());
                Some(CutBeat::Known(KnownBeat::PlacementPath {
                    id: beat,
                    start_frame: *start_frame,
                    end_frame: *end_frame,
                    placement_id: copy.into(),
                    waypoints: waypoints.iter().map(|p| scene.moved(source, *p, offset)).collect(),
                    speed_m_s: *speed_m_s,
                    extra: extra.clone(),
                }))
            }
            _ => None,
        });
        new.beats.extend(paths);
        for beat in &cut.beats {
            // Their places are the same for everyone, so the copy would stand in the first one.
            let shared = match beat {
                CutBeat::Known(KnownBeat::ObjectClip { placement_id, .. } | KnownBeat::Pose { placement_id, .. }) => placement_id == id,
                CutBeat::Known(KnownBeat::ActionRef { action_id, .. }) => scene
                    .actions
                    .get(action_id)
                    .into_iter()
                    .flatten()
                    .any(|p| matches!(p, CutBeat::Known(KnownBeat::PlacementPath { placement_id, .. }) if placement_id == id)),
                _ => false,
            };
            if shared {
                left.push(json!({"cutId": cut.id, "beatId": beat.id()}));
            }
        }
        if new != *cut {
            cuts.push(new);
        }
    }
    (cuts, left)
}
