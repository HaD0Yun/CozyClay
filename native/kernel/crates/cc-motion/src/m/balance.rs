//! engine-simple/balance.js (177 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion balance` against the module's traces.
//!
//! Balance assist (LOWVIS_BALANCE_ASSIST=1; off by default): a body whose centre of mass, dropped to the floor, lies
//! outside the soles it stands on moves its pelvis over them (the JS header has the rules). A held prop with a mass
//! runs the same shift without the switch (load.js). The per-body plan (c.bal: false or { blocked, room, done, next })
//! and the load's (c.lbal) are JS objects kept on the character; the shared state names c.bal a boolean, so an object
//! plan is kept in c.more under "bal" (and c.lbal there always).
#![allow(clippy::all)]
use crate::js::{JsVal, ToJs};
use crate::m::load::{free_of, BODY_MASS};
use crate::m::mass::{centre_of, corners_of, move_inside, pose_parts, soles};
use crate::m::size::{palms_back, solve_sized_x};
use crate::m::solve::{jx, Bx, Hand, Ux, LEG_LEN};
use crate::math::*;
use crate::rig::j;
use crate::state::*;
use crate::trace::{Adapter, Call};
use crate::types::*;

// metres and frames at scale 1 (ASSIST)
const MARGIN: f64 = 0.005;
const ACCEL: f64 = 0.002;
const MOST: f64 = 0.25;
const AHEAD: f64 = 10.0;
const HANDS_M: f64 = 0.0015;
const ON: f64 = 0.01;
const CROUCH: [f64; 2] = [0.45, 0.52];
const HANDS: [usize; 2] = [j::LEFT_HAND, j::RIGHT_HAND];
const UPLEG: [usize; 2] = [j::LEFT_UP_LEG, j::RIGHT_UP_LEG];
const POSTURE: [&str; 4] = ["sit", "kneel", "lie", "push"];
const BODY: [&str; 10] = ["idle", "walk", "run", "push", "turn", "sit", "stand", "kneel", "lie", "launch"];

/// Whether the switch is on (the environment's LOWVIS_BALANCE_ASSIST, as the JS reads process.env).
pub fn switched_on() -> Res<bool> {
	Ok(crate::balance_switch().unwrap_or_else(|| std::env::var("LOWVIS_BALANCE_ASSIST").is_ok_and(|v| v == "1")))
}

