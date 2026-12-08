//! Port of `src/pose-entry.js` (67 lines at 7ce50923), lane pose-ghosts. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `planPoseEntry` (pose-entry.js). Traced: 16 samples.
pub fn plan_pose_entry(characters: &TVal, active_char: &TVal, refusal: &TVal) -> TVal {
	todo!("pose-entry.js planPoseEntry")
}

/// `pointAt` (pose-entry.js). Traced: 1 samples.
pub fn point_at(point: &str, doc: &TVal) -> TVal {
	todo!("pose-entry.js pointAt")
}

/// `usePoseEntry` (pose-entry.js). Not traced: no run reached it.
pub fn use_pose_entry(arg0: &TVal) -> TVal {
	todo!("pose-entry.js usePoseEntry")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("planPoseEntry", |c: &mut Call| -> Res<TVal> { Ok(plan_pose_entry(c.arg(0), c.arg(1), c.arg(2))) }),
	("pointAt", |c: &mut Call| -> Res<TVal> { Ok(point_at(trace::string(c.arg(0)), c.arg(1))) }),
];
