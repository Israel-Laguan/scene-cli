//! Automatic `RigProfile` generation, independent FK verification (T-091),
//! and canonical clip importing (T-092) from glTF/GLB assets.

use glam::{Mat3, Mat4, Quat, Vec3};
use gltf::animation::Interpolation;
use ragatta_core::BoneTarget;
use ragatta_core::canonical::{BoneProfile, CanonicalBone, CanonicalClip, CanonicalPose, FkCheckReport, RigProfile};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ExtractedNode {
    pub index: usize,
    pub name: String,
    pub parent: Option<usize>,
    pub local_translation: Vec3,
    pub local_rotation: Quat,
    pub local_scale: Vec3,
}

#[derive(Debug, Clone)]
pub struct ExtractedSkeleton {
    pub nodes: Vec<ExtractedNode>,
    pub scene_roots: Vec<usize>,
    pub skin_joints: Vec<usize>,
    pub inverse_bind_matrices: HashMap<usize, Mat4>,
    pub rest_vertices: Vec<Vec3>,
    pub joint_vertex_centroids: HashMap<usize, Vec3>,
    pub joint_vertices: HashMap<usize, Vec<Vec3>>,
    pub vrm_bones: BTreeMap<CanonicalBone, usize>,
}

/// Loads a glTF or GLB and its external `.bin` buffers into memory.
pub fn load_gltf_with_buffers(path: &Path) -> Result<(gltf::Gltf, Vec<Vec<u8>>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let doc = gltf::Gltf::from_slice(&bytes).map_err(|e| format!("invalid glTF {}: {e}", path.display()))?;
    let base = path.parent().unwrap_or(Path::new("."));
    let mut buffers = Vec::new();
    for buf in doc.buffers() {
        match buf.source() {
            gltf::buffer::Source::Bin => {
                let blob = doc.blob.as_deref().ok_or_else(|| "GLB missing binary chunk".to_string())?;
                buffers.push(blob.to_vec());
            }
            gltf::buffer::Source::Uri(uri) => {
                if let Some(rest) = uri.strip_prefix("data:") {
                    use base64::prelude::*;
                    let (meta, encoded) = rest.split_once(',').ok_or("invalid data URI in buffer")?;
                    let data = percent_encoding::percent_decode_str(encoded).collect::<Vec<_>>();
                    let data = if meta.ends_with(";base64") { BASE64_STANDARD.decode(data).map_err(|e| format!("invalid base64 buffer: {e}"))? } else { data };
                    if data.len() < buf.length() {
                        return Err("truncated data URI buffer".into());
                    }
                    buffers.push(data);
                    continue;
                }
                let decoded = percent_encoding::percent_decode_str(uri).decode_utf8().map_err(|_| format!("invalid buffer URI `{uri}`"))?;
                let p = base.join(decoded.as_ref());
                let data = std::fs::read(&p).map_err(|e| format!("cannot read buffer {}: {e}", p.display()))?;
                buffers.push(data);
            }
        }
    }
    Ok((doc, buffers))
}

fn extract_vrm_humanoid(doc: &gltf::Gltf, nodes_by_idx: usize) -> BTreeMap<CanonicalBone, usize> {
    let mut out = BTreeMap::new();
    let root_val = match serde_json::to_value(doc.as_json()) {
        Ok(v) => v,
        Err(_) => return out,
    };
    let vrm1 = root_val.pointer("/extensions/VRMC_vrm/humanoid/humanBones");
    if let Some(obj) = vrm1.and_then(|v| v.as_object()) {
        for (name, entry) in obj {
            if let (Some(bone), Some(idx)) = (CanonicalBone::from_str_any(name), entry.get("node").and_then(|n| n.as_u64()))
                && (idx as usize) < nodes_by_idx
            {
                out.insert(bone, idx as usize);
            }
        }
    }
    if out.is_empty()
        && let Some(arr) = root_val.pointer("/extensions/VRM/humanoid/humanBones").and_then(|v| v.as_array())
    {
        for entry in arr {
            if let (Some(name), Some(idx)) = (entry.get("bone").and_then(|b| b.as_str()), entry.get("node").and_then(|n| n.as_u64()))
                && let Some(bone) = CanonicalBone::from_str_any(name)
                && (idx as usize) < nodes_by_idx
            {
                out.insert(bone, idx as usize);
            }
        }
    }
    out
}

/// Extracts the full glTF hierarchy, rest transforms, skin joints, IBMs, and rest vertex statistics.
pub fn extract_skeleton(path: &Path) -> Result<ExtractedSkeleton, String> {
    extract_scoped(path, None).map(|(s, _)| s)
}

