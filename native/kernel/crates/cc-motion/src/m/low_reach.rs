//! engine-simple/low-reach.js (252 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion low_reach` against the module's traces.
//!
//! The body for a hand target the standing body cannot reach (the reach assist, solve.js): how the lowering is divided
//! between the hips' hinge and the legs, and the pelvis put back so that the body stays over its feet (the JS header
//! has the captured numbers). The JS keeps the hinge tables of its last leans (`hinges`): a cache that changes no
//! result; the port works the table out on each call.
#![allow(clippy::all)]
use std::cell::RefCell;

use crate::js::JsVal;
use crate::m::load::BODY_MASS;
use crate::m::mass;
use crate::m::solve::{jx, Arms, Bx, Later, Ux};
use crate::math::*;
use crate::rig::{j, rig};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

fn leg() -> f64 {
	len(rig().offset[j::LEFT_LEG]) + len(rig().offset[j::LEFT_FOOT])
}
fn arm_len() -> f64 {
	len(rig().offset[j::LEFT_FORE_ARM]) + len(rig().offset[j::LEFT_HAND])
}
fn hips_h() -> f64 {
	rig().rest[j::HIPS][1]
}
/// Leg lengths: the lowest a standing hand reaches.
fn stand() -> f64 {
	(rig().rest[j::LEFT_ARM][1] - 0.95 * arm_len()) / leg()
}
// LOW
const TRUNK: f64 = 80.0;
const DROP_AT: f64 = 0.57;
const DROP_PER: f64 = 1.02;
const SOFT: f64 = 0.04;
const COM_AHEAD: f64 = 0.14;
const BACK_MOST: f64 = 0.25;
const PUSH: f64 = 0.12;
const PUSH_HINGE: f64 = 1.5;
const BACK_STEP: f64 = 0.015;
const SHARE: f64 = 0.1;
const DROP_MOST: f64 = 0.58;
const STAND_W: [f64; 2] = [0.6, 0.85];
const TOP: f64 = DROP_AT / DROP_PER;
const NEAR: f64 = 1e-4;
fn slack() -> f64 {
	0.049 * arm_len()
}
const FREE: f64 = 1e6;
const FORWARD: usize = 6;
const KNEE_UP: f64 = 0.1;
const ROUNDS: usize = 14;
const HALVES: usize = 12;
const BACK: usize = 8;
const NEARER: f64 = 1e-6;
fn e_low() -> f64 {
	TOP - DROP_MOST / (leg() * DROP_PER) - SOFT
}
fn gain() -> f64 {
	1.4 + 0.6 / leg()
}

/// rad: the Hips-to-Neck line from vertical, + forward, with the hips hinged by b and the chest leaned by lean0.
fn incl(b: f64, lean0: f64) -> f64 {
	let (mut y, mut z) = (0.0, 0.0);
	for (jn, k) in [(j::SPINE, 0.0), (j::SPINE2, 0.4), (j::NECK, 1.0)] {
		let o = rig().offset[jn];
		let (oy, oz) = (o[1], o[2]);
		let a = 0.6 * b + k * (lean0 + 0.4 * b);
		let (c, sn) = (cos(a), sin(a));
		y += oy * c - oz * sn;
		z += oy * sn + oz * c;
	}
	atan2(z, y)
}
fn rest_incl() -> f64 {
	incl(0.0, 0.0).abs()
}
fn bound() -> f64 {
	rest_incl() + TRUNK * PI / 180.0
}
/// The hinge (rad) that leans the trunk to t with the chest leaned by lean0 (hingeOf's table and its reading).
struct Hinge {
	ys: Vec<f64>,
	rising: bool,
}
impl Hinge {
	fn of(lean0: f64) -> Hinge {
		const N: usize = 96;
		let ys: Vec<f64> = (0..=N).map(|n| incl(PI * n as f64 / N as f64, lean0)).collect();
		let rising = ys.iter().enumerate().all(|(n, y)| n == 0 || *y >= ys[n - 1]);
		Hinge { ys, rising }
	}
	fn at(&self, t: f64) -> f64 {
		let n_max = self.ys.len() - 1;
		let ys = &self.ys;
		if ys[0] >= t {
			return 0.0;
		}
		let mut n = 1usize;
		if self.rising {
			let mut hi = n_max;
			while n < hi {
				let m = (n + hi) >> 1;
				if ys[m] < t {
					n = m + 1;
				} else {
					hi = m;
				}
			}
		} else {
			while n < n_max && ys[n] < t {
				n += 1;
			}
		}
		PI / n_max as f64 * ((n - 1) as f64 + min(1.0, (t - ys[n - 1]) / max(1e-12, ys[n] - ys[n - 1])))
	}
}
/// m the drop's rounded start gives at x leg lengths past TOP.
fn ramp(x: f64) -> f64 {
	if x >= SOFT {
		x
	} else if x <= -SOFT {
		0.0
	} else {
		pow(x + SOFT, 2.0) / (4.0 * SOFT)
	}
}
/// The posture for hand height e: (u, drop).
fn path_at(e: f64, ahead: f64) -> (f64, f64) {
	let st = stand();
	(ahead * smooth((st - e) / (st - TOP)), leg() * (ahead * DROP_PER * ramp(TOP - e) + (1.0 - ahead) * max(0.0, st - e)))
}