/// The frames the assist leaves alone, seen before the clip is built: [bool] per frame, or None when it leaves all.
fn blocked_frames(c: &JsVal, ctx: &JsVal) -> Option<Vec<bool>> {
	let ff = jx::num(ctx.get("F"));
	let fu = if ff > 0.0 { ff as usize } else { 0 };
	let bodies = jx::items(c.get("body"));
	let id = c.get("id").clone();
	let idk = match &id {
		JsVal::Str(s) => s.clone(),
		_ => "undefined".into(),
	};
	let mut acts: Vec<JsVal> = jx::items(ctx.get("spec").get(&idk)).into_iter().filter(|a| matches!(a, JsVal::Arr(_))).collect();
	acts.sort_by(|a, b| {
		let d = jx::num(jx::at(a, 0)) - jx::num(jx::at(b, 0));
		if d < 0.0 {
			std::cmp::Ordering::Less
		} else if d > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	});
	if let JsVal::Obj(props) = ctx.get("props") {
		let rides = props.iter().any(|(_, p)| {
			jx::items(p.get("keys")).iter().any(|k| k.get("verb").str() == Some("ride") && (*k.get("of") == id || *k.get("on") == id))
		});
		if rides {
			return None;
		}
	}
	let sig = |b: &JsVal| -> Vec<f64> {
		let p = jx::v3(b.get("p"));
		let mut v = vec![p[0], p[2]];
		v.extend(jx::q4(b.get("q")));
		for ft in jx::items(b.get("feet")) {
			let a = jx::v3(ft.get("a"));
			v.push(a[0]);
			v.push(a[2]);
			v.extend(jx::q4(ft.get("q")));
		}
		v
	};
	let moved: Vec<bool> = bodies
		.iter()
		.enumerate()
		.map(|(f, b)| {
			if f == 0 {
				return false;
			}
			let (a, p) = (sig(b), sig(&bodies[f - 1]));
			a.iter().enumerate().any(|(k, v)| (v - p.get(k).copied().unwrap_or(f64::NAN)).abs() > 1e-9)
		})
		.collect();
	let mut out = vec![false; fu];
	let body: Vec<&JsVal> = acts.iter().filter(|a| BODY.contains(&jx::at(a, 1).str().unwrap_or(""))).collect();
	let span = |out: &mut Vec<bool>, a: f64, b: f64| {
		let mut f = max(0.0, a);
		while f < min(ff, b) {
			if let Some(x) = out.get_mut(f as usize) {
				*x = true;
			}
			f += 1.0;
		}
	};
	let mut last = 0usize;
	for f in 0..fu {
		if moved.get(f).copied().unwrap_or(false) {
			last = f;
		}
		let b = bodies.get(f).cloned().unwrap_or(JsVal::Undef);
		let under = body.iter().rev().find(|a| jx::num(jx::at(a, 0)) <= last as f64);
		if moved.get(f).copied().unwrap_or(false)
			|| moved.get(f + 1).copied().unwrap_or(false)
			|| jx::truthy(b.get("air"))
			|| !b.get("on").is_nullish()
			|| jx::items(b.get("feet")).iter().any(|ft| jx::or(ft.get("floor"), 0.0) > 1e-9)
			|| under.is_some_and(|a| POSTURE.contains(&jx::at(a, 1).str().unwrap_or("")))
		{
			out[f] = true;
		}
	}
	let keys = c.get("keys");
	if let Some(t) = jx::items(keys.get("tilt")).iter().find(|k| jx::items(k.get("to")).iter().any(|v| jx::num(v).abs() > 1e-12)) {
		span(&mut out, jx::num(t.get("f")), ff);
	}
	let free = |to: &JsVal, foot: bool| -> bool {
		if foot {
			to.str() == Some("plant") || (!jx::truthy(to.get("place")) && !jx::truthy(to.get("world")))
		} else {
			to.str() == Some("rest") || matches!(to, JsVal::Arr(_)) || (jx::truthy(to.get("joint")) && !jx::truthy(to.get("of")))
		}
	};
	for (name, foot) in [("L", false), ("R", false), ("elbowL", false), ("elbowR", false), ("footL", true), ("footR", true)] {
		let list = jx::items(keys.get(name));
		for (i, k) in list.iter().enumerate() {
			if !free(k.get("to"), foot) {
				let end = list.get(i + 1).map(|n| jx::on(n.get("f"))).flatten().unwrap_or(ff);
				span(&mut out, jx::num(k.get("f")), end);
			}
		}
	}
	let events = jx::items(c.get("events"));
	let lines = jx::items(c.get("lineEvents"));
	let held: Vec<JsVal> = events.iter().filter(|e| *e.get("holder") == id).cloned().chain(lines.iter().filter(|e| !jx::truthy(e.get("off"))).cloned()).collect();
	for e in held {
		let ef = jx::num(e.get("f"));
		let ends: Vec<f64> = events
			.iter()
			.filter(|x| *x.get("prop") == *e.get("prop") && x.get("holder").is_nullish())
			.chain(lines.iter().filter(|x| *x.get("prop") == *e.get("prop") && jx::truthy(x.get("off"))))
			.map(|x| jx::num(x.get("f")))
			.filter(|f| *f >= ef)
			.collect();
		span(&mut out, ef, if ends.is_empty() { ff } else { min_of(&ends) + 1.0 });
	}
	Some(out)
}

