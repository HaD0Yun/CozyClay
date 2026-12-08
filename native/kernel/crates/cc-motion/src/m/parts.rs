//! engine-simple/parts.js (165 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion parts` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `checkParts(parts, where)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn check_parts(parts: &JsVal, where_: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.checkParts").unwrap_or_else(|| todo!("parts.checkParts"))
}

/// `nearestPart(boxes, v)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn nearest_part(boxes: &JsVal, v: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.nearestPart").unwrap_or_else(|| todo!("parts.nearestPart"))
}

/// `partBoxes(p)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (4 in all).
pub fn part_boxes(p: &Prop) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.partBoxes").unwrap_or_else(|| todo!("parts.partBoxes"))
}

/// `partDistance(b, v)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn part_distance(b: &JsVal, v: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.partDistance").unwrap_or_else(|| todo!("parts.partDistance"))
}

/// `partOf(boxes, name, propId, where)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn part_of(boxes: &JsVal, name: &JsVal, prop_id: &JsVal, where_: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.partOf").unwrap_or_else(|| todo!("parts.partOf"))
}

/// `resolveParts(spec, def)`. Traces: 14 calls reaching 1 of the 1 blocks the corpus reaches (10 in all).
pub fn resolve_parts(spec: &Spec, def: &Def) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.resolveParts").unwrap_or_else(|| todo!("parts.resolveParts"))
}

/// `spanAt(b, x, z)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn span_at(b: &JsVal, x: &JsVal, z: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.spanAt").unwrap_or_else(|| todo!("parts.spanAt"))
}

/// `standOnParts(out, marks)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn stand_on_parts(out: &JsVal, marks: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.standOnParts").unwrap_or_else(|| todo!("parts.standOnParts"))
}

/// `topAt(b, x, z)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn top_at(b: &JsVal, x: &JsVal, z: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.topAt").unwrap_or_else(|| todo!("parts.topAt"))
}

/// `topUnder(boxes, x, z, most)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn top_under(boxes: &JsVal, x: &JsVal, z: &JsVal, most: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.topUnder").unwrap_or_else(|| todo!("parts.topUnder"))
}

/// `withFigure(scene, spec, figure)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn with_figure(scene: &JsVal, spec: &Spec, figure: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.withFigure").unwrap_or_else(|| todo!("parts.withFigure"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("partBoxes", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let out = part_boxes(&p);
	call.done(out)
	}),
	("resolveParts", |call: &mut Call| {
	let mut spec: Spec = call.arg(0);
	let mut def: Def = call.arg(1);
	let out = resolve_parts(&spec, &def);
	call.done(out)
	}),
	]
}