/// An end of the hands' blends (solve.js endOf): need(torso), ahead.
pub struct End<'a, T> {
	pub need: Box<dyn FnMut(&T) -> f64 + 'a>,
	pub ahead: f64,
}
/// What an end asks: { ahead, e, p: [hinge, drop], short } (from U.asked: its JS values as they were).
#[derive(Clone, Debug)]
pub struct Asked {
	pub ahead: JsVal,
	pub e: JsVal,
	pub p: JsVal,
	pub short: JsVal,
}
impl Asked {
	fn p(&self) -> [f64; 2] {
		[jx::num(jx::at(&self.p, 0)), jx::num(jx::at(&self.p, 1))]
	}
	fn to_js(&self) -> JsVal {
		jx::obj(vec![("ahead", self.ahead.clone()), ("e", self.e.clone()), ("p", self.p.clone()), ("short", self.short.clone())])
	}
}
/// U.asked as a list.
pub fn asked_of(v: &JsVal) -> Vec<Asked> {
	jx::items(v).iter().map(|g| Asked { ahead: g.get("ahead").clone(), e: g.get("e").clone(), p: g.get("p").clone(), short: g.get("short").clone() }).collect()
}
/// lowered's s.
pub struct LowS<'a, T> {
	pub at: &'a mut dyn FnMut(f64, f64) -> Res<T>,
	pub need: &'a mut dyn FnMut(&T) -> f64,
	pub asked: Option<Vec<Asked>>,
	pub ends: Option<Vec<Option<End<'a, T>>>>,
	pub ahead: f64,
	pub bow: f64,
	pub lean0: f64,
	pub low: f64,
	pub cap: f64,
	pub most: Option<[f64; 2]>,
}
/// lowered's result.
#[derive(Clone, Debug)]
pub struct Lowered {
	pub bend: f64,
	pub drop: f64,
	pub spent: bool,
	pub short: f64,
	pub asked: JsVal,
}
impl Lowered {
	fn to_js(&self) -> JsVal {
		jx::obj(vec![("bend", jx::n(self.bend)), ("drop", jx::n(self.drop)), ("spent", JsVal::Bool(self.spent)), ("short", jx::n(self.short)), ("asked", self.asked.clone())])
	}
}

