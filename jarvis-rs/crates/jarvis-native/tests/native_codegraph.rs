//! JARVIS-DELTA-01 consumer discriminators.
//!
//! All tuple/span decoding below is test-oracle work over artifact input. The
//! native path retains only View + Frame + relation spaces and returns counts.

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use jarvis_native::{bag_count_view, Resolution};
use lance_graph_codegraph::graph::{CALLS, NODE};
use lance_graph_codegraph::Codegraph;
use lance_graph_contract::class_view::{ClassId, ClassView, WideFieldMask};
use lance_graph_contract::ontology::{DisplayTemplate, FieldRef};
use lance_graph_contract::set_rules::{Population, Truth};
use lance_graph_dt64::{
    view_class, AlgebraRef, Arg, BindStore, ClassSchema, CoordSpace, Effect, Extent, MethodBinding,
    MethodId, SchemaRev, SigRev, ValueDemand,
};
use lance_graph_xlog::cube::{CubeRefusal, RelId, View, ViewFoldRefusal};
use lance_graph_xlog::Word;

const ORIGINAL: &str = include_str!("../examples/fixtures/native_codegraph/jarvis_native.rows.tsv");
const CLASS: u32 = 0x4A41_5653;
const LENS: u32 = 0x4A56;
const BAGCOUNT: MethodId = MethodId(1);
const GROUP: AlgebraRef = AlgebraRef {
    lens: LENS,
    word: 0,
};
const MUL: AlgebraRef = AlgebraRef {
    lens: LENS,
    word: 2,
};
const REV: SchemaRev = SchemaRev(1);
const DENSE_256: usize = 256 * 256 * size_of::<i64>();

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);
static MEASURE: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static ALLOCATED_BYTES: AtomicUsize = AtomicUsize::new(0);
static SAW_DENSE: AtomicBool = AtomicBool::new(false);

struct AllocationObserver;

unsafe impl GlobalAlloc for AllocationObserver {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        self.observe(layout, p);
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(layout) };
        self.observe(layout, p);
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) }
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let out = unsafe { System.realloc(p, layout, new_size) };
        if !out.is_null() && MEASURE.load(Ordering::Relaxed) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(new_size, Ordering::Relaxed);
            if new_size == DENSE_256 {
                SAW_DENSE.store(true, Ordering::Relaxed);
            }
        }
        out
    }
}

impl AllocationObserver {
    fn observe(&self, layout: Layout, p: *mut u8) {
        if !p.is_null() && MEASURE.load(Ordering::Relaxed) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
            if layout.size() == DENSE_256 {
                SAW_DENSE.store(true, Ordering::Relaxed);
            }
        }
    }
}

#[global_allocator]
static ALLOCATOR: AllocationObserver = AllocationObserver;

#[derive(Debug, Default, Clone, Copy)]
struct AllocationDelta {
    allocations: usize,
    bytes: usize,
    saw_dense_256: bool,
}

struct MeasureAllocations;

impl MeasureAllocations {
    fn start() -> Self {
        ALLOCATIONS.store(0, Ordering::Relaxed);
        ALLOCATED_BYTES.store(0, Ordering::Relaxed);
        SAW_DENSE.store(false, Ordering::Relaxed);
        MEASURE.store(true, Ordering::Relaxed);
        Self
    }

