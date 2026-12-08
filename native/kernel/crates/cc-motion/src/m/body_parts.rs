//! engine-simple/body-parts.js (36 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion body_parts` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `bodyLook(name)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn body_look(name: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("body-parts.bodyLook").unwrap_or_else(|| todo!("body-parts.bodyLook"))
}

/// `bodyPartOf(look, name, who, where)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn body_part_of(look: &JsVal, name: &JsVal, who: &JsVal, where_: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("body-parts.bodyPartOf").unwrap_or_else(|| todo!("body-parts.bodyPartOf"))
}

/// `bodyParts(name)`. Traces: 7 calls reaching 2 of the 11 blocks the corpus reaches (11 in all).
pub fn body_parts(name: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("body-parts.bodyParts").unwrap_or_else(|| todo!("body-parts.bodyParts"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("bodyParts", |call: &mut Call| {
	let mut name: JsVal = call.arg(0);
	let out = body_parts(&name);
	call.done(out)
	}),
	]
}