/// relax's result.
struct Relaxed {
	t: f64,
	d: f64,
	all: bool,
	end: bool,
}
/// Along at(t) from t0 toward t1 as long as a hand is short (low-reach.js relax).
fn relax(at: &mut dyn FnMut(f64) -> Res<[f64; 2]>, t0: f64, t1: f64, short_by: &mut dyn FnMut([f64; 2]) -> Res<f64>, near: f64) -> Res<Relaxed> {
	let lg = leg();
	let at = RefCell::new(at);
	let short_by = RefCell::new(short_by);
	let short = |p: [f64; 2]| -> Res<f64> { Ok((short_by.borrow_mut())(p)? - near) };
	let added = |t: f64| -> Res<f64> {
		let p = (at.borrow_mut())(t)?;
		Ok(p[0] + p[1] / lg)
	};
	let all = added(t1)?;
	let t_of = |a: f64, near: f64| -> Res<f64> {
		let (mut far, mut near) = (t1, near);
		for _ in 0..2 * HALVES {
			let m = (far + near) / 2.0;
			if added(m)? >= a {
				far = m;
			} else {
				near = m;
			}
		}
		Ok(far)
	};
	let at_t = |t: f64| -> Res<[f64; 2]> { (at.borrow_mut())(t) };
	let mut t = t0;
	let mut d = short(at_t(t0)?)?;
	let mut sum = added(t0)?;
	let mut stuck = false;
	let mut far_m: Option<f64> = None;
	let g = gain();
	let mut n = 0;
	while n < ROUNDS && d > 0.0 && sum < all - 1e-9 {
		let x = t_of(min(all, sum + g * d), t)?;
		let dx = short(at_t(x)?)?;
		if dx > d - NEARER {
			let fm = match far_m {
				Some(v) => v,
				None => {
					let v = short(at_t(t1)?)?;
					far_m = Some(v);
					v
				}
			};
			if !(fm < d - NEARER) {
				stuck = true;
				break;
			}
		}
		if dx <= 0.0 {
			let (mut near, mut dn, mut far, mut df, mut last) = (t, d, x, dx, 0i32);
			let mut k = 0;
			while k < BACK && df < -1e-9 {
				let m = near + (far - near) * dn / (dn - df);
				let dm = short(at_t(m)?)?;
				if dm > 0.0 {
					near = m;
					dn = dm;
					if last > 0 {
						df /= 2.0;
					}
					last = 1;
				} else {
					far = m;
					df = dm;
					if last < 0 {
						dn /= 2.0;
					}
					last = -1;
				}
				k += 1;
			}
			t = far;
			d = 0.0;
			break;
		}
		t = x;
		d = dx;
		sum = added(x)?;
		n += 1;
	}
	Ok(Relaxed { t, d, all: sum >= all - 1e-9, end: d > 0.0 && (stuck || sum >= all - 1e-9) })
}

