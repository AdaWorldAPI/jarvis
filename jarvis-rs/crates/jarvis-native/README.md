# Jarvis native consumer slice

`jarvis-native` is a thin, headless composition over the existing lance-graph
owner APIs. It is not a cognitive runtime.

- A virtual tuple bag/View is the state reference.
- A store-issued, admitted `MethodRef` selects native behavior.
- The native terminal returns the result; computed values are not cached.
- `Unresolved` is distinct from stale/foreign/admission/shape refusals.
- An external contribution enters View composition as a bind value, never as a
  copied resident population.
- No model, network, JSON, desktop dependency, effect, or durable write exists
  in this crate.

The package is standalone so native repositories may float on `main` without
entering the desktop workspace lockfile. Its lockfile and build output are
ignored. Build and test explicitly:

```sh
cargo test --manifest-path jarvis-rs/crates/jarvis-native/Cargo.toml
```

Negative control:

```sh
cargo test --manifest-path jarvis-rs/crates/jarvis-native/Cargo.toml \
  --features disable-external-contribution \
  external_contribution_changes_a_later_admitted_fold
```

That command is expected to fail. CI converts an unexpected pass into a build
failure. Desktop pane events remain on the existing typed `EventBus`; mapping
those events to owner-authorized native concepts is intentionally not invented
here and remains routed to EXO-620/EXO-617.
