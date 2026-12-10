//! src/motion3/hybrid-hint.js: a hybrid project's rig take that stopped paying: the compile result says so in one line,
//! so the agent proposes capsule figures before more repairs instead of reading output.stuck as advisory.
use crate::v3::jsv::truthy;
use cc_doc::Value;

/// QA group kinds that a rig rarely repairs by more compiles: contact, collision, balance, body.
pub const HYBRID_HARD_KINDS: [&str; 5] = ["LOAD", "COLLIDE", "BODY", "SELF", "PERSON"];
pub const HYBRID_CAPSULE_HINT: &str = "hybrid project: propose capsule figures to the user before more repairs";

/// The hint for a compile in a project with this castStyle, or None. It fires in a hybrid project only on a failing take
/// (qa.ok false), when the repair watch said stuck or cap, or when the worst non-GOAL group (qa.groups is ranked) is
/// hard. args: { stuck, qa, polish }.
pub fn hybrid_capsule_hint(cast_style: Option<&Value>, args: &Value) -> Option<&'static str> {
	let qa = args.get("qa");
	if cast_style.and_then(Value::as_str) != Some("hybrid") || qa.and_then(|q| q.get("ok")) != Some(&Value::Bool(false)) || truthy(args.get("polish")) {
		return None;
	}
	let groups = qa.and_then(|q| q.get("groups")).and_then(Value::as_arr).unwrap_or(&[]);
	let top = groups.iter().find(|g| g.get("kind").and_then(Value::as_str) != Some("GOAL"));
	let hard = top.and_then(|g| g.get("kind")).and_then(Value::as_str).map_or(false, |k| HYBRID_HARD_KINDS.contains(&k));
	(truthy(args.get("stuck")) || hard).then_some(HYBRID_CAPSULE_HINT)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn fires_only_on_a_failing_hybrid_take() {
		let hybrid = Value::str("hybrid");
		let a = parse(r#"{"qa":{"ok":false,"groups":[{"kind":"GOAL"},{"kind":"BODY"}]}}"#).unwrap();
		assert_eq!(hybrid_capsule_hint(Some(&hybrid), &a), Some(HYBRID_CAPSULE_HINT));
		assert_eq!(hybrid_capsule_hint(Some(&Value::str("rig")), &a), None);
		let b = parse(r#"{"qa":{"ok":false,"groups":[{"kind":"FOOT"}]},"polish":false}"#).unwrap();
		assert_eq!(hybrid_capsule_hint(Some(&hybrid), &b), None);
		let c = parse(r#"{"stuck":"cap","qa":{"ok":false,"groups":[]}}"#).unwrap();
		assert_eq!(hybrid_capsule_hint(Some(&hybrid), &c), Some(HYBRID_CAPSULE_HINT));
	}
}
