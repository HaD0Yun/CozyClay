//! engine-simple/spec-layers.js (259 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion spec_layers` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
/// A Set in the JS (membership is what it is read for).
pub const BODY: [&str; 10] = ["idle", "walk", "run", "push", "turn", "sit", "stand", "kneel", "lie", "launch"];

/// `bodyCarriers(spec, def)`. Traces: 16 calls reaching 8 of the 8 blocks the corpus reaches (9 in all).
pub fn body_carriers(spec: &Spec, def: &Def) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("spec-layers.bodyCarriers").unwrap_or_else(|| todo!("spec-layers.bodyCarriers"))
}

/// `buildBody(c, acts, F, ctx)`. Traces: 16 calls reaching 182 of the 196 blocks the corpus reaches (201 in all).
pub fn build_body(c: &Char, acts: &JsVal, f: f64, ctx: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("spec-layers.buildBody").unwrap_or_else(|| todo!("spec-layers.buildBody"))
}

/// `buildUpper(id, acts, props, s)`. Traces: 16 calls reaching 89 of the 89 blocks the corpus reaches (91 in all).
pub fn build_upper(id: &String, acts: &JsVal, props: &Obj<Prop>, s: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("spec-layers.buildUpper").unwrap_or_else(|| todo!("spec-layers.buildUpper"))
}

/// `expandRepeats(spec, frames)`. Traces: 16 calls reaching 16 of the 16 blocks the corpus reaches (17 in all).
pub fn expand_repeats(spec: &Spec, frames: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("spec-layers.expandRepeats").unwrap_or_else(|| todo!("spec-layers.expandRepeats"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("bodyCarriers", |call: &mut Call| {
	let mut spec: Spec = call.arg(0);
	let mut def: Def = call.arg(1);
	let result_ = body_carriers(&spec, &def);
	call.done(result_)
	}),
	("buildBody", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut acts: JsVal = call.arg(1);
	let mut f: f64 = call.arg(2);
	let mut ctx: JsVal = call.arg(3);
	let result_ = build_body(&c, &acts, f, &ctx);
	call.done(result_)
	}),
	("buildUpper", |call: &mut Call| {
	let mut id: String = call.arg(0);
	let mut acts: JsVal = call.arg(1);
	let mut props: Obj<Prop> = call.arg(2);
	let mut s: f64 = call.arg(3);
	let result_ = build_upper(&id, &acts, &props, s);
	call.done(result_)
	}),
	("expandRepeats", |call: &mut Call| {
	let mut spec: Spec = call.arg(0);
	let mut frames: f64 = call.arg(1);
	let result_ = expand_repeats(&spec, frames);
	call.done(result_)
	}),
	]
}
