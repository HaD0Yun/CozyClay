//! engine-simple/foot-turn.js (36 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion foot_turn` against the module's traces
//! (each adapter below runs its function on a trace sample; its result is three functions, checked through
//! gait.locomote's traces).
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::gait::jv;
use super::solve::TOE;

/// A foot of the stepper: { g: [x, z] under its ankle, yaw }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GFoot {
	pub g: [f64; 2],
	pub yaw: f64,
}

fn dir2(yaw: f64) -> [f64; 2] {
	[sin(yaw), cos(yaw)]
}

/// What a foot's plant is as it lands: { to, sf, closes }.
#[derive(Clone, Copy, Debug)]
pub struct Land {
	pub to: GFoot,
	pub sf: f64,
	pub closes: bool,
}

/// footTurn's `step` result: { from, land, sf }.
#[derive(Clone, Copy, Debug)]
pub struct Stepped {
	pub from: GFoot,
	pub land: Land,
	pub sf: f64,
}

/// `footTurn(yawAt, T, pivot)`: the functions turned, stand, step; yawAt is given at each call.
#[derive(Clone, Copy, Debug)]
pub struct FootTurn {
	pub t: f64,
	pub pivot: f64,
}

impl FootTurn {
	/// turned(at, t, most = pivot) -> (the foot, whether it is a new one: the JS's `!== at`).
	pub fn turned(&self, yaw_at: &dyn Fn(f64) -> f64, at: GFoot, t: f64, most: f64) -> (GFoot, bool) {
		let e = wrap(yaw_at(t) - at.yaw);
		let x = if e.abs() > most { e - sign(e) * most } else { 0.0 };
		let [s0, c0] = dir2(at.yaw);
		let [s1, c1] = dir2(at.yaw + x);
		if x != 0.0 && !x.is_nan() {
			(GFoot { g: [at.g[0] + (s0 - s1) * TOE[2], at.g[1] + (c0 - c1) * TOE[2]], yaw: at.yaw + x }, true)
		} else {
			(at, false)
		}
	}
	fn closing(&self, t1: f64, t: f64) -> f64 {
		self.pivot * (1.0 - smooth((t - t1) / max(1.0, self.t - 1.0 - t1)))
	}
	/// stand(stood, last, t): last = (its t1, its land closes) of the step that planted it.
	pub fn stand(&self, yaw_at: &dyn Fn(f64) -> f64, stood: GFoot, last: Option<(f64, bool)>, t: f64) -> GFoot {
		let most = match last {
			Some((t1, true)) => self.closing(t1, t),
			_ => self.pivot,
		};
		self.turned(yaw_at, stood, t, most).0
	}
	/// step(from, to, t0, t1, closes, sf): `to.yaw` is changed in place as the JS does.
	pub fn step(&self, yaw_at: &dyn Fn(f64) -> f64, from: GFoot, to: &mut GFoot, t0: f64, t1: f64, closes: bool, sf: f64) -> Stepped {
		let lift = self.turned(yaw_at, from, t0, self.pivot).0;
		let e = wrap(yaw_at(t1) - to.yaw);
		if !closes && e.abs() > self.pivot {
			to.yaw += e - sign(e) * self.pivot;
		}
		let to_now = *to;
		let mut land = Land { to: if closes { self.turned(yaw_at, to_now, t1, self.pivot).0 } else { to_now }, sf: 0.0, closes };
		let along = |y: f64| {
			let [ys, yc] = dir2(y);
			clamp01(((to_now.g[0] - from.g[0]) * ys + (to_now.g[1] - from.g[1]) * yc) / 0.5)
		};
		let moves = [0.0, 1.0, 2.0].iter().any(|i| self.turned(yaw_at, to_now, t1 + i, if closes { self.closing(t1, t1 + i) } else { self.pivot }).1);
		if !moves {
			land.sf = along(land.to.yaw);
		}
		Stepped { from: lift, land, sf: max(sf, along(lift.yaw)) }
	}
}

/// `footTurn(yawAt, T, pivot)` -> { turned, stand, step } (as JS function values).
pub fn foot_turn(_yaw_at: &mut Callback, t: f64, pivot: f64) -> Res<JsVal> {
	let _ = FootTurn { t, pivot };
	Ok(jv::obj(vec![("turned", jv::func("turned")), ("stand", jv::func("stand")), ("step", jv::func("step"))]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("footTurn", |call: &mut Call| {
		let mut yaw_at = call.callback(0);
		let t: f64 = call.arg(1);
		let pivot: f64 = call.arg(2);
		call.done(foot_turn(&mut yaw_at, t, pivot))
	})]
}
