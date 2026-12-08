//! Port of `src/range-pin-object-transform.js` (19 lines at 7ce50923), lane pose-drag. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `rangePinObjectMatrixAt` (range-pin-object-transform.js). Traced: 16 samples.
pub fn range_pin_object_matrix_at(object: &TVal, frame: f64, take: &TVal, out: M4) -> M4 {
	todo!("range-pin-object-transform.js rangePinObjectMatrixAt")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("rangePinObjectMatrixAt", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(range_pin_object_matrix_at(c.arg(0), trace::num(c.arg(1)), c.arg(2), trace::m4(c.arg(3))))) }),
];