fn extract_scoped(path: &Path, source_node: Option<&str>) -> Result<(ExtractedSkeleton, Vec<bool>), String> {
    let (doc, buffers) = load_gltf_with_buffers(path)?;
    let count = doc.nodes().count();
    let mut nodes: Vec<ExtractedNode> = doc
        .nodes()
        .map(|n| {
            let (t, r, s) = n.transform().decomposed();
            ExtractedNode {
                index: n.index(),
                name: n.name().map(str::to_owned).unwrap_or_else(|| format!("node_{}", n.index())),
                parent: None,
                local_translation: Vec3::from(t),
                local_rotation: Quat::from_array(r).normalize(),
                local_scale: Vec3::from(s),
            }
        })
        .collect();

    let scene = doc.scenes().next().ok_or_else(|| "glTF has no scene".to_string())?;
    let scene_roots: Vec<usize> = scene.nodes().map(|n| n.index()).collect();
    let mut stack: Vec<(usize, Option<usize>)> = scene_roots.iter().map(|&r| (r, None)).collect();
    let mut visited = vec![false; count];
    while let Some((idx, parent)) = stack.pop() {
        if idx >= count || visited[idx] {
            continue;
        }
        visited[idx] = true;
        nodes[idx].parent = parent;
        let children: Vec<usize> = doc.nodes().nth(idx).map(|n| n.children().map(|c| c.index()).collect()).unwrap_or_default();
        for c in children.into_iter().rev() {
            stack.push((c, Some(idx)));
        }
    }

    // Keep original glTF indices and parent transforms even for a sliced asset.
    let mut included = vec![source_node.is_none(); count];
    if let Some(name) = source_node {
        let mut matches = doc.nodes().filter(|n| visited[n.index()] && n.name() == Some(name));
        let root = matches.next().ok_or_else(|| format!("unknown source node {name}"))?;
        if matches.next().is_some() {
            return Err(format!("ambiguous source node {name}"));
        }
        let mut pending = vec![root];
        while let Some(n) = pending.pop() {
            if !std::mem::replace(&mut included[n.index()], true) {
                pending.extend(n.children());
            }
        }
    }

    let mut skin_joints = Vec::new();
    let mut inverse_bind_matrices = HashMap::new();
    for skin in doc.skins() {
        skin_joints.extend(skin.joints().map(|j| j.index()));
        let reader = skin.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
        if let Some(ibms) = reader.read_inverse_bind_matrices() {
            for (&j, m) in skin.joints().map(|j| j.index()).collect::<Vec<_>>().iter().zip(ibms) {
                inverse_bind_matrices.insert(j, Mat4::from_cols_array_2d(&m));
            }
        }
    }
    skin_joints.sort_unstable();
    skin_joints.dedup();

    let world_mats = compute_world_matrices(&nodes, &scene_roots);
    let mut rest_vertices = Vec::new();
    let mut joint_accum: HashMap<usize, (Vec3, f32)> = HashMap::new();
    let mut joint_vertices: HashMap<usize, Vec<Vec3>> = HashMap::new();

    for node in doc.nodes().filter(|n| included[n.index()]) {
        let Some(mesh) = node.mesh() else { continue };
        let node_world = world_mats[node.index()];
        let is_skinned = node.skin().is_some();
        let skin_joint_list: Vec<usize> = node.skin().map(|s| s.joints().map(|j| j.index()).collect()).unwrap_or_default();
        for prim in mesh.primitives() {
            let reader = prim.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
            let Some(positions) = reader.read_positions() else { continue };
            let pos_vec: Vec<[f32; 3]> = positions.collect();
            let joints_vec: Option<Vec<[u16; 4]>> = if is_skinned { reader.read_joints(0).map(|j| j.into_u16().collect()) } else { None };
            let weights_vec: Option<Vec<[f32; 4]>> = if is_skinned { reader.read_weights(0).map(|w| w.into_f32().collect()) } else { None };
            for (vi, p) in pos_vec.iter().enumerate() {
                let wp = node_world.transform_point3(Vec3::from(*p));
                rest_vertices.push(wp);
                if let (Some(jv), Some(wv)) = (&joints_vec, &weights_vec) {
                    let (Some(&js), Some(&ws)) = (jv.get(vi), wv.get(vi)) else {
                        return Err(format!("JOINTS_0/WEIGHTS_0 count is smaller than POSITION in {}", path.display()));
                    };
                    for k in 0..4 {
                        if ws[k] > 0.1
                            && let Some(&j_node) = skin_joint_list.get(js[k] as usize)
                        {
                            let entry = joint_accum.entry(j_node).or_insert((Vec3::ZERO, 0.0));
                            entry.0 += wp * ws[k];
                            entry.1 += ws[k];
                            joint_vertices.entry(j_node).or_default().push(wp);
                        }
                    }
                }
            }
        }
    }

    let joint_vertex_centroids = joint_accum.into_iter().filter(|(_, (_, w))| *w > 0.0).map(|(j, (sum, w))| (j, sum / w)).collect();
    let vrm_bones = extract_vrm_humanoid(&doc, count);

    Ok((
        ExtractedSkeleton { nodes, scene_roots, skin_joints, inverse_bind_matrices, rest_vertices, joint_vertex_centroids, joint_vertices, vrm_bones },
        included,
    ))
}

fn compute_world_matrices(nodes: &[ExtractedNode], roots: &[usize]) -> Vec<Mat4> {
    let mut world = vec![Mat4::IDENTITY; nodes.len()];
    let mut stack: Vec<(usize, Mat4)> = roots.iter().map(|&r| (r, Mat4::IDENTITY)).collect();
    let mut children_of: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for n in nodes {
        if let Some(p) = n.parent {
            children_of[p].push(n.index);
        }
    }
    while let Some((idx, parent_m)) = stack.pop() {
        let n = &nodes[idx];
        let local = Mat4::from_scale_rotation_translation(n.local_scale, n.local_rotation, n.local_translation);
        let m = parent_m * local;
        world[idx] = m;
        for &c in &children_of[idx] {
            stack.push((c, m));
        }
    }
    world
}

fn strip_rotation_only(m: Mat4) -> Quat {
    let (_, r, _) = m.to_scale_rotation_translation();
    r.normalize()
}