/// The per-body plan, or false (switch off, or every frame left alone).
fn plan_of(c: &JsVal, ctx: &JsVal) -> JsVal {
	if !switched_on().unwrap_or(false) {
		return JsVal::Bool(false);
	}
	let Some(blocked) = blocked_frames(c, ctx) else { return JsVal::Bool(false) };
	if blocked.iter().all(|b| *b) {
		return JsVal::Bool(false);
	}
	let n = blocked.len();
	let mut room = vec![0.0; n];
	let mut next = f64::INFINITY;
	for f in (0..n).rev() {
		if blocked[f] {
			next = f as f64;
		}
		room[f] = if blocked[f] { 0.0 } else { smooth((next - f as f64) / AHEAD) };
	}
	jx::obj(vec![
		("blocked", JsVal::array(blocked.iter().map(|b| JsVal::Bool(*b)).collect())),
		("room", JsVal::array(room.iter().map(|x| jx::n(*x)).collect())),
		("done", jx::obj(vec![("f", jx::n(-1.0)), ("g", jx::n(0.85))])),
		("next", JsVal::Null),
	])
}

/// The height of the lowest corner of foot i's sole in pose P.
fn sole_low(pos: &[V3], quat: &[Q], i: usize, s: f64) -> f64 {
	min_of(&corners_of(pos, quat, i, s).iter().map(|p| p[1]).collect::<Vec<_>>())
}

/// The supports of pose P ([x, z] points) for body state Bn and upper layer U, or None when there are none.
fn supports_of(p: &JsVal, bn: &Bx, u: &JsVal, s: f64) -> Option<Vec<[f64; 2]>> {
	let (pos, quat) = pose_parts(p);
	let mut pts = Vec::new();
	for i in 0..2 {
		let ft = jx::at(u.get("feet"), i);
		let floor = bn.floor(i);
		let corners = corners_of(&pos, &quat, i, s);
		let low = min_of(&corners.iter().map(|p| p[1]).collect::<Vec<_>>());
		let down = if jx::truthy(ft) {
			let fq = jx::q4(ft.get("q"));
			let low_at = |a: V3| a[1] + min_of(&soles()[i].iter().map(|o| q_rotate(fq, *o)[1] * s).collect::<Vec<_>>());
			low <= floor + ON * s && (ft.get("to").is_nullish() || low_at(jx::v3(ft.get("to"))) <= floor + ON * s)
		} else {
			bn.feet.get(i).is_some_and(|f| f.planted)
		};
		if down {
			pts.extend(corners.iter().filter(|p| p[1] <= low + 0.02 * s).map(|p| [p[0], p[2]]));
		}
	}
	for (i, h) in jx::items(u.get("hands")).iter().enumerate() {
		let t = h.get("to");
		if jx::truthy(t) && jx::truthy(h.get("done")) {
			let t = jx::v3(t);
			let ph = pos.get(HANDS.get(i).copied().unwrap_or(usize::MAX)).copied().unwrap_or([f64::NAN; 3]);
			if t[1] <= 0.1 * s && hypot3(ph[0] - t[0], ph[1] - t[1], ph[2] - t[2]) <= ON * s {
				pts.push([t[0], t[2]]);
			}
		}
	}
	if pts.is_empty() {
		None
	} else {
		Some(pts)
	}
}

