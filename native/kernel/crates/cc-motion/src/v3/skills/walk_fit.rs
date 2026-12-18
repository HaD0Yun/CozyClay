//! Port of `src/motion3/skills/walk-fit.js`. walkTo's fit (C21): to with steps walks where the steps walk, so the steps
//! are fitted to end at to in a natural gait for the rig (basic.rs walk_to calls fit_to when correct.js fitWalks asks),
//! or the walk is refused.
//!
//! A natural gait for the rig (fit_to): a step STEP of the leg (hip to ankle: 0.25..0.7 m on the Y Bot), the first of a
//! two-step walk FIRST of it, CADENCE steps a second, and the step over the cadence within RATIO of WALK_RATIO legs x s:
//! a person's walk ratio (about 6.5 mm per step a minute, 0.39 m x s on a 0.83 m leg) holds from a slow walk to a brisk
//! one, so longer steps come with quicker ones.
//!
//! A walk whose to lies within CLEAR legs of a body ahead of it (inside it, or its nearest point within 60 deg of the way
//! the walk goes) stops before the body instead: a low body (top under LOW legs: a box on the floor, a crate) CLEAR from
//! its near side, the feet's midpoint to its footprint, room to bend over it; a higher one (a table, a counter, a wall)
//! where the standing body (stance.rs) clears it by GAP. A body taller than HEAD m at its foot (a shelf overhead), lower
//! than SUPPORT (a mat), carried during the walk or sat on next is not in the way.
use super::host::Ctx;
use super::stance::stand_clearance;
use crate::v3::val::{fields, finite, m3, num, num_text, text, vec3};
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{len, sub};
use cc_pose::m::motion3_compiler_skeleton::Skeleton;

const STEP: [f64; 2] = [0.3, 0.85];
const FIRST: [f64; 2] = [0.18, 0.85];
const CADENCE: [f64; 2] = [1.0, 1.8];
const WALK_RATIO: f64 = 0.47;
const RATIO: [f64; 2] = [0.7, 1.4];
const CHANGE: f64 = 0.1;
const HEADING_TOL: f64 = 20.0;
pub const REACH_TOL: f64 = 0.1;
const CLEAR: f64 = 0.5;
const SUPPORT: f64 = 0.12;
const HEAD: f64 = 1.7;
const LOW: f64 = 0.65;
const GAP: f64 = 0.05;

fn ahead_cos() -> f64 {
	m::cos(m::PI / 3.0)
}

/// `walkEndAt(keys)`: the feet's midpoint [x, z] once the walk's keys have played out.
pub fn walk_end_at(ctx: &Ctx, keys: &[Value]) -> [f64; 2] {
	let st = ctx.host.state_at(keys, f64::INFINITY);
	let (l, r) = (vec3(st.get("foot_l")).unwrap_or([f64::NAN; 3]), vec3(st.get("foot_r")).unwrap_or([f64::NAN; 3]));
	[(l[0] + r[0]) / 2.0, (l[2] + r[2]) / 2.0]
}

/// `r2(v)`.
pub fn r2(v: f64) -> f64 {
	m::round(v * 100.0) / 100.0
}
/// `xzText(p)`.
pub fn xz_text(p: &[f64]) -> String {
	format!("[{}]", p.iter().map(|v| num_text(r2(*v))).collect::<Vec<_>>().join(", "))
}

fn leg_of(sk: &Skeleton) -> f64 {
	let p = |n: &str| sk.idx(n).map(|i| sk.rest_world_pos[i]).unwrap_or([f64::NAN; 3]);
	len(sub(p("LeftLeg"), p("LeftUpLeg"))) + len(sub(p("LeftFoot"), p("LeftLeg")))
}

fn add_unique(ids: &mut Vec<String>, id: String) {
	if !ids.contains(&id) {
		ids.push(id);
	}
}