    fn finish(self) -> AllocationDelta {
        let out = AllocationDelta {
            allocations: ALLOCATIONS.load(Ordering::Relaxed),
            bytes: ALLOCATED_BYTES.load(Ordering::Relaxed),
            saw_dense_256: SAW_DENSE.load(Ordering::Relaxed),
        };
        MEASURE.store(false, Ordering::Relaxed);
        out
    }
}

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(text: &str) -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("jarvis-delta-01-{}-{serial}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temporary fixture");
        fs::write(dir.join("jarvis_native.rows.tsv"), text).expect("write fixture");
        Self { dir }
    }

    fn write(&self, text: &str) {
        fs::write(self.dir.join("jarvis_native.rows.tsv"), text).expect("update fixture");
    }

    fn text(&self) -> String {
        fs::read_to_string(self.dir.join("jarvis_native.rows.tsv")).expect("read fixture")
    }

    fn open(&self) -> Codegraph {
        Codegraph::open(&self.dir).expect("open Codegraph fixture")
    }

    fn refresh(&self, graph: &mut Codegraph) -> lance_graph_codegraph::RefreshStats {
        graph
            .refresh_crate(&self.dir, "jarvis_native")
            .expect("refresh Codegraph fixture")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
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

fn bag_view() -> BagView {
    BagView {
        basis: (0..3)
            .map(|i| FieldRef::new(format!("urn:jarvis-delta/f{i}"), format!("f{i}")))
            .collect(),
    }
}

fn words(a: AlgebraRef) -> Option<Word> {
    if a.lens != LENS {
        return None;
    }
    match a.word {
        0 => Some(Word::GroupCount),
        2 => Some(Word::MulI64),
        _ => None,
    }
}

fn store() -> BindStore {
    let mut store = BindStore::new();
    store
        .declare_algebra(LENS, REV, Extent::DR64_CUBE, vec![1, 1, 1])
        .expect("declare test lens");
    let step = |target: u8, algebra: AlgebraRef| Effect {
        target,
        algebra,
        args: vec![Arg::Field(0)],
    };
    let binding = MethodBinding {
        id: BAGCOUNT,
        sig_rev: SigRev(1),
        name: "Jarvis Delta test bag count".into(),
        on: WideFieldMask::from_positions(&[0]),
        when: None,
        reads: WideFieldMask::from_positions(&[0]),
        effects: vec![step(1, GROUP), step(1, GROUP), step(2, MUL)],
        population: Population::Bag,
        truth: Truth::TwoValued,
        demand: ValueDemand::Values,
    };
    store
        .register(
            &bag_view(),
            CLASS,
            ClassSchema {
                schema_rev: REV,
                field_count: 3,
                extent: Extent::DR64_CUBE,
            },
            vec![binding],
        )
        .expect("register test class");
    store
}

#[derive(Clone, Copy)]
enum Callee {
    Free(u32),
    Bound(u32),
    Any,
}

#[derive(Clone)]
struct Composition {
    view: View,
    under: lance_graph_dt64::dr::Frame,
    held: Vec<(RelId, CoordSpace)>,
}

fn compose(graph: &mut Codegraph, callee: Callee) -> Composition {
    // Codegraph::open installs resident map ids 0..n in position order. The
    // text interner id returned by id_of is a different domain and can be
    // outside that map; do not use it as a blind Cube::bind value.
    let bound_id = match callee {
        Callee::Bound(p) => Some(p),
        _ => None,
    };
    let (view, under, held) = graph.with_cube(|cube, table| {
        let nodes = cube.scan(NODE).expect("scan NODE");
        let calls = cube.scan(CALLS).expect("scan CALLS");
        let calls = match callee {
            Callee::Free(p) => {
                let callees = cube.add_set(table, &[p]).expect("callee set");
                cube.restrict(calls, 1, callees).expect("restrict callee")
            }
            Callee::Bound(_) => cube
                .bind(table, calls, 1, bound_id.expect("bound id"))
                .expect("bind callee"),
            Callee::Any => calls,
        };
        let view = cube.join(nodes, 0, calls, 0).expect("join callers");
        let under = cube.frame().clone();
        let held = vec![(NODE, cube.rel_space(NODE)), (CALLS, cube.rel_space(CALLS))];
        (view, under, held)
    });
    Composition { view, under, held }
}

fn fold(
    graph: &Codegraph,
    store: &BindStore,
    composition: &Composition,
) -> Result<Vec<i64>, ViewFoldRefusal> {
    let method = store.method_ref(CLASS, BAGCOUNT).expect("method");
    let result = bag_count_view(
        store,
        graph.table().frames(),
        graph.cube(),
        Some(&method),
        words,
        graph.table(),
        composition.view,
        &composition.under,
        &composition.held,
    )?;
    let Resolution::Native(counts) = result else {
        panic!("method must resolve")
    };
    Ok(counts)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ArtifactRow {
    predicate: String,
    subject: String,
    object: String,
    start: u32,
    end: u32,
}

fn artifact_rows(text: &str) -> Vec<ArtifactRow> {
    text.lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            assert_eq!(fields.len(), 7, "artifact schema");
            ArtifactRow {
                predicate: fields[0].into(),
                subject: fields[1].into(),
                object: fields[2].into(),
                start: fields[5].parse().unwrap_or(0),
                end: fields[6].parse().unwrap_or(0),
            }
        })
        .collect()
}