/// The solve of body c with its pelvis moved by world [dx, dz] on top of U's hip (with `pose`: the solve without it).
fn shifted_solve(bn: &Bx, s: f64, u: &Ux, d: [f64; 2], pose: Option<&JsVal>) -> Res<JsVal> {
	let l = q_rotate(q_y(-bn.yaw), [d[0], 0.0, d[1]]);
	let hip = jx::ov3(u.get("hip")).unwrap_or([0.0; 3]);
	let hands: Option<Vec<Option<Hand>>> = pose.filter(|_| !u.get("hands").is_nullish()).map(|p| {
		let (pos, _) = pose_parts(p);
		u.hands
			.iter()
			.enumerate()
			.map(|(i, h)| {
				h.as_ref().map(|h| {
					let r = &h.raw;
					if jx::truthy(r.get("to")) && !jx::truthy(r.get("done")) && !jx::truthy(r.get("elbow")) {
						let at = jx::p3(pos.get(HANDS.get(i).copied().unwrap_or(usize::MAX)).copied().unwrap_or([f64::NAN; 3]));
						let aimed = (if jx::truthy(r.get("from")) { 1.0 - jx::num(r.get("w")) } else { 0.0 }) + jx::num(r.get("w"));
						h.with(vec![
							("from", at.clone()),
							("to", at),
							("w", jx::n(1.0)),
							("aimed", jx::n(aimed)),
							("line", JsVal::Bool(true)),
							("offset", JsVal::Null),
							("flow", JsVal::Null),
							("lead", JsVal::Null),
							("swing", JsVal::Null),
						])
					} else {
						h.clone()
					}
				})
			})
			.collect()
	});
	let hang: Vec<f64> = match pose {
		None => vec![0.0, 0.0],
		Some(p) => {
			let (pos, quat) = pose_parts(p);
			bn.feet
				.iter()
				.enumerate()
				.map(|(i, ft)| {
					if ft.planted || sole_low(&pos, &quat, i, s) <= ft.floor.unwrap_or(0.0) + ON * s {
						return 0.0;
					}
					let h = pos[UPLEG[i]];
					let lift = jx::num(jx::at(p.get("lift"), i));
					let r = hypot3(ft.a[0] - h[0] - d[0], ft.a[1] + lift - h[1], ft.a[2] - h[2] - d[1]) / (LEG_LEN * s);
					smooth((r - 0.94) / 0.05)
				})
				.collect()
		}
	};
	let body = if hang.iter().any(|x| jx::tn(*x)) {
		let feet = JsVal::array(
			jx::items(bn.v.get("feet"))
				.iter()
				.enumerate()
				.map(|(i, ft)| {
					let w = hang.get(i).copied().unwrap_or(0.0);
					if jx::tn(w) {
						let a = jx::v3(ft.get("a"));
						jx::with(ft, vec![("a", jx::p3([a[0] + d[0] * w, a[1], a[2] + d[1] * w]))])
					} else {
						ft.clone()
					}
				})
				.collect(),
		);
		Bx::from_js(&jx::with(&bn.v, vec![("feet", feet)]))
	} else {
		bn.clone()
	};
	let mut u2 = u.with(vec![("hip", jx::p3([hip[0] + l[0], hip[1], hip[2] + l[2]]))]);
	if let Some(h) = hands {
		u2 = u2.with_hands(h);
		jx::set(&mut u2.v, "hands", JsVal::array(Vec::new()));
	}
	solve_sized_x(&body, &u2, s)
}

/// Centre of mass m of the body (s: its scale) and the load L ({ m, at }) together.
fn with_load(m: V3, l: &JsVal, s: f64) -> V3 {
	if jx::truthy(l.get("m")) {
		let lm = jx::num(l.get("m"));
		let at = jx::v3(l.get("at"));
		let b = BODY_MASS * pow(s, 3.0);
		[0, 1, 2].map(|k| (b * m[k] + lm * at[k]) / (b + lm))
	} else {
		m
	}
}
/// mm: how far centre of mass m lies outside the supports sup (0 inside).
fn outside(m: V3, sup: &[[f64; 2]]) -> Res<f64> {
	Ok(round(hypot(&move_inside(&[m[0], m[2]], sup, 0.0)?) * 1000.0))
}
fn centre(p: &JsVal, s: f64) -> V3 {
	let (pos, quat) = pose_parts(p);
	centre_of(&pos, &quat, s)
}
fn more_get(c: &Char, k: &str) -> Option<JsVal> {
	c.more.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
}
fn more_set(c: &mut Char, k: &str, v: JsVal) {
	match c.more.iter_mut().find(|(n, _)| n == k) {
		Some(slot) => slot.1 = v,
		None => c.more.push((k.to_string(), v)),
	}
}
fn p2(v: [f64; 2]) -> JsVal {
	jx::arr(vec![jx::n(v[0]), jx::n(v[1])])
}
fn v2(v: &JsVal) -> [f64; 2] {
	[jx::num(jx::at(v, 0)), jx::num(jx::at(v, 1))]
}

