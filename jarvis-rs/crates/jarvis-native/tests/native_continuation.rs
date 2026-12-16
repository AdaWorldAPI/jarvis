//! External-crate witness for the thin Jarvis native composition.
//!
//! The materialized nested-loop oracle lives here in the test target only.
//! Production code composes and folds native virtual Views.

use jarvis_native::{bag_count_view, bind_contribution, Resolution};
use lance_graph_contract::class_view::{ClassId, ClassView, WideFieldMask};
use lance_graph_contract::ontology::{DisplayTemplate, FieldRef};
use lance_graph_contract::set_rules::{Population, Truth};
use lance_graph_dt64::dr::{Frame, FrameRevisions, FrameStore, LocalMap, MapTable, Scope, Width};
use lance_graph_dt64::{
    view_class, AlgebraRef, Arg, BasisDigest, BindStore, ClassSchema, CoordSpace, Effect, Extent,
    LaneAddr, LaneBinding, LaneRefusal, LaneRequest, LaneSource, MethodBinding, MethodId, RouteAt,
    SchemaRev, SigRev, ValueDemand,
};
use lance_graph_mask_risc::LaneRef;
use lance_graph_xlog::cube::{Cube, CubeLanes, View, ViewFoldRefusal};
use lance_graph_xlog::Word;

const TILE: u32 = 7;
const CLASS: u32 = 0x4A41_5653;
const LENS: u32 = 0x4A56;
const BAGCOUNT: MethodId = MethodId(1);
const GC0: AlgebraRef = AlgebraRef {
    lens: LENS,
    word: 0,
};
const GC1: AlgebraRef = AlgebraRef {
    lens: LENS,
    word: 1,
};
const MUL: AlgebraRef = AlgebraRef {
    lens: LENS,
    word: 2,
};
const REV: SchemaRev = SchemaRev(1);
const ROUTE_POSITION: u16 = 4;
const READER: Scope = Scope { id: 9 };

fn words(a: AlgebraRef) -> Option<Word> {
    if a.lens != LENS {
        return None;
    }
    match a.word {
        0 | 1 => Some(Word::GroupCount),
        2 => Some(Word::MulI64),
        _ => None,
    }
}

struct BagView {
    basis: Vec<FieldRef>,
}

impl ClassView for BagView {
    fn fields(&self, class: ClassId) -> &[FieldRef] {
        if view_class(CLASS) == class {
            &self.basis
        } else {
            &[]
        }
    }

    fn template(&self, _class: ClassId) -> DisplayTemplate {
        DisplayTemplate::Detail
    }

    fn dolce_category_id(&self, _class: ClassId) -> u8 {
        0
    }
}

fn bag_binding() -> MethodBinding {
    let step = |target: u8, algebra: AlgebraRef| Effect {
        target,
        algebra,
        args: vec![Arg::Field(0)],
    };
    MethodBinding {
        id: BAGCOUNT,
        sig_rev: SigRev(1),
        name: "jarvis native bag count".into(),
        on: WideFieldMask::from_positions(&[0]),
        when: None,
        reads: WideFieldMask::from_positions(&[0]),
        effects: vec![step(1, GC0), step(1, GC1), step(2, MUL)],
        population: Population::Bag,
        truth: Truth::TwoValued,
        demand: ValueDemand::Values,
    }
}

fn bag_view() -> BagView {
    BagView {
        basis: (0..3)
            .map(|i| FieldRef::new(format!("urn:jarvis-native/f{i}"), format!("f{i}")))
            .collect(),
    }
}

fn store() -> BindStore {
    let mut store = BindStore::new();
    store
        .declare_algebra(LENS, REV, Extent::DR64_CUBE, vec![1, 1, 1])
        .expect("declare test lens");
    let view = bag_view();
    store
        .register(
            &view,
            CLASS,
            ClassSchema {
                schema_rev: REV,
                field_count: 3,
                extent: Extent::DR64_CUBE,
            },
            vec![bag_binding()],
        )
        .expect("register test class");
    store
}

fn ids() -> Vec<u32> {
    (100..130).collect()
}

fn edges() -> Vec<(u32, u32)> {
    (0..40u32)
        .map(|i| (100 + (i * 7) % 13, 110 + (i * 5) % 19))
        .collect()
}

