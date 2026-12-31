//! Acting on a model without a renderer: fingers, arms, feet, face, head and eyes on top of whatever pose its joints have. The browser
//! calls it for every frame, and it uses the same rules as the pictures of scene-cli (#30). Places are in the frame of the model.
use crate::Result;
use crate::document::{Model, index, list};
use crate::modules::{Source, inspect, wide};
use crate::scene::{Tree, local};
use glam::{Mat4, Quat, Vec3};
use il_teatrino_model::modules::Options;
use il_teatrino_model::rig::RigProfile;
use il_teatrino_model::tag::actor_tag;
use ragatta_core::grasp::{Joint, Vertex};
use ragatta_core::hold::Pose;
use ragatta_core::modules::Manifest;
use ragatta_core::performance::arm::Arm;
use ragatta_core::performance::face::{Face, Part};
use ragatta_core::performance::look::{self, Ball, EyeShapes, Target};
use ragatta_core::performance::{Hands, Names, Now, Score, frame_at, phase};
use ragatta_core::shape::{Part as Solids, Shape, Solid};
use ragatta_core::{CanonicalBone, Gesture, Grasp, HandProfile, solve_two_bone_ik};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// Translation, rotation (XYZW) and scale of a node.
pub const LOCAL: usize = 10;

#[derive(Clone, Copy, Debug)]
struct Local {
    at: Vec3,
    turn: Quat,
    size: Vec3,
}

impl Local {
    fn read(v: &[f32]) -> Self {
        Self { at: Vec3::from_slice(v), turn: Quat::from_slice(&v[3..]), size: Vec3::from_slice(&v[7..]) }
    }
    fn write(&self, v: &mut [f32]) {
        self.at.write_to_slice(v);
        self.turn.write_to_slice(&mut v[3..]);
        self.size.write_to_slice(&mut v[7..]);
    }
    fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.size, self.turn, self.at)
    }
}

/// The skin of one face, by primitive: vertices at rest, and how far each shape moves each of them.
struct Skin {
    rest: Vec<Vec3>,
    moves: Vec<Vec<Vec3>>,
    /// For each eye, the ball that hangs on its joint.
    balls: [Option<Ball>; 2],
}

struct Holder {
    node: usize,
    shapes: Vec<String>,
    skins: Vec<Skin>,
    faces: [Face; 2],
}

/// A hand or a foot that has to be somewhere.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Contact {
    /// `hand.L`, `hand.R`, `foot.L` or `foot.R`
    pub limb: String,
    /// Where the palm or the ankle goes.
    pub at: [f32; 3],
    /// How the hand is turned there, XYZW. If omitted, the wrist stays as bent as in the pose. A foot keeps its own turn.
    #[serde(default)]
    pub turn: Option<[f32; 4]>,
    /// How much of the way counts, from 0 to 1.
    pub weight: f32,
    /// The radius of a ball in the hand, in metres. `at` is then its middle, and the fingers close until they touch it.
    #[serde(default)]
    pub ball: Option<f32>,
}

/// A score at a moment of its own clock.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Play {
    pub score: String,
    pub seconds: f32,
    pub weight: f32,
    /// Where its blinks start, as the `seed` of a score in a scene.
    #[serde(default)]
    pub seed: u32,
    /// Where the targets of its gaze are, by name. The camera is `camera`. A target that is not here is not looked at.
    #[serde(default)]
    pub seen: BTreeMap<String, [f32; 3]>,
}

impl Play {
    fn now(&self) -> Now {
        Now { frame: frame_at(self.seconds), phase: phase(self.seed) }
    }
}

/// Everything that acts at one moment.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Moment {
    pub layers: Vec<Play>,
    pub contacts: Vec<Contact>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reached {
    pub limb: String,
    /// How far it is from where it should be, in metres, with its full weight.
    pub missed_m: f32,
    pub out_of_reach: bool,
    /// `fingers` closed, or only the `wrist` is there, or `nothing` could be done.
    pub used: &'static str,
    pub problems: Vec<String>,
}

/// How often an arm looks for the turn of its hand. After this many, it changes by less than 0.01 degrees.
const STEPS: usize = 12;

const NO_FINGERS: [Option<[String; 3]>; 5] = [None, None, None, None, None];

