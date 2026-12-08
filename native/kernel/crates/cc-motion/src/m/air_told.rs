//! engine-simple/air-told.js (74 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion air_told` against the module's traces
//! (each adapter below runs its function on a trace sample). The clip is the parsed clip (serializeClip, then
//! JSON.parse), a JS value.
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::rig::{j, rig, JOINT_COUNT};
use crate::trace::{Adapter, Call};
use crate::types::*;

use super::gait::jv;

// ---- the module's exported values, as the JS has them at load ----
/// The JS value as JSON (an object or list of objects): parse it, or type it, in this module's port.
pub const AIR_JSON: &str = r#"{"off":0.03,"rise":0.1,"jolt":1,"most":1.2}"#;
const OFF: f64 = 0.03;
const RISE: f64 = 0.1;
const JOLT: f64 = 1.0;
const MOST: f64 = 1.2;

/// `Array.prototype.slice(start, end)` of a JS array or typed array (negative indices from the end), as numbers.
pub fn slice(v: &JsVal, start: i64, end: i64) -> Vec<f64> {
	let n = jv::len(v) as i64;
	let fix = |x: i64| if x < 0 { (n + x).max(0) } else { x.min(n) };
	let (a, b) = (fix(start), fix(end));
	(a..b.max(a)).map(|i| jv::f(v, i as usize)).collect()
}
fn v3_of(x: &[f64]) -> V3 {
	[x.first().copied().unwrap_or(f64::NAN), x.get(1).copied().unwrap_or(f64::NAN), x.get(2).copied().unwrap_or(f64::NAN)]
}
fn q4_of(x: &[f64]) -> Q {
	[x.first().copied().unwrap_or(f64::NAN), x.get(1).copied().unwrap_or(f64::NAN), x.get(2).copied().unwrap_or(f64::NAN), x.get(3).copied().unwrap_or(f64::NAN)]
}
/// P(f, j): joint j's position on frame f of character c.
pub fn joint_p(c: &JsVal, f: f64, jn: usize) -> V3 {
	let k = (f as i64 * JOINT_COUNT as i64 + jn as i64) * 3;
	v3_of(&slice(c.get("pos"), k, k + 3))
}
/// Q(f, j): joint j's rotation on frame f of character c.
pub fn joint_q(c: &JsVal, f: f64, jn: usize) -> Q {
	let k = (f as i64 * JOINT_COUNT as i64 + jn as i64) * 4;
	q4_of(&slice(c.get("quat"), k, k + 4))
}
/// A JS value as a template literal writes it.
pub fn js_str(v: &JsVal) -> String {
	match v {
		JsVal::Str(s) => s.clone(),
		JsVal::Num(n) => num_str(*n),
		JsVal::Bool(b) => b.to_string(),
		JsVal::Null => "null".into(),
		JsVal::Undef => "undefined".into(),
		_ => "[object Object]".into(),
	}
}

#[derive(Clone, Debug)]
struct Stretch {
	who: JsVal,
	a: f64,
	b: f64,
	launch: bool,
	frames: f64,
	rise: f64,
	up: f64,
	along: f64,
	down: Option<f64>,
	at: Option<[f64; 2]>,
	push: Option<f64>,
	over: f64,
	push_frames: f64,
	short: JsVal,
	leave: f64,
	land: f64,
}