fn oracle(text: &str, object: Option<&str>) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for row in artifact_rows(text) {
        if row.predicate == "CALLS_RESOLVED" && object.is_none_or(|target| row.object == target) {
            *out.entry(row.subject).or_insert(0) += 1;
        }
    }
    out
}

fn spans(text: &str, object: &str) -> Vec<(String, u32, u32)> {
    artifact_rows(text)
        .into_iter()
        .filter(|row| row.predicate == "CALLS_RESOLVED" && row.object == object)
        .map(|row| (row.subject, row.start, row.end))
        .collect()
}

fn assert_counts_by_symbol(graph: &Codegraph, counts: &[i64], expected: &BTreeMap<String, i64>) {
    let domain = counts.len().max(graph.words() * 64);
    let mut full = vec![0_i64; domain];
    full[..counts.len()].copy_from_slice(counts);
    for (p, &count) in full.iter().enumerate() {
        let want = graph
            .symbol(p as u32)
            .and_then(|name| expected.get(name))
            .copied()
            .unwrap_or(0);
        assert_eq!(count, want, "count at symbol position {p}");
    }
}

fn value(graph: &Codegraph, counts: &[i64], symbol: &str) -> i64 {
    counts[graph.pos(symbol).expect("symbol position") as usize]
}

fn relocation_and_refresh() {
    let fixture = Fixture::new(ORIGINAL);
    let mut graph = fixture.open();
    let run = graph.pos("jarvis_native::run").expect("run");
    let alpha = graph.pos("jarvis_native::alpha").expect("alpha");
    assert_ne!(
        graph.id_of(run),
        Some(run),
        "position and interner id differ"
    );

    let original = compose(&mut graph, Callee::Free(alpha));
    let store = store();
    let counts = fold(&graph, &store, &original).expect("original fold");
    assert_counts_by_symbol(
        &graph,
        &counts,
        &oracle(ORIGINAL, Some("jarvis_native::alpha")),
    );
    assert_eq!(value(&graph, &counts, "jarvis_native::run"), 2);

    let unfiltered = compose(&mut graph, Callee::Any);
    let unfiltered = fold(&graph, &store, &unfiltered).expect("alpha-only bypass");
    assert_eq!(value(&graph, &unfiltered, "jarvis_native::run"), 3);
    assert_counts_by_symbol(&graph, &unfiltered, &oracle(ORIGINAL, None));

    let unchanged = fixture.refresh(&mut graph);
    assert_eq!(unchanged.edges_added, 0);
    assert_eq!(unchanged.edges_retired, 0);
    assert_eq!(original.held, compose(&mut graph, Callee::Free(alpha)).held);
    assert_eq!(fold(&graph, &store, &original).unwrap(), counts);

    let moved_text = ORIGINAL.replace(
        "CALLS_RESOLVED\tjarvis_native::run\tjarvis_native::alpha\tCOMPILER\tjarvis_native/src/lib.rs\t9\t12",
        "CALLS_RESOLVED\tjarvis_native::run\tjarvis_native::alpha\tCOMPILER\tjarvis_native/src/lib.rs\t10\t12",
    );
    let old_spans = spans(ORIGINAL, "jarvis_native::alpha");
    fixture.write(&moved_text);
    let moved = fixture.refresh(&mut graph);
    assert_eq!((moved.edges_added, moved.edges_retired), (0, 0));
    assert_eq!(original.held, compose(&mut graph, Callee::Free(alpha)).held);
    let old_view_after_move = fold(&graph, &store, &original)
        .expect("source-only refresh leaves the old relational count admissible");
    assert_eq!(old_view_after_move, counts);
    let new_spans = spans(&fixture.text(), "jarvis_native::alpha");
    assert_ne!(old_spans, new_spans, "old source citation is stale");
    assert_eq!(
        new_spans,
        vec![
            ("jarvis_native::run".into(), 5, 8),
            ("jarvis_native::run".into(), 10, 12),
        ]
    );
    let clean = fixture.open();
    let mut clean_for_compose = fixture.open();
    let clean_counts = fold(
        &clean,
        &store,
        &compose(&mut clean_for_compose, Callee::Free(alpha)),
    );
    assert!(
        clean_counts.is_err(),
        "composition must belong to its own graph"
    );
    let mut clean = fixture.open();
    let clean_composition = compose(&mut clean, Callee::Free(alpha));
    let clean_counts = fold(&clean, &store, &clean_composition).expect("clean reopen");
    assert_counts_by_symbol(
        &clean,
        &clean_counts,
        &oracle(&moved_text, Some("jarvis_native::alpha")),
    );

    let one_text = moved_text.replace(
        "CALLS_RESOLVED\tjarvis_native::run\tjarvis_native::alpha\tCOMPILER\tjarvis_native/src/lib.rs\t10\t12\n",
        "",
    );
    fixture.write(&one_text);
    let retired = fixture.refresh(&mut graph);
    // One CALLS retirement also retires its RCONF and RPOSS projections.
    assert_eq!((retired.edges_added, retired.edges_retired), (0, 3));
    let refusal = fold(&graph, &store, &original).expect_err("stale CALLS space");
    assert!(matches!(refusal, ViewFoldRefusal::Space { rel: CALLS, .. }));
    let one = compose(&mut graph, Callee::Free(alpha));
    let one_counts = fold(&graph, &store, &one).expect("recompose after retirement");
    assert_eq!(value(&graph, &one_counts, "jarvis_native::run"), 1);
    assert_counts_by_symbol(
        &graph,
        &one_counts,
        &oracle(&one_text, Some("jarvis_native::alpha")),
    );

    let zero_text = one_text.replace(
        "CALLS_RESOLVED\tjarvis_native::run\tjarvis_native::alpha\tCOMPILER\tjarvis_native/src/lib.rs\t5\t8\n",
        "",
    );
    fixture.write(&zero_text);
    assert_eq!(fixture.refresh(&mut graph).edges_retired, 3);
    assert!(matches!(
        fold(&graph, &store, &one),
        Err(ViewFoldRefusal::Space { rel: CALLS, .. })
    ));
    let zero = compose(&mut graph, Callee::Free(alpha));
    let zero_counts = fold(&graph, &store, &zero).expect("last clear");
    assert!(zero_counts.iter().all(|&c| c == 0));
    let beta = compose(&mut graph, Callee::Any);
    let beta_counts = fold(&graph, &store, &beta).expect("beta remains");
    assert_eq!(value(&graph, &beta_counts, "jarvis_native::run"), 1);

    fixture.write(ORIGINAL);
    assert_eq!(fixture.refresh(&mut graph).edges_added, 6);
    let restored = compose(&mut graph, Callee::Free(alpha));
    let restored_counts = fold(&graph, &store, &restored).expect("restore original");
    assert_eq!(restored_counts, counts, "no phantom duplicates");

    let with_reference = ORIGINAL.replace(
        "CRATE\tjarvis_native\tCOMPLETE",
        "REFERENCES\tjarvis_native::run\tjarvis_native::alpha\tCOMPILER\tjarvis_native/src/lib.rs\t30\t32\nCRATE\tjarvis_native\tCOMPLETE",
    );
    fixture.write(&with_reference);
    let reference = fixture.refresh(&mut graph);
    assert_eq!((reference.edges_added, reference.edges_retired), (0, 0));
    assert_eq!(fold(&graph, &store, &restored).unwrap(), counts);
    // Two CALLS_RESOLVED rows plus the new REFERENCES row are confirmed sites.
    assert_eq!(graph.references(alpha).confirmed, 3);

    println!(
        "relocation: count=2, edges added/retired=0/0, old spans={old_spans:?}, new spans={new_spans:?}; old count admitted, stale citation rejected by oracle"
    );
}

