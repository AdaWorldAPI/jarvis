# Jarvis native consumer slice

`jarvis-native` is a thin, headless composition over the existing lance-graph
owner APIs. It is not a cognitive runtime.

- A virtual tuple bag/View is the state reference.
- A store-issued, admitted `MethodRef` selects native behavior.
- The native terminal returns the result; computed values are not cached.
- `Unresolved` is distinct from stale/foreign/admission/shape refusals.
- An external contribution enters View composition as a bind value, never as a
  copied resident population.
- `CubeLanes` + `borrow_all_at` reads retained positions in place under a
  witnessing `Frame` (lance-graph #2160).
- Positional `CubeLanes` binding checks the registered `BasisDigest`; reordered
  or missing bases are refused (lance-graph #2332).
- A repeated premise remains a second row and counts twice in the native bag;
  no transposition or deduplication occurs (lance-graph #2345).
- No model, network, JSON, desktop dependency, effect, durable write, or second
  event bus exists in this crate.

The package is standalone so native repositories may float on `main` without
entering the desktop workspace lockfile. Its lockfile and build output are
ignored. Build and test explicitly:

```sh
M=jarvis-rs/crates/jarvis-native/Cargo.toml
cargo test --manifest-path "$M"
cargo clippy --manifest-path "$M" --all-targets --all-features -- -D warnings
```

Each of these negative controls is expected to fail:

```sh
cargo test --manifest-path "$M" --features disable-external-contribution \
  external_contribution_changes_a_later_admitted_fold
cargo test --manifest-path "$M" --features disable-source-basis \
  reordered_source_basis_is_refused_before_a_lane_is_read
cargo test --manifest-path "$M" --features disable-source-basis \
  missing_source_basis_is_refused_before_a_lane_is_read
cargo test --manifest-path "$M" --features disable-borrow-all-at-frame \
  retained_positions_from_a_foreign_frame_are_refused
```

An unexpected pass means the corresponding witness is not load-bearing. This
slice does not rewire the desktop intake/provider/EventBus/WebView/lifecycle
paths; that remains explicit follow-up work.