fn table() -> MapTable {
    let ids: Vec<u64> = ids().into_iter().map(u64::from).collect();
    let mut table = MapTable::new(1, 1);
    table.advance(
        1,
        1,
        vec![(TILE, Some(LocalMap::prepare(Width::W256, &ids).unwrap()))],
    );
    table
}

struct Composed {
    table: MapTable,
    cube: Cube,
    view: View,
    under: Frame,
    held: Vec<(u32, CoordSpace)>,
}

fn composed(contribution: Option<u32>) -> Composed {
    let table = table();
    let edges = edges();
    let mut cube = Cube::new(&table, &table.seal(), TILE, &[edges.as_slice()]).unwrap();
    let left = cube.scan(0).expect("left scan");
    let left = bind_contribution(&mut cube, &table, left, 1, contribution).expect("bind");
    let right = cube.scan(0).expect("right scan");
    let view = cube.join(left, 0, right, 0).expect("self join");
    let under = cube.frame().clone();
    let held = vec![(0, cube.rel_space(0))];
    Composed {
        table,
        cube,
        view,
        under,
        held,
    }
}

fn bind_cube_lanes(
    store: &mut BindStore,
    source: &CubeLanes<'_>,
    frame: &Frame,
) -> Result<LaneBinding, LaneRefusal> {
    bind_source(store, source, frame, source.space())
}

fn bind_source<S: LaneSource>(
    store: &mut BindStore,
    source: &S,
    frame: &Frame,
    selection: CoordSpace,
) -> Result<LaneBinding, LaneRefusal> {
    let version = store.route(ROUTE_POSITION, CLASS).expect("route class");
    let fields = WideFieldMask::from_positions(&[0, 1]);
    store.bind_lanes(
        &bag_view(),
        source.frames(),
        source,
        LaneRequest {
            route: RouteAt {
                position: ROUTE_POSITION,
                version,
            },
            rev: REV,
            fields: &fields,
            frame,
            scope: READER,
            selection,
        },
    )
}

/// Compile-time structural witness: the native socket accepts a field
/// position, never a `FieldRef`, IRI, label, or other string.
fn positional_lane_of<S: LaneSource>(
    source: &S,
    class: u32,
    rev: SchemaRev,
    field: u8,
    frame: &Frame,
) -> Option<LaneAddr> {
    source.lane_of(class, rev, field, frame)
}

/// Test-only fault injection: the real cube lanes with their basis witness
/// withheld. Production code has no wrapper or substitute lane source.
struct MissingBasis<'a>(CubeLanes<'a>);

impl LaneSource for MissingBasis<'_> {
    type Lane<'a>
        = LaneRef<'a>
    where
        Self: 'a;

    fn lane_of(&self, class: u32, rev: SchemaRev, field: u8, frame: &Frame) -> Option<LaneAddr> {
        self.0.lane_of(class, rev, field, frame)
    }

    fn basis(&self, _class: u32, _rev: SchemaRev) -> Option<BasisDigest> {
        None
    }

    fn borrow(&self, addr: &LaneAddr) -> Option<Self::Lane<'_>> {
        self.0.borrow(addr)
    }

    fn frames(&self) -> &FrameStore {
        self.0.frames()
    }
}

fn fold(c: &mut Composed, store: &BindStore) -> Result<Resolution<Vec<i64>>, ViewFoldRefusal> {
    let method = store
        .method_ref(CLASS, BAGCOUNT)
        .expect("store-issued method");
    bag_count_view(
        store,
        c.table.frames(),
        &mut c.cube,
        Some(&method),
        words,
        &c.table,
        c.view,
        &c.under,
        &c.held,
    )
}

/// Independent row oracle. This is intentionally not the native lowering.
fn oracle(contribution: Option<u32>) -> Vec<i64> {
    let ids: Vec<u64> = ids().into_iter().map(u64::from).collect();
    let domain = LocalMap::prepare(Width::W256, &ids).unwrap();
    let mut counts = vec![0_i64; domain.len()];
    let edges = edges();
    for &(left_source, left_target) in &edges {
        if contribution.is_some_and(|target| target != left_target) {
            continue;
        }
        for &(right_source, _) in &edges {
            if left_source == right_source {
                let position = usize::from(domain.local(u64::from(left_source)).unwrap());
                counts[position] += 1;
            }
        }
    }
    counts
}

