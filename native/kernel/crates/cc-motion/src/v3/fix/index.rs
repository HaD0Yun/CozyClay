//! fix/index.js. Deterministic auto-fixes the compiler applies after the first solve (spec.fix). Each fix edits the baked
//! channels or the per-frame IK offsets and re-solves only the frames it touched, so QA still measures the final frames;
//! every fix reports what it changed (counts, worst amount).
//!
//! spec.fix = { reach, slide, penetration, self, retime, person, ... } (false = all off; retime on by default, kept only
//! when QA is no worse):
//!   reach        wrist targets past the arm's reach go onto it through a soft knee; ankle targets past the leg's reach
//!                lower the hips just enough, eased in and out; a hand on a pinned target the straight arm misses brings
//!                the body to it (reach_body.rs)
//!   slide        a sole under the floor lifts its ankle onto it (ground.rs); a planted heel or ball that drifts less than
//!                1 cm stays put, a pivoting foot turns about its planted point (slide.rs); a flat planted foot keeps its
//!                heading until one of them lifts (turn.rs)
//!   clear        a swinging foot in a scene body lifts over it or backs out (clear.rs)
//!   penetration  hands pushed out of scene boxes along the box normal up to this depth (push.rs)
//!   self         arms out of the rest of the body on its fitted skin (self_.rs), then what is left moved out with its IK
//!                or FK where QA is no worse (self_repair.rs)
//!   retime       speed spikes get more frames, borrowed from the neighbouring keys; falling air runs keep their key
//!                intervals as keyed (retime.rs); a run a later fix makes starts the fixes again (applyFixes)
//!   ballistic    in each air run the whole body moves so the centre of mass follows the gravity parabola (ballistic.rs)
//!   spin         in each air run the root's turn is re-timed so the angular momentum stays constant (spin.rs)
//!   stance       a standIdle stance in a scene body slides out of it (skills/stance.js)
//!   person       arms out of the other characters (person.rs)
//!   grasp        a holding hand's fingers close on what it holds; the other hand holds a carried object (other_hand.rs)

use cc_doc::Value;

use super::ballistic::ballistic_fix;
use super::clear::clear_feet;
use super::ext::{Host, MIN_RUN};
use super::flight_gate::Gate;
use super::ground::lift_soles;
use super::other_hand::other_hand_hold;
use super::person::person_out;
use super::push::push_out;
use super::qa_of::qa_of;
use super::reach::{arm_reach, lower_hips};
use super::reach_body::reach_body;
use super::retime::{retime, Note};
use super::self_::self_clear;
use super::self_repair::self_repair;
use super::slide::lock_feet;
use super::spin::spin_fix;
use super::take::{list, n, obj, s, span, v3, Out};
use super::turn::hold_turns;
use crate::math as jm;

/// The keyed channels a flight fix moves that QA KEY compares with the keys.
const MOVED: [&str; 3] = ["root", "foot_l", "foot_r"];
/// FIX_KEYS: the spec.fix keys, in their order.
pub const FIX_KEYS: [&str; 11] = ["reach", "slide", "clear", "penetration", "self", "retime", "stance", "grasp", "person", "ballistic", "spin"];

/// fixOptions(fix): spec.fix with its defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FixOptions {
	pub reach: bool,
	pub slide: bool,
	pub clear: bool,
	pub penetration: f64,
	pub self_: bool,
	pub retime: bool,
	pub stance: bool,
	pub grasp: bool,
	pub person: bool,
	pub ballistic: bool,
	pub spin: bool,
}

/// JS Number(x) for a JSON value.
fn number(v: Option<&Value>) -> f64 {
	match v {
		None => f64::NAN,
		Some(Value::Null) => 0.0,
		Some(Value::Bool(b)) => {
			if *b {
				1.0
			} else {
				0.0
			}
		}
		Some(Value::Num(x)) => *x,
		Some(Value::Str(t)) => {
			let t = t.trim();
			if t.is_empty() {
				0.0
			} else {
				t.parse::<f64>().unwrap_or(f64::NAN)
			}
		}
		Some(Value::Arr(a)) if a.is_empty() => 0.0,
		Some(Value::Arr(a)) if a.len() == 1 => number(a.first()),
		Some(_) => f64::NAN,
	}
}

