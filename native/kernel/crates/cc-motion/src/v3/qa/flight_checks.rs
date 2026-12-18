//! qa/flight-checks.js: flight physics QA (#1124): what gravity and the conservation of angular momentum say about a body.
//!   DROP  supported (not in an air run), the hips accelerate down faster than DROP_LIMIT g for 2 frames or more, going
//!         down or up. A support can only push: a faster drop is a keyed fall the support should have slowed, and a rise
//!         that stops faster than 1 g is a body the support would have had to pull down. value = the downward
//!         acceleration in g. A body turning over (the hips' up axis tilts more than OVER deg in one go, TURNING deg a
//!         frame or more) swings its hips round what carries it, so DROP leaves those frames.
//!   SPIN  in a free span of an air run the angular momentum about the centre of mass (inertia.js) must stay what the
//!         body left the ground with, read on the frames whose central difference stays in the air. value = how far it
//!         drifts at that frame from the run's mean along the mean's axis u, as a share of the larger of |mean| and
//!         I_u * SPIN_OMEGA; SPIN_TOL is the share allowed.
//!   POP   on a moved flight's push-off and impact frames stands where it read before the flight fixes, and one they
//!         added only over POP_HARD (contactPops, qa/index.js).
use super::blocking::POP_HARD;
use super::checks::limits_with;
use super::explain::{gi, gs, Ctx};
use super::host::*;
use crate::math as jm;
use cc_doc::Value;

/// DROP: the hips' downward acceleration (g) a supported body may reach.
pub const DROP_LIMIT: f64 = 1.1;
/// SPIN: the share of the run's mean angular momentum one air frame may drift from it.
pub const SPIN_TOL: f64 = 0.2;
/// fix/spin.js: degrees a flight's keyed root turns from takeoff to landing, at least, for a turn to re-time.
pub const MIN_TURN: f64 = 30.0;
/// SPIN: rad/s (two turns a second): a drift is measured against at least the momentum I_u * SPIN_OMEGA.
const SPIN_OMEGA: f64 = 4.0 * jm::PI;
/// FLOAT and SPIN read air runs of MIN_RUN frames or more; the flight fixes from MIN_FLIGHT.
pub const MIN_RUN: usize = 4;
pub const MIN_FLIGHT: usize = 3;
/// DROP: a body whose hips' up axis tilts more than OVER deg in one go, TURNING deg a frame or more, is turning over.
const OVER: f64 = 180.0;
const TURNING: f64 = 2.0;
/// A hand still in the world moves less than this (m) over two frames: it is planted on something.
const STILL: f64 = 0.01;

/// True when anchor `name` can carry the body at absolute frame f: a world point, another character, or a scene
/// object this body does not take along.
fn anchor_carries(out: &dyn Out, name: &str, f: i64) -> bool {
	let spec = out.spec();
	let a = get(get(spec, "anchors"), name);
	match s(get(a, "kind")) {
		Some("world") | Some("person") => true,
		Some("object") => {
			let obj = super::goals::vstr(get(a, "object"));
			!out.is_follow(get(get(spec, "objects"), &out.mover_of(&obj))) && out.hand_of(&obj, f).is_none()
		}
		_ => false,
	}
}

/// True when a hand carries the body at frame index i: on its IK, its target held on a carrying anchor, or (off its
/// anchors) still in the world.
fn pinned(out: &dyn Out, i: usize) -> bool {
	let c = &out.frames()[i].c;
	let f = i as i64 + out.f0();
	let n = out.frames().len() as i64 + out.f0();
	["l", "r"].iter().any(|k| {
		if !num(get(c, &format!("armw_{k}"))).is_some_and(|w| w >= 0.5) {
			return false;
		}
		let (mut on, mut carrying) = (0.0, 0.0);
		let end = format!("_{k}");
		for (ch, v) in entries(c) {
			let Some(v) = num(v) else { continue };
			if !ch.starts_with("w_") || !ch.ends_with(&end) {
				continue;
			}
			on += v;
			let name = if ch.len() >= 4 { &ch[2..ch.len() - 2] } else { "" };
			if anchor_carries(out, name, f) {
				carrying += v;
			}
		}
		if carrying >= 0.5 {
			return true;
		}
		// the hand follows an anchor that rides the body: whatever its unused world target does says nothing
		if on >= 0.5 {
			return false;
		}
		let Some(h) = out.baked(&format!("hand_{k}")) else { return false };
		let p = h.get(jm::max(0.0, (f - 1) as f64) as usize).and_then(v3);
		let q = h.get(jm::min((n - 1) as f64, (f + 1) as f64) as usize).and_then(v3);
		matches!((p, q), (Some(p), Some(q)) if jm::hypot3(q[0] - p[0], q[1] - p[1], q[2] - p[2]) < STILL)
	})
}

