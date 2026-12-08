//! engine-simple/gait-data.js (79 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion gait_data` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const RUN_HIPS: f64 = 0.955;
/// The JS value as JSON (an object or list of objects): parse it, or type it, in this module's port.
pub const WALK_CURVES_JSON: &str = r#"{"side":[-0.0003,[-0.0025,0.0249],[0.0002,0.0003],[-0.0005,0.0007]],"surge":[-0.0031,[-0.0056,-0.0046],[-0.0032,0.0136],[-0.0012,-0.0033]],"height":[1.0379,[0.0013,-0.0031],[-0.0118,0.0055],[-0.0004,-0.0002]],"pelvisYaw":[0.6494,[4.2147,0.9198],[0.4443,0.3141],[-0.1171,0.0189]],"pelvisList":[0.5413,[-3.4492,4.0181],[-0.0948,0.1646],[-0.5466,0.6193]],"chestYaw":[0.2542,[-4.4084,2.0776],[0.2769,0.3588],[0.0301,-0.4608]],"chestList":[2.9496,[-1.7391,0.1268],[0.0102,0.1938],[0.0127,-0.2852]],"wristX":[0.2548,[-0.0238,0.0085],[-0.0053,-0.0042],[-0.0011,0.0007]],"wristY":[-0.1688,[-0.0292,0.0055],[0.0106,-0.0065],[0.0001,0.0005]],"wristZ":[0.0473,[-0.1214,0.0286],[-0.0001,-0.0153],[-0.001,-0.0007]]}"#;
pub const WALK_SPEED: f64 = 1.2;
pub const WALK_WRIST: V3 = [0.27, -0.036, 0.039];

/// `curve(c, ph)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (2 in all).
pub fn curve(c: &JsVal, ph: f64) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("gait-data.curve").unwrap_or_else(|| todo!("gait-data.curve"))
}

/// `runAt(v, walk, run, base)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn run_at(v: f64, walk: &JsVal, run: &JsVal, base: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("gait-data.runAt").unwrap_or_else(|| todo!("gait-data.runAt"))
}

/// `runCurve(n, v, ph)`. Traces: 16 calls reaching 6 of the 7 blocks the corpus reaches (7 in all).
pub fn run_curve(n: &String, v: f64, ph: f64) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("gait-data.runCurve").unwrap_or_else(|| todo!("gait-data.runCurve"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("curve", |call: &mut Call| {
	let mut c: JsVal = call.arg(0);
	let mut ph: f64 = call.arg(1);
	let result_ = curve(&c, ph);
	call.done(result_)
	}),
	("runAt", |call: &mut Call| {
	let mut v: f64 = call.arg(0);
	let mut walk: JsVal = call.arg(1);
	let mut run: JsVal = call.arg(2);
	let mut base: f64 = call.arg(3);
	let result_ = run_at(v, &walk, &run, base);
	call.done(result_)
	}),
	("runCurve", |call: &mut Call| {
	let mut n: String = call.arg(0);
	let mut v: f64 = call.arg(1);
	let mut ph: f64 = call.arg(2);
	let result_ = run_curve(&n, v, ph);
	call.done(result_)
	}),
	]
}