fn redistribution_text(variant_b: bool) -> String {
    let mut text =
        String::from("#version 2\n#schema predicate\tsubject\tobject\tgrade\tfile\tstart\tend\n");
    for (i, name) in ["run", "alpha", "beta", "helper"].iter().enumerate() {
        let start = 1 + i * 20;
        text.push_str(&format!(
            "DEFINES\tjarvis_native::{name}\tjarvis_native::{name}\tCOMPILER\tjarvis_native/src/lib.rs\t{start}\t{}\n",
            start + 19
        ));
    }
    let calls = if variant_b {
        [
            ("run", "alpha", 5),
            ("helper", "alpha", 50),
            ("helper", "alpha", 54),
            ("run", "beta", 13),
        ]
    } else {
        [
            ("run", "alpha", 5),
            ("run", "alpha", 9),
            ("helper", "alpha", 50),
            ("run", "beta", 13),
        ]
    };
    for (caller, target, start) in calls {
        text.push_str(&format!(
            "CALLS_RESOLVED\tjarvis_native::{caller}\tjarvis_native::{target}\tCOMPILER\tjarvis_native/src/lib.rs\t{start}\t{}\n",
            start + 3
        ));
    }
    text.push_str("CRATE\tjarvis_native\tCOMPLETE\tCOMPILER\t-\t-\t-\n");
    text
}