pub struct Stage {
    tree: Tree,
    rest: Vec<Local>,
    controls: BTreeMap<CanonicalBone, usize>,
    /// The joints of each hand, from the thumb to the little finger.
    digits: [[Option<[usize; 3]>; 5]; 2],
    finger_names: [[Option<[String; 3]>; 5]; 2],
    eyes: [Option<usize>; 2],
    names: RigProfile,
    holders: Vec<Holder>,
    eye_shapes: [EyeShapes; 2],
    hands: Hands,
    skins: [Option<ragatta_core::Skin>; 2],
    fitted: [BTreeSet<Gesture>; 2],
    /// Balls that a hand has held, by their radius in tenths of a millimetre. One takes up to 0.1 s.
    held: RefCell<BTreeMap<(usize, u32), Grasp>>,
    by_name: BTreeMap<String, usize>,
    manifest: Manifest,
}

fn control(limb: &str, k: usize) -> Option<CanonicalBone> {
    let chain = match limb {
        "hand.L" => ["upper_arm.L", "forearm.L", "hand.L"],
        "hand.R" => ["upper_arm.R", "forearm.R", "hand.R"],
        "foot.L" => ["thigh.L", "shin.L", "foot.L"],
        "foot.R" => ["thigh.R", "shin.R", "foot.R"],
        _ => return None,
    };
    CanonicalBone::from_str_any(chain[k])
}

/// The bind matrix of every joint of a skin, all of which have to be nodes of the file.
fn binds(model: &Model, skin: &Value) -> Result<Vec<Mat4>> {
    let joints = list(skin, "joints");
    if joints.iter().any(|j| index(j).is_none_or(|j| j >= list(&model.doc, "nodes").len())) {
        return Err("a skin has a joint that is not there".into());
    }
    // Without matrices, the skin was bound where its joints are at the origin.
    if skin["inverseBindMatrices"].is_null() {
        return Ok(vec![Mat4::IDENTITY; joints.len()]);
    }
    let all = wide(model, &skin["inverseBindMatrices"], 16).filter(|b| b.len() >= joints.len()).ok_or("a skin has damaged bind matrices")?;
    Ok((0..joints.len()).map(|k| Mat4::from_cols_array(&std::array::from_fn(|c| all.get(k, c) as f32))).collect())
}