/// The bodies a walk may end against, as the still scene has them: what a hand carries during the walk (spec.objects
/// with a grab before its end, not released before it starts), the seat a later sitInSeat sits on, its back, the car,
/// and every part of their groups.
fn passable(ctx: &Ctx, end: f64) -> Vec<String> {
	let mut ids = Vec::new();
	let add = |ids: &mut Vec<String>, id: &str| {
		let top = ctx.object(id).and_then(|o| o.get("ancestors")).and_then(Value::as_arr).and_then(|a| a.last()).and_then(Value::as_str).unwrap_or(id).to_string();
		for part in ctx.host.parts_of(ctx.scene, &top) {
			add_unique(ids, part);
		}
	};
	for (j, u) in ctx.uses.iter().enumerate() {
		if j == ctx.index || !(num(u.get("f0")).unwrap_or(f64::NAN) >= ctx.f0) || u.get("skill").and_then(Value::as_str) != Some("sitInSeat") {
			continue;
		}
		for k in ["seat", "seatBack", "car"] {
			if let Some(id) = u.get("args").and_then(|a| a.get(k)).and_then(Value::as_str) {
				add(&mut ids, id);
			}
		}
	}
	for (id, o) in fields(Some(&ctx.objects)) {
		let grab = num(o.get("grab"));
		let released_before = num(o.get("release")).is_some_and(|r| r < ctx.f0);
		if finite(o.get("grab")) && grab.unwrap() <= end && !released_before {
			for part in ctx.host.parts_of(ctx.scene, id) {
				add_unique(&mut ids, part);
			}
		}
	}
	ids
}

/// The feet's midpoint p = [x, z] to body o's footprint: (distance, the nearest point).
fn footprint(o: &Value, p: [f64; 2]) -> (f64, [f64; 2]) {
	let c = m3(o.get("R")).unwrap_or([[f64::NAN; 3]; 3]);
	let pos = vec3(o.get("pos")).unwrap_or([f64::NAN; 3]);
	let half = vec3(o.get("half")).unwrap_or([f64::NAN; 3]);
	let (dx, dz) = (p[0] - pos[0], p[1] - pos[2]);
	let lx = c[0][0] * dx + c[2][0] * dz;
	let lz = c[0][2] * dx + c[2][2] * dz;
	let qx = (-half[0]).max(half[0].min(lx));
	let qz = (-half[2]).max(half[2].min(lz));
	let q = [pos[0] + c[0][0] * qx + c[0][2] * qz, pos[2] + c[2][0] * qx + c[2][2] * qz];
	(m::hypot(p[0] - q[0], p[1] - q[1]), q)
}

/// clearStop's answer: where the walk stops, the body it stops before and the gap to it.
#[derive(Clone, Debug)]
pub struct Stop {
	pub t: f64,
	pub at: [f64; 2],
	pub near: String,
	pub gap: f64,
}

/// The point of the approach from c0 (unit u) where a walk toward a to (at d) stops clear of the bodies ahead, or None.
fn clear_stop(ctx: &Ctx, c0: [f64; 2], u: [f64; 2], d: f64, skip: &[String], clear: f64, h: f64) -> Option<Stop> {
	let to = [c0[0] + u[0] * d, c0[1] + u[1] * d];
	let leg = leg_of(ctx.sk);
	struct B<'v> {
		id: &'v str,
		o: &'v Value,
		dist: f64,
		low: bool,
	}
	let objects = fields(ctx.scene.get("objects"));
	let mut ahead: Vec<B> = objects
		.iter()
		.filter_map(|(id, o)| {
			if skip.contains(id) {
				return None;
			}
			let (Some(half), Some(pos), Some(r)) = (vec3(o.get("half")), vec3(o.get("pos")), m3(o.get("R"))) else { return None };
			let top = pos[1] + 2.0 * half[1] * r[1][1];
			if !(pos[1] < HEAD && top > SUPPORT) {
				return None;
			}
			let (dist, q) = footprint(o, to);
			let keep = dist < clear && (dist < 1e-6 || ((q[0] - to[0]) * u[0] + (q[1] - to[1]) * u[1]) >= ahead_cos() * dist);
			keep.then_some(B { id, o, dist, low: top < LOW * leg })
		})
		.collect();
	if ahead.is_empty() {
		return None;
	}
	ahead.sort_by(|a, b| a.dist.partial_cmp(&b.dist).unwrap_or(std::cmp::Ordering::Equal));
	let at = |s: f64| [c0[0] + u[0] * s, c0[1] + u[1] * s];
	let high: Vec<String> = objects.iter().map(|(id, _)| id.clone()).filter(|id| !ahead.iter().any(|b| b.id == id && !b.low)).collect();
	let any_high = ahead.iter().any(|b| !b.low);
	let blocked = |s: f64| ahead.iter().any(|b| b.low && footprint(b.o, at(s)).0 < clear) || (any_high && stand_clearance(ctx.host, ctx.sk, ctx.scene, at(s), h, &high) < GAP);
	if !blocked(d) {
		return None;
	}
	let mut t = d;
	while t > 0.0 && blocked(t) {
		t -= 0.01;
	}
	(t > REACH_TOL).then(|| Stop { t, at: at(t), near: ahead[0].id.to_string(), gap: footprint(ahead[0].o, at(t)).0 })
}

