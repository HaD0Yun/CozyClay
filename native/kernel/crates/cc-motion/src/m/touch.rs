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
use crate::m::spec_layers::jsv;

// ---- the module's exported values, as the JS has them at load ----
pub const MARGIN: f64 = 0.05;
pub const POINTS: [&str; 4] = ["palm", "back", "edge", "wrist"];

use crate::rig::j as J;

const THIN: f64 = 0.1;
const ALONG: f64 = 0.0575;
const THICK: f64 = 0.019;
const SIDE: f64 = 0.043;
const DEG: f64 = PI / 180.0;

/// A surface: { type: box | rod | ball, c, q (world), h: half sizes | R, a: a rod's axis index, H: its half length }.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
	pub kind: &'static str,
	pub c: V3,
	pub q: Q,
	pub h: V3,
	pub r: f64,
	pub a: usize,
	pub hl: f64,
}
impl Shape {
	pub fn from_js(v: &JsVal) -> Shape {
		let kind = match v.get("type").str() {
			Some("ball") => "ball",
			Some("rod") => "rod",
			_ => "box",
		};
		Shape { kind, c: jsv::vec3(v.get("c")), q: jsv::quat(v.get("q")), h: jsv::vec3(v.get("h")), r: jsv::num(v.get("R")), a: jsv::num(v.get("a")) as usize, hl: jsv::num(v.get("H")) }
	}
	pub fn to_js(&self) -> JsVal {
		let mut f = vec![("type", jsv::s(self.kind)), ("c", jsv::v3(self.c)), ("q", jsv::q4(self.q))];
		match self.kind {
			"ball" => f.push(("R", jsv::n(self.r))),
			"rod" => f.extend([("a", jsv::n(self.a as f64)), ("R", jsv::n(self.r)), ("H", jsv::n(self.hl))]),
			_ => f.push(("h", jsv::v3(self.h))),
		}
		jsv::obj(f)
	}
}

/// A way to meet a shape: { n (outward, the shape's frame), mode, depth }.
#[derive(Clone, Debug)]
struct Way {
	n: V3,
	mode: Option<&'static str>,
	depth: f64,
}

/// Of hand joint j: the meeting point `kind` from the wrist (scale 1) and the direction its face looks out of the hand.
pub fn point_at(j: usize, kind: &str) -> (V3, Option<V3>) {
	let k = if j == J::LEFT_HAND { 1.0 } else { -1.0 };
	match kind {
		"back" => ([k * ALONG, THICK, 0.0], Some([0.0, 1.0, 0.0])),
		"edge" => ([k * ALONG, 0.0, -SIDE], Some([0.0, 0.0, -1.0])),
		"wrist" => ([0.0, 0.0, 0.0], None),
		_ => ([k * ALONG, -THICK, 0.0], Some([0.0, -1.0, 0.0])),
	}
}

/// `pointOf(j, kind)`: { off, F }.
pub fn point_of(j: f64, kind: &String) -> Res<JsVal> {
	let (off, f) = point_at(j as usize, kind);
	Ok(jsv::obj(vec![("off", jsv::v3(off)), ("F", f.map(jsv::v3).unwrap_or(JsVal::Null))]))
}

