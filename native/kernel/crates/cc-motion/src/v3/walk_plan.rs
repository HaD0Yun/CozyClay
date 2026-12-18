//! Port of `src/motion3/walk-plan.js` (133 lines). walkTo { to, arrive }: the engine picks the cadence instead of the
//! agent sweeping period and step by hand. A use[i] walkTo with arrive and none of steps, period, step, swing gets them
//! planned here, before the skills expand:
//!   candidates  every steps n and period p whose walk ends by arrive, the strides covering the distance from where the
//!               feet are at f0 to `to`, a stride at most STRIDE_MAX, the foot in the air SWING of the period;
//!   order       a person's walk ratio first, then using the time given, and no stroll slower than SLOW m/s;
//!   checked     each candidate is compiled on a probe spec and the first with no POP, REACH, SLIDE, FLOAT, FLIP or
//!               KNEE issue between f0 and its end wins (at most TRIALS compiles; CARRY_TRIALS when the spec carries an
//!               object).
//! When no walk ends by arrive, the earliest clean one is taken and the note says so. The spec keeps arrive (a
//! recompile plans the same walk again, cached per skeleton); observations.planned reads what was chosen.
use super::edit_lanes::{Ctx, Lanes};
use super::edit_vals::{arr, entries, get, integer, list, obj, plain, text, truthy};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_skeleton::Skeleton;
use std::cell::RefCell;
use std::collections::HashMap;

const WALK_RATIO: f64 = 9.7;
const STRIDE_MIN: f64 = 0.25;
const STRIDE_MAX: f64 = 0.75;
const SWING: f64 = 0.88;
const SLOW: f64 = 0.5;
const TRIALS: usize = 22;
const CARRY_TRIALS: usize = 6;
const LATE: usize = 4;
const FPS: f64 = 24.0;
const PLANNED: [&str; 4] = ["steps", "period", "step", "swing"];
const WALK_KINDS: [&str; 6] = ["POP", "REACH", "SLIDE", "FLOAT", "FLIP", "KNEE"];
fn periods() -> impl Iterator<Item = f64> {
	(0..16).map(|i| 9.0 + i as f64)
}
fn r2(x: f64) -> f64 {
	crate::math::round(x * 100.0) / 100.0
}

thread_local! {
	/// The plans per skeleton (the JS keeps them in a WeakMap on the skeleton object): (skeleton, key) -> plan.
	static CACHES: RefCell<HashMap<String, Vec<(String, Plan)>>> = RefCell::new(HashMap::new());
}

/// An object the body carries: keyed along a path or gripped as a prop (a door on its pivot is not).
fn carries(spec: &Value) -> bool {
	entries(get(spec, "objects")).iter().any(|(_, o)| matches!(get(o, "keys"), Value::Arr(k) if !k.is_empty()) || truthy(get(o, "prop")))
}

/// The walkTo uses that plan their cadence: [(i, u)].
fn to_plan(spec: &Value) -> Vec<(usize, &Value)> {
	arr(get(spec, "use"))
		.iter()
		.enumerate()
		.filter(|(_, u)| {
			let args = get(u, "args");
			text(get(u, "skill")) == "walkTo" && integer(get(args, "arrive")).is_some() && matches!(get(args, "to"), Value::Arr(_)) && !PLANNED.iter().any(|k| args.get(k).is_some()) && entries(args).iter().all(|(_, v)| !plain(v))
		})
		.collect()
}

/// The strides of an n-step walk over d m: (first, step), or None when no stride fits.
fn strides(d: f64, n: f64) -> Option<(f64, f64)> {
	if n == 2.0 {
		return (d >= STRIDE_MIN && d <= STRIDE_MAX).then_some((d, d));
	}
	let first = crate::math::min(0.62, crate::math::max(0.3, (0.8 * d) / (n - 2.0 + 0.8)));
	let step = (d - first) / (n - 2.0);
	(step >= STRIDE_MIN && step <= STRIDE_MAX).then_some((first, step))
}

/// A candidate walk.
#[derive(Clone, Debug, PartialEq)]
pub struct Cand {
	/// { steps, period, swing, step, firstStep[, lift] } in written order
	pub args: Vec<(String, f64)>,
	pub end: f64,
	pub v: f64,
	pub late: bool,
	pub score: f64,
}

