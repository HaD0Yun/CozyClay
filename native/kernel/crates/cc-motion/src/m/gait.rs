//! engine-simple/gait.js (316 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion gait` against the module's traces
//! (each adapter below runs its function on a trace sample).
//!
//! The body layer's state and frames are JS objects the modules spread and extend (`{ ...st, lastB }`), so this
//! lane works on them as JS values (`jv`), the arithmetic on typed numbers.
#![allow(clippy::all)]
use crate::js::{JsVal, ToJs};
use crate::math::*;
use crate::rig::{j, rig};
use crate::state::*;
use crate::trace::{Adapter, Call};
use crate::types::*;

use super::foot_turn::{FootTurn, GFoot, Land};
use super::gait_data::{curve_of, run_at_t, run_curve_at, walk_curve, RUN_HIPS, WALK_SPEED, WALK_WRIST};
use super::pace::{end_split_t, fit_count_t, pace_t, warp_t, Fit, FitOpts, LandE};
use super::path::build_path_t;
use super::solve::{LEG_LEN, SOLE, TOE};
use super::walk_top::{turn_on_spot_t, walk_step, WALK_STRIDE};

/// JS values as the body layer handles them: build, read and spread objects and arrays.
pub mod jv {
	use crate::js::JsVal;
	pub fn n(x: f64) -> JsVal {
		JsVal::Num(x)
	}
	pub fn b(x: bool) -> JsVal {
		JsVal::Bool(x)
	}
	pub fn s(x: &str) -> JsVal {
		JsVal::Str(x.to_string())
	}
	/// A function value (what a trace holds for one).
	pub fn func(name: &str) -> JsVal {
		JsVal::Fn(name.to_string(), None)
	}
	pub fn arr(v: Vec<JsVal>) -> JsVal {
		JsVal::array(v)
	}
	pub fn nums(v: &[f64]) -> JsVal {
		JsVal::array(v.iter().map(|x| JsVal::Num(*x)).collect())
	}
	pub fn obj(kv: Vec<(&str, JsVal)>) -> JsVal {
		JsVal::object(kv.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
	}
	/// JS ToNumber of a primitive (undefined NaN, null 0, a boolean 0 or 1).
	pub fn num(v: &JsVal) -> f64 {
		match v {
			JsVal::Num(x) => *x,
			JsVal::Null => 0.0,
			JsVal::Bool(b) => {
				if *b {
					1.0
				} else {
					0.0
				}
			}
			JsVal::Str(s) => s.trim().parse().unwrap_or(f64::NAN),
			_ => f64::NAN,
		}
	}
	/// A number, None for null or undefined (`x ?? fallback`).
	pub fn opt_num(v: &JsVal) -> Option<f64> {
		if v.is_nullish() {
			None
		} else {
			Some(num(v))
		}
	}
	/// JS truthiness.
	pub fn truthy(v: &JsVal) -> bool {
		match v {
			JsVal::Undef | JsVal::Null => false,
			JsVal::Bool(b) => *b,
			JsVal::Num(x) => *x != 0.0 && !x.is_nan(),
			JsVal::Str(s) => !s.is_empty(),
			_ => true,
		}
	}
	/// The items of an array (none for anything else).
	pub fn list(v: &JsVal) -> &[JsVal] {
		match v {
			JsVal::Arr(a) => a,
			_ => &[],
		}
	}
	pub fn len(v: &JsVal) -> usize {
		match v {
			JsVal::Arr(a) => a.len(),
			JsVal::Typed(_, a) => a.len(),
			_ => 0,
		}
	}
	/// Item i of an array or typed array (undefined past its end).
	pub fn at(v: &JsVal, i: usize) -> JsVal {
		match v {
			JsVal::Arr(a) => a.get(i).cloned().unwrap_or(JsVal::Undef),
			JsVal::Typed(_, a) => a.get(i).map(|x| JsVal::Num(*x)).unwrap_or(JsVal::Undef),
			_ => JsVal::Undef,
		}
	}
	pub fn f(v: &JsVal, i: usize) -> f64 {
		match v {
			JsVal::Arr(a) => a.get(i).map(num).unwrap_or(f64::NAN),
			JsVal::Typed(_, a) => a.get(i).copied().unwrap_or(f64::NAN),
			_ => f64::NAN,
		}
	}
	pub fn to_nums(v: &JsVal) -> Vec<f64> {
		match v {
			JsVal::Arr(a) => a.iter().map(num).collect(),
			JsVal::Typed(_, a) => a.clone(),
			_ => Vec::new(),
		}
	}
	pub fn v2(v: &JsVal) -> [f64; 2] {
		[f(v, 0), f(v, 1)]
	}
	pub fn v3(v: &JsVal) -> [f64; 3] {
		[f(v, 0), f(v, 1), f(v, 2)]
	}
	pub fn q4(v: &JsVal) -> [f64; 4] {
		[f(v, 0), f(v, 1), f(v, 2), f(v, 3)]
	}
	/// `{ ...base, k: v, ... }`: the fields of base (none when it is no object), then each given one set.
	pub fn with(base: &JsVal, kv: Vec<(&str, JsVal)>) -> JsVal {
		let mut o = match base {
			JsVal::Obj(f) => JsVal::Obj(f.clone()),
			_ => JsVal::object(Vec::new()),
		};
		for (k, v) in kv {
			set(&mut o, k, v);
		}
		o
	}
	/// `o[k] = v` (in place where o has k, else at the end).
	pub fn set(o: &mut JsVal, k: &str, v: JsVal) {
		if let JsVal::Obj(f) = o {
			match f.iter_mut().find(|(x, _)| x == k) {
				Some(slot) => slot.1 = v,
				None => f.push((k.to_string(), v)),
			}
		}
	}
	/// `a[i] = v` on an array.
	pub fn put(a: &mut JsVal, i: usize, v: JsVal) {
		if let JsVal::Arr(items) = a {
			while items.len() <= i {
				items.push(JsVal::Undef);
			}
			items[i] = v;
		}
	}
	/// `x ?? y`.
	pub fn or(x: &JsVal, y: JsVal) -> JsVal {
		if x.is_nullish() {
			y
		} else {
			x.clone()
		}
	}
}

// ---- the module's exported values, as the JS has them at load ----
pub const STAND_Y: f64 = 1.0307487182617188;
const SETTLE: f64 = 3.0;
const WALK_TRAIL: f64 = 0.06;

fn hip_fwd() -> f64 {
	rig().rest[j::HIPS][2]
}
fn foot_x() -> f64 {
	rig().rest[j::LEFT_FOOT][0]
}
fn foot_z() -> f64 {
	rig().rest[j::LEFT_FOOT][2]
}

/// The gait tables (GAIT): walk, run, push, as ordered maps of numbers (JS key order).
pub fn gait_table(kind: &str) -> Option<Obj<f64>> {
	let o = |kv: &[(&str, f64)]| Obj(kv.iter().map(|(k, v)| (k.to_string(), *v)).collect());
	Some(match kind {
		"walk" => o(&[("stepFrames", 12.0), ("sw", 0.8), ("maxStride", WALK_STRIDE), ("lift", 0.06), ("base", -0.016), ("bobA", 0.0), ("bobPh", 0.4), ("lean", 0.13), ("heelOff", 0.8), ("strike", -0.3), ("drop", 0.0), ("pitch", 0.0), ("bow", 0.0), ("trail", 0.0), ("toe", 0.0), ("pulse", 0.0), ("heelT", 0.5), ("liftSkew", 0.6)]),
		"run" => o(&[("bobA", 0.0), ("bobPh", 0.4), ("heelOff", 0.45), ("strike", -0.05), ("drop", 0.0), ("pitch", 0.0), ("bow", 0.0), ("trail", 0.0), ("toe", 0.0), ("pulse", 0.0), ("heelT", 0.0), ("liftSkew", 0.75)]),
		"push" => o(&[("stepFrames", 12.0), ("sw", 0.6), ("maxStride", 0.4), ("lift", 0.02), ("base", 0.0), ("bobA", 0.012), ("bobPh", 0.4), ("lean", 0.0), ("heelOff", 0.0), ("strike", 0.0), ("drop", 0.27), ("pitch", 0.62), ("bow", 0.22), ("trail", 0.6), ("toe", 0.5), ("pulse", 0.6), ("heelT", 0.0), ("liftSkew", 1.0)]),
		_ => return None,
	})
}

fn gv(g: &Obj<f64>, k: &str) -> f64 {
	g.get(k).copied().unwrap_or(f64::NAN)
}
fn gopt(g: &Obj<f64>, k: &str) -> Option<f64> {
	g.get(k).copied()
}

fn run_base() -> f64 {
	let r = rig();
	r.rest[j::HIPS][1] - (1.0 - RUN_HIPS) * r.rest[j::LEFT_UP_LEG][1] - STAND_Y
}
fn run_at(v: f64) -> Obj<f64> {
	run_at_t(v, &gait_table("walk").unwrap(), &gait_table("run").unwrap(), run_base())
}
/// gaitAt(kind, v): a run's at its speed; an unknown kind has none (the JS reads fields of undefined).
fn gait_at(kind: &str, v: f64) -> Res<Obj<f64>> {
	if kind == "run" {
		Ok(run_at(v))
	} else {
		gait_table(kind).ok_or_else(|| Thrown::Other(format!("no gait {kind}")))
	}
}
fn side_step() -> f64 {
	let r = rig();
	2.0 * sqrt(pow(0.998 * LEG_LEN, 2.0) - pow(r.rest[j::LEFT_UP_LEG][1] - 0.012 + -0.016 - r.ankle_height, 2.0))
}
fn longest_step(w: [f64; 2], g: &Obj<f64>) -> f64 {
	let l = hypot2(w[0], w[1]);
	if l > 1e-9 {
		1.0 / hypot2(w[1] / l / gv(g, "maxStride"), w[0] / l / side_step())
	} else {
		gv(g, "maxStride")
	}
}

/// gait.js fitCount (a wrapper of pace.js fitCount): { stepFrames, room, kind = "walk", how, end, G }.
fn fit_count(l: f64, steps: f64, way: [f64; 2], step_frames: Option<f64>, room: f64, kind: &str, how: &JsVal, end: bool, g: Option<Obj<f64>>) -> Res<Fit> {
	let g = match g {
		Some(g) => g,
		None => gait_at(kind, l * 24.0 / max(1.0, room))?,
	};
	let sf = step_frames.unwrap_or(if kind != "walk" { gv(&g, "stepFrames") } else if l > 0.03 { 13.0 } else { 11.0 });
	let (ease, burst) = super::pace::how_of(how);
	Ok(fit_count_t(l, steps, &FitOpts { sf, step_frames, room, g: &g, gait: jv::s(kind), ease, burst, longest: longest_step(way, &g), end }))
}

fn ends_told(ends: &[LandE], way: [f64; 2], kind: &str, g: &Obj<f64>) -> JsVal {
	let u = if hypot2(way[0], way[1]) > 1e-9 { way } else { [0.0, 1.0] };
	end_split_t(ends, &jv::s(kind), longest_step(way, g), g, u, [[foot_x(), foot_z()], [-foot_x(), foot_z()]], [0.0, hip_fwd()], 0.04)
}

const KEYS: [&str; 16] = ["sw", "lift", "base", "bobA", "bobPh", "lean", "heelOff", "strike", "drop", "pitch", "bow", "trail", "toe", "pulse", "heelT", "liftSkew"];
/// blend([r, p], v): the walk, run and push mixed.
fn blend(r: f64, p: f64, v: f64) -> Obj<f64> {
	let walk = gait_table("walk").unwrap();
	let push = gait_table("push").unwrap();
	let rr = if r != 0.0 && !r.is_nan() { run_at(v) } else { walk.clone() };
	Obj(KEYS.iter().map(|k| (k.to_string(), gv(&walk, k) + r * (gv(&rr, k) - gv(&walk, k)) + p * (gv(&push, k) - gv(&walk, k)))).collect())
}

fn dir2(yaw: f64) -> [f64; 2] {
	[sin(yaw), cos(yaw)]
}
fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
	hypot2(a[0] - b[0], a[1] - b[1])
}
fn mix2(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
	[mix(a[0], b[0], t), mix(a[1], b[1], t)]
}
fn yaw_to(a: [f64; 2], b: [f64; 2]) -> f64 {
	atan2(b[0] - a[0], b[1] - a[1])
}

