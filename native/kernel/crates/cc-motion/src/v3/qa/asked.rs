//! qa/asked.js: measured, not judged (output.observations.asked): what the spec asked against what the take did, one
//! line each:
//!   use[i] <skill>[ <side> <anchor>] f<a>-<b>: at [x, z] yaw <deg>[ (asked <deg>)][; to [x, z]: <m> m short|past[, ...]]
//!   <contact name> f<a>-<b>: gap <cm> f<f> .. <cm> f<f> (tol <cm>)[; palm centre <cm> .. <cm> (needs <= 4)]
//!   goal <name> f<f>: <ref> [x, y, z], <ref> [x, y, z][; best <m> f<f>]
//! An object ref is a point of the AABB of its boxes (refs.js), so a line names which. Frames are absolute and follow
//! a retime (out.timeMap); metres to 3 decimals.
use super::fmt::m3;
use super::goals::{goal_kinds, goal_name, moved_ref, vstr, GoalResult};
use super::grasp_checks::palm_gap_at;
use super::host::*;
use crate::math as jm;
use cc_doc::Value;

const MAX_SKILLS: usize = 8;
const MAX_CONTACTS: usize = 6;
const MAX_GOALS: usize = 8;
const OFF: f64 = 0.05;
const YAW_OFF: f64 = 5.0;

fn v3s(p: &[f64]) -> String {
	format!("[{}]", p.iter().map(|x| ns(m3(*x))).collect::<Vec<_>>().join(", "))
}
fn cm(v: f64) -> String {
	ns(jm::round(v * 1000.0) / 10.0)
}
fn wrap(d: f64) -> f64 {
	jm::rem(jm::rem(d, 360.0) + 540.0, 360.0) - 180.0
}
fn meaning(which: &str) -> &'static str {
	match which {
		"top" => " (box top)",
		"base" => " (box base)",
		"rim" => " (opening)",
		_ => " (box centre)",
	}
}

/// A ref with what an object point is: "object:cup.top (box top)".
fn named(r: &str, bare: bool) -> String {
	let Some(body) = r.strip_prefix("object:") else { return r.to_string() };
	if body.is_empty() {
		return r.to_string();
	}
	let which = ["center", "top", "base", "rim"].into_iter().find(|w| body.len() > w.len() + 1 && body.ends_with(&format!(".{w}")));
	match which {
		Some(w) => format!("{r}{}", meaning(w)),
		None => format!("{r}{}", if bare { " (surface)" } else { meaning("center") }),
	}
}

/// The feet's midpoint [x, z] and the heading at absolute frame f, or None outside the compiled window.
fn stand_at(out: &dyn Out, f: i64) -> Option<([f64; 2], f64)> {
	let fr = usize::try_from(f - out.f0()).ok().and_then(|i| out.frames().get(i))?;
	let sk = out.sk();
	let (l, r) = (fr.s.p[sk.ix("LeftFoot")], fr.s.p[sk.ix("RightFoot")]);
	Some(([(l[0] + r[0]) / 2.0, (l[2] + r[2]) / 2.0], num(get(&fr.c, "yaw")).unwrap_or(0.0)))
}