impl Cand {
	fn arg(&self, k: &str) -> f64 {
		self.args.iter().find(|(x, _)| x == k).map(|(_, v)| *v).unwrap_or(f64::NAN)
	}
	fn set(&mut self, k: &str, v: f64) {
		match self.args.iter_mut().find(|(x, _)| x == k) {
			Some(slot) => slot.1 = v,
			None => self.args.push((k.to_string(), v)),
		}
	}
	fn args_value(&self) -> Value {
		Value::Obj(self.args.iter().map(|(k, v)| (k.clone(), Value::Num(*v))).collect())
	}
}

/// Candidates for a walk of d m from f0, best first: on time by their score, then late ones by their end.
pub fn candidates(d: f64, f0: f64, arrive: f64) -> (Vec<Cand>, Vec<Cand>) {
	let mut all = Vec::new();
	for period in periods() {
		for n in 2..=40 {
			let n = n as f64;
			let Some((first, step)) = strides(d, n) else { continue };
			let end = f0 + 16.0 + n * period + 18.0;
			let v = (step * FPS) / period;
			let ratio = crate::math::ln((step * period) / WALK_RATIO).abs();
			let idle = crate::math::max(0.0, arrive - end) / crate::math::max(1.0, arrive - f0);
			all.push(Cand {
				args: vec![("steps".into(), n), ("period".into(), period), ("swing".into(), crate::math::round(SWING * period)), ("step".into(), r2(step)), ("firstStep".into(), r2(first))],
				end,
				v,
				late: end > arrive,
				score: ratio + 1.5 * idle + crate::math::max(0.0, SLOW - v) * 4.0,
			});
		}
	}
	let cmp = |a: f64, b: f64| a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal);
	let mut on_time: Vec<Cand> = all.iter().filter(|c| !c.late).cloned().collect();
	on_time.sort_by(|a, b| cmp(a.score, b.score));
	let mut late: Vec<Cand> = all.into_iter().filter(|c| c.late).collect();
	late.sort_by(|a, b| cmp(a.end, b.end).then(cmp(a.score, b.score)));
	(on_time, late)
}

/// A quick walk's other shapes: a longer swing, with a longer first stride, a lower lift, or both.
fn variants(c: &Cand, d: f64) -> Vec<Cand> {
	let (n, period) = (c.arg("steps"), c.arg("period"));
	let swing = crate::math::round(0.8 * period);
	let long = (n > 2.0 && c.arg("firstStep") < 0.62).then(|| vec![("firstStep", 0.62), ("step", r2((d - 0.62) / (n - 2.0)))]);
	let lift = vec![("lift", 0.06)];
	let mut shapes: Vec<Vec<(&str, f64)>> = vec![Vec::new()];
	if let Some(l) = &long {
		shapes.push(l.clone());
	}
	shapes.push(lift.clone());
	if let Some(l) = &long {
		shapes.push([l.clone(), lift].concat());
	}
	shapes
		.into_iter()
		.map(|x| {
			let mut v = c.clone();
			v.set("swing", swing);
			for (k, val) in x {
				v.set(k, val);
			}
			v
		})
		.filter(|v| v.arg("step") >= STRIDE_MIN && v.arg("step") <= STRIDE_MAX)
		.collect()
}

/// Issues in the walk's own frames (the kinds a cadence causes) of a compiled probe: a count. An arm's REACH is not one.
fn walk_issues(qa: &Value, f0: f64, end: f64) -> f64 {
	arr(get(qa, "groups"))
		.iter()
		.filter(|g| {
			let kind = text(get(g, "kind"));
			WALK_KINDS.contains(&kind.as_str()) && !(kind == "REACH" && text(get(g, "subject")).starts_with("arm_")) && get(g, "last").as_f64().is_some_and(|l| l >= f0) && get(g, "first").as_f64().is_some_and(|f| f <= end)
		})
		.map(|g| get(g, "count").as_f64().unwrap_or(f64::NAN))
		.sum()
}

/// A planned walk: { i, args, end, note }.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
	pub i: usize,
	pub args: Value,
	pub end: f64,
	pub note: String,
}

