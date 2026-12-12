//! Port of `src/motion3/qa/checks.js` (193 lines at 7ce50923), lane pose-drag. Only `allowance` is reached by pose
//! editing (ik-drag.js reads a take's person allowances through it), so only it is ported; kneeFront, worldChecks and
//! generalChecks belong to the old motion tool's QA and stay with its importers (PORT-pose.md, not ported).
use crate::trace::{self, Call, Res, TVal};

/// `allowance(allow, part, obj)`: the depth of the first allow entry whose part is a prefix of `part` and whose
/// object is `obj` or a `prefix*` pattern that `obj` starts with; null when none matches.
pub fn allowance(allow: &TVal, part: &str, obj: &str) -> TVal {
	let list: &[TVal] = match allow {
		TVal::Arr(v) | TVal::Set(v) => v,
		_ => &[],
	};
	for a in list {
		// JS String.prototype.startsWith coerces its argument: an entry without `part` tests the prefix "undefined"
		let prefix = js_text(a.get("part"));
		if !part.starts_with(prefix.as_str()) {
			continue;
		}
		let object = a.get("object");
		let hit = match object {
			TVal::Str(o) => o == obj || (o.ends_with('*') && obj.starts_with(&o[..o.len() - 1])),
			// a.object.endsWith on a value that is not a string throws in JS; such an entry never matches here
			_ => false,
		};
		if hit {
			return a.get("depth").clone();
		}
	}
	TVal::Null
}

/// JS `String(value)` for the values an allow entry can carry.
fn js_text(v: &TVal) -> String {
	match v {
		TVal::Str(s) => s.clone(),
		TVal::Undef => "undefined".into(),
		TVal::Null => "null".into(),
		TVal::Bool(b) => b.to_string(),
		TVal::Num(n) => crate::m::motion_physics_review::js_number(*n),
		_ => "[object Object]".into(),
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("allowance", |c: &mut Call| -> Res<TVal> { Ok(allowance(c.arg(0), trace::string(c.arg(1)), trace::string(c.arg(2)))) }),
];

#[cfg(test)]
mod tests {
	use super::*;
	fn entry(part: &str, object: &str, depth: f64) -> TVal {
		TVal::Obj(vec![("part".into(), TVal::Str(part.into())), ("object".into(), TVal::Str(object.into())), ("depth".into(), TVal::Num(depth))])
	}
	#[test]
	fn prefix_and_wildcard() {
		let allow = TVal::Arr(vec![entry("hand", "person:b", 0.02), entry("uarm", "person:*", 0.05)]);
		assert_eq!(allowance(&allow, "hand_l", "person:b"), TVal::Num(0.02));
		assert_eq!(allowance(&allow, "uarm_r", "person:c"), TVal::Num(0.05));
		assert_eq!(allowance(&allow, "farm_r", "person:c"), TVal::Null);
		assert_eq!(allowance(&TVal::Null, "farm_r", "person:c"), TVal::Null);
	}
}
