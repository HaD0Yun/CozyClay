//! engine-simple/mass.js (55 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion mass` against the module's traces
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
pub const SOLES_JSON: &str = r#"[[[0.04499990047290378,-0.08729352632990911,0.19988693606101998],[-0.045000099527096216,-0.08729352632990911,0.19988693606101998],[0.045,-0.08729483932050527,-0.06],[-0.045,-0.08729483932050527,-0.06]],[[0.04499990041275777,-0.08729353836254028,0.19988678108893945],[-0.04500009958724223,-0.08729353836254028,0.19988678108893945],[0.045,-0.08729483932050527,-0.06],[-0.045,-0.08729483932050527,-0.06]]]"#;

/// `centreOf(pose, s)`. Traces: 16 calls reaching 10 of the 10 blocks the corpus reaches (10 in all).
pub fn centre_of(pose: &Pose, s: f64) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("mass.centreOf").unwrap_or_else(|| todo!("mass.centreOf"))
}

/// `cornersOf(P, i, s)`. Traces: 16 calls reaching 3 of the 3 blocks the corpus reaches (3 in all).
pub fn corners_of(p: &Pose, i: f64, s: f64) -> Res<Vec<V3>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("mass.cornersOf").unwrap_or_else(|| todo!("mass.cornersOf"))
}

/// `moveInside(p, pts, margin)`. Traces: 16 calls reaching 13 of the 16 blocks the corpus reaches (19 in all).
pub fn move_inside(p: &Vec<f64>, pts: &JsVal, margin: f64) -> Res<Vec<f64>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("mass.moveInside").unwrap_or_else(|| todo!("mass.moveInside"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("centreOf", |call: &mut Call| {
	let mut pose: Pose = call.arg(0);
	let mut s: f64 = call.arg(1);
	let result_ = centre_of(&pose, s);
	call.done(result_)
	}),
	("cornersOf", |call: &mut Call| {
	let mut p: Pose = call.arg(0);
	let mut i: f64 = call.arg(1);
	let mut s: f64 = call.arg(2);
	let result_ = corners_of(&p, i, s);
	call.done(result_)
	}),
	("moveInside", |call: &mut Call| {
	let mut p: Vec<f64> = call.arg(0);
	let mut pts: JsVal = call.arg(1);
	let mut margin: f64 = call.arg(2);
	let result_ = move_inside(&p, &pts, margin);
	call.done(result_)
	}),
	]
}
