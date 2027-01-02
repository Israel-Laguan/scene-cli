//! Scene files are three.js JSON, the format that `Object3D.toJSON` writes and `ObjectLoader` and the three.js editor read.
//!
//! What three.js has a field for is there: names, places, turns, sizes, visibility, groups, lights and the tracks of shared clips.
//! The rest is in `userData.sceneCli`, the only place that three.js keeps for others. Files in the form from before still load.
//! What a file has and a scene cannot hold, such as a mesh, is an error: the next save would lose it.

use crate::canonical::CanonicalClip;
use crate::group::rot_near;
use crate::model::{SceneDoc, Transform3D, Vec3Arr};
use glam::{DMat3, DMat4, DQuat, DVec3, EulerRot};
use serde::de::Error as _;
use serde_json::{Error, Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};

/// Our place in a `userData`.
const OURS: &str = "sceneCli";
/// JavaScript has no exact whole numbers above this.
const MAX_SAFE: u64 = 1 << 53;

/// The bytes of a scene file.
pub fn to_bytes(scene: &SceneDoc) -> Result<Vec<u8>, Error> {
    let mut bytes = serde_json::to_vec_pretty(&write(scene)?)?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Reads a scene file, also one in the form from before.
pub fn parse(bytes: &[u8]) -> Result<SceneDoc, Error> {
    let value: Value = serde_json::from_slice(bytes)?;
    // Reading the old form again tells the line of a mistake.
    if value.get("schemaVersion").is_some() { serde_json::from_slice(bytes) } else { from_value(value) }
}

pub fn from_value(value: Value) -> Result<SceneDoc, Error> {
    match library(&value) {
        Some(library) => read(library, &value),
        None => serde_json::from_value(value),
    }
}

/// Whether this is a scene of ours in either form, and not a library or the scene of another program.
pub fn is_scene(value: &Value) -> bool {
    fn ours(node: &Value) -> bool {
        node["userData"][OURS].get("schemaVersion").is_some() || children(node).iter().any(ours)
    }
    match library(value) {
        Some(library) => ours(&library["object"]),
        None => value.get("schemaVersion").is_some() && value.get("id").is_some(),
    }
}

/// The part with `object` and `animations`. A project of the three.js editor has it under `scene`.
fn library(value: &Value) -> Option<&Value> {
    [value, &value["scene"]].into_iter().find(|v| v["object"].is_object())
}

fn children(node: &Value) -> &[Value] {
    node["children"].as_array().map_or(&[], Vec::as_slice)
}

fn wrong(message: String) -> Error {
    Error::custom(message)
}

/// Through text, so that an `f32` has the digits that a person would write.
fn value_of(v: &impl serde::Serialize) -> Result<Value, Error> {
    serde_json::from_str(&serde_json::to_string(v)?)
}

/// JavaScript would round a large seed. It is text in the file.
fn seeds(value: &mut Value, change: &impl Fn(&Value) -> Option<Value>) {
    match value {
        Value::Array(all) => all.iter_mut().for_each(|v| seeds(v, change)),
        Value::Object(all) => {
            for (key, v) in all {
                match change(v).filter(|_| key == "seed" || key == "deterministicSeed") {
                    Some(new) => *v = new,
                    None => seeds(v, change),
                }
            }
        }
        _ => {}
    }
}

/// The number that three.js has for a colour in any of our forms.
fn number(color: &str) -> Option<u64> {
    let [r, g, b, _] = crate::lighting::rgba(color)?;
    Some([r, g, b].iter().fold(0, |all, v| all << 8 | u64::from(*v)))
}

// ---- writing

struct Writer<'a> {
    scene: &'a str,
}

