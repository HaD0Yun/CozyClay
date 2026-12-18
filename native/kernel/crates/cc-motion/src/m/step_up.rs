//! engine-simple/step-up.js (202 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion step_up` against the module's traces
//! (each adapter below runs its function on a trace sample).
//!
//! terrain and lift are functions in the JS: `level_now_with` and `stand_on_tops_with` take them as callbacks;
//! `level_now` and `stand_on_tops` keep the JS-value signatures the other modules were written against.
#![allow(clippy::all)]
use crate::js::{JsVal, ToJs};
use crate::math::*;
use crate::state::*;
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::gait::jv;
use super::solve::{LEG_LEN, SOLE, TOE};

// ---- the module's exported values, as the JS has them at load ----
/// A Set in the JS (membership is what it is read for).
pub const FOOTED: [&str; 6] = ["idle", "walk", "run", "push", "turn", "stand"];
pub const STEP_MOST: f64 = 0.49;
const RISE_A: f64 = -0.13;
const RISE_B: f64 = 1.23;
const RISE_P: f64 = 0.8;
const DOWN_END: f64 = 1.25;
const TRAIL_MOST: f64 = 20.0;
const LEAN_BODY: f64 = 2.0;
const CLEAR: f64 = 0.02;
const NUDGE: f64 = 0.12;
const RISE_MOST: f64 = 0.05;
const HOLD_MOST: f64 = 0.35;
const LEVEL: f64 = 0.02;

fn lean_k() -> f64 {
	27.0 * PI / 180.0
}
fn rise_at(u: f64) -> f64 {
	smooth(pow(max(0.0, (u - RISE_A) / (RISE_B - RISE_A)), RISE_P))
}
fn point(a: V3, q: Q, k: f64) -> [f64; 2] {
	let t = q_rotate(q, TOE);
	[a[0] + k * t[0], a[2] + k * t[2]]
}
fn footed(v: &str) -> bool {
	FOOTED.contains(&v)
}
fn away(v: &str) -> bool {
	v == "launch" || (footed(v) && v != "idle" && v != "stand")
}

/// `seatAhead(list, F, props)` (props: whether a prop of that id is there). Holes of the JS array are null.
pub fn seat_ahead_js(list: &JsVal, ff: f64, has_prop: &dyn Fn(&JsVal) -> bool) -> JsVal {
	let mut skip: Vec<JsVal> = Vec::new();
	let items = jv::list(list);
	let verb = |i: usize| items[i].get("verb").str().unwrap_or("").to_string();
	for (i, a) in items.iter().enumerate() {
		let v = verb(i);
		let on = a.get("o").get("on").clone();
		if (v != "sit" && v != "lie") || !has_prop(&on) {
			continue;
		}
		let (mut jj, mut k) = (i, i + 1);
		while jj > 0 && footed(&verb(jj - 1)) {
			jj -= 1;
		}
		while k < items.len() && !away(&verb(k)) {
			k += 1;
		}
		let end = if k < items.len() { jv::num(items[k].get("f")) } else { ff };
		let mut f = jv::num(items[jj].get("f"));
		while f < end {
			let fi = f as usize;
			while skip.len() <= fi {
				skip.push(JsVal::Null);
			}
			if skip[fi].is_nullish() {
				skip[fi] = on.clone();
			}
			f += 1.0;
		}
	}
	jv::arr(skip)
}
/// `seatAhead(list, F, props)`.
pub fn seat_ahead(list: &JsVal, f: f64, props: &Obj<Prop>) -> Res<JsVal> {
	let pj = props.to_js();
	Ok(seat_ahead_js(list, f, &|on| match on {
		JsVal::Str(s) => jv::truthy(pj.get(s)),
		JsVal::Num(n) => jv::truthy(pj.get(&num_str(*n))),
		_ => false,
	}))
}

