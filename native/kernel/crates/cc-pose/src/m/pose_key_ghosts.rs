//! Port of `src/pose-key-ghosts.jsx` (86 lines at 7ce50923), lane pose-ghosts. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `ghostOf` (pose-key-ghosts.jsx). Traced: 16 samples.
pub fn ghost_of(rig: &TVal, material: &TVal) -> TVal {
	todo!("pose-key-ghosts.jsx ghostOf")
}

/// `PoseKeyGhosts` (pose-key-ghosts.jsx). Not traced: no run reached it.
pub fn pose_key_ghosts(arg0: &TVal) -> TVal {
	todo!("pose-key-ghosts.jsx PoseKeyGhosts")
}

/// `ghostMaterial` (pose-key-ghosts.jsx). Traced: 1 samples.
pub fn ghost_material() -> TVal {
	todo!("pose-key-ghosts.jsx ghostMaterial")
}

/// `bonesOf` (pose-key-ghosts.jsx). Traced: 16 samples.
pub fn bones_of(root: &TVal) -> TVal {
	todo!("pose-key-ghosts.jsx bonesOf")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("ghostOf", |c: &mut Call| -> Res<TVal> { Ok(ghost_of(c.arg(0), c.arg(1))) }),
	("ghostMaterial", |c: &mut Call| -> Res<TVal> { Ok(ghost_material()) }),
	("bonesOf", |c: &mut Call| -> Res<TVal> { Ok(bones_of(c.arg(0))) }),
];