/// Deterministic name alias resolver for Khronos, Quaternius, Mixamo (with Sketchfab `_NN` suffix), and VRM/Rigify.
fn resolve_bone_by_name(name: &str) -> Option<CanonicalBone> {
    use CanonicalBone::*;
    if let Some(b) = CanonicalBone::from_str_any(name) {
        return Some(b);
    }
    // Khronos CesiumMan & RiggedFigure explicit names
    match name {
        "Skeleton_torso_joint_1" | "torso_joint_1" => return Some(Pelvis),
        "Skeleton_torso_joint_2" | "torso_joint_2" => return Some(Spine),
        "torso_joint_3" => return Some(Chest),
        "Skeleton_neck_joint_1" | "neck_joint_1" => return Some(Neck),
        "Skeleton_neck_joint_2" | "neck_joint_2" => return Some(Head),
        "Skeleton_arm_joint_L__4_" | "arm_joint_L_1" => return Some(LeftUpperArm),
        "Skeleton_arm_joint_L__3_" | "arm_joint_L_2" => return Some(LeftForearm),
        "Skeleton_arm_joint_L__2_" | "arm_joint_L_3" => return Some(LeftHand),
        "Skeleton_arm_joint_R" | "arm_joint_R_1" => return Some(RightUpperArm),
        "Skeleton_arm_joint_R__2_" | "arm_joint_R_2" => return Some(RightForearm),
        "Skeleton_arm_joint_R__3_" | "arm_joint_R_3" => return Some(RightHand),
        "leg_joint_L_1" => return Some(LeftThigh),
        "leg_joint_L_2" => return Some(LeftShin),
        "leg_joint_L_3" => return Some(LeftFoot),
        "leg_joint_R_1" => return Some(RightThigh),
        "leg_joint_R_2" => return Some(RightShin),
        "leg_joint_R_3" => return Some(RightFoot),
        _ => {}
    }
    // Strip mixamorig: prefix and Sketchfab _NN trailing suffix
    let mut s = name.strip_prefix("mixamorig:").unwrap_or(name);
    if let Some((stem, tail)) = s.rsplit_once('_')
        && !tail.is_empty()
        && tail.bytes().all(|b| b.is_ascii_digit())
    {
        s = stem;
    }
    match s {
        "Hips" | "hips" | "Pelvis" => Some(Pelvis),
        "Spine" | "spine" => Some(Spine),
        "Spine2" | "Chest" | "chest" | "UpperChest" => Some(Chest),
        "Neck" | "neck" => Some(Neck),
        "Head" | "head" => Some(Head),
        "LeftArm" | "LeftUpperArm" | "UpperArm_L" => Some(LeftUpperArm),
        "LeftForeArm" | "LeftLowerArm" | "LowerArm_L" => Some(LeftForearm),
        "LeftHand" | "Hand_L" => Some(LeftHand),
        "RightArm" | "RightUpperArm" | "UpperArm_R" => Some(RightUpperArm),
        "RightForeArm" | "RightLowerArm" | "LowerArm_R" => Some(RightForearm),
        "RightHand" | "Hand_R" => Some(RightHand),
        "LeftUpLeg" | "LeftUpperLeg" | "Thigh_L" => Some(LeftThigh),
        "LeftLeg" | "LeftLowerLeg" | "Shin_L" => Some(LeftShin),
        "LeftFoot" | "Foot_L" => Some(LeftFoot),
        "RightUpLeg" | "RightUpperLeg" | "Thigh_R" => Some(RightThigh),
        "RightLeg" | "RightLowerLeg" | "Shin_R" => Some(RightShin),
        "RightFoot" | "Foot_R" => Some(RightFoot),
        "LeftEye" => Some(LeftEye),
        "RightEye" => Some(RightEye),
        _ => None,
    }
}

fn resolve_bones(skel: &ExtractedSkeleton, included: &[bool], bone_map: &BTreeMap<String, BoneTarget>) -> BTreeMap<CanonicalBone, usize> {
    let mut resolved = skel.vrm_bones.clone();
    resolved.retain(|_, idx| included[*idx]);
    let name_to_idx: HashMap<&str, usize> = skel.nodes.iter().filter(|n| included[n.index]).map(|n| (n.name.as_str(), n.index)).collect();

    for (canon_name, target) in bone_map {
        if let Some(bone) = CanonicalBone::from_str_any(canon_name)
            && !resolved.contains_key(&bone)
            && let Some(&idx) = name_to_idx.get(target.node())
        {
            resolved.insert(bone, idx);
        }
    }

    let candidate_indices: Vec<usize> = if skel.skin_joints.is_empty() { (0..skel.nodes.len()).collect() } else { skel.skin_joints.clone() };
    for idx in candidate_indices.into_iter().filter(|&idx| included[idx]) {
        if let Some(bone) = resolve_bone_by_name(&skel.nodes[idx].name) {
            resolved.entry(bone).or_insert(idx);
        }
    }
    resolved
}

fn compute_model_to_canonical(_skel: &ExtractedSkeleton, resolved: &BTreeMap<CanonicalBone, usize>, world_mats: &[Mat4]) -> Quat {
    let pos = |b: CanonicalBone| resolved.get(&b).map(|&i| world_mats[i].w_axis.truncate());
    let up = match (pos(CanonicalBone::Pelvis), pos(CanonicalBone::Head)) {
        (Some(p), Some(h)) if (h - p).length() > 1e-4 => (h - p).normalize(),
        _ => Vec3::Y,
    };
    let left_raw = match (
        pos(CanonicalBone::LeftUpperArm).or_else(|| pos(CanonicalBone::LeftThigh)),
        pos(CanonicalBone::RightUpperArm).or_else(|| pos(CanonicalBone::RightThigh)),
    ) {
        (Some(l), Some(r)) if (l - r).length() > 1e-4 => (l - r).normalize(),
        _ => Vec3::X,
    };
    // Orthonormalize: +X = left, +Y = up, +Z = left x up
    let mut forward = left_raw.cross(up).normalize_or_zero();
    if forward == Vec3::ZERO {
        forward = Vec3::Z;
    }
    let left = up.cross(forward).normalize();
    let basis = glam::Mat3::from_cols(left, up, forward);
    // M_canon maps model world -> canonical world, so M_canon * basis = I => M_canon = basis^T
    Quat::from_mat3(&basis.transpose()).normalize()
}

