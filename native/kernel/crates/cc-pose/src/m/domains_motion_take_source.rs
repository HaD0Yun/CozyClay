//! Port of `src/domains/motion/take-source.js` (62 lines at 7ce50923), lane pose-take. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `takeSource` (domains/motion/take-source.js). Not traced: no run reached it.
pub fn take_source(take: &TVal, scene_objects: &TVal) -> TVal {
	todo!("domains/motion/take-source.js takeSource")
}

/// `normalizeTakeSource` (domains/motion/take-source.js). Traced: 16 samples.
pub fn normalize_take_source(value: &TVal) -> TVal {
	todo!("domains/motion/take-source.js normalizeTakeSource")
}

/// `compileTakeSource` (domains/motion/take-source.js). Traced: 16 samples.
pub fn compile_take_source(source: &TVal) -> TVal {
	todo!("domains/motion/take-source.js compileTakeSource")
}

/// `savedTakeSource` (domains/motion/take-source.js). Traced: 16 samples.
pub fn saved_take_source(descriptor: &TVal) -> TVal {
	todo!("domains/motion/take-source.js savedTakeSource")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("normalizeTakeSource", |c: &mut Call| -> Res<TVal> { Ok(normalize_take_source(c.arg(0))) }),
	("compileTakeSource", |c: &mut Call| -> Res<TVal> { Ok(compile_take_source(c.arg(0))) }),
	("savedTakeSource", |c: &mut Call| -> Res<TVal> { Ok(saved_take_source(c.arg(0))) }),
];