/// min frames or more: a walk's one-frame lift is no flight.
fn long_runs(runs: &[(usize, usize)], min: usize) -> Vec<(usize, usize)> {
	runs.iter().copied().filter(|(a, b)| b + 1 >= a + min).collect()
}

/// The air runs retime leaves alone (fix/retime.js): MIN_FLIGHT frames or more whose hips fall, or under MIN_RUN.
pub fn falling_runs(out: &dyn Out, runs: &[(usize, usize)]) -> Vec<(usize, usize)> {
	long_runs(runs, MIN_FLIGHT).into_iter().filter(|(a, b)| b - a + 1 < MIN_RUN || out.missing_fall(*a as i64, *b as i64) <= out.float_limit()).collect()
}

/// The spans of air runs `runs` no hand carries the body in, min frames or more.
fn free_spans(out: &dyn Out, runs: &[(usize, usize)], min: usize) -> Vec<(usize, usize)> {
	let mut keep = Vec::new();
	let mut add = |a: i64, b: i64| {
		if b - a + 1 >= min as i64 {
			keep.push((a as usize, b as usize));
		}
	};
	for (a, b) in long_runs(runs, min) {
		let mut from = a as i64;
		for i in a..=b {
			if pinned(out, i) {
				add(from, i as i64 - 1);
				from = i as i64 + 1;
			}
		}
		add(from, b as i64);
	}
	keep
}

/// The flights in air runs `runs`: the free spans of MIN_FLIGHT frames or more with a frame on each side.
pub fn flights(out: &dyn Out, runs: &[(usize, usize)]) -> Vec<(usize, usize)> {
	let n = out.frames().len();
	free_spans(out, runs, MIN_FLIGHT).into_iter().filter(|(a, b)| *a >= 1 && b + 2 <= n).collect()
}

/// The momentum about the centre of mass per frame a..b of out, or None at either end of the take or on a rig missing
/// a segment bone.
fn momenta(out: &dyn Out, a: usize, b: usize) -> Option<Vec<Momentum>> {
	if a < 1 || b + 2 > out.frames().len() {
		return None;
	}
	let fps = out.fps().unwrap_or(24.0);
	(a..=b).map(|f| out.momentum_of(f, fps)).collect()
}

/// u . J . u: the inertia of J about unit axis u.
fn about(j: &M3, u: V3) -> f64 {
	(0..3).fold(0.0, |s, i| s + u[i] * (j[i][0] * u[0] + j[i][1] * u[1] + j[i][2] * u[2]))
}

/// Per frame a..b: how far L along the flight's mean momentum axis u is from the mean, as a share of max(|mean|, I_u
/// SPIN_OMEGA); None where the momentum cannot be read.
fn deviations(out: &dyn Out, a: usize, b: usize) -> Option<Vec<f64>> {
	if b < a {
		return momenta(out, a, b).map(|_| Vec::new());
	}
	let ms = momenta(out, a, b)?;
	let n = ms.len() as f64;
	let m: Vec<f64> = (0..3).map(|k| ms.iter().fold(0.0, |s, x| s + x.l[k]) / n).collect();
	let size = jm::hypot(&m);
	let d = if size == 0.0 || size.is_nan() { 1.0 } else { size };
	let u = [m[0] / d, m[1] / d, m[2] / d];
	let iu = ms.iter().fold(0.0, |s, x| s + if size < 1e-9 { (x.j[0][0] + x.j[1][1] + x.j[2][2]) / 3.0 } else { about(&x.j, u) }) / n;
	let rf = jm::max_of(&[size, iu * SPIN_OMEGA, 1e-9]);
	if size < 1e-9 {
		return Some(ms.iter().map(|x| jm::hypot(&x.l) / rf).collect());
	}
	Some(ms.iter().map(|x| (x.l[0] * u[0] + x.l[1] * u[1] + x.l[2] * u[2] - size).abs() / rf).collect())
}

/// The worst SPIN deviation over free span [a, b]: the frames a + 1 .. b - 1.
pub fn run_drift(out: &dyn Out, a: usize, b: usize) -> f64 {
	match deviations(out, a + 1, b.wrapping_sub(1)) {
		Some(d) => jm::max_of(&d),
		None => 0.0,
	}
}