#[test]
fn known_observation_resolves_natively_and_matches_the_independent_oracle() {
    let store = store();
    let contribution = Some(114);
    let mut c = composed(contribution);
    let result = fold(&mut c, &store).expect("resident admitted fold");
    assert_eq!(result, Resolution::Native(oracle(contribution)));
    assert!(c.cube.stats().programs > 0, "native programs did the work");
    assert_eq!(
        c.cube.stats().rows_materialized,
        0,
        "no tuple population export"
    );
}

#[test]
fn unresolved_runs_no_program_and_is_not_a_native_refusal() {
    let store = store();
    let mut c = composed(None);
    let before = c.cube.stats().programs;
    let result = bag_count_view(
        &store,
        c.table.frames(),
        &mut c.cube,
        None,
        words,
        &c.table,
        c.view,
        &c.under,
        &c.held,
    )
    .expect("absence of a method is unresolved, not an execution failure");
    assert_eq!(result, Resolution::Unresolved);
    assert_eq!(c.cube.stats().programs, before);
}

/// P1 consumer witness: a value computed outside the native terminal enters
/// View composition and changes a subsequent internal admitted fold. The
/// negative control disables only that contribution, not the whole resolver.
#[test]
fn external_contribution_changes_a_later_admitted_fold() {
    let store = store();
    let contribution = Some(114);
    let mut with = composed(contribution);
    let mut without = composed(None);

    let focused = fold(&mut with, &store).expect("focused fold");
    let unfocused = fold(&mut without, &store).expect("control fold");
    assert_eq!(focused, Resolution::Native(oracle(contribution)));
    assert_eq!(unfocused, Resolution::Native(oracle(None)));
    assert_ne!(
        focused, unfocused,
        "the external contribution is load-bearing"
    );
}

#[test]
fn stale_frame_is_refused_before_any_program_runs() {
    let store = store();
    let mut c = composed(None);
    let before = c.cube.stats().programs;
    c.table.advance(1, 2, vec![(TILE, None)]);
    let refused = fold(&mut c, &store);
    assert!(
        matches!(refused, Err(ViewFoldRefusal::Frame(_))),
        "{refused:?}"
    );
    assert_eq!(c.cube.stats().programs, before);
}

#[test]
fn foreign_frame_store_is_refused_before_any_program_runs() {
    let store = store();
    let method = store.method_ref(CLASS, BAGCOUNT).unwrap();
    let mut c = composed(None);
    let before = c.cube.stats().programs;
    let foreign = FrameStore::new(FrameRevisions {
        source: 0xF0,
        relation_map: 0xF0,
        coordinates: 0xF0,
    });
    let foreign_under = foreign.seal();
    let refused = bag_count_view(
        &store,
        &foreign,
        &mut c.cube,
        Some(&method),
        words,
        &c.table,
        c.view,
        &foreign_under,
        &c.held,
    );
    assert!(
        matches!(refused, Err(ViewFoldRefusal::Frame(_))),
        "{refused:?}"
    );
    assert_eq!(c.cube.stats().programs, before);
}

#[test]
fn a_reference_issued_by_another_store_cannot_execute() {
    let foreign_store = store();
    let store = store();
    let foreign_method = foreign_store.method_ref(CLASS, BAGCOUNT).unwrap();
    let mut c = composed(None);
    let before = c.cube.stats().programs;
    let refused = bag_count_view(
        &store,
        c.table.frames(),
        &mut c.cube,
        Some(&foreign_method),
        words,
        &c.table,
        c.view,
        &c.under,
        &c.held,
    );
    assert!(refused.is_err(), "foreign issuer must not be admitted");
    assert_eq!(c.cube.stats().programs, before);
}