/// `meetPoint(pose, i, kind = "wrist", s = 1)`: the world point of hand i's meeting point `kind`.
pub fn meet_point(pose: &Pose, i: f64, kind: &String, s: f64) -> Res<V3> {
	meet_point_of(pose.pos.as_ref().unwrap_or(&JsVal::Undef), pose.quat.as_ref().unwrap_or(&JsVal::Undef), i, kind, s)
}
/// meetPoint on a pose's pos and quat lists.
pub fn meet_point_of(pos: &JsVal, quat: &JsVal, i: f64, kind: &str, s: f64) -> Res<V3> {
	let j = if i != 0.0 && !i.is_nan() { J::RIGHT_HAND } else { J::LEFT_HAND };
	let p = jsv::vec3(&jsv::at(pos, j));
	if kind == "wrist" || kind.is_empty() {
		return Ok(p);
	}
	Ok(add(p, q_rotate(jsv::quat(&jsv::at(quat, j)), mul(point_at(j, kind).0, s))))
}
fn long(j: usize) -> V3 {
	[if j == J::LEFT_HAND { 1.0 } else { -1.0 }, 0.0, 0.0]
}
fn between(a: V3, b: V3) -> Q {
	let c = dot(a, b);
	if c < -0.999999 {
		return q_axis_angle(norm(if a[0].abs() < 0.9 { cross(a, [1.0, 0.0, 0.0]) } else { cross(a, [0.0, 1.0, 0.0]) }), PI);
	}
	let ax = cross(a, b);
	let l = len(ax);
	if l < 1e-12 {
		Q_IDENTITY
	} else {
		q_axis_angle(mul(ax, 1.0 / l), atan2(l, c))
	}
}
fn flat(v: V3, m: V3) -> V3 {
	sub(v, mul(m, dot(v, m)))
}
/// The hand's world turn that sends face F of hand joint j along m and its long axis along L as far as L lies across m.
fn turn_for(j: usize, f: Option<V3>, m: Option<V3>, l: Option<V3>, rf: Q) -> Q {
	let Some(f) = f else {
		return match l {
			Some(l) => q_mul(between(q_rotate(rf, long(j)), norm(l)), rf),
			None => rf,
		};
	};
	let m = m.unwrap_or([f64::NAN; 3]);
	let r1 = between(f, m);
	let l1 = q_rotate(r1, long(j));
	let lw = l.map(|l| flat(l, m));
	match lw {
		Some(lw) if len(lw) >= 1e-6 => {
			let l = norm(lw);
			let ang = atan2(dot(cross(l1, l), m), dot(l1, l));
			q_mul(q_axis_angle(m, ang), r1)
		}
		_ => {
			let r0 = q_rotate(rf, f);
			q_mul(between(r0, m), rf)
		}
	}
}
fn opt_v3(v: &JsVal) -> Option<V3> {
	if jsv::truthy(v) {
		Some(jsv::vec3(v))
	} else {
		None
	}
}

/// `touchTurn(q, fore, tch, j)`: the hand's turn on a surface -> { q, D }.
pub fn touch_turn(q: Q, fore: Q, tch: &JsVal, j: f64) -> Res<JsVal> {
	let ji = j as usize;
	let (m, l) = (opt_v3(tch.get("m")), opt_v3(tch.get("L")));
	let want_q = if m.is_some() || l.is_some() { Some(turn_for(ji, if m.is_some() { opt_v3(tch.get("F")) } else { None }, m, l, q)) } else { None };
	let from_d = tch.get("fromD");
	if want_q.is_none() && !jsv::truthy(from_d) {
		return Ok(jsv::obj(vec![("q", jsv::q4(q)), ("D", JsVal::Null)]));
	}
	let free = q_mul(q_conj(fore), q);
	let want = match want_q {
		Some(qq) => crate::m::arm_turn::within_range(q_mul(q_conj(fore), qq), j)?,
		None => free,
	};
	let w = jsv::num(tch.get("w"));
	let key = if w >= 1.0 { want } else { q_slerp(if from_d.is_nullish() { free } else { jsv::quat(from_d) }, want, w) };
	let fade = tch.get("fade");
	let fade_n = if fade.is_nullish() { 1.0 } else { jsv::num(fade) };
	let d = if fade_n >= 1.0 { key } else { q_slerp(free, key, jsv::num(fade)) };
	Ok(jsv::obj(vec![("q", jsv::q4(q_mul(fore, d))), ("D", if want_q.is_some() { jsv::q4(d) } else { JsVal::Null })]))
}

