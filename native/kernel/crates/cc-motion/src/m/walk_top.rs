//! engine-simple/walk-top.js (19 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion walk_top` against the module's traces
//! (each adapter below runs its function on a trace sample).
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::trace::{Adapter, Call};
use crate::types::*;

use super::gait::jv;

// ---- the module's exported values, as the JS has them at load ----
pub const WALK_STRIDE: f64 = 0.75;
pub const WALK_TOP: f64 = 1.625;
const WALK_RATE: f64 = 130.0;

/// `turnOnSpot(s, L, Nt)`: s { kind, N }.
pub fn turn_on_spot(s: &JsVal, l: f64, nt: f64) -> Res<bool> {
	Ok(turn_on_spot_t(s.get("kind").str() == Some("push"), jv::num(s.get("N")), l, nt))
}
/// `turnOnSpot` on its two read fields: push (kind === "push") and N.
pub fn turn_on_spot_t(push: bool, n: f64, l: f64, nt: f64) -> bool {
	push || n - nt >= walk_frames(l)
}

/// `walkFrames(L)`.
pub fn walk_frames(l: f64) -> f64 {
	ceil(l * 24.0 / WALK_TOP + 12.0)
}

/// `walkStep(v, max)`.
pub fn walk_step(v: f64, most: f64) -> Res<f64> {
	Ok(clamp(v * 60.0 / clamp(63.7 + 32.2 * v, 80.0, WALK_RATE), 0.25, most))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("turnOnSpot", |call: &mut Call| {
			let s: JsVal = call.arg(0);
			let l: f64 = call.arg(1);
			let nt: f64 = call.arg(2);
			call.done(turn_on_spot(&s, l, nt))
		}),
		("walkStep", |call: &mut Call| {
			let v: f64 = call.arg(0);
			let most: f64 = call.arg(1);
			call.done(walk_step(v, most))
		}),
	]
}
