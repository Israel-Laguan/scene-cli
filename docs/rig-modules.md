# Parts of a rig

The [canonical rig](canonical-rig.md) has 17 controls. A model can have more: hands with fingers, feet with toes, a face, eyes, a jaw, tails, wings, more limbs, and places for equipment. `plan_rig` looks for them and says what the file proves. An import can then write that into a copy of the model.

**The plain import has not changed.** `import_asset` without `rig` takes any model as it is.

```bash
scene-cli rig dragon.glb
```

```text
plan 87b90d49939621ae, ready
  body         supported   offers poses, sharedClips: 17 of 17 controls, by Mixamo
  hand.L       approximate offers wrist: no finger joints, so things can only be attached to the wrist
  tail.0       supported   offers chain: 4 joints, found by its name
  a garment for `bottom` needs an opening for the tail
```

`scene-cli rig dragon.glb --plan 87b90d49939621ae --out-dir made` writes the copy. Over MCP, `plan_rig` returns the same as JSON, and `import_asset` with `"rig": {"plan_id": "…", "options": {…}}` imports the copy.

- **A plan is for one file, one set of options and one version of this program.** If any of them changed, its id is refused with 409.
- **The source is never changed.** The copy is written, read again and compared: every vertex at rest and with each face shape within 0.1 mm, every vertex at and between all keys of the clips within 0.5 mm, and the same names and weights of face shapes, skin weights, materials and pictures. Otherwise nothing is imported. The controls rest in a T pose, so arms and legs that it straightened are bent back for the comparison.
- **A model that rests in a frame of an animation** gets the bind pose of its skins back, and `body` in the plan says for how many joints. Sketchfab exports many models like that. Clips that leave such a joint alone get its old place as a key. They are compared with the file as it is, within the same 0.5 mm. Only the rest pose is compared with the source in its bind pose, and the pose that the file rested in is not kept.
- A humanoid without a tag gets the 17 controls, as with [`canonicalize`](../crates/model-tools/README.md), and metres.
- The same plan always gives the same bytes.

## What the words mean

| Status | Meaning |
| --- | --- |
| `supported` | The file proves everything under `offers` |
| `approximate` | A part of it is there. `offers` says which |
| `missing` | The file has nothing that works |
| `ambiguous` | It could be several things. Somebody has to choose |
| `off` | Turned off by the options |

**A joint alone is nothing.** Finger joints that no vertex follows are not fingers, whatever they are called. The hand then offers `wrist` only, as that of a model without fingers. An option can turn a part off, but never on if the file does not have it.

| Module | Offers |
| --- | --- |
| `hand.L`, `hand.R` | `wrist`, `fingers`, and `adaptiveGrip` with five chains that move skin |
| `foot.L`, `foot.R` | `ankle`, `toes` |
| `face`, `eyes`, `jaw` | `visemes`, `shapes`, `joints`, `gaze`, `open` |
| `tail.0`, `wing.L.0`, `limb.R.0`, `appendage.0` | `chain` |

Joints are found by the tag of the file, by names of known rigs, by words such as `wing` and `tail`, and by their weights. A side comes from the name, or else from the place.

## Move a chain

After an import with a plan, each joint of a chain has a name of its own: `wing.L.0.1` is the second joint of the first left wing. Poses, keys and sockets take it like the name of any other joint:

```json
{"id": "DRAGON", "pose_id": "wings_up", "pose": {"bone_overrides": {"wing.L.0.0": [0, 0, 40], "wing.R.0.0": [0, 0, -40]}}}
```

`limitDeg` says how far a joint should turn from its rest. Poses are not held to it. Nothing here makes a wing fly or cloth swing, and scores and grips use the two arms of the body only.

## Options

```json
{
  "body": {"chest": "Spine2"},
  "modules": {
    "tail.0": {"kind": "tail", "joints": ["Bone.012", "Bone.013", "#47"], "limitDeg": 30},
    "wing.R.0": {"enabled": false},
    "limb.L.0": {"attachTo": "body"}
  },
  "equipment": {"back": {"enabled": true, "clearanceM": 0.12}},
  "calibration": "hunched"
}
```

- Nodes go by their name, or as `#47` if two share one.
- `modules` can add a chain with `kind` and `joints`, or say what an `appendage` is. Other parts keep their numbers. If a list takes the number of another part, that part gets the next one, and its evidence says so.
- `attachTo` says which part a chain belongs to. It moves nothing, so a wing that hangs on nothing still needs its repair.
- `joint` and `offsetM` of `equipment` replace those of a socket that is there already.
- `calibration` is `standard`, `compact`, `massive` or `hunched`. It is measured from the length of the legs, the width of the shoulders, the size of the head and the lean of the back, and an option replaces it. It is kept for programs that need it, and changes no geometry.
- `controls` in the plan lists every option as a checkbox, slider or choice, with its value and range, and why one cannot be used.

## What stops a plan

| | What to do |
| --- | --- |
| Two parts use the same joint | Give each its own, or turn one off |
| Several joints of a part share a name, so that a pose cannot tell them apart | Rename them in the source |
| Bind matrices that are missing or cannot be inverted | Export the model again in its bind pose |
| Joints away from the bind pose, and skins that disagree about it, have no bind matrices, give another size, or belong to meshes at different places. Or one of the 17 joints moves no skin, so that nothing says where it belongs. `body` then offers nothing and says which | Export the model in its bind pose |
| Parts that hang on each other | Take one `attachTo` away |
| A backpack on `back` where wings start | Turn one of them off |
| An option for something that is not in the file | Repair the model |

A garment for `bottom` does not fit over a tail, and one for `top` not over wings. `fit_garments` refuses it, unless the tag of the garment says that it is open there: `"openings": ["tail"]` for `bottom` over a tail, and `"openings": ["wing"]` for `top` over wings. A `full` garment needs one for each of the two that the body has. A thing in a socket is hard and moves with one joint. Cloth that bends is a garment, and needs the joints of the body.

**`repairs`** lists what no option can fix, with the checks that failed, what may be changed, and how far the rest may move. `route` is `mapping`, `attachment` or `manual`. [Repair a rig](rig-repair.md) says what happens next.

## In the file

The plan is stored as `modules` in the `extras.il_teatrino` tag of the scene, with version 1. Older programs read the rest of the tag as before. A model without all 17 controls gets the kind `modular_character`, which they ignore. Each part has its nodes with index, name and path, the rest transform, lengths, weights, limits, shapes, evidence and checks. Another version is refused instead of guessed at.

Extensions that this program cannot read back are refused, see [the model tools](../crates/model-tools/README.md). Compressed input is unpacked. Rigid parts without a skin are not looked for as modules.

## Checked with

CI uses the creatures in `tests/assets/models/creatures`: an ogre without fingers, one with empty finger joints, one with wings, one whose wing hangs on nothing, and one with a tail. `python3 -m generators.creatures`, run in `tools`, makes them, and they are CC0-1.0. The mannequin and the Rocketbox avatar of this repository are derived and compared too.

With your own models, compare `scene-cli rig MODEL` with what you see in it. Models that are downloaded stay out of Git.
