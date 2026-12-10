//! src/motion3/compiler/validate-goals.js: validation of spec.goals (C8), exact messages:
//!   each goal names exactly one predicate of near | above | moved | still | speed; near/above take two refs,
//!   moved/still/speed one ref (a bare "<id>[.center|.top|.base]" in moved, still or speed is taken as object:<id>,
//!   canonicalGoals); tol (near, still) and by (above, moved, speed) are numbers; mode "all" | "any"; at an absolute
//!   frame or [f0, f1]; goal names differ; after / before name another goal and no goal waits on itself.
use super::compile::{truthy, with_field};
use super::seam;
use super::validate_common::{is_integer, is_object, keys_of, text, Errs};
use super::validate_parts::PartsOpts;
use super::vocab::{did_you_mean, fmt};
use crate::js::JsVal;
use crate::math as jm;

const SHAPE: &str = "{ name?, near | above | moved | still | speed, tol?, by?, at, mode?, after?, before? }";
fn takes_tol(k: &str) -> bool {
	k == "near" || k == "still"
}
fn takes_by(k: &str) -> bool {
	k == "above" || k == "moved" || k == "speed"
}
fn undef(v: &JsVal) -> bool {
	matches!(v, JsVal::Undef)
}

// tol on above/moved is refused, not mapped: the message names each by that could be meant with the number sent
fn tol_on_by(kind: &str, tol: &JsVal) -> String {
	let v = match tol.num() {
		Some(t) if t.is_finite() && t != 0.0 => t.abs(),
		_ => 0.05,
	};
	let v = jm::num_str(v);
	if kind == "speed" {
		return format!("speed takes by (the point reaches by m/s): use by: {v} (m/s), not tol");
	}
	if kind == "above" {
		format!("above takes by (a.y - b.y >= by, default 0): use by: {v} for a at least {v} m above b, or by: -{v} to let a sit up to {v} m below b, not tol")
	} else {
		format!("moved takes by (the object moves >= by, default 0.05): use by: {v} (metres), not tol")
	}
}
/// /^[a-z]+:/
fn has_kind(s: &str) -> bool {
	let n = s.bytes().take_while(|c| c.is_ascii_lowercase()).count();
	n > 0 && s.as_bytes().get(n) == Some(&b':')
}
fn bare_ref(v: &JsVal) -> bool {
	v.str().is_some_and(|s| !s.is_empty() && !has_kind(s))
}
fn bare_of(g: &JsVal) -> Option<&'static str> {
	["moved", "still", "speed"].into_iter().find(|k| bare_ref(g.get(k)))
}

/// goals with every bare moved, still or speed id written as "object:<id>"; goals itself when none is bare.
pub fn canonical_goals(goals: &JsVal) -> JsVal {
	match goals.arr() {
		Some(list) if list.iter().any(|g| bare_of(g).is_some()) => JsVal::array(
			list.iter()
				.map(|g| match bare_of(g) {
					Some(k) => with_field(g, k, JsVal::Str(format!("object:{}", text(g.get(k))))),
					None => g.clone(),
				})
				.collect(),
		),
		_ => goals.clone(),
	}
}

fn validate_at(errs: &mut Errs, at: &str, v: &JsVal, frames: f64, past: &str) {
	if undef(v) {
		return errs.err(format!("{at} needs at: a frame or [f0, f1] (absolute frames within 0..{})", jm::num_str(frames - 1.0)));
	}
	let range: Vec<JsVal> = match v.arr() {
		Some(a) => a.to_vec(),
		None => vec![v.clone(), v.clone()],
	};
	if !(range.len() == 2 && range.iter().all(is_integer) && range[0].num().unwrap() <= range[1].num().unwrap()) {
		return errs.err(format!("{at}.at must be an integer frame or [f0, f1] with f0 <= f1, got {}", fmt(v)));
	}
	let (a, b) = (range[0].num().unwrap(), range[1].num().unwrap());
	if a < 0.0 || b > frames - 1.0 {
		errs.err(format!("{at}.at = {} is outside 0..{} (spec.frames {}){}", fmt(v), jm::num_str(frames - 1.0), jm::num_str(frames), if b > frames - 1.0 { past } else { "" }));
	}
}