impl Stage {
    /// Reads a model that has the 17 controls, as after `canonicalize` or an import with a plan.
    pub fn new(source: &Source) -> Result<Self> {
        let model = &source.model;
        let doc = &model.doc;
        let tree = Tree::new(doc)?;
        let raw = |v: &Value| v["extras"].get("il_teatrino").map(|_| v["extras"].to_string());
        // Another scene can have another actor.
        let on_nodes: Vec<_> = tree.order.iter().filter_map(|i| raw(&doc["nodes"][*i])).collect();
        let tag = actor_tag(raw(&doc["scenes"][0]).as_deref(), on_nodes.iter().map(String::as_str)).map(|(_, _, tag)| tag);
        // Names alone do not say which joints are fingers and eyes.
        let tag = tag.ok_or("the model has no tag of an actor. Turn it into one first")?;
        let mut names = RigProfile::from_tag(&tag).unwrap_or_default();
        let find = |name: &str| tree.order.iter().copied().find(|i| doc["nodes"][*i]["name"] == name);
        let controls: BTreeMap<_, _> = CanonicalBone::CORE_BONES.iter().filter_map(|b| Some((*b, find(b.crosswalk_name())?))).collect();
        if let Some(missing) = CanonicalBone::CORE_BONES.iter().find(|b| !controls.contains_key(b)) {
            return Err(format!("no joint is called {}. Turn the model into an actor first", missing.crosswalk_name()));
        }
        // An older actor has no list of its modules, so it is made here in the same way.
        let manifest = match Manifest::from_tag(&tag)? {
            Some(m) => m,
            None => inspect(source, &Options::default())?.manifest,
        };
        let rest: Vec<_> = list(doc, "nodes")
            .iter()
            .map(|n| {
                let (s, r, t) = local(n).to_scale_rotation_translation();
                Local { at: t.as_vec3(), turn: r.as_quat().normalize(), size: s.as_vec3() }
            })
            .collect();
        let eyes = names.eyes.clone().map_or([None; 2], |e| e.map(|n| find(&n)));
        let finger = |hand: usize, d: usize| Names::finger(&names, hand, d).cloned();
        let finger_names: [[Option<[String; 3]>; 5]; 2] = [0, 1].map(|hand| std::array::from_fn(|d| finger(hand, d)));
        // Joints that move no skin are no fingers, whatever they are called.
        let has_skin = |hand: usize| manifest.module(["hand.L", "hand.R"][hand]).is_some_and(|m| m.is_on() && m.offers.iter().any(|o| o == "fingers"));
        let digits = [0, 1].map(|hand| {
            let hand = if has_skin(hand) { &finger_names[hand] } else { &NO_FINGERS };
            hand.each_ref().map(|digit| {
                let [x, y, z] = digit.as_ref()?.each_ref().map(|n| find(n));
                Some([x?, y?, z?])
            })
        });
        let shapes = |mesh: usize| -> Vec<String> {
            let mesh = &doc["meshes"][mesh];
            let count = list(&mesh["primitives"][0], "targets").len();
            (0..count).map(|i| mesh["extras"]["targetNames"][i].as_str().map_or_else(|| format!("target{i}"), str::to_owned)).collect()
        };
        let faces: Vec<_> = tree
            .order
            .iter()
            .filter_map(|&i| Some((i, index(&doc["nodes"][i]["mesh"])?)))
            .map(|(i, m)| (i, m, shapes(m)))
            .filter(|(.., s)| !s.is_empty())
            .collect();
        let uneven = |mesh: &Value| list(mesh, "primitives").iter().map(|p| list(p, "targets").len()).collect::<BTreeSet<_>>().len() > 1;
        if tree.order.iter().filter_map(|i| index(&doc["nodes"][*i]["mesh"])).any(|m| uneven(&doc["meshes"][m])) {
            return Err("the parts of a mesh have another number of face shapes".into());
        }
        names.learn(faces.iter().flat_map(|(.., s)| s).map(String::as_str));
        let by_name = tree.order.iter().rev().filter_map(|i| Some((doc["nodes"][*i]["name"].as_str()?.to_owned(), *i))).collect();
        let mut out = Self {
            tree,
            rest,
            controls,
            digits,
            finger_names,
            eyes,
            names,
            holders: vec![],
            eye_shapes: Default::default(),
            hands: Hands::default(),
            skins: [None, None],
            fitted: Default::default(),
            held: RefCell::default(),
            by_name,
            manifest,
        };
        for (node, mesh, shapes) in faces {
            let skins = out.skins(model, node, mesh)?;
            out.holders.push(Holder { node, faces: out.faces(&shapes, &skins), shapes, skins });
        }
        out.eye_shapes = out.measure_eyes();
        out.hands = Hands::new([0, 1].map(|hand| out.hand(hand)));
        out.skins = [out.hand_skin(model, 0)?, out.hand_skin(model, 1)?];
        Ok(out)
    }

    fn skins(&self, model: &Model, node: usize, mesh: usize) -> Result<Vec<Skin>> {
        let doc = &model.doc;
        let worlds = self.worlds(&self.rest);
        let skin = index(&doc["nodes"][node]["skin"]).map(|s| &doc["skins"][s]);
        let binds = skin.map(|s| binds(model, s)).transpose()?;
        let mut out = vec![];
        for primitive in list(&doc["meshes"][mesh], "primitives") {
            let points = |v: &Value| -> Result<Vec<Vec3>> {
                let a = wide(model, v, 3).ok_or("a mesh has damaged vertices")?;
                Ok((0..a.len()).map(|i| Vec3::new(a.get(i, 0) as f32, a.get(i, 1) as f32, a.get(i, 2) as f32)).collect())
            };
            let rest = points(&primitive["attributes"]["POSITION"])?;
            let moves: Vec<_> = list(primitive, "targets")
                .iter()
                .map(|t| if t["POSITION"].is_null() { Ok(vec![Vec3::ZERO; rest.len()]) } else { points(&t["POSITION"]) })
                .collect::<Result<_>>()?;
            if moves.iter().any(|m| m.len() != rest.len()) {
                return Err("a face shape has another number of vertices than its mesh".into());
            }
            let ball = |eye: usize| -> Option<Ball> {
                let (skin, a) = (skin?, &primitive["attributes"]);
                let joint = list(skin, "joints").iter().position(|j| index(j) == Some(eye))?;
                let bind = binds.as_ref()?.get(joint)?.to_scale_rotation_translation().1;
                let four = |key: &str| wide(model, &a[key], 4).filter(|a| a.len() == rest.len());
                let (j, w) = (four("JOINTS_0")?, four("WEIGHTS_0")?);
                let only = |v: &usize| (0..4).filter(|c| j.get(*v, *c) as usize == joint).map(|c| w.get(*v, c)).sum::<f64>() > 0.99;
                let found: Vec<_> = (0..rest.len()).filter(only).map(|v| (v, rest[v])).collect();
                (found.len() >= 8).then(|| ((turn_of(&worlds[eye]) * bind).normalize(), found))
            };
            let balls = self.eyes.map(|e| ball(e?));
            out.push(Skin { rest, moves, balls });
        }
        Ok(out)
    }

