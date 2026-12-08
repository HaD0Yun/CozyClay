//! Port of `src/motion3/rigs/index.js` (55 lines at 7ce50923), lane pose-rig. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `skeletonFor` (motion3/rigs/index.js). Traced: 1 samples.
pub fn skeleton_for(model: &str) -> TVal {
	todo!("motion3/rigs/index.js skeletonFor")
}

/// `sizedRig` (motion3/rigs/index.js). Not traced: no run reached it.
pub fn sized_rig(model: &TVal, size: &TVal) -> TVal {
	todo!("motion3/rigs/index.js sizedRig")
}

/// `registerRig` (motion3/rigs/index.js). Not traced: no run reached it.
pub fn register_rig(id: &TVal, rig: &TVal) -> TVal {
	todo!("motion3/rigs/index.js registerRig")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("skeletonFor", |c: &mut Call| -> Res<TVal> { Ok(skeleton_for(trace::string(c.arg(0)))) }),
];