fn skill_line(out: &dyn Out, u: &Value, i: usize, use_: &Value) -> Option<String> {
	let last = out.frame_count() as f64 - 1.0;
	let clampf = |f: f64| jm::max(0.0, jm::min(last, jm::round(out.time_map(f)))) as i64;
	let uf0 = num(get(u, "f0")).unwrap_or(f64::NAN);
	let a = clampf(uf0);
	let b = clampf(num(get(u, "end")).unwrap_or(uf0));
	let (end_at, end_yaw) = stand_at(out, b)?;
	let args = get(use_, "args");
	let side = if truthy(get(args, "side")) { format!(" {}", vstr(get(args, "side"))) } else { String::new() };
	let anchor = if truthy(get(args, "anchor")) { format!(" {}", vstr(get(args, "anchor"))) } else { String::new() };
	let mut line = format!("use[{i}] {}{side}{anchor} f{a}-{b}: at {} yaw {}", vstr(get(u, "skill")), v3s(&end_at), ns(jm::round(wrap(end_yaw))));
	let h = get(args, "heading");
	let heading = match h.as_arr() {
		Some(a) => a.last().unwrap_or(&NULL),
		None => h,
	};
	if let Some(hd) = num(heading) {
		if wrap(end_yaw - hd).abs() > YAW_OFF {
			line += &format!(" (asked {})", ns(hd));
		}
	}
	let to = get(args, "to");
	let goal: Option<[f64; 2]> = if let Some(t) = to.as_arr() {
		let n = |v: Option<&Value>| v.and_then(num).unwrap_or(f64::NAN);
		Some([n(t.first()), n(t.last())])
	} else if is_arr(get(args, "at")) && !truthy(get(u, "placed")) {
		let at_ = get(args, "at");
		Some([num(at(at_, 0)).unwrap_or(f64::NAN), num(at(at_, 1)).unwrap_or(f64::NAN)])
	} else {
		None
	};
	if let Some(goal) = goal {
		let d = [end_at[0] - goal[0], end_at[1] - goal[1]];
		let off = jm::hypot(&d);
		if off > OFF {
			let start = if truthy(to) { stand_at(out, a) } else { None };
			let dir = start.and_then(|(s_at, _)| {
				let v = [goal[0] - s_at[0], goal[1] - s_at[1]];
				(jm::hypot(&v) > 1e-6).then(|| [v[0] / jm::hypot(&v), v[1] / jm::hypot(&v)])
			});
			let how = match dir {
				Some(dir) => {
					let along = d[0] * dir[0] + d[1] * dir[1];
					let aside = (d[0] * dir[1] - d[1] * dir[0]).abs();
					format!("{} m {}{}", ns(m3(along.abs())), if along < 0.0 { "short" } else { "past" }, if aside > OFF { format!(", {} m aside", ns(m3(aside))) } else { String::new() })
				}
				None => format!("{} m off", ns(m3(off))),
			};
			let steps = if truthy(to) && args.get("steps").is_some() { ", args.steps set the distance (to only aims)" } else { "" };
			line += &format!("; {} {}: {how}{steps}", if truthy(to) { "to" } else { "at" }, v3s(&goal));
		}
	}
	Some(line)
}

/// The hand and the object of a power grip a contact's target anchor takes ((k, id)), or None.
fn power_grip(out: &dyn Out, k: &Value) -> Option<(String, String)> {
	let spec = out.spec();
	let anchor = s(get(k, "target")).and_then(|t| t.strip_prefix("anchor:")).filter(|n| !n.is_empty())?;
	let a = get(get(spec, "anchors"), anchor);
	let prop = s(get(k, "point")).and_then(|p| p.strip_prefix("prop:")).and_then(|p| p.split_once('.')).map(|(n, _)| n).filter(|n| !n.is_empty())?;
	let hand = s(get(get(get(spec, "props"), prop), "hand"))?;
	(s(get(a, "kind")) == Some("object") && s(get(a, "grasp")) == Some("power") && (hand == "l" || hand == "r")).then(|| (hand.to_string(), vstr(get(a, "object"))))
}

fn contact_line(out: &dyn Out, k: &Value) -> String {
	let f0 = out.f0();
	let grip = power_grip(out, k);
	let (mut lo, mut hi): (Option<(f64, i64)>, Option<(f64, i64)>) = (None, None);
	let (mut first, mut last_on, mut palm): (Option<i64>, i64, Option<(f64, f64)>) = (None, 0, None);
	let when = get(k, "when");
	for f in 0..out.frames().len() {
		if !out.active(f, when) {
			continue;
		}
		let af = f as i64 + f0;
		first.get_or_insert(af);
		last_on = af;
		if let Some((hk, id)) = &grip {
			if let Some(p) = palm_gap_at(out, hk, id, af) {
				palm = Some(match palm {
					Some((a, b)) => (jm::min(a, p), jm::max(b, p)),
					None => (p, p),
				});
			}
		}
		let Some(e) = out.contact_gap(f, k) else { continue };
		if lo.is_none_or(|l| e < l.0) {
			lo = Some((e, af));
		}
		if hi.is_none_or(|h| e > h.0) {
			hi = Some((e, af));
		}
	}
	let name = vstr(get(k, "name"));
	let Some(first) = first else {
		let why = if let Some(w) = s(when) { format!(" ({w} never > 0.99)") } else { String::new() };
		return format!("{name}: never on{why}");
	};
	let gap = match (lo, hi) {
		(Some(lo), Some(hi)) => format!("{} cm f{} .. {} cm f{}", cm(lo.0), lo.1, cm(hi.0), hi.1),
		_ => "unknown".into(),
	};
	let tol = num(get(k, "tol")).unwrap_or(0.01);
	let palm = palm.map_or(String::new(), |(a, b)| format!("; palm centre {} .. {} cm (needs <= 4)", cm(a), cm(b)));
	format!("{name} f{first}-{last_on}: gap {gap} (tol {}){palm}", cm(tol))
}