/// fixOptions(fix).
pub fn fix_options(fix: Option<&Value>) -> FixOptions {
	if fix == Some(&Value::Bool(false)) {
		return FixOptions { reach: false, slide: false, clear: false, penetration: 0.0, self_: false, retime: false, stance: false, grasp: false, person: false, ballistic: false, spin: false };
	}
	let empty = Value::Obj(vec![]);
	let f = match fix {
		None | Some(Value::Null) => &empty,
		Some(v) => v,
	};
	let on = |k: &str| f.get(k) != Some(&Value::Bool(false));
	let pen = if f.get("penetration") == Some(&Value::Bool(true)) {
		0.02
	} else {
		let x = number(f.get("penetration"));
		jm::min(0.05, jm::max(0.0, if x == 0.0 || x.is_nan() { 0.0 } else { x }))
	};
	FixOptions {
		reach: on("reach"),
		slide: on("slide"),
		clear: on("clear"),
		penetration: pen,
		self_: on("self"),
		retime: on("retime"),
		stance: on("stance"),
		grasp: on("grasp"),
		person: on("person"),
		ballistic: on("ballistic"),
		spin: on("spin"),
	}
}

impl FixOptions {
	/// The options as the JS object (FIX_KEYS order).
	pub fn to_value(&self) -> Value {
		let b = Value::Bool;
		obj(vec![
			("reach", b(self.reach)),
			("slide", b(self.slide)),
			("clear", b(self.clear)),
			("penetration", n(self.penetration)),
			("self", b(self.self_)),
			("retime", b(self.retime)),
			("stance", b(self.stance)),
			("grasp", b(self.grasp)),
			("person", b(self.person)),
			("ballistic", b(self.ballistic)),
			("spin", b(self.spin)),
		])
	}
}

/// applyFixes / runFixes options: whole (not a window), repair (the self repair pass).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opts {
	pub whole: bool,
	pub repair: bool,
}

impl Default for Opts {
	fn default() -> Self {
		Opts { whole: true, repair: true }
	}
}

/// fixed[name] = report, where there is one.
fn put(fixed: &mut Value, name: &str, report: Option<Value>) {
	if let Some(r) = report {
		fixed.set(name, r);
	}
}

/// withTurns(turns, slide): the slide report with the flat feet whose turn waited.
fn with_turns(turns: Option<Value>, slide: Option<Value>) -> Option<Value> {
	let Some(turns) = turns else { return slide };
	let how = slide.as_ref().and_then(|x| x.get("how")).map(|h| super::self_::text(Some(h))).unwrap_or_else(|| "planted heel/ball held in place".into());
	let mut r = slide.unwrap_or_else(|| obj(vec![("frames", n(0.0)), ("how", s("planted heel/ball held in place"))]));
	r.set("turns", turns);
	r.set("how", s(format!("{how}; a flat planted foot keeps its heading until it lifts")));
	Some(r)
}

/// withRepair(clear, repair): the self fix's report: the elbow plan and skin pushes, then the repair of what they left.
fn with_repair(clear: Option<Value>, repair: Option<Value>) -> Option<Value> {
	let Some(repair) = repair else { return clear };
	let how = match &clear {
		Some(c) => format!("{}; then {}", super::self_::text(c.get("how")), super::self_::text(repair.get("how"))),
		None => super::self_::text(repair.get("how")),
	};
	let mut r = clear.unwrap_or(Value::Obj(vec![]));
	for (k, v) in super::take::fields(Some(&repair)) {
		r.set(k, v.clone());
	}
	r.set("how", s(how));
	Some(r)
}

/// mergeReach(a, b).
fn merge_reach(a: Option<Value>, b: Option<Value>) -> Option<Value> {
	match (a, b) {
		(Some(a), Some(b)) => {
			let g = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
			Some(obj(vec![
				("frames", n(jm::max(g(&a, "frames"), g(&b, "frames")))),
				("eased", n(jm::max(g(&a, "eased"), g(&b, "eased")))),
				("max", n(jm::max(g(&a, "max"), g(&b, "max")))),
				("how", a.get("how").cloned().unwrap_or(Value::Null)),
			]))
		}
		(a, b) => a.or(b),
	}
}

