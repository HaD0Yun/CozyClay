//! engine-simple/air.js (224 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion air` against the module's traces
//! (each adapter below runs its function on a trace sample).
//!
//! The functions the JS passes as values (the `lift` and `lower` of launch and fly, what shiftOf and lowerOf give) are
//! callbacks here: `launch_with`, `fly` and `shift_fn` / `lower_fn` take or give them; `launch`, `shift_of` and
//! `lower_of` keep the JS-value signatures the other modules were written against.
#![allow(clippy::all)]
use crate::js::{FromJs, JsVal, ToJs};
use crate::math::*;
use crate::rig::{j, rig};
use crate::state::*;
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::air_legs::{push_foot_js, stride_legs_t, Stride};
use super::gait::{foot_pose_t, home_t, hold_js, jv, stand_b_js, STAND_Y};
use super::solve::{LEG_LEN, SOLE};

const FPS: f64 = 24.0;
fn gravity() -> f64 {
	9.8 / FPS / FPS
}
// ---- the module's exported values, as the JS has them at load ----
pub const PUSH: f64 = 9.3;
const HARD: f64 = 15.0;
const TOES: f64 = 0.13;
const CROUCH: f64 = 0.3;
fn deep() -> f64 {
	STAND_Y - rig().rest[j::LEFT_LEG][1]
}
const DIP: f64 = 7.0;
const RISE: f64 = 10.0;
const EDGE: f64 = 2.0;
const UPLEG: [usize; 2] = [j::LEFT_UP_LEG, j::RIGHT_UP_LEG];