/// Generates a `RigProfile` automatically from a glTF/GLB file and optional existing `bone_map`.
pub fn generate_rig_profile(path: &Path, bone_map: &BTreeMap<String, BoneTarget>) -> Result<RigProfile, String> {
    generate_scoped_profile(path, bone_map, None)
}

pub fn generate_scoped_profile(path: &Path, bone_map: &BTreeMap<String, BoneTarget>, source_node: Option<&str>) -> Result<RigProfile, String> {
    let (skel, included) = extract_scoped(path, source_node)?;
    let resolved = resolve_bones(&skel, &included, bone_map);
    let world_mats = compute_world_matrices(&skel.nodes, &skel.scene_roots);
    let m_canon = compute_model_to_canonical(&skel, &resolved, &world_mats);

    let missing_core_bones: Vec<CanonicalBone> = CanonicalBone::CORE_BONES.iter().copied().filter(|b| !resolved.contains_key(b)).collect();

    let mut children_of: Vec<Vec<usize>> = vec![Vec::new(); skel.nodes.len()];
    for n in &skel.nodes {
        if let Some(p) = n.parent {
            children_of[p].push(n.index);
        }
    }

    let anatomical_child = |b: CanonicalBone| -> Option<CanonicalBone> {
        use CanonicalBone::*;
        Some(match b {
            Pelvis => Spine,
            Spine => Chest,
            Chest => Neck,
            Neck => Head,
            LeftUpperArm => LeftForearm,
            LeftForearm => LeftHand,
            RightUpperArm => RightForearm,
            RightForearm => RightHand,
            LeftThigh => LeftShin,
            LeftShin => LeftFoot,
            RightThigh => RightShin,
            RightShin => RightFoot,
            _ => return None,
        })
    };

    let mut bones = BTreeMap::new();
    let mut r_bones: HashMap<CanonicalBone, Quat> = HashMap::new();

    // Process in hierarchy order (CORE_BONES is already parent-before-child)
    let ordered_bones: Vec<CanonicalBone> = CanonicalBone::CORE_BONES.iter().copied().chain(resolved.keys().copied().filter(|b| !b.is_core())).collect();

    for bone in ordered_bones {
        let Some(&idx) = resolved.get(&bone) else { continue };
        let w_b_c = (m_canon * strip_rotation_only(world_mats[idx])).normalize();
        let p_b = m_canon * world_mats[idx].w_axis.truncate();

        let (d_actual, length_m, terminal_dir) = if let Some(child_b) = anatomical_child(bone)
            && let Some(&c_idx) = resolved.get(&child_b)
        {
            let p_c = m_canon * world_mats[c_idx].w_axis.truncate();
            let diff = p_c - p_b;
            let len = diff.length();
            let dir = if len > 1e-5 { diff / len } else { bone.canonical_direction() };
            (dir, len, None)
        } else {
            // Terminal bone (Head, Hand, Foot, or optional)
            let mut tip_dir = None;
            let mut len = 0.12_f32;
            if let Some(&c_idx) = children_of[idx].first() {
                let p_c = m_canon * world_mats[c_idx].w_axis.truncate();
                let diff = p_c - p_b;
                if diff.length() > 1e-4 {
                    len = diff.length();
                    tip_dir = Some(diff / len);
                }
            }
            if tip_dir.is_none()
                && let Some(&centroid) = skel.joint_vertex_centroids.get(&idx)
            {
                let diff = (m_canon * centroid) - p_b;
                if diff.length() > 1e-4 {
                    len = diff.length();
                    tip_dir = Some(diff / len);
                }
            }
            let dir = tip_dir.unwrap_or_else(|| bone.canonical_direction());
            let local_dir = (w_b_c.inverse() * dir).normalize_or_zero();
            (dir, len, Some(local_dir.to_array()))
        };

        let d_canon = bone.canonical_direction();
        let c_b = Quat::from_rotation_arc(d_actual.normalize(), d_canon).normalize();
        let r_bone = (c_b * w_b_c).normalize();
        r_bones.insert(bone, r_bone);

        let r_parent = if let Some(canon_parent) = bone.parent()
            && let Some(&p_idx) = resolved.get(&canon_parent)
            && let Some(&r_p) = r_bones.get(&canon_parent)
        {
            // Fold any intermediate unmapped glTF nodes between p_idx and idx
            let mut chain = Vec::new();
            let mut cur = skel.nodes[idx].parent;
            while let Some(c) = cur {
                if c == p_idx {
                    break;
                }
                chain.push(skel.nodes[c].local_rotation);
                cur = skel.nodes[c].parent;
            }
            let mut l_chain = Quat::IDENTITY;
            for q in chain.into_iter().rev() {
                l_chain = (l_chain * q).normalize();
            }
            (r_p * l_chain).normalize()
        } else {
            let parent_world = skel.nodes[idx].parent.map(|p| strip_rotation_only(world_mats[p])).unwrap_or(Quat::IDENTITY);
            (m_canon * parent_world).normalize()
        };

        let rest_direction_local = (w_b_c.inverse() * d_actual).normalize_or_zero().to_array();
        bones.insert(
            bone,
            BoneProfile {
                node_name: skel.nodes[idx].name.clone(),
                node_index: idx,
                rest_world_rot: w_b_c.to_array(),
                corrected_rest_frame: r_bone.to_array(),
                corrected_parent_frame: r_parent.to_array(),
                tpose_correction_world: c_b.to_array(),
                length_m,
                rest_direction_local,
                terminal_direction_local: terminal_dir,
                parent_translation_basis: if bone == CanonicalBone::Pelvis {
                    let parent_world = skel.nodes[idx].parent.map(|parent_idx| world_mats[parent_idx]).unwrap_or(Mat4::IDENTITY);
                    let parent_linear_inverse = Mat3::from_mat4(parent_world).inverse();
                    Some(Box::new((parent_linear_inverse * Mat3::from_quat(m_canon.inverse())).to_cols_array_2d()))
                } else {
                    None
                },
            },
        );
    }

    let min_y = skel.rest_vertices.iter().map(|v| (m_canon * *v).y).fold(f32::INFINITY, f32::min);
    let max_y = skel.rest_vertices.iter().map(|v| (m_canon * *v).y).fold(f32::NEG_INFINITY, f32::max);
    let total_h = if min_y.is_finite() && max_y.is_finite() && max_y > min_y { max_y - min_y } else { 1.7 };
    let pelvis_y = resolved.get(&CanonicalBone::Pelvis).map(|&i| (m_canon * world_mats[i].w_axis.truncate()).y).unwrap_or(0.9);
    let hip_height_m = if min_y.is_finite() && pelvis_y > min_y { (pelvis_y - min_y).max(0.1) } else { (total_h * 0.53).max(0.1) };
    let head_size_m = bones.get(&CanonicalBone::Head).map(|b| b.length_m).filter(|&l| l > 0.05).unwrap_or(total_h * 0.14);

    let sole_offset = |b: CanonicalBone| -> f32 {
        resolved
            .get(&b)
            .and_then(|&i| {
                let fy = (m_canon * world_mats[i].w_axis.truncate()).y;
                skel.joint_vertices.get(&i).and_then(|vertices| {
                    let min_y = vertices.iter().map(|v| (m_canon * *v).y).fold(f32::INFINITY, f32::min);
                    min_y.is_finite().then_some((fy - min_y).max(0.0))
                })
            })
            .unwrap_or(0.06)
    };
    Ok(RigProfile {
        version: 1,
        model_to_canonical_rot: m_canon.to_array(),
        hip_height_m,
        head_size_m,
        sole_offset_l_m: sole_offset(CanonicalBone::LeftFoot),
        sole_offset_r_m: sole_offset(CanonicalBone::RightFoot),
        missing_core_bones,
        bones,
    })
}

