//! engine-simple/terrain.js (27 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion terrain` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `terrainOf(props)`. Traces: 16 calls reaching 5 of the 23 blocks the corpus reaches (26 in all).
pub fn terrain_of(props: &Obj<Prop>) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("terrain.terrainOf").unwrap_or_else(|| todo!("terrain.terrainOf"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("terrainOf", |call: &mut Call| {
	let mut props: Obj<Prop> = call.arg(0);
	let result_ = terrain_of(&props);
	call.done(result_)
	}),
	]
}