/// `levelAt(terrain, p, level, skip)`.
pub fn level_at(terrain: &mut Callback, p: &Vec<f64>, level: f64, skip: &JsVal) -> Res<f64> {
	let top = terrain(&[jv::n(p.first().copied().unwrap_or(f64::NAN)), jv::n(p.get(1).copied().unwrap_or(f64::NAN)), jv::n(level + STEP_MOST * LEG_LEN), jv::obj(vec![("skip", skip.clone())])]);
	Ok(if top.is_nullish() { 0.0 } else { jv::opt_num(top.get("y")).unwrap_or(0.0) })
}

/// A stance of a foot: frames s0..s1 planted on frames of the body layer.
#[derive(Clone, Debug)]
struct Stance {
	i: usize,
	s0: f64,
	s1: f64,
	first: bool,
	run: bool,
	d: Option<f64>,
	level: f64,
	shift: Option<[f64; 2]>,
	inside: bool,
}

struct Lift<'a, 'c> {
	f: Option<&'a mut Callback<'c>>,
}
impl<'a, 'c> Lift<'a, 'c> {
	/// up(f) = Math.max(0, lift?.(f)?.[1] ?? 0)
	fn up(&mut self, f: f64) -> f64 {
		match self.f.as_mut() {
			None => 0.0,
			Some(l) => {
				let r = l(&[jv::n(f)]);
				let y = if r.is_nullish() { JsVal::Undef } else { jv::at(&r, 1) };
				max(0.0, jv::opt_num(&y).unwrap_or(0.0))
			}
		}
	}
}

fn mode_at(mode: &JsVal, f: f64) -> f64 {
	if f < 0.0 {
		return f64::NAN;
	}
	jv::opt_num(&jv::at(mode, f as usize)).unwrap_or(f64::NAN)
}
fn on_mode(mode: &JsVal, f: f64) -> bool {
	let m = mode_at(mode, f);
	m != 0.0 && !m.is_nan()
}
fn foot(out: &JsVal, f: f64, i: usize) -> JsVal {
	jv::at(jv::at(out, f as usize).get("feet"), i)
}
fn top_of(t: &JsVal) -> Option<(f64, JsVal)> {
	if t.is_nullish() {
		None
	} else {
		Some((jv::num(t.get("y")), t.get("id").clone()))
	}
}
fn highest(list: Vec<JsVal>) -> Option<(f64, JsVal)> {
	let mut m: Option<(f64, JsVal)> = None;
	for t in list {
		if let Some((y, id)) = top_of(&t) {
			if m.as_ref().map_or(true, |m| y > m.0) {
				m = Some((y, id));
			}
		}
	}
	m
}
fn call_terrain(terrain: &mut Callback, x: f64, z: f64, most: f64, skip: &JsVal, solid: Option<f64>) -> JsVal {
	let mut o = vec![("skip", skip.clone())];
	if let Some(s) = solid {
		o.push(("solid", jv::n(s)));
	}
	terrain(&[jv::n(x), jv::n(z), jv::n(most), jv::obj(o)])
}

struct Pick {
	top: Option<(f64, JsVal)>,
	y: f64,
	hi: Option<(f64, JsVal)>,
	step: Option<(f64, JsVal)>,
}