/// Independent FK verification comparing evaluated joint directions against canonical hierarchy expectations.
pub fn check_canonical_fk(skel: &ExtractedSkeleton, profile: &RigProfile, pose: &CanonicalPose, threshold_deg: f32) -> Result<FkCheckReport, String> {
    if profile.bones.values().any(|bp| bp.node_index >= skel.nodes.len()) {
        return Err("RigProfile references nodes that are missing from the current asset; regenerate the profile".into());
    }
    let mut pose = pose.clone();
    profile.rest_feet(&mut pose);
    let mut nodes = skel.nodes.clone();
    for (bone, bp) in &profile.bones {
        let q_canon = pose.rotations.get(bone).map(|q| Quat::from_array(*q).normalize()).unwrap_or(Quat::IDENTITY);
        if let Some(q_raw) = profile.to_raw_local_rotation(*bone, q_canon)
            && bp.node_index < nodes.len()
        {
            nodes[bp.node_index].local_rotation = q_raw;
        }
    }
    let world_mats = compute_world_matrices(&nodes, &skel.scene_roots);
    Ok(profile.fk_report(&pose, threshold_deg, |bp| Some(strip_rotation_only(world_mats[bp.node_index]))))
}

/// Imports one glTF animation into a `CanonicalClip` by evaluating the source hierarchy at every keyframe timestamp.
pub fn import_canonical_clip(
    path: &Path,
    clip_id: impl Into<String>,
    animation_name: Option<&str>,
    label: Option<String>,
    looping: bool,
    bone_map: &BTreeMap<String, BoneTarget>,
) -> Result<CanonicalClip, String> {
    let clip_id = clip_id.into();
    let (doc, buffers) = load_gltf_with_buffers(path)?;
    let skel = extract_skeleton(path)?;
    let profile = generate_rig_profile(path, bone_map)?;

    let anim = match animation_name {
        Some(name) => doc.animations().find(|a| a.name() == Some(name)).ok_or_else(|| format!("animation `{name}` not found in {}", path.display()))?,
        None => doc.animations().next().ok_or_else(|| format!("no animations in {}", path.display()))?,
    };

    let mut times_set = BTreeSet::<u32>::new();
    let mut channels_data = Vec::new();
    let mut faces: Vec<FaceData> = Vec::new();
    let shapes: Vec<String> = doc.nodes().filter_map(|n| shape_names(&n)).flatten().collect();
    let names = crate::acting::names(&doc, &crate::character::drawn_nodes(&doc), &shapes);
    for (channel_index, ch) in anim.channels().enumerate() {
        let target_node = doc.as_json().animations[anim.index()].channels[channel_index].target.node.value();
        if target_node >= skel.nodes.len() {
            return Err(format!("animation channel targets missing node {target_node}"));
        }
        let interpolation = ch.sampler().interpolation();
        let step = interpolation == Interpolation::Step;
        let reader = ch.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
        let Some(inputs) = reader.read_inputs() else { continue };
        // On the same 0.1 ms grid as the samples, so that a STEP key has jumped at its own sample.
        let times: Vec<f32> = inputs.map(|t| (t * 10000.0).round() / 10000.0).collect();
        for (i, &t) in times.iter().enumerate() {
            let at = (t * 10000.0).round() as u32;
            times_set.insert(at);
            // Blender writes STEP for a joint that stays still. The clip blends between samples, so a jump keeps its shape with
            // one more sample just before it.
            if step && i > 0 {
                times_set.insert(at.saturating_sub(1));
            }
        }
        let Some(outputs) = reader.read_outputs() else { continue };
        let per_key = if interpolation == Interpolation::CubicSpline { 3 } else { 1 };
        let wrong = || format!("animation channel {channel_index} has another number of values than keys");
        if let gltf::animation::util::ReadOutputs::MorphTargetWeights(weights) = outputs {
            // Only a name can say what a shape is on another model.
            let Some(own) = doc.nodes().nth(target_node).and_then(|n| shape_names(&n)) else { continue };
            let weights: Vec<f32> = weights.into_f32().collect();
            if weights.len() != times.len() * per_key * own.len() {
                return Err(wrong());
            }
            for (i, name) in own.iter().enumerate().filter(|(_, name)| !name.trim().is_empty()) {
                let values: Vec<[f32; 1]> = weights.chunks(own.len()).map(|key| [key[i]]).collect();
                faces.push((names.channel(name).to_owned(), interpolation, times.clone(), values));
            }
            continue;
        }
        let Some(values) = outputs_to_vec(outputs) else { continue };
        if values.len() != times.len() * per_key {
            return Err(wrong());
        }
        channels_data.push((target_node, interpolation, times, values));
    }
    if times_set.is_empty() {
        return Err("animation has no keyframes".into());
    }
    let rest_world = compute_world_matrices(&skel.nodes, &skel.scene_roots);
    let m_canon = Quat::from_array(profile.model_to_canonical_rot).normalize();
    let pelvis_rest_pos = profile.bones.get(&CanonicalBone::Pelvis).map(|bp| m_canon * rest_world[bp.node_index].w_axis.truncate()).unwrap_or(Vec3::ZERO);

    // Only what carries a bone can turn it. Other smooth joints, such as those of a prop, are not in the clip.
    let mut carries = BTreeSet::new();
    for bone in profile.bones.values() {
        let mut next = Some(bone.node_index);
        while let Some(i) = next.filter(|i| carries.insert(*i)) {
            next = skel.nodes[i].parent;
        }
    }
    let face_names: Vec<&str> = faces.iter().map(|f| f.0.as_str()).collect::<BTreeSet<_>>().into_iter().collect();
    times_set.extend(crossings(&faces, &times_set));
    // How each bone is turned from its parent, and how far the hip is from its rest, in heights of the hip.
    let at = |tick: u32| {
        let mut nodes = skel.nodes.clone();
        for (node_idx, interp, times, vals) in &channels_data {
            sample_channel_into(&mut nodes[*node_idx], times, vals, tick as f32 / 10000.0, *interp);
        }
        let world_t = compute_world_matrices(&nodes, &skel.scene_roots);
        let mut canon_world: HashMap<CanonicalBone, Quat> = HashMap::new();
        for (&bone, bp) in &profile.bones {
            let w_anim_c = (m_canon * strip_rotation_only(world_t[bp.node_index])).normalize();
            let r_bone = Quat::from_array(bp.corrected_rest_frame).normalize();
            canon_world.insert(bone, (w_anim_c * r_bone.inverse()).normalize());
        }
        let local = |bone: &CanonicalBone| {
            let parent = bone.parent().and_then(|p| canon_world.get(&p)).copied().unwrap_or(Quat::IDENTITY);
            (parent.inverse() * canon_world[bone]).normalize()
        };
        let pelvis_pos = profile.bones.get(&CanonicalBone::Pelvis).map(|bp| m_canon * world_t[bp.node_index].w_axis.truncate()).unwrap_or(Vec3::ZERO);
        // Turns above the bones can hide each other at some moments, so the smooth ones count on their own, too.
        let own = channels_data
            .iter()
            .filter(|(node, by, ..)| *by == Interpolation::CubicSpline && carries.contains(node))
            .map(|(node, ..)| nodes[*node].local_rotation);
        let turns: Vec<_> = profile.bones.keys().map(local).chain(own).collect();
        // Teeth and brows can be meshes of their own with the same shapes, and some conventions have two shapes for one channel.
        let mut weights = vec![0f32; face_names.len()];
        for (name, by, times, values) in &faces {
            let weight = &mut weights[face_names.binary_search(&name.as_str()).expect("listed")];
            *weight = weight.max(weight_at(times, values, tick as f32 / 10000.0, *by));
        }
        (turns, (pelvis_pos - pelvis_rest_pos) / profile.hip_height_m, weights)
    };
    if channels_data.iter().map(|c| c.1).chain(faces.iter().map(|f| f.1)).any(|by| by == Interpolation::CubicSpline) {
        follow_curve(at, &mut times_set)?;
    }
    let sample_times_sec: Vec<f32> = times_set.iter().map(|tick| *tick as f32 / 10000.0).collect();
    let duration_sec = *sample_times_sec.last().unwrap_or(&0.0);

    let mut bone_tracks: BTreeMap<CanonicalBone, Vec<[f32; 4]>> = profile.bones.keys().map(|&b| (b, Vec::with_capacity(sample_times_sec.len()))).collect();
    let mut root_translation_hip_units = Vec::with_capacity(sample_times_sec.len());

    let mut face_tracks: BTreeMap<String, Vec<f32>> = face_names.iter().map(|name| ((*name).to_owned(), vec![])).collect();

    for &tick in &times_set {
        let (turns, root, weights) = at(tick);
        // Both are in the order of the names.
        for (track, weight) in face_tracks.values_mut().zip(weights) {
            track.push((weight * 1e4).round() / 1e4);
        }
        for (track, mut turn) in bone_tracks.values_mut().zip(turns) {
            if let Some(prev) = track.last()
                && Quat::from_array(*prev).dot(turn) < 0.0
            {
                turn = -turn;
            }
            track.push(turn.to_array());
        }
        root_translation_hip_units.push(root.to_array());
    }

    let clip = CanonicalClip {
        id: clip_id.clone(),
        label: label.unwrap_or_else(|| anim.name().unwrap_or(&clip_id).to_string()),
        duration_sec,
        sample_times_sec,
        bone_tracks,
        root_translation_hip_units,
        face_tracks,
        looping,
    };
    clip.validate()?;
    Ok(clip)
}

