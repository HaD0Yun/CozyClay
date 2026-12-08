//! Port of `src/finger-handles.jsx` (128 lines at 7ce50923), lane pose-ghosts. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `useFingerEdit` (finger-handles.jsx). Not traced: no run reached it.
pub fn use_finger_edit(ik_focus: &TVal, fk_joints: &TVal) -> TVal {
	todo!("finger-handles.jsx useFingerEdit")
}

/// `FingerHandles` (finger-handles.jsx). Not traced: no run reached it.
pub fn finger_handles(arg0: &TVal) -> TVal {
	todo!("finger-handles.jsx FingerHandles")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[

];
