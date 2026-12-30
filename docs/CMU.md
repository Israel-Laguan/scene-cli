# CMU motion pilot

The adapter targets the two adult Rocketbox rigs. Generate the [adult avatars and shared clips](../tools/import/README.md#adult-avatars-and-shared-clips) first.

The data used in this project was obtained from mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217.

Use the [gbionics CMU FBX dataset at d18e9d3](https://huggingface.co/datasets/gbionics/cmu-fbx/tree/d18e9d3d14c08318eaa6c0602a6ead7fac40e58c). FBX conversion by RancidMilk via cgspeed. Keep the dataset README and review the terms, including the restriction on reselling motion data directly. Rocketbox has its own license. Place `02_01.fbx` and `10_01.fbx` in `input/cmu` at the repository root.

Build the sampler with a C compiler against ufbx v0.17.1. From the repository root, with the Python environment activated, run

```sh
git clone --depth 1 --branch v0.17.1 https://github.com/ufbx/ufbx target/ufbx
cc -O2 -Itarget/ufbx tools/import/rocketbox/sample_cmu.c target/ufbx/ufbx.c -lm -o target/sample_cmu
cd tools/import
python -m rocketbox.import_cmu ../../input/cmu ../../target/sample_cmu
```

The sampler evaluates the first animation stack near 30 Hz. The adapter removes the calibration frame, transfers rest-relative rotations into local controls, scales hip travel and grounds the lowest skinned foot vertices. It writes `cmu-female.glb`, `cmu-male.glb` and `cmu.json` under `target/models/rocketbox`.

The grounding step assumes at least one planted foot. Use different grounding for jumps. The checks cover joint directions and sole height at sampled frames. Axial twist, sliding between frames and contact with the ball require separate evaluation.