/// The one-ref predicates: an object id or a point ref; moved and still on a point need a span.
fn validate_one_ref(spec: &JsVal, errs: &mut Errs, o: &PartsOpts, at: &str, g: &JsVal, kind: &str) {
	let Some(r) = g.get(kind).str() else {
		return errs.err(format!("{at}.{kind} must be an object id or a point ref (object:<id>[.center|.top|.base], prop:<prop>.<point>, joint:<Bone>, landmark:mouth, anchor:<name>), got {}", fmt(g.get(kind))));
	};
	let env = seam::env();
	let ok = env.check_ref(spec, &mut |m| errs.err(m), o.sk, o.scene, &format!("{at}.{kind}"), r);
	let gat = g.get("at");
	// g.at[0] === g.at[1]
	let strict = |a: Option<&JsVal>, b: Option<&JsVal>| match (a, b) {
		(None | Some(JsVal::Undef), None | Some(JsVal::Undef)) => true,
		(Some(JsVal::Num(x)), Some(JsVal::Num(y))) => x == y,
		(Some(JsVal::Str(x)), Some(JsVal::Str(y))) => x == y,
		(Some(JsVal::Bool(x)), Some(JsVal::Bool(y))) => x == y,
		(Some(JsVal::Null), Some(JsVal::Null)) => true,
		_ => false,
	};
	let one = is_integer(gat) || gat.arr().is_some_and(|a| strict(a.first(), a.get(1)));
	if ok && kind != "speed" && !r.starts_with("object:") && one {
		let how = if kind == "moved" { "how far the point gets" } else { "how far the point strays" };
		errs.err(format!("{at}.{kind} \"{r}\" measures {how} from where it is at at[0], so at must be [f0, f1] with f0 < f1, got {}", fmt(gat)));
	}
}

fn validate_goal(spec: &JsVal, errs: &mut Errs, o: &PartsOpts, g: &JsVal, i: usize, names: &mut Vec<(String, usize)>) {
	let at = format!("goals[{i}]");
	let env = seam::env();
	if !truthy(g) || !matches!(g, JsVal::Obj(_)) {
		return errs.err(format!("{at} must be {SHAPE}, got {}", fmt(g)));
	}
	let goal_fields = env.fields("GOAL_FIELDS");
	for f in keys_of(g) {
		if !goal_fields.contains(&f) {
			errs.unknown(format!("{at} has unknown field \"{f}\"{} (fields: {})", did_you_mean(&f, &goal_fields), goal_fields.join(", ")));
		}
	}
	let name = g.get("name");
	if !undef(name) {
		match name.str().filter(|s| !s.trim().is_empty()) {
			None => errs.err(format!("{at}.name must be a non-empty string, got {}", fmt(name))),
			Some(n) => match names.iter().find(|(m, _)| m == n) {
				Some((_, j)) => errs.err(format!("{at}.name \"{n}\" is already used by goals[{j}]; goal names must differ")),
				None => names.push((n.to_string(), i)),
			},
		}
	}
	let kinds = env.goal_kinds(g);
	let all = env.goal_kind_names();
	if kinds.is_empty() {
		errs.err(format!("{at} needs one predicate: {}", all.join(", ")));
	}
	if kinds.len() > 1 {
		errs.err(format!("{at} names {}; a goal takes exactly one of {} (split it into {} goals)", kinds.join(" and "), all.join(", "), kinds.len()));
	}
	let kind = kinds.first().cloned().unwrap_or_else(|| "undefined".into());
	if kinds.len() == 1 && env.one_ref(&kind) {
		validate_one_ref(spec, errs, o, &at, g, &kind);
	} else if kinds.len() == 1 {
		let pair = g.get(&kind);
		match pair.arr() {
			Some(p) if p.len() == 2 && p.iter().all(|r| r.str().is_some()) => {
				for (j, r) in p.iter().enumerate() {
					env.check_ref(spec, &mut |m| errs.err(m), o.sk, o.scene, &format!("{at}.{kind}[{j}]"), r.str().unwrap());
				}
			}
			_ => errs.err(format!("{at}.{kind} must be [ref, ref] (two point refs), got {}", fmt(pair))),
		}
	}
	let tol = g.get("tol");
	if !undef(tol) {
		if kinds.len() == 1 && !takes_tol(&kind) {
			errs.err(format!("{at}.tol applies to near and still; {}", tol_on_by(&kind, tol)));
		} else if !tol.num().is_some_and(|x| x.is_finite() && x >= 0.0) {
			errs.err(format!("{at}.tol must be a number >= 0 (metres), got {}", fmt(tol)));
		}
	}
	let by = g.get("by");
	if !undef(by) {
		let b = by.num().filter(|x| x.is_finite());
		if kinds.len() == 1 && !takes_by(&kind) {
			errs.err(format!("{at}.by applies to above, moved and speed; {kind} takes tol"));
		} else if b.is_none() || (kind == "moved" && b.unwrap() < 0.0) || (kind == "speed" && b.unwrap() <= 0.0) {
			let what = if kind == "moved" { "number >= 0 (metres)" } else if kind == "speed" { "number > 0 (m/s)" } else { "finite number (metres)" };
			errs.err(format!("{at}.by must be a {what}, got {}", fmt(by)));
		}
	} else if kind == "speed" && kinds.len() == 1 {
		errs.err(format!("{at}.speed needs by: the speed the point must reach, in m/s (e.g. by: 2)"));
	}
	let mode = g.get("mode");
	if !undef(mode) && mode.str() != Some("all") && mode.str() != Some("any") {
		errs.err(format!("{at}.mode must be \"all\" or \"any\", got {}", fmt(mode)));
	}
	validate_at(errs, &at, g.get("at"), o.frames, o.past);
}

