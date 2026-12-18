//! src/motion-v4/track/literal.js (93 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_literal
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only placedTake, the paths an install of a motion reaches.
#![allow(unused_variables, clippy::all)]
use crate::studio::scene::jsx::*;
use cc_motion::math::{cos, sin, sqrt};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

pub type M3 = [[f64; 3]; 3];
fn rad(d: f64) -> f64 {
	d * std::f64::consts::PI / 180.0
}
/// motion3/compiler/math.js rx, ry, rz, mul, apply, quatFromMat, matFromQuat.
pub fn rx(d: f64) -> M3 {
	let t = rad(d);
	let (c, s_) = (cos(t), sin(t));
	[[1.0, 0.0, 0.0], [0.0, c, -s_], [0.0, s_, c]]
}
pub fn ry(d: f64) -> M3 {
	let t = rad(d);
	let (c, s_) = (cos(t), sin(t));
	[[c, 0.0, s_], [0.0, 1.0, 0.0], [-s_, 0.0, c]]
}
pub fn rz(d: f64) -> M3 {
	let t = rad(d);
	let (c, s_) = (cos(t), sin(t));
	[[c, -s_, 0.0], [s_, c, 0.0], [0.0, 0.0, 1.0]]
}
pub fn mul3(x: &M3, y: &M3) -> M3 {
	let mut c = [[0.0; 3]; 3];
	for i in 0..3 {
		for j in 0..3 {
			c[i][j] = x[i][0] * y[0][j] + x[i][1] * y[1][j] + x[i][2] * y[2][j];
		}
	}
	c
}
pub fn apply3(r: &M3, v: [f64; 3]) -> [f64; 3] {
	[r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2], r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2], r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2]]
}
pub fn quat_from_mat(r: &M3) -> [f64; 4] {
	let (m00, m11, m22) = (r[0][0], r[1][1], r[2][2]);
	let tr = m00 + m11 + m22;
	let (x, y, z, w);
	if tr > 0.0 {
		let s_ = 0.5 / sqrt(tr + 1.0);
		w = 0.25 / s_;
		x = (r[2][1] - r[1][2]) * s_;
		y = (r[0][2] - r[2][0]) * s_;
		z = (r[1][0] - r[0][1]) * s_;
	} else if m00 > m11 && m00 > m22 {
		let s_ = 2.0 * sqrt(1.0 + m00 - m11 - m22);
		w = (r[2][1] - r[1][2]) / s_;
		x = 0.25 * s_;
		y = (r[0][1] + r[1][0]) / s_;
		z = (r[0][2] + r[2][0]) / s_;
	} else if m11 > m22 {
		let s_ = 2.0 * sqrt(1.0 + m11 - m00 - m22);
		w = (r[0][2] - r[2][0]) / s_;
		x = (r[0][1] + r[1][0]) / s_;
		y = 0.25 * s_;
		z = (r[1][2] + r[2][1]) / s_;
	} else {
		let s_ = 2.0 * sqrt(1.0 + m22 - m00 - m11);
		w = (r[1][0] - r[0][1]) / s_;
		x = (r[0][2] + r[2][0]) / s_;
		y = (r[1][2] + r[2][1]) / s_;
		z = 0.25 * s_;
	}
	let l = hypot(&[x, y, z, w]);
	[x / l, y / l, z / l, w / l]
}
pub fn mat_from_quat(q: [f64; 4]) -> M3 {
	let [x, y, z, w] = q;
	[
		[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
		[2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
		[2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
	]
}

/// placedTake(raw, placement, meta): the take v3 at a placement (Float32 rot and hips), meta spread last.
pub fn placed_take_v(raw: &JsVal, placement: &JsVal, meta: &JsVal) -> JsVal {
	let frames = or_n(raw.get("frameCount"), 0.0) as usize;
	let bones = arr(raw.get("bones"));
	let bn = bones.len();
	let h = bones.iter().position(|b| b.str() == Some("Hips")).map(|x| x as i64).unwrap_or(-1);
	let yaw = or_n(placement.get("yaw"), 0.0);
	let at = if placement.get("position").is_nullish() { vec![0.0, 0.0, 0.0] } else { arr(placement.get("position")).iter().map(|v| to_number(v)).collect::<Vec<_>>() };
	let at_v = |k: usize| at.get(k).copied().unwrap_or(f64::NAN);
	let sc = or_n(raw.get("scale"), 1.0);
	let origin: Vec<f64> = if sc == 1.0 { at.clone() } else { (0..at.len()).map(|k| { let p = arr(placement.get("position")).get(k).cloned().unwrap_or(U); or_n(&p, 0.0) / sc }).collect() };
	let un_yaw = ry(-yaw);
	let mut rot: Vec<f64> = fl(raw.get("rot")).iter().map(|v| *v as f32 as f64).collect();
	let rh = fl(raw.get("hips"));
	let mut hips = vec![0.0; frames * 3];
	for f in 0..frames {
		let p = [rh.get(f * 3).copied().unwrap_or(f64::NAN), rh.get(f * 3 + 1).copied().unwrap_or(f64::NAN), rh.get(f * 3 + 2).copied().unwrap_or(f64::NAN)];
		if yaw != 0.0 && h >= 0 {
			let i = ((f * bn) as i64 + h) as usize * 4;
			let q = quat_from_mat(&mul3(&un_yaw, &mat_from_quat([rot[i], rot[i + 1], rot[i + 2], rot[i + 3]])));
			for k in 0..4 {
				rot[i + k] = q[k] as f32 as f64;
			}
		}
		let d = [p[0] - origin.get(0).copied().unwrap_or(f64::NAN), p[1] - origin.get(1).copied().unwrap_or(f64::NAN), p[2] - origin.get(2).copied().unwrap_or(f64::NAN)];
		let v = apply3(&un_yaw, d);
		for k in 0..3 {
			hips[f * 3 + k] = v[k] as f32 as f64;
		}
	}
	let mut objects = Ob::new();
	for (id, track) in entries(raw.get("objects")) {
		let mut t = Ob::new();
		if truthy(track.get("pos")) {
			t.set("pos", JsVal::Typed("f32".into(), fl(track.get("pos")).iter().map(|v| *v as f32 as f64).collect()));
			t.set("quat", JsVal::Typed("f32".into(), fl(track.get("quat")).iter().map(|v| *v as f32 as f64).collect()));
			t.set("world", JsVal::Typed("u8".into(), vec![1.0; frames]));
		}
		if truthy(track.get("vis")) {
			t.set("vis", JsVal::Typed("u8".into(), fl(track.get("vis")).iter().map(|v| (*v as i64 & 255) as f64).collect()));
		}
		objects.set(&id, t.done());
	}
	let pz = |k: usize| { let v = at_v(k); if v.is_nan() && at.get(k).is_none() { 0.0 } else { v } };
	let mut ob = Ob::new()
		.with("schema", s("cozyclay.take.v3"))
		.with("fps", n(or_n(raw.get("fps"), 24.0)))
		.with("frameCount", n(frames as f64))
		.with("rig", raw.get("rig").clone())
		.with("bones", a(bones.to_vec()))
		.with("rot", JsVal::Typed("f32".into(), rot))
		.with("hips", JsVal::Typed("f32".into(), hips))
		.with("objects", objects.done())
		.with("placement", o(vec![("position", nums(&[pz(0), pz(1), pz(2)])), ("yaw", n(yaw))]));
	if sc != 1.0 {
		ob.set("scale", n(sc));
	}
	ob.spread(meta).done()
}
/// `placedTake(raw, placement = { position: [0, 0, 0], yaw: 0 }, meta = {})`.
pub fn placed_take(raw: &JsVal, placement: &JsVal, meta: &JsVal) -> Res<JsVal> {
	let pl = if matches!(placement, JsVal::Undef) { o(vec![("position", nums(&[0.0, 0.0, 0.0])), ("yaw", n(0.0))]) } else { placement.clone() };
	Ok(placed_take_v(raw, &pl, if matches!(meta, JsVal::Undef) { &NULL } else { meta }))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("placedTake", |call: &mut Call| {
		let raw: JsVal = call.arg(0);
		let placement: JsVal = call.arg(1);
		let meta: JsVal = call.arg(2);
		let result_ = placed_take(&raw, &placement, &meta);
		call.done(result_)
	})]
}