fn redistribution() {
    let a_text = redistribution_text(false);
    let b_text = redistribution_text(true);
    let fixture = Fixture::new(&a_text);
    let mut graph = fixture.open();
    let alpha = graph.pos("jarvis_native::alpha").expect("alpha");
    let store = store();
    let a = compose(&mut graph, Callee::Free(alpha));
    let a_counts = fold(&graph, &store, &a).expect("fixture A");
    assert_eq!(value(&graph, &a_counts, "jarvis_native::run"), 2);
    assert_eq!(value(&graph, &a_counts, "jarvis_native::helper"), 1);

    fixture.write(&b_text);
    let stats = fixture.refresh(&mut graph);
    // One CALLS occurrence moves from run to helper; RCONF/RPOSS move with it.
    assert_eq!((stats.edges_added, stats.edges_retired), (3, 3));
    assert!(matches!(
        fold(&graph, &store, &a),
        Err(ViewFoldRefusal::Space { rel: CALLS, .. })
    ));
    let b = compose(&mut graph, Callee::Free(alpha));
    let b_counts = fold(&graph, &store, &b).expect("fixture B");
    assert_eq!(value(&graph, &b_counts, "jarvis_native::run"), 1);
    assert_eq!(value(&graph, &b_counts, "jarvis_native::helper"), 2);
    assert_counts_by_symbol(
        &graph,
        &b_counts,
        &oracle(&b_text, Some("jarvis_native::alpha")),
    );

    let a_total: i64 = a_counts.iter().sum();
    let b_total: i64 = b_counts.iter().sum();
    let a_support = a_counts.iter().filter(|&&c| c > 0).count();
    let b_support = b_counts.iter().filter(|&&c| c > 0).count();
    assert_eq!((a_total, a_support), (b_total, b_support));
    assert_ne!(a_counts, b_counts);

    let mut clean = fixture.open();
    let clean_composition = compose(&mut clean, Callee::Free(alpha));
    let clean_counts =
        fold(&clean, &store, &clean_composition).expect("clean redistribution reopen");
    assert_eq!(clean_counts, b_counts);
    println!(
        "redistribution: A=(2,1), B=(1,2), total={a_total}, support={a_support}; vectors differ"
    );
}

