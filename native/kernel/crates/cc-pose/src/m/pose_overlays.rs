//! Port of `src/pose-overlays.jsx` (17 lines at 7ce50923), lane pose-ghosts. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `PoseOverlays` (pose-overlays.jsx). Not traced: no run reached it.
pub fn pose_overlays(arg0: &TVal) -> TVal {
	todo!("pose-overlays.jsx PoseOverlays")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[

];