    /// Without and with the limits that some scores ask for.
    fn faces(&self, shapes: &[String], skins: &[Skin]) -> [Face; 2] {
        let moves: Vec<_> = skins.iter().map(|s| move |shape: usize, vertex: usize| s.moves[shape][vertex]).collect();
        let parts: Vec<_> = skins.iter().zip(&moves).map(|(s, moves)| Part { rest: s.rest.clone(), moves }).collect();
        [false, true].map(|limited| Face::new(shapes, &self.names, limited, &parts))
    }

    fn measure_eyes(&self) -> [EyeShapes; 2] {
        let skins: Vec<_> = self.holders.iter().flat_map(|h| h.skins.iter().map(move |s| (s, h.faces[0].channels()))).collect();
        let moves: Vec<_> = skins.iter().map(|(s, _)| move |shape: usize, vertex: usize| s.moves[shape][vertex]).collect();
        let mut parts = vec![];
        for ((s, channels), moves) in skins.iter().zip(&moves) {
            parts.push(look::Part { channels, vertices: s.rest.len(), moves, balls: s.balls.clone() });
        }
        look::measure(&parts, self.eyes.map(|e| e.is_some()))
    }

    /// The bones of a hand at rest, in its own frame.
    fn hand(&self, hand: usize) -> HandProfile {
        let worlds = self.worlds(&self.rest);
        let wrist = control(["hand.L", "hand.R"][hand], 2).and_then(|b| self.controls.get(&b));
        let digits = wrist.map_or([None; 5], |&w| self.digits[hand].map(|d| d.map(|d| d.map(|j| worlds[w].inverse() * worlds[j]))));
        HandProfile::measure(hand == 0, digits).with_palm(self.names.palm_depth_m)
    }

    /// The skin of a hand with all fifteen joints, on every mesh.
    fn hand_skin(&self, model: &Model, hand: usize) -> Result<Option<ragatta_core::Skin>> {
        let [Some(a), Some(b), Some(c), Some(d), Some(e)] = self.digits[hand] else { return Ok(None) };
        let digits = [a, b, c, d, e];
        let doc = &model.doc;
        let worlds = self.worlds(&self.rest);
        let Some(&wrist) = control(["hand.L", "hand.R"][hand], 2).and_then(|b| self.controls.get(&b)) else { return Ok(None) };
        let from_wrist = |i: usize| worlds[wrist].inverse() * worlds[i];
        let joints = digits.map(|d| d.map(from_wrist));
        // What a joint of the skin moves with, and its place in that frame.
        let moves = |i: usize| -> Option<(Joint, Mat4)> {
            for up in std::iter::once(i).chain(self.tree.ancestors(i)) {
                if let Some((d, s)) = (0..5).flat_map(|d| (0..3).map(move |s| (d, s))).find(|(d, s)| digits[*d][*s] == up) {
                    return Some((Some((d, s)), joints[d][s].inverse() * from_wrist(i)));
                }
                if up == wrist {
                    return Some((None, from_wrist(i)));
                }
            }
            None
        };
        let (mut vertices, mut faces): (Vec<Vertex>, Vec<[usize; 3]>) = (vec![], vec![]);
        for &i in &self.tree.order {
            let (Some(mesh), Some(skin)) = (index(&doc["nodes"][i]["mesh"]), index(&doc["nodes"][i]["skin"])) else { continue };
            let skin = &doc["skins"][skin];
            let bind = binds(model, skin)?;
            let joints: Vec<_> = list(skin, "joints").iter().enumerate().map(|(k, j)| moves(index(j)?).map(|(joint, at)| (joint, at * bind[k]))).collect();
            if joints.iter().all(Option::is_none) {
                continue;
            }
            for primitive in list(&doc["meshes"][mesh], "primitives") {
                let a = &primitive["attributes"];
                let read = |key: &str, width: usize| wide(model, &a[key], width).ok_or("a mesh has damaged vertices");
                let (at, j, w) = (read("POSITION", 3)?, read("JOINTS_0", 4)?, read("WEIGHTS_0", 4)?);
                if j.len() != at.len() || w.len() != at.len() {
                    return Err("a mesh has parts of different lengths".into());
                }
                let first = vertices.len();
                for v in 0..at.len() {
                    let p = Vec3::new(at.get(v, 0) as f32, at.get(v, 1) as f32, at.get(v, 2) as f32);
                    let on = |c: usize| {
                        let weight = w.get(v, c) as f32;
                        let (joint, m) = (*joints.get(j.get(v, c) as usize)?).filter(|_| weight > 0.)?;
                        Some((joint, m.transform_point3(p), weight))
                    };
                    vertices.push((0..4).filter_map(on).collect());
                }
                let all = crate::surface::faces(model, primitive)?;
                let all = all.iter().filter_map(|f| <[usize; 3]>::try_from(f.as_slice()).ok());
                // Most triangles are elsewhere on the body.
                let on_hand = |face: &[usize; 3]| face.iter().all(|c| vertices.get(first + c).is_some_and(|v| !v.is_empty()));
                faces.extend(all.filter(|f| on_hand(f)).map(|f| f.map(|c| first + c)));
            }
        }
        let bones = *self.hands.bones(hand);
        Ok(vertices.iter().any(|v| !v.is_empty()).then(|| ragatta_core::Skin::new(bones, joints, &vertices, faces.into_iter())))
    }

