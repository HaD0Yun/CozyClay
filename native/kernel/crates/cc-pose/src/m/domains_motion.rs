//! Port of `src/domains/motion.js` (969 lines at 7ce50923), lane pose-domain. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `createMotionDomain` (domains/motion.js). Traced: 16 samples.
pub fn create_motion_domain(app_context: &TVal, characters: &TVal) -> TVal {
	todo!("domains/motion.js createMotionDomain")
}

/// `useMotion` (domains/motion.js). Not traced: no run reached it.
pub fn use_motion(app_context: &TVal) -> TVal {
	todo!("domains/motion.js useMotion")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("createMotionDomain", |c: &mut Call| -> Res<TVal> { Ok(create_motion_domain(c.arg(0), c.arg(1))) }),
];
