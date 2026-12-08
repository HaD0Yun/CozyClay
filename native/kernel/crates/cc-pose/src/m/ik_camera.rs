//! Port of `src/ik-camera.js` (3 lines at 7ce50923), lane pose-ghosts. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `chooseIkEntryPose` (ik-camera.js). Traced: 16 samples.
pub fn choose_ik_entry_pose(arg0: &TVal) -> TVal {
	todo!("ik-camera.js chooseIkEntryPose")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("chooseIkEntryPose", |c: &mut Call| -> Res<TVal> { Ok(choose_ik_entry_pose(c.arg(0))) }),
];