/// plantsOf(out, mode, terrain, lift, skip) -> (stances, events).
fn plants_of(out: &JsVal, mode: &JsVal, terrain: &mut Callback, lift: &mut Lift, skip: &JsVal) -> (Vec<Stance>, Vec<JsVal>) {
	let ff = jv::len(out) as f64;
	let most = STEP_MOST * LEG_LEN;
	let mut stances: Vec<Stance> = Vec::new();
	for i in 0..2 {
		let mut f = 0.0;
		while f < ff {
			if !on_mode(mode, f) || !jv::truthy(foot(out, f, i).get("planted")) {
				f += 1.0;
				continue;
			}
			let mut g = f;
			while g + 1.0 < ff && on_mode(mode, g + 1.0) && jv::truthy(foot(out, g + 1.0, i).get("planted")) {
				g += 1.0;
			}
			stances.push(Stance { i, s0: f, s1: g, first: f == 0.0 || !on_mode(mode, f - 1.0), run: mode_at(mode, f) == 2.0, d: None, level: 0.0, shift: None, inside: false });
			f = g + 1.0;
		}
	}
	stances.sort_by(|x, y| {
		let c = x.s0 - y.s0;
		let c = if c != 0.0 && !c.is_nan() { c } else { x.i as f64 - y.i as f64 };
		c.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
	});
	let mut events: Vec<JsVal> = Vec::new();
	let mut last: [Option<usize>; 2] = [None, None];
	for si in 0..stances.len() {
		let st = stances[si].clone();
		let ft = foot(out, st.s0, st.i);
		let (fa, fq) = (jv::v3(ft.get("a")), jv::q4(ft.get("q")));
		let [ux, uz] = point(fa, fq, 1.0);
		let ul0 = hypot2(ux - fa[0], uz - fa[2]);
		let ul = if ul0 != 0.0 && !ul0.is_nan() { ul0 } else { 1.0 };
		let dir = [(ux - fa[0]) / ul, (uz - fa[2]) / ul];
		let other = last[1 - st.i].map(|k| stances[k].level);
		let from = match other {
			Some(l) if !st.first => l,
			_ => last[st.i].map(|k| stances[k].level).unwrap_or(0.0),
		};
		let cap = from + if st.run { LEVEL } else { most };
		let sk = jv::at(skip, st.s0 as usize);
		let sk = if matches!(sk, JsVal::Undef) { JsVal::Undef } else { sk };
		let at = |d: f64, terrain: &mut Callback, lift: &mut Lift| -> Pick {
			let pp = |k: f64| {
				let [x, z] = point(fa, fq, k);
				[x + d * dir[0], z + d * dir[1]]
			};
			let c = pp(0.5);
			let top = top_of(&call_terrain(terrain, c[0], c[1], cap, &sk, None));
			let y = top.as_ref().map_or(0.0, |t| t.0);
			let mut his = Vec::new();
			for k in [-0.25, 0.5, 1.0] {
				let q = pp(k);
				let solid = max(y, lift.up(st.s0)) + LEVEL;
				his.push(call_terrain(terrain, q[0], q[1], f64::INFINITY, &sk, Some(solid)));
			}
			let hi = highest(his);
			let step = if st.run {
				None
			} else {
				let mut v = Vec::new();
				for k in [-0.25, 0.5, 1.0] {
					let q = pp(k);
					v.push(call_terrain(terrain, q[0], q[1], y + most, &sk, None));
				}
				highest(v)
			};
			Pick { top, y, hi, step }
		};
		let mut pick = at(0.0, terrain, lift);
		let clean = |q: &Pick| q.step.as_ref().map_or(true, |s| s.0 <= q.y + LEVEL);
		let mut d: Option<f64> = None;
		if !clean(&pick) {
			for sign in [1.0, -1.0] {
				let mut n = 1.0;
				while n <= NUDGE / 0.01 && !clean(&at(sign * n * 0.01, terrain, lift)) {
					n += 1.0;
				}
				if n <= NUDGE / 0.01 {
					let dd = sign * n * 0.01;
					d = Some(dd);
					pick = at(dd, terrain, lift);
					break;
				}
			}
		}
		let level = pick.y;
		let shift = d.filter(|x| *x != 0.0).map(|dd| [dd * dir[0], dd * dir[1]]);
		let inside = match &pick.hi {
			Some(h) => h.0 > max(level, lift.up(st.s0)) + LEVEL,
			None => false,
		};
		let foot_name = jv::s(if st.i == 1 { "R" } else { "L" });
		if inside {
			let h = pick.hi.clone().unwrap();
			let y = max(level, lift.up(st.s0));
			events.push(jv::obj(vec![("f", jv::n(st.s0)), ("foot", foot_name), ("prop", h.1.clone()), ("y", jv::n(y)), ("from", jv::n(from)), ("on", jv::b(false)), ("high", jv::n(h.0)), ("why", jv::s(if st.run { "run" } else if h.0 > cap { "high" } else { "edge" }))]));
		} else if level > 0.0 || from > 0.0 {
			let mut kv = vec![("f", jv::n(st.s0)), ("foot", foot_name), ("prop", pick.top.as_ref().map(|t| jv::or(&t.1, JsVal::Null)).unwrap_or(JsVal::Null)), ("y", jv::n(level)), ("from", jv::n(from)), ("on", jv::b(true))];
			if let Some(dd) = d.filter(|x| *x != 0.0) {
				kv.push(("moved", jv::n(dd)));
			}
			events.push(jv::obj(kv));
		}
		let s = &mut stances[si];
		s.d = d;
		s.level = level;
		s.shift = shift;
		s.inside = inside;
		last[st.i] = Some(si);
	}
	(stances, events)
}