fn is_own_key(k: &Value) -> bool {
	k.get("src").and_then(Value::as_str).unwrap_or("").starts_with("keys[")
}

/// The last frame a walk whose stepping ends at `from` may end at: the first later frame another skill starts at, a key
/// of the spec (or an object key, grab or release: fit.busy) after its stepping, or the take's last frame (fit.last).
fn room_after(ctx: &Ctx, from: f64) -> f64 {
	let fit = ctx.fit.expect("walkTo's fit").borrow();
	let mut out = fit.last.unwrap_or(f64::INFINITY);
	for (j, x) in ctx.uses.iter().enumerate() {
		if j != ctx.index && num(x.get("f0")).is_some_and(|f| f > ctx.f0) {
			out = out.min(num(x.get("f0")).unwrap());
		}
	}
	for k in &ctx.keys {
		let f = num(k.get("f")).unwrap_or(f64::NAN);
		if f > from && is_own_key(k) {
			out = out.min(f);
		}
	}
	for f in &fit.busy {
		if *f > from {
			out = out.min(*f);
		}
	}
	out
}

fn n(gen: &Value, k: &str, dflt: f64) -> f64 {
	match gen.get(k) {
		None | Some(Value::Null) => dflt,
		Some(v) => v.as_f64().unwrap_or(f64::NAN),
	}
}

/// fitTo's answer: the fitted gen and, when it changed the args, { args, note }.
pub struct Fitted {
	pub gen: Value,
	pub adjust: Option<Value>,
}

/// `fitTo(ctx, gen, c0, d, bearing)`: to with steps (C21): the steps walk where they walk, and to only turns the heading,
/// so a walk with both is fitted when ctx.fit asks, in a natural gait (see the head of this file); else a line in
/// fit.refusals with what the walk would do and needs.
pub fn fit_to(ctx: &Ctx, gen: Value, c0: [f64; 2], d: f64, bearing: f64) -> Result<Fitted, String> {
	let args = &ctx.args;
	let steps = n(&gen, "steps", f64::NAN);
	let h = match args.get("heading") {
		Some(Value::Arr(a)) => a.get(1).cloned(),
		other => other.cloned(),
	};
	let off = match &h {
		None => 0.0,
		Some(h) => (libm::fmod(libm::fmod(h.as_f64().unwrap_or(f64::NAN) - bearing, 360.0) + 540.0, 360.0) - 180.0).abs(),
	};
	let fit = ctx.fit.expect("walkTo's fit");
	if off > HEADING_TOL {
		fit.borrow_mut().refusals.push(format!(
			"{}: heading {} points {} deg away from to {} (it lies at heading {}), so the walk would not go there; with to the walk turns toward it by itself: leave heading out, or give heading without to to walk that way",
			ctx.tag,
			text(h.as_ref()),
			num_text(m::round(off)),
			xz_text(&crate::v3::val::nums(args.get("to"))),
			num_text(m::round(bearing))
		));
		return Ok(Fitted { gen, adjust: None });
	}
	let (period, swing, was, first) = (n(&gen, "period", 20.0), n(&gen, "swing", 14.0), n(&gen, "step", 0.5), n(&gen, "firstStep", 0.4));
	if args.get("steps").is_none() || args.get("arrive").is_some() || !(steps >= 2.0) || ![steps, period, swing, was, first].iter().all(|x| x.is_finite()) {
		return Ok(Fitted { gen, adjust: None });
	}
	let u = [m::sin(bearing * m::PI / 180.0), m::cos(bearing * m::PI / 180.0)];
	let no_stop = fit.borrow().no_stop.as_ref().is_some_and(|s| s.contains(&ctx.index));
	let stop = if no_stop { None } else { clear_stop(ctx, c0, u, d, &passable(ctx, ctx.f0 + 16.0 + steps * period + 18.0), CLEAR * leg_of(ctx.sk), bearing) };
	let mut r = match &stop {
		Some(stop) => Some(fit_steps(ctx, &gen, c0, u, stop.t, Some(stop))?),
		None => None,
	};
	if let Some(Steps::Fitted(..)) = r {
		if let Some(s) = fit.borrow_mut().stopped.as_mut() {
			if !s.contains(&ctx.index) {
				s.push(ctx.index);
			}
		}
	}
	if !matches!(r, Some(Steps::Fitted(..))) {
		r = Some(fit_steps(ctx, &gen, c0, u, d, None)?);
	}
	match r.unwrap() {
		Steps::Refused(gen, why) => {
			fit.borrow_mut().refusals.push(why);
			Ok(Fitted { gen, adjust: None })
		}
		Steps::Fitted(gen, adjust) => Ok(Fitted { gen, adjust }),
	}
}