/// `hang(s)`: the rest hand in the pelvis frame.
pub fn hang(s: f64) -> Res<V3> {
	Ok(hang_t(s))
}
pub fn hang_t(s: f64) -> V3 {
	[s * 0.22, -0.13, 0.02]
}

/// `home(c, yaw, s)`.
pub fn home(c: &Vec<f64>, yaw: f64, s: f64) -> Res<Vec<f64>> {
	Ok(home_t([c.first().copied().unwrap_or(f64::NAN), c.get(1).copied().unwrap_or(f64::NAN)], yaw, s).to_vec())
}
pub fn home_t(c: [f64; 2], yaw: f64, s: f64) -> [f64; 2] {
	let [sn, cs] = dir2(yaw);
	[c[0] + s * foot_x() * cs + foot_z() * sn, c[1] - s * foot_x() * sn + foot_z() * cs]
}

/// `footPose(g, lift, yaw, pitch)` -> (a, q).
pub fn foot_pose_t(g: [f64; 2], lift: f64, yaw: f64, pitch: f64) -> (V3, Q) {
	let q = q_mul(q_y(yaw), q_x(pitch));
	let [sn, cs] = dir2(yaw);
	let pivot = if pitch > 0.0 { [g[0] + sn * TOE[2], lift, g[1] + cs * TOE[2]] } else { [g[0], lift, g[1]] };
	(sub(pivot, q_rotate(q, if pitch > 0.0 { TOE } else { SOLE })), q)
}
/// footPose as the JS object { a, q }, with planted when given.
pub fn foot_js(g: [f64; 2], lift: f64, yaw: f64, pitch: f64, planted: Option<bool>) -> JsVal {
	let (a, q) = foot_pose_t(g, lift, yaw, pitch);
	let mut kv = vec![("a", JsVal::from_v3(a)), ("q", JsVal::from_q4(q))];
	if let Some(p) = planted {
		kv.push(("planted", jv::b(p)));
	}
	jv::obj(kv)
}
/// `footPose(g, lift, yaw, pitch)`.
pub fn foot_pose(g: &Vec<f64>, lift: f64, yaw: f64, pitch: f64) -> Res<JsVal> {
	Ok(foot_js([g.first().copied().unwrap_or(f64::NAN), g.get(1).copied().unwrap_or(f64::NAN)], lift, yaw, pitch, None))
}

