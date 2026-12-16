# Jarvis native consumer vertical slice

This change implements the first lawful part of trajectory B from
JARVIS-REIMAGINE-0. It is deliberately narrower than the full migration.

## Implemented

- `jarvis-native`: a standalone, headless consumer package with free functions
  over `Cube`, `BindStore`, `MapTable`, `FrameStore`, virtual `View`s, and
  store-issued `MethodRef`s.
- Native-first result separation: `Native(T)` versus `Unresolved`; all native
  refusals remain errors and cannot silently become model invocations.
- External-contribution composition through `Cube::bind`, followed by the
  native `Cube::bag_count_view_admitted` terminal.
- Independent nested-loop oracle, stale/foreign frame controls, foreign-method
  refusal, no-program unresolved witness, and an external-contribution disable
  control that must go red.
- Existing desktop `EventBus` publication after successful pane split, close,
  and focus operations, including unchanged-focus deduplication and refusal
  silence.
- p256 0.14/getrandom migration, ConPTY echo-test correction, and narrow
  lint/build-health corrections salvaged independently from the historical
  side runtime.
- CI specification for formatting, all-feature Clippy, native witnesses, and
  the required failing disable control is included below. Activating it under
  `.github/workflows` requires GitHub `workflow` scope.

## Architectural boundaries

The new package contains no `World`, `Record`, `Transition`, `ThoughtCtx`,
consumer registry, provider, executor, scheduler, cache, graph engine, JSON,
desktop dependency, effect, or durable write. The resident native owner remains
the sole state owner. The test oracle materializes rows only in the test target.

The crate is standalone so internal native dependencies can float on `main`
without entering the desktop lockfile. The desktop lockfile changes only for
the p256 dependency-line migration.

## Verification

Executed locally with Rust 1.100.1:

- `jarvis-native`: six tests passed; Clippy with all targets/features passed;
  formatting passed.
- Disable-only-external-contribution test failed as required.
- Headless dependency scan found no desktop, GPU, windowing, async runtime,
  network client, or audio dependency.
- `jarvis-platform`: 76 tests passed, including crypto round trips, ECDH,
  identity persistence, fingerprints, and wrong-data refusal.
- `jarvis-common`: all tests passed.
- `jarvis-relay`: wire-conformance test passed.
- Workspace formatting and `git diff --check` passed.

The `jarvis-app` test binary could not be built in this Linux sandbox because
the system GTK 3 development package (`gdk-3.0.pc`) is absent and package
installation requires privileges. The six pane-perception tests are included
but are not claimed as locally executed. Windows ConPTY behavior likewise
requires its native CI runner.

## CI specification

Run these commands on a stable Rust runner with `rustfmt` and `clippy`:

```sh
cargo fmt --manifest-path jarvis-rs/crates/jarvis-native/Cargo.toml -- --check
cargo clippy --manifest-path jarvis-rs/crates/jarvis-native/Cargo.toml \
  --all-targets --all-features -- -D warnings
cargo test --manifest-path jarvis-rs/crates/jarvis-native/Cargo.toml
```

Then run the disable-only-contribution test with
`--features disable-external-contribution` and require that exact test to fail.
An unexpected pass must fail CI.

## Deliberately not claimed

- Production pane Event → owner-authorized intake Table/ClassView mapping is
  not invented; EXO-620/EXO-617 must identify the concepts, basis, and scope.
- No real provider was called and no streaming/token/KV behavior is asserted.
- ThoughtGit ↔ generation-qualified Checkout ↔ DerivationId/MethodRef remains
  owner-open; no retained computed-value cache was added.
- OGAR/A2UI projection, governed effects, and durable continuation are not in
  this slice.
- Selective dependency-level invalidation is not emulated; native recompute or
  refusal remains the fallback.
