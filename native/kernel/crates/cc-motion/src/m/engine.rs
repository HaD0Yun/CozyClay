//! engine-simple/engine.js (437 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion engine` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `buildClip(written, def)`: the whole build, { clip, aux } (carry.js carriedBuild, hand-hold.js planHolds and
/// line-memo.js keepSteps around buildOnce, as the JS nests them). The balance assist is on when the environment has
/// LOWVIS_BALANCE_ASSIST=1, as balance.js reads it. Checked by the whole-engine oracle (PORT-MOTION.md), not by traces.
pub fn build_clip(written: &Spec, def: &Def) -> Res<Built> {
	todo!("engine.buildClip")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![

	]
}