impl Writer<'_> {
    /// The same scene gives the same bytes, so the ids come from ours.
    fn uuid(&self, kind: &str, id: &str) -> String {
        let hash = Sha256::digest(json!([self.scene, kind, id]).to_string());
        let hex: String = hash[..16].iter().map(|b| format!("{b:02x}")).collect();
        format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
    }

    /// A node with the name, place and visibility of a placement or group, and the rest in its `userData`.
    fn node(&self, kind: &str, three: &str, key: &str, mut rest: Map<String, Value>) -> Value {
        named(&mut rest, key);
        let mut node = json!({ "uuid": self.uuid(kind, key), "type": three });
        for field in ["name", "visible"] {
            node[field] = rest.remove(field).unwrap_or_default();
        }
        let mut place = rest.remove("transform").unwrap_or_default();
        // three.js saves a matrix, which has many angles and sizes for the same place. These are the ones to choose.
        let plain = |v: &Value, ok: fn(f64) -> bool| v.as_array().is_some_and(|v| v.iter().all(|v| v.as_f64().is_some_and(ok)));
        if !plain(&place["rot"], |v| v == 0.0) || !plain(&place["scale"], |v| v > 0.0) {
            rest.insert("exact".into(), json!({ "rot": place["rot"], "scale": place["scale"] }));
        }
        for (three, ours) in [("position", "pos"), ("rotation", "rot"), ("scale", "scale")] {
            node[three] = place[ours].take();
        }
        node["userData"] = json!({ OURS: { kind: rest } });
        node
    }

    fn light(&self, key: &str, mut rest: Map<String, Value>) -> Vec<Value> {
        named(&mut rest, key);
        let point = rest["kind"] == "point";
        let mut node = json!({ "uuid": self.uuid("light", key), "type": if point { "PointLight" } else { "DirectionalLight" }, "name": key });
        for (three, ours) in [("intensity", "intensity"), ("position", "pos"), ("castShadow", "castShadow")] {
            node[three] = rest.remove(ours).unwrap_or_default();
        }
        if let Some(color) = rest["colorHex"].as_str().and_then(number) {
            node["color"] = color.into();
            if rest["colorHex"] == format!("#{color:06x}") {
                rest.remove("colorHex");
            }
        }
        if ["point", "directional"].iter().any(|k| rest["kind"] == *k) {
            rest.remove("kind");
        }
        let mut nodes = vec![];
        if !point {
            let uuid = self.uuid("target", key);
            node["target"] = uuid.as_str().into();
            nodes.push(json!({ "uuid": uuid, "type": "Object3D", "name": format!("{key} target"), "position": rest.remove("target") }));
        }
        node["userData"] = json!({ OURS: { "light": rest } });
        nodes.insert(0, node);
        nodes
    }

    fn clip(&self, key: &str, clip: &CanonicalClip) -> Result<Value, Error> {
        let Value::Object(mut rest) = value_of(clip)? else { unreachable!("a struct") };
        named(&mut rest, key);
        let mut tracks = vec![];
        // three.js refuses a track without keys. Such a clip is broken, and stays as it is.
        if clip.validate().is_ok() && !clip.sample_times_sec.is_empty() {
            let times = rest.remove("sampleTimesSec").unwrap_or_default();
            let mut track = |name: String, kind: &str, values: &Value| {
                let values: Vec<_> =
                    values.as_array().into_iter().flatten().flat_map(|v| v.as_array().map_or(std::slice::from_ref(v), Vec::as_slice)).collect();
                tracks.push(json!({ "name": name, "type": kind, "times": times, "values": values }));
            };
            for (bone, values) in rest.remove("boneTracks").iter().filter_map(Value::as_object).flatten() {
                track(format!("{bone}{TURN}"), "quaternion", values);
            }
            if !clip.root_translation_hip_units.is_empty() {
                track(ROOT.into(), "vector", &rest["rootTranslationHipUnits"]);
            }
            rest.remove("rootTranslationHipUnits");
            for (shape, values) in rest.remove("faceTracks").iter().filter_map(Value::as_object).flatten() {
                track(format!("{FACE}{shape}]"), "number", values);
            }
            if tracks.is_empty() {
                rest.insert("sampleTimesSec".into(), times);
                rest.insert("boneTracks".into(), json!({}));
            }
        }
        let (name, duration) = (rest.remove("label"), rest.remove("durationSec"));
        // For clips alone, three.js keeps `userData` as text.
        let data = json!({ OURS: rest }).to_string();
        Ok(json!({ "uuid": self.uuid("clip", key), "name": name, "duration": duration, "blendMode": 2500, "tracks": tracks, "userData": data }))
    }
}

const TURN: &str = ".quaternion";
const ROOT: &str = "root.position";
const FACE: &str = "face.morphTargetInfluences[";

/// The key counts. A scene from elsewhere can have another `id` inside.
fn named(rest: &mut Map<String, Value>, key: &str) {
    if rest["id"] != key {
        rest.insert("key".into(), key.into());
    }
}

