//! src/motion3/delta.js (C7): what changed against a base spec's QA. Groups match by severity group_key (kind + subject
//! with the numbers as "#"); groups that share a key are summed into one entry.
//!   resolved   a key in the base only
//!   new        a key in this compile only
//!   worse      a key in both whose severity rose by DELTA_STEP (5 %) or more of the base severity
//!   better     a key in both whose severity fell by DELTA_STEP or more
//! keys lists at most DELTA_KEYS groupKeys of resolved, new and worse, most severe first; the counts are complete.
use crate::v3::jsv;
use crate::v3::qa::seam_b::Group;
use crate::v3::qa::severity::{group_key, severity_of};
use cc_doc::Value;

const DELTA_STEP: f64 = 0.05;
const DELTA_KEYS: usize = 6;

/// The fields of a JSON group that severity reads.
fn as_group(g: &Value) -> Group {
	let n = |k: &str| jsv::to_number(g.get(k));
	Group { kind: jsv::js_string(g.get("kind")), count: n("count"), worst: n("worst"), limit: n("limit"), ..Default::default() }
}

/// groups -> (groupKey, summed severity), in first-seen order.
fn by_key(groups: &[Value]) -> Vec<(String, f64)> {
	let mut m: Vec<(String, f64)> = Vec::new();
	for g in groups {
		let k = group_key(&jsv::js_string(g.get("kind")), &jsv::js_string(g.get("subject")));
		let s = g.get("severity").and_then(Value::as_finite).unwrap_or_else(|| severity_of(&as_group(g)));
		match m.iter_mut().find(|(x, _)| *x == k) {
			Some(slot) => slot.1 += s,
			None => m.push((k, 0.0 + s)),
		}
	}
	m
}

/// The first DELTA_KEYS keys of [key, weight] rows, the heaviest first (ties keep their order).
fn top(rows: &[(String, f64)]) -> Value {
	let mut r: Vec<&(String, f64)> = rows.iter().collect();
	r.sort_by(|a, b| jsv::order(b.1 - a.1));
	Value::Arr(r.into_iter().take(DELTA_KEYS).map(|(k, _)| Value::str(k.clone())).collect())
}

/// deltaOf(baseGroups, groups, baseId) -> { base, resolved, new, worse, better, keys: { resolved, new, worse } }.
pub fn delta_of(base_groups: &[Value], groups: &[Value], base_id: &Value) -> Value {
	let (before, after) = (by_key(base_groups), by_key(groups));
	let find = |m: &[(String, f64)], k: &str| m.iter().find(|(x, _)| x == k).map(|(_, s)| *s);
	let (mut resolved, mut added, mut worse) = (Vec::new(), Vec::new(), Vec::new());
	let mut better = 0;
	for (k, s) in &before {
		if find(&after, k).is_none() {
			resolved.push((k.clone(), *s));
		}
	}
	for (k, s) in &after {
		let Some(b) = find(&before, k) else {
			added.push((k.clone(), *s));
			continue;
		};
		let step = DELTA_STEP * jsv::max(b.abs(), 0.01);
		if s - b >= step - 1e-9 {
			worse.push((k.clone(), s - b));
		} else if b - s >= step - 1e-9 {
			better += 1;
		}
	}
	Value::obj(vec![
		("base", base_id.clone()),
		("resolved", Value::Num(resolved.len() as f64)),
		("new", Value::Num(added.len() as f64)),
		("worse", Value::Num(worse.len() as f64)),
		("better", Value::Num(better as f64)),
		("keys", Value::obj(vec![("resolved", top(&resolved)), ("new", top(&added)), ("worse", top(&worse))])),
	])
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn delta_as_the_js() {
		let base = parse(r#"[{"kind":"BODY","subject":"hand 3 cm","severity":2},{"kind":"FOOT","subject":"slides f10","severity":1},{"kind":"SELF","subject":"x","severity":1}]"#).unwrap();
		let now = parse(r#"[{"kind":"BODY","subject":"hand 5 cm","severity":3},{"kind":"GOAL","subject":"g","severity":4},{"kind":"SELF","subject":"x","severity":0.5}]"#).unwrap();
		let d = delta_of(base.as_arr().unwrap(), now.as_arr().unwrap(), &Value::str("spec-000000000000"));
		assert_eq!(d.to_json(), r#"{"base":"spec-000000000000","resolved":1,"new":1,"worse":1,"better":1,"keys":{"resolved":["FOOT slides f#"],"new":["GOAL g"],"worse":["BODY hand # cm"]}}"#);
	}
}
