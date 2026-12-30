"""Bake a static, explicitly mapped skin onto the fixed v1 skeleton."""

import math
from pathlib import Path

import numpy as np

from .gltf import (
    ALIGN_TARGETS,
    CANON_JOINTS,
    load_asset,
    node_mat,
    pad4,
    read_accessor,
    resource,
    rot_arc,
    write_glb,
)

CANON_INDEX = {n: i for i, (n, _, _) in enumerate(CANON_JOINTS)}
CANON_POS = {n: np.array(p, dtype=np.float64) for n, _, p in CANON_JOINTS}


def retarget_multi(
    src_path: Path, out_path: Path, mesh_name: str, bone_map: dict, mesh_indices=None, extras_tag=None
):
    gltf, bin_blob, base_dir = load_asset(src_path)
    if out_path.exists():
        raise FileExistsError(out_path)
    if len(gltf["skins"]) != 1 or any(len(m["primitives"]) != 1 for m in gltf["meshes"]):
        raise ValueError("Expected one shared skin and one primitive per mesh")
    if gltf.get("animations"):
        raise ValueError("Use the Rust canonicalizer to retain animation")
    nodes = gltf["nodes"]
    skin = gltf["skins"][0]
    if mesh_indices is None:
        mesh_indices = list(range(len(gltf["meshes"])))

    parent = {}
    for i, n in enumerate(nodes):
        for c in n.get("children", []):
            parent[c] = i
    world = {}

    def walk(i, pm):
        wm = pm @ node_mat(nodes[i])
        world[i] = wm
        for c in nodes[i].get("children", []):
            walk(c, wm)

    for r in gltf["scenes"][0]["nodes"]:
        walk(r, np.eye(4, dtype=np.float64))

    joint_nodes = skin["joints"]
    j_to_canon = {}
    src_canon_pos = {}
    for j_idx, n_idx in enumerate(joint_nodes):
        cur = n_idx
        mapped = None
        while cur is not None:
            name = nodes[cur].get("name", "")
            if name in bone_map:
                mapped = bone_map[name]
                break
            cur = parent.get(cur)
        j_to_canon[j_idx] = mapped or "pelvis"
        raw_name = nodes[n_idx].get("name", "")
        if raw_name in bone_map:
            cname = bone_map[raw_name]
            if cname not in src_canon_pos:
                src_canon_pos[cname] = world[n_idx][:3, 3].copy()

    ibms_src = read_accessor(gltf, bin_blob, skin["inverseBindMatrices"]).reshape(-1, 4, 4)
    skin_mats = np.array(
        [world[n_idx] @ ibms_src[j].T for j, n_idx in enumerate(joint_nodes)], dtype=np.float64
    )

    # First pass: compute global bounding box across all meshes for consistent scale/origin
    all_v_min_y, all_v_max_y = float("inf"), float("-inf")
    left_vec = src_canon_pos["upper_arm.L"] - src_canon_pos["upper_arm.R"]
    yaw = math.atan2(left_vec[2], left_vec[0])
    cy, sy = math.cos(yaw), math.sin(yaw)
    R_y = np.array([[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]], dtype=np.float64)
    p_rot = {k: R_y @ v for k, v in src_canon_pos.items()}

    raw_prims = []
    for mi in range(len(gltf["meshes"])):
        prim = gltf["meshes"][mi]["primitives"][0]
        pos_src = read_accessor(gltf, bin_blob, prim["attributes"]["POSITION"]).astype(np.float64)
        norm_src = read_accessor(gltf, bin_blob, prim["attributes"]["NORMAL"]).astype(np.float64)
        j0 = read_accessor(gltf, bin_blob, prim["attributes"]["JOINTS_0"]).astype(np.int32)
        w0 = read_accessor(gltf, bin_blob, prim["attributes"]["WEIGHTS_0"]).astype(np.float64)
        w0 = w0 / np.maximum(w0.sum(axis=1, keepdims=True), 1e-8)
        pos_h = np.hstack([pos_src, np.ones((len(pos_src), 1), dtype=np.float64)])
        V_w = np.zeros_like(pos_src)
        N_w = np.zeros_like(norm_src)
        for k in range(4):
            wk = w0[:, k : k + 1]
            mk = skin_mats[j0[:, k]]
            V_w += wk * np.einsum("nij,nj->ni", mk[:, :3, :], pos_h)
            N_w += wk * np.einsum("nij,nj->ni", mk[:, :3, :3], norm_src)
        V_r = (R_y @ V_w.T).T
        N_r = (R_y @ N_w.T).T
        N_r /= np.maximum(np.linalg.norm(N_r, axis=1, keepdims=True), 1e-8)
        all_v_min_y = min(all_v_min_y, float(V_r[:, 1].min()))
        all_v_max_y = max(all_v_max_y, float(V_r[:, 1].max()))
        if mi in mesh_indices:
            uv = (
                read_accessor(gltf, bin_blob, prim["attributes"]["TEXCOORD_0"]).astype(np.float32)
                if "TEXCOORD_0" in prim["attributes"]
                else None
            )
            tan = (
                read_accessor(gltf, bin_blob, prim["attributes"]["TANGENT"]).astype(np.float64)
                if "TANGENT" in prim["attributes"]
                else None
            )
            idx = read_accessor(gltf, bin_blob, prim["indices"]).astype(np.uint32)
            raw_prims.append((V_r, N_r, j0, w0, uv, tan, idx, prim.get("material")))

    scale = 1.72 / max(all_v_max_y - all_v_min_y, 1e-5)
    pelvis_xz = np.array([p_rot["pelvis"][0], all_v_min_y, p_rot["pelvis"][2]], dtype=np.float64)
    p_norm = {k: (v - pelvis_xz) * scale for k, v in p_rot.items()}

    # Per-bone T-pose & origin alignment (hands inherit forearm rotation to avoid wrist kink)
    M_bake, R_align = {}, {}
    for cname, _, _ in CANON_JOINTS:
        if cname in ALIGN_TARGETS:
            child_name, target_dir = ALIGN_TARGETS[cname]
            R_b = (
                rot_arc(p_norm[child_name] - p_norm[cname], target_dir) if child_name in p_norm else np.eye(3)
            )
        elif cname == "hand.L":
            R_b = R_align["forearm.L"]
        elif cname == "hand.R":
            R_b = R_align["forearm.R"]
        else:
            R_b = np.eye(3)
        R_align[cname] = R_b
        M = np.eye(4, dtype=np.float64)
        M[:3, :3] = R_b
        M[:3, 3] = CANON_POS[cname] - R_b @ p_norm.get(cname, CANON_POS[cname])
        M_bake[cname] = M

    # Build canonical IBMs (chunk 0)
    ibms = np.zeros((len(CANON_JOINTS), 4, 4), dtype=np.float32)
    for i, (name, _, _) in enumerate(CANON_JOINTS):
        m = np.eye(4, dtype=np.float32)
        m[3, :3] = -CANON_POS[name].astype(np.float32)
        ibms[i] = m
    chunks = [ibms.tobytes()]
    accessors = [{"bufferView": 0, "componentType": 5126, "count": len(CANON_JOINTS), "type": "MAT4"}]

    out_prims = []
    total_verts = 0
    for V_r, N_r, j0, w0, uv, tan, idx, mat_idx in raw_prims:
        V_n = (V_r - pelvis_xz) * scale
        nv = len(V_n)
        total_verts += nv
        V_f = np.zeros((nv, 3), dtype=np.float64)
        N_f = np.zeros((nv, 3), dtype=np.float64)
        T_f = np.zeros((nv, 3), dtype=np.float64) if tan is not None else None
        new_j = np.zeros((nv, 4), dtype=np.uint16)
        new_w = np.zeros((nv, 4), dtype=np.float32)
        vn_h = np.hstack([V_n, np.ones((nv, 1), dtype=np.float64)])
        T_r = None
        if tan is not None:
            tangent = np.zeros_like(tan[:, :3])
            for k in range(4):
                linear = skin_mats[j0[:, k], :3, :3]
                tangent += w0[:, k : k + 1] * np.einsum("nij,nj->ni", linear, tan[:, :3])
            T_r = (R_y @ tangent.T).T

        for i in range(nv):
            acc_w = {}
            for k in range(4):
                wk = float(w0[i, k])
                if wk <= 1e-6:
                    continue
                cn = j_to_canon[int(j0[i, k])]
                acc_w[cn] = acc_w.get(cn, 0.0) + wk
            top4 = sorted(acc_w.items(), key=lambda kv: -kv[1])[:4]
            tot = sum(v for _, v in top4) or 1.0
            for slot, (cn, wk) in enumerate(top4):
                wn = wk / tot
                new_j[i, slot] = CANON_INDEX[cn]
                new_w[i, slot] = wn
                V_f[i] += wn * (M_bake[cn][:3, :] @ vn_h[i])
                N_f[i] += wn * (R_align[cn] @ N_r[i])
                if T_f is not None:
                    T_f[i] += wn * (R_align[cn] @ T_r[i])
        N_f /= np.maximum(np.linalg.norm(N_f, axis=1, keepdims=True), 1e-8)

        vf32, nf32 = V_f.astype(np.float32), N_f.astype(np.float32)
        attrs = {}
        for attr_name, arr, ct, ty, mm in [
            ("POSITION", vf32, 5126, "VEC3", True),
            ("NORMAL", nf32, 5126, "VEC3", False),
            ("JOINTS_0", new_j, 5123, "VEC4", False),
            ("WEIGHTS_0", new_w, 5126, "VEC4", False),
        ]:
            bv_idx = len(chunks)
            chunks.append(arr.tobytes())
            acc = {"bufferView": bv_idx, "componentType": ct, "count": nv, "type": ty}
            if mm:
                acc["min"] = arr.min(axis=0).tolist()
                acc["max"] = arr.max(axis=0).tolist()
            attrs[attr_name] = len(accessors)
            accessors.append(acc)

        if uv is not None:
            bv_idx = len(chunks)
            chunks.append(uv.tobytes())
            attrs["TEXCOORD_0"] = len(accessors)
            accessors.append({"bufferView": bv_idx, "componentType": 5126, "count": nv, "type": "VEC2"})
        if T_f is not None:
            T_f /= np.maximum(np.linalg.norm(T_f, axis=1, keepdims=True), 1e-8)
            tf32 = np.hstack([T_f, tan[:, 3:4]]).astype(np.float32)
            bv_idx = len(chunks)
            chunks.append(tf32.tobytes())
            attrs["TANGENT"] = len(accessors)
            accessors.append({"bufferView": bv_idx, "componentType": 5126, "count": nv, "type": "VEC4"})

        bv_idx = len(chunks)
        chunks.append(idx.astype(np.uint32).tobytes())
        idx_acc = len(accessors)
        accessors.append({"bufferView": bv_idx, "componentType": 5125, "count": len(idx), "type": "SCALAR"})
        out_prims.append({"attributes": attrs, "indices": idx_acc})
        if mat_idx is not None:
            out_prims[-1]["material"] = mat_idx

    # Embed images
    images_out = []
    for img in gltf.get("images", []):
        if "bufferView" in img:
            bv = gltf["bufferViews"][img["bufferView"]]
            raw = bin_blob[bv.get("byteOffset", 0) : bv.get("byteOffset", 0) + bv["byteLength"]]
            mime = img["mimeType"]
        else:
            raw = resource(base_dir, img["uri"])
            mime = "image/jpeg" if img["uri"].lower().endswith((".jpg", ".jpeg")) else "image/png"
        bv_idx = len(chunks)
        chunks.append(raw)
        images_out.append({"bufferView": bv_idx, "mimeType": mime})

    views, off = [], 0
    for c in chunks:
        views.append({"buffer": 0, "byteOffset": off, "byteLength": len(c)})
        off += len(pad4(c))
    out_blob = b"".join(pad4(c) for c in chunks)

    children_map = {i: [] for i in range(len(CANON_JOINTS))}
    for i, (_, pname, _) in enumerate(CANON_JOINTS):
        if pname is not None:
            children_map[CANON_INDEX[pname]].append(i)
    out_nodes = []
    for i, (name, pname, pos) in enumerate(CANON_JOINTS):
        p_pos = CANON_POS[pname] if pname else np.zeros(3)
        node = {
            "name": name,
            "translation": (np.array(pos) - p_pos).tolist(),
            "rotation": [0, 0, 0, 1],
            "scale": [1, 1, 1],
        }
        if children_map[i]:
            node["children"] = children_map[i]
        out_nodes.append(node)

    if extras_tag is None:
        extras_tag = {
            "schema": 1,
            "kind": "canonical_humanoid",
            "skeleton": "il_teatrino_humanoid_v1",
            "rest_pose": "t_pose",
            "units": "meters",
            "facing": "+Z",
            "hip_height_m": 0.92,
            "head_size_m": 0.22,
            "bone_naming": "crosswalk",
            "slots": ["top", "bottom"],
            "sockets": {
                "hand_r": {
                    "joint": "hand.R",
                    "offset_m": [0.0, 0.0, 0.04],
                    "rot_deg": [0.0, 0.0, 0.0],
                    "offset_mode": "boneLength",
                }
            },
            "body_mask_groups": ["torso", "upper_arms", "lower_arms", "upper_legs", "lower_legs", "feet"],
        }
    arm_idx, mesh_idx = len(CANON_JOINTS), len(CANON_JOINTS) + 1
    out_nodes.append({"name": "Armature", "children": [0, mesh_idx], "extras": {"il_teatrino": extras_tag}})
    out_nodes.append({"name": mesh_name, "mesh": 0, "skin": 0})

    out_gltf = {
        "asset": {"version": "2.0", "generator": "scene-cli retarget"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [arm_idx], "extras": {"il_teatrino": extras_tag}}],
        "nodes": out_nodes,
        "skins": [
            {
                "name": "il_teatrino_humanoid_v1",
                "inverseBindMatrices": 0,
                "skeleton": 0,
                "joints": list(range(len(CANON_JOINTS))),
            }
        ],
        "materials": gltf.get("materials", []),
        "meshes": [{"name": mesh_name, "primitives": out_prims}],
        "buffers": [{"byteLength": len(out_blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    if images_out:
        out_gltf["images"] = images_out
        out_gltf["textures"] = gltf.get("textures", [])
        if gltf.get("samplers"):
            out_gltf["samplers"] = gltf["samplers"]

    write_glb(out_path, out_gltf, out_blob)
    print(f"Wrote {out_path.name}: prims={len(out_prims)}, verts={total_verts}, textures={len(images_out)}")