fn at_list(r: &[(i64, i64)]) -> String {
	r.iter().map(|(a, b)| span(*a, *b)).collect::<Vec<_>>().join(", ")
}

fn supports<X: Clone>(out: &Out<X>) -> Vec<Value> {
	list(out.spec().path(&["checks", "supports"])).to_vec()
}

/// applyFixes(out, fix, engine, opts): runs the enabled fixes in order (retime first: it moves keys; the flight last:
/// ballistic, spin) and returns their reports. A falling run of the final frames whose frames retime moved starts the
/// fixes again from the keys, retime keeping that run's key interval as keyed too: once. The holds of 3-frame falling
/// runs and of runs a later fix made stand where QA is no worse with them (pipeline.js keptRetime's rule), and wherever
/// the take without them has fewer flights of under MIN_RUN frames that the arc moves.
pub fn apply_fixes<H: Host>(out: &mut Out<H::X>, fix: &FixOptions, engine: &mut H, opts: Opts) -> Value {
	let keys = out.keys.clone();
	let short: Vec<(i64, i64)> = if fix.retime && opts.whole {
		let air = engine.air_runs(out, &supports(out));
		engine.falling_runs(out, &air).into_iter().filter(|(a, b)| b - a + 1 < MIN_RUN).collect()
	} else {
		vec![]
	};
	let mut note = Note::default();
	let first = run_fixes(out, fix, engine, opts, &[], &short, &mut note);
	let missed = if first.get("retime").is_some() { retimed_air(engine, out) } else { vec![] };
	if missed.is_empty() && short.is_empty() {
		return first;
	}
	let mut held = first.clone();
	let mut air: Vec<(i64, i64)> = vec![];
	let fast = |r: &Value| r.path(&["retime", "stillFast"]).and_then(|x| x.as_f64()).unwrap_or(0.0);
	if !missed.is_empty() {
		let prev = (snapshot(out), note.same);
		let mut again = from_keys(out, fix, engine, opts, &keys, &missed, &short, &mut note);
		if fast(&again) <= fast(&first) {
			let left = if again.get("retime").is_some() { retimed_air(engine, out) } else { vec![] };
			if let Some(mut rt) = again.get("retime").cloned() {
				let tail = if left.is_empty() { String::new() } else { format!("; {} still re-timed", at_list(&left)) };
				rt.set("air", s(format!("kept the key intervals of {} as keyed: a later fix made an air run there{tail}", at_list(&missed))));
				again.set("retime", rt);
			}
			held = again;
			air = missed.clone();
		} else {
			restore(out, prev.0);
			note.same = prev.1;
			let mut rt = held.get("retime").cloned().unwrap_or(Value::Obj(vec![]));
			rt.set(
				"air",
				s(format!(
					"re-timed {}, an air run a later fix made: keeping its key interval as keyed left {} frames too fast against {}",
					at_list(&missed),
					super::take::js(fast(&again)),
					super::take::js(fast(&first))
				)),
			);
			held.set("retime", rt);
		}
		if air.is_empty() && short.is_empty() {
			return held;
		}
	}
	let mut all: Vec<(i64, i64)> = short.iter().chain(air.iter()).copied().collect();
	all.sort_by(|p, q| p.0.cmp(&q.0));
	let runs = at_list(&all);
	// retime read the same windows and times without those holds: the take without them is this one
	if note.same == Some(true) {
		return held;
	}
	let was = snapshot(out);
	let mut plain = from_keys(out, fix, engine, opts, &keys, &[], &[], &mut Note::default());
	if plain.get("retime").is_none() && held.get("retime").is_none() {
		return plain;
	}
	let keep = |out: &mut Out<H::X>, mut held: Value, why: String| {
		restore(out, was.clone());
		if let Some(mut rt) = held.get("retime").cloned() {
			rt.set("held", s(format!("kept the key intervals of {runs} as keyed: {why}")));
			held.set("retime", rt);
		}
		held
	};
	// a 3-frame flight the arc moves that the re-time without the holds takes away
	let arcs = |r: &Value| {
		list(r.path(&["ballistic", "at"]))
			.iter()
			.filter(|x| {
				let t = x.as_str().unwrap_or("");
				let mut p = t.get(1..).unwrap_or("").split("-f").map(|v| v.parse::<f64>().unwrap_or(f64::NAN));
				let (a, b) = (p.next().unwrap_or(f64::NAN), p.next().unwrap_or(f64::NAN));
				b - a + 1.0 < MIN_RUN as f64
			})
			.count()
	};
	if arcs(&plain) < arcs(&held) {
		let why = format!("without them the arc moves {} flights of under {MIN_RUN} frames against {}", arcs(&plain), arcs(&held));
		return keep(out, held, why);
	}
	let without = qa_of(out, engine);
	let mine = snapshot(out);
	restore(out, was.clone());
	let with_hold = qa_of(out, engine);
	if engine.no_worse(&with_hold, &without) {
		return keep(out, held, "QA no worse than without (pipeline.js keptRetime's rule)".into());
	}
	restore(out, mine);
	let v = engine.compare_qa(&with_hold, &without);
	if let Some(mut rt) = plain.get("retime").cloned() {
		let js = super::take::js;
		rt.set(
			"air",
			s(format!(
				"re-timed {runs} as well: holding their key intervals as keyed read worse on QA (summed severity {} -> {}, problems {} -> {})",
				js(v.sev[1]),
				js(v.sev[0]),
				js(v.problems[1]),
				js(v.problems[0])
			)),
		);
		plain.set("retime", rt);
	}
	plain
}

