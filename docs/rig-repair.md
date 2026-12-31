# Repair a rig

[`plan_rig`](rig-modules.md) lists under `repairs` what no option can fix. A repair works on a copy, makes one approved change, and is compared with the source before anything is imported.

**Blender is optional.** Import, playback, pictures and the browser work without it. No repair ever changes the source, and a model without a repair request never gets to a repair program.

## The steps

1. `start_rig_repair` with the path, the `plan_id` and the module. It copies the model into a folder of its own below the blob directory and proposes one of three:
   - **`options`**: naming a joint is enough. Use them with `plan_rig`. No file has to be repaired.
   - **`changes`**: a repair program can do it.
   - **`steps`** only: somebody has to model or weight something. Skin weights, finger chains and speech shapes always go this way.
2. `run_rig_repair` with the changes that you approve. It returns `report`, `previews` before and after, and a `code` if the result passed.
3. Look at both. `finish_rig_repair` with `import` and the `code` registers the repaired model, and with `discard` it removes the folder. A job that still runs is stopped.

Today there is one change: `{"op": "attach", "joint": "Wing_L_1", "parent": "Spine1"}` hangs the first joint of a module on a joint of the body and leaves it where it is. You can choose another parent than the proposed one.

## Set up Blender

The person who starts the server chooses the program. No tool can set or change it, and none takes code to run.

```bash
scene-cli mcp --repair-command "blender --background --factory-startup --disable-autoexec --python-exit-code 1 --python /path/to/tools/repair/blender_adapter.py --"
```

The command is split at spaces, so put a small script around paths with spaces. `--repair-timeout` is 120 seconds unless you set it. The `bpy` package of the Blender Foundation works too. It needs Python 3.11:

```bash
python3.11 -m venv blender && blender/bin/pip install "bpy==4.5.*" "numpy<2"
```

```bash
scene-cli mcp --repair-command "$PWD/blender/bin/python $PWD/tools/repair/blender_adapter.py"
```

Both paths have to start at `/`, because the program starts in the folder of the job.

The adapter refuses anything but Blender 4.5. Each run starts a new Blender with factory settings, so your open files and preferences are not touched, and scripts in files do not run.

## What a repair program gets

It is started in the folder of the job with `job.json` as its last argument, and with an environment of `PATH`, `LANG`, `LD_LIBRARY_PATH` and a `HOME` in that folder. It reads `source.glb`, makes the `changes` and writes `repaired.glb`. `before.png`, `after.png` and `adapter.json` are optional. After the time limit it is ended, with every process that it started.

The program itself is trusted: nothing stops it from writing elsewhere, so choose one that you know. What it returns is not trusted. A link, a changed source and a file that cannot be read are refused.

## What is compared

The repaired file goes through the same reader and the same checks as an import. Nodes and vertices are found by name, place and weights, because another program numbers them in its own way.

| | |
| --- | --- |
| The module | Passes every check that failed before |
| All other modules | Offer the same as before, and none is new |
| Joints | The same names, parents, places and axes, within 0.2 mm. Only the approved joint has another parent |
| Vertices | The same places within 0.1 mm, the same weights, and moved by every face shape in the same way |
| Faces | The same triangles with the same way around, texture coordinates, vertex colours, and normals within 3 degrees |
| Clips | The same names and lengths. At every key of either file and between them, everything outside of the module is within 0.5 mm, and the weights of the face shapes are the same |
| Materials | The same names, colours, factors, transparency and pixels of every texture. A material with textures in an extension is refused, because nothing here can compare it |
| Face shapes, tag | The same names and values |

**A name never makes a grip.** Finger joints without skin stay `wrist` only after any repair that does not add weights.

If the source, the options or the repaired file change between two steps, the job is refused with 409 and nothing is imported.

## By hand

1. In Blender 4.5, open a new file and import the model with **Bone Dir: Blender (best for import/export round trip)**. The usual setting turns the axes of the joints, and the comparison refuses that.
2. Make the repair. For a loose part, set the parent of its first bone in Edit Mode and turn *Connected* off.
3. Export as glTF Binary with **Custom Properties**, **+Y Up**, **Rest Position Armature**, **Animation** without *Always Sample Animations* and without *Optimize Animation Size*, and **All Bone Influences**.
4. Compare:

```bash
scene-cli rig-compare source.glb repaired.glb --module wing.L.0
```

It prints the report, and fails if anything besides the module changed. Then plan and import the repaired file like any other model.

## Checked with

`cargo test` runs the whole protocol with a stand-in program: a good repair, crashes, a hang, stopping, links, damaged results, wrong changes and exchanged files.

The round trip with the real program was run with Blender 4.5.18 LTS on Linux and the creature with a loose wing:

| | |
| --- | --- |
| Vertices found again | 276 of 276 |
| Largest distance at rest | 0.0002 mm |
| Largest distance in the clip | 0.0003 mm |
| With Blender's usual bone setting | Refused, 18 problems. Nothing was imported |

```bash
cd tools && python3 -m repair.check_blender ../target/repair --blender ../blender/bin/python
```

Models with KTX2 textures cannot make this trip, because Blender does not read them. Use a copy with PNG textures.