fn write(scene: &SceneDoc) -> Result<Value, Error> {
    let Value::Object(mut rest) = value_of(scene)? else { unreachable!("a struct") };
    let mut take = |key: &str| match rest.remove(key) {
        Some(Value::Object(all)) => all.into_iter().filter_map(|(k, v)| if let Value::Object(v) = v { Some((k, v)) } else { None }).collect(),
        _ => vec![],
    };
    let w = Writer { scene: &scene.id };
    let (groups, placements, lights) = (take("groups"), take("placements"), take("lights"));
    take("canonicalClips");
    let mut members = BTreeMap::<String, Vec<Value>>::new();
    let mut nodes = vec![];
    for (key, mut p) in placements {
        let group = p.get("group").and_then(Value::as_str).filter(|g| scene.groups.contains_key(*g)).map(str::to_owned);
        // Where it was, in case someone moves it to another group in the editor.
        p.insert("group".into(), group.clone().or_else(|| scene.placements.get(&key)?.group.clone()).into());
        let node = w.node("placement", "Object3D", &key, p);
        group.map_or(&mut nodes, |g| members.entry(g).or_default()).push(node);
    }
    for (key, g) in groups {
        let mut node = w.node("group", "Group", &key, g);
        node["children"] = members.remove(&key).unwrap_or_default().into();
        nodes.push(node);
    }
    nodes.extend(lights.into_iter().flat_map(|(key, l)| w.light(&key, l)));
    let clips = scene.canonical_clips.iter().map(|(key, c)| w.clip(key, c)).collect::<Result<Vec<_>, _>>()?;
    if !clips.is_empty() {
        // The editor loses the clips of the scene object itself when it opens a project.
        let uuids: Vec<_> = clips.iter().map(|c| &c["uuid"]).collect();
        nodes.push(json!({ "uuid": w.uuid("clips", ""), "type": "Object3D", "name": "Clips", "animations": uuids }));
    }
    let name = rest.remove("name");
    let object = json!({ "uuid": w.uuid("scene", ""), "type": "Scene", "name": name, "userData": { OURS: rest }, "children": nodes });
    let mut out = json!({ "metadata": { "version": 4.7, "type": "Object", "generator": "scene-cli" }, "object": object, "animations": clips });
    seeds(&mut out, &|v| v.as_u64().filter(|n| *n > MAX_SAFE).map(|n| n.to_string().into()));
    Ok(out)
}

// ---- reading

fn numbers<const N: usize>(v: &Value) -> Option<[f64; N]> {
    let all: Vec<f64> = v.as_array()?.iter().map(Value::as_f64).collect::<Option<_>>()?;
    all.try_into().ok()
}

/// How a person finds the object in the editor.
fn title(node: &Value) -> String {
    format!("`{}` ({})", node["name"].as_str().unwrap_or_default(), node["type"].as_str().unwrap_or("no type"))
}

/// The angles of an object without a matrix. three.js can put their order after them.
fn angles(node: &Value) -> Option<Option<[f64; 3]>> {
    match node["rotation"].as_array().map(Vec::as_slice) {
        None => Some(node["rotation"].is_null().then_some([0.0; 3])),
        Some([x, y, z]) => Some(Some([x.as_f64()?, y.as_f64()?, z.as_f64()?])),
        Some([x, y, z, order]) if order == "XYZ" => Some(Some([x.as_f64()?, y.as_f64()?, z.as_f64()?])),
        _ => None,
    }
}

fn turn(rot: [f64; 3]) -> DQuat {
    DQuat::from_euler(EulerRot::XYZ, rot[0], rot[1], rot[2])
}

fn local(node: &Value) -> Result<DMat4, Error> {
    let bad = || wrong(format!("the object {} has no usable place", title(node)));
    let part = |key: &str, default| if node[key].is_null() { Some(default) } else { numbers(&node[key]) };
    if !node["matrix"].is_null() {
        return numbers(&node["matrix"]).map(|m| DMat4::from_cols_array(&m)).ok_or_else(bad);
    }
    let turn = match &node["quaternion"] {
        Value::Null => turn(angles(node).flatten().ok_or_else(bad)?),
        q => DQuat::from_array(numbers(q).ok_or_else(bad)?).normalize(),
    };
    let (pos, scale) = (part("position", [0.0; 3]).ok_or_else(bad)?, part("scale", [1.0; 3]).ok_or_else(bad)?);
    Ok(DMat4::from_scale_rotation_translation(scale.into(), turn, pos.into()))
}

