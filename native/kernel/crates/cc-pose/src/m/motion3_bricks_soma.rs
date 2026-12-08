//! Port of `src/motion3/bricks/soma.js` (45 lines at 7ce50923), lane pose-take. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `somaFK` (motion3/bricks/soma.js). Traced: 16 samples.
pub fn soma_fk(root: &TVal, r: &TVal) -> TVal {
	todo!("motion3/bricks/soma.js somaFK")
}

/// `toCozyPoint` (motion3/bricks/soma.js). Traced: 16 samples.
pub fn to_cozy_point(p: &TVal) -> TVal {
	todo!("motion3/bricks/soma.js toCozyPoint")
}

/// `toSomaPoint` (motion3/bricks/soma.js). Traced: 16 samples.
pub fn to_soma_point(q: &TVal) -> TVal {
	todo!("motion3/bricks/soma.js toSomaPoint")
}

/// `toSomaRot` (motion3/bricks/soma.js). Traced: 16 samples.
pub fn to_soma_rot(r: &TVal) -> TVal {
	todo!("motion3/bricks/soma.js toSomaRot")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("somaFK", |c: &mut Call| -> Res<TVal> { Ok(soma_fk(c.arg(0), c.arg(1))) }),
	("toCozyPoint", |c: &mut Call| -> Res<TVal> { Ok(to_cozy_point(c.arg(0))) }),
	("toSomaPoint", |c: &mut Call| -> Res<TVal> { Ok(to_soma_point(c.arg(0))) }),
	("toSomaRot", |c: &mut Call| -> Res<TVal> { Ok(to_soma_rot(c.arg(0))) }),
];