/// fitSteps' answer: { gen, adjust? } or { gen, refuse }.
enum Steps {
	Fitted(Value, Option<Value>),
	Refused(Value, String),
}

#[derive(Clone, Debug)]
struct Cand {
	n: f64,
	p: f64,
	name: &'static str,
	value: f64,
	ratio: f64,
	ok: bool,
}

/// `fitSteps(ctx, gen, c0, u, d, stop)`: fitTo's stride, step count and cadence for a walk ending d along u from c0
/// (stop: the clear point it ends at).
fn fit_steps(ctx: &Ctx, gen: &Value, c0: [f64; 2], u: [f64; 2], d: f64, stop: Option<&Stop>) -> Result<Steps, String> {
	let args = &ctx.args;
	let tag = &ctx.tag;
	let sk = ctx.sk;
	let steps = n(gen, "steps", f64::NAN);
	let (period, swing, was, first) = (n(gen, "period", 20.0), n(gen, "swing", 14.0), n(gen, "step", 0.5), n(gen, "firstStep", 0.4));
	let to = crate::v3::val::nums(args.get("to"));
	let target = match stop {
		Some(s) => format!("{}, {} m before {} (to {} is against it)", xz_text(&s.at), num_text(r2(s.gap)), s.near, xz_text(&to)),
		None => format!("to {}", xz_text(&to)),
	};
	let reach = |g: &Value| -> Result<([f64; 2], f64), String> {
		let keys = ctx.host.walk(g, &ctx.keys, sk, tag)?;
		let e = walk_end_at(ctx, &keys);
		Ok((e, (e[0] - c0[0]) * u[0] + (e[1] - c0[1]) * u[1]))
	};
	let (end, along) = reach(gen)?;
	if (d - along).abs() <= REACH_TOL {
		return Ok(Steps::Fitted(gen.clone(), None));
	}
	let fps = ctx.fps;
	let leg = leg_of(sk);
	let nat = WALK_RATIO * leg;
	let span = steps * period;
	let band = |k: f64| (if k >= 3.0 { STEP } else { FIRST }).map(|x| r2(x * leg));
	let p_lo = m::ceil(fps / CADENCE[1]);
	let p_hi = m::floor(fps / CADENCE[0]);
	let fit = ctx.fit.expect("walkTo's fit");
	let stretch = fit.borrow().stretch
		&& !ctx.uses.iter().enumerate().any(|(j, x)| j != ctx.index && num(x.get("f0")).is_some_and(|f| f > ctx.f0))
		&& !ctx.keys.iter().any(|k| num(k.get("f")).is_some_and(|f| f > ctx.f0) && is_own_key(k));
	// n steps: the period (its own, or the one that keeps the stepping time), the stride that ends them at to, whether they
	// stay in their bands
	let rest = along - first - (steps - 2.0) * was;
	let share = if args.get("firstStep").is_none() { first / was } else { 0.0 };
	// `share ? ... : ...`: a share that is a number other than 0
	let share_t = share != 0.0 && !share.is_nan();
	let in_band = |x: f64, b: [f64; 2]| x >= b[0] && x <= b[1];
	let at = |k: f64, p_at: Option<f64>| {
		let p = p_at.unwrap_or_else(|| if stretch || k == steps { period } else { p_hi.max(period).min(m::floor(span / k)) });
		let name = if k >= 3.0 { "step" } else { "firstStep" };
		let value = if k >= 3.0 { (d - rest - (if share_t { 0.0 } else { first })) / (share + k - 2.0) } else { d - rest };
		let lead = if k >= 3.0 && share_t { share * value } else { first };
		let ratio = value * p / fps / nat;
		let ok = in_band(value, band(k)) && in_band(lead, band(2.0)) && (p == period || in_band(p, [p_lo, p_hi]));
		Cand { n: k, p, name, value, ratio, ok }
	};
	let own = at(steps, None);
	let most = 60f64.min(m::ceil(d / band(3.0)[0]) + 2.0);
	let mut pick = if own.ok && own.ratio >= RATIO[0] && own.ratio <= RATIO[1] { Some(own.clone()) } else { None };
	let mut short: Option<f64> = None;
	// nearest the walk ratio, a step count further from the one asked costing CHANGE of it a step
	let cost = |c: &Cand| m::log(c.ratio).abs() + CHANGE * (c.n - steps).abs();
	let nearest = |list: Vec<Cand>| -> Option<Cand> {
		let mut ok: Vec<Cand> = list.into_iter().filter(|c| c.ok).collect();
		ok.sort_by(|a, b| {
			let d = cost(a) - cost(b);
			let d = if d != 0.0 && !d.is_nan() { d } else { a.n - b.n };
			d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
		});
		ok.into_iter().next()
	};
	let counts: Vec<f64> = (2..=(most.max(1.0) as i64)).map(|i| i as f64).collect();
	if pick.is_none() {
		pick = nearest(counts.iter().map(|k| at(*k, None)).collect());
	}
	if pick.is_none() && !stretch {
		// more steps, ending later into frames nothing uses: the walk's own period, or the slowest natural one that ends in time
		let room = room_after(ctx, ctx.f0 + 16.0 + span);
		pick = nearest(counts.iter().filter(|k| **k > steps).map(|k| at(*k, Some(period.min(m::floor((room - ctx.f0 - 34.0) / k))))).filter(|c| c.p >= p_lo && c.n * c.p > span).collect());
	}
	if pick.is_none() {
		// the walk's own steps at its band's edge, when they end within REACH_TOL of to
		let [lo, hi] = band(steps);
		let value = hi.min(lo.max(own.value));
		let ratio = value * period / fps / nat;
		let lead = if steps >= 3.0 && share_t { share * value } else { first };
		let mut g = gen.clone();
		g.set(own.name, Value::Num(r2(value)));
		if steps >= 3.0 && share_t {
			g.set("firstStep", Value::Num(r2(lead)));
		}
		let left = if ratio >= RATIO[0] && ratio <= RATIO[1] && lead >= band(2.0)[0] && lead <= band(2.0)[1] { d - reach(&g)?.1 } else { f64::INFINITY };
		if left.abs() <= REACH_TOL {
			pick = Some(Cand { value: r2(value), ratio, ..own.clone() });
			short = Some(left);
		}
	}
	let [s_lo, s_hi] = band(3.0);
	let gait = format!(
		"a natural gait (step {}..{} m, {}..{} steps a second: period {}..{} at {} fps",
		num_text(s_lo),
		num_text(s_hi),
		num_text(CADENCE[0]),
		num_text(CADENCE[1]),
		num_text(p_lo),
		num_text(p_hi),
		num_text(fps)
	);
	let place = match stop {
		Some(s) => format!("the point {} clear of {} before to {}", xz_text(&s.at), s.near, xz_text(&to)),
		None => format!("to {}", xz_text(&to)),
	};
	let miss = format!("{} m {} {} ({} m away)", num_text(r2((d - along).abs())), if along < d { "short of" } else { "past" }, place, num_text(r2(d)));
	let Some(pick) = pick else {
		// short: the fewest steps at the longest natural step, at the quickest natural cadence
		let k = 2.0 + m::ceil((d - rest - first) / s_hi - 1e-9);
		let e = ctx.f0 + 16.0 + k * p_lo + 18.0;
		let tail = if along < d {
			format!(
				"in {gait}) that takes {} steps and {} frames of stepping or more (the walk would end at f{} or later, not f{}): leave steps{} out (walkTo picks the count), or give steps: {} and room for the walk before what follows",
				num_text(k),
				num_text(k * p_lo),
				num_text(e),
				num_text(ctx.f0 + 16.0 + span + 18.0),
				if args.get("step").is_none() { "" } else { " and step" },
				num_text(k)
			)
		} else {
			"no natural step count ends there: leave steps out (walkTo picks the count)".to_string()
		};
		return Ok(Steps::Refused(
			gen.clone(),
			format!("{tag}: steps {} at period {} ({} frames of stepping) walk {} m and end at {}, {miss}; {tail}", num_text(steps), num_text(period), num_text(span), num_text(r2(along)), xz_text(&end)),
		));
	};
	let timed: Option<(f64, f64)> = if pick.p == period { None } else { Some((pick.p, 2f64.max((pick.p - 1.0).min(m::round(swing * pick.p / period))))) };
	let lead = pick.n >= 3.0 && share > 0.0;
	let strides = |g: &mut Value, v: f64| {
		g.set(pick.name, Value::Num(r2(v)));
		if lead {
			g.set("firstStep", Value::Num(r2(share * v)));
		}
	};
	let mut fitted = gen.clone();
	fitted.set("steps", Value::Num(pick.n));
	if let Some((p, s)) = timed {
		fitted.set("period", Value::Num(p));
		fitted.set("swing", Value::Num(s));
	}
	strides(&mut fitted, pick.value);
	let left = match short {
		Some(s) => s,
		None => d - reach(&fitted)?.1,
	};
	if short.is_none() && left.abs() > 0.02 {
		strides(&mut fitted, pick.value + left / (if pick.n >= 3.0 { share + pick.n - 2.0 } else { 1.0 }));
	}
	let v = num(fitted.get(pick.name)).unwrap_or(f64::NAN);
	let dflt = if pick.name == "step" { was } else { first };
	let e0 = ctx.f0 + 16.0 + span + 18.0;
	let e1 = ctx.f0 + 16.0 + pick.n * pick.p + 18.0;
	let fitted_first = num(fitted.get("firstStep"));
	let mut changes = Vec::new();
	if pick.n != steps {
		changes.push(format!("steps {} -> {}", num_text(steps), num_text(pick.n)));
	}
	if let Some((p, s)) = timed {
		if p != 0.0 {
			changes.push(format!("period {} -> {} (swing {} -> {})", num_text(period), num_text(p), num_text(swing), num_text(s)));
		}
	}
	changes.push(format!("{} {} -> {} m", pick.name, num_text(dflt), num_text(v)));
	if lead && fitted_first != Some(first) {
		changes.push(format!("firstStep {} -> {} m", num_text(first), text(fitted.get("firstStep"))));
	}
	let changes = changes.join(", ");
	let when = if e1 == e0 {
		String::new()
	} else {
		format!(
			"; it ends f{}, not f{} ({})",
			num_text(e1),
			num_text(e0),
			if stretch {
				"nothing follows it".to_string()
			} else if e1 > e0 {
				format!("nothing uses f{}-f{}", num_text(e0 + 1.0), num_text(e1))
			} else {
				format!("the pose holds to f{}", num_text(e0))
			}
		)
	};
	let needs = format!("steps {} would need a {} of {} m at {} steps a second", num_text(steps), own.name, num_text(r2(own.value)), num_text(r2(fps / period)));
	let timed_period = timed.is_some_and(|(p, _)| p != 0.0);
	let why = if short.is_some() {
		format!(" ({gait}; {needs})")
	} else if pick.n == steps && !timed_period {
		format!(" (at {} {} they walk {} of {} m)", pick.name, num_text(dflt), num_text(r2(along)), num_text(r2(d)))
	} else {
		format!(" in {gait}; {needs}){when}")
	};
	let ends = match short {
		None => format!("end at {target}"),
		Some(s) => format!("end {} m {} {target}, the {} natural step", num_text(r2(s.abs())), if s > 0.0 { "short of" } else { "past" }, if s > 0.0 { "longest" } else { "shortest" }),
	};
	let mut adjust_args = Value::Obj(Vec::new());
	if pick.n != steps {
		adjust_args.set("steps", Value::Num(pick.n));
	}
	if let Some((p, s)) = timed {
		adjust_args.set("period", Value::Num(p));
		adjust_args.set("swing", Value::Num(s));
	}
	adjust_args.set(pick.name, Value::Num(v));
	if lead && fitted_first != Some(first) {
		adjust_args.set("firstStep", fitted.get("firstStep").cloned().unwrap_or(Value::Null));
	}
	let adjust = Value::obj(vec![("args", adjust_args), ("note", Value::str(format!("{tag}: {changes}, so steps {} {ends}{why}", num_text(pick.n))))]);
	Ok(Steps::Fitted(fitted, Some(adjust)))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn texts_and_footprints() {
		assert_eq!(xz_text(&[0.123, 2.0]), "[0.12, 2]");
		let o = cc_doc::json::parse(r#"{"pos":[1,0,0],"R":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.5,0.5,0.5]}"#).unwrap();
		let (d, q) = footprint(&o, [3.0, 0.0]);
		assert_eq!((d, q), (1.5, [1.5, 0.0]));
		assert_eq!(footprint(&o, [1.2, 0.1]).0, 0.0);
	}
}