/// What a node's face shapes are called. None if it has none, or if they have no names.
fn shape_names(node: &gltf::Node) -> Option<Vec<String>> {
    let mesh = node.mesh()?;
    let extras: serde_json::Value = serde_json::from_str(mesh.extras().as_ref()?.get()).ok()?;
    let names: Vec<String> = serde_json::from_value(extras.get("targetNames")?.clone()).ok()?;
    (!names.is_empty() && mesh.primitives().all(|p| p.morph_targets().count() == names.len())).then_some(names)
}

enum ChannelValues {
    Translations(Vec<[f32; 3]>),
    Rotations(Vec<[f32; 4]>),
    Scales(Vec<[f32; 3]>),
}

impl ChannelValues {
    fn len(&self) -> usize {
        match self {
            Self::Translations(v) | Self::Scales(v) => v.len(),
            Self::Rotations(v) => v.len(),
        }
    }
}

/// One shape: its channel, how its keys are joined, their times and their weights.
type FaceData = (String, Interpolation, Vec<f32>, Vec<[f32; 1]>);

/// The times in 0.1 ms at which one of two shapes of the same channel overtakes the other. The larger one counts, so the channel
/// has a corner there.
fn crossings(faces: &[FaceData], samples: &BTreeSet<u32>) -> Vec<u32> {
    let mut out = vec![];
    for (i, (name, by, times, values)) in faces.iter().enumerate() {
        for (_, other_by, other_times, others) in faces[i + 1..].iter().filter(|f| f.0 == *name) {
            let ahead = |tick: u32| {
                let t = tick as f32 / 10000.0;
                weight_at(times, values, t, *by) - weight_at(other_times, others, t, *other_by)
            };
            for (&a, &b) in samples.iter().zip(samples.iter().skip(1)) {
                let (from, to) = (ahead(a), ahead(b));
                if from * to < 0.0 {
                    out.push(a + ((b - a) as f32 * from / (from - to)).round() as u32);
                }
            }
        }
    }
    out
}