/// `airStretches(clip, aux)`.
fn air_stretches_t(clip: &JsVal, flights: &[JsVal]) -> Vec<Stretch> {
	let ff = jv::num(clip.get("frameCount"));
	let fps = jv::opt_num(clip.get("fps")).unwrap_or(24.0);
	let mut out: Vec<Stretch> = Vec::new();
	let props = jv::list(clip.get("props")).to_vec();
	let to_box = |o: &JsVal, p: V3, f: f64| {
		let i = if jv::len(o.get("pos")) == 3 { 0.0 } else { f };
		let ii = i as i64;
		let q = q4_of(&slice(o.get("quat"), ii * 4, ii * 4 + 4));
		let pos = o.get("pos");
		let size = o.get("size");
		let d = [0, 1, 2].map(|k| p[k] - jv::f(pos, (ii * 3 + k as i64) as usize));
		let r = q_rotate(q_conj(q), d);
		let l = [0, 1, 2].map(|k| r[k].abs() - jv::f(size, k) / 2.0);
		hypot(&l.map(|v| max(v, 0.0))) + min(0.0, max_of(&l))
	};
	let r = rig();
	let low_o: [V3; 2] = [[0.0, -r.ankle_height, 0.0], sub(r.tip("LeftFoot"), r.rest[j::LEFT_FOOT])];
	for c in jv::list(clip.get("characters")) {
		let s = jv::opt_num(c.get("scale")).unwrap_or(1.0);
		let p = |f: f64, jn: usize| joint_p(c, f, jn);
		let y = |f: f64| p(f, j::HIPS)[1];
		let vy = |f: f64| if f > 0.0 && f < ff { (p(f, j::HIPS)[1] - p(f - 1.0, j::HIPS)[1]) * fps } else { 0.0 };
		let most = |a: f64, b: f64| {
			let mut m = 0.0;
			let mut k = max(2.0, a);
			while k <= b && k < ff {
				m = max(m, (vy(k) - vy(k - 1.0)).abs());
				k += 1.0;
			}
			m
		};
		let dv = |f: f64| most(f - 1.0, f + 1.0);
		let one = |a: f64, b: f64| -> Stretch {
			let h0 = p(max(0.0, a - 1.0), j::HIPS);
			let h1 = p(a, j::HIPS);
			let e = if b + 1.0 < ff { Some(p(b + 1.0, j::HIPS)) } else { None };
			let e0 = p(b, j::HIPS);
			let mut top = f64::NEG_INFINITY;
			let mut f = a;
			while f <= b {
				top = max(top, p(f, j::HIPS)[1]);
				f += 1.0;
			}
			Stretch { who: c.get("id").clone(), a, b, launch: false, frames: b - a + 1.0, rise: top - h0[1], up: (h1[1] - h0[1]) * fps, along: hypot2(h1[0] - h0[0], h1[2] - h0[2]) * fps, down: e.map(|e| (e0[1] - e[1]) * fps), at: e.map(|e| [e[0], e[2]]), push: None, over: f64::NAN, push_frames: f64::NAN, short: JsVal::Undef, leave: f64::NAN, land: f64::NAN }
		};
		let cid = c.get("id");
		let mine: Vec<&JsVal> = flights.iter().filter(|fl| fl.get("who") == cid && jv::num(fl.get("f1")) > jv::num(fl.get("f0"))).collect();
		for fl in &mine {
			let (f0, f1) = (jv::num(fl.get("f0")), jv::num(fl.get("f1")));
			let mut t = one(f0, f1 - 1.0);
			let g = f0 - 1.0;
			let e = t.b + 1.0;
			if g + 2.0 < ff {
				t.up = (-3.0 * y(g) + 4.0 * y(g + 1.0) - y(g + 2.0)) * fps / 2.0;
			}
			if t.at.is_some() {
				t.down = Some((3.0 * y(e) - 4.0 * y(e - 1.0) + y(e - 2.0)) * -fps / 2.0);
			}
			let mut since_l = vec![0.0, g - round(0.6 * fps)];
			since_l.extend(mine.iter().filter(|o| jv::num(o.get("f1")) <= g).map(|o| jv::num(o.get("f1"))));
			let since = max_of(&since_l);
			let mut low = g;
			let mut f = g - 1.0;
			while f >= since {
				if y(f) < y(low) {
					low = f;
				}
				f -= 1.0;
			}
			let over = y(g) - y(low);
			let mut until_l = vec![ff - 1.0, e + round(0.6 * fps)];
			until_l.extend(mine.iter().filter(|o| jv::num(o.get("f0")) > e).map(|o| jv::num(o.get("f0")) - 1.0));
			let until = min_of(&until_l);
			let mut low_b = e;
			let mut f = e + 1.0;
			while f <= until {
				if y(f) < y(low_b) {
					low_b = f;
				}
				f += 1.0;
			}
			t.launch = true;
			t.push = if over > 0.0 && t.up > 0.0 { Some(t.up * t.up / (2.0 * over)) } else { None };
			t.over = over;
			t.push_frames = g - low;
			t.short = fl.get("short").clone();
			t.leave = most(min(low + 1.0, t.a - 1.0), t.a + 1.0);
			t.land = if t.at.is_some() { most(e - 1.0, low_b + 1.0) } else { 0.0 };
			out.push(t);
		}
		let off = |f: f64| {
			[j::LEFT_FOOT, j::RIGHT_FOOT].iter().all(|jn| {
				low_o.iter().all(|o| {
					let mut pp = p(f, *jn);
					let d = q_rotate(joint_q(c, f, *jn), *o);
					for k in 0..3 {
						pp[k] += d[k] * s;
					}
					pp[1] > OFF * s && props.iter().all(|pr| to_box(pr, pp, f) > OFF * s)
				})
			})
		};
		let mut f = 1.0;
		while f < ff - 1.0 {
			if !off(f) || off(f - 1.0) {
				f += 1.0;
				continue;
			}
			let mut b = f;
			while b + 1.0 < ff && off(b + 1.0) {
				b += 1.0;
			}
			if b > f && b < ff - 1.0 && !mine.iter().any(|fl| f <= jv::num(fl.get("f1")) && b >= jv::num(fl.get("f0")) - 1.0) && one(f, b).rise > RISE * s && max(dv(f), dv(b + 1.0)) > JOLT * s {
				let mut t = one(f, b);
				t.launch = false;
				t.leave = dv(f);
				t.land = dv(b + 1.0);
				out.push(t);
			}
			f = b + 1.0;
		}
	}
	out.sort_by(|x, y| (x.a - y.a).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	out
}

/// `airStretches(clip, aux)`: its list is read by airLines (not traced alone).
pub fn air_stretches(clip: &JsVal, aux: &Aux) -> Res<()> {
	let _ = air_stretches_t(clip, aux.flights.as_deref().unwrap_or(&[]));
	Ok(())
}

fn n2(v: f64, d: usize) -> String {
	to_fixed(if v.abs() < 0.5 * pow(10.0, -(d as f64)) { 0.0 } else { v }, d)
}
fn frames(k: &JsVal) -> String {
	format!("{} frame{}", js_str(k), if *k == JsVal::Num(1.0) { "" } else { "s" })
}

/// `airLines(clip, aux)` on the flights of aux.
pub fn air_lines_t(clip: &JsVal, flights: &[JsVal]) -> Vec<String> {
	let list = air_stretches_t(clip, flights);
	if list.is_empty() {
		return Vec::new();
	}
	let mut out = vec!["air (what each launch, and each other stretch with both feet off the floor and every prop, came out as):".to_string()];
	for t in &list {
		let n = |v: f64| n2(v, 2);
		let fr = |x: f64| frames(&jv::n(x));
		let mut s = format!(
			"- {} f{}-{} {}, hips up to {} m over the frame before; leave at {} m/s up and {} m/s along, {}",
			js_str(&t.who),
			num_str(t.a),
			num_str(t.b),
			if t.launch { format!("launch: {} in the air", fr(t.frames)) } else { format!("feet off, no launch: {}", fr(t.frames)) },
			n(t.rise),
			n(t.up),
			n(t.along),
			match (t.at, t.down) {
				(Some(at), Some(down)) => format!("come down at {} m/s down over [{}, {}]", n(down), n(at[0]), n(at[1])),
				_ => "in the air on the clip's last frame".to_string(),
			}
		);
		if t.launch {
			if let Some(push) = t.push {
				s += &format!("; the push before it: {} m/s2 over {} m in {}", n2(push, 1), n(t.over), fr(t.push_frames));
			}
			if jv::truthy(&t.short) {
				s += &format!("; {} on the ground short of the dip and push its take-off speed needs", frames(&t.short));
			}
			for (w, v) in [("leave", t.leave), ("come down", t.land)] {
				if v > MOST {
					s += &format!("; their upward speed changes in one frame by {} m/s as they {}", n(v), w);
				}
			}
		} else {
			s += &format!("; their upward speed changes in one frame by {} m/s as they leave and by {} m/s as they come down", n(t.leave), n(t.land));
		}
		out.push(s);
	}
	out
}

/// `airLines(clip, aux)`.
pub fn air_lines(clip: &JsVal, aux: &Aux) -> Res<Vec<String>> {
	Ok(air_lines_t(clip, aux.flights.as_deref().unwrap_or(&[])))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("airLines", |call: &mut Call| {
		let clip: JsVal = call.arg(0);
		let aux: JsVal = call.arg(1);
		let flights = jv::list(aux.get("flights")).to_vec();
		call.done(Ok(air_lines_t(&clip, &flights)))
	})]
}