/// The reach assist's hinge and drop for the hand targets of a frame (low-reach.js lowered).
pub fn lowered_x<T>(s: LowS<'_, T>) -> Res<Lowered> {
	let LowS { at: s_at, need: s_need, asked: s_asked, ends, ahead, bow, lean0, low, cap, most } = s;
	let lg = leg();
	let from = incl(0.0, lean0);
	let hinge = Hinge::of(lean0);
	let [bend_most, drop_most] = most.unwrap_or([f64::INFINITY, f64::INFINITY]);
	let cut = |p: [f64; 2]| [min(bend_most, p[0]), min(drop_most, p[1])];
	let bnd = bound();
	let on_path = |ahead: f64| {
		let hinge = &hinge;
		move |e: f64| -> [f64; 2] {
			let (u, dr) = path_at(e, ahead);
			[max(0.0, hinge.at(from + (bnd - from) * u) - bow), min(cap, max(0.0, dr - low))]
		}
	};
	let s_at = RefCell::new(s_at);
	let s_need = RefCell::new(s_need);
	let mut short = |p: [f64; 2]| -> Res<f64> {
		let t = (s_at.borrow_mut())(p[0], p[1])?;
		Ok((s_need.borrow_mut())(&t))
	};
	let sum = |p: [f64; 2]| p[0] + p[1] / lg;
	// (ahead, e, p, short) of each end, with its path's ahead
	struct G {
		ahead: f64,
		e: f64,
		p: [f64; 2],
		short: f64,
		raw: Option<Asked>,
	}
	let given = s_asked.is_some();
	let mut asked: Vec<G> = match &s_asked {
		Some(list) => list.iter().map(|g| G { ahead: jx::num(&g.ahead), e: jx::num(&g.e), p: g.p(), short: jx::num(&g.short), raw: Some(g.clone()) }).collect(),
		None => {
			let mut out = Vec::new();
			for end in ends.unwrap_or_default().into_iter().flatten() {
				let End { mut need, ahead } = end;
				let path = on_path(ahead);
				let mut path_at = |t: f64| -> Res<[f64; 2]> { Ok(path(t)) };
				let mut sb = |p: [f64; 2]| -> Res<f64> {
					let t = (s_at.borrow_mut())(p[0], p[1])?;
					Ok(need(&t))
				};
				let g = relax(&mut path_at, stand(), e_low(), &mut sb, 0.0)?;
				out.push(G { ahead, e: g.t, p: path(g.t), short: if g.end { g.d } else { 0.0 }, raw: None });
			}
			out
		}
	};
	// the lesser first (a stable sort, as the JS's); two ends that ask the same are one
	asked.sort_by(|a, b| {
		let c = sum(a.p) - sum(b.p);
		if c < 0.0 {
			std::cmp::Ordering::Less
		} else if c > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	});
	let mut kept: Vec<G> = Vec::new();
	for g in asked {
		if let Some(last) = kept.last() {
			if !(g.p[0] != last.p[0] || g.p[1] != last.p[1]) {
				continue;
			}
		}
		kept.push(g);
	}
	let asked = kept;
	let near = NEAR;
	let (bend, drop, r) = if !asked.is_empty() {
		let mut pts = vec![[0.0, 0.0]];
		pts.extend(asked.iter().map(|g| g.p));
		let more = asked.last().unwrap();
		let n = pts.len();
		let mut at1 = |k: f64| -> Res<[f64; 2]> {
			let i = min((n - 2) as f64, floor(k)) as usize;
			let w = k - i as f64;
			let (p, q) = (pts[i], pts[i + 1]);
			Ok(cut([p[0] + (q[0] - p[0]) * w, p[1] + (q[1] - p[1]) * w]))
		};
		let r = relax(&mut at1, 0.0, (n - 1) as f64, &mut short, near)?;
		if r.d > 0.0 && r.all {
			let path = on_path(more.ahead);
			let mut at2 = |e: f64| -> Res<[f64; 2]> { Ok(cut(path(e))) };
			let r2 = relax(&mut at2, more.e, e_low(), &mut short, near)?;
			let [b, d] = at2(r2.t)?;
			(b, d, r2)
		} else {
			let [b, d] = at1(r.t)?;
			(b, d, r)
		}
	} else {
		let path = on_path(ahead);
		let mut at3 = |e: f64| -> Res<[f64; 2]> { Ok(cut(path(e))) };
		let r = relax(&mut at3, stand(), e_low(), &mut short, near)?;
		let [b, d] = at3(r.t)?;
		(b, d, r)
	};
	(s_at.borrow_mut())(bend, drop)?;
	let mut shorts = vec![0.0, if r.end { r.d } else { 0.0 }];
	if !given {
		shorts.extend(asked.iter().map(|g| g.short));
	}
	let out_asked = jx::arr(
		asked
			.iter()
			.map(|g| match &g.raw {
				Some(a) => a.to_js(),
				None => jx::obj(vec![("ahead", jx::n(g.ahead)), ("e", jx::n(g.e)), ("p", jx::arr(vec![jx::n(g.p[0]), jx::n(g.p[1])])), ("short", jx::n(g.short))]),
			})
			.collect(),
	);
	Ok(Lowered { bend, drop, spent: r.d > 0.0 && r.all && bow + bend >= hinge.at(bnd) - 1e-6, short: max_of(&shorts), asked: out_asked })
}