/// `touchLeft(D, q, tch, j)`: what is left on a surface -> { off, twist, flex, ulnar }.
pub fn touch_left(d: Q, q: Q, tch: &JsVal, j: f64) -> Res<JsVal> {
	let kind = tch.get("kind").str().unwrap_or("").to_string();
	let (_, f) = point_at(j as usize, &kind);
	let r = crate::m::arm_turn::past_range(d, j)?;
	let off = match f {
		Some(f) => jsv::n(acos(clamp(dot(q_rotate(q, f), jsv::vec3(tch.get("m"))), -1.0, 1.0)) / DEG),
		None => JsVal::Null,
	};
	Ok(jsv::obj(vec![("off", off), ("twist", r.get("tw").clone()), ("flex", r.get("fl").clone()), ("ulnar", r.get("ul").clone())]))
}

/// shapeOf: the shape a box of half sizes h is met as, at body scale s.
pub fn shape_of(c: V3, q: Q, h: V3, s: f64, ball: bool) -> Shape {
	let mk = |kind, r, a, hl| Shape { kind, c, q, h, r, a, hl };
	if ball {
		return mk("ball", h[0], 0, f64::NAN);
	}
	let thin = h.map(|v| 2.0 * v <= THIN * s);
	let n = thin.iter().filter(|x| **x).count();
	if n == 3 {
		return mk("ball", max_of(&h), 0, f64::NAN);
	}
	if n == 2 {
		let a = thin.iter().position(|x| !*x).unwrap();
		let r: Vec<f64> = (0..3).filter(|k| *k != a).map(|k| h[k]).collect();
		if h[a] >= 2.0 * max_of(&r) {
			return mk("rod", (r[0] + r[1]) / 2.0, a, h[a]);
		}
	}
	mk("box", f64::NAN, 0, f64::NAN)
}

fn dist(s: &Shape, x: V3) -> f64 {
	let l = q_rotate(q_conj(s.q), sub(x, s.c));
	match s.kind {
		"ball" => len(l) - s.r,
		"rod" => {
			let r = hypot(&[0, 1, 2].map(|k| if k == s.a { 0.0 } else { l[k] }));
			let e = l[s.a].abs() - s.hl;
			if e > 0.0 {
				hypot(&[max(0.0, r - s.r), e])
			} else {
				r - s.r
			}
		}
		_ => {
			let d = [0, 1, 2].map(|k| l[k].abs() - s.h[k]);
			hypot(&d.map(|v| max(v, 0.0))) + min(0.0, max_of(&d))
		}
	}
}
/// `distTo(S, x)`: signed distance of world point x to a shape's surface (below 0 inside).
pub fn dist_to(s: &JsVal, x: V3) -> Res<f64> {
	Ok(dist(&Shape::from_js(s), x))
}
fn unit(k: usize) -> V3 {
	[0, 1, 2].map(|n| if n == k { 1.0 } else { 0.0 })
}
fn fib() -> &'static [V3] {
	static FIB: std::sync::OnceLock<Vec<V3>> = std::sync::OnceLock::new();
	FIB.get_or_init(|| {
		(0..26)
			.map(|n| {
				let y = 1.0 - 2.0 * (n as f64 + 0.5) / 26.0;
				let r = sqrt(1.0 - y * y);
				let t = n as f64 * 2.399963;
				[r * cos(t), y, r * sin(t)]
			})
			.collect()
	})
}
fn sign_of(x: f64) -> f64 {
	sign(x)
}
fn on_face(s: &Shape, l: V3, n: V3, mode: Option<&str>) -> V3 {
	match s.kind {
		"ball" => mul(n, s.r),
		"rod" => {
			let ax = unit(s.a);
			let r = flat(l, ax);
			if mode == Some("cap") {
				add(mul(ax, sign_of(n[s.a]) * s.hl), if len(r) > s.r { mul(norm(r), s.r) } else { r })
			} else {
				add(mul(ax, clamp(l[s.a], -s.hl, s.hl)), mul(n, s.r))
			}
		}
		_ => {
			let mut p = [0, 1, 2].map(|k| clamp(l[k], -s.h[k], s.h[k]));
			if mode != Some("near") {
				if let Some(k) = n.iter().position(|v| v.abs() > 0.5) {
					p[k] = sign_of(n[k]) * s.h[k];
				}
			}
			p
		}
	}
}
fn ways_on(s: &Shape, x: V3) -> Vec<Way> {
	let l = q_rotate(q_conj(s.q), sub(x, s.c));
	let d = dist(s, x);
	let way = |n: V3, mode: Option<&'static str>, depth: f64| Way { n, mode, depth };
	match s.kind {
		"ball" => {
			if d > 1e-6 {
				return vec![way(norm(l), None, 0.0)];
			}
			let mut ns = Vec::new();
			if len(l) > 1e-9 {
				ns.push(norm(l));
			}
			ns.extend(fib().iter().copied());
			ns.into_iter().map(|n| way(n, None, len(sub(mul(n, s.r), l)))).collect()
		}
		"rod" => {
			let ax = unit(s.a);
			let r = flat(l, ax);
			let e = l[s.a].abs() - s.hl;
			if e > 0.0 && len(r) <= s.r {
				return vec![way(mul(ax, sign_of(l[s.a])), Some("cap"), 0.0)];
			}
			if d > 1e-6 {
				return vec![way(norm(r), None, 0.0)];
			}
			let u = norm(cross(ax, unit((s.a + 1) % 3)));
			let v = cross(ax, u);
			let mut ns = Vec::new();
			if len(r) > 1e-9 {
				ns.push(norm(r));
			}
			for k in 0..24 {
				let t = k as f64 * PI / 12.0;
				ns.push(add(mul(u, cos(t)), mul(v, sin(t))));
			}
			ns.into_iter().map(|n| way(n, None, len(sub(mul(n, s.r), r)))).collect()
		}
		_ => {
			let q = [0, 1, 2].map(|k| clamp(l[k], -s.h[k], s.h[k]));
			if d > 1e-6 {
				return vec![way(norm(sub(l, q)), Some("near"), 0.0)];
			}
			let mut out = Vec::new();
			for k in 0..3 {
				for sg in [1.0, -1.0] {
					out.push(way(mul(unit(k), sg), None, s.h[k] - sg * l[k]));
				}
			}
			out
		}
	}
}
fn perp_to(v: V3) -> V3 {
	norm(if v[0].abs() < 0.9 { cross(v, [1.0, 0.0, 0.0]) } else { cross(v, [0.0, 1.0, 0.0]) })
}