/// The load character c holds on frame f, or, after it, none while the shift it left eases away; null otherwise.
fn load_of(c: &Char, f: f64) -> (JsVal, bool) {
	if let Some(h) = &c.held {
		if jx::num(h.get("f")) == f && !h.get("f").is_nullish() {
			return (h.clone(), true);
		}
	}
	let lbal = more_get(c, "lbal").unwrap_or(JsVal::Undef);
	let d = if jx::truthy(&lbal) {
		let nx = lbal.get("next");
		if nx.is_nullish() {
			lbal.get("done").clone()
		} else {
			nx.clone()
		}
	} else {
		JsVal::Undef
	};
	if jx::num(d.get("f")) == f - 1.0 && hypot(&v2(d.get("o"))) > 1e-6 {
		return (jx::obj(vec![("m", jx::n(0.0)), ("at", jx::p3([0.0; 3]))]), false);
	}
	(JsVal::Null, false)
}

/// solveSized for body c on frame f, with the balance assist when it is on. ctx: { spec, props, F, pass }.
pub fn balance_solve(c: &mut Char, f: f64, u: &mut Upper, ctx: &JsVal) -> Res<JsVal> {
	let ux = Ux::from_js(&u.to_js());
	let r = balance_solve_x(c, f, &ux, ctx);
	palms_back(u, &ux);
	r
}

fn balance_solve_x(c: &mut Char, f: f64, u: &Ux, ctx: &JsVal) -> Res<JsVal> {
	if c.bal.is_none() && more_get(c, "bal").is_none() {
		match plan_of(&c.to_js(), ctx) {
			JsVal::Bool(b) => c.bal = Some(b),
			plan => more_set(c, "bal", plan),
		}
	}
	let bn = Bx::from_js(&c.body_now.clone().unwrap_or_default().to_js());
	let s = c.s.unwrap_or(f64::NAN);
	let (l, l_held) = load_of(c, f);
	let has_l = jx::truthy(&l);
	// A: the load's state (c.lbal) or the body's plan (c.bal)
	let a0 = if has_l {
		match more_get(c, "lbal") {
			Some(x) if !x.is_nullish() => x,
			_ => jx::obj(vec![("blocked", JsVal::Null), ("room", JsVal::Null), ("done", jx::obj(vec![("f", jx::n(-1.0)), ("g", jx::n(0.85))])), ("next", JsVal::Null)]),
		}
	} else {
		more_get(c, "bal").unwrap_or_else(|| JsVal::Bool(c.bal.unwrap_or(false)))
	};
	if has_l {
		more_set(c, "lbal", a0.clone());
	}
	if !jx::truthy(&a0) {
		return solve_sized_x(&bn, u, s);
	}
	let mut a = a0;
	let mut lv = l;
	let r = run(c, f, u, ctx, &bn, s, &mut a, &mut lv);
	if has_l {
		more_set(c, "lbal", a);
	} else {
		more_set(c, "bal", a);
	}
	if l_held {
		c.held = Some(lv);
	}
	r
}

