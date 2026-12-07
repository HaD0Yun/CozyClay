//! The scene as script (`inspect {}`): every var, def and declared name as last written, then one comment line per
//! record no script declared, and a mark on each name whose record was edited outside the script (rule 7: the
//! listing never claims a record is what the script says when it is not).

use cc_doc::json::fmt_number;
use cc_doc::model::{Document, KERNEL_BLOCK_KEY};
use cc_doc::Value;

use crate::records::round2;

pub fn scene_as_script(doc: &Document) -> String {
	let block = doc.kernel_block();
	let rows = doc.scene().and_then(|s| s.path(&["stage", KERNEL_BLOCK_KEY, "names"])).and_then(Value::as_arr).unwrap_or(&[]).to_vec();
	let mut lines: Vec<String> = Vec::new();
	let push = |line: String, lines: &mut Vec<String>| {
		if !lines.contains(&line) {
			lines.push(line);
		}
	};
	for (name, value) in &block.vars {
		let text = match value.get("kind").and_then(Value::as_str) {
			Some("ref") => value.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
			Some("word") => value.get("word").and_then(Value::as_str).unwrap_or("").to_string(),
			_ => value.to_json(),
		};
		push(format!("{name} = {text}"), &mut lines);
	}
	for (_, source) in &block.macros {
		push(source.clone(), &mut lines);
	}
	for binding in &block.names {
		let edited = rows.iter().any(|r| r.get("name").and_then(Value::as_str) == Some(&binding.name) && r.get("edited").and_then(Value::as_bool) == Some(true));
		push(format!("{}  # {}{}", binding.source, binding.id, if edited { " # edited outside the script" } else { "" }), &mut lines);
	}
	let known: Vec<&str> = block.names.iter().map(|b| b.id.as_str()).collect();
	let place = |row: &Value| format!(" at ({}, {})", fmt_number(round2(row.get("x").and_then(Value::as_f64).unwrap_or(0.0))), fmt_number(round2(row.get("z").and_then(Value::as_f64).unwrap_or(0.0))));
	if let Some(scene) = doc.scene() {
		for row in scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]) {
			let id = row.get("id").and_then(Value::as_str).unwrap_or("");
			if !known.contains(&id) {
				let model = row.get("model").and_then(Value::as_str).unwrap_or("");
				lines.push(format!("# not from a script: character {id} ({model}){}", place(row)));
			}
		}
		for row in scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]) {
			let id = row.get("id").and_then(Value::as_str).unwrap_or("");
			if !known.contains(&id) {
				let name = row.get("name").and_then(Value::as_str).map(|n| format!(" {}", Value::str(n).to_json())).unwrap_or_default();
				lines.push(format!("# not from a script: object {id}{name}{}", place(row)));
			}
		}
		for row in scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).unwrap_or(&[]) {
			let id = row.get("id").and_then(Value::as_str).unwrap_or("");
			if !known.contains(&id) {
				let from = row.get("startFrame").and_then(Value::as_f64).unwrap_or(0.0);
				let to = row.get("endFrame").and_then(Value::as_f64).unwrap_or(0.0);
				let anchored = if row.get("subjectIds").and_then(Value::as_arr).map(|l| l.is_empty()).unwrap_or(true) { "; it names no subject, so its camera is anchored on the first visible cast row" } else { "" };
				lines.push(format!("# not from a script: shot {id} frames {}-{}{anchored}", fmt_number(from), fmt_number(to)));
			}
		}
	}
	if lines.is_empty() {
		"the scene is empty".to_string()
	} else {
		lines.join("\n")
	}
}
