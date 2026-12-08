//! engine-simple/reach.js (51 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion reach` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
/// The JS value as JSON (an object or list of objects): parse it, or type it, in this module's port.
pub const LIMBS_JSON: &str = r#"[{"end":7,"root":5,"length":0.5617035618790659,"part":"arm","from":"shoulder","joint":"wrist"},{"end":10,"root":8,"length":0.5617035618790659,"part":"arm","from":"shoulder","joint":"wrist"},{"end":13,"root":11,"length":0.8889923574165064,"part":"leg","from":"hip","joint":"ankle"},{"end":16,"root":14,"length":0.8889927605408137,"part":"leg","from":"hip","joint":"ankle"},{"end":6,"root":5,"length":0.27841521654197043,"part":"upper arm","from":"shoulder","joint":"elbow","exact":true},{"end":9,"root":8,"length":0.27841521654197043,"part":"upper arm","from":"shoulder","joint":"elbow","exact":true}]"#;

/// `reachEntry(c, slot, key, t, more)`. Traces: 16 calls reaching 14 of the 14 blocks the corpus reaches (14 in all).
pub fn reach_entry(c: &Char, slot: f64, key: f64, t: V3, more: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("reach.reachEntry").unwrap_or_else(|| todo!("reach.reachEntry"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("reachEntry", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut slot: f64 = call.arg(1);
	let mut key: f64 = call.arg(2);
	let mut t: V3 = call.arg(3);
	let mut more: JsVal = call.arg(4);
	let result_ = reach_entry(&c, slot, key, t, &more);
	call.done(result_)
	}),
	]
}
