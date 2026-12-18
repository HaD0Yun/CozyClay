//! engine-simple/held-reach.js (53 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion held_reach` against the module's traces.
//!
//! Held places carried with the Hips for solve.js (load.js liftOff). Only solve.js calls these.
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::m::solve::jx;
use crate::math::*;
use crate::rig::{j, rig};
use crate::trace::{Adapter, Call};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const EASE: f64 = 6.0;

fn elbow_up() -> f64 {
	rig().rest[j::LEFT_ARM][1] - rig().rest[j::HIPS][1] - len(rig().offset[j::LEFT_FORE_ARM])
}

/// What clear asks of a lifted place: { z, need, gone }.
#[derive(Clone, Copy, Debug)]
pub struct Clear {
	pub z: f64,
	pub need: f64,
	pub gone: f64,
}
/// lifted's [place, top, clear].
#[derive(Clone, Copy, Debug)]
pub struct Up {
	pub t: V3,
	pub top: f64,
	pub clear: Option<Clear>,
}
impl Up {
	pub fn to_js(&self) -> JsVal {
		let c = match self.clear {
			Some(c) => jx::obj(vec![("z", jx::n(c.z)), ("need", jx::n(c.need)), ("gone", jx::n(c.gone))]),
			None => JsVal::Null,
		};
		jx::arr(vec![jx::p3(self.t), jx::n(self.top), c])
	}
	fn from_js(v: &JsVal) -> Up {
		let c = jx::at(v, 2);
		Up {
			t: jx::v3(jx::at(v, 0)),
			top: jx::num(jx::at(v, 1)),
			clear: if jx::truthy(c) { Some(Clear { z: jx::num(c.get("z")), need: jx::num(c.get("need")), gone: jx::num(c.get("gone")) }) } else { None },
		}
	}
}

/// A held hand's place carried with the Hips (L: h.lift; bp: B.p; u_hip: U.hip).
pub fn lifted_of(l: &JsVal, bp: V3, yaw_q: Q, u_hip: Option<V3>, back: f64, drop: f64, mid: V3) -> Up {
	let at = jx::v3(l.get("at"));
	let extra = jx::ov3(l.get("extra"));
	let extra1 = if l.get("extra").is_nullish() { 0.0 } else { jx::or(jx::at(l.get("extra"), 1), 0.0) };
	let top = bp[1] + max(at[1], elbow_up()) + extra1;
	let lc = l.get("clear");
	let out = |t: V3| Up {
		t,
		top: max(top, t[1]),
		clear: if jx::truthy(lc) {
			Some(Clear {
				z: dot(sub(t, bp), q_rotate(yaw_q, Z)) + jx::num(lc.get("dz")),
				need: jx::num(lc.get("need")),
				gone: clamp01((jx::num(l.get("n")) + 1.0) / (EASE + max(jx::num(l.get("bend0")) / 0.09, jx::num(l.get("d0")) / 0.035))),
			})
		} else {
			None
		},
	};
	if jx::truthy(l.get("s0")) {
		let t = add(add(mid, q_rotate(yaw_q, sub(at, jx::v3(l.get("s0"))))), extra.unwrap_or([0.0; 3]));
		return out([t[0], min(t[1], top), t[2]]);
	}
	let h0 = add(jx::ov3(l.get("hip0")).unwrap_or([0.0; 3]), [0.0, -jx::num(l.get("d0")), -jx::or(l.get("back0"), 0.0)]);
	let v = add(add(u_hip.unwrap_or([0.0; 3]), [0.0, -drop, -back]), sub(at, h0));
	out(add(add(bp, q_rotate(yaw_q, v)), extra.unwrap_or([0.0; 3])))
}

/// `lifted(L, B, yawQ, U, back, drop, mid)` on its JS values.
pub fn lifted(l: &JsVal, b: &JsVal, yaw_q: Q, u: &JsVal, back: f64, drop: f64, mid: V3) -> Res<JsVal> {
	Ok(lifted_of(l, jx::v3(b.get("p")), yaw_q, jx::ov3(u.get("hip")), back, drop, mid).to_js())
}

