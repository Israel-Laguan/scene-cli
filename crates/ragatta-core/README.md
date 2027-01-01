# Local cut evaluation crate

This crate contains the renderer-independent Ragatta state model and evaluator.
This is the main copy of the code that Ragatta and Il Teatrino shared. Change it
here. It started from Ragatta commit `f666b628d51b9b792b28e7348810a399f2c8e4fe`, and
parts come from Il Teatrino. See [NOTICE](NOTICE) for attribution and the original
license declaration.

The upstream integration tests use scene and library manifests from elsewhere
in the Ragatta repository. Those manifests are included under `tests/fixtures`,
and the test paths have been adjusted to use them. They contain references to
assets and are used as data model fixtures; they do not provide rendered Matrix
parity evidence.

Run the crate's tests from the repository root:

```bash
cargo test --locked -p ragatta-core --all-targets
```

One upstream timing benchmark is ignored by default. Run it in release mode
with `cargo test --locked --release -p ragatta-core --test motion -- --ignored`.
