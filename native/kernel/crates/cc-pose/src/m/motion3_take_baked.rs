//! Port of `src/motion3/take-baked.js` (62 lines at 7ce50923), lane pose-take. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `sourcePatch` (motion3/take-baked.js). Not traced: no run reached it.
pub fn source_patch(arg0: &TVal, edit: &TVal, source_frames: &TVal) -> TVal {
	todo!("motion3/take-baked.js sourcePatch")
}

/// `normalizeBaked` (motion3/take-baked.js). Traced: 1 samples.
pub fn normalize_baked(value: &TVal) -> TVal {
	todo!("motion3/take-baked.js normalizeBaked")
}

/// `applyBaked` (motion3/take-baked.js). Traced: 16 samples.
pub fn apply_baked(take: &TVal) -> TVal {
	todo!("motion3/take-baked.js applyBaked")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("normalizeBaked", |c: &mut Call| -> Res<TVal> { Ok(normalize_baked(c.arg(0))) }),
	("applyBaked", |c: &mut Call| -> Res<TVal> { Ok(apply_baked(c.arg(0))) }),
];
