//! Executable headless Jarvis consumer over the five native alignment seams.
//!
//! This is not a runtime or a second state owner. The example constructs a
//! resident fixture, then calls the same public Jarvis/native functions an
//! embedding consumer uses. Tuple populations exist only as fixture input and
//! boundary output, never as a native continuation carrier.

use cognitive_shader_driver::{
    PaletteLut, PalettePerturbation, PaletteState, Quad8, PALETTE_LUT_LEN,
};
use jarvis_native::{bag_count_view, Resolution};
use lance_graph_codegraph::graph::{CALLS, NODE};
use lance_graph_codegraph::Codegraph;
use lance_graph_contract::class_view::{ClassId, ClassView, WideFieldMask};
use lance_graph_contract::ontology::{DisplayTemplate, FieldRef};
use lance_graph_contract::set_rules::{Population, Truth};
use lance_graph_dt64::dr::{LocalMap, MapTable, Scope, Width};
use lance_graph_dt64::{
    view_class, AlgebraRef, Arg, BasisDigest, BindStore, ClassSchema, Effect, Extent, LaneRequest,
    LaneSource, MethodBinding, MethodId, RouteAt, SchemaRev, SigRev, ValueDemand,
};
use lance_graph_xlog::cube::{Cube, CubeLanes};
use lance_graph_xlog::Word;

const TILE: u32 = 7;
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
const ROUTE_POSITION: u16 = 4;
const READER: Scope = Scope { id: 9 };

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
            .map(|i| FieldRef::new(format!("urn:jarvis-native/f{i}"), format!("f{i}")))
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
        .expect("declare native example lens");
    let step = |target: u8, algebra: AlgebraRef| Effect {
        target,
        algebra,
        args: vec![Arg::Field(0)],
    };
    let binding = MethodBinding {
        id: BAGCOUNT,
        sig_rev: SigRev(1),
        name: "jarvis native replay bag count".into(),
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
        .expect("register native example class");
    store
}

fn native_view_continuation() {
    let terms = [1_u64, 2, 3];
    // One resident relation, with the repeated premise retained as a bag row.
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
    let mut store = store();
    let method = store.method_ref(CLASS, BAGCOUNT).unwrap();
    let result = bag_count_view(
        &store,
        table.frames(),
        &cube,
        Some(&method),
        words,
        &table,
        view,
        &under,
        &held,
    )
    .unwrap();
    let Resolution::Native(counts) = result else {
        panic!("the registered native method must resolve")
    };
    assert_eq!(counts, [0, 2, 0]);
    assert_eq!(cube.stats().rows_materialized, 0);
    println!(
        "native View continuation: middle-2 bag count = {}",
        counts[1]
    );

    // #2332 supplies the registered positional basis; #2160 borrows the
    // resident lanes at caller-retained positions under the witnessing Frame.
    let basis = BasisDigest::registered(&bag_view(), CLASS, REV).unwrap();
    let source = CubeLanes::new(&cube, &table, 0, CLASS, REV, basis, [0, 1], READER);
    let version = store.route(ROUTE_POSITION, CLASS).unwrap();
    let fields = WideFieldMask::from_positions(&[0, 1]);
    let binding = store
        .bind_lanes(
            &bag_view(),
            source.frames(),
            &source,
            LaneRequest {
                route: RouteAt {
                    position: ROUTE_POSITION,
                    version,
                },
                rev: REV,
                fields: &fields,
                frame: &under,
                scope: READER,
                selection: source.space(),
            },
        )
        .expect("bind the registered positional source basis");
    let positions = [1_u32, 0, 1];
    let (lanes, returned) = binding
        .borrow_all_at(&store, table.frames(), &source, &positions, &under)
        .expect("borrow resident lanes at retained positions");
    assert!(std::ptr::eq(returned, positions.as_slice()));
    assert_eq!(lanes.count(), 2);
    println!("retained positional borrow: {returned:?}, repeats preserved");
}

