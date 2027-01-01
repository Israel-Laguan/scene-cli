# Offline model tools

Run these commands at the workspace root with stable Rust and a C++ compiler for meshoptimizer. The tools use the same model reader and canonical bone names as scene-cli. Inputs can be GLB or glTF with resources below the model directory. A [local page](../../browser/README.md) runs the same code in a browser.

```sh
actor=tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb
cargo run --locked -p model-tools --bin inspect -- --json "$actor"
cargo run --locked -p model-tools --bin optimize -- --dry-run --json --profile midground "$actor"
cargo run --locked -p model-tools --bin optimize -- --out target/small --profile background "$actor"
```

Keep the exported images beside the GLB. Existing models are never replaced. Existing images can be reused if their bytes match.

## Convert a new rig

Start with an untagged humanoid. If it rests in a frame of an animation, its joints are put into the bind pose that its bind matrices give, and clips look the same as before. The included mannequin and Rocketbox fixtures already carry canonical tags. Use the original export to repeat a conversion.

```sh
cargo run --locked -p model-tools --bin canonicalize -- --dry-run input/actor.glb
cargo run --locked -p model-tools --bin canonicalize -- --map 'chest=Spine2' --out target/actors input/actor.glb
```

The report shows detected joints, orientation, scale, finger chains and clip error. Use a node number like `--map 'chest=#12'` if names collide. Resolve each control once. The selected scene becomes the first scene. Conversion bakes metres and inverse binds together and inserts 17 T-pose controls above the native joints.

For transform tracks, the converter samples LINEAR, STEP and CUBICSPLINE curves and refines keys until sampled joint error is at most 0.1 mm. It refuses unsupported interpolation and clips it cannot fit. This is an offline conversion step. Direct scene import still has its own interpolation rules.

## Choose a profile

| Profile | Longest texture side | Joint error | Body / detail triangle targets with `--simplify` |
| --- | --- | --- | --- |
| lossless | unchanged | 0 | disabled |
| cinematic | 2048 px | 0.1 mm | 75% / 100% |
| midground | 1024 px | 0.5 mm | 50% / 85% |
| background | 512 px | 2 mm | 20% / 50% |

Models without a measurable humanoid use one metre per unit. Simplification protects seams, heads and hands. It locks both ends of edges where skin indices or weights differ. A densely blended mesh may exceed the triangle budget even at the gentlest setting. In that case omit `--simplify` to optimize clips and textures alone. KTX2 resizing uses existing mip levels. The optimizer reopens the exported bytes and checks capabilities, morph counts, clip names, joint motion, texture properties and triangle budgets before writing.

## Measure faces

```sh
cargo run --locked --release -p model-tools --example faces -- target/models/rocketbox/v2/*.glb
```

It prints how far lips go through each other in 14 expressions, with and without `faceLimits`. `--list` adds every head, and `--only facs` or `--only sranipal` uses the shapes of one convention alone.

## Verify

```sh
cargo test --locked -p model-tools
cargo clippy --locked -p model-tools --all-targets -- -D warnings
```

The tests build synthetic rigs from the two tracked fixtures and compare skinned vertices, joint transforms, cubic and stepped motion, compressed input and optimized output. See the [motion tools](../../tools/import/README.md) for optional release comparisons.