/// `pickTouch(shapes, x, j, kind, s, sh, fore, fingers, near = MARGIN)`: the way hand joint j meets one of `shapes`.
pub fn pick_touch(shapes: &JsVal, x: V3, j: f64, kind: &String, s: f64, sh: V3, fore: Q, fingers: &JsVal, near: &JsVal) -> Res<JsVal> {
	let ji = j as usize;
	let near = if *near == JsVal::Undef { MARGIN } else { jsv::num(near) };
	let (_, face) = point_at(ji, kind);
	let fingers_v = opt_v3(fingers);
	let mut best: Option<(f64, JsVal, V3, Option<&'static str>, JsVal)> = None;
	for e in jsv::items(shapes) {
		let sp = Shape::from_js(e.get("S"));
		let src = e.get("src").clone();
		if dist(&sp, x) > near * s {
			continue;
		}
		let ways = ways_on(&sp, x);
		let least = min_of(&ways.iter().map(|w| w.depth).collect::<Vec<_>>());
		for w in &ways {
			if w.depth > least + MARGIN * s {
				continue;
			}
			let lp = on_face(&sp, q_rotate(q_conj(sp.q), sub(x, sp.c)), w.n, w.mode);
			let p = add(sp.c, q_rotate(sp.q, lp));
			let n = q_rotate(sp.q, w.n);
			let m = mul(n, -1.0);
			let to_sh = norm(sub(sh, p));
			let facing = dot(n, to_sh);
			let away = if facing < 0.3 { 300.0 * (0.3 - facing) } else { 0.0 };
			let ls: Vec<V3> = if let Some(fv) = fingers_v {
				vec![fv]
			} else if sp.kind == "rod" && w.mode != Some("cap") {
				[1.0, -1.0].iter().map(|g| mul(cross(q_rotate(sp.q, unit(sp.a)), n), *g)).collect()
			} else {
				(0..24).map(|k| q_rotate(q_axis_angle(m, k as f64 * PI / 12.0), perp_to(m))).collect()
			};
			for l in ls {
				let r = crate::m::arm_turn::past_range(q_mul(q_conj(fore), turn_for(ji, face, Some(m), Some(l), fore)), j)?;
				let cost = jsv::num(r.get("tw")) + jsv::num(r.get("fl")).abs() + 1.5 * jsv::num(r.get("ul")).abs() + 3.0 * jsv::num(r.get("past")) + away + 1000.0 * w.depth;
				if best.as_ref().is_none_or(|b| cost < b.0 - 1e-9) {
					best = Some((cost, src.clone(), w.n, w.mode, if fingers_v.is_some() { JsVal::Null } else { jsv::v3(q_rotate(q_conj(sp.q), l)) }));
				}
			}
		}
	}
	Ok(match best {
		None => JsVal::Null,
		Some((_, src, n, mode, l)) => jsv::obj(vec![("src", src), ("n", jsv::v3(n)), ("mode", mode.map(jsv::s).unwrap_or(JsVal::Undef)), ("L", l)]),
	})
}

/// `touchNow(pick, S, x)`: a pick on shape S now: { p, m, L }.
pub fn touch_now(pick: &JsVal, s: &JsVal, x: V3) -> Res<JsVal> {
	let sp = Shape::from_js(s);
	let l = q_rotate(q_conj(sp.q), sub(x, sp.c));
	let n = jsv::vec3(pick.get("n"));
	let p = add(sp.c, q_rotate(sp.q, on_face(&sp, l, n, pick.get("mode").str().map(|m| if m == "cap" { "cap" } else if m == "near" { "near" } else { "other" }))));
	let pl = pick.get("L");
	let lv = if jsv::truthy(pl) { jsv::v3(q_rotate(sp.q, jsv::vec3(pl))) } else { pl.clone() };
	Ok(jsv::obj(vec![("p", jsv::v3(p)), ("m", jsv::v3(mul(q_rotate(sp.q, n), -1.0))), ("L", lv)]))
}
fn nearest_way(s: &Shape, x: V3) -> (Way, V3) {
	let l = q_rotate(q_conj(s.q), sub(x, s.c));
	let w = ways_on(s, x);
	if w.len() == 1 {
		return (w[0].clone(), l);
	}
	let r = if s.kind == "rod" { flat(l, unit(s.a)) } else { l };
	if s.kind != "box" && len(r) > 1e-9 {
		return (Way { n: norm(r), mode: None, depth: 0.0 }, l);
	}
	let mut best = w[0].clone();
	for b in w.iter().skip(1) {
		if b.depth < best.depth {
			best = b.clone();
		}
	}
	(best, l)
}
/// `inwardAt(S, x)`: the inward normal of shape S at world point x.
pub fn inward_at(s: &JsVal, x: V3) -> Res<V3> {
	let sp = Shape::from_js(s);
	Ok(mul(q_rotate(sp.q, nearest_way(&sp, x).0.n), -1.0))
}
/// `nearestOn(S, x)`: the nearest point of shape S to world point x on its surface.
pub fn nearest_on(s: &JsVal, x: V3) -> Res<V3> {
	let sp = Shape::from_js(s);
	let (k, l) = nearest_way(&sp, x);
	Ok(add(sp.c, q_rotate(sp.q, on_face(&sp, l, k.n, k.mode))))
}
/// `towardOn(S, x, y)`: the point of shape S where a target at world point x meets it from y.
pub fn toward_on(s: &JsVal, x: V3, y: V3) -> Res<V3> {
	let sp = Shape::from_js(s);
	let l = q_rotate(q_conj(sp.q), sub(x, sp.c));
	let w = ways_on(&sp, x);
	let ly = q_rotate(q_conj(sp.q), sub(y, sp.c));
	if w.len() == 1 {
		return Ok(add(sp.c, q_rotate(sp.q, on_face(&sp, l, w[0].n, w[0].mode))));
	}
	let r = if sp.kind == "rod" { flat(sub(ly, mul(unit(sp.a), clamp(l[sp.a], -sp.hl, sp.hl))), unit(sp.a)) } else { ly };
	if sp.kind != "box" && len(r) > 1e-9 {
		return Ok(add(sp.c, q_rotate(sp.q, on_face(&sp, l, norm(r), None))));
	}
	let score = |w: &Way| dot(w.n, sub(ly, on_face(&sp, l, w.n, w.mode)));
	let mut k = w[0].clone();
	for b in w.iter().skip(1) {
		if score(b) > score(&k) {
			k = b.clone();
		}
	}
	Ok(add(sp.c, q_rotate(sp.q, on_face(&sp, l, k.n, k.mode))))
}

/// `propShapes(p, s, final = false)`: the shapes of an engine prop as the current pass reads it: [{ S, src }].
pub fn prop_shapes(p: &Prop, s: f64, final_: bool) -> Res<JsVal> {
	let (c, q) = if final_ {
		(p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4]))
	} else {
		match p.at1.as_ref().filter(|v| !v.is_nullish()).or(p.at0.as_ref().filter(|v| !v.is_nullish())) {
			Some(st) => (jsv::vec3(st.get("c")), jsv::quat(st.get("q"))),
			None => (p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4])),
		}
	};
	let id = p.id.as_ref().map(|i| jsv::s(i)).unwrap_or(JsVal::Undef);
	let parts = p.parts.clone().unwrap_or(JsVal::Undef);
	if jsv::len(&parts) > 0 {
		return Ok(jsv::arr(
			jsv::items(&parts)
				.iter()
				.map(|b| {
					let sh = shape_of(add(c, q_rotate(q, jsv::vec3(b.get("c")))), q_mul(q, jsv::quat(b.get("q"))), jsv::vec3(b.get("h")), s, false);
					jsv::obj(vec![("S", sh.to_js()), ("src", jsv::obj(vec![("prop", id.clone()), ("part", b.get("name").clone())]))])
				})
				.collect(),
		));
	}
	let size = jsv::vec3(p.size.as_ref().unwrap_or(&JsVal::Undef));
	let sh = shape_of(c, q, size.map(|v| v / 2.0), s, p.ball.unwrap_or(false));
	Ok(jsv::arr(vec![jsv::obj(vec![("S", sh.to_js()), ("src", jsv::obj(vec![("prop", id)]))])]))
}