fn has(mask: &[u64], position: u32) -> bool {
    mask[position as usize / 64] & (1_u64 << (position % 64)) != 0
}

fn unknown_target_and_unread_body() {
    let unresolved_text = ORIGINAL.replace(
        "CRATE\tjarvis_native\tCOMPLETE",
        "UNRESOLVED_CALL\tjarvis_native::run\tdynamic\tCOMPILER\tjarvis_native/src/lib.rs\t17\t18\nCRATE\tjarvis_native\tCOMPLETE",
    );
    let fixture = Fixture::new(&unresolved_text);
    let mut graph = fixture.open();
    let run = graph.pos("jarvis_native::run").expect("run");
    let alpha = graph.pos("jarvis_native::alpha").expect("alpha");
    let dynamic = graph.pos("?dynamic").expect("dynamic position");
    let store = store();
    let composition = compose(&mut graph, Callee::Free(alpha));
    let counts = fold(&graph, &store, &composition).expect("confirmed alpha count");
    assert_eq!(value(&graph, &counts, "jarvis_native::run"), 2);
    assert_eq!(graph.callers(alpha).unwrap().sites, 2);
    assert!(has(&graph.callees(run).unwrap().graded.unknown, dynamic));

    fs::write(
        fixture.dir.join("jarvis_native.residuals.tsv"),
        "#version 1\n#schema reason\tsubject\nBODY_NOT_STRUCTURED\tjarvis_native::beta\n",
    )
    .expect("write unread-body residual");
    assert_eq!(fixture.refresh(&mut graph).edges_added, 0);
    let beta = graph.pos("jarvis_native::beta").expect("beta");
    let alpha_callers = graph.callers(alpha).unwrap();
    assert_eq!(alpha_callers.sites, 2);
    assert!(has(&alpha_callers.graded.unknown, beta));
    let beta_callees = graph.callees(beta).unwrap();
    assert_eq!(beta_callees.sites, 0);
    assert!(beta_callees.graded.unknown.iter().any(|&w| w != 0));
    let refreshed = compose(&mut graph, Callee::Free(alpha));
    assert_eq!(fold(&graph, &store, &refreshed).unwrap(), counts);
    println!("unknown target and unread body remain UNKNOWN, not confirmed CALLS multiplicity");
}

fn artifact_row_offsets_move_without_symbol_drift() {
    let fixture = Fixture::new(ORIGINAL);
    fs::write(
        fixture.dir.join("other.rows.tsv"),
        "#version 2\n#schema predicate\tsubject\tobject\tgrade\tfile\tstart\tend\nDEFINES\tother::run\tother::run\tCOMPILER\tother/src/lib.rs\t1\t20\nCALLS_RESOLVED\tother::run\tother::run\tCOMPILER\tother/src/lib.rs\t5\t8\nCRATE\tother\tCOMPLETE\tCOMPILER\t-\t-\t-\n",
    )
    .expect("write second crate");
    let mut graph = fixture.open();
    let alpha = graph.pos("jarvis_native::alpha").expect("alpha");
    let store = store();
    let original = compose(&mut graph, Callee::Free(alpha));
    let counts = fold(&graph, &store, &original).expect("original count");
    let rows = |graph: &Codegraph| {
        (0..graph.rows())
            .filter(|&row| {
                graph.row_predicate(row) == "CALLS_RESOLVED"
                    && graph.row_object(row) == "jarvis_native::alpha"
            })
            .map(|row| (row, graph.row_subject(row).to_owned()))
            .collect::<Vec<_>>()
    };
    let before = rows(&graph);
    let moved_text = ORIGINAL.replace("\t9\t12\n", "\t10\t12\n");
    fixture.write(&moved_text);
    let stats = fixture.refresh(&mut graph);
    assert_eq!((stats.edges_added, stats.edges_retired), (0, 0));
    let after = rows(&graph);
    assert_ne!(before, after, "refreshed crate rows move to the end");
    assert_eq!(before.len(), after.len());
    assert!(before.iter().zip(&after).all(|((_, a), (_, b))| a == b));
    assert_eq!(fold(&graph, &store, &original).unwrap(), counts);

    let mut clean = fixture.open();
    let clean_composition = compose(&mut clean, Callee::Free(alpha));
    let clean_counts = fold(&clean, &store, &clean_composition).expect("clean reopen");
    assert_counts_by_symbol(
        &clean,
        &clean_counts,
        &oracle(&moved_text, Some("jarvis_native::alpha")),
    );
    println!("artifact rows moved {before:?} -> {after:?}; symbol-qualified counts stayed equal");
}

