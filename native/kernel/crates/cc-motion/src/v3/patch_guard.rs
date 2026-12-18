//! src/motion3/patch-guard.js: two checks on a base + patch compile:
//!   PATCH_TOO_BROAD  more than 6 ops, or /anchors or /fix mixed with key edits: a note; the patch is still applied
//!   keepFill         the patch moved channels of one authored key by a little (< 3 cm, < 5 deg, < 0.1 on a pole): the
//!                    gaps beside it keep their fill keys instead of running the model again
use crate::v3::bricks::fill_src::is_fill_key;
use crate::v3::jsv::{self, js_string, present, same, spread};
use cc_doc::Value;

const MAX_OPS: usize = 6;
const POSITION: f64 = 0.03;
const ANGLE: f64 = 5.0;
const POLE: f64 = 0.1;
const WEIGHT: f64 = 0.1;

/// `String(op?.path ?? "").split("/")[1] ?? ""`.
fn head(op: &Value) -> String {
	let path = match present(op.get("path")) {
		Some(p) => js_string(Some(p)),
		None => String::new(),
	};
	path.split('/').nth(1).unwrap_or("").to_string()
}

/// The PATCH_TOO_BROAD note for a patch, or None.
pub fn patch_too_broad(patch: &Value) -> Option<String> {
	let ops = patch.as_arr()?;
	let heads: Vec<String> = ops.iter().map(head).collect();
	let has = |h: &str| heads.iter().any(|x| x == h);
	let mixed: Vec<&str> = if has("keys") { ["anchors", "fix"].into_iter().filter(|h| has(h)).collect() } else { Vec::new() };
	let mut why = Vec::new();
	if ops.len() > MAX_OPS {
		why.push(format!("{} ops", ops.len()));
	}
	if !mixed.is_empty() {
		why.push(format!("/{} mixed with key edits", mixed.join(" and /")));
	}
	(!why.is_empty()).then(|| format!("PATCH_TOO_BROAD {}: applied, but a fix touches only the key and channel the group's cause names, at most 2 ops per round; anchors or fix changes go in their own round", why.join("; ")))
}

fn small(ch: &str, a: &Value, b: &Value) -> bool {
	if let (Value::Arr(x), Value::Arr(y)) = (a, b) {
		if x.len() == y.len() && x.iter().chain(y.iter()).all(|v| v.as_finite().is_some()) {
			let d: Vec<f64> = x.iter().zip(y).map(|(p, q)| p.as_f64().unwrap() - q.as_f64().unwrap()).collect();
			let pole = ch.starts_with("knee_") || ch.starts_with("elbow_");
			return cc_doc::math::hypot_of(&d) < if pole { POLE } else { POSITION };
		}
	}
	match (a.as_finite(), b.as_finite()) {
		(Some(x), Some(y)) => (x - y).abs() < if ch.starts_with("armw_") { WEIGHT } else { ANGLE },
		_ => false,
	}
}

/// `{ ...v, [field]: 0 }`.
fn blank(v: &Value, field: &str) -> Value {
	let mut out = spread(&[v]);
	out.set(field, Value::Num(0.0));
	out
}

/// True when after differs from before only in the channels of one authored key, each by a little.
pub fn small_key_patch(before: &Value, after: &Value) -> bool {
	let (Some(bk), Some(ak)) = (before.get("keys").and_then(Value::as_arr), after.get("keys").and_then(Value::as_arr)) else { return false };
	if bk.len() != ak.len() || !same(Some(&blank(before, "keys")), Some(&blank(after, "keys"))) {
		return false;
	}
	let changed: Vec<(&Value, &Value)> = bk.iter().zip(ak).filter(|(a, b)| !same(Some(a), Some(b))).collect();
	if changed.len() != 1 {
		return false;
	}
	let (a, b) = changed[0];
	let empty = Value::Obj(Vec::new());
	let sa = present(a.get("set")).unwrap_or(&empty);
	let sb = present(b.get("set")).unwrap_or(&empty);
	if is_fill_key(a) || !same(Some(&blank(a, "set")), Some(&blank(b, "set"))) {
		return false;
	}
	let mut chs = jsv::keys(Some(sa));
	for k in jsv::keys(Some(sb)) {
		if !chs.contains(&k) {
			chs.push(k);
		}
	}
	chs.iter().all(|ch| {
		let (x, y) = (sa.get(ch), sb.get(ch));
		same(x, y) || matches!((x, y), (Some(x), Some(y)) if small(ch, x, y))
	})
}

/// The fill a small one-key patch keeps (motion3.js uses it in place of autoFill), or None when the gaps fill again.
pub fn kept_fill(before: &Value, after: &Value) -> Option<Value> {
	let keys = after.get("keys").and_then(Value::as_arr)?;
	if !keys.iter().any(is_fill_key) || !small_key_patch(before, after) {
		return None;
	}
	Some(Value::obj(vec![
		("kept", Value::Bool(true)),
		("keys", Value::Num(keys.iter().filter(|k| is_fill_key(k)).count() as f64)),
		("note", Value::str("a small patch on one authored key keeps the fill keys beside it (no re-fill)")),
	]))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn guards_as_the_js() {
		let broad = parse(r#"[{"op":"add","path":"/keys/0"},{"op":"add","path":"/anchors/x"}]"#).unwrap();
		assert_eq!(patch_too_broad(&broad).unwrap(), "PATCH_TOO_BROAD /anchors mixed with key edits: applied, but a fix touches only the key and channel the group's cause names, at most 2 ops per round; anchors or fix changes go in their own round");
		assert_eq!(patch_too_broad(&parse(r#"[{"op":"add","path":"/keys/0"}]"#).unwrap()), None);
		let before = parse(r#"{"keys":[{"f":0,"set":{"hand_l":[0,1,0]}},{"f":10,"src":"fill#00000000.00000000","set":{}}]}"#).unwrap();
		let after = parse(r#"{"keys":[{"f":0,"set":{"hand_l":[0.01,1,0]}},{"f":10,"src":"fill#00000000.00000000","set":{}}]}"#).unwrap();
		assert_eq!(kept_fill(&before, &after).unwrap().get("keys"), Some(&Value::Num(1.0)));
		let far = parse(r#"{"keys":[{"f":0,"set":{"hand_l":[0.5,1,0]}},{"f":10,"src":"fill#00000000.00000000","set":{}}]}"#).unwrap();
		assert!(kept_fill(&before, &far).is_none());
	}
}
