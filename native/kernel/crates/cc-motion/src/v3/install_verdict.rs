//! src/motion3/install-verdict.js: install "ifClean" (variant K): does a take with this QA go on over the installed one?
//! A clean take, the first take, any take over one whose QA cannot be measured, and one that beats the installed take
//! (fewer groups, then fewer frame issues). Plain data in and out, so the compile job and the command decide it alike.
use crate::v3::jsv::{present, to_number, truthy};
use cc_doc::Value;

const UNMEASURED: &str = "the installed take's QA could not be measured (it carries no spec, or its spec no longer compiles), so install: \"ifClean\" installed this take";

fn issues(groups: &[Value]) -> f64 {
	groups.iter().fold(0.0, |n, g| n + present(g.get("count")).map_or(1.0, |c| to_number(Some(c))))
}

/// on: { groups } of the installed take (groups null: not measurable), or null when none is on; qa: the new take's.
/// -> { wanted, note? }.
pub fn install_verdict(on: Option<&Value>, qa: &Value) -> Value {
	let wanted = |w: bool| Value::obj(vec![("wanted", Value::Bool(w))]);
	if truthy(qa.get("ok")) || !truthy(on) {
		return wanted(true);
	}
	let on = on.unwrap();
	if !truthy(on.get("groups")) {
		return Value::obj(vec![("wanted", Value::Bool(true)), ("note", Value::str(UNMEASURED))]);
	}
	let was = on.get("groups").and_then(Value::as_arr).unwrap_or(&[]);
	let now = qa.get("groups").and_then(Value::as_arr).unwrap_or(&[]);
	wanted(now.len() < was.len() || (now.len() == was.len() && issues(now) < issues(was)))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn verdicts_as_the_js() {
		let qa = parse(r#"{"ok":false,"groups":[{"count":2}]}"#).unwrap();
		assert_eq!(install_verdict(None, &qa).to_json(), r#"{"wanted":true}"#);
		assert_eq!(install_verdict(Some(&parse(r#"{"groups":null}"#).unwrap()), &qa).get("note").is_some(), true);
		assert_eq!(install_verdict(Some(&parse(r#"{"groups":[{"count":3}]}"#).unwrap()), &qa).to_json(), r#"{"wanted":true}"#);
		assert_eq!(install_verdict(Some(&parse(r#"{"groups":[{}]}"#).unwrap()), &qa).to_json(), r#"{"wanted":false}"#);
	}
}