/// lance-graph #2160: caller-retained positions are witnessed by a Frame and
/// returned by identity, order, and repeats. Every borrowed lane is the
/// resident Cube's own allocation; no reader-side lane or tuple bag appears.
#[test]
fn retained_positions_borrow_the_cubes_own_lanes_under_a_frame() {
    let table = table();
    let edges = edges();
    let cube = Cube::new(&table, &table.seal(), TILE, &[edges.as_slice()]).unwrap();
    let under = table.seal();
    let view = bag_view();
    let basis = BasisDigest::registered(&view, CLASS, REV).unwrap();
    let source = CubeLanes::new(&cube, &table, 0, CLASS, REV, basis, [0, 1], READER);
    let mut store = store();
    let binding = bind_cube_lanes(&mut store, &source, &under).expect("registered basis binds");
    let positions = [2_u32, 0, 2];

    // This function's signature is the no-string-on-native-lane-path witness.
    assert!(positional_lane_of(&source, CLASS, REV, 0, &under).is_some());

    let (lanes, returned) = binding
        .borrow_all_at(&store, table.frames(), &source, &positions, &under)
        .expect("current retained positions");
    assert!(std::ptr::eq(returned, positions.as_slice()));
    assert_eq!(returned, &[2, 0, 2]);

    let mut first = Vec::new();
    for item in lanes {
        let (field, lane, presence) = item.expect("bound lane and presence");
        let LaneRef::U32(values) = lane else {
            panic!("a Cube relation lane is u32")
        };
        let addr = positional_lane_of(&source, CLASS, REV, field, &under).unwrap();
        let LaneRef::U32(resident) = source.borrow(&addr).unwrap() else {
            panic!("a Cube relation lane is u32")
        };
        assert!(std::ptr::eq(values.as_ptr(), resident.as_ptr()));
        first.push((field, values.as_ptr(), presence.as_ptr()));
    }
    assert_eq!(first.len(), 2);

    let (lanes, _) = binding
        .borrow_all_at(&store, table.frames(), &source, &positions, &under)
        .expect("second in-place borrow");
    for (item, &(field, values, presence)) in lanes.zip(&first) {
        let (actual_field, lane, actual_presence) = item.unwrap();
        let LaneRef::U32(actual_values) = lane else {
            panic!("a Cube relation lane is u32")
        };
        assert_eq!(actual_field, field);
        assert!(std::ptr::eq(actual_values.as_ptr(), values));
        assert!(std::ptr::eq(actual_presence.as_ptr(), presence));
    }
}

#[test]
fn retained_positions_from_a_stale_frame_are_refused() {
    let mut table = table();
    let edges = edges();
    let cube = Cube::new(&table, &table.seal(), TILE, &[edges.as_slice()]).unwrap();
    let old = table.seal();
    let view = bag_view();
    let basis = BasisDigest::registered(&view, CLASS, REV).unwrap();
    let mut store = store();
    let binding = {
        let source = CubeLanes::new(&cube, &table, 0, CLASS, REV, basis, [0, 1], READER);
        bind_cube_lanes(&mut store, &source, &old).unwrap()
    };
    table.advance(1, 2, vec![(TILE, None)]);
    let source = CubeLanes::new(&cube, &table, 0, CLASS, REV, basis, [0, 1], READER);
    assert!(matches!(
        binding.borrow_all_at(&store, table.frames(), &source, &[0, 1], &old),
        Err(LaneRefusal::Frame(_))
    ));
}

/// The disable-borrow-all-at-frame control must make this test go red: the
/// binding itself remains current, while only the positions' witness is foreign.
#[test]
fn retained_positions_from_a_foreign_frame_are_refused() {
    let table = table();
    let edges = edges();
    let cube = Cube::new(&table, &table.seal(), TILE, &[edges.as_slice()]).unwrap();
    let under = table.seal();
    let view = bag_view();
    let basis = BasisDigest::registered(&view, CLASS, REV).unwrap();
    let source = CubeLanes::new(&cube, &table, 0, CLASS, REV, basis, [0, 1], READER);
    let mut store = store();
    let binding = bind_cube_lanes(&mut store, &source, &under).unwrap();
    let foreign = FrameStore::new(FrameRevisions {
        source: 0xF0,
        relation_map: 0xF0,
        coordinates: 0xF0,
    });
    assert!(matches!(
        binding.borrow_all_at(&store, table.frames(), &source, &[0, 1], &foreign.seal()),
        Err(LaneRefusal::Frame(_))
    ));
}

