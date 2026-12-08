//! Port of `src/motion/fingertip-pick.js` (21 lines at 7ce50923), lane pose-ghosts. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `pickFingertip` (motion/fingertip-pick.js). Not traced: no run reached it.
pub fn pick_fingertip(candidates: &TVal, is_exposed: &TVal) -> TVal {
	todo!("motion/fingertip-pick.js pickFingertip")
}

/// `claimFingertip` (motion/fingertip-pick.js). Not traced: no run reached it.
pub fn claim_fingertip(event: &TVal, candidates: &TVal, is_exposed: &TVal) -> TVal {
	todo!("motion/fingertip-pick.js claimFingertip")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[

];
