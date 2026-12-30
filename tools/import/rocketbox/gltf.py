"""Binary glTF helpers for the release archives and shared motion libraries."""

import json
import struct
from pathlib import Path
from urllib.parse import unquote

import numpy as np

CANON_JOINTS = [
    ("pelvis", None, [0.0, 0.92, 0.0]),
    ("spine", "pelvis", [0.0, 1.07, 0.0]),
    ("chest", "spine", [0.0, 1.25, 0.0]),
    ("neck", "chest", [0.0, 1.44, 0.0]),
    ("head", "neck", [0.0, 1.54, 0.0]),
    ("upper_arm.L", "chest", [0.18, 1.40, 0.0]),
    ("forearm.L", "upper_arm.L", [0.46, 1.40, 0.0]),
    ("hand.L", "forearm.L", [0.71, 1.40, 0.0]),
    ("upper_arm.R", "chest", [-0.18, 1.40, 0.0]),
    ("forearm.R", "upper_arm.R", [-0.46, 1.40, 0.0]),
    ("hand.R", "forearm.R", [-0.71, 1.40, 0.0]),
    ("thigh.L", "pelvis", [0.10, 0.90, 0.0]),
    ("shin.L", "thigh.L", [0.10, 0.48, 0.0]),
    ("foot.L", "shin.L", [0.10, 0.06, 0.0]),
    ("thigh.R", "pelvis", [-0.10, 0.90, 0.0]),
    ("shin.R", "thigh.R", [-0.10, 0.48, 0.0]),
    ("foot.R", "shin.R", [-0.10, 0.06, 0.0]),
]
ALIGN_TARGETS = {
    "upper_arm.L": ("forearm.L", np.array([1.0, 0.0, 0.0])),
    "forearm.L": ("hand.L", np.array([1.0, 0.0, 0.0])),
    "upper_arm.R": ("forearm.R", np.array([-1.0, 0.0, 0.0])),
    "forearm.R": ("hand.R", np.array([-1.0, 0.0, 0.0])),
    "thigh.L": ("shin.L", np.array([0.0, -1.0, 0.0])),
    "shin.L": ("foot.L", np.array([0.0, -1.0, 0.0])),
    "thigh.R": ("shin.R", np.array([0.0, -1.0, 0.0])),
    "shin.R": ("foot.R", np.array([0.0, -1.0, 0.0])),
}

COMP_DTYPE = {
    5120: np.int8,
    5121: np.uint8,
    5122: np.int16,
    5123: np.uint16,
    5125: np.uint32,
    5126: np.float32,
}
TYPE_COUNT = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def resource(folder, uri):
    path = (folder / unquote(uri)).resolve()
    if not path.is_relative_to(folder.resolve()):
        raise ValueError(f"Resource outside model directory: {uri}")
    return path.read_bytes()


def load_asset(path: Path):
    if path.suffix.lower() == ".glb":
        data = path.read_bytes()
        magic, version, _ = struct.unpack_from("<III", data, 0)
        if magic != 0x46546C67 or version != 2:
            raise ValueError(f"Invalid GLB: {path}")
        offset, gltf, bin_blob = 12, None, b""
        while offset < len(data):
            clen, ctype = struct.unpack_from("<II", data, offset)
            chunk = data[offset + 8 : offset + 8 + clen]
            if ctype == 0x4E4F534A:
                gltf = json.loads(chunk.decode("utf-8"))
            elif ctype == 0x004E4942:
                bin_blob = chunk
            offset += 8 + clen
        return gltf, bin_blob, path.parent
    gltf = json.loads(path.read_text())
    if len(gltf["buffers"]) != 1:
        raise ValueError("Expected one external buffer")
    return gltf, resource(path.parent, gltf["buffers"][0]["uri"]), path.parent


def read_accessor(gltf, bin_blob, idx):
    acc = gltf["accessors"][idx]
    count = acc["count"]
    width = TYPE_COUNT[acc["type"]]
    dtype = np.dtype(COMP_DTYPE[acc["componentType"]])

    def read(spec, rows, columns, dt):
        view = gltf["bufferViews"][spec["bufferView"]]
        start = view.get("byteOffset", 0)
        data = memoryview(bin_blob)[start : start + view["byteLength"]]
        stride = view.get("byteStride", dt.itemsize * columns)
        return np.ndarray(
            (rows, columns), dtype=dt, buffer=data, offset=spec.get("byteOffset", 0),
            strides=(stride, dt.itemsize),
        ).copy()

    out = read(acc, count, width, dtype) if "bufferView" in acc else np.zeros((count, width), dtype)
    if "sparse" in acc:
        sparse = acc["sparse"]
        indices = sparse["indices"]
        if indices["componentType"] not in (5121, 5123, 5125):
            raise ValueError("Invalid sparse index type")
        ids = read(indices, sparse["count"], 1, np.dtype(COMP_DTYPE[indices["componentType"]]))[:, 0]
        if np.any(ids >= count) or np.any(ids[1:] <= ids[:-1]):
            raise ValueError("Invalid sparse indices")
        out[ids] = read(sparse["values"], sparse["count"], width, dtype)
    if acc.get("normalized"):
        out = np.maximum(out.astype(np.float32) / float(np.iinfo(dtype).max), -1)
    return out if width > 1 else out[:, 0]


def node_mat(node):
    if "matrix" in node:
        return np.array(node["matrix"], dtype=np.float64).reshape(4, 4).T
    t = np.array(node.get("translation", [0.0, 0.0, 0.0]), dtype=np.float64)
    q = np.array(node.get("rotation", [0.0, 0.0, 0.0, 1.0]), dtype=np.float64)
    s = np.array(node.get("scale", [1.0, 1.0, 1.0]), dtype=np.float64)
    x, y, z, w = q
    R = np.array(
        [
            [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
            [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
            [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
        ]
    )
    M = np.eye(4, dtype=np.float64)
    M[:3, :3] = R * s[None, :]
    M[:3, 3] = t
    return M


def rot_arc(a, b):
    a = a / (np.linalg.norm(a) + 1e-12)
    b = b / (np.linalg.norm(b) + 1e-12)
    d = float(np.clip(np.dot(a, b), -1.0, 1.0))
    if d > 1.0 - 1e-6:
        return np.eye(3, dtype=np.float64)
    if d < -1.0 + 1e-6:
        ortho = np.array([0.0, 0.0, 1.0]) if abs(a[2]) < 0.9 else np.array([1.0, 0.0, 0.0])
        v = np.cross(a, ortho)
        v /= np.linalg.norm(v)
        return -np.eye(3) + 2.0 * np.outer(v, v)
    v = np.cross(a, b)
    vx = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]], dtype=np.float64)
    return np.eye(3) + vx + (vx @ vx) / (1.0 + d)


def pad4(b: bytes) -> bytes:
    rem = len(b) % 4
    return b + (b"\x00" * (4 - rem) if rem else b"")


def write_glb(path: Path, gltf: dict, bin_blob: bytes):
    jb = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
    while len(jb) % 4 != 0:
        jb += b" "
    bb = pad4(bin_blob)
    total = 12 + 8 + len(jb) + 8 + len(bb)
    out = (
        struct.pack("<III", 0x46546C67, 2, total)
        + struct.pack("<II", len(jb), 0x4E4F534A)
        + jb
        + struct.pack("<II", len(bb), 0x004E4942)
        + bb
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(out)