/// snapshot(out): what a fix pass leaves in out and out.ctx, for restore. A Rust take owns its maps: its clone.
fn snapshot<X: Clone>(out: &Out<X>) -> Out<X> {
	out.clone()
}

/// restore(out, s): puts back what snapshot read, instead of solving that pass again.
fn restore<X: Clone>(out: &mut Out<X>, s: Out<X>) {
	*out = s;
}

/// The baked channels and keys anew (engine.rebake), as a new bake.
pub fn rebake<H: Host>(out: &mut Out<H::X>, engine: &mut H, keys: Vec<super::take::Key>) {
	engine.rebake(out, keys);
	out.bake = super::take::next_bake();
}

/// fromKeys(out, fix, engine, opts, keys, air, short, note): the fixes again from `keys` on a fresh solve.
#[allow(clippy::too_many_arguments)]
fn from_keys<H: Host>(out: &mut Out<H::X>, fix: &FixOptions, engine: &mut H, opts: Opts, keys: &[super::take::Key], air: &[(i64, i64)], short: &[(i64, i64)], note: &mut Note) -> Value {
	out.time_map = None;
	out.flight_pops = None;
	out.flight_moved = None;
	out.flight_runs = None;
	out.self_keys = None;
	for k in ["l", "r"] {
		out.ctx.push.of_mut(k).clear();
		out.ctx.swivel.of_mut(k).clear();
		out.ctx.skin_push.of_mut(k).clear();
		out.ctx.fk_arm.of_mut(k).clear();
	}
	rebake(out, engine, keys.to_vec());
	let all = engine.all(out);
	engine.solve(out, &all);
	run_fixes(out, fix, engine, opts, air, short, note)
}

/// retimedAir(out): the final take's falling air runs whose frames retime moved, as frames before the retime.
fn retimed_air<H: Host>(host: &H, out: &Out<H::X>) -> Vec<(i64, i64)> {
	let nf = out.n() as i64;
	let air = host.air_runs(out, &supports(out));
	let runs = host.falling_runs(out, &air);
	let Some(map) = &out.time_map else { return vec![] };
	// the frame before the retime that frame g of the take shows (map is increasing)
	let from = |g: f64| {
		let (mut lo, mut hi) = (0.0, (nf - 1) as f64);
		for _ in 0..40 {
			let mid = (lo + hi) / 2.0;
			if map.at(mid) < g {
				lo = mid;
			} else {
				hi = mid;
			}
		}
		lo
	};
	runs.into_iter()
		.filter(|&(a, b)| (a - 1..=b + 1).any(|f| f >= 0 && f < nf && (map.at(f as f64) - f as f64).abs() > 1e-9))
		.map(|(a, b)| ((jm::floor(from(a as f64)) as i64).max(0), (jm::ceil(from(b as f64)) as i64).min(nf - 1)))
		.collect()
}