/// lance-graph #2332: positional CubeLanes bind only under the exact ordered
/// basis registered by DT64. Reordered and absent witnesses are hard refusals.
#[test]
fn registered_source_basis_binds_and_reads_native_positions() {
    let table = table();
    let edges = edges();
    let cube = Cube::new(&table, &table.seal(), TILE, &[edges.as_slice()]).unwrap();
    let under = table.seal();
    let view = bag_view();
    let basis = BasisDigest::registered(&view, CLASS, REV).unwrap();
    let source = CubeLanes::new(&cube, &table, 0, CLASS, REV, basis, [0, 1], READER);
    let mut store = store();
    let binding = bind_cube_lanes(&mut store, &source, &under).unwrap();
    binding
        .check_bound(&store, table.frames(), &source)
        .expect("same registered basis remains valid");
}

#[test]
fn reordered_source_basis_is_refused_before_a_lane_is_read() {
    let table = table();
    let edges = edges();
    let cube = Cube::new(&table, &table.seal(), TILE, &[edges.as_slice()]).unwrap();
    let under = table.seal();
    let mut reordered = bag_view();
    reordered.basis.swap(0, 1);
    let wrong_basis = BasisDigest::of_basis(&reordered.basis);
    let source = CubeLanes::new(&cube, &table, 0, CLASS, REV, wrong_basis, [1, 0], READER);
    let mut store = store();
    assert!(matches!(
        bind_cube_lanes(&mut store, &source, &under),
        Err(LaneRefusal::SourceBasis { class: CLASS })
    ));
}

#[test]
fn missing_source_basis_is_refused_before_a_lane_is_read() {
    let table = table();
    let edges = edges();
    let cube = Cube::new(&table, &table.seal(), TILE, &[edges.as_slice()]).unwrap();
    let under = table.seal();
    let view = bag_view();
    let basis = BasisDigest::registered(&view, CLASS, REV).unwrap();
    let inner = CubeLanes::new(&cube, &table, 0, CLASS, REV, basis, [0, 1], READER);
    let selection = inner.space();
    let source = MissingBasis(inner);
    let mut store = store();
    assert!(matches!(
        bind_source(&mut store, &source, &under, selection),
        Err(LaneRefusal::SourceBasis { class: CLASS })
    ));
}

/// lance-graph #2345: the repeated 1→2 premise remains a second row in one
/// resident relation. Deduction 1→2→3 therefore has bag multiplicity two;
/// nothing transposes, deduplicates, or materializes the native relation.
#[test]
fn a_repeated_premise_counts_twice_in_the_bag() {
    let terms = [1_u64, 2, 3];
    let premises = [(1_u32, 2_u32), (1, 2), (2, 3)];
    let mut table = MapTable::new(1, 1);
    table.advance(
        1,
        1,
        vec![(TILE, Some(LocalMap::prepare(Width::W256, &terms).unwrap()))],
    );
    let mut cube = Cube::new(&table, &table.seal(), TILE, &[premises.as_slice()]).unwrap();
    let left = cube.scan(0).unwrap();
    let left = cube.bind(&table, left, 0, 1).unwrap();
    let right = cube.scan(0).unwrap();
    let right = cube.bind(&table, right, 1, 3).unwrap();
    let view = cube.join(left, 1, right, 0).unwrap();
    let under = cube.frame().clone();
    let held = vec![(0, cube.rel_space(0))];
    let store = store();
    let method = store.method_ref(CLASS, BAGCOUNT).unwrap();
    let native = bag_count_view(
        &store,
        table.frames(),
        &mut cube,
        Some(&method),
        words,
        &table,
        view,
        &under,
        &held,
    )
    .unwrap();

    let mut independent = vec![0_i64; terms.len()];
    for &(a, middle) in &premises {
        if a != 1 {
            continue;
        }
        for &(other_middle, b) in &premises {
            if middle == other_middle && b == 3 {
                independent[usize::try_from(middle).unwrap() - 1] += 1;
            }
        }
    }
    assert_eq!(native, Resolution::Native(independent));
    let Resolution::Native(counts) = native else {
        unreachable!()
    };
    assert_eq!(counts[1], 2, "1→2 held twice, 2→3 once");
    assert_eq!(counts.iter().sum::<i64>(), 2);
    assert_eq!(cube.stats().rows_materialized, 0);
}
