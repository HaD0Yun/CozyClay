//! engine-simple/pace.js (83 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion pace` against the module's traces
//! (each adapter below runs its function on a trace sample).
#![allow(clippy::all)]
use crate::js::{FromJs, JsVal};
use crate::math::*;
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::gait::jv;

/// `warp(N, d, vin, vout, pulse = () => 1, ta = 12)`.
pub fn warp_t(n: f64, d: f64, vin: f64, vout: Option<f64>, pulse: &mut dyn FnMut(f64) -> f64, ta: f64) -> Vec<f64> {
	let ta_ = min(ta, n / 3.0);
	let keep = vout.is_none();
	let vo = vout.unwrap_or(f64::NAN);
	let vc = max(0.0, if keep { (d - vin * ta_ / 2.0) / (n - ta_ / 2.0) } else { (d - (vin + vo) * ta_ / 2.0) / (n - ta_) });
	let mut v = |t: f64| {
		(if t < ta_ {
			mix(vin, vc, smooth(t / ta_))
		} else if t > n - ta_ && !keep {
			mix(vc, vo, smooth((t - (n - ta_)) / ta_))
		} else {
			vc
		}) * pulse(t)
	};
	let mut s = vec![0.0];
	let mut t = 0.0;
	while t < n {
		let a = v(t);
		let b = v(t + 1.0);
		let last = s[s.len() - 1];
		s.push(last + (a + b) / 2.0);
		t += 1.0;
	}
	let sn = s.get(n as usize).copied().unwrap_or(f64::NAN);
	s.iter().map(|x| if sn > 1e-9 { x * d / sn } else { 0.0 }).collect()
}

/// `warp` as the JS is called (pulse: a function given, recorded).
pub fn warp(n: f64, d: f64, vin: f64, vout: Option<f64>, pulse: &mut Callback, ta: &JsVal) -> Res<Vec<f64>> {
	let ta = if matches!(ta, JsVal::Undef) { 12.0 } else { jv::num(ta) };
	Ok(warp_t(n, d, vin, vout, &mut |t| jv::num(&pulse(&[jv::n(t)])), ta))
}

/// The pace pace() gives: the share of the move covered at frame t.
#[derive(Clone, Debug)]
pub enum Pace {
	/// a named ease, or smooth (None)
	Ease(Option<Ease>, f64),
	/// warp's table: W, Tm, Nc
	Warp(Vec<f64>, f64, f64),
}

impl Pace {
	pub fn at(&self, t: f64) -> f64 {
		match self {
			Pace::Ease(e, tm) => {
				let x = clamp01(t / tm);
				match e {
					Some(e) => e.at(x),
					None => smooth(x),
				}
			}
			Pace::Warp(w, tm, nc) => {
				let x = clamp01(t / tm) * nc;
				let i = min(nc - 1.0, floor(x));
				let k = i as usize;
				mix(w[k], w[k + 1], x - i)
			}
		}
	}
}

/// What pace() reads of a gait: { sw, pulse }.
pub fn pace_t(tm: f64, step_t: f64, ease: Option<&str>, burst: bool, g: &Obj<f64>) -> Pace {
	let e = ease.and_then(Ease::by_name).or(if burst { Some(Ease::Out) } else { None });
	let nc = ceil(tm);
	if e.is_some() || tm <= 36.0 {
		return Pace::Ease(e, tm);
	}
	let gp = g.get("pulse").copied().unwrap_or(f64::NAN);
	let gsw = g.get("sw").copied().unwrap_or(f64::NAN);
	let w = warp_t(nc, 1.0, 0.0, Some(0.0), &mut |t| 1.0 + gp * cos(2.0 * PI * (t * tm / nc / step_t - 0.5 * gsw)), max(12.0, step_t * 12.0 / 13.0));
	Pace::Warp(w, tm, nc)
}

/// The ease name of a `how` ({ ease, burst }): a string, else none.
pub fn how_of(how: &JsVal) -> (Option<String>, bool) {
	(how.get("ease").str().map(|s| s.to_string()), jv::truthy(how.get("burst")))
}

