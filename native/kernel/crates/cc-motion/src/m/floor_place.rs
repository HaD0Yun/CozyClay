//! engine-simple/floor-place.js (30 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion floor_place` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `resolveFloor(spec, def)`. Traces: 16 calls reaching 5 of the 5 blocks the corpus reaches (14 in all).
pub fn resolve_floor(spec: &Spec, def: &Def) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("floor-place.resolveFloor").unwrap_or_else(|| todo!("floor-place.resolveFloor"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("resolveFloor", |call: &mut Call| {
	let mut spec: Spec = call.arg(0);
	let mut def: Def = call.arg(1);
	let result_ = resolve_floor(&spec, &def);
	call.done(result_)
	}),
	]
}