/// The place that a matrix shows, with the angles and signs of `exact` wherever they still fit. `None` if it is skewed or flat.
fn transform(m: DMat4, exact: &Value) -> Option<Transform3D> {
    let small = |v: [f64; 3]| v.map(|v| v as f32);
    let rot = numbers(&exact["rot"]).unwrap_or([0.0; 3]);
    let scale = numbers(&exact["scale"]).unwrap_or([1.0; 3]);
    let (shown, pos) = (DMat3::from_mat4(m), small(m.w_axis.truncate().to_array()));
    let size = shown.to_cols_array().iter().fold(1e-6, |a: f64, v| a.max(v.abs()));
    if shown.abs_diff_eq(DMat3::from_quat(turn(rot)) * DMat3::from_diagonal(scale.into()), size * 1e-6) {
        return Some(Transform3D { pos, rot: small(rot), scale: small(scale) });
    }
    let mut signs = DVec3::from_array(scale.map(|v| if v < 0.0 { -1.0 } else { 1.0 }));
    if shown.determinant() * signs.element_product() < 0.0 {
        signs.x = -signs.x;
    }
    let sizes = DVec3::new(shown.x_axis.length(), shown.y_axis.length(), shown.z_axis.length()) * signs;
    let axis = |v: DVec3, by: f64| if by == 0.0 { v } else { v / by };
    let turned = DMat3::from_cols(axis(shown.x_axis, sizes.x), axis(shown.y_axis, sizes.y), axis(shown.z_axis, sizes.z));
    if !(turned * turned.transpose()).abs_diff_eq(DMat3::IDENTITY, 1e-4) {
        return None;
    }
    let (x, y, z) = DQuat::from_mat3(&turned).normalize().to_euler(EulerRot::XYZ);
    Some(Transform3D { pos, rot: rot_near(small([x, y, z]), small(rot)), scale: small(sizes.to_array()) })
}

/// What the objects around one do to it.
#[derive(Clone)]
struct Around {
    world: DMat4,
    /// The same, up to the group.
    here: DMat4,
    visible: bool,
    /// Visible in the world, with all groups.
    shown: bool,
    group: Option<String>,
}

#[derive(Default)]
struct Reader {
    scene: Option<Map<String, Value>>,
    parts: BTreeMap<&'static str, Map<String, Value>>,
    /// Where each object is in the world, by its UUID. Lights point at objects.
    places: HashMap<String, Vec3Arr>,
    /// The object that keeps a key, if the editor made copies of it.
    owners: HashMap<(&'static str, String), *const Value>,
    /// The group that each placement had when we wrote the file.
    before: Vec<(String, Option<String>)>,
}

fn read(library: &Value, file: &Value) -> Result<SceneDoc, Error> {
    if file["scripts"].as_object().is_some_and(|s| !s.is_empty()) {
        return Err(wrong("the project has scripts, which a scene cannot keep".into()));
    }
    let mut r = Reader::default();
    let around = Around { world: DMat4::IDENTITY, here: DMat4::IDENTITY, visible: true, shown: true, group: None };
    r.place(&library["object"], DMat4::IDENTITY)?;
    let id = scene_id(&library["object"]).unwrap_or_default();
    r.own(&library["object"], &Writer { scene: id });
    r.visit(&library["object"], &around)?;
    for clip in library["animations"].as_array().into_iter().flatten() {
        r.clip(clip)?;
    }
    let mut scene = r.scene.ok_or_else(|| wrong(format!("no object has `userData.{OURS}` with a `schemaVersion`, so this is not a scene of scene-cli")))?;
    scene.extend(r.parts.into_iter().map(|(k, v)| (k.to_owned(), v.into())));
    let mut scene = Value::Object(scene);
    seeds(&mut scene, &|v| v.as_str()?.parse::<u64>().ok().map(Value::from));
    let mut scene: SceneDoc = serde_json::from_value(scene)?;
    for (key, old) in r.before {
        if scene.placements[&key].group != old {
            crate::group::rebase_anchors(&mut scene, &key, old.as_ref()).map_err(|e| wrong(e.to_string()))?;
        }
    }
    Ok(scene)
}

fn scene_id(node: &Value) -> Option<&str> {
    node["userData"][OURS]["schemaVersion"].as_u64().and(node["userData"][OURS]["id"].as_str()).or_else(|| children(node).iter().find_map(scene_id))
}

/// The key in our data.
fn key_of(data: &Value) -> Option<&str> {
    data.get("key").or_else(|| data.get("id"))?.as_str()
}

impl Reader {
    /// Copies get another UUID, so the object with the one that we wrote is the first one. Without it, the first in the file is.
    fn own(&mut self, node: &Value, w: &Writer) {
        for (kind, all) in [("placement", "placements"), ("group", "groups"), ("light", "lights")] {
            let Some(key) = key_of(&node["userData"][OURS][kind]) else { continue };
            let owner = self.owners.entry((all, key.to_owned())).or_insert(node);
            if node["uuid"] == w.uuid(kind, key) {
                *owner = node;
            }
        }
        children(node).iter().for_each(|c| self.own(c, w));
    }