#[allow(clippy::too_many_arguments)]
fn run(c: &mut Char, f: f64, u: &Ux, ctx: &JsVal, bn: &Bx, s: f64, a: &mut JsVal, l: &mut JsVal) -> Res<JsVal> {
	let next = a.get("next").clone();
	if jx::truthy(&next) && jx::num(next.get("f")) < f {
		jx::set(a, "done", next);
	}
	let blocked = a.get("blocked");
	let off = (jx::truthy(blocked) && jx::truthy(jx::at(blocked, f as usize))) || c.tilt.as_ref().is_some_and(jx::truthy) || !bn.v.get("on").is_nullish();
	let done = a.get("done").clone();
	let last = if jx::truthy(done.get("m")) && jx::num(done.get("f")) == f - 1.0 { Some(done.clone()) } else { None };
	if jx::num(ctx.get("pass")) == 0.0 && !ctx.get("pass").is_nullish() {
		let shift = last.as_ref().map(|x| x.get("shift").clone()).unwrap_or(JsVal::Undef);
		return if !off && jx::truthy(&shift) { shifted_solve(bn, s, u, v2(&shift), None) } else { solve_sized_x(bn, u, s) };
	}
	let pose = solve_sized_x(bn, u, s)?;
	let m = with_load(centre(&pose, s), l, s);
	let hinge = jx::num(pose.get("assist").get("bend")) + jx::or(u.get("bow"), 0.0);
	let was = last.unwrap_or_else(|| jx::obj(vec![("o", p2([0.0, 0.0])), ("v", p2([0.0, 0.0])), ("g", done.get("g").clone()), ("m", jx::p3(m)), ("t", p2([0.0, 0.0]))]));
	let (wo, wv, wt, wg, wm) = (v2(was.get("o")), v2(was.get("v")), v2(was.get("t")), jx::num(was.get("g")), jx::v3(was.get("m")));
	let keep = |a: &mut JsVal, o: [f64; 2], v: [f64; 2], t: [f64; 2], shift: Option<[f64; 2]>, g: f64| {
		jx::set(
			a,
			"next",
			jx::obj(vec![("f", jx::n(f)), ("o", p2(o)), ("v", p2(v)), ("g", jx::n(g)), ("m", jx::p3(m)), ("t", p2(t)), ("shift", shift.map(p2).unwrap_or(JsVal::Null)), ("hinge", jx::n(hinge))]),
		)
	};
	if off {
		keep(a, [0.0, 0.0], [0.0, 0.0], [0.0, 0.0], None, wg);
		return Ok(pose);
	}
	let sup = supports_of(&pose, bn, &u.to_js(), s);
	let tt = 24.0 * sqrt(max(0.3, m[1] / s) / 9.8);
	let travel = jx::truthy(l.get("travel"));
	let raw: [f64; 2] = match &sup {
		Some(sp) if !travel => {
			let r = move_inside(&[m[0], m[2]], sp, MARGIN * s)?;
			[r[0], r[1]]
		}
		_ => [0.0, 0.0],
	};
	let nl = hypot(&raw);
	let rec = jx::truthy(l.get("row")) && sup.is_some() && !travel;
	let whole_l = jx::obj(vec![("m", l.get("all").clone()), ("at", l.get("at").clone())]);
	let push_row = |l: &mut JsVal, v: JsVal| {
		let mut row = l.get("row").clone();
		if let JsVal::Arr(r) = &mut row {
			r.push(v);
		}
		jx::set(l, "row", row);
	};
	if rec {
		let o = outside(with_load(centre(&pose, s), &whole_l, s), sup.as_ref().unwrap())?;
		push_row(l, jx::n(o));
	}
	let rising = !was.get("hinge").is_nullish() && hinge < jx::num(was.get("hinge")) - 0.0005;
	let back = if rising {
		nl
	} else if nl > 0.0 {
		max(0.0, ((m[0] - wm[0]) * raw[0] + (m[2] - wm[2]) * raw[1]) / nl * tt)
	} else {
		0.0
	};
	let mut t = if nl > back { [raw[0] * (nl - back) / nl / wg, raw[1] * (nl - back) / nl / wg] } else { [0.0, 0.0] };
	let tl = hypot(&t);
	if tl > MOST * s {
		t = [t[0] * MOST * s / tl, t[1] * MOST * s / tl];
	}
	let e = [t[0] - wo[0], t[1] - wo[1]];
	let el = hypot(&e);
	let amax = ACCEL * s;
	let sp = min(sqrt(2.0 * amax * el) * 0.85, 0.5 * el);
	let want = [0, 1].map(|n| t[n] - wt[n] + (if el > 1e-12 { e[n] / el * sp } else { 0.0 }));
	let dv = [want[0] - wv[0], want[1] - wv[1]];
	let dl = hypot(&dv);
	let k = if dl > amax { amax / dl } else { 1.0 };
	let v = [wv[0] + dv[0] * k, wv[1] + dv[1] * k];
	let o = [wo[0] + v[0], wo[1] + v[1]];
	let (pos, _) = pose_parts(&pose);
	let mut fl = vec![0.0];
	fl.extend(bn.feet.iter().map(|ft| ft.floor.unwrap_or(0.0)));
	let h = pos[j::HIPS][1] - max_of(&fl);
	let crouch = smooth((h / s - CROUCH[0]) / (CROUCH[1] - CROUCH[0]));
	let room = a.get("room");
	let part = (if jx::truthy(room) { jx::num(jx::at(room, f as usize)) } else { free_of(jx::num(pose.get("assist").get("bend"))) }) * crouch;
	let by = |w: f64| [o[0] * w, o[1] * w];
	if hypot(&o) * part < 1e-6 * s {
		keep(a, o, v, t, None, wg);
		if rec {
			let lastv = jx::items(l.get("row")).last().cloned().unwrap_or(JsVal::Undef);
			push_row(l, lastv);
		}
		return Ok(pose);
	}
	let hands_js = jx::items(u.get("hands"));
	let miss = |p: &JsVal| -> Vec<f64> {
		let (pp, _) = pose_parts(p);
		hands_js
			.iter()
			.enumerate()
			.map(|(i, hd)| {
				if jx::truthy(hd.get("to")) {
					let to = jx::v3(hd.get("to"));
					let ofs = hd.get("offset");
					let at = pp.get(HANDS.get(i).copied().unwrap_or(usize::MAX)).copied().unwrap_or([f64::NAN; 3]);
					let x: Vec<f64> = (0..3).map(|n| at[n] - to[n] - (if ofs.is_nullish() { 0.0 } else { jx::or(jx::at(ofs, n), 0.0) })).collect();
					hypot(&x)
				} else {
					0.0
				}
			})
			.collect()
	};
	let base = miss(&pose);
	let ok = |p: &JsVal| miss(p).iter().enumerate().all(|(i, d)| *d <= base[i] + HANDS_M * s);
	let mut w = part;
	let mut out = shifted_solve(bn, s, u, by(w), Some(&pose))?;
	if !ok(&out) {
		let (mut lo, mut hi) = (0.0, w);
		for _ in 0..8 {
			let mid = (lo + hi) / 2.0;
			if ok(&shifted_solve(bn, s, u, by(mid), Some(&pose))?) {
				lo = mid;
			} else {
				hi = mid;
			}
		}
		w = lo;
		out = if w > 0.0 { shifted_solve(bn, s, u, by(w), Some(&pose))? } else { pose.clone() };
	}
	let ol = hypot(&o) * w;
	let m1 = with_load(centre(&out, s), l, s);
	let gain = if ol > 0.003 * s { clamp(((m1[0] - m[0]) * o[0] + (m1[2] - m[2]) * o[1]) * w / (ol * ol), 0.4, 1.2) } else { wg };
	keep(a, o, v, t, if w > 0.0 { Some(by(w)) } else { None }, 0.7 * wg + 0.3 * gain);
	if rec {
		let x = outside(with_load(centre(&out, s), &whole_l, s), sup.as_ref().unwrap())?;
		push_row(l, jx::n(x));
	}
	let _ = c;
	Ok(out)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("balanceSolve", |call: &mut Call| {
		let mut c: Char = call.arg(0);
		let f: f64 = call.arg(1);
		let mut u: Upper = call.arg(2);
		let ctx: JsVal = call.arg(3);
		let result_ = balance_solve(&mut c, f, &mut u, &ctx);
		call.put(0, &c);
		call.done(result_)
	})]
}
