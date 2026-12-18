# Jarvis native consumer vertical slice

This change implements the first lawful part of trajectory B from
JARVIS-REIMAGINE-0. It is deliberately narrower than the full desktop
migration.

## Implemented

- `jarvis-native`: a standalone, headless consumer package with free functions
  over `Cube`, `BindStore`, `MapTable`, `FrameStore`, virtual `View`s, and
  store-issued `MethodRef`s.
- Native-first result separation: `Native(T)` versus `Unresolved`; all native
  refusals remain errors and cannot silently become model invocations.
- External-contribution composition through `Cube::bind`, followed by the
  native `Cube::bag_count_view_admitted` terminal.
- Seventeen external-crate witnesses, including the native integration seams
  below and independent nested-loop test oracles.
- An executable `native_replay` example composes all five seams in one headless
  process: admitted View execution, retained positional lane borrows, the
  registered source basis, exact bag multiplicity, and Palette256/Quad8 reads.
- The same executable adopts merged lance-graph #2423: `Codegraph::with_cube`
  composes a resident Codegraph View, and Jarvis folds it through the admitted
  native terminal with an independent duplicate-CALLS row oracle.

### Executable native consumer

Run:

```text
cargo run --manifest-path jarvis-rs/crates/jarvis-native/Cargo.toml --example native_replay
```

Observed output:

```text
native View continuation: middle-2 bag count = 2
retained positional borrow: [1, 0, 1], repeats preserved
Codegraph with_cube adoption: duplicate CALLS bag count = 2
closed Palette256 compose4: 11
direct Quad8 product fold: 8 addresses, raw sum 5404
```

The example constructs only the resident fixture and prints boundary results.
It introduces no runtime, scheduler, owner, registry, cache, or provider.

For the Codegraph path, only `View`, `Frame`, and held relation spaces leave
`with_cube`; the resident `Cube` and `MapTable` references remain inside their
owner. `bag_count_view` now accepts `&Cube`, reflecting the read-only terminal
and allowing direct use of `Codegraph::cube()` after composition. Existing
`&mut Cube` callers remain source-compatible through coercion.

### lance-graph #1336/#1337: closed Palette256 laws and Quad8 dual views

The external `native_palette` target consumes `cognitive-shader-driver`
directly. Its witnesses establish that four resident `Quad8` bytes are read as
two direct Palette256 addresses without conversion, `compose4` collapses two
relation reads through one perturbation read into one native byte, bounded
hops retain one byte, and `fold_product` visits the implicit product directly
in deterministic order. No float metric state, 256^4 cross table, 4096-cell
object, or intermediate Cartesian population is created.

The standalone package redirects lance-graph's sibling `ndarray` path
dependency to the authoritative `AdaWorldAPI/ndarray` repository. Current
`ProductAddress12`/`fold_product` APIs are used; no superseded PR-time symbol
is frozen.

### lance-graph #2160: retained addresses and in-place reads

The external test target constructs the native `CubeLanes` source, binds it
through `BindStore::bind_lanes`, and calls `LaneBinding::borrow_all_at` with
caller-held positions and a witnessing `Frame`.

The witnesses establish that:

- the exact caller position slice is returned by pointer identity;
- order and repeated positions are preserved;
- repeated borrows return the same native lane and presence pointers;
- stale and foreign position frames are refused;
- disabling only the foreign-position-frame check makes its witness go red.

No Jarvis reader, position owner, lane copy, or tuple population is introduced.

### lance-graph #2332: positional fields and source-basis integrity

`BasisDigest::registered` is constructed cold from the registered `ClassView`.
`CubeLanes::new` receives that digest and positional field mapping. Binding
uses `LaneRequest` and `WideFieldMask`, not field names or IRIs.

The positive path binds and passes `check_bound`. A reordered basis and a
test-only source wrapper with no declared basis both fail with
`LaneRefusal::SourceBasis`. A typed helper fixes the native socket to
`lane_of(class, rev, field: u8, frame)`; there is no string parameter on that
path. Disabling only source-basis checking makes both refusal witnesses go red.

The missing-basis wrapper exists only in the external test target. Production
code contains no substitute `LaneSource`.

### lance-graph #2345: relational bag multiplicity

The exact deduction fixture enters one resident relation as
`[(1, 2), (1, 2), (2, 3)]`. Two scans, two binds, and one join over that same
relation derive target `(1, 3)` through middle `2`.

The admitted native bag count is exactly two at middle `2`, with total count
two, and every position agrees with the independent nested-loop oracle. The
relation is not transposed, copied, deduplicated, or materialized. Planner
premise pooling is a separate layer and is not emulated here.

## Architectural boundaries

The package contains no `World`, `Record`, `Transition`, `ThoughtCtx`, consumer
registry, provider, executor, scheduler, cache, graph engine, JSON, desktop
dependency, effect, durable write, or second event bus. The resident native
owner remains the sole state owner. Only fixture input, test oracles, and
boundary output materialize values.

The crate is standalone so internal native dependencies can float on `main`
without entering the desktop lockfile.

## Verification

Executed locally with Rust 1.100.1:

- `jarvis-native`: 17/17 tests passed (13 continuation + 4 Palette256/Quad8).
- All-target/all-feature Clippy passed with warnings denied.
- Formatting and `git diff --check` passed.
- The external-contribution disable control failed as required.
- Reordered-basis and missing-basis disable controls failed as required.
- The foreign-position-frame disable control failed as required.
- Headless dependency scan found no desktop, GPU, windowing, async runtime,
  network client, or audio dependency.

No real provider was invoked.

## Deliberately not claimed

- This is not the completed Jarvis desktop refactor. Desktop intake/provider/
  EventBus/WebView/lifecycle rewiring remains follow-up work.
- Production pane Event → owner-authorized intake Table/ClassView mapping is
  not invented; EXO-620/EXO-617 must identify the concepts, basis, and scope.
- Independent desktop EventBus, p256, ConPTY, relay, and lint salvage belongs
  to a separate review PR.
- No CI workflow is included; activating one requires the separate GitHub
  workflow permission.
- ThoughtGit ↔ generation-qualified Checkout ↔ DerivationId/MethodRef remains
  owner-open; no retained computed-value cache was added.
- OGAR/A2UI projection, governed effects, durable continuation, and selective
  dependency invalidation are not in this slice.
