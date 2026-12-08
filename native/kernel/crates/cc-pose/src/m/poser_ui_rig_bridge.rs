//! Port of `src/poser/ui/rig-bridge.js` (124 lines at 7ce50923), lane pose-ghosts. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `createRigBridge` (poser/ui/rig-bridge.js). Not traced: no run reached it.
pub fn create_rig_bridge(rig: &TVal, model: &TVal, poser: &TVal) -> TVal {
	todo!("poser/ui/rig-bridge.js createRigBridge")
}

/// `sameSignature` (poser/ui/rig-bridge.js). Not traced: no run reached it.
pub fn same_signature(a: &TVal, b: &TVal, eps: &TVal) -> TVal {
	todo!("poser/ui/rig-bridge.js sameSignature")
}

/// `poserSupports` (poser/ui/rig-bridge.js). Not traced: no run reached it.
pub fn poser_supports(model: &TVal) -> TVal {
	todo!("poser/ui/rig-bridge.js poserSupports")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[

];