fn boundary_fixture(n: u32) -> String {
    let mut text =
        String::from("#version 2\n#schema predicate\tsubject\tobject\tgrade\tfile\tstart\tend\n");
    for p in 0..n {
        let name = format!("boundary::f{p:03}");
        text.push_str(&format!(
            "DEFINES\t{name}\t{name}\tCOMPILER\tboundary/src/lib.rs\t1\t20\nPUBLIC\t{name}\t{name}\tCOMPILER\tboundary/src/lib.rs\t1\t20\n"
        ));
    }
    for start in [5, 9] {
        text.push_str(&format!(
            "CALLS_RESOLVED\tboundary::f000\tboundary::f{:03}\tCOMPILER\tboundary/src/lib.rs\t{start}\t{}\n",
            n - 1,
            start + 3
        ));
    }
    text.push_str("CRATE\tboundary\tCOMPLETE\tCOMPILER\t-\t-\t-\n");
    text
}

fn boundary() {
    for n in [256_u32, 257] {
        let text = boundary_fixture(n);
        let fixture = Fixture::new(&text);
        let mut graph = fixture.open();
        let callee = graph
            .pos(&format!("boundary::f{:03}", n - 1))
            .expect("callee");
        assert!(
            graph.id_of(callee).expect("interner id") >= n,
            "generated fixture separates interner ids from resident map ids"
        );
        let store = store();
        let free = compose(&mut graph, Callee::Free(callee));
        let measurement = MeasureAllocations::start();
        let free_result = fold(&graph, &store, &free);
        let cold = measurement.finish();
        let bound = compose(&mut graph, Callee::Bound(callee));
        let bound_counts = fold(&graph, &store, &bound).expect("bound singleton parity");
        assert_eq!(value(&graph, &bound_counts, "boundary::f000"), 2);
        assert_counts_by_symbol(
            &graph,
            &bound_counts,
            &oracle(&text, Some(&format!("boundary::f{:03}", n - 1))),
        );

        if n == 256 {
            let free_counts = free_result.expect("256 free-column fold");
            assert_eq!(free_counts, bound_counts);
            assert!(
                cold.saw_dense_256,
                "one 256² i64 scratch allocation: {cold:?}"
            );
            assert!(cold.allocations > 0);
            assert!(cold.bytes >= DENSE_256);
            let measurement = MeasureAllocations::start();
            let warm_counts = fold(&graph, &store, &free).expect("warm free fold");
            let warm = measurement.finish();
            assert_eq!(warm_counts, free_counts);
            assert!(!warm.saw_dense_256, "resident multiplicity table reused");
            println!(
                "256: cold={cold:?}, warm={warm:?}, free==bound, rows_materialized={}",
                graph.cube().stats().rows_materialized
            );
        } else {
            assert!(matches!(
                free_result,
                Err(ViewFoldRefusal::Cube(CubeRefusal::Tiled))
            ));
            assert!(!cold.saw_dense_256);
            println!(
                "257: free-column refusal=Tiled, cold={cold:?}, bound singleton remains correct"
            );
        }
    }
}

#[test]
fn delta_01_consumer_discriminators() {
    relocation_and_refresh();
    redistribution();
    unknown_target_and_unread_body();
    artifact_row_offsets_move_without_symbol_drift();
    boundary();
}