fn mode_js(mode: &Vec<f64>) -> JsVal {
	jv::nums(mode)
}

/// `levelNow(out, mode, terrain, lift, skip)` with lift as a callback (None: null).
pub fn level_now_with(out: &JsVal, mode: &JsVal, terrain: &mut Callback, lift: &mut Option<&mut Callback>, skip: &JsVal) -> Res<f64> {
	let (stances, _) = plants_of(out, mode, terrain, &mut Lift { f: lift.as_mut().map(|x| &mut **x) }, skip);
	Ok(stances.last().map_or(0.0, |s| s.level))
}
/// `levelNow(out, mode, terrain, lift, skip)`: a lift that is a function goes through `level_now_with`.
pub fn level_now(out: &JsVal, mode: &Vec<f64>, terrain: &mut Callback, lift: &JsVal, skip: &Vec<String>) -> Res<f64> {
	if !lift.is_nullish() {
		return Err(Thrown::Other("step-up.levelNow: lift is a function; call level_now_with".into()));
	}
	level_now_with(out, &mode_js(mode), terrain, &mut None, &skip.to_js())
}

/// A swing frame's lift: { g, need, y, floor, x, z }.
#[derive(Clone, Copy, Debug)]
struct LiftF {
	g: f64,
	need: f64,
	y: f64,
	floor: f64,
	x: f64,
	z: f64,
}
#[derive(Clone, Debug)]
struct Top {
	g: f64,
	top: f64,
	ys: [f64; 3],
	x: f64,
	z: f64,
}