    /// The hand around a ball, on its own skin if it has some. None without five fingers.
    fn around(&self, hand: usize, radius: f32) -> Result<Option<Grasp>> {
        if self.digits[hand].iter().any(Option::is_none) {
            return Ok(None);
        }
        let ball =
            Shape::new(vec![Solids { solid: Solid::Sphere { radius }, at: Vec3::ZERO, turn: Quat::IDENTITY }]).ok_or("a ball has a radius of more than 0")?;
        let key = (hand, (radius * 1e4).round() as u32);
        if let Some(grasp) = self.held.borrow().get(&key) {
            return Ok(Some(*grasp));
        }
        let bones = self.hands.bones(hand);
        let middle = bones.palm + bones.normal * radius;
        let grasp = self.skins[hand].as_ref().and_then(|s| s.wrap(Quat::IDENTITY, middle, &ball));
        let grasp = grasp.unwrap_or_else(|| Grasp { handle: Quat::IDENTITY, middle, turns: bones.close(Quat::IDENTITY, middle, &ball) });
        self.held.borrow_mut().insert(key, grasp);
        Ok(Some(grasp))
    }

    fn worlds(&self, locals: &[Local]) -> Vec<Mat4> {
        let mut out: Vec<_> = locals.iter().map(Local::matrix).collect();
        for &i in &self.tree.order {
            if let Some(p) = self.tree.parents[i] {
                out[i] = out[p] * out[i];
            }
        }
        out
    }

    /// What the page has to know: which node is which joint, and which node has which shapes.
    pub fn about(&self) -> Value {
        let named = |i: Option<usize>| i.map_or(Value::Null, |i| json!(i));
        json!({
            "controls": self.controls.iter().map(|(b, i)| (b.crosswalk_name().to_owned(), json!(i))).collect::<serde_json::Map<_, _>>(),
            "fingers": self.digits.map(|hand| hand.map(|d| json!(d))),
            "eyes": self.eyes.map(named),
            "modules": self.manifest,
            "faces": self.holders.iter().map(|h| json!({"node": h.node, "shapes": h.shapes, "channels": h.faces[0].channels()})).collect::<Vec<_>>(),
        })
    }

    pub fn nodes(&self) -> usize {
        self.rest.len()
    }

    /// Checks a score for this model, and fits its gestures to the skin of the hands. That takes up to 0.1 s for each new gesture.
    pub fn score(&mut self, data: &Value) -> Result<Score> {
        let score = Score::parse(data, &self.names)?;
        if score.grip().is_some() {
            return Err("a grip needs its prop in the scene. Here, use a contact with a ball instead".into());
        }
        for hand in 0..2 {
            for gesture in score.touching(hand) {
                if let Some(skin) = self.skins[hand].as_ref().filter(|_| !self.fitted[hand].contains(&gesture)) {
                    self.hands.fit(hand, gesture, skin.gesture(gesture));
                    self.fitted[hand].insert(gesture);
                }
            }
        }
        Ok(score)
    }

    /// The names of everything that the score looks at.
    pub fn targets(score: &Score) -> Vec<String> {
        score.targets().map(target_name).filter(|n| !n.is_empty()).collect()
    }