/// Lifted places kept in the reach R of their shoulders sh, by one move for all (None: no place for that hand).
pub fn reached_of(ups: &[Option<Up>], sh: &[V3], r: f64, fwd: V3) -> Vec<Option<V3>> {
	let shi = |i: usize| sh.get(i).copied().unwrap_or([f64::NAN; 3]);
	let past = |pts: &[Option<V3>]| {
		let mut v = vec![0.0];
		v.extend(pts.iter().enumerate().map(|(i, t)| match t {
			Some(t) => len(sub(*t, shi(i))) - r,
			None => 0.0,
		}));
		max_of(&v)
	};
	let by = |pts: &[Option<V3>], d: V3| -> Vec<Option<V3>> { pts.iter().map(|t| t.map(|t| add(t, d))).collect() };
	let plain: Vec<Option<V3>> = ups.iter().map(|u| u.map(|u| u.t)).collect();
	let drawn = by(&plain, mul(fwd, -past(&plain)));
	let clear: Vec<Clear> = ups.iter().filter_map(|u| u.and_then(|u| u.clear)).collect();
	if clear.is_empty() {
		return drawn;
	}
	let mut a = vec![0.0];
	a.extend(clear.iter().map(|c| c.need - c.z));
	let ahead = max_of(&a);
	let room = min_of(&clear.iter().map(|c| c.z + ahead - c.need).collect::<Vec<_>>());
	let mut t = by(&plain, mul(fwd, ahead));
	let far = past(&t);
	let back = min(far, room);
	t = by(&t, mul(fwd, -back));
	if back < far {
		let (mut dy, mut most) = (0.0f64, f64::INFINITY);
		for (i, p) in t.iter().enumerate() {
			let Some(p) = p else { continue };
			let d = sub(*p, shi(i));
			let flat = hypot2(d[0], d[2]);
			let under = -d[1];
			most = min(most, max(0.0, ups[i].unwrap().top - p[1]));
			if under > 0.0 && len(d) > r {
				dy = max(dy, if flat < r { under - sqrt(r * r - flat * flat) } else { under });
			}
		}
		t = by(&t, [0.0, min(dy, most), 0.0]);
		let pt = past(&t);
		t = by(&t, mul(fwd, -pt));
	}
	let g = min_of(&clear.iter().map(|c| c.gone).collect::<Vec<_>>());
	let w = g * g * (3.0 - 2.0 * g);
	drawn.iter().enumerate().map(|(i, p)| p.map(|p| mix_v(p, t[i].unwrap(), w))).collect()
}

/// `reached(ups, sh, R, fwd)` on its JS values (a hand with no place keeps the falsy value it had).
pub fn reached(ups: &JsVal, sh: &JsVal, r: f64, fwd: V3) -> Res<JsVal> {
	let list = jx::items(ups);
	let parsed: Vec<Option<Up>> = list.iter().map(|u| if jx::truthy(u) { Some(Up::from_js(u)) } else { None }).collect();
	let shs: Vec<V3> = jx::items(sh).iter().map(jx::v3).collect();
	let out = reached_of(&parsed, &shs, r, fwd);
	Ok(jx::arr(out.iter().enumerate().map(|(i, p)| p.map(jx::p3).unwrap_or_else(|| list[i].clone())).collect()))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("lifted", |call: &mut Call| {
			let l: JsVal = call.arg(0);
			let b: JsVal = call.arg(1);
			let yaw_q: Q = call.arg(2);
			let u: JsVal = call.arg(3);
			let back: f64 = call.arg(4);
			let drop: f64 = call.arg(5);
			let mid: V3 = call.arg(6);
			call.done(lifted(&l, &b, yaw_q, &u, back, drop, mid))
		}),
		("reached", |call: &mut Call| {
			let ups: JsVal = call.arg(0);
			let sh: JsVal = call.arg(1);
			let r: f64 = call.arg(2);
			let fwd: V3 = call.arg(3);
			call.done(reached(&ups, &sh, r, fwd))
		}),
	]
}