/// `lowered(s)` with the functions it was given (at, need, ends' need: their recorded answers).
pub fn lowered(s: &JsVal, call: &Call) -> Res<JsVal> {
	let slot = |v: &JsVal| match v {
		JsVal::Fn(_, Some(k)) => *k,
		_ => usize::MAX,
	};
	let mut at_cb = call.recorded(slot(s.get("at")));
	let mut need_cb = call.recorded(slot(s.get("need")));
	let mut at = |b: f64, d: f64| -> Res<JsVal> { Ok(at_cb(&[jx::n(b), jx::n(d)])) };
	let mut need = |t: &JsVal| -> f64 { jx::num(&need_cb(&[t.clone()])) };
	let ends = if s.get("ends").is_nullish() {
		None
	} else {
		Some(
			jx::items(s.get("ends"))
				.iter()
				.map(|e| {
					if !jx::truthy(e) {
						return None;
					}
					let mut cb = call.recorded(slot(e.get("need")));
					Some(End::<JsVal> { need: Box::new(move |t: &JsVal| jx::num(&cb(&[t.clone()]))), ahead: jx::num(e.get("ahead")) })
				})
				.collect(),
		)
	};
	let most = if s.get("most").is_nullish() { None } else { Some([jx::num(jx::at(s.get("most"), 0)), jx::num(jx::at(s.get("most"), 1))]) };
	let ls = LowS {
		at: &mut at,
		need: &mut need,
		asked: if jx::truthy(s.get("asked")) { Some(asked_of(s.get("asked"))) } else { None },
		ends,
		ahead: jx::num(s.get("ahead")),
		bow: jx::num(s.get("bow")),
		lean0: jx::num(s.get("lean0")),
		low: jx::num(s.get("low")),
		cap: jx::num(s.get("cap")),
		most,
	};
	Ok(lowered_x(ls)?.to_js())
}

/// Metres a hand target `t` lies past 0.95 of the arm from shoulder i of the standing body at B (p, yaw), if it lies
/// under that shoulder's height plus 0.1 m.
pub fn past_standing_of(bp: V3, yaw: f64, t: V3, i: usize) -> f64 {
	let r = &rig().rest;
	let sh = add(bp, q_rotate(q_y(yaw), sub(r[if i != 0 { j::RIGHT_ARM } else { j::LEFT_ARM }], r[j::HIPS])));
	if t[1] < sh[1] + 0.1 {
		len(sub(t, sh)) - 0.95 * arm_len()
	} else {
		0.0
	}
}
pub fn past_standing(b: &JsVal, t: &JsVal, i: f64) -> Res<f64> {
	Ok(past_standing_of(jx::v3(b.get("p")), jx::num(b.get("yaw")), jx::v3(t), if jx::tn(i) { 1 } else { 0 }))
}

/// The Hips over the floor, standing height 1, of body state B.
fn high_of(b: &Bx) -> f64 {
	(b.p[1] - max_of(&b.feet.iter().map(|f| f.floor.unwrap_or(0.0)).collect::<Vec<_>>())) / hips_h()
}
/// The centre of mass of pose P with a held load ({ kg, at }).
fn with_load(p: &JsVal, load: &JsVal, body: f64) -> V3 {
	let (pos, quat) = mass::pose_parts(p);
	let m = mass::centre_of(&pos, &quat, 1.0);
	let kg = jx::num(load.get("kg"));
	if jx::truthy(load.get("kg")) {
		let at = jx::v3(load.get("at"));
		[0, 1, 2].map(|k| (body * m[k] + kg * at[k]) / (body + kg))
	} else {
		m
	}
}

/// A pose solved for lowBalance: the pose, and its arms where they wait.
struct Node {
	p: JsVal,
	arms: Option<Arms>,
}
/// solveAt(B, U, back, later) as lowBalance calls it.
pub type SolveAt<'a> = dyn FnMut(&Bx, &Ux, f64, Later) -> Res<(JsVal, Option<Arms>)> + 'a;

fn full(n: &mut Node) -> Res<JsVal> {
	if let Some(arms) = n.arms.take() {
		arms(&mut n.p)?;
	}
	Ok(n.p.clone())
}
fn pos_y(p: &JsVal, jn: usize) -> f64 {
	jx::num(jx::at(jx::at(p.get("pos"), jn), 1))
}

