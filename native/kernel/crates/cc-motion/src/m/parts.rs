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

/// `partBoxes(p)`. Traces: 16 calls reaching 6 of the 6 blocks the corpus reaches (6 in all).
pub fn part_boxes(p: &Prop) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.partBoxes").unwrap_or_else(|| todo!("parts.partBoxes"))
}

/// `partDistance(b, v)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn part_distance(b: &JsVal, v: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.partDistance").unwrap_or_else(|| todo!("parts.partDistance"))
}

/// `partOf(boxes, name, propId, where)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (7 in all).
pub fn part_of(boxes: &JsVal, name: &String, prop_id: &String, where_: &String) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.partOf").unwrap_or_else(|| todo!("parts.partOf"))
}

/// `resolveParts(spec, def)`. Traces: 16 calls reaching 39 of the 41 blocks the corpus reaches (49 in all).
pub fn resolve_parts(spec: &Spec, def: &Def) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.resolveParts").unwrap_or_else(|| todo!("parts.resolveParts"))
}

/// `spanAt(b, x, z)`. Traces: 16 calls reaching 9 of the 9 blocks the corpus reaches (9 in all).
pub fn span_at(b: &JsVal, x: f64, z: f64) -> Res<Option<Vec<f64>>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.spanAt").unwrap_or_else(|| todo!("parts.spanAt"))
}

/// `standOnParts(out, marks)`. Traces: 16 calls reaching 17 of the 17 blocks the corpus reaches (17 in all).
pub fn stand_on_parts(out: &mut JsVal, marks: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.standOnParts").unwrap_or_else(|| todo!("parts.standOnParts"))
}

/// `topAt(b, x, z)`. Traces: 16 calls reaching 3 of the 3 blocks the corpus reaches (3 in all).
pub fn top_at(b: &JsVal, x: f64, z: f64) -> Res<Option<f64>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("parts.topAt").unwrap_or_else(|| todo!("parts.topAt"))
}

/// `topUnder(boxes, x, z, most)`. Traces: 16 calls reaching 6 of the 6 blocks the corpus reaches (7 in all).
pub fn top_under(boxes: &JsVal, x: f64, z: f64, most: &JsVal) -> Res<Option<f64>> {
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
	let result_ = part_boxes(&p);
	call.done(result_)
	}),
	("partOf", |call: &mut Call| {
	let mut boxes: JsVal = call.arg(0);
	let mut name: String = call.arg(1);
	let mut prop_id: String = call.arg(2);
	let mut where_: String = call.arg(3);
	let result_ = part_of(&boxes, &name, &prop_id, &where_);
	call.done(result_)
	}),
	("resolveParts", |call: &mut Call| {
	let mut spec: Spec = call.arg(0);
	let mut def: Def = call.arg(1);
	let result_ = resolve_parts(&spec, &def);
	call.done(result_)
	}),
	("spanAt", |call: &mut Call| {
	let mut b: JsVal = call.arg(0);
	let mut x: f64 = call.arg(1);
	let mut z: f64 = call.arg(2);
	let result_ = span_at(&b, x, z);
	call.done(result_)
	}),
	("standOnParts", |call: &mut Call| {
	let mut out: JsVal = call.arg(0);
	let mut marks: JsVal = call.arg(1);
	let result_ = stand_on_parts(&mut out, &marks);
	call.put(0, &out);
	call.done(result_)
	}),
	("topAt", |call: &mut Call| {
	let mut b: JsVal = call.arg(0);
	let mut x: f64 = call.arg(1);
	let mut z: f64 = call.arg(2);
	let result_ = top_at(&b, x, z);
	call.done(result_)
	}),
	("topUnder", |call: &mut Call| {
	let mut boxes: JsVal = call.arg(0);
	let mut x: f64 = call.arg(1);
	let mut z: f64 = call.arg(2);
	let mut most: JsVal = call.arg(3);
	let result_ = top_under(&boxes, x, z, &most);
	call.done(result_)
	}),
	]
}