/// `pace(Tm, stepT, { ease, burst }, G)` -> a function (its JS value).
pub fn pace(tm: f64, step_t: f64, opts2: &JsVal, g: &JsVal) -> Res<JsVal> {
	let (ease, burst) = how_of(opts2);
	let _ = pace_t(tm, step_t, ease.as_deref(), burst, &Obj::from_js(g));
	Ok(jv::func(""))
}

/// fitCount's result: { n, stepT, info, told (info or null) }.
#[derive(Clone, Debug)]
pub struct Fit {
	pub n: f64,
	pub step_t: f64,
	pub info: JsVal,
	pub told: bool,
}

impl Fit {
	pub fn to_js(&self) -> JsVal {
		jv::obj(vec![("n", jv::n(self.n)), ("stepT", jv::n(self.step_t)), ("info", self.info.clone()), ("told", if self.told { self.info.clone() } else { JsVal::Null })])
	}
}

/// The options of fitCount: { sf, stepFrames, room, G, gait, how = {}, longest, end }.
pub struct FitOpts<'a> {
	pub sf: f64,
	pub step_frames: Option<f64>,
	pub room: f64,
	pub g: &'a Obj<f64>,
	pub gait: JsVal,
	pub ease: Option<String>,
	pub burst: bool,
	pub longest: f64,
	pub end: bool,
}

struct Plan {
	n: f64,
	step_t: f64,
	far: f64,
	step: f64,
}

/// `fitCount(L, steps, opts)`.
pub fn fit_count_t(l: f64, steps: f64, o: &FitOpts) -> Fit {
	let gsw = o.g.get("sw").copied().unwrap_or(f64::NAN);
	let sw_long = o.g.get("swLong").copied().unwrap_or(gsw);
	let reach = o.longest * (1.0 - sw_long / 2.0);
	let plan = |n: f64| -> Plan {
		let step_t = min(o.sf, o.room / (n - 1.0 + gsw));
		let u = pace_t((n - 1.0 + gsw) * step_t, step_t, o.ease.as_deref(), o.burst, o.g);
		let land = |k: f64| l * u.at((k + gsw) * step_t);
		let mut spot = vec![0.0];
		let ni = n as i64;
		for k in 0..ni.max(0) {
			let kf = k as f64;
			spot.push(if kf < n - 2.0 { l * u.at((kf + 1.0 + gsw / 2.0) * step_t) } else { l });
		}
		let mut far = l * u.at(step_t);
		for k in 0..ni.max(0) {
			let kf = k as f64;
			let i = k as usize;
			far = max_of(&[far, (spot[i + 1] - land(kf)).abs(), if kf < n - 2.0 { (l * u.at((kf + 2.0) * step_t) - spot[i + 1]).abs() } else { 0.0 }]);
		}
		let gaps: Vec<f64> = (1..spot.len()).map(|k| (spot[k] - spot[k - 1]).abs()).collect();
		Plan { n, step_t, far, step: max_of(&gaps) }
	};
	let asked = plan(max(2.0, steps));
	let top = max(2.0, steps) + 64.0;
	let mut q = plan(asked.n);
	while q.step > o.longest + 1e-6 && q.n < top {
		q = plan(q.n + 1.0);
	}
	let mut p = plan(q.n);
	while (p.step > o.longest + 1e-6 || p.far > reach + 1e-6) && p.n < top {
		p = plan(p.n + 1.0);
	}
	let pace = match o.ease.as_deref().and_then(Ease::by_name) {
		Some(_) => jv::s(o.ease.as_deref().unwrap()),
		None if o.burst => jv::s("burst"),
		None => JsVal::Null,
	};
	let info = jv::obj(vec![
		("gait", o.gait.clone()),
		("steps", jv::arr(vec![jv::n(steps), jv::n(p.n)])),
		("distance", jv::n(l)),
		("step", jv::n(asked.step)),
		("stepPlan", jv::n(p.step)),
		("longest", jv::n(o.longest)),
		("far", if p.n > q.n { jv::n(asked.far) } else { JsVal::Null }),
		("reach", jv::n(reach)),
		("end", jv::b(o.end)),
		("stepFrames", jv::arr(vec![o.step_frames.map(jv::n).unwrap_or(JsVal::Null), jv::n(p.step_t)])),
		("need", jv::n((p.n - 1.0 + gsw) * o.step_frames.unwrap_or(p.step_t))),
		("room", jv::n(o.room)),
		("pace", pace),
	]);
	let told = p.n != steps || o.step_frames.map_or(false, |sf| p.step_t < sf - 0.05);
	Fit { n: p.n, step_t: p.step_t, info, told }
}