/// How far a straight line between two samples may be from a smooth curve: heights of the hip, radians, and weights of a face.
const CLOSE: (f32, f32, f32) = (5e-5, 5e-4, 2e-3);
/// How each bone and each joint with a smooth track is turned, where the root is, and the weights of the face.
type Moment = (Vec<Quat>, Vec3, Vec<f32>);
/// More samples than this are no clip that anybody made on purpose.
const MOST_SAMPLES: usize = 200_000;

/// Adds samples until straight lines between them follow the clip, as `at` gives it for a time in 0.1 ms.
/// This looks at what the clip has in the end, because a parent that turns moves the root on an arc.
fn follow_curve(at: impl Fn(u32) -> Moment, samples: &mut BTreeSet<u32>) -> Result<(), String> {
    // The angle from an arc cosine is too coarse for turns this small.
    let apart = |a: Quat, b: Quat| 2.0 * (a - b).length().min((a + b).length());
    let mut open: Vec<_> =
        samples.iter().copied().zip(samples.iter().copied().skip(1)).filter(|(a, b)| b - a > 1).map(|(a, b)| ((a, at(a)), (b, at(b)))).collect();
    while let Some((start, end)) = open.pop() {
        let (a, b) = (start.0, end.0);
        // A curve can cross the line in its middle, so the quarters count too.
        let off = [1, 2, 3].map(|i| a + (u64::from(b - a) * i / 4) as u32).into_iter().any(|t| {
            let part = (t - a) as f32 / (b - a) as f32;
            let (turns, root, weights) = at(t);
            // The short way, as the clip is played.
            let line = |(p, q): (&Quat, &Quat)| p.slerp(*q, part);
            root.distance(start.1.1.lerp(end.1.1, part)) > CLOSE.0
                || turns.iter().zip(start.1.0.iter().zip(&end.1.0)).any(|(turn, ends)| apart(*turn, line(ends)) > CLOSE.1)
                || weights.iter().zip(start.1.2.iter().zip(&end.1.2)).any(|(w, (p, q))| (w - (p + (q - p) * part)).abs() > CLOSE.2)
        });
        if off {
            let middle = a + (b - a) / 2;
            samples.insert(middle);
            if samples.len() > MOST_SAMPLES {
                return Err(format!("the smooth curves of the animation need more than {MOST_SAMPLES} samples"));
            }
            let middle = (middle, at(middle));
            open.extend([(start, middle.clone()), (middle, end)].into_iter().filter(|(a, b)| b.0 - a.0 > 1));
        }
    }
    Ok(())
}

/// None for face weights, which go to no joint.
fn outputs_to_vec(o: gltf::animation::util::ReadOutputs<'_>) -> Option<ChannelValues> {
    Some(match o {
        gltf::animation::util::ReadOutputs::Translations(it) => ChannelValues::Translations(it.collect()),
        gltf::animation::util::ReadOutputs::Rotations(it) => ChannelValues::Rotations(it.into_f32().collect()),
        gltf::animation::util::ReadOutputs::Scales(it) => ChannelValues::Scales(it.collect()),
        gltf::animation::util::ReadOutputs::MorphTargetWeights(_) => return None,
    })
}

