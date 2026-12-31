# Verification

## What runs where

| Check | Needs | In CI |
| --- | --- | --- |
| `cargo test --workspace` | Software Vulkan for the pictures | Yes |
| The ten demo scenes with one avatar of this repository | Nothing | Yes, in `cargo test` |
| The same scenes in the real program: missing models, edit, undo, save, restart | Software Vulkan, a built scene-cli | Yes |
| Scenes, scores and clips against the source's files | Python | Yes |
| Generated bodies, faces and clothes | Python | Yes |
| The ten demo scenes with their own avatars and clips | The Rocketbox download | No |
| Lips of the avatars, motion of the clips | The Rocketbox download | No |
| Sheets for a person to look at | The avatars, or generated bodies | No |

Nothing here needs a live editor. No check downloads anything by itself.

## The ten demo scenes

They are the scenes of Il Teatrino at `6309cab`, with its 12 scores unchanged. [demo_scenes.py](../tools/verification/demo_scenes.py) has the table, and `tests/migration` has:

- `scenes`: the scenes as scene-cli opens them
- `demos.json`: the models, clips and checkpoints of each
- `scores`: the scores that the source extracted from its own scenes
- `places`: every joint, face weight and prop at six frames of each scene, as the source's own player put them. `avatars` has the real models, and `stand-in` has one avatar of this repository in place of all actors

Without a download, from the `tools` folder, and with the packages that CI uses, too:

```bash
python3 -m pip install -r import/requirements.txt
```

```bash
python3 -m verification.demos scenes --check
```

```bash
python3 -m unittest verification.test_demos
```

```bash
python3 -m verification.demos replay ../target/demos --stand-in
```

With the avatars, after making the pack as [the import guide](../tools/import/README.md) says:

```bash
python3 -m verification.demos models ../target/demos
```

```bash
python3 -m verification.demos capture ../target/demos
```

```bash
DEMO_MODELS=$PWD/../target/demos/models.json cargo test --locked --workspace --test demos -- --include-ignored
```

`capture` plays each scene over MCP and writes a sheet to `target/demos/sheets`: the clip alone above the same frames with acting.

**One model per actor.** The source plays clips from files of their own. `models` puts the clips that a scene plays into the avatar, with the same keys. "Walk and talk" had a second clip on the right arm there. Clips cannot be layered here ([#3](https://github.com/Israel-Laguan/scene-cli/issues/3)), so `models` makes one clip of the two.

### How close it is

The largest difference to the source over all joints, weights and props at all 60 checkpoints:

| | Place | Turn (part of a quaternion) | Face weight |
| --- | --- | --- | --- |
| One avatar for all, usually | 0.01 mm | 0.00001 | 0.00001 |
| "A baton in both hands", "Pick up a phone and read" | 4.5 mm | 0.012 | 0.00001 |
| "One looks away and back" | 0.01 mm | 0.0007 | 0.008 |
| Own avatars, usually | 0.06 mm | 0.00008 | 0.0003 |
| "Good news turns bad", "React to a message" | 1.4 mm | 0.0034 | 0.032 |
| "Silent talking in close-up" | 0.06 mm | 0.0002 | 0.0009 |

- **4.5 mm at an elbow:** the arm is straight at that frame. This solver stops 0.1 mm before the full length and the source 1 µm before. The hand is at the same place.
- **0.008 of a look up or down:** two eyes at the same height look at each other, and a rounding error decides which shape gets the rest.
- **1.4 mm at the head:** a mistake in the source. It leaves out turns of the head below about half a degree, because it compares them with a turn from a compressed clip that is not quite of length 1. With that comparison corrected in a copy of the source, these two scenes are within 0.06 mm. scene-cli does not leave them out.
- **0.06 mm:** turns in the packed clips are up to 0.00006 longer or shorter than 1. The source stretches bones by that, and scene-cli does not.

The pictures were compared by eye with [those of the source](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/docs/images/acting-demos.jpg). They show the same poses, looks, props and framing. The sheets of the source are not in its repository, so there is no comparison by pixel.

### Record the source again

Give `source` a clone of its own, because it adds a file there. It needs what Bevy needs to build on Linux, such as `libasound2-dev` and `libudev-dev`.

```bash
git clone https://github.com/Israel-Laguan/il_teatrino ../target/il_teatrino && git -C ../target/il_teatrino checkout 6309cab4e6bf47d47ec596f73392b9c1f7658693
```

```bash
python3 -m verification.demos source ../target/demos --checkout ../target/il_teatrino
```

[source_player.rs](../tools/verification/source_player.rs) goes into that checkout, because the systems it plays are private there. scene-cli never builds it.

## The older scores

`old_scores.json` has scores of versions 1 to 3. `source_scores.rs` and `source_grips.rs` in `ragatta-runtime` play them against what the source wrote, in CI.

## Reference only

These stay in Il Teatrino. They describe experiments or drive its editor, and nothing here depends on them:

- the Rocketbox and silent acting experiments, with their timings and videos
- the prototypes of the palm grip and the two-handed grip, which became the solver in `ragatta-core`
- crowds, tutorials and lifecycles in the live editor