/// `partShape(look, jn, fr, bs, s)`: the shape of the drawn part on joint jn of a body of look `look` and scale bs.
pub fn part_shape(look: &String, jn: f64, fr: &JsVal, bs: f64, s: f64) -> Res<JsVal> {
	part_shape_js(&JsVal::Str(look.clone()), jn, fr, bs, s)
}
/// partShape with the look as the JS value given.
pub fn part_shape_js(look: &JsVal, jn: f64, fr: &JsVal, bs: f64, s: f64) -> Res<JsVal> {
	let parts = crate::m::body_parts::parts_of(look);
	let Some(b) = parts.iter().find(|x| x.joint as f64 == jn) else { return Ok(JsVal::Null) };
	let (fc, fq) = (jsv::vec3(fr.get("c")), jsv::quat(fr.get("q")));
	let sh = shape_of(add(fc, q_rotate(fq, mul(b.c, bs))), fq, b.h.map(|v| v * bs), s, false);
	Ok(jsv::obj(vec![("S", sh.to_js()), ("src", jsv::obj(vec![("joint", jsv::s(&b.name))]))]))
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
	let kind: String = if call.args.get(2).is_none_or(|v| *v == JsVal::Undef) { "wrist".into() } else { call.arg(2) };
	let s: f64 = if call.args.get(3).is_none_or(|v| *v == JsVal::Undef) { 1.0 } else { call.arg(3) };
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
	let look = call.args.first().cloned().unwrap_or_default();
	let mut jn: f64 = call.arg(1);
	let mut fr: JsVal = call.arg(2);
	let mut bs: f64 = call.arg(3);
	let mut s: f64 = call.arg(4);
	let result_ = part_shape_js(&look, jn, &fr, bs, s);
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