/// `planWalks(spec, { sk, scene, trial })` -> a plan for every walkTo with arrive (apply_walk_plans puts the args in).
/// trial(spec) -> the QA of a compile of that spec (pipeline.rs), or Err.
pub fn plan_walks<L: Lanes>(l: &L, spec: &Value, sk: &Skeleton, scene: &Value, trial: &mut dyn FnMut(&Value) -> Result<Value, String>) -> Vec<Plan> {
	let mut plans = Vec::new();
	let trials = if carries(spec) { CARRY_TRIALS } else { TRIALS };
	let sk_key = format!("{}@{:p}", sk.model, sk as *const Skeleton);
	let use_ = arr(get(spec, "use"));
	for (i, u) in to_plan(spec) {
		let objects = get(scene, "objects").clone();
		let key = list(vec![get(spec, "keys").clone(), list(use_[..=i].to_vec()), get(spec, "anchors").clone(), get(spec, "props").clone(), get(spec, "fits").clone(), get(spec, "fix").clone(), objects, Value::Num(trials as f64)]).to_json();
		if let Some(p) = CACHES.with(|c| c.borrow().get(&sk_key).and_then(|v| v.iter().find(|(k, _)| *k == key).map(|(_, p)| p.clone()))) {
			plans.push(p);
			continue;
		}
		let f0 = get(u, "f0").as_f64().unwrap_or(f64::NAN);
		let before: Vec<Value> = use_[..i].iter().filter(|x| get(x, "f0").as_f64().is_some_and(|b| b < f0)).cloned().collect();
		let mut ends: Vec<f64> = Vec::new();
		let state = {
			let probe = super::edit_vals::with(&super::edit_vals::with(spec, "frames", Value::Num(20000.0)), "use", list(before.clone()));
			match l.expand_use(&probe, &mut Ctx::new(sk, scene, true)) {
				Ok((exp, used)) => {
					ends = arr(&used).iter().map(|x| get(x, "end").as_f64().unwrap_or(0.0)).collect();
					l.state_at(get(&exp, "keys"), f0).ok()
				}
				Err(_) => None,
			}
		};
		let Some(state) = state else { continue };
		let (Some(fl), Some(fr)) = (super::edit_vals::v3_of(get(&state, "foot_l")), super::edit_vals::v3_of(get(&state, "foot_r"))) else { continue };
		let c0 = [(fl[0] + fr[0]) / 2.0, (fl[2] + fr[2]) / 2.0];
		let to = arr(get(get(u, "args"), "to"));
		let tx = to.first().and_then(Value::as_f64).unwrap_or(f64::NAN);
		let tz = to.last().and_then(Value::as_f64).unwrap_or(f64::NAN);
		let d = crate::math::hypot2(tx - c0[0], tz - c0[1]);
		let arrive = get(get(u, "args"), "arrive").as_f64().unwrap();
		let (on_time, late) = candidates(d, f0, arrive);
		let probe = |c: &Cand| -> Value {
			let mut e = vec![c.end];
			e.extend(ends.iter().copied());
			let frames = crate::math::max_of(&e) + 1.0;
			let mut walk = u.clone();
			walk.set("args", super::edit_vals::spread(get(u, "args"), &c.args_value()));
			let mut uses = before.clone();
			uses.push(walk);
			let mut f: Vec<(&str, Value)> = vec![
				("schema", get(spec, "schema").clone()),
				("fps", match get(spec, "fps") {
					Value::Null => Value::Num(FPS),
					x => x.clone(),
				}),
				("frames", Value::Num(frames)),
				("keys", list(arr(get(spec, "keys")).iter().filter(|k| get(k, "f").as_f64().is_some_and(|kf| kf < frames)).cloned().collect())),
				("use", list(uses)),
			];
			if spec.get("schema").is_none() {
				f.remove(0);
			}
			for k in ["anchors", "props", "fits"] {
				if truthy(get(spec, k)) {
					f.push((k, get(spec, k).clone()));
				}
			}
			if let Some(fix) = spec.get("fix") {
				f.push(("fix", fix.clone()));
			}
			obj(f)
		};
		let (mut chosen, mut tried, mut on_tried) = (None::<Cand>, 0usize, 0usize);
		let mut best: Option<(Cand, f64)> = None;
		let mut order: Vec<Cand> = on_time.iter().take(6).cloned().collect();
		for c in on_time.iter().take(3) {
			order.extend(variants(c, d));
		}
		order.truncate(TRIALS - LATE);
		let n_order = order.len();
		order.extend(late.iter().take(TRIALS.saturating_sub(n_order)).cloned());
		for c in order.into_iter().take(trials) {
			let issues = match trial(&probe(&c)) {
				Ok(qa) => walk_issues(&qa, f0, c.end),
				Err(_) => f64::INFINITY,
			};
			tried += 1;
			if !c.late {
				on_tried += 1;
			}
			if best.as_ref().is_none_or(|b| issues < b.1) {
				best = Some((c.clone(), issues));
			}
			if issues == 0.0 {
				chosen = Some(c);
				break;
			}
		}
		let chosen = chosen.or_else(|| match &best {
			Some((c, i)) if *i < f64::INFINITY => Some(c.clone()),
			_ => on_time.first().or(late.first()).cloned(),
		});
		let Some(chosen) = chosen else { continue };
		let a = &chosen;
		let n = crate::math::num_str;
		let lift = a.args.iter().find(|(k, _)| k == "lift").map(|(_, v)| format!(", lift {} m", n(*v))).unwrap_or_default();
		let what = format!(
			"use[{i}] walkTo arrive f{}: steps {}, period {}, swing {}, step {} m, firstStep {} m{lift} ({} m/s), ends f{}",
			n(arrive),
			n(a.arg("steps")),
			n(a.arg("period")),
			n(a.arg("swing")),
			n(a.arg("step")),
			n(a.arg("firstStep")),
			n(r2(chosen.v)),
			n(chosen.end)
		);
		let why = if !on_time.is_empty() {
			format!("the {on_tried} walks tried that end by f{} pop or miss a foot", n(arrive))
		} else {
			format!("even the quickest walk over {} m (a step every 9 frames, strides up to {} m, 34 frames to start and stop) ends f{}", n(r2(d)), n(STRIDE_MAX), late.first().map(|c| n(c.end)).unwrap_or_else(|| "undefined".into()))
		};
		let late1 = if chosen.late { format!("; f{} is too soon: {why}; give arrive >= f{} or a shorter distance", n(arrive), n(chosen.end)) } else { String::new() };
		let dirty = match &best {
			Some((c, issues)) if *c == chosen && *issues > 0.0 => format!("; no candidate walked clean ({} issues in its frames)", n(*issues)),
			_ => String::new(),
		};
		let plan = Plan { i, args: chosen.args_value(), end: chosen.end, note: format!("{what}{late1}{dirty} ({tried} checked)") };
		CACHES.with(|c| {
			let mut c = c.borrow_mut();
			let cache = c.entry(sk_key.clone()).or_default();
			if cache.len() >= 64 {
				cache.remove(0);
			}
			cache.push((key, plan.clone()));
		});
		plans.push(plan);
	}
	plans
}