    /// Plays one moment on top of a pose. `locals` has [`LOCAL`] numbers for each node, and `weights` those of all faces one after the
    /// other. The order is always the same, whatever the order of time is: fingers of every layer, contacts, faces, heads and eyes. Among
    /// layers, a later one has the last word.
    pub fn act(&self, scores: &BTreeMap<String, Score>, moment: &Moment, locals: &mut [f32], weights: &mut [f32]) -> Result<Vec<Reached>> {
        if locals.len() != self.rest.len() * LOCAL || weights.len() != self.holders.iter().map(|h| h.shapes.len()).sum::<usize>() {
            return Err("the numbers are not for this model".into());
        }
        let layers: Vec<_> =
            moment.layers.iter().map(|l| Ok((l, scores.get(&l.score).ok_or_else(|| format!("no score `{}`", l.score))?))).collect::<Result<_>>()?;
        let mut all: Vec<_> = locals.chunks(LOCAL).map(Local::read).collect();
        let mut shapes = weights.to_vec();
        let grips =
            ["hand.L", "hand.R"].map(|h| moment.contacts.iter().filter(|c| c.limb == h && c.ball.is_some()).map(|c| c.weight.clamp(0., 1.)).fold(0., f32::max));
        let spot = |play: &Play, t: &Target| match t {
            Target::None => None,
            Target::Point(at) => Some(*at),
            other => play.seen.get(&target_name(other)).copied().map(Vec3::from),
        };
        for (l, score) in &layers {
            self.part(l.weight, &mut all, &mut shapes, |all, _| self.fingers(score, l.now(), grips, all));
        }
        let reached = moment.contacts.iter().map(|c| self.reach(c, &mut all)).collect::<Result<Vec<_>>>()?;
        for (l, score) in &layers {
            self.part(l.weight, &mut all, &mut shapes, |all, shapes| self.face(score, l.now(), &|t| spot(l, t), all, shapes));
        }
        for (l, score) in &layers {
            self.part(l.weight, &mut all, &mut shapes, |all, shapes| self.look(score, l.now(), &|t| spot(l, t), all, shapes));
        }
        all.iter().zip(locals.chunks_mut(LOCAL)).for_each(|(l, v)| l.write(v));
        weights.copy_from_slice(&shapes);
        Ok(reached)
    }

    /// Does something for a part of its way.
    fn part(&self, weight: f32, all: &mut [Local], shapes: &mut [f32], change: impl FnOnce(&mut [Local], &mut [f32])) {
        if weight >= 1. {
            return change(all, shapes);
        }
        if weight <= 0. {
            return;
        }
        let (old, before) = (all.to_vec(), shapes.to_vec());
        change(all, shapes);
        for (new, old) in all.iter_mut().zip(old) {
            if new.turn != old.turn {
                new.turn = old.turn.slerp(new.turn, weight);
            }
        }
        shapes.iter_mut().zip(before).for_each(|(new, old)| *new = old + (*new - old) * weight);
    }

    /// Gestures and finger tracks. A hand that holds something keeps that much of its fingers for it.
    fn fingers(&self, score: &Score, now: Now, grips: [f32; 2], all: &mut [Local]) {
        let digits = score.digits(&self.hands, now.frame, Quat::IDENTITY);
        for hand in (0..2).filter(|h| score.moves(*h, &self.names)) {
            for d in 0..5 {
                let (Some(nodes), Some(names)) = (self.digits[hand][d], &self.finger_names[hand][d]) else { continue };
                for (s, &i) in nodes.iter().enumerate() {
                    let shown = digits.finger([hand, d, s], &names[s], all[i].turn, self.rest[i].turn);
                    all[i].turn = shown.slerp(all[i].turn, grips[hand]).normalize();
                }
            }
            let wrist = ["hand.L", "hand.R"][hand];
            if let Some(&i) = control(wrist, 2).and_then(|b| self.controls.get(&b)) {
                all[i].turn = digits.wrist(wrist, all[i].turn);
            }
        }
    }

    /// Sets a joint by its place in the model. The bones keep their lengths, so only the first one of an arm moves.
    fn put(&self, i: usize, to: Pose, moves: bool, all: &mut [Local]) {
        let above = self.tree.parents[i].map_or(Mat4::IDENTITY, |p| self.worlds(all)[p]);
        all[i].turn = (turn_of(&above).inverse() * to.turn).normalize();
        if moves {
            all[i].at = above.inverse().transform_point3(to.at);
        }
    }

