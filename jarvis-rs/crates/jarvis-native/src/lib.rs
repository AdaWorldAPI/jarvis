#![forbid(unsafe_code)]
//! Thin Jarvis composition over resident native authorities.
//!
//! This crate owns no population, frame store, method store, thought slots,
//! provider, scheduler, or durable continuation. A caller composes a virtual
//! [`View`] on the resident [`Cube`]; a store-issued [`MethodRef`] is admitted
//! by the native terminal. There is deliberately no `World`, `Record`,
//! `Transition`, `ThoughtCtx`, or hot-path serialization.
//!
//! [`bag_count_view`] separates an absent method (`Unresolved`) from a native
//! refusal. Only the former is eligible for a later checked-proposal adapter.
//! Frame, residency, admission, shape, and execution refusals are returned
//! unchanged and must never be converted into model permission.

use lance_graph_dt64::dr::{Frame, FrameStore, MapTable};
use lance_graph_dt64::{AlgebraRef, BindStore, CoordSpace, MethodRef};
use lance_graph_xlog::cube::{Cube, CubeRefusal, RelId, View, ViewFoldRefusal};
use lance_graph_xlog::Word;

/// The two lawful non-error exits of native-first resolution.
///
/// `Unresolved` carries no model request and no authority. It only tells the
/// caller that no method was supplied; selecting and checking any external
/// proposal remains a separate boundary concern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution<T> {
    /// An admitted native method produced this result.
    Native(T),
    /// No method was supplied. No native program ran.
    Unresolved,
}

/// Apply an externally computed native contribution while composing a View.
///
/// The contribution is a bind value, not a payload copy or a new state owner.
/// The subsequent admitted terminal still reads only resident cube lanes.
/// `None` exists for the disable-control witness: it must produce a different
/// result whenever the contribution is semantically load-bearing.
pub fn bind_contribution(
    cube: &mut Cube,
    table: &MapTable,
    scan: View,
    column: u8,
    contribution: Option<u32>,
) -> Result<View, CubeRefusal> {
    match contribution {
        #[cfg(not(feature = "disable-external-contribution"))]
        Some(value) => cube.bind(table, scan, column, value),
        #[cfg(feature = "disable-external-contribution")]
        Some(_value) => {
            let _ = (cube, table, column);
            Ok(scan)
        }
        None => Ok(scan),
    }
}

/// Run one admitted bag-count terminal over a composed virtual View.
///
/// Authority remains separate: DT64 owns method admission, DR owns frames and
/// coordinate spaces, and the resident [`MapTable`] owns positions. `cube`
/// supplies the virtual View and its native evaluator. No intermediate rows or
/// JSON are materialized by this function.
#[allow(clippy::too_many_arguments)]
pub fn bag_count_view(
    store: &BindStore,
    frames: &FrameStore,
    cube: &mut Cube,
    method: Option<&MethodRef>,
    words: impl Fn(AlgebraRef) -> Option<Word>,
    table: &MapTable,
    view: View,
    under: &Frame,
    held_spaces: &[(RelId, CoordSpace)],
) -> Result<Resolution<Vec<i64>>, ViewFoldRefusal> {
    let Some(method) = method else {
        return Ok(Resolution::Unresolved);
    };
    cube.bag_count_view_admitted(
        store,
        frames,
        method,
        words,
        table,
        view,
        under,
        held_spaces,
    )
    .map(Resolution::Native)
}
