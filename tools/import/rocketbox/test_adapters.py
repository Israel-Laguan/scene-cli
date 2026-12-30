"""Exercise the CMU frame convention and the fixed v1 skin without downloads."""

import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import numpy as np

from .gltf import CANON_JOINTS, load_asset, read_accessor
from .import_cmu import BONES, sample
from .retarget import retarget_multi
from .rocketbox_pack import textures
from .rocketbox_profile import ROOT


def sampler_output(calibration_shift=0):
    # ufbx writes basis columns and translation for rest, calibration, and two samples.
    lines = ["0.1 2"]
    for offset in (0, calibration_shift, 1, 1.46):
        for key, _, (x, y, z) in CANON_JOINTS:
            lines.append(f"{BONES[key]} 1 0 0 0 1 0 0 0 1 {x} {y} {z + offset}")
    return "\n".join(lines)


class AdapterTests(unittest.TestCase):
    def test_cmu_removes_calibration_and_scales_travel_by_rest_hip_height(self):
        with patch("subprocess.check_output", return_value=sampler_output()):
            times, rotations, travel, _ = sample("sampler", "walk.fbx")
        np.testing.assert_allclose(times, [0, 0.05])
        np.testing.assert_allclose(travel, [[0, 0, 0], [0, 0, 0.5]])
        self.assertEqual(set(rotations), set(BONES))
        for matrices in rotations.values():
            np.testing.assert_allclose(matrices, [np.eye(3), np.eye(3)], atol=1e-7)

    def test_cmu_rejects_unexpected_start(self):
        with patch("subprocess.check_output", return_value=sampler_output(3)):
            with self.assertRaisesRegex(ValueError, "calibration"):
                sample("sampler", "walk.fbx")

    def test_cmu_rejects_duplicate_bones(self):
        ambiguous = sampler_output().replace("abdomen ", "hip ")
        with patch("subprocess.check_output", return_value=ambiguous):
            with self.assertRaisesRegex(ValueError, "exactly one CMU bone named hip"):
                sample("sampler", "walk.fbx")

    def test_bake_selected_meshes_onto_fixed_skeleton(self):
        source = ROOT / "tests/assets/models/canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb"
        mapping = {key: key for key, _, _ in CANON_JOINTS}
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "body.glb"
            retarget_multi(source, path, "body", mapping, mesh_indices=[0, 1])
            doc, blob, _ = load_asset(path)
            self.assertEqual([doc["nodes"][i]["name"] for i in doc["skins"][0]["joints"]], list(mapping))
            primitives = doc["meshes"][0]["primitives"]
            self.assertEqual(len(primitives), 2)
            for part in primitives:
                weights = read_accessor(doc, blob, part["attributes"]["WEIGHTS_0"])
                np.testing.assert_allclose(weights.sum(axis=1), 1, atol=1e-6)


class AccessorTests(unittest.TestCase):
    def test_sparse_normalized_uvs(self):
        doc = {
            "bufferViews": [{"byteLength": 1}, {"byteOffset": 1, "byteLength": 2}],
            "accessors": [{
                "count": 2, "type": "VEC2", "componentType": 5121, "normalized": True,
                "sparse": {
                    "count": 1, "indices": {"bufferView": 0, "componentType": 5121},
                    "values": {"bufferView": 1},
                },
            }],
        }
        uv = read_accessor(doc, bytes([1, 255, 51]), 0)
        np.testing.assert_allclose(uv, [[0, 0], [1, 0.2]])


class TextureTests(unittest.TestCase):
    def test_rebuild_replaces_corrupt_texture(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)

            def rebuild():
                doc = {"materials": [], "images": [{"bufferView": 0, "mimeType": "image/png"}]}
                textures(doc, [b"original"], root, root, None)
                return root / doc["images"][0]["uri"]

            target = rebuild()
            target.write_bytes(b"truncated")
            self.assertEqual(rebuild(), target)
            self.assertEqual(target.read_bytes(), b"original")
