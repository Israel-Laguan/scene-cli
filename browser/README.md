# Model tools in a browser

A local page that inspects a GLB or glTF model, converts it to the canonical rig and optimizes it. It runs the same Rust code as the [model tools](../crates/model-tools/README.md), compiled to WebAssembly, in a Web Worker. Three.js draws the previews. The page is not hosted anywhere.

## Build

Use stable Rust, Clang, llvm-ar and Node 24. On macOS, Apple Clang has no WebAssembly backend, so put LLVM's `clang` and `llvm-ar` first on `PATH`. The `wasm-bindgen` command must have the version in [wasm/Cargo.toml](wasm/Cargo.toml).

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.131
cd browser
npm ci --ignore-scripts
npm run wasm
npm run build
npx vite preview
```

The module is part of the root workspace. `Cargo.lock` there gives the page and the commands the same image and mesh code.

## Use

Choose a GLB, a glTF with the files beside it, or a folder. The page shows the report and lets you choose the joint of each of the 17 controls. It lists every loss before you download the result. Optimizing uses the converted actor if there is one. Several files download as a ZIP, which keeps their folders.

**Models stay on your computer.** A content security policy allows connections only to the page's own files and to data in memory.

- The preview does not show KTX2 textures. The result keeps them.
- `--simplify` protects skin boundaries, so a densely blended mesh may exceed the triangle budget of a profile. The page then shows the same refusal as the command.
- The browser needs module workers and WebGL 2. Only Chromium was tried.

## Play a character

`play.html` plays body, hands, face, gaze, tails and wings at the same time. See [Acting in a browser](../docs/browser-acting.md) for the page and for its code.

## Who owns the bytes

`run` in [src/job.ts](src/job.ts) starts a new worker for each job, because the memory of a WebAssembly module never shrinks and a crashed module cannot be used again. Starting a job ends the one before it.

1. The page sends a copy of its files and keeps the originals.
2. When opening a model, the worker reads only those files beside it that the model names.
3. The worker frees `Source` and `Output` on success and on failure.
4. The buffers of the result move to the page without another copy.

## Verify

```bash
npm run check
npm test
```

[wasm.test.ts](test/wasm.test.ts) compares reports and files with the native commands byte for byte, and checks that refused models do not make the module's memory grow. [worker.test.ts](test/worker.test.ts) calls `run` with the real worker in a Node thread, also after failures and when one job replaces another.

[acting.test.ts](test/acting.test.ts) plays actors in Three.js and compares them with samples of the renderer. `node bench/acting.ts` measures a frame.

`npm run bench -- NAME=MODEL.glb` compares the module with [glTF-Transform](https://gltf-transform.dev/) in Chrome on Linux. Set `CHROME` to use another browser command and `CHROME_FLAGS` to add arguments. Results go to `dist/bench.json`.