type V2 = [f64; 2];
fn xz(p: V3) -> V2 {
	[p[0], p[2]]
}
fn add2(a: V2, b: V2) -> V2 {
	[a[0] + b[0], a[1] + b[1]]
}
fn sub2(a: V2, b: V2) -> V2 {
	[a[0] - b[0], a[1] - b[1]]
}
fn sub3(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add3(a: V3, b: V3) -> V3 {
	[a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn pv(b: &JsVal) -> V3 {
	jv::v3(b.get("p"))
}
/// low(B): how far the hips are under standing over the floor its feet are on.
fn low(b: &JsVal) -> f64 {
	let floors: Vec<f64> = jv::list(b.get("feet")).iter().map(|ft| jv::opt_num(ft.get("floor")).unwrap_or(0.0)).collect();
	max(0.0, STAND_Y + max_of(&floors) - pv(b)[1])
}
/// room(B, deep = CROUCH).
fn room(b: &JsVal, dp: f64) -> f64 {
	clamp(dp - low(b), 0.0, dp)
}

#[derive(Clone, Copy, Debug)]
struct UpDown {
	ra: f64,
	rb: f64,
	v0: f64,
	v1: f64,
	c_up: f64,
	t_up: f64,
	dip: f64,
	c_dn: f64,
	t_dn: f64,
	short: f64,
}

fn up_down(dy: f64, tt: f64, g: f64, acc: f64, n: f64, room_a: f64, room_b: f64, low_a: f64, low_b: f64, deep_b: f64, hard: f64) -> UpDown {
	let mut ra = if n != 0.0 && !n.is_nan() { TOES + low_a } else { 0.0 };
	let mut rb = TOES + low_b;
	let (mut v0, mut v1);
	let speeds = |ra: f64, rb: f64| {
		let v0 = (dy + rb - ra) / tt + g * tt / 2.0;
		(v0, v0 - g * tt)
	};
	for _ in 0..40 {
		(v0, v1) = speeds(ra, rb);
		ra += ((if v0 > 0.0 { min(low_a + min(TOES, v0 * v0 / (4.0 * acc)), v0 * n / 2.0) } else { 0.0 }) - ra) / 4.0;
		rb += ((if v1 < 0.0 { low_b + min(TOES, v1 * v1 / (4.0 * acc)) } else { 0.0 }) - rb) / 4.0;
	}
	(v0, v1) = speeds(ra, rb);
	let (up, down) = (v0 > 0.0, v1 < 0.0);
	let want = if up { max(0.0, v0 * v0 / (2.0 * acc) - ra) } else { 0.0 };
	let c_up = if up { min_of(&[want, room_a, max(0.0, room_a * (n - 2.0 * ra / v0) / (DIP + 2.0 * room_a / v0))]) } else { 0.0 };
	let t_up = if up { 2.0 * (c_up + ra) / v0 } else { 0.0 };
	let c_dn = if down { max(clamp(v1 * v1 / (2.0 * acc) - rb, 0.0, room_b), clamp(v1 * v1 / (2.0 * hard) - rb, 0.0, deep_b)) } else { 0.0 };
	let t_dn = if down { 2.0 * (c_dn + rb) / -v1 } else { 0.0 };
	let r_all = if up { low_a + min(TOES, v0 * v0 / (4.0 * acc)) } else { 0.0 };
	let c_all = min(room_a, max(0.0, v0 * v0 / (2.0 * acc) - r_all));
	let all = if up { (if c_all > 0.0 { DIP } else { 0.0 }) + 2.0 * (c_all + r_all) / v0 } else { 0.0 };
	UpDown { ra, rb, v0, v1, c_up, t_up, dip: if c_up > 0.0 { min(DIP, n - t_up) } else { 0.0 }, c_dn, t_dn, short: max(0.0, round(all) - n) }
}

fn settle(t: f64, rb: f64, v1: f64, c_dn: f64, t_dn: f64) -> f64 {
	if t < t_dn {
		rb + v1 * t - 0.5 * v1 / t_dn * t * t
	} else {
		-c_dn * (1.0 - smooth((t - t_dn) / RISE))
	}
}

/// give(P, deep, lower, b) -> (cDn, tDn).
fn give(p: &UpDown, dp: f64, lower: &mut Option<&mut Callback>, b: f64) -> (f64, f64) {
	let (rb, v1) = (p.rb, p.v1);
	let frames = |c: f64| 2.0 * (c + rb) / -v1;
	let Some(lower) = lower.as_mut() else { return (p.c_dn, p.t_dn) };
	let mut fits = |c: f64| {
		let t_dn = frames(c);
		let mut t = 0.0;
		while t <= t_dn + RISE {
			if -settle(t, rb, v1, c, t_dn) > max(0.0, dp - jv::num(&lower(&[jv::n(b + t)]))) + 1e-9 {
				return false;
			}
			t += 1.0;
		}
		true
	};
	if !(p.c_dn > 0.0) || fits(p.c_dn) {
		return (p.c_dn, p.t_dn);
	}
	let (mut lo, mut hi) = (0.0, p.c_dn);
	for _ in 0..30 {
		let c = (lo + hi) / 2.0;
		if fits(c) {
			lo = c;
		} else {
			hi = c;
		}
	}
	(lo, frames(lo))
}

/// launch's options: { out, before, s, f0, lo, was, up = 0, wait = 0 } (lift and lower are given apart).
#[derive(Clone, Debug)]
pub struct LaunchAt {
	pub out: Vec<JsVal>,
	pub before: Option<JsVal>,
	pub s: f64,
	pub f0: f64,
	pub lo: f64,
	pub was: JsVal,
	pub up: f64,
	pub wait: f64,
}

impl LaunchAt {
	pub fn from_js(o: &JsVal) -> LaunchAt {
		LaunchAt {
			out: jv::list(o.get("out")).to_vec(),
			before: if o.get("before").is_nullish() { None } else { Some(o.get("before").clone()) },
			s: jv::num(o.get("s")),
			f0: jv::num(o.get("f0")),
			lo: jv::num(o.get("lo")),
			was: o.get("was").clone(),
			up: match o.get("up") {
				JsVal::Undef => 0.0,
				v => jv::num(v),
			},
			wait: match o.get("wait") {
				JsVal::Undef => 0.0,
				v => jv::num(v),
			},
		}
	}
}

/// `launch(st, n, o, { out, before, s, f0, lo, was, up = 0, wait = 0, lift, lower })` on the JS state, its lift and
/// lower as callbacks (None: null). -> { frames, st, flight }.
pub fn launch_with(st: &JsVal, n: f64, o: &JsVal, at: &LaunchAt, lift: &mut Option<&mut Callback>, lower: &mut Option<&mut Callback>) -> Res<JsVal> {
	if at.wait != 0.0 && !at.wait.is_nan() {
		let stood = hold_js(st, at.wait);
		let mut out = at.out.clone();
		out.extend(stood.iter().cloned());
		let inner = LaunchAt { out, before: Some(stood.last().cloned().unwrap_or(JsVal::Undef)), s: at.s, f0: at.f0 + at.wait, lo: at.lo, was: at.was.clone(), up: at.up, wait: 0.0 };
		let r = launch_with(st, n - at.wait, o, &inner, lift, lower)?;
		let mut frames = stood;
		frames.extend(jv::list(r.get("frames")).iter().cloned());
		return Ok(jv::with(&r, vec![("frames", jv::arr(frames))]));
	}
	let out = &at.out;
	let before = match &at.before {
		Some(b) => b.clone(),
		None => match out.last() {
			Some(b) if !b.is_nullish() => b.clone(),
			_ => hold_js(st, 1.0).into_iter().next().unwrap_or(JsVal::Undef),
		},
	};
	let yaw = jv::opt_num(o.get("heading")).unwrap_or_else(|| jv::num(st.get("yaw")));
	let s = at.s;
	let g = gravity() / s;
	let acc = PUSH / FPS / FPS / s;
	let a = at.f0 - 1.0;
	let (lo, f0) = (at.lo, at.f0);
	let was = &at.was;
	let v = |k: f64| -> V2 {
		if jv::truthy(was) && k >= jv::num(was.get("f0")) && k <= jv::num(was.get("f1")) {
			jv::v2(was.get("along"))
		} else if k > 0.0 && k < out.len() as f64 {
			sub2(xz(pv(&out[k as usize])), xz(pv(&out[k as usize - 1])))
		} else {
			[0.0, 0.0]
		}
	};
	let lo_or_null = if lo != 0.0 && !lo.is_nan() { jv::n(lo) } else { JsVal::Null };
	let moved = |t: f64, lift: &mut Option<&mut Callback>| -> V3 {
		match lift.as_mut() {
			Some(l) => {
				let x = jv::v3(&l(&[jv::n(a), lo_or_null.clone()]));
				let y = jv::v3(&l(&[jv::n(a + t), jv::n(a + t)]));
				sub3(x, y)
			}
			None => [0.0, 0.0, 0.0],
		}
	};
	let bp = pv(&before);
	let up = at.up;
	let fall = |t: f64, lift: &mut Option<&mut Callback>| bp[1] + up - STAND_Y + moved(t, lift)[1];
	let room_b4 = room(&before, CROUCH);
	let low_b4 = low(&before);
	let dp = deep();
	let plan = |t: f64, lift: &mut Option<&mut Callback>| up_down(-fall(t, lift), t, g, acc, a - lo, room_b4, CROUCH, low_b4, 0.0, dp, HARD / FPS / FPS / s);
	let mut fast: V2 = [0.0, 0.0];
	let mut k = max(1.0, f0 - FPS);
	while k < f0 {
		let vk = v(k);
		if hypot2(vk[0], vk[1]) > hypot2(fast[0], fast[1]) {
			fast = vk;
		}
		k += 1.0;
	}
	let mut tt = n + 1.0;
	let vel_arr = matches!(o.get("vel"), JsVal::Arr(_));
	if vel_arr {
		let vel: Vec<f64> = jv::list(o.get("vel")).iter().map(|x| jv::num(x) / FPS / s).collect();
		let v1 = vel.get(1).copied().unwrap_or(f64::NAN);
		let reach = |t: f64, lift: &mut Option<&mut Callback>| round((v1 + sqrt(pow(v1, 2.0) + 2.0 * g * max(0.0, fall(max(1.0, t), lift)))) / g);
		let mut near = reach(1.0, lift);
		let mut i = 0;
		while i < 8 && reach(near, lift) > near {
			near = reach(near, lift);
			i += 1;
		}
		tt = max(1.0, near);
		let mut k = max(1.0, near - 3.0);
		while k <= near + 3.0 {
			let x = (plan(k, lift).v0 - v1).abs();
			let y = (plan(tt, lift).v0 - v1).abs();
			if x < y {
				tt = k;
			}
			k += 1.0;
		}
		tt = min(n + 1.0, tt);
		fast = [vel.first().copied().unwrap_or(f64::NAN), vel.get(2).copied().unwrap_or(f64::NAN)];
	}
	if tt < 2.0 || n < 1.0 {
		return Ok(jv::obj(vec![("frames", jv::arr(hold_js(st, n))), ("st", st.clone()), ("flight", JsVal::Null)]));
	}
	let p = plan(tt, lift);
	let wa = max(lo, round(a - p.t_up - EDGE));
	let m = a - wa;
	let ml = max(0.0, round(give(&p, dp, lower, f0 + min(n, tt - 1.0)).1 + EDGE));
	let mt = m != 0.0 && !m.is_nan();
	let mlt = ml != 0.0 && !ml.is_nan();
	let span = tt + (if mt { (m + 1.0) / 2.0 } else { 0.0 }) + (if mlt { (ml - 1.0) / 2.0 } else { 0.0 });
	let stand = xz(jv::v3(stand_b_js(&jv::with(st, vec![("p", jv::nums(&[0.0, 0.0])), ("yaw", jv::n(yaw))])).get("p")));
	let vw = v(wa);
	let slow = [vw[0] * (if mt { (m - 1.0) / 2.0 } else { 0.0 }), vw[1] * (if mt { (m - 1.0) / 2.0 } else { 0.0 })];
	let to_js = if vel_arr { JsVal::Null } else { o.get("to").clone() };
	let mut hips = xz(bp);
	let mut k = wa + 1.0;
	while k <= a {
		hips = sub2(hips, v(k));
		k += 1.0;
	}
	let to: V2 = if matches!(to_js, JsVal::Arr(_)) {
		let to = jv::v2(&to_js);
		let mv = xz(moved(tt, lift));
		let x = sub2(sub2(add2(sub2(to, mv), stand), hips), slow);
		fast = [x[0] / span, x[1] / span];
		to
	} else {
		let mv = xz(moved(tt, lift));
		add2(sub2(add2(hips, [slow[0] + fast[0] * span, slow[1] + fast[1] * span]), stand), mv)
	};
	let land = jv::obj(vec![
		("p", jv::nums(&to)),
		("yaw", jv::n(yaw)),
		("feet", jv::arr([1.0, -1.0].iter().map(|side| jv::obj(vec![("g", jv::nums(&home_t(to, yaw, *side))), ("yaw", jv::n(yaw))])).collect())),
	]);
	let n_air = min(n, tt - 1.0);
	let count = if n_air > 0.0 { n_air as usize } else { 0 };
	let bfeet: Vec<JsVal> = jv::list(before.get("feet")).iter().map(|ft| jv::with(ft, vec![("planted", jv::b(false))])).collect();
	let mut frames: Vec<JsVal> = (0..count).map(|_| jv::with(&before, vec![("p", before.get("p").clone()), ("feet", jv::arr(bfeet.clone()))])).collect();
	let after = n - count as f64;
	for _ in 0..(if after > 0.0 { after as usize } else { 0 }) {
		frames.push(stand_b_js(&land));
	}
	Ok(jv::obj(vec![("frames", jv::arr(frames)), ("st", land), ("flight", jv::obj(vec![("f0", jv::n(f0)), ("f1", jv::n(f0 + count as f64)), ("along", jv::nums(&fast))]))]))
}

/// `launch(st, n, o, { out, before, s, f0, lo, was, up = 0, wait = 0, lift, lower })`. A lift or lower that is a
/// function cannot be called from a JS value: such a call goes through `launch_with`.
pub fn launch(st: &Gait, n: f64, o: &JsVal, opts3: &JsVal) -> Res<JsVal> {
	if !opts3.get("lift").is_nullish() || !opts3.get("lower").is_nullish() {
		return Err(Thrown::Other("air.launch: lift and lower are functions; call launch_with with them as callbacks".into()));
	}
	launch_with(&st.to_js(), n, o, &LaunchAt::from_js(opts3), &mut None, &mut None)
}

/// `fly(out, flights, s, lower = null)`: out (the body frames, an array) and flights (their `short`) changed in place.
pub fn fly(out: &mut JsVal, flights: &mut JsVal, s: f64, lower: &mut Option<&mut Callback>) -> Res<()> {
	let ff = jv::len(out) as f64;
	let g = gravity() / s;
	let acc = PUSH / FPS / FPS / s;
	let nf = jv::len(flights);
	for n in 0..nf {
		let fl = jv::at(flights, n);
		let a = jv::num(fl.get("f0")) - 1.0;
		let b = jv::num(fl.get("f1"));
		let tt = b - a;
		if a < 0.0 || tt < 1.0 {
			continue;
		}
		let lo = if n > 0 { jv::num(jv::at(flights, n - 1).get("f1")) } else { 0.0 };
		let next = jv::at(flights, n + 1);
		let hi = if jv::truthy(&next) { jv::num(next.get("f0")) - 1.0 } else { ff - 1.0 };
		let end = jv::at(out, min(b, ff - 1.0) as usize);
		let a0 = jv::at(out, a as usize);
		let push = push_foot_js(&a0);
		let base: Vec<V2> = jv::list(out).iter().map(|bb| xz(pv(bb))).collect();
		let d = |k: f64| if k > 0.0 { sub2(base[k as usize], base[k as usize - 1]) } else { [0.0, 0.0] };
		let (ep, a0p) = (pv(&end), pv(&a0));
		let p = up_down(ep[1] - a0p[1], tt, g, acc, a - lo, room(&a0, CROUCH), room(&end, CROUCH), low(&a0), low(&end), room(&end, deep()), HARD / FPS / FPS / s);
		let ya = a0p[1] + p.ra;
		let UpDown { rb, v0, v1, c_up, t_up, dip, short, .. } = p;
		let (c_dn, t_dn) = give(&p, room(&end, deep()), lower, b);
		let va = max(lo, round(a - max(dip, EDGE) - t_up));
		let vb = min(hi, round(b + t_dn + RISE));
		let wa = max(va, round(a - t_up - EDGE));
		let wb = min(vb, round(b + t_dn + EDGE));
		let us = d(wa);
		let ue = if wb > b && wb < ff - 1.0 { d(wb) } else { [0.0, 0.0] };
		let (mut ka, mut ja, mut kl, mut jl) = (0.0, 0.0, 0.0, 0.0);
		let (mut disp_a, mut disp_b) = ([0.0, 0.0], [0.0, 0.0]);
		let mut k = wa + 1.0;
		while k <= a {
			let w = (k - wa) / (a - wa);
			ka += w;
			ja += 1.0 - w;
			disp_a = add2(disp_a, d(k));
			k += 1.0;
		}
		let mut k = b + 1.0;
		while k <= wb {
			let w = (k - b) / (wb - b);
			kl += 1.0 - w;
			jl += w;
			disp_b = add2(disp_b, d(k));
			k += 1.0;
		}
		let (exz, axz) = (xz(ep), xz(a0p));
		let vh = [0, 1].map(|i| (exz[i] - axz[i] - ue[i] * jl + disp_b[i] - us[i] * ja + disp_a[i]) / (tt + kl + ka));
		let mut off = [0.0, 0.0];
		let mut k = va + 1.0;
		while k <= a {
			let w = (k - wa) / (a - wa);
			let t = k - a;
			if k > wa {
				off = add2(off, sub2([mix(us[0], vh[0], w), mix(us[1], vh[1], w)], d(k)));
			}
			let y = if !(t_up > 0.0) {
				0.0
			} else if t >= -t_up {
				-c_up + 0.5 * v0 / t_up * pow(t + t_up, 2.0)
			} else if dip > 0.0 {
				-c_up * smooth((t + t_up + dip) / dip)
			} else {
				0.0
			};
			move_frame(out, k as usize, off, y);
			k += 1.0;
		}
		let mut back: std::collections::HashMap<i64, V2> = std::collections::HashMap::new();
		off = [0.0, 0.0];
		let mut k = vb;
		while k > wb {
			back.insert(k as i64, off);
			k -= 1.0;
		}
		let mut k = wb;
		while k >= b {
			back.insert(k as i64, off);
			if k > b {
				let w = (k - b) / (wb - b);
				off = sub2(off, sub2([mix(vh[0], ue[0], w), mix(vh[1], ue[1], w)], d(k)));
			}
			k -= 1.0;
		}
		back.insert(b as i64, off);
		let pa = xz(pv(&jv::at(out, a as usize)));
		let pb = add2(xz(ep), off);
		let mut k = b;
		while k <= vb && k < ff {
			let t = k - b;
			let o = back.get(&(k as i64)).copied().unwrap_or([f64::NAN, f64::NAN]);
			move_frame(out, k as usize, o, settle(t, rb, v1, c_dn, t_dn));
			k += 1.0;
		}
		let l = jv::at(out, min(b, ff - 1.0) as usize);
		let oa = jv::at(out, a as usize);
		let oap = pv(&oa);
		let lp = pv(&l);
		let fa: Vec<V3> = jv::list(oa.get("feet")).iter().map(|ft| sub3(jv::v3(ft.get("a")), oap)).collect();
		let fb: Vec<V3> = jv::list(l.get("feet")).iter().map(|ft| sub3(jv::v3(ft.get("a")), lp)).collect();
		let vx = sub2(pb, pa);
		let fl_done = jv::with(&fl, vec![("short", jv::n(short))]);
		let (oaq, lq) = (jv::q4(oa.get("q")), jv::q4(l.get("q")));
		let (oay, ly) = (jv::num(oa.get("yaw")), jv::num(l.get("yaw")));
		let (oal, ll) = (jv::num(oa.get("lean")), jv::num(l.get("lean")));
		let mut k = a + 1.0;
		while k < b && k < ff {
			let t = k - a;
			let u = t / tt;
			let w = smooth(u);
			let p = [pa[0] + vx[0] * u, ya + v0 * t - 0.5 * g * t * t, pa[1] + vx[1] * u];
			let ok = jv::at(out, k as usize);
			let feet: Vec<JsVal> = jv::list(ok.get("feet"))
				.iter()
				.enumerate()
				.map(|(i, ft)| {
					let (faq, lfq) = (jv::q4(jv::at(oa.get("feet"), i).get("q")), jv::q4(jv::at(l.get("feet"), i).get("q")));
					jv::with(ft, vec![("a", JsVal::from_v3(add3(p, mix_v(fa[i], fb[i], w)))), ("q", JsVal::from_q4(q_slerp(faq, lfq, w))), ("planted", jv::b(false))])
				})
				.collect();
			let nk = jv::with(&ok, vec![("p", JsVal::from_v3(p)), ("q", JsVal::from_q4(q_slerp(oaq, lq, w))), ("yaw", jv::n(oay + wrap(ly - oay) * w)), ("lean", jv::n(mix(oal, ll, w))), ("air", fl_done.clone()), ("feet", jv::arr(feet))]);
			jv::put(out, k as usize, nk);
			k += 1.0;
		}
		let way = if hypot2(vx[0], vx[1]) > 1e-3 * tt { vx } else { [sin(oay), cos(oay)] };
		let l2 = hypot2(way[0], way[1]);
		stride_legs_t(out, Stride { a, b, push, fwd: [way[0] / l2, 0.0, way[1] / l2], lo, down: t_dn, hi: hi - 1.0, s });
		jv::put(flights, n, fl_done);
	}
	Ok(())
}

/// move(out, k, off, y): frame k's hips moved; a planted foot rises onto its toes as the hips rise over standing.
fn move_frame(out: &mut JsVal, k: usize, off: V2, y: f64) {
	let b = jv::at(out, k);
	let bp = pv(&b);
	let p = [bp[0] + off[0], bp[1] + y, bp[2] + off[1]];
	let yaw = jv::num(b.get("yaw"));
	let feet: Vec<JsVal> = jv::list(b.get("feet")).iter().enumerate().map(|(i, ft)| if jv::truthy(ft.get("planted")) { on_toes(ft, add3(p, q_rotate(q_y(yaw), rig().offset[UPLEG[i]]))) } else { ft.clone() }).collect();
	jv::put(out, k, jv::with(&b, vec![("p", JsVal::from_v3(p)), ("feet", jv::arr(feet))]));
}

/// onToes(ft, hip): a planted foot pitched on its toe tip (at most 60 deg) until its ankle is in reach of hip.
fn on_toes(ft: &JsVal, hip: V3) -> JsVal {
	let reach = |ankle: V3| {
		let d = sub3(hip, ankle);
		hypot3(d[0], d[1], d[2]) <= 0.99 * LEG_LEN
	};
	let (fa, fq) = (jv::v3(ft.get("a")), jv::q4(ft.get("q")));
	if reach(fa) {
		return ft.clone();
	}
	let g = add3(fa, q_rotate(fq, SOLE));
	let fwd = q_rotate(fq, [0.0, 0.0, 1.0]);
	let yaw = atan2(fwd[0], fwd[2]);
	let at = |m: f64| foot_pose_t([g[0], g[2]], g[1], yaw, m);
	let (mut lo, mut hi) = (0.0, PI / 3.0);
	for _ in 0..20 {
		let m = (lo + hi) / 2.0;
		if reach(at(m).0) {
			hi = m;
		} else {
			lo = m;
		}
	}
	let on = at(hi);
	if reach(on.0) {
		return jv::with(ft, vec![("a", JsVal::from_v3(on.0)), ("q", JsVal::from_q4(on.1))]);
	}
	let d = sub3(on.0, hip);
	let l = hypot3(d[0], d[1], d[2]) / (0.99 * LEG_LEN);
	jv::with(ft, vec![("q", JsVal::from_q4(on.1)), ("a", JsVal::from_v3(add3(hip, [d[0] / l, d[1] / l, d[2] / l]))), ("planted", jv::b(false))])
}

/// keyed(keys, zero, mj): the value of a vector field's keys on a frame as engine.js blends it (memoized, as the JS's
/// `seen`). Its key starts go through flow.js startScalar and flowAdd (another lane's).
pub struct Keyed {
	ks: JsVal,
	seen: Vec<JsVal>,
	zero: Vec<f64>,
	mj: f64,
}

impl Keyed {
	pub fn new(keys: &JsVal, zero: &[f64], mj: f64) -> Option<Keyed> {
		if jv::len(keys) == 0 {
			return None;
		}
		let ks = jv::arr(jv::list(keys).iter().map(|k| jv::with(k, vec![])).collect());
		Some(Keyed { ks, seen: Vec::new(), zero: zero.to_vec(), mj })
	}
	fn value(&mut self, f: f64) -> Res<JsVal> {
		let mut g = self.seen.len() as f64;
		while g <= f {
			let i = jv::list(&self.ks).iter().rposition(|x| jv::num(x.get("f")) <= g);
			if let Some(i) = i {
				if matches!(jv::at(&self.ks, i).get("from"), JsVal::Undef) {
					let gi = g as usize;
					let last = if gi >= 1 { self.seen.get(gi - 1).cloned().unwrap_or(JsVal::Undef) } else { JsVal::Undef };
					let before = if gi >= 2 { self.seen.get(gi - 2).cloned().unwrap_or(JsVal::Undef) } else { JsVal::Undef };
					let last = if last.is_nullish() { JsVal::Undef } else { last };
					let before = if before.is_nullish() { JsVal::Undef } else { before };
					start_scalar_js(&mut self.ks, i, g, &last, &before, &jv::nums(&self.zero), self.mj)?;
				}
			}
			let value = match i {
				None => JsVal::Null,
				Some(i) => {
					let k = jv::at(&self.ks, i);
					let over = jv::num(k.get("over"));
					let u = if over > 0.0 { (g - jv::num(k.get("f"))) / over } else { 1.0 };
					let on = if over > 0.0 { flow_add_js(k.get("m0"), k.get("m1"), u, over, self.mj)? } else { JsVal::Bool(false) };
					let ease = k.get("ease").str().and_then(Ease::by_name).unwrap_or(Ease::Inout);
					let e = pose_ease(ease, self.mj, u);
					let m = mix_n(&jv::to_nums(k.get("from")), &jv::to_nums(k.get("to")), e);
					let on_t = jv::truthy(&on);
					jv::nums(&m.iter().enumerate().map(|(nn, x)| if on_t { x + jv::f(&on, nn) } else { *x }).collect::<Vec<f64>>())
				}
			};
			self.seen.push(value);
			g += 1.0;
		}
		Ok(if f >= 0.0 { self.seen.get(f as usize).cloned().unwrap_or(JsVal::Undef) } else { JsVal::Undef })
	}
	/// (f, b) -> the value (b None: no landing frame).
	pub fn at(&mut self, f: f64, b: Option<f64>) -> Res<Vec<f64>> {
		let i = match b {
			Some(b) if f >= b => jv::list(&self.ks).iter().rposition(|x| jv::num(x.get("f")) <= b).map(|i| i as i64).unwrap_or(-1),
			_ => -1,
		};
		let target = if i >= 0 {
			let k = jv::at(&self.ks, i as usize);
			let next_f = if (i as usize + 1) < jv::len(&self.ks) { jv::num(jv::at(&self.ks, i as usize + 1).get("f")) } else { f64::INFINITY };
			let end = min(jv::num(k.get("f")) + jv::num(k.get("over")), next_f - 1.0);
			if f < end {
				end
			} else {
				f
			}
		} else {
			f
		};
		let v = self.value(target)?;
		Ok(if v.is_nullish() { self.zero.clone() } else { jv::to_nums(&v) })
	}
}

/// flow.js startScalar on key i of ks (the other lane's function; its stub takes `last` and `before` as numbers, so a
/// vector field's start is joined here at the join).
fn start_scalar_js(ks: &mut JsVal, i: usize, f: f64, last: &JsVal, before: &JsVal, zero: &JsVal, mj: f64) -> Res<()> {
	let k: Key = FromJs::from_js(&jv::at(ks, i));
	super::flow::start_scalar(ks, &k, f, jv::num(last), jv::num(before), zero, mj)
}
/// flow.js flowAdd (the other lane's function; its stub takes m0 as a number).
fn flow_add_js(m0: &JsVal, m1: &JsVal, u: f64, t: f64, mj: f64) -> Res<JsVal> {
	super::flow::flow_add(jv::num(m0), m1, u, t, mj)
}

/// shiftOf's function as a callback: (f, b?) -> [x, y, z] (None: no tilt key).
pub fn shift_fn(keys: &JsVal) -> Option<Box<Callback<'static>>> {
	let mut k = Keyed::new(keys, &[0.0; 5], 0.0)?;
	Some(Box::new(move |args: &[JsVal]| {
		let f = jv::num(args.first().unwrap_or(&JsVal::Undef));
		let b = args.get(1).and_then(jv::opt_num);
		match k.at(f, b) {
			Ok(v) => jv::nums(&v[2.min(v.len())..5.min(v.len())]),
			Err(_) => JsVal::Undef,
		}
	}))
}
/// lowerOf's function as a callback: f -> metres the hip keys lower the hips (None: no hip key).
pub fn lower_fn(keys: &JsVal) -> Option<Box<Callback<'static>>> {
	let mut k = Keyed::new(keys, &[0.0; 3], 1.0)?;
	Some(Box::new(move |args: &[JsVal]| {
		let f = jv::num(args.first().unwrap_or(&JsVal::Undef));
		match k.at(f, None) {
			Ok(v) => jv::n(max(0.0, -(v.get(1).copied().unwrap_or(0.0)))),
			Err(_) => JsVal::Undef,
		}
	}))
}

/// `shiftOf(keys)` -> null or a function (its JS value; `shift_fn` gives the callable one).
pub fn shift_of(keys: &JsVal) -> Res<JsVal> {
	Ok(if jv::len(keys) == 0 { JsVal::Null } else { jv::func("") })
}
/// `lowerOf(keys)` -> null or a function (its JS value; `lower_fn` gives the callable one).
pub fn lower_of(keys: &JsVal) -> Res<JsVal> {
	Ok(if jv::len(keys) == 0 { JsVal::Null } else { jv::func("") })
}

/// `raised(B, d, sign)` on a JS body frame (a typed array keeps its type through `map`).
pub fn raised_js(b: &JsVal, d: V3, sign: f64) -> JsVal {
	let shift = |v: &JsVal| match v {
		JsVal::Typed(kind, x) => JsVal::Typed(kind.clone(), x.iter().enumerate().map(|(i, v)| v + sign * d.get(i).copied().unwrap_or(f64::NAN)).collect()),
		_ => jv::nums(&jv::to_nums(v).iter().enumerate().map(|(i, v)| v + sign * d.get(i).copied().unwrap_or(f64::NAN)).collect::<Vec<f64>>()),
	};
	let feet: Vec<JsVal> = jv::list(b.get("feet")).iter().map(|ft| jv::with(ft, vec![("a", shift(ft.get("a"))), ("floor", jv::n(jv::opt_num(ft.get("floor")).unwrap_or(0.0) + sign * d[1]))])).collect();
	jv::with(b, vec![("p", shift(b.get("p"))), ("feet", jv::arr(feet))])
}
/// `raised(B, d, sign)`.
pub fn raised(b: &Body, d: V3, sign: f64) -> Res<JsVal> {
	Ok(raised_js(&b.to_js(), d, sign))
}

/// The recorded callback of an option that is a function (None: null or undefined).
fn option_callback(call: &Call, v: &JsVal) -> Option<Box<Callback<'static>>> {
	match v {
		JsVal::Fn(_, Some(slot)) => Some(call.recorded(*slot)),
		JsVal::Fn(_, None) => Some(Box::new(|_: &[JsVal]| JsVal::Undef)),
		_ => None,
	}
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("launch", |call: &mut Call| {
			let st: JsVal = call.arg(0);
			let n: f64 = call.arg(1);
			let o: JsVal = call.arg(2);
			let opts3: JsVal = call.arg(3);
			let mut lift = option_callback(call, opts3.get("lift"));
			let mut lower = option_callback(call, opts3.get("lower"));
			let mut lift_ref: Option<&mut Callback> = lift.as_deref_mut();
			let mut lower_ref: Option<&mut Callback> = lower.as_deref_mut();
			let r = launch_with(&st, n, &o, &LaunchAt::from_js(&opts3), &mut lift_ref, &mut lower_ref);
			call.done(r)
		}),
		("fly", |call: &mut Call| {
			// not traced in the corpus (fly is called inside the body layer); the lane's own differential inputs check it
			let mut out: JsVal = call.arg(0);
			let mut flights: JsVal = call.arg(1);
			let s: f64 = call.arg(2);
			let lower_v = call.args.get(3).cloned().unwrap_or(JsVal::Undef);
			let mut lower = option_callback(call, &lower_v);
			let mut lower_ref: Option<&mut Callback> = lower.as_deref_mut();
			let r = fly(&mut out, &mut flights, s, &mut lower_ref);
			if call.args.len() >= 2 {
				call.args[0] = out;
				call.args[1] = flights;
			}
			call.done(r)
		}),
		("keyedCall", |call: &mut Call| {
			// not traced in the corpus: the functions shiftOf and lowerOf return, called over a sequence of frames
			// (keys, "shift" or "lower", [[f, b]...]); differential inputs only
			let keys: JsVal = call.arg(0);
			let which: JsVal = call.arg(1);
			let calls: JsVal = call.arg(2);
			let f = if which.str() == Some("shift") { shift_fn(&keys) } else { lower_fn(&keys) };
			let r = match f {
				None => JsVal::Null,
				Some(mut f) => jv::arr(
					jv::list(&calls)
						.iter()
						.map(|c| {
							let (a, b) = (jv::at(c, 0), jv::at(c, 1));
							if b.is_nullish() {
								f(&[a])
							} else {
								f(&[a, b])
							}
						})
						.collect(),
				),
			};
			call.done(Ok(r))
		}),
		("lowerOf", |call: &mut Call| {
			let keys: JsVal = call.arg(0);
			call.done(lower_of(&keys))
		}),
		("raised", |call: &mut Call| {
			let b: JsVal = call.arg(0);
			let d: V3 = call.arg(1);
			let sign: f64 = call.arg(2);
			call.done(Ok(raised_js(&b, d, sign)))
		}),
		("shiftOf", |call: &mut Call| {
			let keys: JsVal = call.arg(0);
			call.done(shift_of(&keys))
		}),
	]
}