/// `fitCount(L, steps, { sf, stepFrames, room, G, gait, how = {}, longest, end })`.
pub fn fit_count(l: f64, steps: f64, opts2: &JsVal) -> Res<JsVal> {
	let g = Obj::from_js(opts2.get("G"));
	let (ease, burst) = how_of(opts2.get("how"));
	let o = FitOpts {
		sf: jv::num(opts2.get("sf")),
		step_frames: jv::opt_num(opts2.get("stepFrames")),
		room: jv::num(opts2.get("room")),
		g: &g,
		gait: opts2.get("gait").clone(),
		ease,
		burst,
		longest: jv::num(opts2.get("longest")),
		end: jv::truthy(opts2.get("end")),
	};
	Ok(fit_count_t(l, steps, &o).to_js())
}

fn gap(p: [f64; 2], q: [f64; 2]) -> f64 {
	hypot2(p[0] - q[0], p[1] - q[1])
}

#[derive(Clone, Copy)]
struct Made {
	step: f64,
	was: f64,
	far: f64,
	own: f64,
	moved: f64,
	over: f64,
}

/// One plant for endSplit: { side, g, other, hip, home? }.
#[derive(Clone, Debug)]
pub struct LandE {
	pub side: usize,
	pub g: [f64; 2],
	pub other: [f64; 2],
	pub hip: [f64; 2],
	pub home: Option<[f64; 2]>,
}

/// `endSplit(lands, gait, longest, G, u, H, hip, tol = 0.04)`.
pub fn end_split_t(lands: &[LandE], gait: &JsVal, longest: f64, g: &Obj<f64>, u: [f64; 2], h: [[f64; 2]; 2], hip: [f64; 2], tol: f64) -> JsVal {
	let l = hypot2(u[0], u[1]);
	let d = [u[0] / l, u[1] / l];
	let ahead = |hh: [f64; 2], k: f64, back: f64| [hh[0] + k * d[0], hh[1] + k * d[1] - back];
	let gsw = g.get("sw").copied().unwrap_or(f64::NAN);
	let reach = longest * (1.0 - g.get("swLong").copied().unwrap_or(gsw) / 2.0);
	let trail = g.get("trail").copied().unwrap_or(0.0);
	let b_step = max_of(&[longest, gap(ahead(h[0], longest, 0.0), h[1]), gap(ahead(h[1], longest, 0.0), h[0])]);
	let b_far = max_of(&[reach, gap(ahead(h[0], reach, trail), hip), gap(ahead(h[1], reach, trail), hip)]);
	let mut last: [Option<&LandE>; 2] = [None, None];
	let mut made: Vec<Made> = Vec::new();
	for e in lands {
		let other = match last[1 - e.side] {
			Some(o) if o.home.is_some() => {
				let oh = o.home.unwrap();
				[e.other[0] + oh[0] - o.g[0], e.other[1] + oh[1] - o.g[1]]
			}
			_ => e.other,
		};
		if let Some(home) = e.home {
			let (step, was, far, own, moved) = (gap(e.g, e.other), gap(home, other), gap(e.g, e.hip), gap(home, e.hip), gap(e.g, home));
			if moved > tol || step > was + tol {
				made.push(Made { step, was, far, own, moved, over: min(far - b_far, far - own - tol) });
			}
		}
		last[e.side] = Some(e);
	}
	let longs: Vec<Made> = made.iter().copied().filter(|e| e.step > b_step + 1e-6 && e.step > e.was + tol).collect();
	let wides: Vec<Made> = made.iter().copied().filter(|e| e.over > 1e-6).collect();
	if longs.is_empty() && wides.is_empty() {
		return JsVal::Null;
	}
	let moved: Vec<Made> = made.iter().copied().filter(|e| e.moved > tol).collect();
	let changed: Vec<Made> = made.iter().copied().filter(|e| (e.step - e.was).abs() > tol).collect();
	let most = |list: &[Made], key: fn(&Made) -> f64| -> Made { list.iter().skip(1).fold(list[0], |a, b| if key(b) > key(&a) { *b } else { a }) };
	let s = most(if !longs.is_empty() { &longs } else if !changed.is_empty() { &changed } else { &made }, |e| e.step);
	let f = if !wides.is_empty() { most(&wides, |e| e.over) } else { most(if !moved.is_empty() { &moved } else { &made }, |e| e.far) };
	jv::obj(vec![
		("gait", gait.clone()),
		("step", jv::n(s.step)),
		("far", jv::n(f.far)),
		("longest", jv::n(longest)),
		("reach", jv::n(b_far)),
		("own", if !wides.is_empty() && f.own > b_far { jv::n(f.own) } else { JsVal::Null }),
		("was", if !longs.is_empty() && s.was > b_step { jv::n(s.was) } else { JsVal::Null }),
		("long", jv::b(!longs.is_empty())),
		("wide", jv::b(!wides.is_empty())),
	])
}

