//! engine-simple/gait.js (316 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion gait` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const STAND_Y: f64 = 1.0307487182617188;

/// `footPose(g, lift, yaw, pitch)`. Traces: 7 calls reaching 5 of the 5 blocks the corpus reaches (5 in all).
pub fn foot_pose(g: &Vec<f64>, lift: f64, yaw: f64, pitch: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("gait.footPose").unwrap_or_else(|| todo!("gait.footPose"))
}

/// `hang(s)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn hang(s: f64) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("gait.hang").unwrap_or_else(|| todo!("gait.hang"))
}

/// `hold(st, n)`. Traces: 14 calls reaching 4 of the 4 blocks the corpus reaches (4 in all).
pub fn hold(st: &Gait, n: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("gait.hold").unwrap_or_else(|| todo!("gait.hold"))
}

/// `home(c, yaw, s)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn home(c: &Vec<f64>, yaw: f64, s: f64) -> Res<Vec<f64>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("gait.home").unwrap_or_else(|| todo!("gait.home"))
}

/// `locomote(st, segs)`. Traces: 16 calls reaching 10 of the 10 blocks the corpus reaches (11 in all).
pub fn locomote(st: &Gait, segs: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("gait.locomote").unwrap_or_else(|| todo!("gait.locomote"))
}

/// `shuffle(st, N, { to, yaw, steps, burst, first, end, stepFrames, ease: curve })`. Traces: 5 calls reaching 14 of the 22 blocks the corpus reaches (27 in all).
pub fn shuffle(a0: &JsVal, a1: f64, a2: &JsVal, a3: &JsVal, a4: &JsVal, a5: &JsVal, a6: &JsVal, a7: &JsVal, a8: &JsVal, a9: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("gait.shuffle").unwrap_or_else(|| todo!("gait.shuffle"))
}

/// `standB(st)`. Traces: 8 calls reaching 2 of the 2 blocks the corpus reaches (2 in all).
pub fn stand_b(st: &Gait) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("gait.standB").unwrap_or_else(|| todo!("gait.standB"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("footPose", |call: &mut Call| {
	let mut g: Vec<f64> = call.arg(0);
	let mut lift: f64 = call.arg(1);
	let mut yaw: f64 = call.arg(2);
	let mut pitch: f64 = call.arg(3);
	let out = foot_pose(&g, lift, yaw, pitch);
	call.done(out)
	}),
	("hang", |call: &mut Call| {
	let mut s: f64 = call.arg(0);
	let out = hang(s);
	call.done(out)
	}),
	("hold", |call: &mut Call| {
	let mut st: Gait = call.arg(0);
	let mut n: f64 = call.arg(1);
	let out = hold(&st, n);
	call.done(out)
	}),
	("home", |call: &mut Call| {
	let mut c: Vec<f64> = call.arg(0);
	let mut yaw: f64 = call.arg(1);
	let mut s: f64 = call.arg(2);
	let out = home(&c, yaw, s);
	call.done(out)
	}),
	("locomote", |call: &mut Call| {
	let mut st: Gait = call.arg(0);
	let mut segs: JsVal = call.arg(1);
	let out = locomote(&st, &segs);
	call.done(out)
	}),
	("shuffle", |call: &mut Call| {
	let mut a0: JsVal = call.arg(0);
	let mut a1: f64 = call.arg(1);
	let mut a2: JsVal = call.arg(2);
	let mut a3: JsVal = call.arg(3);
	let mut a4: JsVal = call.arg(4);
	let mut a5: JsVal = call.arg(5);
	let mut a6: JsVal = call.arg(6);
	let mut a7: JsVal = call.arg(7);
	let mut a8: JsVal = call.arg(8);
	let mut a9: JsVal = call.arg(9);
	let out = shuffle(&a0, a1, &a2, &a3, &a4, &a5, &a6, &a7, &a8, &a9);
	call.done(out)
	}),
	("standB", |call: &mut Call| {
	let mut st: Gait = call.arg(0);
	let out = stand_b(&st);
	call.done(out)
	}),
	]
}