/// solve (solve.js) with the balance of a body the assist lowers: solveAt(B, U, back, later).
pub fn low_balance_x(b: &Bx, u: &Ux, solve_at: &mut SolveAt<'_>) -> Res<JsVal> {
	let solve_one = |solve_at: &mut SolveAt<'_>, uu: &Ux, k: f64, left: bool| -> Res<Node> {
		let (p, arms) = solve_at(b, uu, k, if left { Later::Left } else { Later::Lazy })?;
		Ok(Node { p, arms })
	};
	let mut n0 = solve_one(solve_at, u, 0.0, false)?;
	let first = n0.p.clone();
	let was = jx::or(u.get("assist").get("back"), 0.0);
	if !(jx::num(first.get("adds")) > 0.0) && !jx::truthy(first.get("low")) && !jx::tn(was) {
		return full(&mut n0);
	}
	let left = |p: &JsVal| max(0.0, jx::or(p.get("left"), 0.0));
	let sl = slack();
	let past = |p: &JsVal| max(0.0, left(p) - sl);
	let d_is_u = !(jx::truthy(u.get("assist")) && left(&first) > NEAR);
	let du = if d_is_u { u.clone() } else { u.with(vec![("frames", jx::n(FREE))]) };
	// one solve per place of the pelvis (k: SameValueZero, as a Map's keys)
	let mut solved: Vec<(f64, Node)> = Vec::new();
	let mut n0 = Some(n0);
	if d_is_u {
		solved.push((0.0, n0.take().unwrap()));
	}
	let find = |solved: &Vec<(f64, Node)>, k: f64| solved.iter().position(|(x, _)| *x == k || (x.is_nan() && k.is_nan()));
	// read: None (full), Some("legs"), Some("left")
	let posed = |solved: &mut Vec<(f64, Node)>, solve_at: &mut SolveAt<'_>, k: f64, read: Option<&str>| -> Res<JsVal> {
		let at = find(solved, k);
		let fresh = match at {
			None => true,
			Some(i) => !has_pos(&solved[i].1.p) && read != Some("left"),
		};
		let i = if fresh {
			let n = solve_one(solve_at, &du, k, read == Some("left"))?;
			match at {
				Some(i) => {
					solved[i].1 = n;
					i
				}
				None => {
					solved.push((k, n));
					solved.len() - 1
				}
			}
		} else {
			at.unwrap()
		};
		if read.is_some() {
			Ok(solved[i].1.p.clone())
		} else {
			full(&mut solved[i].1)
		}
	};
	let r = posed(&mut solved, solve_at, 0.0, Some("legs"))?;
	let a = jx::num(r.get("adds"));
	let yaw_f = q_rotate(q_y(b.yaw), [0.0, 0.0, 1.0]);
	let on: Vec<&crate::m::solve::Fx> = b.feet.iter().filter(|f| f.planted || matches!(f.key, JsVal::Undef)).collect();
	let feet: Vec<&crate::m::solve::Fx> = if on.is_empty() { b.feet.iter().collect() } else { on };
	let refp = {
		let mut s = feet.first().map(|f| f.a).unwrap_or([f64::NAN; 3]);
		for f in feet.iter().skip(1) {
			s = add(s, f.a);
		}
		mul_div(s, feet.len() as f64)
	};
	let lg = leg();
	let load = u.get("load").clone();
	let ahead = |p: &JsVal| dot(sub(with_load(p, &load, BODY_MASS), refp), yaw_f) - COM_AHEAD * lg;
	let floor = max_of(&b.feet.iter().map(|f| f.floor.unwrap_or(0.0)).collect::<Vec<_>>());
	let knee = |p: &JsVal| min(pos_y(p, j::LEFT_LEG), pos_y(p, j::RIGHT_LEG)) - floor;
	let w = if !b.travel() && b.feet.iter().any(|f| f.planted) {
		smooth(a / SHARE) * smooth((high_of(b) - STAND_W[0]) / (STAND_W[1] - STAND_W[0])) * smooth(knee(&r) / KNEE_UP - 1.0)
	} else {
		0.0
	};
	let mut back = 0.0;
	let push = PUSH * min(jx::num(r.get("assist").get("bend")), PUSH_HINGE);
	let e0 = if w > 0.0 { ahead(&posed(&mut solved, solve_at, 0.0, None)?) } else { 0.0 };
	if past(&r) > NEAR && push > NEAR {
		let (mut m, mut d) = (0.0, past(&r));
		let mut n = 0;
		while n < FORWARD && d > NEAR && m < push {
			let x = min(push, m + d);
			let dx = past(&posed(&mut solved, solve_at, -x, Some("left"))?);
			if dx > d - NEARER {
				break;
			}
			m = x;
			d = dx;
			n += 1;
		}
		back = -m;
	}
	if !jx::tn(back) && e0 > 0.0 {
		let k1 = min(BACK_MOST, e0 / 0.8);
		let d1 = ahead(&posed(&mut solved, solve_at, k1, None)?);
		let k = if d1 < e0 - 1e-9 { min(BACK_MOST, k1 * e0 / (e0 - d1)) } else { k1 };
		back = w * k;
		let reached = left(&r) + 0.001;
		let knee_ok = min(knee(&r), KNEE_UP) - 0.001;
		let bad = |p: &JsVal| left(p) > reached || knee(p) < knee_ok;
		if bad(&posed(&mut solved, solve_at, back, Some("legs"))?) {
			let (mut lo, mut hi) = (0.0, back);
			for _ in 0..6 {
				let m = (lo + hi) / 2.0;
				if bad(&posed(&mut solved, solve_at, m, Some("legs"))?) {
					hi = m;
				} else {
					lo = m;
				}
			}
			back = lo;
		}
	}
	if jx::truthy(u.get("assist")) {
		let mut bb = was;
		let mut n = jx::or(u.get("frames"), 1.0);
		while n > 0.0 && bb != back {
			let step = min(BACK_STEP, max(BACK_STEP / 8.0, (back - bb).abs() / 2.0));
			bb = min(bb + step, max(bb - step, back));
			n -= 1.0;
		}
		back = bb;
	}
	let mut out = if d_is_u {
		posed(&mut solved, solve_at, back, None)?
	} else if jx::tn(back) {
		solve_at(b, u, back, Later::None)?.0
	} else {
		full(n0.as_mut().unwrap())?
	};
	if let Some(a) = out.at_mut("/assist") {
		jx::set(a, "back", jx::n(back));
	}
	jx::del(&mut out, "low");
	// r is the same object as out where both are the pose solved with the pelvis in place (D === U, back 0): the JS's
	// `delete out.low` then removes r.low too, and such a frame gets no low record (ported as it is)
	let r_is_out = d_is_u && back == 0.0;
	let r_low = if r_is_out { jx::truthy(out.get("low")) } else { jx::truthy(r.get("low")) };
	if r_low && high_of(b) >= STAND_W[1] {
		let lo = low_of(&out, b, u, solve_at)?;
		jx::set(&mut out, "low", lo);
	}
	Ok(out)
}
/// a pose's pos is there (the JS's `n.P.pos`: an array, truthy).
fn has_pos(p: &JsVal) -> bool {
	jx::truthy(p.get("pos"))
}
fn mul_div(v: V3, n: f64) -> V3 {
	[v[0] / n, v[1] / n, v[2] / n]
}