    fn reach(&self, c: &Contact, all: &mut [Local]) -> Result<Reached> {
        let mut out = Reached { limb: c.limb.clone(), missed_m: 0., out_of_reach: false, used: "nothing", problems: vec![] };
        let bones = [0, 1, 2].map(|k| control(&c.limb, k));
        if bones[0].is_none() {
            return Err(format!("`{}` is not a hand or a foot", c.limb));
        }
        let [Some(a), Some(b), Some(e)] = bones.map(|b| b.and_then(|b| self.controls.get(&b)).copied()) else {
            out.problems.push("the model has no such limb".into());
            return Ok(out);
        };
        let weight = c.weight.clamp(0., 1.);
        let worlds = self.worlds(all);
        let joints = [a, b, e].map(|i| Pose { at: at_of(&worlds[i]), turn: turn_of(&worlds[i]) });
        let hand = usize::from(c.limb.ends_with('R'));
        let is_hand = c.limb.starts_with("hand");
        let profile = *self.hands.bones(hand);
        let grasp = c.ball.filter(|_| is_hand).map(|r| self.around(hand, r)).transpose()?.flatten();
        let palm = grasp.map_or(if is_hand { profile.palm } else { Vec3::ZERO }, |g| g.middle);
        let rest = self.worlds(&self.rest);
        let chest = self.controls.get(&CanonicalBone::Chest).map_or(Quat::IDENTITY, |&i| turn_of(&worlds[i]) * turn_of(&rest[i]).inverse());
        let arm = Arm { joints, right: hand == 1, chest, rest: (turn_of(&rest[b]).inverse() * turn_of(&rest[e])).normalize() };
        // Without a turn, the wrist stays as bent as the pose has it. The palm moves with it, so look again until both fit.
        let bent = joints[1].turn.inverse() * joints[2].turn;
        let mut turn = c.turn.map_or(joints[2].turn, |t| Quat::from_array(t).normalize());
        let place = |turn: Quat| Pose { at: Vec3::from(c.at) - turn * palm, turn };
        if is_hand && c.turn.is_none() {
            for _ in 0..STEPS {
                let Some(found) = arm.reach(place(turn), 1., &profile) else { break };
                turn = (found.joints[1].turn * bent).normalize();
            }
        }
        let goal = place(turn);
        let from = joints[2];
        let to = Pose { at: from.at.lerp(goal.at, weight), turn: from.turn.slerp(goal.turn, weight) };
        let done = if is_hand {
            arm.reach(to, weight, &profile).map(|r| (r.joints, r.clamped, r.problems))
        } else {
            // A knee points where the pose has it, or else to the front.
            let bend = (joints[1].at - joints[0].at).reject_from((joints[2].at - joints[0].at).normalize_or(Vec3::NEG_Y));
            let pole = if bend.length_squared() > 1e-6 { bend } else { Vec3::Z };
            let (first, second, clamped, degenerate) = solve_two_bone_ik(joints[0].at, joints[1].at, joints[2].at, to.at, pole);
            (!degenerate).then(|| {
                let knee = joints[0].at + first * (joints[1].at - joints[0].at);
                let end = knee + second * first * (joints[2].at - joints[1].at);
                let turns = [first * joints[0].turn, second * first * joints[1].turn, joints[2].turn];
                ([Pose { at: joints[0].at, turn: turns[0] }, Pose { at: knee, turn: turns[1] }, Pose { at: end, turn: turns[2] }], clamped, vec![])
            })
        };
        let Some((found, clamped, problems)) = done else {
            out.problems.push("the target is inside of the joint".into());
            return Ok(out);
        };
        (out.out_of_reach, out.problems, out.used) = (clamped, problems, if is_hand { "wrist" } else { "ankle" });
        for (k, (i, pose)) in [a, b, e].into_iter().zip(found).enumerate() {
            self.put(i, pose, k == 0, all);
        }
        out.missed_m = at_of(&self.worlds(all)[e]).distance(goal.at);
        if let Some(grasp) = grasp {
            for (d, nodes) in self.digits[hand].iter().enumerate() {
                for (s, &i) in nodes.iter().flatten().enumerate() {
                    all[i].turn = all[i].turn.slerp(self.rest[i].turn * grasp.turns[d][s], weight).normalize();
                }
            }
            out.used = "fingers";
        }
        Ok(out)
    }

