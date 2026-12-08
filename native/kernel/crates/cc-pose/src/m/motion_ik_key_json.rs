//! Port of `src/motion/ik-key-json.js` (45 lines at 7ce50923), lane pose-rig. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `ikKeyJson` (motion/ik-key-json.js). Not traced: no run reached it.
pub fn ik_key_json(entry: &TVal) -> TVal {
	todo!("motion/ik-key-json.js ikKeyJson")
}

/// `ikTrackKeyFromJson` (motion/ik-key-json.js). Not traced: no run reached it.
pub fn ik_track_key_from_json(key: &TVal) -> TVal {
	todo!("motion/ik-key-json.js ikTrackKeyFromJson")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[

];