/// The low record of pose P (lowBalance).
fn low_of(p: &JsVal, b: &Bx, u: &Ux, solve_at: &mut SolveAt<'_>) -> Res<JsVal> {
	let (pos, quat) = mass::pose_parts(p);
	let mut pts: Vec<[f64; 2]> = Vec::new();
	for (i, f) in b.feet.iter().enumerate() {
		if f.planted {
			pts.extend(mass::corners_of(&pos, &quat, i, 1.0).iter().map(|c| [c[0], c[2]]));
		}
	}
	let m = with_load(p, u.get("load"), BODY_MASS);
	let out = if pts.is_empty() { None } else { Some(hypot(&mass::move_inside(&[m[0], m[2]], &pts, 0.0)?)) };
	let hip = u.get("hip");
	let own = jx::or(u.get("bow"), 0.0).abs() > 0.01
		|| jx::or(u.get("lean"), 0.0).abs() > 0.01
		|| (if hip.is_nullish() { vec![0.0; 3] } else { jx::items(hip).iter().map(jx::num).collect() }).iter().any(|v| v.abs() > 0.01);
	let out_js = out.map(jx::n).unwrap_or(JsVal::Null);
	if !own || !out.is_some_and(|o| o > 0.03) {
		return Ok(jx::obj(vec![("out", out_js)]));
	}
	let uo = u.with(vec![("bow", jx::n(0.0)), ("lean", jx::n(0.0)), ("hip", jx::p3([0.0; 3])), ("assist", JsVal::Null)]);
	let o = low_balance_x(b, &uo, solve_at)?;
	let (trunk, knee, drop) = numbers(&o, b);
	let ob = jx::or(o.get("assist").get("back"), 0.0);
	let oo = if o.get("low").get("out").is_nullish() { JsVal::Null } else { o.get("low").get("out").clone() };
	Ok(jx::obj(vec![("out", out_js), ("open", jx::obj(vec![("trunk", jx::n(trunk)), ("knee", jx::n(knee)), ("drop", jx::n(drop)), ("back", jx::n(ob)), ("out", oo)]))]))
}
const DEG: f64 = 180.0 / PI;
fn angle(a: V3, b: V3) -> f64 {
	let l = len(a) * len(b);
	acos(max(-1.0, min(1.0, dot(a, b) / (if jx::tn(l) { l } else { 1.0 }))))
}
fn knee0() -> f64 {
	let r = &rig().rest;
	angle(sub(r[j::LEFT_LEG], r[j::LEFT_UP_LEG]), sub(r[j::LEFT_FOOT], r[j::LEFT_LEG]))
}
/// The trunk (deg over the standing lean), the more bent knee (deg over the rest pose's) and the drop (m) of pose P.
fn numbers(p: &JsVal, b: &Bx) -> (f64, f64, f64) {
	let (pos, _) = mass::pose_parts(p);
	let v = sub(pos[j::NECK], pos[j::HIPS]);
	let k0 = knee0();
	let knee: Vec<f64> = [[j::LEFT_UP_LEG, j::LEFT_LEG, j::LEFT_FOOT], [j::RIGHT_UP_LEG, j::RIGHT_LEG, j::RIGHT_FOOT]]
		.iter()
		.map(|[a, bb, c]| angle(sub(pos[*bb], pos[*a]), sub(pos[*c], pos[*bb])) - k0)
		.collect();
	let floor = max_of(&b.feet.iter().map(|f| f.floor.unwrap_or(0.0)).collect::<Vec<_>>());
	((atan2(hypot2(v[0], v[2]), v[1]) - rest_incl()) * DEG, max_of(&knee) * DEG, hips_h() - (pos[j::HIPS][1] - floor))
}

