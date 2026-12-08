//! Port of `src/motion/find-bone.js` (13 lines at 7ce50923), lane pose-ik. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `findBone` (motion/find-bone.js). Traced: 16 samples.
pub fn find_bone(root: &TVal, name: &str) -> TVal {
	todo!("motion/find-bone.js findBone")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("findBone", |c: &mut Call| -> Res<TVal> { Ok(find_bone(c.arg(0), trace::string(c.arg(1)))) }),
];