/// after/before: each names another goal, and no goal waits on itself; one message per loop.
fn validate_order(goals: &[JsVal], errs: &mut Errs) {
	let env = seam::env();
	let mut names: Vec<(String, usize)> = Vec::new();
	for (i, g) in goals.iter().enumerate() {
		let n = if is_object(g) { env.goal_name(g, i) } else { format!("goals[{i}]") };
		// new Map(...): a later goal of the same name takes it over
		match names.iter_mut().find(|(m, _)| *m == n) {
			Some(slot) => slot.1 = i,
			None => names.push((n, i)),
		}
	}
	let name_list: Vec<String> = names.iter().map(|(n, _)| n.clone()).collect();
	let waits: Vec<Vec<usize>> = goals
		.iter()
		.enumerate()
		.map(|(i, g)| {
			let mut w = Vec::new();
			for side in ["after", "before"] {
				if !is_object(g) || undef(g.get(side)) {
					continue;
				}
				let v = g.get(side);
				let j = v.str().and_then(|s| names.iter().find(|(m, _)| m == s).map(|(_, j)| *j));
				match (v.str(), j) {
					(Some(_), Some(j)) if j == i => errs.err(format!("goals[{i}].{side} names the goal itself; name the goal whose first met frame this one waits for")),
					(Some(_), Some(j)) => w.push(j),
					_ => {
						let hint = v.str().map(|s| did_you_mean(s, &name_list)).unwrap_or_default();
						errs.err(format!("goals[{i}].{side} must name another goal (its name, or goals[<i>] when it has none), got {}{hint}", fmt(v)));
					}
				}
			}
			w
		})
		.collect();
	let mut state = vec![0u8; goals.len()];
	let mut path: Vec<usize> = Vec::new();
	fn visit(i: usize, goals: &[JsVal], waits: &[Vec<usize>], state: &mut Vec<u8>, path: &mut Vec<usize>, errs: &mut Errs) {
		if state[i] == 2 {
			return;
		}
		if state[i] == 1 {
			let env = seam::env();
			let start = path.iter().position(|&j| j == i).unwrap_or(0);
			let mut lp: Vec<String> = path[start..].iter().map(|&j| format!("\"{}\"", env.goal_name(&goals[j], j))).collect();
			lp.push(lp[0].clone());
			return errs.err(format!("goals wait on each other through after/before: {}; one of them must not wait", lp.join(" -> ")));
		}
		state[i] = 1;
		path.push(i);
		for &j in &waits[i] {
			visit(j, goals, waits, state, path, errs);
		}
		path.pop();
		state[i] = 2;
	}
	for i in 0..goals.len() {
		visit(i, goals, &waits, &mut state, &mut path, errs);
	}
}

pub fn validate_goals(spec: &JsVal, errs: &mut Errs, o: &PartsOpts) {
	let goals = spec.get("goals");
	if undef(goals) {
		return;
	}
	let Some(list) = goals.arr() else {
		return errs.err(format!("spec.goals must be an array of goals {SHAPE}, got {}", fmt(goals)));
	};
	let mut names: Vec<(String, usize)> = Vec::new();
	for (i, g) in list.iter().enumerate() {
		validate_goal(spec, errs, o, g, i, &mut names);
	}
	validate_order(list, errs);
}