/// `lowBalance(B, U, solveAt)` with the function it was given (its recorded answers).
pub fn low_balance(b: &JsVal, u: &JsVal, solve_at: &mut Callback) -> Res<JsVal> {
	let bx = Bx::from_js(b);
	let ux = Ux::from_js(u);
	let mut at = |bb: &Bx, uu: &Ux, k: f64, later: Later| -> Res<(JsVal, Option<Arms>)> {
		let l = match later {
			Later::None => JsVal::Undef,
			Later::Left => JsVal::Str("left".into()),
			Later::Lazy => JsVal::Fn("".into(), None),
		};
		Ok((solve_at(&[bb.v.clone(), uu.to_js(), jx::n(k), l]), None))
	};
	low_balance_x(&bx, &ux, &mut at)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("lowBalance", |call: &mut Call| {
			let b: JsVal = call.arg(0);
			let u: JsVal = call.arg(1);
			let mut solve_at = call.callback(2);
			let result_ = low_balance(&b, &u, &mut solve_at);
			call.done(result_)
		}),
		("lowered", |call: &mut Call| {
			let s: JsVal = call.arg(0);
			let result_ = lowered(&s, call);
			call.done(result_)
		}),
		("pastStanding", |call: &mut Call| {
			let b: JsVal = call.arg(0);
			let t: JsVal = call.arg(1);
			let i: f64 = call.arg(2);
			let result_ = past_standing(&b, &t, i);
			call.done(result_)
		}),
	]
}