/// `${joint} ${frame}` -> POP issue of out's frames (style.js popChecks, QA's limits): fix/index.js keeps it as
/// out.flightPops before the flight fixes.
pub fn pops_of(out: &dyn Out) -> Vec<(String, Issue)> {
	let mut at: Vec<(String, Issue)> = Vec::new();
	let limits = limits_with(get(get(out.spec(), "checks"), "limits"));
	let mut push = |kind: &str, msg: String, f: i64, value: f64, limit: f64| {
		let key = format!("{} {f}", msg.split(' ').next().unwrap_or(""));
		let issue = Issue::new(kind, msg, f, value, limit);
		match at.iter_mut().find(|(k, _)| *k == key) {
			Some(e) => e.1 = issue,
			None => at.push((key, issue)),
		}
	};
	out.pop_checks(&limits, &mut push);
	at
}

/// The push-off and impact frames of flight [a, b]: the one before takeoff, the first two air frames, the three from
/// the one after landing.
pub fn contact_frames(a: i64, b: i64) -> [i64; 6] {
	[a - 1, a, a + 1, b + 1, b + 2, b + 3]
}

/// QA's POP on the push-off and impact of each flight the flight fixes moved (out.flightRuns): issue -> the issue to
/// report, or None. A POP there stands when the joint read POP on that frame before the flight fixes too
/// (out.flightPops), at the smaller of the two sizes; a POP the fixes added stands only over POP_HARD.
pub fn contact_pops(out: &dyn Out) -> impl Fn(&Issue) -> Option<Issue> + '_ {
	let at: Vec<i64> = out.flight_runs().iter().flat_map(|(a, b)| contact_frames(*a, *b)).collect();
	move |i: &Issue| {
		if i.kind != "POP" || !at.contains(&i.frame) {
			return Some(i.clone());
		}
		match out.flight_pop(&format!("{} {}", i.msg.split(' ').next().unwrap_or(""), i.frame)) {
			None => (i.value > POP_HARD).then(|| i.clone()),
			Some(p) => Some(if p.value < i.value { p } else { i.clone() }),
		}
	}
}

/// 1 on every frame of a turn over: a span the hips' up axis tilts TURNING deg a frame or more in, OVER deg or more in all.
fn turning_over(out: &dyn Out) -> Vec<u8> {
	let frames = out.frames();
	let n = frames.len();
	let sk = out.sk();
	let h = sk.ix("Hips");
	let mut over = vec![0u8; n];
	let mut step = vec![0.0; n];
	// the hips' up axis in the world: the rest pose's world up carried by the hips' turn from rest
	let rest = apply(&t(&sk.rest_world_rot[h]), [0.0, 1.0, 0.0]);
	let up = |f: usize| apply(&frames[f].s.r[h], rest);
	for f in 1..n {
		step[f] = (jm::acos(jm::max(-1.0, jm::min(1.0, dot(up(f), up(f - 1))))) * 180.0) / jm::PI;
	}
	let mut f = 1;
	while f < n {
		if step[f] < TURNING {
			f += 1;
			continue;
		}
		let (mut e, mut sum) = (f, 0.0);
		while e < n && step[e] >= TURNING {
			sum += step[e];
			e += 1;
		}
		if sum >= OVER {
			over[f - 1..e].fill(1);
		}
		f = e + 1;
	}
	over
}

/// DROP and SPIN issues (frames index out.frames); runs = style.js airRuns of the take (None: airRuns(out, checks.supports)).
pub fn flight_checks(out: &dyn Out, checks: &Value, runs: Option<&[(usize, usize)]>) -> Vec<Issue> {
	let own;
	let runs = match runs {
		Some(r) => r,
		None => {
			own = out.air_runs(get(checks, "supports"));
			&own
		}
	};
	let frames = out.frames();
	let n = frames.len();
	let hips = out.sk().ix("Hips");
	let fps = out.fps().unwrap_or(24.0);
	let g = 9.81 / (fps * fps);
	let f0 = out.f0();
	let mut issues = Vec::new();
	let mut skip = turning_over(out);
	for &(a, b) in runs {
		for x in skip.iter_mut().take(b + 1).skip(a) {
			*x = 1;
		}
	}
	let y = |f: usize| frames[f].s.p[hips][1];
	let mut down = vec![0.0; n];
	for f in 1..n.saturating_sub(1) {
		down[f] = if skip[f] != 0 { 0.0 } else { -(y(f + 1) - 2.0 * y(f) + y(f - 1)) / g };
	}
	let mut f = 1;
	while f + 1 < n {
		if !(down[f] > DROP_LIMIT) {
			f += 1;
			continue;
		}
		let mut e = f;
		while e + 1 < n - 1 && down[e + 1] > DROP_LIMIT {
			e += 1;
		}
		if e > f {
			for q in f..=e {
				let what = if y(q + 1) > y(q - 1) { "stop rising" } else { "fall" };
				issues.push(Issue::new("DROP", format!("hips {what} at {} g with support", jm::to_fixed(down[q], 1)), q as i64, down[q], DROP_LIMIT));
			}
		}
		f = e + 1;
	}
	for (a, b) in free_spans(out, runs, MIN_RUN) {
		// the takeoff and the landing frame read the ground's push through their central difference: the frames between
		if let Some(d) = deviations(out, a + 1, b - 1) {
			for (i, v) in d.iter().enumerate() {
				if *v > SPIN_TOL {
					issues.push(Issue::new("SPIN", format!("angular momentum drifts in the air f{}-f{}", a as i64 + f0, b as i64 + f0), (a + 1 + i) as i64, *v, SPIN_TOL));
				}
			}
		}
	}
	issues
}