/// runFixes(out, fix, engine, opts, air, short, note).
fn run_fixes<H: Host>(out: &mut Out<H::X>, fix: &FixOptions, engine: &mut H, opts: Opts, air: &[(i64, i64)], short: &[(i64, i64)], note: &mut Note) -> Value {
	let mut fixed = Value::Obj(vec![]);
	let sup = supports(out);
	// retime leaves a fall alone, a run the take cuts or a hand holds too
	if fix.retime && opts.whole {
		let ar = engine.air_runs(out, &sup);
		let long: Vec<(i64, i64)> = engine.falling_runs(out, &ar).into_iter().filter(|(a, b)| b - a + 1 >= MIN_RUN).collect();
		let all: Vec<(i64, i64)> = long.iter().chain(short).chain(air).copied().collect();
		let own: Vec<(i64, i64)> = short.iter().chain(air).copied().collect();
		let bare = if !short.is_empty() || !air.is_empty() { Some(long.as_slice()) } else { None };
		let r = retime(out, engine, &all, &own, bare, note);
		put(&mut fixed, "retime", r);
	}
	if fix.slide {
		let r = lift_soles(out, engine);
		put(&mut fixed, "ground", r);
	}
	if fix.reach {
		let r = lower_hips(out, engine);
		put(&mut fixed, "reachLegs", r);
		let r = reach_body(out, engine);
		put(&mut fixed, "reachBody", r);
	}
	if fix.slide {
		let t = hold_turns(out, engine);
		let l = lock_feet(out, engine);
		put(&mut fixed, "slide", with_turns(t, l));
	}
	if fix.clear {
		let r = clear_feet(out, engine);
		put(&mut fixed, "clear", r);
	}
	// a pivot can hold a foot past the leg's reach: the hips go down for those frames too
	if fix.reach && super::take::truthy(fixed.path(&["slide", "pivots"])) {
		let more = lower_hips(out, engine);
		let r = merge_reach(fixed.get("reachLegs").cloned(), more);
		put(&mut fixed, "reachLegs", r);
	}
	if fix.grasp {
		let r = other_hand_hold(out, engine);
		put(&mut fixed, "otherHand", r);
	}
	if fix.penetration > 0.0 {
		let r = push_out(out, engine, fix.penetration);
		put(&mut fixed, "penetration", r);
	}
	if fix.self_ {
		let clear = self_clear(out, engine);
		let r = if opts.repair {
			let repair = self_repair(out, engine);
			with_repair(clear, repair)
		} else {
			clear
		};
		put(&mut fixed, "self", r);
	}
	if fix.person {
		let r = person_out(out, engine);
		put(&mut fixed, "person", r);
	}
	if fix.reach {
		put(&mut fixed, "reachArms", arm_reach(out));
	}
	// the flight last, on the frames QA reads: the arc, the spin, and the arc again
	if fix.ballistic || fix.spin {
		let ar = engine.air_runs(out, &sup);
		let runs = engine.flights(out, &ar);
		for (k, v) in flight_fixes(out, engine, fix, &runs) {
			fixed.set(&k, v);
		}
	}
	fixed
}