fn native_codegraph_adoption() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/fixtures/native_codegraph");
    let mut graph = Codegraph::open(&dir).expect("open the resident Codegraph fixture");
    let run = graph.pos("jarvis_native::run").expect("caller position");
    let alpha = graph.pos("jarvis_native::alpha").expect("callee position");
    let independent = (0..graph.rows())
        .filter(|&row| {
            graph.row_predicate(row) == "CALLS_RESOLVED"
                && graph.row_subject(row) == "jarvis_native::run"
                && graph.row_object(row) == "jarvis_native::alpha"
        })
        .count();
    assert_eq!(independent, 2, "fixture oracle sees both CALLS rows");

    // lance-graph #2423 exposes composition without exposing ownership. The
    // native View, Frame, and held relation spaces leave the closure; Cube and
    // MapTable references do not.
    let (view, under, held) = graph.with_cube(|cube, table| {
        let callers = cube.add_set(table, &[run]).expect("caller set");
        let callees = cube.add_set(table, &[alpha]).expect("callee set");
        let nodes = cube.scan(NODE).expect("scan NODE");
        let nodes = cube.restrict(nodes, 0, callers).expect("restrict caller");
        let calls = cube.scan(CALLS).expect("scan CALLS");
        let calls = cube.restrict(calls, 1, callees).expect("restrict callee");
        let view = cube.join(nodes, 0, calls, 0).expect("join caller");
        let under = cube.frame().clone();
        let held = vec![(NODE, cube.rel_space(NODE)), (CALLS, cube.rel_space(CALLS))];
        (view, under, held)
    });

    let store = store();
    let method = store.method_ref(CLASS, BAGCOUNT).unwrap();
    let result = bag_count_view(
        &store,
        graph.table().frames(),
        graph.cube(),
        Some(&method),
        words,
        graph.table(),
        view,
        &under,
        &held,
    )
    .expect("admitted Codegraph continuation");
    let Resolution::Native(counts) = result else {
        panic!("the registered native method must resolve")
    };
    assert_eq!(
        counts[run as usize], independent as i64,
        "native result matches the independent row oracle"
    );
    assert_eq!(graph.cube().stats().rows_materialized, 0);
    println!("Codegraph with_cube adoption: duplicate CALLS bag count = 2");
}

fn law(mut f: impl FnMut(u8, u8) -> u8) -> Box<[u8; PALETTE_LUT_LEN]> {
    let mut entries = vec![0_u8; PALETTE_LUT_LEN];
    for left in 0_u16..=255 {
        for right in 0_u16..=255 {
            entries[(left << 8 | right) as usize] = f(left as u8, right as u8);
        }
    }
    entries.into_boxed_slice().try_into().unwrap()
}

fn native_palette_continuation() {
    // #1336: two relation reads and one perturbation read remain closed P×P→P.
    let relation = law(|a, b| a ^ b);
    let perturb = law(|a, b| a.wrapping_add(b));
    let kernel = PalettePerturbation::new(PaletteLut::new(&relation), PaletteLut::new(&perturb));
    let input = Quad8::new(10, 3, 7, 5);
    let bytes = input.bytes();
    let native = kernel.compose4(
        PaletteState(bytes[0]),
        PaletteState(bytes[1]),
        PaletteState(bytes[2]),
        PaletteState(bytes[3]),
    );
    assert_eq!(native, PaletteState(11));
    println!("closed Palette256 compose4: {}", native.0);

    // #1337: the same resident bytes also drive direct structural product
    // traversal; no 4096-cell Cartesian object is materialized.
    let occupied = Quad8::new(0b0000_0101, 0b0000_1010, 0b0001_0000, 0b1000_0001);
    let (count, sum) = occupied.fold_product((0_usize, 0_u32), |(count, sum), address| {
        (count + 1, sum + u32::from(address.raw()))
    });
    assert_eq!(count, 8);
    println!("direct Quad8 product fold: {count} addresses, raw sum {sum}");
}

fn main() {
    native_view_continuation();
    native_codegraph_adoption();
    native_palette_continuation();
}