fn r2(x: f64) -> String {
	jm::to_fixed(jm::round(x * 100.0) / 100.0, 2)
}

/// The descent around a DROP group: the frames where the hips start down and stop, and the height between.
fn descent(x: &Ctx, g: &Value) -> (i64, i64, f64) {
	let y = |f: i64| x.fr(f).s.p[x.i("Hips")][1];
	let lo = x.out.f0();
	let hi = lo + x.out.frames().len() as i64 - 1;
	let (mut top, mut bottom) = (gi(g, "first"), gi(g, "last"));
	while top > lo && y(top - 1) - y(top) > 1e-3 {
		top -= 1;
	}
	while bottom < hi && y(bottom) - y(bottom + 1) > 1e-3 {
		bottom += 1;
	}
	(top, bottom, y(top) - y(bottom))
}

/// The rise a DROP group brakes: the frame the hips stop rising, their fastest rise before it (m/frame).
fn rise(x: &Ctx, g: &Value) -> (i64, f64) {
	let y = |f: i64| x.fr(f).s.p[x.i("Hips")][1];
	let lo = x.out.f0();
	let hi = lo + x.out.frames().len() as i64 - 1;
	let mut top = gi(g, "first");
	let mut v: f64 = 0.0;
	while top < hi && y(top + 1) - y(top) > 1e-3 {
		top += 1;
	}
	let mut f = gi(g, "first");
	while f > lo && y(f) - y(f - 1) > 1e-3 {
		v = jm::max(v, y(f) - y(f - 1));
		f -= 1;
	}
	(top, v)
}

/// /f(\d+)-f(\d+)/ (at the end of the text when `end`).
fn frame_span(text: &str, end: bool) -> Option<(f64, f64)> {
	let b = text.as_bytes();
	let digits = |i: usize| b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
	for i in 0..b.len() {
		if b[i] != b'f' {
			continue;
		}
		let n1 = digits(i + 1);
		if n1 == 0 || b.get(i + 1 + n1) != Some(&b'-') || b.get(i + 2 + n1) != Some(&b'f') {
			continue;
		}
		let j = i + 3 + n1;
		let n2 = digits(j);
		if n2 == 0 || (end && j + n2 != b.len()) {
			continue;
		}
		let p = text[i + 1..i + 1 + n1].parse().unwrap_or(f64::NAN);
		let q = text[j..j + n2].parse().unwrap_or(f64::NAN);
		return Some((p, q));
	}
	None
}

