"""Regression checks on the two converted release models."""

import json
import unittest

import numpy as np

from .import_rocketbox import ALIGN_TARGETS, load_asset, world_matrices
from .import_rocketbox_motion import OUT as MODELS
from .rocketbox_profile import ROOT

POSES = ["stand_idle", "stand_talk", "seated", "aim_pistol", "write_pad_knee"]
ACTORS = ["Female", "Male"]


def load_pose(key):
    names = dict(spine="spine", chest="chest", head="head", neck="neck")
    for side in ["left", "right"]:
        for part, name in zip(
            ["UpperArm", "LowerArm", "UpperLeg", "LowerLeg"], ["upper_arm", "forearm", "thigh", "shin"]
        ):
            names[side + part] = name + "." + side[0].upper()
    pose = json.loads((ROOT / f"assets/poses/{key}.json").read_text())
    return dict(id=key, label=key, legacyEuler={names[k]: v for k, v in pose["bones"].items()})


def rotate(doc, values):
    for node in doc["nodes"]:
        if node["name"] not in values:
            continue
        matrix = np.eye(4)
        matrix[:3, 3] = node.pop("translation")
        for axis, angle in enumerate(np.radians(values[node["name"]])):
            a, b = (axis + 1) % 3, (axis + 2) % 3
            rot = np.eye(4)
            rot[a, a] = rot[b, b] = np.cos(angle)
            rot[b, a], rot[a, b] = np.sin(angle), -np.sin(angle)
            matrix = matrix @ rot
        node["matrix"] = matrix.T.flatten().tolist()
    return {doc["nodes"][i]["name"]: m for i, m in world_matrices(doc).items()}


@unittest.skipUnless(
    all((MODELS / f"{actor}_Adult_01.mid.canonical.glb").is_file() for actor in ACTORS),
    "Generate the adult avatars first",
)
class RocketboxTests(unittest.TestCase):
    models = [MODELS / f"{actor}_Adult_01.mid.canonical.glb" for actor in ACTORS]

    def test_isolation(self):
        for model in self.models:
            for bone, parts in [("neck", ["Hand", "Clavicle"]), ("spine", ["Thigh", "Foot"])]:
                doc, _, _ = load_asset(model)
                rest = rotate(doc, {})
                moved = rotate(doc, {bone: [10, 30, -15]})
                self.assertFalse(np.allclose(moved["Bip01 Head"], rest["Bip01 Head"]))
                for part in parts:
                    for side in "LR":
                        name = f"Bip01 {side} {part}"
                        np.testing.assert_allclose(moved[name], rest[name], atol=1e-6)

    def test_limb_directions(self):
        for model in self.models:
            for pose in POSES:
                with self.subTest(model=model.name, pose=pose):
                    doc, _, _ = load_asset(model)
                    angles = load_pose(pose)["legacyEuler"]
                    self.assertTrue(angles)
                    world = rotate(doc, angles)
                    self.assertFalse(angles.keys() - world.keys(), "Unknown control in pose")
                    names = dict(
                        upper_arm="UpperArm",
                        forearm="Forearm",
                        hand="Hand",
                        thigh="Thigh",
                        shin="Calf",
                        foot="Foot",
                    )

                    def pivot(key):
                        part, side = key.split(".")
                        return world[f"Bip01 {side} {names[part]}"][:3, 3]

                    for bone, (child, axis) in ALIGN_TARGETS.items():
                        delta = pivot(child) - pivot(bone)
                        target = world[bone][:3, :3] @ axis
                        np.testing.assert_allclose(delta, target * np.linalg.norm(delta), atol=1e-5)