/// `applyWalkPlans(spec, plans)`: the spec with every planned walk's args filled in; the spec itself when there is none.
pub fn apply_walk_plans(spec: &Value, plans: &[Plan]) -> Value {
	if plans.is_empty() {
		return spec.clone();
	}
	let use_: Vec<Value> = arr(get(spec, "use"))
		.iter()
		.enumerate()
		.map(|(i, u)| match plans.iter().find(|p| p.i == i) {
			Some(p) if text(get(u, "skill")) == "walkTo" => super::edit_vals::with(u, "args", super::edit_vals::spread(get(u, "args"), &p.args)),
			_ => u.clone(),
		})
		.collect();
	super::edit_vals::with(spec, "use", list(use_))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn strides_and_candidates() {
		assert_eq!(strides(0.5, 2.0), Some((0.5, 0.5)));
		assert_eq!(strides(0.8, 2.0), None);
		let (first, step) = strides(3.0, 6.0).unwrap();
		assert!((first - 0.5).abs() < 1e-12 && (step - 0.625).abs() < 1e-12);
		let (on, late) = candidates(3.0, 0.0, 200.0);
		assert!(!on.is_empty() && !late.is_empty());
		assert!(on.windows(2).all(|w| w[0].score <= w[1].score));
		assert!(on.iter().all(|c| c.end <= 200.0));
		assert!(late.windows(2).all(|w| w[0].end <= w[1].end));
	}

	#[test]
	fn only_bare_arrive_walks_plan() {
		let spec = parse(r#"{"use":[{"skill":"walkTo","f0":0,"args":{"to":[2,0,0],"arrive":120}},{"skill":"walkTo","f0":0,"args":{"to":[2,0,0],"arrive":120,"steps":4}},{"skill":"standIdle","f0":0}]}"#).unwrap();
		assert_eq!(to_plan(&spec).len(), 1);
		let plan = Plan { i: 0, args: parse(r#"{"steps":5,"period":20}"#).unwrap(), end: 150.0, note: String::new() };
		let out = apply_walk_plans(&spec, &[plan]);
		assert_eq!(get(super::super::edit_vals::at(get(&out, "use"), 0), "args"), &parse(r#"{"to":[2,0,0],"arrive":120,"steps":5,"period":20}"#).unwrap());
	}
}