/// flightFixes(out, engine, fix, runs): the ballistic and spin fixes over `runs`; out.flightMoved, flightRuns and
/// flightPops say what they moved.
fn flight_fixes<H: Host>(out: &mut Out<H::X>, engine: &mut H, fix: &FixOptions, runs: &[(i64, i64)]) -> Vec<(String, Value)> {
	let mut fixed: Vec<(String, Value)> = vec![];
	if runs.is_empty() {
		return fixed;
	}
	let before: Vec<(&str, Option<Vec<Value>>)> = MOVED.iter().map(|ch| (*ch, out.baked.get(*ch).cloned())).collect();
	let pops = engine.pops_of(out);
	out.flight_pops = Some(pops.clone());
	let gate = Gate::new(engine, out, runs, pops);
	if fix.ballistic {
		if let Some(r) = ballistic_fix(out, engine, runs, &gate, None) {
			fixed.push(("ballistic".into(), r));
		}
	}
	if fix.spin {
		if let Some(r) = spin_fix(out, engine, runs, &gate) {
			fixed.push(("spin".into(), r));
		}
	}
	// the second pass's report joins the first's; none: nothing moved or skipped in either
	let has_spin = fixed.iter().any(|(k, _)| k == "spin");
	if fix.ballistic && has_spin {
		let prev = fixed.iter().find(|(k, _)| k == "ballistic").map(|(_, v)| v.clone());
		let arc = ballistic_fix(out, engine, runs, &gate, prev.as_ref());
		match arc {
			Some(a) => match fixed.iter_mut().find(|(k, _)| k == "ballistic") {
				Some(slot) => slot.1 = a,
				None => fixed.push(("ballistic".into(), a)),
			},
			None => fixed.retain(|(k, _)| k != "ballistic"),
		}
	}
	let moved: Vec<(String, Vec<(i64, super::ext::V3)>)> = before
		.iter()
		.filter_map(|(ch, b)| {
			let b = b.as_ref()?;
			let now = &out.baked[*ch];
			let list = b
				.iter()
				.enumerate()
				.filter_map(|(f, v)| {
					let w = now.get(f)?;
					if w == v {
						return None;
					}
					let (v, w) = (v3(v)?, v3(w)?);
					Some((f as i64, [w[0] - v[0], w[1] - v[1], w[2] - v[2]]))
				})
				.collect();
			Some((ch.to_string(), list))
		})
		.collect();
	// a run fix.spin re-timed has the same contacts as one the arc moved
	let root: Option<Vec<i64>> = moved.iter().find(|(k, _)| k == "root").map(|(_, l)| l.iter().map(|(f, _)| *f).collect());
	let f0 = out.f0;
	let spun: Vec<String> = fixed.iter().find(|(k, _)| k == "spin").map(|(_, v)| list(v.get("at")).iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
	out.flight_moved = Some(moved);
	out.flight_runs = Some(runs.iter().copied().filter(|&(a, b)| spun.contains(&span(a + f0, b + f0)) || root.as_ref().is_some_and(|r| (a + f0..=b + f0).any(|f| r.contains(&f)))).collect());
	fixed
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn fix_options_defaults_and_off() {
		let all = fix_options(None);
		assert!(all.reach && all.retime && all.spin && all.penetration == 0.0);
		let off = fix_options(Some(&Value::Bool(false)));
		assert!(!off.reach && !off.self_ && off.penetration == 0.0);
		let pen = cc_doc::json::parse(r#"{"penetration": true, "retime": false}"#).unwrap();
		let o = fix_options(Some(&pen));
		assert_eq!(o.penetration, 0.02);
		assert!(!o.retime && o.reach);
		let deep = cc_doc::json::parse(r#"{"penetration": 0.3}"#).unwrap();
		assert_eq!(fix_options(Some(&deep)).penetration, 0.05);
		assert_eq!(
			fix_options(None).to_value().to_json(),
			r#"{"reach":true,"slide":true,"clear":true,"penetration":0,"self":true,"retime":true,"stance":true,"grasp":true,"person":true,"ballistic":true,"spin":true}"#
		);
	}

	#[test]
	fn reports_join_as_the_js_spreads_them() {
		let slide = cc_doc::json::parse(r#"{"plants":2,"frames":5,"max":0.004,"how":"planted heel/ball held in place"}"#).unwrap();
		let turns = cc_doc::json::parse(r#"{"frames":3,"max":12}"#).unwrap();
		assert_eq!(
			with_turns(Some(turns.clone()), Some(slide)).unwrap().to_json(),
			r#"{"plants":2,"frames":5,"max":0.004,"how":"planted heel/ball held in place; a flat planted foot keeps its heading until it lifts","turns":{"frames":3,"max":12}}"#
		);
		assert_eq!(
			with_turns(Some(turns), None).unwrap().to_json(),
			r#"{"frames":0,"how":"planted heel/ball held in place; a flat planted foot keeps its heading until it lifts","turns":{"frames":3,"max":12}}"#
		);
		let clear = cc_doc::json::parse(r#"{"elbowFrames":1,"how":"a"}"#).unwrap();
		let repair = cc_doc::json::parse(r#"{"spans":[],"how":"b"}"#).unwrap();
		assert_eq!(with_repair(Some(clear), Some(repair.clone())).unwrap().to_json(), r#"{"elbowFrames":1,"how":"a; then b","spans":[]}"#);
		assert_eq!(with_repair(None, Some(repair)).unwrap().to_json(), r#"{"spans":[],"how":"b"}"#);
	}
}
