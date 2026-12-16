# Jarvis native consumer vertical slice

This PR implements the native core of trajectory B from JARVIS-REIMAGINE-0. It is deliberately narrower than the full migration.

## Implemented

- Standalone headless `jarvis-native` package with free functions over `Cube`, `BindStore`, `MapTable`, `FrameStore`, virtual `View`s, and store-issued `MethodRef`s.
- Native-first `Native(T)` / `Unresolved` separation. Native refusals remain errors and cannot silently become model invocations.
- External contribution through `Cube::bind`, followed by `Cube::bag_count_view_admitted`.
- Six external-crate witnesses: independent oracle parity, unresolved/no-program, load-bearing external contribution, stale frame, foreign frame store, and foreign method issuer.
- Disable-only-contribution feature whose targeted witness must fail.

## Architectural boundaries

No `World`, `Record`, `Transition`, `ThoughtCtx`, consumer registry, provider, executor, scheduler, cache, graph engine, JSON, desktop dependency, effect, or durable write. The native owner remains the sole state owner. Only the test oracle materializes rows.

The package is standalone so native repositories can float on `main` without entering the desktop lockfile.

## Verification

With Rust 1.100.1, the native suite passed 6/6, all-target/all-feature Clippy passed, formatting passed, the disable-only-contribution control failed as required, and the dependency scan excluded desktop/GPU/windowing/tokio/reqwest/audio crates.

No real provider was called. Production pane Event → intake Table/ClassView mapping remains owner-open at EXO-620/EXO-617. ThoughtGit continuation joins, OGAR/A2UI projection, effects, durable continuation, and selective invalidation are not claimed.

## CI activation

The required runner commands are:

```sh
cargo fmt --manifest-path jarvis-rs/crates/jarvis-native/Cargo.toml
cargo clippy --manifest-path jarvis-rs/crates/jarvis-native/Cargo.toml \
  --all-targets --all-features -- -D warnings
cargo test --manifest-path jarvis-rs/crates/jarvis-native/Cargo.toml
```

Then require `external_contribution_changes_a_later_admitted_fold` to fail with `--features disable-external-contribution`. The workflow file itself is not in this PR because the available GitHub token lacks the separate `workflow` scope.

Independent desktop/crypto salvage is intentionally left for a separate review PR; it is not part of this native-core PR.
