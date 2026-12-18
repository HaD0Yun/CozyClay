//! A project document in the form two builders of it are compared in (CONTRACT.md 16): ids by role and order of
//! first appearance (the base's ids carry a clock, the kernel's a counter), numbers to 9 decimals, and without the
//! fields the comparison leaves out (the project's name, savedAt, the names of shots, figureBody, the kernel
//! block). Shared by the language's fixture test (recorded measurement) and the kernel's (its own measurement).

use cc_doc::json::Value;
use cc_doc::math;
use cc_doc::model::Document;

/// The id with its clock or counter cut off: `sculpt-3`, `sculpt-k1` -> `sculpt`; `camera-key-0-5` -> `camera-key`.
fn role(id: &str) -> String {
	let parts: Vec<&str> = id.split('-').collect();
	let keep: Vec<&str> = parts.iter().take_while(|p| !(p.chars().all(|c| c.is_ascii_digit()) || (p.starts_with('k') && p.len() > 1 && p[1..].chars().all(|c| c.is_ascii_digit())))).copied().collect();
	keep.join("-")
}

/// The document with ids replaced by role and order of first appearance, numbers to 9 decimals, and the fields
/// the comparison leaves out removed.
pub fn comparable(doc: &Document) -> Value {
	let mut root = doc.root.clone();
	root.remove("name");
	root.remove("savedAt");
	if let Some(scene) = root.get_mut("scenes").and_then(|s| s.get_mut("scenes")).and_then(Value::as_arr_mut).and_then(|l| l.get_mut(0)) {
		if let Some(stage) = scene.get_mut("stage") {
			stage.remove("figureBody");
			stage.remove("kernel");
		}
		if let Some(shots) = scene.get_mut("shotDocument").and_then(|d| d.get_mut("shots")).and_then(Value::as_arr_mut) {
			for shot in shots {
				shot.remove("name");
			}
		}
	}
	let mut seen: Vec<(String, String)> = Vec::new();
	fn walk(v: &Value, key: &str, seen: &mut Vec<(String, String)>) -> Value {
		match v {
			Value::Num(n) => Value::Num(math::round(n * 1e9) / 1e9),
			Value::Str(s) if key == "id" || key == "subjectIds" => {
				if let Some((_, r)) = seen.iter().find(|(k, _)| k == s) {
					return Value::str(r.clone());
				}
				let r = format!("{}#{}", role(s), seen.len());
				seen.push((s.clone(), r.clone()));
				Value::str(r)
			}
			Value::Arr(items) => Value::Arr(items.iter().map(|i| walk(i, key, seen)).collect()),
			Value::Obj(fields) => Value::Obj(fields.iter().map(|(k, v)| (k.clone(), walk(v, k, seen))).collect()),
			other => other.clone(),
		}
	}
	walk(&root, "", &mut seen)
}
