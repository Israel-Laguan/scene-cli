# threers as a second renderer

Spike for [issue #1](https://github.com/Israel-Laguan/scene-cli/issues/1). `ThreersEngine` is a `Capturer` that draws with [threers](https://crates.io/crates/threers) 0.1.8. It is its own workspace, so the normal build, its lock file and CI do not have it.

```sh
cd spikes/threers
export WGPU_ADAPTER_NAME=llvmpipe              # only Bevy reads this
cargo run -- threers out                       # or `bevy`, and a size such as 1280x720
cargo test
```

It writes the four passes and a close-up, and prints hashes, times and memory. [The pictures side by side](../../docs/spikes/threers.png).

Lit pictures go through Bevy's tone curve, on the CPU. Its table, `src/tony_mc_mapface.ktx2`, is a copy from Bevy, made by [Tomasz Stachowiak](https://github.com/h3r2tic/tony-mc-mapface) (MIT or Apache-2.0).

Poses still come from `ragatta-runtime`, which needs Bevy for them. Not here: material overrides of models, sprites, garments, particles, bone tags, sheens, the finish of a cut, motion blur and `observe`.