    fn face(&self, score: &Score, now: Now, spot: &dyn Fn(&Target) -> Option<Vec3>, all: &mut [Local], weights: &mut [f32]) {
        // Scores of version 1 and 2 look with the shapes of the eyes only.
        let aim = score.old_target().and_then(|target| {
            let (at, world) = (spot(target)?, self.worlds(all));
            let head = turn_of(&world[*self.controls.get(&CanonicalBone::Head)?]);
            let [Some(left), Some(right)] = self.eyes else { return None };
            Some(look::old_aim([left, right].map(|eye| head.inverse() * (at - at_of(&world[eye])))))
        });
        let (mut start, mut jaw) = (0, 0f32);
        for h in &self.holders {
            let own = &mut weights[start..start + h.shapes.len()];
            start += h.shapes.len();
            jaw = jaw.max(h.faces[usize::from(score.limited())].play(score, now, aim, own));
        }
        let to_rest = |name: &String, part: f32, all: &mut [Local]| {
            if let Some(i) = self.named(name).filter(|_| part > 0.) {
                all[i].turn = all[i].turn.slerp(self.rest[i].turn, part);
            }
        };
        let part = score.jaw_rest(now.frame, jaw);
        self.names.mouth_bones.iter().for_each(|n| to_rest(n, part, all));
        if score.turns_eyes() {
            self.names.eyes.iter().flatten().chain(&self.names.eye_bones).for_each(|n| to_rest(n, 1., all));
        }
    }

    /// Only joints that the tag names, all of which `new` has seen.
    fn named(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).copied()
    }

    fn turn_in_model(&self, i: usize, by: Quat, all: &mut [Local]) {
        let above = self.tree.parents[i].map_or(Quat::IDENTITY, |p| turn_of(&self.worlds(all)[p]));
        all[i].turn = (above.inverse() * by * above * all[i].turn).normalize();
    }

    fn look(&self, score: &Score, now: Now, spot: &dyn Fn(&Target) -> Option<Vec3>, all: &mut [Local], weights: &mut [f32]) {
        let (Some(gaze), Some(&head)) = (score.aims(), self.controls.get(&CanonicalBone::Head)) else { return };
        let rest = turn_of(&self.worlds(&self.rest)[head]);
        let facing = |all: &[Local]| {
            let world = self.worlds(all);
            ((turn_of(&world[head]) * rest.inverse()).normalize(), world)
        };
        let (front, world) = facing(all);
        let from = at_of(&world[head]);
        let angles = gaze.head(now.frame, 1., |t| spot(t).map(|to| front.inverse() * (to - from)));
        let by = front * look::head_turn(angles) * front.inverse();
        // Some rigs hang the arms on the neck. They must not move, because a hand can hold on to something.
        let arms = [CanonicalBone::LeftUpperArm, CanonicalBone::RightUpperArm].map(|b| self.controls.get(&b).copied());
        let carries = |neck: usize| arms.iter().flatten().any(|a| self.tree.ancestors(*a).any(|i| i == neck));
        let neck = self.controls.get(&CanonicalBone::Neck).copied().filter(|n| !carries(*n));
        let part = neck.map_or(Quat::IDENTITY, |_| Quat::IDENTITY.slerp(by, ragatta_core::gaze::NECK));
        if let Some(neck) = neck {
            self.turn_in_model(neck, part, all);
        }
        self.turn_in_model(head, by * part.inverse(), all);

        let (front, world) = facing(all);
        let from = self.eyes.map(|e| at_of(&world[e.unwrap_or(head)]));
        let Some(goals) = score.eye_goals(now, |t| spot(t).map(|to| from.map(|from| front.inverse() * (to - from)))) else { return };
        let (shapes, rest) = look::pose(&self.eye_shapes, goals);
        let lids = score.lids(&self.eye_shapes, goals);
        let mut start = 0;
        for h in &self.holders {
            h.faces[usize::from(score.limited())].look(&shapes, lids, &mut weights[start..start + h.shapes.len()]);
            start += h.shapes.len();
        }
        for i in 0..2 {
            if let (Some(eye), Some(by), false) = (self.eyes[i], rest[i], lids.keyed[i]) {
                self.turn_in_model(eye, front * by * front.inverse(), all);
            }
        }
    }
}

fn target_name(t: &Target) -> String {
    match t {
        Target::Camera => "camera".into(),
        Target::Prop(None) => "prop".into(),
        Target::Prop(Some(n)) | Target::Eyes(n) | Target::Object(n) => n.clone(),
        Target::None | Target::Point(_) => String::new(),
    }
}

fn at_of(m: &Mat4) -> Vec3 {
    m.w_axis.truncate()
}

fn turn_of(m: &Mat4) -> Quat {
    m.to_scale_rotation_translation().1.normalize()
}