/// A lands list of JS values.
pub fn lands_of(lands: &JsVal) -> Vec<LandE> {
	jv::list(lands)
		.iter()
		.map(|e| LandE {
			side: jv::num(e.get("side")) as usize,
			g: jv::v2(e.get("g")),
			other: jv::v2(e.get("other")),
			hip: jv::v2(e.get("hip")),
			home: if jv::truthy(e.get("home")) { Some(jv::v2(e.get("home"))) } else { None },
		})
		.collect()
}

/// `endSplit(lands, gait, longest, G, u, H, hip, tol)` on JS values.
pub fn end_split(lands: &JsVal, gait: &JsVal, longest: f64, g: &JsVal, u: &Vec<f64>, h: &JsVal, hip: &Vec<f64>, tol: &JsVal) -> Res<JsVal> {
	let tol = if matches!(tol, JsVal::Undef) { 0.04 } else { jv::num(tol) };
	let hh = [jv::v2(&jv::at(h, 0)), jv::v2(&jv::at(h, 1))];
	let u2 = [u.first().copied().unwrap_or(f64::NAN), u.get(1).copied().unwrap_or(f64::NAN)];
	let hip2 = [hip.first().copied().unwrap_or(f64::NAN), hip.get(1).copied().unwrap_or(f64::NAN)];
	Ok(end_split_t(&lands_of(lands), gait, longest, &Obj::from_js(g), u2, hh, hip2, tol))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("endSplit", |call: &mut Call| {
			let lands: JsVal = call.arg(0);
			let gait: JsVal = call.arg(1);
			let longest: f64 = call.arg(2);
			let g: JsVal = call.arg(3);
			let u: Vec<f64> = call.arg(4);
			let h: JsVal = call.arg(5);
			let hip: Vec<f64> = call.arg(6);
			let tol: JsVal = call.arg(7);
			call.done(end_split(&lands, &gait, longest, &g, &u, &h, &hip, &tol))
		}),
		("fitCount", |call: &mut Call| {
			let l: f64 = call.arg(0);
			let steps: f64 = call.arg(1);
			let opts2: JsVal = call.arg(2);
			call.done(fit_count(l, steps, &opts2))
		}),
		("pace", |call: &mut Call| {
			let tm: f64 = call.arg(0);
			let step_t: f64 = call.arg(1);
			let opts2: JsVal = call.arg(2);
			let g: JsVal = call.arg(3);
			call.done(pace(tm, step_t, &opts2, &g))
		}),
		("warp", |call: &mut Call| {
			let n: f64 = call.arg(0);
			let d: f64 = call.arg(1);
			let vin: f64 = call.arg(2);
			let vout: Option<f64> = call.arg(3);
			let ta: JsVal = call.arg(5);
			let out = if matches!(call.args.get(4), Some(JsVal::Fn(..))) {
				let mut pulse = call.callback(4);
				warp(n, d, vin, vout, &mut pulse, &ta)
			} else {
				let ta = if matches!(ta, JsVal::Undef) { 12.0 } else { jv::num(&ta) };
				Ok(warp_t(n, d, vin, vout, &mut |_| 1.0, ta))
			};
			call.done(out)
		}),
	]
}