/// The curve of glTF between two keys. Each key has three values: the slope before it, itself and the slope after it.
fn hermite<const N: usize>(v: &[[f32; N]], i0: usize, i1: usize, s: f32, dt: f32) -> [f32; N] {
    let (from, leave, arrive, to) = (v[i0 * 3 + 1], v[i0 * 3 + 2], v[i1 * 3], v[i1 * 3 + 1]);
    if i0 == i1 {
        return from;
    }
    let (s2, s3) = (s * s, s * s * s);
    let [a, b, c, d] = [2.0 * s3 - 3.0 * s2 + 1.0, dt * (s3 - 2.0 * s2 + s), -2.0 * s3 + 3.0 * s2, dt * (s3 - s2)];
    std::array::from_fn(|k| a * from[k] + b * leave[k] + c * to[k] + d * arrive[k])
}

/// The keys on both sides of a time, and how far it is from the first to the second.
pub(crate) fn keys_at(times: &[f32], t: f32, interpolation: Interpolation) -> (usize, usize, f32) {
    if times.len() == 1 || t <= times[0] {
        (0, 0, 0.0)
    } else if t >= *times.last().unwrap() {
        let last = times.len() - 1;
        (last, last, 0.0)
    } else {
        let idx = times.partition_point(|&x| x <= t).saturating_sub(1);
        let next = (idx + 1).min(times.len() - 1);
        let dt = times[next] - times[idx];
        let alpha = if interpolation == Interpolation::Step {
            0.0
        } else if dt > 1e-8 {
            ((t - times[idx]) / dt).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (idx, next, alpha)
    }
}

/// One weight of a face at a time.
fn weight_at(times: &[f32], values: &[[f32; 1]], t: f32, interpolation: Interpolation) -> f32 {
    if times.is_empty() {
        return 0.0;
    }
    let (i0, i1, alpha) = keys_at(times, t, interpolation);
    if interpolation == Interpolation::CubicSpline {
        return hermite(values, i0, i1, alpha, times[i1] - times[i0])[0];
    }
    values[i0][0] + (values[i1][0] - values[i0][0]) * alpha
}

fn sample_channel_into(node: &mut ExtractedNode, times: &[f32], vals: &ChannelValues, t: f32, interpolation: Interpolation) {
    if times.is_empty() {
        return;
    }
    let (i0, i1, alpha) = keys_at(times, t, interpolation);
    if interpolation == Interpolation::CubicSpline {
        let dt = times[i1] - times[i0];
        match vals {
            ChannelValues::Translations(v) => node.local_translation = hermite(v, i0, i1, alpha, dt).into(),
            ChannelValues::Rotations(v) => node.local_rotation = Quat::from_array(hermite(v, i0, i1, alpha, dt)).normalize(),
            ChannelValues::Scales(v) => node.local_scale = hermite(v, i0, i1, alpha, dt).into(),
        }
        return;
    }
    match vals {
        ChannelValues::Translations(v) if !v.is_empty() => {
            node.local_translation = Vec3::from(v[i0]).lerp(Vec3::from(v[i1]), alpha);
        }
        ChannelValues::Rotations(v) if !v.is_empty() => {
            let q0 = Quat::from_array(v[i0]).normalize();
            let mut q1 = Quat::from_array(v[i1]).normalize();
            if q0.dot(q1) < 0.0 {
                q1 = -q1;
            }
            node.local_rotation = q0.slerp(q1, alpha).normalize();
        }
        ChannelValues::Scales(v) if !v.is_empty() => {
            node.local_scale = Vec3::from(v[i0]).lerp(Vec3::from(v[i1]), alpha);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_joint_names_are_scoped_and_embedded_buffers_decode() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pair.gltf");
        let doc = serde_json::json!({"asset":{"version":"2.0"},"scenes":[{"nodes":[0,2]}],
          "nodes":[{"name":"A","children":[1]},{"name":"head"},{"name":"B","children":[3]},{"name":"head"}],
          "buffers":[{"byteLength":3,"uri":"data:application/octet-stream;base64,AQID"}]});
        std::fs::write(&path, doc.to_string()).unwrap();
        assert_eq!(load_gltf_with_buffers(&path).unwrap().1[0], [1, 2, 3]);
        for (name, index) in [("A", 1), ("B", 3)] {
            let (skel, mask) = extract_scoped(&path, Some(name)).unwrap();
            assert_eq!(resolve_bones(&skel, &mask, &BTreeMap::new())[&CanonicalBone::Head], index);
        }
    }

    #[test]
    fn generates_profiles_and_passes_fk_on_committed_khronos_rigs() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let pose_json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("docs/spikes/pose.example.json")).unwrap()).unwrap();
        let pose = CanonicalPose::from_s013_json("sit", "Sit", &pose_json).unwrap();

        for rel in ["assets/test/CesiumMan.glb", "assets/test/RiggedFigure.glb"] {
            let p = root.join(rel);
            let skel = extract_skeleton(&p).unwrap();
            let profile = generate_rig_profile(&p, &BTreeMap::new()).unwrap();
            assert!(profile.missing_core_bones.is_empty(), "{rel} missing {:?}", profile.missing_core_bones);
            let report = check_canonical_fk(&skel, &profile, &pose, 2.0).unwrap();
            assert!(report.passed, "{rel} FK failed: max_err={}", report.max_error_deg);
        }
    }
}
