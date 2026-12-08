//! engine-simple/touch.js (200 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion touch` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const MARGIN: f64 = 0.05;
pub const POINTS: [&str; 4] = ["palm", "back", "edge", "wrist"];

/// `distTo(S, x)`. Traces: 16 calls reaching 12 of the 12 blocks the corpus reaches (12 in all).
pub fn dist_to(s: &JsVal, x: V3) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("touch.distTo").unwrap_or_else(|| todo!("touch.distTo"))
}

/// `inwardAt(S, x)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn inward_at(s: &JsVal, x: V3) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("touch.inwardAt").unwrap_or_else(|| todo!("touch.inwardAt"))
}

/// `meetPoint(pose, i, kind, s)`. Traces: 16 calls reaching 6 of the 6 blocks the corpus reaches (6 in all).
pub fn meet_point(pose: &Pose, i: f64, kind: &String, s: f64) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("touch.meetPoint").unwrap_or_else(|| todo!("touch.meetPoint"))
}

/// `nearestOn(S, x)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn nearest_on(s: &JsVal, x: V3) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("touch.nearestOn").unwrap_or_else(|| todo!("touch.nearestOn"))
}

/// `partShape(look, jn, fr, bs, s)`. Traces: 16 calls reaching 5 of the 5 blocks the corpus reaches (5 in all).
pub fn part_shape(look: &String, jn: f64, fr: &JsVal, bs: f64, s: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("touch.partShape").unwrap_or_else(|| todo!("touch.partShape"))
}

/// `pickTouch(shapes, x, j, kind, s, sh, fore, fingers, near)`. Traces: 16 calls reaching 23 of the 25 blocks the corpus reaches (25 in all).
pub fn pick_touch(shapes: &JsVal, x: V3, j: f64, kind: &String, s: f64, sh: V3, fore: Q, fingers: &JsVal, near: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("touch.pickTouch").unwrap_or_else(|| todo!("touch.pickTouch"))
}

/// `pointOf(j, kind)`. Traces: 16 calls reaching 7 of the 8 blocks the corpus reaches (9 in all).
pub fn point_of(j: f64, kind: &String) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("touch.pointOf").unwrap_or_else(|| todo!("touch.pointOf"))
}

/// `propShapes(p, s, final)`. Traces: 16 calls reaching 9 of the 9 blocks the corpus reaches (10 in all).
pub fn prop_shapes(p: &Prop, s: f64, final_: bool) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("touch.propShapes").unwrap_or_else(|| todo!("touch.propShapes"))
}

/// `touchLeft(D, q, tch, j)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (2 in all).
pub fn touch_left(d: Q, q: Q, tch: &JsVal, j: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("touch.touchLeft").unwrap_or_else(|| todo!("touch.touchLeft"))
}

/// `touchNow(pick, S, x)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (2 in all).
pub fn touch_now(pick: &JsVal, s: &JsVal, x: V3) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("touch.touchNow").unwrap_or_else(|| todo!("touch.touchNow"))
}

/// `touchTurn(q, fore, tch, j)`. Traces: 16 calls reaching 18 of the 19 blocks the corpus reaches (19 in all).
pub fn touch_turn(q: Q, fore: Q, tch: &JsVal, j: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("touch.touchTurn").unwrap_or_else(|| todo!("touch.touchTurn"))
}

/// `towardOn(S, x, y)`. Traces: 16 calls reaching 11 of the 11 blocks the corpus reaches (11 in all).
pub fn toward_on(s: &JsVal, x: V3, y: V3) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("touch.towardOn").unwrap_or_else(|| todo!("touch.towardOn"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("distTo", |call: &mut Call| {
	let mut s: JsVal = call.arg(0);
	let mut x: V3 = call.arg(1);
	let result_ = dist_to(&s, x);
	call.done(result_)
	}),
	("inwardAt", |call: &mut Call| {
	let mut s: JsVal = call.arg(0);
	let mut x: V3 = call.arg(1);
	let result_ = inward_at(&s, x);
	call.done(result_)
	}),
	("meetPoint", |call: &mut Call| {
	let mut pose: Pose = call.arg(0);
	let mut i: f64 = call.arg(1);
	let mut kind: String = call.arg(2);
	let mut s: f64 = call.arg(3);
	let result_ = meet_point(&pose, i, &kind, s);
	call.done(result_)
	}),
	("nearestOn", |call: &mut Call| {
	let mut s: JsVal = call.arg(0);
	let mut x: V3 = call.arg(1);
	let result_ = nearest_on(&s, x);
	call.done(result_)
	}),
	("partShape", |call: &mut Call| {
	let mut look: String = call.arg(0);
	let mut jn: f64 = call.arg(1);
	let mut fr: JsVal = call.arg(2);
	let mut bs: f64 = call.arg(3);
	let mut s: f64 = call.arg(4);
	let result_ = part_shape(&look, jn, &fr, bs, s);
	call.done(result_)
	}),
	("pickTouch", |call: &mut Call| {
	let mut shapes: JsVal = call.arg(0);
	let mut x: V3 = call.arg(1);
	let mut j: f64 = call.arg(2);
	let mut kind: String = call.arg(3);
	let mut s: f64 = call.arg(4);
	let mut sh: V3 = call.arg(5);
	let mut fore: Q = call.arg(6);
	let mut fingers: JsVal = call.arg(7);
	let mut near: JsVal = call.arg(8);
	let result_ = pick_touch(&shapes, x, j, &kind, s, sh, fore, &fingers, &near);
	call.done(result_)
	}),
	("pointOf", |call: &mut Call| {
	let mut j: f64 = call.arg(0);
	let mut kind: String = call.arg(1);
	let result_ = point_of(j, &kind);
	call.done(result_)
	}),
	("propShapes", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut s: f64 = call.arg(1);
	let mut final_: bool = call.arg(2);
	let result_ = prop_shapes(&p, s, final_);
	call.done(result_)
	}),
	("touchLeft", |call: &mut Call| {
	let mut d: Q = call.arg(0);
	let mut q: Q = call.arg(1);
	let mut tch: JsVal = call.arg(2);
	let mut j: f64 = call.arg(3);
	let result_ = touch_left(d, q, &tch, j);
	call.done(result_)
	}),
	("touchNow", |call: &mut Call| {
	let mut pick: JsVal = call.arg(0);
	let mut s: JsVal = call.arg(1);
	let mut x: V3 = call.arg(2);
	let result_ = touch_now(&pick, &s, x);
	call.done(result_)
	}),
	("touchTurn", |call: &mut Call| {
	let mut q: Q = call.arg(0);
	let mut fore: Q = call.arg(1);
	let mut tch: JsVal = call.arg(2);
	let mut j: f64 = call.arg(3);
	let result_ = touch_turn(q, fore, &tch, j);
	call.done(result_)
	}),
	("towardOn", |call: &mut Call| {
	let mut s: JsVal = call.arg(0);
	let mut x: V3 = call.arg(1);
	let mut y: V3 = call.arg(2);
	let result_ = toward_on(&s, x, y);
	call.done(result_)
	}),
	]
}