/// The stepper's view of a state: { p, yaw, feet }.
fn feet_of(st: &JsVal) -> [GFoot; 2] {
	let f = st.get("feet");
	[0, 1].map(|i| {
		let x = jv::at(f, i);
		GFoot { g: jv::v2(x.get("g")), yaw: jv::num(x.get("yaw")) }
	})
}
fn gfoot_js(f: &GFoot) -> JsVal {
	jv::obj(vec![("g", jv::nums(&f.g)), ("yaw", jv::n(f.yaw))])
}
fn state_js(p: [f64; 2], yaw: f64, feet: &[GFoot; 2]) -> JsVal {
	jv::obj(vec![("p", jv::nums(&p)), ("yaw", jv::n(yaw)), ("feet", jv::arr(feet.iter().map(gfoot_js).collect()))])
}

/// `standB(st)` on the JS state.
pub fn stand_b_js(st: &JsVal) -> JsVal {
	let yaw = jv::num(st.get("yaw"));
	let [sn, cs] = dir2(yaw);
	let p = st.get("p");
	let feet: Vec<JsVal> = jv::list(st.get("feet")).iter().map(|f| foot_js(jv::v2(f.get("g")), 0.0, jv::num(f.get("yaw")), 0.0, Some(true))).collect();
	jv::obj(vec![
		("p", jv::nums(&[jv::f(p, 0) + sn * hip_fwd(), STAND_Y, jv::f(p, 1) + cs * hip_fwd()])),
		("q", JsVal::from_q4(q_y(yaw))),
		("yaw", jv::n(yaw)),
		("lean", jv::n(0.0)),
		("twist", jv::n(0.0)),
		("feet", jv::arr(feet)),
		("hands", jv::arr(vec![JsVal::from_v3(hang_t(1.0)), JsVal::from_v3(hang_t(-1.0))])),
	])
}
/// `standB(st)`.
pub fn stand_b(st: &Gait) -> Res<JsVal> {
	Ok(stand_b_js(&st.to_js()))
}

/// `hold(st, n)` on the JS state: n copies of its last body frame (p copied), else of standing.
pub fn hold_js(st: &JsVal, n: f64) -> Vec<JsVal> {
	let count = if n.is_nan() { 0 } else { max(0.0, n) as usize };
	let last = st.get("lastB");
	(0..count)
		.map(|_| {
			if jv::truthy(last) {
				let p = last.get("p").clone();
				jv::with(last, vec![("p", p)])
			} else {
				stand_b_js(st)
			}
		})
		.collect()
}
/// `hold(st, n)`.
pub fn hold(st: &Gait, n: f64) -> Res<JsVal> {
	Ok(jv::arr(hold_js(&st.to_js(), n)))
}

/// A step of a plan: { t0, dur, stepT, side, tau?, off?, reach?, lag?, past? }.
#[derive(Clone, Debug)]
struct PlanStep {
	t0: f64,
	dur: f64,
	step_t: f64,
	side: usize,
	tau: Option<f64>,
	off: Option<[f64; 2]>,
	reach: Option<f64>,
	lag: f64,
	past: bool,
}

/// A swing of a foot: what the stepper keeps of each step.
#[derive(Clone, Debug)]
struct Swing {
	t0: f64,
	t1: f64,
	tt: Option<f64>,
	to: GFoot,
	d: f64,
	from: GFoot,
	sf: f64,
	land: Option<Land>,
	sb: f64,
	home: Option<[f64; 2]>,
	fin: bool,
}

struct Stepped {
	frames: Vec<JsVal>,
	st: JsVal,
	lands: Vec<LandE>,
}