fn goal_line(out: &dyn Out, g: &Value, i: usize, result: Option<&GoalResult>) -> Option<String> {
	let kind = goal_kinds(g).first().copied().unwrap_or("");
	let result = result?;
	let at_f = result.at?;
	if !(kind == "near" || kind == "above" || (!result.ok && (kind == "moved" || kind == "still"))) {
		return None;
	}
	let refs: Vec<String> = if kind == "near" || kind == "above" {
		arr(get(g, kind)).iter().map(vstr).collect()
	} else {
		let r = vstr(get(g, kind));
		vec![moved_ref(&if r.contains(':') { r.clone() } else { format!("object:{r}") })]
	};
	let mut pts = Vec::new();
	for r in &refs {
		pts.push((r.clone(), out.ref_point(at_f, r)?));
	}
	let mut line = format!("goal {} f{at_f}: {}", goal_name(g, i), pts.iter().map(|(r, p)| format!("{} {}", named(r, kind == "near"), v3s(p))).collect::<Vec<_>>().join(", "));
	let at_ = get(g, "at");
	let mode = s(get(g, "mode")).unwrap_or("all");
	if kind == "near" && is_arr(at_) && at(at_, 0) != at(at_, 1) && mode == "all" {
		let f0 = out.f0();
		let (a0, a1) = (num(at(at_, 0)).unwrap_or(f64::NAN), num(at(at_, 1)).unwrap_or(f64::NAN));
		let mut best: Option<(f64, i64)> = None;
		let mut f = jm::max(a0, f0 as f64);
		let hi = jm::min(a1, (f0 + out.frames().len() as i64 - 1) as f64);
		let near = get(g, "near");
		while f <= hi {
			if let Some(d) = out.ref_distance(f as i64, &vstr(at(near, 0)), &vstr(at(near, 1))) {
				if best.is_none_or(|b| d < b.0) {
					best = Some((d, f as i64));
				}
			}
			f += 1.0;
		}
		if let Some(b) = best.filter(|b| b.1 != at_f) {
			line += &format!("; best {} f{}", ns(m3(b.0)), b.1);
		}
	}
	Some(line)
}

/// observeAsked's input: used = the skills expandUse ran, use = the spec's own use entries (their args are what was
/// asked), checks = the measured checks, goals = the expanded spec's goals and results = qa.goals.
pub struct Asked<'a> {
	pub used: &'a [Value],
	pub use_: &'a [Value],
	pub checks: &'a Value,
	pub goals: &'a [Value],
	pub results: &'a [GoalResult],
}

/// observeAsked(out, { used, use, checks, goals, results }) -> lines, or None when there are none.
pub fn observe_asked(out: &dyn Out, a: &Asked) -> Option<Vec<String>> {
	let by_name = |n: &str| a.results.iter().rev().find(|r| r.name == n);
	let mut lines: Vec<String> = Vec::new();
	for (i, u) in a.used.iter().take(MAX_SKILLS).enumerate() {
		if let Some(l) = skill_line(out, u, i, a.use_.get(i).unwrap_or(&NULL)) {
			lines.push(l);
		}
	}
	for k in arr(get(a.checks, "contacts")).iter().take(MAX_CONTACTS) {
		lines.push(contact_line(out, k));
	}
	let goals: Vec<String> = a.goals.iter().enumerate().filter_map(|(i, g)| goal_line(out, g, i, by_name(&goal_name(g, i)))).take(MAX_GOALS).collect();
	lines.extend(goals);
	lines.retain(|l| !l.is_empty());
	if lines.is_empty() {
		None
	} else {
		Some(lines)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn words() {
		assert_eq!(named("object:cup.top", false), "object:cup.top (box top)");
		assert_eq!(named("object:cup", true), "object:cup (surface)");
		assert_eq!(named("object:cup", false), "object:cup (box centre)");
		assert_eq!(named("landmark:mouth", false), "landmark:mouth");
		assert_eq!(wrap(190.0), -170.0);
		assert_eq!(wrap(-190.0), 170.0);
		assert_eq!(cm(0.01234), "1.2");
		assert_eq!(v3s(&[1.0, -0.0001]), "[1, 0]");
	}
}
