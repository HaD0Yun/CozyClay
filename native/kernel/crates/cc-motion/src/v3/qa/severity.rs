//! src/motion3/qa/severity.js (C6): how bad a QA issue group is, one formula for the agent (qa.groups order and
//! severity), the open-parameter search and repair: the issue count weighted by how far the worst issue is past its
//! limit, at most 4x. A group is a JSON object { kind, subject, count, worst, limit, ... }.
use crate::v3::jsv::{self, js_string, to_number, word};
use cc_doc::math::round;
use cc_doc::Value;

/// Kinds whose value must stay ABOVE the limit (a cosine, a drop, a clearance).
pub const LOW_IS_BAD: [&str; 3] = ["ORIENT", "BELOW", "CLEARANCE"];

fn num(g: &Value, k: &str) -> f64 {
	to_number(g.get(k))
}

/// How far the worst issue of group g is past its limit (>= 0, in the kind's unit).
pub fn excess_of(g: &Value) -> f64 {
	let low = g.get("kind").and_then(Value::as_str).map_or(false, |k| LOW_IS_BAD.contains(&k));
	jsv::max(0.0, if low { num(g, "limit") - num(g, "worst") } else { num(g, "worst") - num(g, "limit") })
}

/// Unrounded severity; the search sums these as its cost.
pub fn weight_of(g: &Value) -> f64 {
	num(g, "count") * (1.0 + jsv::min(3.0, excess_of(g) / jsv::max(num(g, "limit").abs(), 0.01)))
}

/// Severity of group g, rounded to 2 decimals.
pub fn severity_of(g: &Value) -> f64 {
	round(weight_of(g) * 100.0) / 100.0
}

/// MEASURE = /(?<![\w\-.[])[-+]?\d+(\.\d+)?|\bf\d+\b/g, replaced by "#" (a frame "f12" by "f#").
fn measures_out(text: &str) -> String {
	let c: Vec<char> = text.chars().collect();
	let digit = |i: usize| c.get(i).map_or(false, |x| x.is_ascii_digit());
	let mut out = String::new();
	let mut p = 0;
	while p < c.len() {
		// alternative 1: not after a word character, '-', '.' or '['; an optional sign, digits, an optional fraction
		let behind_ok = p == 0 || !(word(c[p - 1]) || matches!(c[p - 1], '-' | '.' | '['));
		if behind_ok {
			let mut q = p;
			if matches!(c[q], '-' | '+') {
				q += 1;
			}
			if digit(q) {
				while digit(q) {
					q += 1;
				}
				if c.get(q) == Some(&'.') && digit(q + 1) {
					q += 1;
					while digit(q) {
						q += 1;
					}
				}
				out.push('#');
				p = q;
				continue;
			}
		}
		// alternative 2: \bf\d+\b
		if c[p] == 'f' && (p == 0 || !word(c[p - 1])) && digit(p + 1) {
			let mut q = p + 1;
			while digit(q) {
				q += 1;
			}
			if q == c.len() || !word(c[q]) {
				out.push_str("f#");
				p = q;
				continue;
			}
		}
		out.push(c[p]);
		p += 1;
	}
	out
}

/// The grouping key of an issue (kind + subject): every measurement in the subject becomes "#", so one problem at
/// many frames and depths is one group. Digits that are part of a name stay, and so does the "<name>: " prefix.
pub fn group_key(g: &Value) -> String {
	let subject = js_string(g.get("subject"));
	let (head, rest) = match subject.find(": ") {
		Some(cut) => subject.split_at(cut + 2),
		None => ("", subject.as_str()),
	};
	format!("{} {}{}", js_string(g.get("kind")), head, measures_out(rest))
}

/// Adds excess (4 decimals) and severity to every group and returns them ordered: GOAL groups first, then severity,
/// then count, both descending (ties keep their order).
pub fn rank_groups(groups: &mut Vec<Value>) {
	for g in groups.iter_mut() {
		let excess = round(excess_of(g) * 1e4) / 1e4;
		let severity = severity_of(g);
		g.set("excess", Value::Num(excess));
		g.set("severity", Value::Num(severity));
	}
	let goal = |g: &Value| (g.get("kind").and_then(Value::as_str) == Some("GOAL")) as u8 as f64;
	groups.sort_by(|a, b| {
		for d in [goal(b) - goal(a), num(b, "severity") - num(a, "severity"), num(b, "count") - num(a, "count")] {
			// `x || y`: a 0 or NaN goes on to the next
			if d != 0.0 && !d.is_nan() {
				return jsv::order(d);
			}
		}
		std::cmp::Ordering::Equal
	});
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn keys_and_severity_as_the_js() {
		let g = parse(r#"{"kind":"BODY","subject":"hand_l 12.0 cm into cube-6 at f150","count":3,"worst":0.05,"limit":0.02}"#).unwrap();
		assert_eq!(group_key(&g), "BODY hand_l # cm into cube-6 at f#");
		assert_eq!(severity_of(&g), 7.5);
		let n = parse(r#"{"kind":"GOAL","subject":"cup lifted: 0.30 m short, contacts[1]","count":1,"worst":1,"limit":0}"#).unwrap();
		assert_eq!(group_key(&n), "GOAL cup lifted: # m short, contacts[1]");
		let o = parse(r#"{"kind":"ORIENT","subject":"x -0.30 LeftHandIndex3","count":2,"worst":0.5,"limit":0.8}"#).unwrap();
		assert_eq!(group_key(&o), "ORIENT x # LeftHandIndex3");
		assert_eq!(excess_of(&o), 0.30000000000000004);
		let mut groups = vec![g, n, o];
		rank_groups(&mut groups);
		assert_eq!(groups[0].get("kind").and_then(Value::as_str), Some("GOAL"));
		assert_eq!(groups[1].get("kind").and_then(Value::as_str), Some("BODY"));
	}
}
