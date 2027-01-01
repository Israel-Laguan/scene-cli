# scene-cli

Direct 3D scenes from JSON files, from the command line or through MCP. No window, no server.

Copied from Ragatta `f666b62`, with the scene core and model reader of Il Teatrino `7444d85`. The crates keep Ragatta's names so that the copies are easy to compare.

## Run

```bash
cargo run -p ragatta-cli -- mcp --library assets/test/test-library.json --scene assets/test/scene.json
```

```bash
cargo run -p ragatta-cli -- status --library assets/test/test-library.json --scene assets/test/scene.json
```

Without `--library`, the commands use `assets/library.json`: a room, a box, a sprite and three characters, all in this repository. `docs/schemas/scene-manifest.example.json` is a scene made with them.

`mcp` logs each change to stderr, and to a file with `--log`. `--software` draws on the CPU, for the same bytes on every machine. `photo`, `cuts`, `sequence`, `upgrade` and `notice` work as in Ragatta.

## Offline model tools

Inspect a model before importing it, convert a skinned humanoid to the canonical rig or optimize a copy.

```bash
cargo run --locked -p model-tools --bin inspect -- assets/test/CesiumMan.glb
```

See [Model tools](crates/model-tools/README.md) for conversion and optimization, [Rocketbox](tools/import/README.md) for motion libraries and [CMU](docs/CMU.md) for FBX sampling. The same tools run [in a browser](browser/README.md), without uploading the model, and characters can [act there](docs/browser-acting.md). [Generators](tools/generators/README.md) make bodies, fitted clothes, hair, faces and props without source models.

[Parts of a rig](docs/rig-modules.md) finds hands, tails, wings and more in a model, and says what it lacks. [Repair a rig](docs/rig-repair.md) is for what no option can fix, with Blender or by hand.

[A street kit](tools/city_kit) makes modular pieces of a Latin American street in Blender, and [a neighbourhood in USD](tools/usd_city/README.md) puts them together. [The map of Las Flores](tools/las_flores_map/README.md) says where each scene lies, and the agent in `.claude/agents/map-maker.md` changes it.

[Verification](docs/verification.md) says how the ten demo scenes are replayed, and which checks need a download.

## What is new

- **Keyframes on top of a clip.** `upsert_pose` takes `keys`: a moment, fades in and out, joint angles and face weights. The model file is never changed. `status` lists keys that no longer fit a new export.
- **`play_once`, `speed`, `start_sec`** on a pose. Keys and these also work on a clip shared between characters (`canonical:clip/<id>`).
- **Silent acting.** A placement can have a `score` with expressions, speech shapes, looks, gestures and a prop that is picked up, handed over and put down. See [Silent acting](docs/acting.md).
- **Cuts with takes.** A photo can keep everything its cut shows as a numbered take, to go back to or compare. Cuts have their own acting, colours and clothes, an order, labels and notes, and go to a video editor as OpenTimelineIO. See [Cuts and takes](docs/cuts.md).
- **Pictures that say what they show.** A set has four passes and a record, comes whole or not at all, and never replaces a file unasked. Pictures that nothing uses any more can be cleaned up. `scene-cli film` draws all cuts, and `tools/rendering/encode.py` makes a video of them.
- **Clothes that find their slot.** `fit_garments` reads the tags of a body and its garments, checks the joints and hides what is covered.
- **Plain scene files.** Nothing is saved until `save_scene`. It refuses if the file changed on disk. `reload_scene` reads the file again.
- **Imports.** Constant (STEP) keys from Blender work. A model with Il Teatrino's skeleton tag becomes a character with its fingers and eyes.

## Fixed on the way (all three come from code copied from Ragatta; not tried there)

- The first picture on the software renderer could miss a point light.
- An imported model lost its textures: a colour was put over each one, and texture files beside a `.glb` were not found.
- An imported model was gone after a restart.

## Coming from Il Teatrino

[This page](docs/il-teatrino-operators.md) has every operator of the editor with the tool that does the same, or why there is none. [The migration audit](docs/migration-audit.md) says what became of everything else, in Ragatta too.

## Limits

- Imported models are remembered in `<blob-dir>/generated-library.json`. `photo`, `cuts`, `sequence` and `film` find them there if they get the same `--blob-dir`, which is `.ragatta/blobs` by default.
- A model with files beside it is used where it is. Do not move it.
- A keyframe on the face needs the avatar's own file or a shared clip; animation from a separate face file is not read.
- No blend between two poses, no USD, no window, no REST.

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your choice. Credits for code and models are in [NOTICE](NOTICE).
