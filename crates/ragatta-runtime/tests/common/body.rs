//! Small tagged bodies and garments, made the way the generators make theirs: the 17 joints of the canonical rig without rest turns,
//! one mesh for each region, and inverse binds that only fit a body of the same size.
#![allow(dead_code, reason = "each test binary uses its own part")]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Joint, its parent and its place in the T pose.
const JOINTS: [(&str, usize, [f32; 3]); 17] = [
    ("pelvis", 0, [0., 1., 0.]),
    ("spine", 0, [0., 1.1, 0.]),
    ("chest", 1, [0., 1.3, 0.]),
    ("neck", 2, [0., 1.5, 0.]),
    ("head", 3, [0., 1.6, 0.]),
    ("upper_arm.L", 2, [0.2, 1.45, 0.]),
    ("forearm.L", 5, [0.45, 1.45, 0.]),
    ("hand.L", 6, [0.7, 1.45, 0.]),
    ("upper_arm.R", 2, [-0.2, 1.45, 0.]),
    ("forearm.R", 8, [-0.45, 1.45, 0.]),
    ("hand.R", 9, [-0.7, 1.45, 0.]),
    ("thigh.L", 0, [0.1, 0.95, 0.]),
    ("shin.L", 11, [0.1, 0.5, 0.]),
    ("foot.L", 12, [0.1, 0.08, 0.]),
    ("thigh.R", 0, [-0.1, 0.95, 0.]),
    ("shin.R", 14, [-0.1, 0.5, 0.]),
    ("foot.R", 15, [-0.1, 0.08, 0.]),
];

pub struct Model<'a> {
    /// Mesh nodes with the joint that each hangs on.
    pub meshes: &'a [(&'a str, &'a str)],
    pub tag: Value,
    /// Height of the body compared with the usual one.
    pub size: f32,
    /// Another name for the joint `spine`.
    pub spine: &'a str,
}

pub fn body() -> Model<'static> {
    let sockets = json!({
        "hand_r": {"joint": "hand.R", "offset_m": [-0.05, 0.0, 0.02]},
        "head_top": {"joint": "head", "offset_m": [0.0, 0.2, 0.0]},
        "tail": {"joint": "tail", "offset_m": [0.0, 0.0, 0.0]}
    });
    Model {
        meshes: &[("body_torso", "chest"), ("body_head", "head"), ("body_upper_legs", "thigh.L"), ("body_hands", "hand.R"), ("body_hands_fingers", "hand.R")],
        tag: json!({"schema": 1, "kind": "canonical_humanoid", "skeleton": "il_teatrino_humanoid_v1", "slots": ["top", "bottom"], "sockets": sockets, "prop_scale": 0.5}),
        size: 1.,
        spine: "spine",
    }
}

pub fn garment(slot: &str, variant: &str, hides: &[&str]) -> Model<'static> {
    let tag = json!({"schema": 1, "kind": "garment", "skeleton": "il_teatrino_humanoid_v1", "slot": slot, "variant": variant, "hide_body_regions": hides});
    Model { meshes: &[("cloth", "chest")], tag, size: 1., spine: "spine" }
}

impl Model<'_> {
    pub fn write(&self, path: &Path) -> PathBuf {
        let mut bin: Vec<u8> = vec![];
        let (mut views, mut accessors) = (vec![], vec![]);
        let mut add = |bytes: Vec<u8>, count: usize, component: u32, kind: &str, more: Value| {
            views.push(json!({"buffer": 0, "byteOffset": bin.len(), "byteLength": bytes.len()}));
            bin.extend(bytes);
            let mut a = json!({"bufferView": views.len() - 1, "componentType": component, "count": count, "type": kind});
            a.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            accessors.push(a);
            accessors.len() - 1
        };
        let floats = |v: &[f32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
        let place = |i: usize| JOINTS[i].2.map(|x| x * self.size);
        let binds: Vec<f32> = (0..17).flat_map(|i| [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., -place(i)[0], -place(i)[1], -place(i)[2], 1.]).collect();
        let binds = add(floats(&binds), 17, 5126, "MAT4", json!({}));
        let mut meshes = vec![];
        let mut nodes: Vec<Value> = (0..17)
            .map(|i| {
                let (name, parent, _) = JOINTS[i];
                let above = if i == 0 { [0.; 3] } else { place(parent) };
                let children: Vec<_> = (1..17).filter(|c| JOINTS[*c].1 == i && *c != i).collect();
                let step = [0, 1, 2].map(|k| place(i)[k] - above[k]);
                let mut node = json!({"name": if name == "spine" { self.spine } else { name }, "translation": step});
                if !children.is_empty() {
                    node["children"] = json!(children);
                }
                node
            })
            .collect();
        for (name, joint) in self.meshes {
            let joint = JOINTS.iter().position(|j| j.0 == *joint).unwrap();
            let [x, y, z] = place(joint);
            let corners = [x, y, z, x + 0.1, y, z, x, y + 0.1, z];
            let position = add(floats(&corners), 3, 5126, "VEC3", json!({"min": [x, y, z], "max": [x + 0.1, y + 0.1, z]}));
            let joints = add([[joint as u8, 0, 0, 0]; 3].concat(), 3, 5121, "VEC4", json!({}));
            let weights = add(floats(&[[1., 0., 0., 0.]; 3].concat()), 3, 5126, "VEC4", json!({}));
            meshes.push(json!({"name": name, "primitives": [{"attributes": {"POSITION": position, "JOINTS_0": joints, "WEIGHTS_0": weights}}]}));
            nodes.push(json!({"name": name, "mesh": meshes.len() - 1, "skin": 0}));
        }
        let roots: Vec<_> = [0].into_iter().chain(17..nodes.len()).collect();
        let bin_name = format!("{}.bin", path.file_stem().unwrap().to_string_lossy());
        std::fs::write(path.with_file_name(&bin_name), &bin).unwrap();
        let doc = json!({
            "asset": {"version": "2.0"}, "scene": 0,
            "scenes": [{"nodes": roots, "extras": {"il_teatrino": self.tag}}],
            "nodes": nodes, "meshes": meshes,
            "skins": [{"joints": (0..17).collect::<Vec<_>>(), "inverseBindMatrices": binds}],
            "buffers": [{"uri": bin_name, "byteLength": bin.len()}], "bufferViews": views, "accessors": accessors
        });
        std::fs::write(path, doc.to_string()).unwrap();
        path.canonicalize().unwrap()
    }
}