    fn place(&mut self, node: &Value, world: DMat4) -> Result<(), Error> {
        let world = world * local(node)?;
        if let Some(uuid) = node["uuid"].as_str() {
            self.places.insert(uuid.to_owned(), world.w_axis.truncate().as_vec3().to_array());
        }
        children(node).iter().try_for_each(|c| self.place(c, world))
    }

    /// Takes the key of a part. A copy made in the editor still has that of the first one, and gets the next free one.
    fn key(&self, kind: &'static str, node: &Value, data: &mut Map<String, Value>) -> Result<String, Error> {
        let (key, id) = (data.remove("key"), data.get("id").cloned());
        let Some(key) = key.or(id).and_then(|v| v.as_str().map(str::to_owned)) else {
            return Err(wrong(format!("an object in `{kind}` has no `id` in its `userData.{OURS}`")));
        };
        let owner = |k: &str| self.owners.get(&(kind, k.to_owned())).copied();
        let taken = |k: &str| owner(k).is_some() || self.parts.get(kind).is_some_and(|all| all.contains_key(k));
        if owner(&key).is_some_and(|o| std::ptr::eq(o, node)) || !taken(&key) {
            return Ok(key);
        }
        let free = (2..).map(|n| format!("{key}_{n}")).find(|k| !taken(k)).expect("unbounded");
        data.insert("id".into(), free.as_str().into());
        Ok(free)
    }

    fn add(&mut self, kind: &'static str, key: String, data: Map<String, Value>) {
        self.parts.entry(kind).or_default().insert(key, data.into());
    }

    fn visit(&mut self, node: &Value, around: &Around) -> Result<(), Error> {
        if let Some(field) = ["background", "environment", "fog", "pivot"].into_iter().find(|f| !node[*f].is_null()) {
            return Err(wrong(format!("the object {} has `{field}`, which a scene cannot keep", title(node))));
        }
        let own = local(node)?;
        let visible = node["visible"].as_bool().unwrap_or(true);
        let data = &node["userData"][OURS];
        let of = |kind: &str| data[kind].as_object().cloned();
        let mut inside = Around {
            world: around.world * own,
            here: around.here * own,
            visible: around.visible && visible,
            shown: around.shown && visible,
            group: around.group.clone(),
        };
        let light = match node["type"].as_str().unwrap_or_default() {
            "PointLight" => Some("point"),
            "DirectionalLight" => Some("directional"),
            "Scene" | "Group" | "Object3D" => None,
            _ => return Err(wrong(format!("the object {} is not of scene-cli, and a scene cannot keep it", title(node)))),
        };
        if !data.is_null() && light.is_some() != data.get("light").is_some() {
            return Err(wrong(format!("the object {} has the `userData.{OURS}` of another type", title(node))));
        }
        // A placement or group has its name, place and visibility on the object.
        let common = |mut d: Map<String, Value>, outer: DMat4, visible: bool| -> Result<_, Error> {
            let exact = d.remove("exact").unwrap_or_default();
            let as_written = node["matrix"].is_null() && node["quaternion"].is_null() && outer == DMat4::IDENTITY;
            let place =
                match angles(node).flatten().filter(|_| as_written) {
                    Some(rot) => {
                        let or = |key: &str, default: [f64; 3]| if node[key].is_null() { json!(default) } else { node[key].clone() };
                        json!({ "pos": or("position", [0.0; 3]), "rot": rot, "scale": or("scale", [1.0; 3]) })
                    }
                    None => serde_json::to_value(transform(outer * own, &exact).ok_or_else(|| {
                        wrong(format!("the object {} is skewed or flat. A parent with uneven sizes does that to a turned object", title(node)))
                    })?)?,
                };
            d.insert("transform".into(), place);
            d.insert("name".into(), node["name"].as_str().unwrap_or_default().into());
            d.insert("visible".into(), visible.into());
            Ok(d)
        };
        if data.get("schemaVersion").is_some() {
            let mut scene = data.as_object().cloned().unwrap_or_default();
            scene.insert("name".into(), node["name"].as_str().unwrap_or_default().into());
            if self.scene.replace(scene).is_some() {
                return Err(wrong("the file has more than one scene of scene-cli".into()));
            }
        } else if let Some(d) = of("group") {
            // Groups do not nest. One inside of another gets its place in the world.
            let mut d = common(d, around.world, inside.shown)?;
            let key = self.key("groups", node, &mut d)?;
            self.add("groups", key.clone(), d);
            inside = Around { here: DMat4::IDENTITY, visible: true, group: Some(key), ..inside };
        } else if let Some(d) = of("placement") {
            let mut d = common(d, around.here, inside.visible)?;
            let old = d.insert("group".into(), around.group.clone().into());
            let key = self.key("placements", node, &mut d)?;
            // Without the field, a person wrote this, and means the group that it is in.
            if let Some(old) = old {
                self.before.push((key.clone(), old.as_str().map(str::to_owned)));
            }
            self.add("placements", key, d);
        } else if let Some(kind) = light {
            if !inside.shown {
                return Err(wrong(format!("the light {} is hidden. Set its intensity to 0 instead", title(node))));
            }
            self.light(node, kind, of("light"), inside.world)?;
        }
        children(node).iter().try_for_each(|c| self.visit(c, &inside))
    }