/// `standOnTops(out, mode, terrain, lift, skip = [], drawn = null)` with terrain and lift as callbacks (None: null);
/// out changed in place.
pub fn stand_on_tops_with(out: &mut JsVal, mode: &JsVal, terrain: Option<&mut Callback>, lift: &mut Option<&mut Callback>, skip: &JsVal, drawn: &JsVal) -> Res<JsVal> {
	let Some(terrain) = terrain else { return Ok(jv::arr(vec![])) };
	let ff = jv::len(out) as f64;
	let mut lift = Lift { f: lift.as_mut().map(|x| &mut **x) };
	let (stances, events) = plants_of(out, mode, terrain, &mut lift, skip);
	if !stances.iter().any(|s| s.level > 0.0 || s.shift.is_some()) {
		return Ok(jv::arr(events));
	}
	enum Share {
		Step(f64),
		Rise(f64, f64),
		Down(f64, f64),
	}
	let landed = |st: &Stance, out: &JsVal| st.s0 > 0.0 && mode_at(mode, st.s0 - 1.0) == 4.0 && jv::list(jv::at(out, st.s0 as usize - 1).get("feet")).iter().all(|ft| !jv::truthy(ft.get("planted")));
	let mut share: Vec<(f64, Share)> = Vec::new();
	for (k, st) in stances.iter().enumerate() {
		let d = st.level - if k > 0 { stances[k - 1].level } else { 0.0 };
		let prev = stances[..k].iter().rev().find(|s| s.i == st.i && s.s1 < st.s0);
		if d == 0.0 || d.is_nan() {
			continue;
		}
		if st.first || landed(st, out) {
			share.push((d, Share::Step(st.s0)));
			continue;
		}
		if d > 0.0 {
			let nx = stances.get(k + 1).map_or(st.s0 + TRAIL_MOST, |s| s.s0);
			let dd = max(4.0, min(TRAIL_MOST, nx - st.s0));
			share.push((d, Share::Rise(st.s0, dd)));
			continue;
		}
		let t0 = prev.map_or(st.s0 - 8.0, |p| p.s1 + 1.0);
		share.push((d, Share::Down(t0, max(1.0, st.s0 - t0))));
	}
	let share_at = |s: &Share, f: f64| match s {
		Share::Step(s0) => {
			if f >= *s0 {
				1.0
			} else {
				0.0
			}
		}
		Share::Rise(s0, dd) => rise_at((f - s0) / dd),
		Share::Down(t0, dd) => smooth((f - t0) / dd / DOWN_END),
	};
	let move_of = |i: usize, f: f64| -> Option<[f64; 2]> {
		if let Some(st) = stances.iter().find(|s| s.i == i && s.s0 <= f && s.s1 >= f) {
			return st.shift;
		}
		let a = stances.iter().rev().find(|s| s.i == i && s.s1 < f);
		let b = stances.iter().find(|s| s.i == i && s.s0 > f);
		let e = match (a, b) {
			(Some(a), Some(b)) => smooth((f - a.s1) / (b.s0 - a.s1)),
			(Some(_), None) => 0.0,
			_ => 1.0,
		};
		let (sa, sb) = (a.and_then(|x| x.shift), b.and_then(|x| x.shift));
		if sa.is_some() || sb.is_some() {
			let (pa, pb) = (sa.unwrap_or([0.0, 0.0]), sb.unwrap_or([0.0, 0.0]));
			Some([pa[0] * (1.0 - e) + pb[0] * e, pa[1] * (1.0 - e) + pb[1] * e])
		} else {
			None
		}
	};
	// a foot (a, q) moved along by m
	let moved = |ft: &JsVal, m: Option<[f64; 2]>| -> (JsVal, bool) {
		match m {
			Some(m) => {
				let a = jv::v3(ft.get("a"));
				(jv::with(ft, vec![("a", JsVal::from_v3([a[0] + m[0], a[1], a[2] + m[1]]))]), true)
			}
			None => (ft.clone(), false),
		}
	};
	let steps = |g: f64, i: usize, out: &JsVal| {
		let m = mode_at(mode, g);
		m == 1.0 || m == 2.0 || (m == 3.0 && jv::truthy(foot(out, g, 1 - i).get("planted")))
	};
	let mut lifts: [std::collections::HashMap<i64, LiftF>; 2] = [Default::default(), Default::default()];
	for i in 0..2 {
		let mine: Vec<&Stance> = stances.iter().filter(|q| q.i == i).collect();
		for a in mine {
			let t0 = a.s1;
			let next = stances.iter().find(|q| q.i == i && q.s0 > a.s1);
			let span = next.map_or(ff, |n| n.s0) - t0 - 1.0;
			let cnt = if span > 0.0 { span as usize } else { 0 };
			let stop = (0..cnt).position(|n| !steps(t0 + 1.0 + n as f64, i, out)).map(|x| x as i64).unwrap_or(-1);
			let b = if stop < 0 { next } else { None };
			let t1 = if stop < 0 { next.map_or(ff, |n| n.s0) } else { t0 + 1.0 + stop as f64 };
			if t1 - t0 < 2.0 {
				continue;
			}
			let ya = a.level;
			let yb = b.map_or(ya, |b| b.level);
			let cap = max(ya, yb) + 0.01;
			let at = |g: f64| -> JsVal { moved(&foot(out, g, i), move_of(i, g)).0 };
			let n = t1 - t0;
			let pp = |g: f64| -> [f64; 2] {
				let gg = at(min(ff - 1.0, g));
				let a = jv::v3(gg.get("a"));
				[a[0], a[2]]
			};
			let place = |g: f64, v0: f64| -> [f64; 2] {
				if v0 == 0.0 || v0.is_nan() || b.is_none() {
					return pp(g);
				}
				let u = (g - t0) / n;
				let v = (if yb > ya { max(0.0, (u - v0) / (1.0 - v0)) } else { min(1.0, u / (1.0 - v0)) }) * n + t0;
				let k = floor(v);
				let w = v - k;
				let (p, q) = (pp(k), pp(min(t1, k + 1.0)));
				[p[0] + (q[0] - p[0]) * w, p[1] + (q[1] - p[1]) * w]
			};
			let tops = |v0: f64, terrain: &mut Callback| -> Vec<Top> {
				let mut r = Vec::new();
				let mut g = t0 + 1.0;
				while g < t1 {
					let gg = at(g);
					let (ga, gq) = (jv::v3(gg.get("a")), jv::q4(gg.get("q")));
					let [x, z] = place(g, v0);
					let (dx, dz) = (x - ga[0], z - ga[2]);
					let sk = jv::at(skip, g as usize);
					let mut ys = [0.0; 3];
					for (n, k) in [-0.25, 0.0, 1.0].iter().enumerate() {
						let [px, pz] = point(ga, gq, *k);
						let t = call_terrain(terrain, px + dx, pz + dz, cap, &sk, None);
						ys[n] = if t.is_nullish() { 0.0 } else { jv::opt_num(t.get("y")).unwrap_or(0.0) };
					}
					r.push(Top { g, top: max_of(&ys), ys, x, z });
					g += 1.0;
				}
				r
			};
			let rise = min(0.6, max(0.25, (yb - ya) / (RISE_MOST * n)));
			let up_at = |tt: &[Top]| tt.iter().find(|t| t.ys.iter().any(|y| *y >= yb - 0.01)).map_or(0.6, |c| (c.g - t0) / n);
			let base_of = |tt: &[Top]| -> Box<dyn Fn(f64) -> f64> {
				if yb > ya {
					let uc = up_at(tt);
					return Box::new(move |v| ya + (yb - ya) * smooth(v / min(0.6, max(rise, uc))));
				}
				if yb < ya {
					let c = tt.iter().rev().find(|t| t.ys.iter().any(|y| *y >= ya - 0.01));
					let ud = c.map_or(0.4, |c| (c.g - t0) / n);
					let u0 = min(0.6, ud);
					return Box::new(move |v| ya + (yb - ya) * smooth((v - u0) / (1.0 - u0)));
				}
				Box::new(move |_| ya)
			};
			let needs = |tt: &[Top], base: &dyn Fn(f64) -> f64| -> Vec<f64> {
				tt.iter()
					.map(|t| {
						let gg = at(t.g);
						let (ga, gq) = (jv::v3(gg.get("a")), jv::q4(gg.get("q")));
						let v = (t.g - t0) / n;
						let arch = sqrt(sin(PI * v));
						let low = ga[1] + base(v) + min(q_rotate(gq, TOE)[1], q_rotate(gq, SOLE)[1]);
						if yb != ya && t.top != 0.0 && !t.top.is_nan() && !(a.inside && v < 0.25) {
							max(0.0, t.top + CLEAR * arch - low)
						} else {
							0.0
						}
					})
					.collect()
			};
			let made = |tt: Vec<Top>| -> Vec<LiftF> {
				let base = base_of(&tt);
				let need = needs(&tt, &*base);
				let arches: Vec<f64> = tt.iter().map(|t| sin(PI * (t.g - t0) / n)).collect();
				tt.iter()
					.enumerate()
					.map(|(k, t)| {
						let mut bump = 0.0;
						for (jj, v) in need.iter().enumerate() {
							if *v > 0.0 {
								bump = max(bump, v * min(1.0, arches[k] / arches[jj]));
							}
						}
						bump = min_of(&[bump, RISE_MOST * (t.g - t0), RISE_MOST * (t1 - t.g)]);
						LiftF { g: t.g, need: need[k], y: base((t.g - t0) / n) + bump, floor: if a.inside && (t.g - t0) / n < 0.25 { 0.0 } else { t.top }, x: t.x, z: t.z }
					})
					.collect()
			};
			let fastest = |s: &[LiftF]| -> f64 {
				let mut m = 0.0;
				let p0 = pp(t0);
				let mut p = [p0[0], p0[1], jv::f(at(t0).get("a"), 1) + ya];
				let pt1 = pp(t1);
				let mut all: Vec<LiftF> = s.to_vec();
				all.push(LiftF { g: t1, need: 0.0, y: yb, floor: 0.0, x: pt1[0], z: pt1[1] });
				for l in &all {
					let q = [l.x, l.z, jv::f(at(min(ff - 1.0, l.g)).get("a"), 1) + l.y];
					m = max(m, hypot3(q[0] - p[0], q[1] - p[1], q[2] - p[2]));
					p = q;
				}
				m
			};
			let mut s = made(tops(0.0, terrain));
			if b.is_some() && yb > ya && s.iter().any(|l| l.need > 0.0) {
				let mut v0 = 0.0;
				let mut tt = tops(0.0, terrain);
				let mut k = 1.0;
				while k <= HOLD_MOST / 0.05 && up_at(&tt) < rise {
					v0 = k * 0.05;
					tt = tops(v0, terrain);
					k += 1.0;
				}
				if v0 != 0.0 {
					s = made(tt);
				}
			} else if b.is_some() && yb < ya {
				let mut k = 1.0;
				while k <= HOLD_MOST / 0.05 {
					let q = made(tops(k * 0.05, terrain));
					if fastest(&q) < fastest(&s) - 1e-9 {
						s = q;
					}
					k += 1.0;
				}
			}
			for l in s {
				lifts[i].insert(l.g as i64, l);
			}
		}
	}
	let drawn_at = |d: &JsVal, f: f64| -> f64 {
		if d.is_nullish() {
			return 0.0;
		}
		jv::opt_num(&jv::at(d, f as usize)).unwrap_or(0.0)
	};
	let drawn_feet = if drawn.is_nullish() { JsVal::Undef } else { drawn.get("feet").clone() };
	let drawn_up = if drawn.is_nullish() { JsVal::Undef } else { drawn.get("up").clone() };
	let mut f = 0.0;
	while f < ff {
		if !on_mode(mode, f) {
			f += 1.0;
			continue;
		}
		let b = jv::at(out, f as usize);
		let (mut off, mut lean) = (0.0, 0.0);
		for (d, s) in &share {
			let w = share_at(s, f);
			off += d * w;
			if *d > 0.0 {
				lean = max(lean, lean_k() * LEAN_BODY * d / LEG_LEN * 4.0 * w * (1.0 - w));
			}
		}
		let mut changed = false;
		let mut feet: Vec<JsVal> = Vec::new();
		for (i, ft0) in jv::list(b.get("feet")).iter().enumerate() {
			let (ft, mv) = moved(ft0, move_of(i, f));
			let st = if jv::truthy(ft.get("planted")) { stances.iter().find(|s| s.i == i && s.s0 <= f && s.s1 >= f) } else { None };
			let l = if st.is_some() { None } else { lifts[i].get(&(f as i64)).copied() };
			if st.is_none() && l.is_none() && mode_at(mode, f) == 4.0 {
				changed |= mv;
				feet.push(ft);
				continue;
			}
			let did = if drawn_feet.is_nullish() { JsVal::Undef } else { jv::at(&drawn_feet, i) };
			let want = match (st, l) {
				(Some(s), _) => s.level,
				(None, Some(l)) => l.y,
				_ => off,
			};
			let y = max(0.0, want - lift.up(f) - drawn_at(&did, f));
			let fl = match l {
				Some(l) => max(0.0, l.floor - lift.up(f) - drawn_at(&did, f)),
				None => y,
			};
			let yt = y != 0.0 && !y.is_nan();
			let flt = fl != 0.0 && !fl.is_nan();
			if yt || flt || l.is_some() {
				let a = jv::v3(ft.get("a"));
				let mut kv = vec![("a", JsVal::from_v3([l.map_or(a[0], |l| l.x), a[1] + y, l.map_or(a[2], |l| l.z)]))];
				if flt {
					kv.push(("floor", jv::n(jv::opt_num(ft.get("floor")).unwrap_or(0.0) + fl)));
				}
				feet.push(jv::with(&ft, kv));
				changed = true;
			} else {
				changed |= mv;
				feet.push(ft);
			}
		}
		let y = max(0.0, off - lift.up(f) - drawn_at(&drawn_up, f));
		if (y != 0.0 && !y.is_nan()) || (lean != 0.0 && !lean.is_nan()) || changed {
			let bp = jv::v3(b.get("p"));
			let nb = jv::with(&b, vec![("p", JsVal::from_v3([bp[0], bp[1] + y, bp[2]])), ("lean", jv::n(jv::num(b.get("lean")) + lean)), ("feet", jv::arr(feet))]);
			jv::put(out, f as usize, nb);
		}
		f += 1.0;
	}
	Ok(jv::arr(events))
}