/// `stepper(st, T, plan, posAt, yawAt, mixAt, pivot = 0)`.
fn stepper(st: &JsVal, tt: f64, plan: &[PlanStep], pos_at: &dyn Fn(f64) -> [f64; 2], yaw_at: &dyn Fn(f64) -> f64, mix_at: &dyn Fn(f64) -> [f64; 2], pivot: f64) -> Res<Stepped> {
	let st_feet = feet_of(st);
	let mut swings: [Vec<Swing>; 2] = [Vec::new(), Vec::new()];
	let mut cur = st_feet;
	let turn = if pivot != 0.0 && !pivot.is_nan() { Some(FootTurn { t: tt, pivot }) } else { None };
	let speed = |t: f64| dist2(pos_at(t + 0.5), pos_at(t - 0.5)) * 24.0;
	let walk = gait_table("walk").unwrap();
	let (mut fw, mut sd) = (0.0, 0.0);
	let mut t = 0.0;
	while t < tt {
		let (a, b) = (pos_at(t), pos_at(t + 1.0));
		let [ys, yc] = dir2(yaw_at(t + 0.5));
		let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
		fw += dx * ys + dz * yc;
		sd += (dx * yc - dz * ys).abs();
		t += 1.0;
	}
	let back = fw < -sd;
	for (k, s) in plan.iter().enumerate() {
		let nxt = plan.get(k + 2);
		let tau = s.tau.unwrap_or(match nxt {
			Some(nx) => (s.t0 + s.dur + nx.t0) / 2.0,
			None => tt,
		});
		let yaw = yaw_at(tau);
		let [sn, cs] = dir2(yaw);
		let [mr, mp] = mix_at(tau);
		let c = pos_at(tau);
		let from = cur[s.side];
		let trail = gv(&blend(mr, mp, 0.0), "trail") + WALK_TRAIL * clamp01(1.0 - mr - mp) * clamp01(speed(tau) / 0.6);
		let o = s.off.unwrap_or([0.0, 0.0]);
		let h = home_t([c[0] - sn * trail, c[1] - cs * trail], yaw, if s.side == 1 { -1.0 } else { 1.0 });
		let mut to = GFoot { g: [h[0] + o[0] * cs + o[1] * sn, h[1] - o[0] * sn + o[1] * cs], yaw: from.yaw + wrap(yaw - from.yaw) };
		let d = dist2(from.g, to.g);
		let ahead = ((to.g[0] - from.g[0]) * sn + (to.g[1] - from.g[1]) * cs) / 0.5;
		let (mut t0, mut t1) = (s.t0, s.t0 + s.dur);
		if let Some(reach) = s.reach {
			let lim = min(tt - 1.0, plan.get(k + 2).map(|p| p.t0).unwrap_or(tt));
			let was = swings[s.side].last().map(|w| w.t1).unwrap_or(0.0);
			let sgn = if s.side == 1 { -1.0 } else { 1.0 };
			let spot = |t: f64| home_t(pos_at(t), yaw_at(t), sgn);
			let way = |t: f64| {
				let (a, b) = (pos_at(t - 0.5), pos_at(t + 0.5));
				let l = dist2(a, b);
				if turn.is_some() && l > 1e-9 {
					[(b[0] - a[0]) / l, (b[1] - a[1]) / l]
				} else {
					[sn, cs]
				}
			};
			let to_g = to.g;
			let ahead_at = |t: f64| {
				let h = spot(t);
				let [wx, wz] = way(t);
				(to_g[0] - h[0]) * wx + (to_g[1] - h[1]) * wz
			};
			let behind = |t: f64| {
				let h = spot(t);
				let (a, b) = (pos_at(t - 0.5), pos_at(t + 0.5));
				let l = dist2(a, b);
				let g = match &turn {
					Some(tn) => tn.turned(yaw_at, from, t, tn.pivot).0.g,
					None => from.g,
				};
				if l > 1e-9 {
					((h[0] - g[0]) * (b[0] - a[0]) + (h[1] - g[1]) * (b[1] - a[1])) / l
				} else {
					0.0
				}
			};
			let aft = |t: f64| reach + max(s.lag, plan.iter().rev().find(|p| p.t0 <= t).unwrap_or(s).lag);
			while t1 + 1.0 <= lim && ahead_at(t1) > reach {
				t1 += 1.0;
			}
			while t0 - 1.0 >= was && behind(ceil(t0) - 1.0) > aft(ceil(t0) - 1.0) {
				t0 -= 1.0;
			}
		}
		let tt_ = if t1 != s.t0 + s.dur || t0 != s.t0 { Some(s.step_t) } else { None };
		let (sw_from, sf, land) = match &turn {
			Some(tn) => {
				let r = tn.step(yaw_at, from, &mut to, t0, t1, nxt.is_none(), clamp01(ahead));
				(r.from, r.sf, Some(r.land))
			}
			None => (from, clamp01(ahead), None),
		};
		swings[s.side].push(Swing { t0, t1, tt: tt_, to, d, from: sw_from, sf, land, sb: if back { clamp01(-ahead) } else { 0.0 }, home: s.off.map(|_| h), fin: false });
		if !s.past {
			cur[s.side] = to;
		}
	}
	if let Some(last) = plan.last() {
		if let Some(w) = swings[last.side].last_mut() {
			w.fin = true;
		}
	}
	let mut frames: Vec<JsVal> = Vec::new();
	let mut was = [0.0f64; 2];
	struct Strike {
		t: f64,
		side: usize,
		step_t: f64,
	}
	let strikes: Vec<Strike> = plan.iter().map(|s| Strike { t: s.t0 + s.dur, side: s.side, step_t: s.step_t }).collect();
	let walk_sw = gv(&walk, "sw");
	let phase_at = |t: f64| {
		let i = strikes.iter().rposition(|x| x.t <= t).map(|i| i as i64).unwrap_or(-1);
		let s = strikes.get(max(0.0, i as f64) as usize);
		let ph = match s {
			Some(s) => rem((if s.side == 1 { 0.5 } else { 0.0 }) + 0.5 * (t - s.t) / s.step_t + 2.0, 1.0),
			None => 0.0,
		};
		if back {
			rem(2.0 - walk_sw / 2.0 - ph, 1.0)
		} else {
			ph
		}
	};
	let mut grown = !jv::truthy(st.get("full"));
	let mut t = 0.0;
	while t < tt {
		let [r, pw] = mix_at(t);
		let v = speed(t);
		let pp = blend(r, pw, v);
		let p = |k: &str| gv(&pp, k);
		let yaw = yaw_at(t);
		let c = pos_at(t);
		let [sn, cs] = dir2(yaw);
		let pw_t = pw != 0.0 && !pw.is_nan();
		let mut feet: Vec<(V3, JsVal)> = Vec::new();
		for side in 0..2 {
			let list = &swings[side];
			if let Some(sw) = list.iter().find(|s| t >= s.t0 && t < s.t1) {
				let u = (t - sw.t0) / (sw.t1 - sw.t0);
				let e = mix(0.4 * u + 0.6 * smooth(u), pow(u, 1.4), r);
				let lift = (0.025 + p("lift") * clamp01(sw.d / 0.5)) * pow(sin(PI * pow(u, p("liftSkew"))), 1.6) * smooth(u / 0.3);
				was[side] = 0.0;
				let first = sw.t0 < 2.0;
				let roll = (match &sw.land {
					Some(l) => mix((if first { 0.0 } else { p("heelOff") }) * sw.sf, (if pw_t { 0.0 } else { p("strike") }) * l.sf, smooth(u)),
					None => mix(if first { 0.0 } else { p("heelOff") }, if pw_t { 0.0 } else { p("strike") }, smooth(u)) * sw.sf,
				}) + mix(if first || pw_t { 0.0 } else { p("strike") }, if sw.fin { 0.0 } else { p("heelOff") }, smooth(u)) * sw.sb;
				let dest = sw.land.map(|l| l.to).unwrap_or(sw.to);
				let (a, q) = foot_pose_t(mix2(sw.from.g, dest.g, e), lift, mix(sw.from.yaw, dest.yaw, smooth(u)), max(p("toe"), roll));
				feet.push((a, jv::obj(vec![("a", JsVal::from_v3(a)), ("q", JsVal::from_q4(q)), ("planted", jv::b(false))])));
				continue;
			}
			let last = list.iter().rev().find(|s| s.t1 <= t);
			let next = list.iter().find(|s| s.t0 > t);
			let stood = last.map(|l| l.to).unwrap_or(st_feet[side]);
			let at = match &turn {
				Some(tn) => tn.stand(yaw_at, stood, last.map(|l| (l.t1, l.land.map_or(false, |x| x.closes))), t),
				None => stood,
			};
			let stance = next.map_or(f64::INFINITY, |n| n.t0) - last.map_or(f64::NEG_INFINITY, |l| l.t1);
			let on = min(2.0, 0.4 * stance);
			let heel_t = p("heelT");
			let off = max(min(4.0, 0.4 * stance), match next {
				Some(n) => min(heel_t * n.tt.unwrap_or((n.t1 - n.t0) / p("sw")), 0.6 * stance),
				None => 0.0,
			});
			let mut pitch = 0.0;
			let ht = heel_t != 0.0 && !heel_t.is_nan();
			if let Some(l) = last {
				if t - l.t1 < on {
					pitch = p("strike") * (match &l.land {
						Some(x) => x.sf,
						None => l.sf,
					}) * (1.0 - (t - l.t1) / on);
				}
			}
			if let Some(n) = next {
				if n.t0 - t < off {
					let h = 1.0 - (n.t0 - t) / off;
					pitch = p("heelOff") * n.sf * (if ht { h * h } else { smooth(h) });
				}
			}
			if let Some(l) = last {
				if l.sb != 0.0 && !l.sb.is_nan() && !l.fin {
					let off_l = max(min(4.0, 0.4 * stance), min(heel_t * l.tt.unwrap_or((l.t1 - l.t0) / p("sw")), 0.6 * stance));
					let h = 1.0 - (t - l.t1) / off_l;
					if h > 0.0 {
						pitch = p("heelOff") * l.sb * (if ht { h * h } else { smooth(h) });
					}
				}
			}
			if let Some(n) = next {
				if n.sb != 0.0 && !n.sb.is_nan() && n.t0 - t < on {
					pitch = p("strike") * n.sb * (1.0 - (n.t0 - t) / on);
				}
			}
			if pw > 0.0 && pitch >= 0.0 {
				pitch = max(pitch, p("toe"));
			}
			if pitch * was[side] < 0.0 {
				pitch = 0.0;
			}
			was[side] = pitch;
			let (a, q) = foot_pose_t(at.g, 0.0, at.yaw, pitch);
			feet.push((a, jv::obj(vec![("a", JsVal::from_v3(a)), ("q", JsVal::from_q4(q)), ("planted", jv::b(true))])));
		}
		let act = clamp01(v / 0.6);
		let acc = (speed(t + 1.0) - speed(t - 1.0)) * 12.0;
		let step = plan.iter().rev().find(|s| s.t0 <= t);
		let ph = step.map_or(0.0, |s| (t - s.t0) / s.step_t);
		let w = clamp(((feet[0].0[0] - feet[1].0[0]) * sn + (feet[0].0[2] - feet[1].0[2]) * cs) / 0.35, -1.0, 1.0) * act;
		let gw = act * clamp01(1.0 - r - pw);
		let gr = act * clamp01(r);
		let gl = gw + gr;
		let ga = gw * clamp(v / WALK_SPEED, 0.4, 1.4);
		let cy = if strikes.is_empty() { 0.0 } else { phase_at(t) };
		let gr_t = gr != 0.0 && !gr.is_nan();
		let gw_t = gw != 0.0 && !gw.is_nan();
		if gl >= 1.0 {
			grown = true;
		}
		let cc = |n: &str| -> f64 {
			if gr_t {
				(if grown { 1.0 } else { 1.0 / gl }) * ((match walk_curve(n) {
					Some(wc) => gw * curve_of(&wc, cy),
					None => 0.0,
				}) + gr * run_curve_at(n, v, Some(cy)).unwrap_or(f64::NAN))
			} else {
				(if grown { gw } else if gw_t { 1.0 } else { 0.0 }) * walk_curve(n).map_or(f64::NAN, |wc| curve_of(&wc, cy))
			}
		};
		let lean = act * p("lean") + clamp(0.05 * acc, -0.12, 0.12) * (1.0 - pw) + (if gr_t { rad(cc("lean")) } else { gr });
		let side_ = cc("side");
		let surge = cc("surge");
		let hf = hip_fwd();
		let pos = [c[0] + sn * (hf + surge) + cs * side_, STAND_Y - p("drop") + act * (p("base") + p("bobA") * cos(2.0 * PI * (ph - p("bobPh")))) + cc("height"), c[1] + cs * (hf + surge) - sn * side_];
		let q = q_mul(q_y(yaw - rad(cc("pelvisYaw"))), q_x(0.35 * lean + p("pitch")));
		let hands: Vec<JsVal> = [1.0, -1.0]
			.iter()
			.map(|&s| {
				let hp = if s > 0.0 { cy } else { rem(cy + 0.5, 1.0) };
				let hh = |n: &str, i: usize| {
					(if ga != 0.0 && !ga.is_nan() { ga * curve_of(&walk_curve(n).unwrap(), hp) } else { 0.0 })
						+ (if gr_t { gr * (run_curve_at(n, v, Some(hp)).unwrap_or(f64::NAN) + run_curve_at(n, v, None).unwrap_or(f64::NAN) - WALK_WRIST[i]) } else { gr })
				};
				JsVal::from_v3([s * (0.22 + hh("wristX", 0)), -0.13 + 0.03 * w.abs() * (1.0 - act * (1.0 - pw)) * (1.0 - r) + hh("wristY", 1), 0.02 + hh("wristZ", 2)])
			})
			.collect();
		let mut kv = vec![
			("p", JsVal::from_v3(pos)),
			("q", JsVal::from_q4(q)),
			("yaw", jv::n(yaw)),
			("lean", jv::n(0.65 * lean + p("bow"))),
			("twist", jv::n(-rad(cc("chestYaw") - cc("pelvisYaw")))),
			("feet", jv::arr(feet.into_iter().map(|(_, f)| f).collect())),
			("roll", jv::n(rad(cc("pelvisList")))),
			("rollChest", jv::n(rad(cc("chestList")))),
			("hands", jv::arr(hands)),
		];
		if gl > 0.0 {
			kv.push(("swingZ", jv::nums(&swing_z(ga, gr, v))));
		}
		frames.push(jv::obj(kv));
		t += 1.0;
	}
	// lands: every plant as it lands, in order
	let mut lands: Vec<(f64, LandE, bool)> = Vec::new(); // the bool: its other foot was in the air (null)
	for side in 0..2 {
		for s in &swings[side] {
			let fi = clamp(ceil(s.t1), 0.0, tt - 1.0);
			let b = frames.get(fi as usize).ok_or_else(|| Thrown::Other("stepper: no frame".into()))?;
			let bf = b.get("feet");
			let a = jv::v3(jv::at(bf, side).get("a"));
			let o = jv::at(bf, 1 - side);
			let (dx, dz) = (a[0] - s.to.g[0], a[2] - s.to.g[1]);
			let planted = jv::truthy(o.get("planted"));
			let oa = jv::v3(o.get("a"));
			let bp = jv::v3(b.get("p"));
			lands.push((s.t1, LandE { side, g: [a[0], a[2]], other: [oa[0], oa[2]], hip: [bp[0], bp[2]], home: s.home.map(|h| [h[0] + dx, h[1] + dz]) }, !planted));
		}
	}
	lands.sort_by(|x, y| (x.0 - y.0).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	let mut last_at = [st_feet[0].g, st_feet[1].g];
	let lands: Vec<LandE> = lands
		.into_iter()
		.map(|(_, mut e, aired)| {
			if aired {
				e.other = last_at[1 - e.side];
			}
			last_at[e.side] = e.g;
			e
		})
		.collect();
	Ok(Stepped { frames, st: state_js(pos_at(tt), yaw_at(tt), &cur), lands })
}

/// swingZ(ga, gr, v): the least and the most of the fore-aft swing of a hand over 8 phases.
fn swing_z(ga: f64, gr: f64, v: f64) -> [f64; 2] {
	let wz = walk_curve("wristZ").unwrap();
	let z: Vec<f64> = (0..8)
		.map(|j| {
			let x = j as f64 / 8.0;
			(if ga != 0.0 && !ga.is_nan() { ga * curve_of(&wz, x) } else { 0.0 }) + (if gr != 0.0 && !gr.is_nan() { gr * run_curve_at("wristZ", v, Some(x)).unwrap_or(f64::NAN) } else { gr })
		})
		.collect();
	[min_of(&z), max_of(&z)]
}

fn first_side(p: [f64; 2], yaw: f64, feet: &[GFoot; 2], d: [f64; 2], dyaw: f64) -> usize {
	let off = [dist2(feet[0].g, home_t(p, yaw, 1.0)), dist2(feet[1].g, home_t(p, yaw, -1.0))];
	if (off[0] - off[1]).abs() > 0.02 {
		return if off[0] > off[1] { 0 } else { 1 };
	}
	if dyaw.abs() > 0.05 {
		return if dyaw > 0.0 { 0 } else { 1 };
	}
	let lat = d[0] * cos(yaw) - d[1] * sin(yaw);
	if lat < -0.05 {
		1
	} else {
		0
	}
}

/// shuffle's options: { to = st.p, yaw = st.yaw, steps, burst, first, end, stepFrames, ease }.
#[derive(Clone, Debug, Default)]
pub struct ShuffleOpts {
	pub to: Option<[f64; 2]>,
	pub yaw: Option<f64>,
	/// steps as the JS has it (undefined, null or a number)
	pub steps: JsVal,
	pub burst: JsVal,
	pub first: JsVal,
	pub end: JsVal,
	pub step_frames: Option<f64>,
	pub ease: JsVal,
}

impl ShuffleOpts {
	pub fn from_js(o: &JsVal) -> ShuffleOpts {
		ShuffleOpts {
			to: match o.get("to") {
				JsVal::Undef => None,
				v => Some(jv::v2(v)),
			},
			yaw: match o.get("yaw") {
				JsVal::Undef => None,
				v => Some(jv::num(v)),
			},
			steps: o.get("steps").clone(),
			burst: o.get("burst").clone(),
			first: o.get("first").clone(),
			end: o.get("end").clone(),
			step_frames: jv::opt_num(o.get("stepFrames")),
			ease: o.get("ease").clone(),
		}
	}
}

/// shuffle's result: { frames, st, told?, split?, plants } (told and split absent where the JS leaves them out).
struct Shuffled {
	frames: Vec<JsVal>,
	st: JsVal,
	told: Option<JsVal>,
	split: Option<JsVal>,
	plants: f64,
}

impl Shuffled {
	fn to_js(&self) -> JsVal {
		let mut kv = vec![("frames", jv::arr(self.frames.clone())), ("st", self.st.clone())];
		if let Some(t) = &self.told {
			kv.push(("told", t.clone()));
		}
		if let Some(s) = &self.split {
			kv.push(("split", s.clone()));
		}
		kv.push(("plants", jv::n(self.plants)));
		jv::obj(kv)
	}
}

fn end_off(end: &JsVal, side: usize) -> [f64; 2] {
	let v = end.get(if side == 1 { "R" } else { "L" });
	if v.is_nullish() {
		[0.0, 0.0]
	} else {
		jv::v2(v)
	}
}

fn shuffle_js(st: &JsVal, n_frames: f64, o: &ShuffleOpts) -> Res<Shuffled> {
	let sp = jv::v2(st.get("p"));
	let syaw = jv::num(st.get("yaw"));
	let feet = feet_of(st);
	let to = o.to.unwrap_or(sp);
	let yaw = o.yaw.unwrap_or(syaw);
	let dyaw = wrap(yaw - syaw);
	let d = [to[0] - sp[0], to[1] - sp[1]];
	let l = hypot2(d[0], d[1]);
	let still = l < 0.03 && dyaw.abs() < 0.05;
	let away = [1.0, -1.0].iter().enumerate().filter(|(i, s)| dist2(feet[*i].g, home_t(sp, syaw, **s)) > 0.02).count() as f64;
	let [ys, yc] = dir2(yaw);
	let side = if jv::truthy(&o.first) { if o.first.str() == Some("R") { 1 } else { 0 } } else { first_side(sp, syaw, &feet, d, dyaw) };
	let way = [d[0] * yc - d[1] * ys, d[0] * ys + d[1] * yc];
	let steps_n = jv::num(&o.steps);
	let how = jv::obj(vec![("ease", o.ease.clone()), ("burst", o.burst.clone())]);
	let fit = if steps_n >= 2.0 && n_frames >= 4.0 { Some(fit_count(l, steps_n, way, o.step_frames, n_frames - SETTLE, "walk", &how, jv::truthy(&o.end), None)?) } else { None };
	let n = match &fit {
		Some(f) => f.n,
		None => match &o.steps {
			JsVal::Undef | JsVal::Null => {
				if still {
					away
				} else {
					max_of(&[2.0, ceil(l / 0.4) + 1.0, ceil(dyaw.abs() / rad(45.0)) + 1.0])
				}
			}
			v => jv::num(v),
		},
	};
	if n == 0.0 || n.is_nan() || n_frames < 4.0 {
		return Ok(Shuffled { frames: hold_js(st, n_frames), st: st.clone(), told: None, split: None, plants: 0.0 });
	}
	let walk = gait_table("walk").unwrap();
	let sw = gv(&walk, "sw");
	let step_t = match &fit {
		Some(f) => f.step_t,
		None => min(o.step_frames.unwrap_or(if l > 0.03 { 13.0 } else { 11.0 }), (n_frames - SETTLE) / (n - 1.0 + sw)),
	};
	let tm = (n - 1.0 + sw) * step_t;
	let use_ = min(n_frames, ceil(tm + SETTLE));
	let ease = pace_t(tm, step_t, o.ease.str(), jv::truthy(&o.burst), &walk);
	let count = if n > 0.0 { n as usize } else { 0 };
	let mut plan: Vec<PlanStep> = (0..count).map(|k| PlanStep { t0: k as f64 * step_t, dur: sw * step_t, step_t, side: (side + k) % 2, tau: None, off: None, reach: None, lag: f64::NAN, past: false }).collect();
	if jv::truthy(&o.end) {
		let m = plan.len();
		for s in plan[m.saturating_sub(2)..].iter_mut() {
			s.off = Some(end_off(&o.end, s.side));
		}
	}
	let r = stepper(st, use_, &plan, &|t| mix2(sp, to, ease.at(t)), &|t| syaw + dyaw * smooth(t / tm), &|_| [0.0, 0.0], 0.0)?;
	let split = if jv::truthy(&o.end) { ends_told(&r.lands, way, "walk", &walk) } else { JsVal::Null };
	let mut frames = r.frames;
	frames.extend(hold_js(&r.st, n_frames - use_));
	let told = match &fit {
		Some(f) if f.told || jv::truthy(&split) => jv::with(&f.info, vec![("split", split.clone())]),
		_ => JsVal::Null,
	};
	Ok(Shuffled { frames, st: r.st, told: Some(told), split: Some(split), plants: n })
}

/// `shuffle(st, N, { to = st.p, yaw = st.yaw, steps, burst, first, end, stepFrames, ease: curve } = {})`.
pub fn shuffle(st: &Gait, n: f64, opts2: &JsVal) -> Res<JsVal> {
	Ok(shuffle_js(&st.to_js(), n, &ShuffleOpts::from_js(opts2))?.to_js())
}

fn turn_frames(d: f64, n: f64) -> f64 {
	let half = ((if n.is_finite() { trunc(n) } else { 0.0 }) as i64 as i32 >> 1) as f64;
	min(half, round(6.0 + 10.0 * d.abs() / (PI / 2.0)))
}

/// A leg of a travel: { kind, to, heading, N, steps, stepFrames, first, end, onward, ease, burst } and what travel
/// works out for it.
#[derive(Clone, Debug)]
struct Seg {
	js: JsVal,
	kind: String,
	to: [f64; 2],
	heading: Option<f64>,
	n: f64,
	g: Obj<f64>,
	use_: f64,
	k: f64,
	step_t: Option<f64>,
	fit: Option<Fit>,
	f0: f64,
}

fn travel(st0: &JsVal, segs_js: &[JsVal]) -> Res<JsVal> {
	let mut segs: Vec<Seg> = segs_js
		.iter()
		.map(|s| Seg {
			js: s.clone(),
			kind: s.get("kind").str().unwrap_or("").to_string(),
			to: jv::v2(s.get("to")),
			heading: jv::opt_num(s.get("heading")),
			n: jv::num(s.get("N")),
			g: Obj::new(),
			use_: f64::NAN,
			k: f64::NAN,
			step_t: None,
			fit: None,
			f0: f64::NAN,
		})
		.collect();
	let mut st = st0.clone();
	let mut out: Vec<JsVal> = Vec::new();
	let n = segs.len();
	let mut all = vec![jv::v2(st.get("p"))];
	all.extend(segs.iter().map(|s| s.to));
	let leg_yaw = |i: i64, st_yaw: f64| -> f64 {
		for k in 0..n as i64 {
			for jj in [i + k, i - k] {
				if jj >= 0 && jj < n as i64 && dist2(all[jj as usize], all[jj as usize + 1]) > 0.02 {
					return yaw_to(all[jj as usize], all[jj as usize + 1]);
				}
			}
		}
		st_yaw
	};
	let mut syaw = jv::num(st.get("yaw"));
	let mut d0 = wrap(leg_yaw(0, syaw) - syaw);
	let mut turn_a: Option<JsVal> = None;
	let (mut ka, mut kb, mut eb) = (10.0, 10.0, 0.0);
	let mut na = if d0.abs() > rad(100.0) { turn_frames(d0, segs[0].n) } else { 0.0 };
	let mut away: Option<f64> = None;
	if na >= 4.0 && !turn_on_spot_t(segs[0].kind == "push", segs[0].n, dist2(all[0], all[1]), na) {
		ka = na;
		na = 0.0;
		away = Some(d0);
		d0 = 0.0;
	}
	if na >= 4.0 {
		let r = shuffle_js(&st, na, &ShuffleOpts { yaw: Some(syaw + d0), ..Default::default() })?;
		out.extend(r.frames);
		st = r.st;
		syaw = jv::num(st.get("yaw"));
		segs[0].n -= na;
		turn_a = Some(jv::obj(vec![("when", jv::s("first")), ("plants", jv::n(r.plants)), ("frames", jv::n(na))]));
	}
	if na != 0.0 && !na.is_nan() {
		d0 = 0.0;
	}
	let sp = jv::v2(st.get("p"));
	let mut pts = vec![sp];
	pts.extend(segs.iter().map(|s| s.to));
	let yl = leg_yaw(n as i64 - 1, syaw);
	let mut post: Option<f64> = None;
	let mut nb = 0.0;
	let mut end_dir = dir2(yl);
	if let Some(h) = segs[n - 1].heading {
		if wrap(h - yl).abs() > rad(100.0) {
			nb = turn_frames(wrap(h - yl), segs[n - 1].n);
			let last = &segs[n - 1];
			if nb >= 4.0 && turn_on_spot_t(last.kind == "push", last.n, dist2(all[n - 1], all[n]), nb) {
				post = Some(h);
				segs[n - 1].n -= nb;
			} else {
				if nb >= 4.0 {
					kb = nb;
					eb = SETTLE;
				}
				nb = 0.0;
			}
		} else {
			end_dir = dir2(h);
		}
	}
	let dirs: Vec<[f64; 2]> = (0..pts.len())
		.map(|i| {
			if i == 0 {
				return dir2(if d0.abs() < rad(8.0) { leg_yaw(0, syaw) } else { syaw });
			}
			if i == n {
				return end_dir;
			}
			dir2(segs[i - 1].heading.unwrap_or_else(|| if dist2(pts[i - 1], pts[i + 1]) > 0.02 { yaw_to(pts[i - 1], pts[i + 1]) } else { leg_yaw(i as i64, syaw) }))
		})
		.collect();
	let path = build_path_t(&pts, &dirs);
	let lens: Vec<f64> = (0..n).map(|i| path.seg_end[i] - if i > 0 { path.seg_end[i - 1] } else { 0.0 }).collect();
	let last_js = segs[n - 1].js.clone();
	let on = jv::truthy(last_js.get("onward")) && post.is_none() && last_js.get("steps").is_nullish() && lens[n - 1] > 0.02;
	let first = segs[0].js.get("first").clone();
	let mut side: usize = if jv::truthy(&first) { if first.str() == Some("R") { 1 } else { 0 } } else { first_side(sp, syaw, &feet_of(&st), [pts[1][0] - pts[0][0], pts[1][1] - pts[0][1]], away.unwrap_or(d0)) };
	for i in 0..n {
		let end = i == n - 1 && !on;
		let s_n = segs[i].n;
		let steady = |a: f64, b: f64| lens[i] / max(1.0, s_n - (if i == 0 { min(a, s_n / 3.0) / 2.0 } else { 0.0 }) - (if end { min(b, s_n / 3.0) / 2.0 } else { 0.0 })) * 24.0;
		let v_steady = steady(12.0, 12.0);
		let kind = segs[i].kind.clone();
		let g = gait_at(&kind, v_steady)?;
		let endk = if end { 1.0 } else { 0.0 };
		let step_or = gopt(&g, "step").unwrap_or(gv(&g, "maxStride"));
		let mut k = max(if end { 2.0 } else { 1.0 }, if kind == "push" { round(s_n / gv(&g, "stepFrames")) } else { round(lens[i] / (if kind == "walk" { walk_step(v_steady, gv(&g, "maxStride"))? } else { gv(&g, "step") })) + endk });
		segs[i].use_ = s_n;
		let sj = segs[i].js.clone();
		if !sj.get("steps").is_nullish() {
			let fit = fit_count(lens[i], jv::num(sj.get("steps")), [0.0, 1.0], jv::opt_num(sj.get("stepFrames")), s_n - SETTLE, &kind, &sj, post.is_none() && jv::truthy(sj.get("end")), Some(g.clone()))?;
			k = fit.n;
			segs[i].step_t = Some(fit.step_t);
			segs[i].use_ = min(s_n, ceil((k - 1.0 + gv(&g, "sw")) * fit.step_t + SETTLE));
			segs[i].fit = Some(fit);
		} else if lens[i] / k > step_or {
			k = ceil(lens[i] / step_or) + endk;
		} else if end && lens[i] / k < 0.3 {
			k = max(2.0, ceil(lens[i] / 0.45) + 1.0);
			segs[i].use_ = min(s_n, round(k * 13.0));
		}
		if on && i == n - 1 {
			let most = step_or;
			let own = if kind == "push" { lens[i] / max(1.0, s_n / gv(&g, "stepFrames")) } else if kind == "walk" { walk_step(v_steady, gv(&g, "maxStride"))? } else { most };
			k = max_of(&[1.0, round(lens[i] / own - gv(&g, "sw") / 2.0), ceil(lens[i] / most - gv(&g, "sw") / 2.0 - 1e-9)]);
		}
		segs[i].g = g;
		segs[i].k = k;
	}
	let vb = |i: usize, segs: &[Seg]| -> Option<f64> {
		if i >= n && on {
			None
		} else if i == 0 || i >= n {
			Some(0.0)
		} else {
			Some(min(lens[i - 1] / segs[i - 1].use_, lens[i] / segs[i].use_))
		}
	};
	let mut ss = vec![0.0];
	let mut plan: Vec<PlanStep> = Vec::new();
	for i in 0..n {
		let g = segs[i].g.clone();
		let f0 = (ss.len() - 1) as f64;
		let base = *ss.last().unwrap();
		let s = &segs[i];
		let gsw = gv(&g, "sw");
		let step_t = s.step_t.unwrap_or(if i == n - 1 {
			if on {
				max(1.0, s.use_ - 1.0) / (s.k + gsw / 2.0)
			} else {
				max(1.0, s.use_ - SETTLE) / (s.k - 1.0 + gsw)
			}
		} else {
			s.use_ / s.k
		});
		let gpulse = gv(&g, "pulse");
		let w: Vec<f64> = if s.fit.is_some() {
			let (ease, burst) = super::pace::how_of(&s.js);
			let u = pace_t((s.k - 1.0 + gsw) * step_t, step_t, ease.as_deref(), burst, &g);
			let cnt = if s.use_ >= 0.0 { s.use_ as usize + 1 } else { 0 };
			(0..cnt).map(|t| lens[i] * u.at(t as f64)).collect()
		} else {
			warp_t(s.use_, lens[i], vb(i, &segs).unwrap_or(f64::NAN), vb(i + 1, &segs), &mut |t| 1.0 + gpulse * cos(2.0 * PI * (t / step_t - 0.5 * gsw)), 12.0)
		};
		let s = &segs[i];
		let reach = gopt(&g, "step").unwrap_or(gv(&g, "maxStride")) * (1.0 - gsw / 2.0) + 0.05;
		let lag = gv(&g, "trail") + if s.kind == "walk" { WALK_TRAIL } else { 0.0 };
		let mut jj = 0.0;
		while jj < s.k {
			plan.push(PlanStep { t0: f0 + jj * step_t, dur: gsw * step_t, step_t, side, tau: None, off: None, reach: Some(reach), lag, past: false });
			jj += 1.0;
			side ^= 1;
		}
		if on && i == n - 1 {
			if let Some(p) = plan.last_mut() {
				p.tau = Some(f0 + s.use_ - 1.0);
			}
		}
		let mut t = 1usize;
		while (t as f64) <= s.use_ {
			ss.push(base + w.get(t).copied().unwrap_or(f64::NAN));
			t += 1;
		}
		segs[i].f0 = f0;
	}
	if on {
		for _ in 0..2 {
			let mut p = plan.last().unwrap().clone();
			p.tau = None;
			p.t0 += p.step_t;
			p.side ^= 1;
			p.past = true;
			plan.push(p);
		}
	}
	let last_end = last_js.get("end").clone();
	if jv::truthy(&last_end) && post.is_none() {
		let m = plan.len();
		for s in plan[m.saturating_sub(2)..].iter_mut() {
			s.off = Some(end_off(&last_end, s.side));
		}
	}
	let tm = (ss.len() - 1) as f64;
	let tab = |a: &[f64], t: f64| {
		let t = clamp(t, 0.0, tm);
		let i = min(tm - 1.0, floor(t));
		let k = i as usize;
		mix(a[k], a[k + 1], t - i)
	};
	let mut prev = syaw - wrap(syaw - path.yaw(0.0));
	let yaw_raw: Vec<f64> = ss
		.iter()
		.map(|s| {
			prev += wrap(path.yaw(*s) - prev);
			prev
		})
		.collect();
	let d_start = syaw - yaw_raw[0];
	let d_end = match (post, segs[n - 1].heading) {
		(None, Some(h)) => wrap(h - yaw_raw[tm as usize]),
		_ => 0.0,
	};
	let yaw_tab: Vec<f64> = yaw_raw.iter().enumerate().map(|(t, y)| y + d_start * (1.0 - smooth(t as f64 / ka)) + d_end * smooth((t as f64 - (tm - (if on { 0.0 } else { eb }) - kb)) / kb)).collect();
	let kind_at = |t: f64| -> &str { segs.iter().rev().find(|s| s.f0 <= max(0.0, t)).map(|s| s.kind.as_str()).unwrap_or("") };
	let share = |kind: &str, t: f64, half: i64| {
		let mut a = 0.0;
		for d in -half..=half {
			if kind_at(t + d as f64) == kind {
				a += 1.0;
			}
		}
		a / (2 * half + 1) as f64
	};
	let pivot = if away.is_some() || (eb != 0.0) { rad(45.0) } else { 0.0 };
	let r = stepper(&st, tm, &plan, &|t| path.at(tab(&ss, t)), &|t| tab(&yaw_tab, t), &|t| [share("run", t, 5), share("push", t - 9.0, 9)], pivot)?;
	let mut marked = jv::arr(r.frames);
	let marked = super::leg_reach::reach_marked(&mut marked)?;
	out.extend(jv::list(&marked).iter().cloned());
	let last = &segs[n - 1];
	let rest = last.n - last.use_;
	let mut turns: Vec<JsVal> = Vec::new();
	if let Some(t) = &turn_a {
		turns.push(t.clone());
	}
	let mut split = if post.is_none() && jv::truthy(&last_end) { ends_told(&r.lands, [0.0, 1.0], &last.kind, &last.g) } else { JsVal::Null };
	let st_out;
	if let Some(pyaw) = post {
		let r2 = shuffle_js(&r.st, nb + rest, &ShuffleOpts { yaw: Some(pyaw), end: last_end.clone(), ..Default::default() })?;
		out.extend(r2.frames);
		turns.push(jv::obj(vec![("when", jv::s("at the end")), ("plants", jv::n(r2.plants)), ("frames", jv::n(nb))]));
		split = match &r2.split {
			None => JsVal::Undef,
			Some(s) if !jv::truthy(s) => s.clone(),
			Some(s) => jv::with(s, vec![("turn", jv::b(true))]),
		};
		st_out = r2.st;
	} else {
		out.extend(hold_js(&r.st, rest));
		st_out = r.st;
	}
	let told = match &last.fit {
		Some(f) if f.told || jv::truthy(&split) || !turns.is_empty() => {
			let room = jv::num(f.info.get("room"));
			jv::with(&f.info, vec![("split", split.clone()), ("stepsRoom", jv::n(room)), ("room", jv::n(room + nb + turn_a.as_ref().map_or(0.0, |t| jv::num(t.get("frames"))))), ("turns", jv::arr(turns.clone()))])
		}
		_ => JsVal::Null,
	};
	Ok(jv::obj(vec![("frames", jv::arr(out)), ("st", st_out), ("told", told)]))
}

/// `locomote(st, segs)` on JS values.
pub fn locomote_js(st: &JsVal, segs: &JsVal) -> Res<JsVal> {
	let list = jv::list(segs);
	let s = list.first().cloned().unwrap_or(JsVal::Undef);
	let near = dist2(jv::v2(st.get("p")), jv::v2(s.get("to"))) < 0.5;
	let sn = jv::num(s.get("N"));
	let facing = s.get("facing");
	if list.len() == 1 && (sn < 4.0 || s.get("kind").str() != Some("push") && (!facing.is_nullish() || jv::num(s.get("steps")) < 2.0 || near)) {
		let yaw = jv::or(facing, jv::or(s.get("heading"), st.get("yaw").clone()));
		let o = ShuffleOpts {
			to: match s.get("to") {
				JsVal::Undef => None,
				v => Some(jv::v2(v)),
			},
			yaw: match yaw {
				JsVal::Undef => None,
				v => Some(jv::num(&v)),
			},
			steps: s.get("steps").clone(),
			burst: s.get("burst").clone(),
			first: s.get("first").clone(),
			end: s.get("end").clone(),
			step_frames: jv::opt_num(s.get("stepFrames")),
			ease: s.get("ease").clone(),
		};
		let r = shuffle_js(st, sn, &o)?;
		let mut out = r.to_js();
		if let Some(t) = &r.told {
			if jv::truthy(t) {
				let told = jv::with(t, vec![("as", jv::obj(vec![("facing", jv::b(!facing.is_nullish())), ("under", if near { jv::n(0.5) } else { JsVal::Null })]))]);
				jv::set(&mut out, "told", told);
			}
		}
		return Ok(out);
	}
	travel(st, list)
}

/// `locomote(st, segs)`.
pub fn locomote(st: &Gait, segs: &JsVal) -> Res<JsVal> {
	locomote_js(&st.to_js(), segs)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("footPose", |call: &mut Call| {
			let g: Vec<f64> = call.arg(0);
			let lift: f64 = call.arg(1);
			let yaw: f64 = call.arg(2);
			let pitch: f64 = call.arg(3);
			call.done(foot_pose(&g, lift, yaw, pitch))
		}),
		("hang", |call: &mut Call| {
			let s: f64 = call.arg(0);
			call.done(hang(s))
		}),
		("hold", |call: &mut Call| {
			let st: JsVal = call.arg(0);
			let n: f64 = call.arg(1);
			call.done(Ok(jv::arr(hold_js(&st, n))))
		}),
		("home", |call: &mut Call| {
			let c: Vec<f64> = call.arg(0);
			let yaw: f64 = call.arg(1);
			let s: f64 = call.arg(2);
			call.done(home(&c, yaw, s))
		}),
		("locomote", |call: &mut Call| {
			let st: JsVal = call.arg(0);
			let segs: JsVal = call.arg(1);
			call.done(locomote_js(&st, &segs))
		}),
		("shuffle", |call: &mut Call| {
			let st: JsVal = call.arg(0);
			let n: f64 = call.arg(1);
			let opts2: JsVal = call.arg(2);
			call.done(shuffle_js(&st, n, &ShuffleOpts::from_js(&opts2)).map(|r| r.to_js()))
		}),
		("standB", |call: &mut Call| {
			let st: JsVal = call.arg(0);
			call.done(Ok(stand_b_js(&st)))
		}),
	]
}