    fn light(&mut self, node: &Value, kind: &'static str, ours: Option<Map<String, Value>>, world: DMat4) -> Result<(), Error> {
        // A light that someone added in the editor is called by its name.
        let name = || node["name"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or(kind);
        let mut d = ours.unwrap_or_else(|| Map::from_iter([("id".to_owned(), name().into())]));
        let key = self.key("lights", node, &mut d)?;
        let color = node["color"].as_u64().unwrap_or(0xffffff);
        let same = |c: &str| number(c) == Some(color);
        if !d.get("colorHex").and_then(Value::as_str).is_some_and(same) {
            d.insert("colorHex".into(), format!("#{color:06x}").into());
        }
        d.entry("kind").or_insert(kind.into());
        d.insert("pos".into(), json!(world.w_axis.truncate().as_vec3().to_array()));
        d.insert("intensity".into(), if node["intensity"].is_null() { 1.into() } else { node["intensity"].clone() });
        d.insert("castShadow".into(), node["castShadow"].as_bool().unwrap_or(false).into());
        if kind == "directional" {
            // Without an object to point at, three.js lets a light shine at the origin.
            let target = node["target"].as_str().and_then(|uuid| self.places.get(uuid));
            d.insert("target".into(), json!(target.copied().unwrap_or_default()));
        }
        self.add("lights", key, d);
        Ok(())
    }

    fn clip(&mut self, clip: &Value) -> Result<(), Error> {
        let bad = |why: &str| wrong(format!("the animation `{}` {why}", clip["name"].as_str().unwrap_or_default()));
        let data = clip["userData"].as_str().and_then(|text| serde_json::from_str::<Value>(text).ok()).unwrap_or_default();
        let mut d = data[OURS].as_object().cloned().ok_or_else(|| bad("is not of scene-cli, and a scene cannot keep it"))?;
        d.insert("label".into(), clip["name"].as_str().unwrap_or_default().into());
        d.insert("durationSec".into(), clip["duration"].clone());
        let tracks = clip["tracks"].as_array().map_or(&[][..], Vec::as_slice);
        if let Some(first) = tracks.first() {
            let (mut bones, mut faces) = (Map::new(), Map::new());
            for track in tracks {
                if track["times"] != first["times"] || !track["interpolation"].is_null() {
                    return Err(bad("needs the same key times in all tracks, with straight lines between them"));
                }
                let values = track["values"].as_array().ok_or_else(|| bad("has a track without values"))?;
                let rows = |n: usize| Value::from(values.chunks(n).map(Value::from).collect::<Vec<_>>());
                let name = track["name"].as_str().unwrap_or_default();
                if name == ROOT {
                    d.insert("rootTranslationHipUnits".into(), rows(3));
                } else if let Some(bone) = name.strip_suffix(TURN) {
                    bones.insert(bone.into(), rows(4));
                } else if let Some(shape) = name.strip_prefix(FACE).and_then(|n| n.strip_suffix(']')) {
                    faces.insert(shape.into(), values.as_slice().into());
                } else {
                    return Err(bad(&format!("moves `{name}`, which a scene cannot keep")));
                }
            }
            d.insert("sampleTimesSec".into(), first["times"].clone());
            d.insert("boneTracks".into(), bones.into());
            d.insert("faceTracks".into(), faces.into());
        }
        let key = self.key("canonicalClips", clip, &mut d)?;
        self.add("canonicalClips", key, d);
        Ok(())
    }
}