/// `standOnTops(out, mode, terrain, lift, skip, drawn)`: a terrain or lift that is a function goes through
/// `stand_on_tops_with` (this JS-value form handles only their null).
pub fn stand_on_tops(out: &mut JsVal, mode: &Vec<f64>, terrain: &JsVal, lift: &JsVal, skip: &Vec<String>, drawn: &JsVal) -> Res<JsVal> {
	let _ = lift; // with no terrain nothing reads lift
	if jv::truthy(terrain) {
		return Err(Thrown::Other("step-up.standOnTops: terrain and lift are functions; call stand_on_tops_with".into()));
	}
	stand_on_tops_with(out, &mode_js(mode), None, &mut None, &skip.to_js(), drawn)
}

fn fn_callback(call: &Call, v: &JsVal) -> Option<Box<Callback<'static>>> {
	match v {
		JsVal::Fn(_, Some(slot)) => Some(call.recorded(*slot)),
		JsVal::Fn(_, None) => Some(Box::new(|_: &[JsVal]| JsVal::Undef)),
		_ => None,
	}
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("levelAt", |call: &mut Call| {
			let mut terrain = call.callback(0);
			let p: Vec<f64> = call.arg(1);
			let level: f64 = call.arg(2);
			let skip: JsVal = call.arg(3);
			call.done(level_at(&mut terrain, &p, level, &skip))
		}),
		("levelNow", |call: &mut Call| {
			let out: JsVal = call.arg(0);
			let mode: JsVal = call.arg(1);
			let mut terrain = call.callback(2);
			let lift_v: JsVal = call.arg(3);
			let skip: JsVal = call.arg(4);
			let mut lift = fn_callback(call, &lift_v);
			let mut lift_ref: Option<&mut Callback> = lift.as_deref_mut();
			call.done(level_now_with(&out, &mode, &mut terrain, &mut lift_ref, &skip))
		}),
		("seatAhead", |call: &mut Call| {
			let list: JsVal = call.arg(0);
			let f: f64 = call.arg(1);
			let props: JsVal = call.arg(2);
			call.done(Ok(seat_ahead_js(&list, f, &|on| match on {
				JsVal::Str(s) => jv::truthy(props.get(s)),
				JsVal::Num(n) => jv::truthy(props.get(&num_str(*n))),
				_ => false,
			})))
		}),
		("standOnTops", |call: &mut Call| {
			let mut out: JsVal = call.arg(0);
			let mode: JsVal = call.arg(1);
			let terrain_v: JsVal = call.arg(2);
			let lift_v: JsVal = call.arg(3);
			let skip: JsVal = call.arg(4);
			let drawn: JsVal = call.arg(5);
			let mut terrain = fn_callback(call, &terrain_v);
			let mut lift = fn_callback(call, &lift_v);
			let mut lift_ref: Option<&mut Callback> = lift.as_deref_mut();
			let r = stand_on_tops_with(&mut out, &mode, terrain.as_deref_mut(), &mut lift_ref, &skip, &drawn);
			if !call.args.is_empty() {
				call.args[0] = out;
			}
			call.done(r)
		}),
	]
}
