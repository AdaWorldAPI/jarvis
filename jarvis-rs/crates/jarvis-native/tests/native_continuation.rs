//! External-crate witness for the thin Jarvis native composition.
//!
//! The materialized nested-loop oracle lives here in the test target only.
//! Production code composes and folds native virtual Views.

use jarvis_native::{bag_count_view, bind_contribution, Resolution};
use lance_graph_contract::class_view::{ClassId, ClassView, WideFieldMask};
use lance_graph_contract::ontology::{DisplayTemplate, FieldRef};
use lance_graph_contract::set_rules::{Population, Truth};
use lance_graph_dt64::dr::{Frame, FrameRevisions, FrameStore, LocalMap, MapTable, Width};
use lance_graph_dt64::{
    view_class, AlgebraRef, Arg, BindStore, ClassSchema, CoordSpace, Effect, Extent,
    MethodBinding, MethodId, SchemaRev, SigRev, ValueDemand,
};
use lance_graph_xlog::cube::{Cube, View, ViewFoldRefusal};
use lance_graph_xlog::Word;

const TILE: u32 = 7;
const CLASS: u32 = 0x4A41_5653;
const LENS: u32 = 0x4A56;
const BAGCOUNT: MethodId = MethodId(1);
const GC0: AlgebraRef = AlgebraRef { lens: LENS, word: 0 };
const GC1: AlgebraRef = AlgebraRef { lens: LENS, word: 1 };
const MUL: AlgebraRef = AlgebraRef { lens: LENS, word: 2 };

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
        if view_class(CLASS) == class { &self.basis } else { &[] }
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

fn store() -> BindStore {
    let mut store = BindStore::new();
    store
        .declare_algebra(LENS, SchemaRev(1), Extent::DR64_CUBE, vec![1, 1, 1])
        .expect("declare test lens");
    let view = BagView {
        basis: (0..3)
            .map(|i| FieldRef::new(format!("urn:jarvis-native/f{i}"), format!("f{i}")))
            .collect(),
    };
    store
        .register(
            &view,
            CLASS,
            ClassSchema {
                schema_rev: SchemaRev(1),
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
    Composed { table, cube, view, under, held }
}

fn fold(c: &mut Composed, store: &BindStore) -> Result<Resolution<Vec<i64>>, ViewFoldRefusal> {
    let method = store.method_ref(CLASS, BAGCOUNT).expect("store-issued method");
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
    assert_eq!(c.cube.stats().rows_materialized, 0, "no tuple population export");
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
    assert_ne!(focused, unfocused, "the external contribution is load-bearing");
}

#[test]
fn stale_frame_is_refused_before_any_program_runs() {
    let store = store();
    let mut c = composed(None);
    let before = c.cube.stats().programs;
    c.table.advance(1, 2, vec![(TILE, None)]);
    let refused = fold(&mut c, &store);
    assert!(matches!(refused, Err(ViewFoldRefusal::Frame(_))), "{refused:?}");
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
    assert!(matches!(refused, Err(ViewFoldRefusal::Frame(_))), "{refused:?}");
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
