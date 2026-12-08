//! Port of `src/motion/pose-fill.js` (49 lines at 7ce50923), lane pose-take. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `poseKeysSpec` (motion/pose-fill.js). Traced: 16 samples.
pub fn pose_keys_spec(arg0: &TVal) -> TVal {
	todo!("motion/pose-fill.js poseKeysSpec")
}

/// `placementOf` (motion/pose-fill.js). Traced: 16 samples.
pub fn placement_of(entry: &TVal, ik_keys: &TVal, frame: f64) -> TVal {
	todo!("motion/pose-fill.js placementOf")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("poseKeysSpec", |c: &mut Call| -> Res<TVal> { Ok(pose_keys_spec(c.arg(0))) }),
	("placementOf", |c: &mut Call| -> Res<TVal> { Ok(placement_of(c.arg(0), c.arg(1), trace::num(c.arg(2)))) }),
];
