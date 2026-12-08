//! engine-simple/prop-keys.js (41 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion prop_keys` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `eased(k, f, from)`. Traces: 16 calls reaching 4 of the 4 blocks the corpus reaches (5 in all).
pub fn eased(k: &PropKey, f: f64, from: f64) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("prop-keys.eased").unwrap_or_else(|| todo!("prop-keys.eased"))
}

/// `keyPose(p, k, f)`. Traces: 16 calls reaching 7 of the 7 blocks the corpus reaches (7 in all).
pub fn key_pose(p: &mut Prop, k: &PropKey, f: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("prop-keys.keyPose").unwrap_or_else(|| todo!("prop-keys.keyPose"))
}

/// `propKeys(acts)`. Traces: 16 calls reaching 7 of the 7 blocks the corpus reaches (7 in all).
pub fn prop_keys(acts: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("prop-keys.propKeys").unwrap_or_else(|| todo!("prop-keys.propKeys"))
}

/// `shownAt(p, f)`. Traces: 16 calls reaching 5 of the 5 blocks the corpus reaches (5 in all).
pub fn shown_at(p: &Prop, f: f64) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("prop-keys.shownAt").unwrap_or_else(|| todo!("prop-keys.shownAt"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("eased", |call: &mut Call| {
	let mut k: PropKey = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut from: f64 = call.arg(2);
	let result_ = eased(&k, f, from);
	call.done(result_)
	}),
	("keyPose", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut k: PropKey = call.arg(1);
	let mut f: f64 = call.arg(2);
	let result_ = key_pose(&mut p, &k, f);
	call.put(0, &p);
	call.done(result_)
	}),
	("propKeys", |call: &mut Call| {
	let mut acts: JsVal = call.arg(0);
	let result_ = prop_keys(&acts);
	call.done(result_)
	}),
	("shownAt", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut f: f64 = call.arg(1);
	let result_ = shown_at(&p, f);
	call.done(result_)
	}),
	]
}
