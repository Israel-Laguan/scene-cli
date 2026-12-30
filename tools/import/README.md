# Rocketbox motion and packing

The Python adapters share a rig profile with [model-tools](../../crates/model-tools/README.md). They measure the native skeleton and fit clips to four supported families. Missing, asymmetric or ambiguous skeletons stop conversion. Use Python 3.11 or newer, stable Rust, a C++ compiler and Pillow with WebP support.

Run from the repository root in a virtual environment. These tests use synthetic motion and the tracked mannequin.

```sh
python -m pip install -r tools/import/requirements.txt
cd tools/import
python -m unittest rocketbox.test_anatomy rocketbox.test_adapters
```

## Release inputs

Keep downloads separate from generated assets. From the repository root, use the [rocketbox-threejs v0.1.5 release](https://github.com/ch-bas/rocketbox-threejs/releases/tag/v0.1.5). The packer checks the five SHA-256 hashes from the [pinned manifest](https://github.com/Israel-Laguan/il_teatrino/blob/0f70b0b670b25a9f94208d324ba44be067098082/docs/migration/asset-manifest.json).

```bash
mkdir -p input/rocketbox target/models/rocketbox
for level in mid low high full animations; do
  curl -fL "https://github.com/ch-bas/rocketbox-threejs/releases/download/v0.1.5/rocketbox-threejs-$level.zip" -o "input/rocketbox/$level.zip"
done
git clone --depth 1 --branch v0.25 https://github.com/zeux/meshoptimizer target/meshoptimizer
g++ -O2 -shared -fPIC target/meshoptimizer/src/{vertexcodec,indexcodec,vertexfilter}.cpp -o target/decoder.so
cd tools/import
python -m rocketbox.rocketbox_pack ../../input/rocketbox --decoder ../../target/decoder.so
python -m unittest rocketbox.test_rocketbox_pack
```

The default pack includes four avatars, each at four levels, plus 29 clips per family. `--actors` adds named avatars and `--all` processes the catalog. Textures default to PNG. Pass `--toktx /path/to/toktx` to generate KTX2 mipmaps. The catalog under `target/models/rocketbox/v2` records hashes, joint layouts and motion error. Keep the Microsoft Rocketbox MIT license and credits with converted assets. Review motion and converter terms separately.

## Adult avatars and shared clips

For the [CMU pilot](../../docs/CMU.md), use the same verified archives and decoder. From the repository root, run the following once into a fresh output directory. The motion step attaches a bind clip to the two generated avatars.

```bash
unzip input/rocketbox/mid.zip '*_Adult_01.mid.glb' LICENSE-ROCKETBOX.md CREDITS.md -d input/rocketbox/adults
unzip input/rocketbox/animations.zip -d input/rocketbox/animations
cd tools/import
python -m rocketbox.import_rocketbox --decoder ../../target/decoder.so --out ../../target/models/rocketbox ../../input/rocketbox/adults/*_Adult_01.mid.glb
python -m rocketbox.import_rocketbox_motion ../../input/rocketbox/animations ../../target/decoder.so
python -m unittest discover -s rocketbox -t .
```

The release tests require the generated files and skip when absent. The Python `rocketbox.retarget.retarget_multi` helper bakes explicitly mapped static meshes onto the fixed 17-joint skeleton. Use the Rust canonicalizer to keep native joints and animations.

## Measure motion

From the root, unpack `mid.zip`, `full.zip` and `animations.zip` into corresponding subdirectories of `input/rocketbox`. Include matching mid and full models for at least the four default actors. The example measures all mid models it finds, so extracting just those four is sufficient for a quick comparison.

```sh
cargo run --locked -p model-tools --example motion -- input/rocketbox target/models/rocketbox/v2 target/motion.json
```

Compare hip height, foot sliding at 60 Hz and joint errors at keys and between them. The packing limit of 0.5 mm applies to the extra error from quantizing rotations at sampled keys. It does not bound sliding in the original animation.
