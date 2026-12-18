//! Calls of a session named "s" through the JSON protocol, and the check that every number an observation's
//! text tells is the number its fields and the document hold (rule 7). Shared by the session tests (measurement
//! double) and the tests on the kernel's own measurement.
#![allow(dead_code)]

use cc_doc::json::{self, Value};
use cc_doc::model::Document;
use cc_kernel::Kernel;

pub fn call(k: &mut Kernel, method: &str, params: &str) -> Value {
	let line = format!(r#"{{"method":"{method}","session":"s","params":{params}}}"#);
	json::parse(&k.handle(&line)).unwrap()
}
pub fn result(v: &Value) -> &Value {
	assert_eq!(v.get("ok"), Some(&Value::Bool(true)), "{}", v.to_json());
	v.get("result").unwrap()
}
pub fn error(v: &Value) -> (&str, Option<f64>, &str) {
	assert_eq!(v.get("ok"), Some(&Value::Bool(false)), "{}", v.to_json());
	let e = v.get("error").unwrap();
	(e.get("code").and_then(Value::as_str).unwrap(), e.get("line").and_then(Value::as_f64), e.get("message").and_then(Value::as_str).unwrap())
}
pub fn eval(k: &mut Kernel, script: &str) -> Value {
	call(k, "eval", &Value::obj(vec![("script", Value::str(script))]).to_json())
}
pub fn text(v: &Value) -> String {
	result(v).get("text").and_then(Value::as_str).unwrap().to_string()
}
pub fn doc(k: &mut Kernel) -> Value {
	result(&call(k, "doc", "{}")).get("document").unwrap().clone()
}
pub fn revision(k: &mut Kernel) -> f64 {
	result(&call(k, "revision", "{}")).get("revision").and_then(Value::as_f64).unwrap()
}
/// Every number the observation's text tells, checked against its fields and the document (rule 7).
pub fn check_observation(k: &mut Kernel, obs: &Value) {
	let r = result(obs);
	let t = r.get("text").and_then(Value::as_str).unwrap();
	let lines: Vec<&str> = t.lines().collect();
	let counts = r.get("counts").unwrap();
	let n = |v: &Value, key: &str| v.get(key).and_then(Value::as_f64).unwrap() as usize;
	// a box project counts its things' boxes, a human project the parts its records hold
	let human = r.get("form").and_then(Value::as_str) == Some("human");
	let (things, boxes, people, shots) = (n(counts, "things"), n(counts, if human { "parts" } else { "boxes" }), n(counts, "people"), n(counts, "shots"));
	let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
	let pieces = if human { plural(boxes, "part", "parts") } else { plural(boxes, "box", "boxes") };
	assert!(lines[0].ends_with(&format!("| {} ({}), {}, {}", plural(things, "thing", "things"), pieces, plural(people, "person", "people"), plural(shots, "shot", "shots"))), "{t}");
	// the counts are the document's records the names bind
	let d = Document::from_value(doc(k)).unwrap();
	let block = d.kernel_block();
	assert_eq!(things, block.names.iter().filter(|b| b.kind == "thing").count());
	assert_eq!(people, block.names.iter().filter(|b| b.kind == "person").count());
	assert_eq!(shots, block.names.iter().filter(|b| b.kind == "shot").count());
	let bound_boxes: usize = d.objects().iter().filter(|o| block.names.iter().any(|b| b.id == o.id)).map(|o| o.parts.len()).sum();
	assert_eq!(boxes, bound_boxes, "boxes told = boxes in the bound records");
	for b in &block.names {
		let exists = match b.kind.as_str() {
			"thing" => d.objects().iter().any(|o| o.id == b.id),
			"person" => d.characters().iter().any(|c| c.id == b.id),
			"motion" => cc_lang::human::asks_of(&d).unwrap().iter().any(|a| a.id == b.id),
			_ => d.shots().iter().any(|s| s.id == b.id),
		};
		assert!(exists, "the name {} binds a record that exists", b.name);
	}
	// the head's delta and unchanged count are the changed fields
	let changed = r.get("changed").unwrap();
	let names = |key: &str| changed.get(key).and_then(Value::as_arr).unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect::<Vec<_>>();
	for (key, mark) in [("added", "+"), ("changed", "~"), ("removed", "-"), ("reframed", "reframed ")] {
		for name in names(key) {
			assert!(lines[0].contains(&format!("{mark}{name}")), "{key} {name} in {t}");
		}
	}
	let same = n(changed, "same");
	assert_eq!(lines[0].contains(&format!("({same} unchanged)")), same > 0, "{t}");
	// one line per new fact, and the counts of earlier ones
	let facts = r.get("facts").and_then(Value::as_arr).unwrap();
	for f in facts {
		let text = f.get("text").and_then(Value::as_str).unwrap();
		assert!(lines.iter().any(|l| l.ends_with(text)), "fact {text} has its line");
	}
	// the earlier notes: each count is told when it is above 0, with its own number, and never otherwise
	let (standing, gone) = (r.get("standing").and_then(Value::as_f64).unwrap_or(0.0), r.get("gone").and_then(Value::as_f64).unwrap_or(0.0));
	let s = |n: f64| if n == 1.0 { "" } else { "s" };
	let mut parts = Vec::new();
	if standing > 0.0 {
		parts.push(format!("{standing} earlier note{} still stand{}", s(standing), if standing == 1.0 { "s" } else { "" }));
	}
	if gone > 0.0 {
		parts.push(format!("{gone} earlier note{} gone", s(gone)));
	}
	let earlier = parts.join("; ");
	assert_eq!(lines.iter().filter(|l| l.contains("earlier note")).copied().collect::<Vec<_>>(), if earlier.is_empty() { vec![] } else { vec![earlier.as_str()] }, "{t}");
	// a human project's asks: one line per ask the eval wrote, with its id, and one line naming those still waiting
	let asks = r.get("asks").and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
	for a in &asks {
		let id = a.get("id").and_then(Value::as_str).unwrap();
		assert!(lines.iter().any(|l| l.starts_with("asked: ") && l.contains(&format!("({id})")) && l.ends_with(": not made yet")), "ask {id} has its line: {t}");
	}
	let pending = lines.iter().filter(|l| l.starts_with("motion asks not made yet: ")).count();
	let waiting = cc_lang::human::asks_of(&d).unwrap().iter().filter(|a| a.status == cc_lang::human::AskStatus::Asked && !asks.iter().any(|w| w.get("id").and_then(Value::as_str) == Some(&a.id))).count();
	assert_eq!(pending, usize::from(waiting > 0), "{t}");
	// the view facts left out: one line, which says each shot's count as the JSON field holds it
	let left = r.get("viewsLeftOut").and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
	let left_lines: Vec<&&str> = lines.iter().filter(|l| l.starts_with("view notes left out: ")).collect();
	assert_eq!(left_lines.len(), usize::from(!left.is_empty()), "{t}");
	for row in &left {
		let who = row.get("name").or_else(|| row.get("shot")).and_then(Value::as_str).unwrap();
		let n = row.get("things").and_then(Value::as_f64).unwrap();
		assert!(n >= 1.0 && left_lines[0].contains(&format!("{who} {n} thing")), "{t}");
		assert!(left_lines[0].contains(&format!("inspect({who})")), "each shot with things left out is named in an inspect: {t}");
	}
	let fact_lines = lines.len() - 1 - r.get("notes").and_then(Value::as_arr).unwrap().len() - r.get("queries").and_then(Value::as_arr).unwrap().len() - r.get("notMeasured").and_then(Value::as_arr).unwrap().len() - usize::from(!earlier.is_empty()) - asks.len() - pending - left_lines.len();
	assert_eq!(fact_lines, facts.len(), "one text line per new fact: {t}");
}

