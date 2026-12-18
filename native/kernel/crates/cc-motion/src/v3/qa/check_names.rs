//! qa/check-names.js: unnamed checks get a name from their place in the agent's own spec ("contacts[0]"), so their QA
//! groups say which check failed and two unnamed checks stay two groups (severity.js groupKey keeps a bracketed
//! index). Runs on a copy before the skills expand, so skill checks keep theirs.
use super::host::{get, is_obj};
use cc_doc::Value;

const NAMED: [&str; 5] = ["contacts", "orient", "below", "clearance", "appear"];

fn unnamed(e: &Value) -> bool {
	is_obj(e) && e.get("name").is_none()
}

/// spec -> a copy whose unnamed spec.checks entries are named "<list>[<index>]" (spec when none are).
pub fn name_checks(spec: &Value) -> Value {
	let c = get(spec, "checks");
	if !is_obj(c) || !NAMED.iter().any(|k| get(c, k).as_arr().is_some_and(|a| a.iter().any(unnamed))) {
		return spec.clone();
	}
	let mut checks = c.clone();
	for k in NAMED {
		if let Some(list) = get(c, k).as_arr() {
			let named = list
				.iter()
				.enumerate()
				.map(|(i, e)| {
					if unnamed(e) {
						let mut e = e.clone();
						e.set("name", Value::str(format!("{k}[{i}]")));
						e
					} else {
						e.clone()
					}
				})
				.collect();
			checks.set(k, Value::Arr(named));
		}
	}
	let mut out = spec.clone();
	out.set("checks", checks);
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn names_unnamed_entries() {
		let spec = cc_doc::json::parse(r#"{"fps":24,"checks":{"contacts":[{"a":1},{"name":"x"}],"orient":[{}]}}"#).unwrap();
		let out = name_checks(&spec);
		assert_eq!(out.to_json(), r#"{"fps":24,"checks":{"contacts":[{"a":1,"name":"contacts[0]"},{"name":"x"}],"orient":[{"name":"orient[0]"}]}}"#);
		let plain = cc_doc::json::parse(r#"{"checks":{"contacts":[{"name":"x"}]}}"#).unwrap();
		assert_eq!(name_checks(&plain), plain);
	}
}
