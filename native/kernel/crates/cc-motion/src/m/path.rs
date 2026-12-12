//! engine-simple/path.js (30 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion path` against the module's traces
//! (each adapter below runs its function on a trace sample).
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::trace::{Adapter, Call};
use crate::types::*;

use super::gait::jv;

pub type V2 = [f64; 2];

fn dist2(a: V2, b: V2) -> f64 {
	hypot2(a[0] - b[0], a[1] - b[1])
}
fn mix2(a: V2, b: V2, t: f64) -> V2 {
	[mix(a[0], b[0], t), mix(a[1], b[1], t)]
}
fn yaw_to(a: V2, b: V2) -> f64 {
	atan2(b[0] - a[0], b[1] - a[1])
}

/// A smooth path through points with unit tangents (buildPath's result): at(d) and yaw(d) by arc length.
#[derive(Clone, Debug)]
pub struct Path {
	p: Vec<V2>,
	cum: Vec<f64>,
	pub seg_end: Vec<f64>,
	total: f64,
}

impl Path {
	pub fn at(&self, d: f64) -> V2 {
		let d = clamp(d, 0.0, self.total);
		let mut i = 1;
		while i < self.cum.len().saturating_sub(1) && self.cum[i] < d {
			i += 1;
		}
		// one point and no segment: the JS reads P[1] of undefined (a TypeError); here NaN
		if i >= self.cum.len() {
			return [f64::NAN, f64::NAN];
		}
		let span = self.cum[i] - self.cum[i - 1];
		mix2(self.p[i - 1], self.p[i], if span > 1e-9 { (d - self.cum[i - 1]) / span } else { 0.0 })
	}
	pub fn yaw(&self, d: f64) -> f64 {
		yaw_to(self.at(d - 0.04), self.at(d + 0.04))
	}
}

/// `buildPath(pts, dirs)` on typed points.
pub fn build_path_t(pts: &[V2], dirs: &[V2]) -> Path {
	let mut p = vec![pts[0]];
	let mut cum = vec![0.0];
	let mut seg_end = Vec::new();
	let mut i = 0;
	while i + 1 < pts.len() {
		let (a, b) = (pts[i], pts[i + 1]);
		let c = dist2(a, b);
		for k in 1..=32 {
			let u = k as f64 / 32.0;
			let h00 = 2.0 * pow(u, 3.0) - 3.0 * u * u + 1.0;
			let h10 = pow(u, 3.0) - 2.0 * u * u + u;
			let h01 = 3.0 * u * u - 2.0 * pow(u, 3.0);
			let h11 = pow(u, 3.0) - u * u;
			let q = [0, 1].map(|x| h00 * a[x] + h10 * c * dirs[i][x] + h01 * b[x] + h11 * c * dirs[i + 1][x]);
			let last = *cum.last().unwrap();
			cum.push(last + dist2(*p.last().unwrap(), q));
			p.push(q);
		}
		seg_end.push(*cum.last().unwrap());
		i += 1;
	}
	let total = *cum.last().unwrap();
	Path { p, cum, seg_end, total }
}

/// `buildPath(pts, dirs)` -> { at, segEnd, yaw } (the functions as JS function values).
pub fn build_path(pts: &JsVal, dirs: &JsVal) -> Res<JsVal> {
	let pts: Vec<V2> = jv::list(pts).iter().map(jv::v2).collect();
	let dirs: Vec<V2> = jv::list(dirs).iter().map(jv::v2).collect();
	if pts.is_empty() {
		return Err(Thrown::Other("buildPath of no point".into()));
	}
	let path = build_path_t(&pts, &dirs);
	Ok(jv::obj(vec![("at", jv::func("at")), ("segEnd", jv::nums(&path.seg_end)), ("yaw", jv::func("yaw"))]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("buildPath", |call: &mut Call| {
		let pts: JsVal = call.arg(0);
		let dirs: JsVal = call.arg(1);
		call.done(build_path(&pts, &dirs))
	})]
}