/// flightHints: the hint of a DROP or SPIN group.
pub fn flight_hint(kind: &str, x: &Ctx, g: &Value) -> Option<Hint> {
	let worst = num(get(g, "worst")).unwrap_or(f64::NAN);
	if kind == "DROP" {
		let fps = x.out.fps().unwrap_or(24.0);
		let y = |f: i64| x.fr(f).s.p[x.i("Hips")][1];
		let w = num(get(g, "worstFrame")).or(num(get(g, "first"))).unwrap_or(f64::NAN) as i64;
		if y(w + 1) > y(w - 1) {
			let (top, v) = rise(x, g);
			let t = (v * fps) / 9.81;
			let need = jm::ceil(t * fps);
			return Some(Hint {
				cause: x.cause("root", w),
				hint: format!("the hips stop a rise of {} m/s by f{top} at up to {} g while a foot or the body is supported; a support only pushes, so stopping v m/s takes v/g = {} s ({} frames) even at 1 g: ease the root into its top over {} frames or more, or let the feet leave the ground (a hop)", r2(v * fps), r2(worst), r2(t), ns(need), ns(need)),
				fix: None,
			});
		}
		let (top, bottom, h) = descent(x, g);
		let t = jm::sqrt(2.0 * jm::max(0.0, h) / 9.81);
		let need = jm::ceil(t * fps);
		// the keys' curve peaks near twice its mean: its peak falls with the square of its span
		let low = jm::max(need, jm::ceil((bottom - top) as f64 * jm::sqrt(worst / DROP_LIMIT)));
		return Some(Hint {
			cause: x.cause("root", gi(g, "worstFrame")),
			hint: format!("the hips drop {} m over {} frames (f{top}-f{bottom}) at up to {} g while a foot or the body is supported; a drop of h m takes sqrt(2h/g) = {} s ({} frames) even at 1 g: key the root's low point at f{} or later, or brace earlier: put a hand on the ground or an object before f{} so the arms take the fall", r2(h), bottom - top, r2(worst), r2(t), ns(need), ns(top as f64 + low), ns(num(get(g, "first")).unwrap_or(f64::NAN))),
			fix: None,
		});
	}
	let ch = ["pitch", "roll", "yaw"].into_iter().find(|c| !x.keys(c).is_empty()).unwrap_or("pitch");
	let key = format!("key the {ch} so the turn is fastest where the limbs are pulled in");
	// the flight is the end of the subject (flightChecks)
	let (from, to) = frame_span(gs(g, "subject"), true).unwrap_or((f64::NAN, f64::NAN));
	let lo = x.out.f0() as f64;
	let hi = lo + x.out.frames().len() as f64 - 1.0;
	let spin = get(x.out.fixed(), "spin");
	let fix = get(x.spec, "fix");
	let over = |at_: &Value| frame_span(s(at_).unwrap_or(""), false).is_some_and(|(p, q)| p <= to && q >= from);
	let left = arr(get(spin, "left")).iter().find(|l| over(get(l, "at")));
	let next = if let Some(l) = left {
		format!("fix.spin left this flight ({}): {key}", super::goals::vstr(get(l, "why")))
	} else if from == lo || to == hi {
		format!("the take cuts this flight, so fix.spin has no takeoff or landing to keep: give it a frame on each side, or {key}")
	} else if arr(get(spin, "at")).iter().any(over) {
		format!("fix.spin re-timed the root's {ch} here and this drift stays: {key}")
	} else if matches!(fix, Value::Bool(false)) || matches!(get(fix, "spin"), Value::Bool(false)) {
		format!("fix.spin is off for this take: turn it on, or {key}")
	} else if x.out.missing_fall((from - lo) as i64, (to - lo) as i64) > x.out.float_limit() {
		"the hips do not fall here (FLOAT), so fix.spin leaves it: stage the fall first (FLOAT's hint)".into()
	} else {
		format!("the root turns less than {} deg from takeoff to landing, so fix.spin has no turn to re-time and the limbs alone swing the body (a tuck in a hop with no turn): key a counter-turn of the root against the swing, or a smaller tuck", ns(MIN_TURN))
	};
	Some(Hint {
		cause: x.cause(ch, gi(g, "worstFrame")),
		hint: format!(
			"in the air the angular momentum about the centre of mass drifts {}% from its mean over f{}-f{} (limit {}%): a body turns faster tucked and slower open (I w stays constant). {next}",
			ns(jm::round(worst * 100.0)),
			ns(num(get(g, "first")).unwrap_or(f64::NAN)),
			ns(num(get(g, "last")).unwrap_or(f64::NAN)),
			ns(jm::round(SPIN_TOL * 100.0))
		),
		fix: None,
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn helpers() {
		assert_eq!(contact_frames(10, 20), [9, 10, 11, 21, 22, 23]);
		assert_eq!(long_runs(&[(0, 2), (5, 9)], 4), vec![(5, 9)]);
		assert_eq!(frame_span("angular momentum drifts in the air f12-f30", true), Some((12.0, 30.0)));
		assert_eq!(frame_span("f12-f30 x", true), None);
		assert_eq!(frame_span("at f3-f9, more", false), Some((3.0, 9.0)));
		assert_eq!(r2(1.005), "1.00");
		assert_eq!(r2(2.0), "2.00");
		let j = [[2.0, 0.0, 0.0], [0.0, 3.0, 0.0], [0.0, 0.0, 4.0]];
		assert_eq!(about(&j, [0.0, 1.0, 0.0]), 3.0);
	}
}
