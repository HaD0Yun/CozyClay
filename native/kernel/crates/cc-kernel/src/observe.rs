//! What an eval answers (CONTRACT.md 8): delta first and compact. The facts are the ones not told before in this
//! session; the ones told before are counted (still standing, gone), never repeated. Every number in the text is
//! the same number the JSON fields carry, and what was not measured is said (rule 7).

use cc_doc::json::fmt_number;
use cc_doc::model::{Document, KERNEL_BLOCK_KEY};
use cc_doc::{KernelResult, Value};
use cc_lang::{EvalOutcome, Query};
use cc_measure::{Fact, FactKind, MeasureOptions};

use crate::Measure;

/// `[{ "what", "id", "reason" }]` for what the document holds and the kernel does not interpret: in a human project
/// what the measurement reads of rig figures and bounding boxes is answered (cc_measure::not_measured), so a body
/// whose facts are told is not also named as not measured.
pub fn not_measured(doc: &Document) -> Value {
	Value::Arr(cc_measure::not_measured(doc).into_iter().map(|u| Value::obj(vec![("what", Value::str(u.what)), ("id", Value::str(u.id)), ("reason", Value::str(u.reason))])).collect())
}

/// The script name a record id is bound to.
pub fn name_of(doc: &Document, id: &str) -> Option<String> {
	doc.kernel_block().names.into_iter().find(|n| n.id == id).map(|n| n.name)
}

pub fn is_edited(doc: &Document, name: &str) -> bool {
	doc.scene()
		.and_then(|s| s.path(&["stage", KERNEL_BLOCK_KEY, "names"]))
		.and_then(Value::as_arr)
		.map(|rows| rows.iter().any(|r| r.get("name").and_then(Value::as_str) == Some(name) && r.get("edited").and_then(Value::as_bool) == Some(true)))
		.unwrap_or(false)
}

/// A fact as the observation writes it: its fields, with the subject's script name after the subject.
pub fn fact_value(doc: &Document, fact: &Fact) -> Value {
	let mut v = fact.to_value();
	if let (Some(name), Value::Obj(fields)) = (name_of(doc, &fact.subject), &mut v) {
		fields.insert(2, ("name".to_string(), Value::str(name)));
	}
	v
}

fn frames_text(f: &Fact) -> String {
	if f.frames.0 == f.frames.1 {
		format!("f{}", f.frames.0)
	} else {
		format!("f{}-{}", f.frames.0, f.frames.1)
	}
}

/// `<name or id> f<first>-<last> <text>`; a fact about a thing's own boxes has no time and is written
/// `<name or id>: <text>`, as the base writes its box check.
pub fn fact_line(doc: &Document, f: &Fact) -> String {
	let who = name_of(doc, &f.subject).unwrap_or_else(|| f.subject.clone());
	if f.kind == FactKind::Parts {
		return format!("{who}: {}", f.text);
	}
	format!("{who} {} {}", frames_text(f), f.text)
}

/// A fact that describes a shot's picture as a whole (how large the subjects read, what the frame shows of each
/// thing and person): told for the shots an eval made, changed or framed again, as the base tells a shot's size.
/// What a shot cuts, hides or has behind the camera is told whenever it is new. The kind is read by its name, so a
/// kind the measurement adds under one of these names is held to the same rule.
fn of_the_picture(f: &Fact) -> bool {
	matches!(f.kind.as_str(), "size" | "view")
}

/// `2 earlier notes still stand; 1 earlier note gone`: each part only when it counts something (the base's line).
fn earlier_line(standing: usize, gone: usize) -> Option<String> {
	let mut parts = Vec::new();
	if standing > 0 {
		parts.push(format!("{} still {}", plural(standing, "earlier note", "earlier notes"), if standing == 1 { "stands" } else { "stand" }));
	}
	if gone > 0 {
		parts.push(format!("{} gone", plural(gone, "earlier note", "earlier notes")));
	}
	(!parts.is_empty()).then(|| parts.join("; "))
}

/// The counts the head line tells, from the declared names (as the base counts them).
fn counts(doc: &Document) -> (usize, usize, usize, usize) {
	let block = doc.kernel_block();
	let kind = |k: &str| block.names.iter().filter(|n| n.kind == k).count();
	let boxes = block.names.iter().filter(|n| n.kind == "thing").map(|n| n.value.get("blocks").and_then(Value::as_arr).map(|b| b.len()).unwrap_or(0)).sum();
	(kind("thing"), boxes, kind("person"), kind("shot"))
}

fn plural(n: usize, one: &str, many: &str) -> String {
	format!("{n} {}", if n == 1 { one } else { many })
}

/// The answers to `facts(name)` and `gap(a, b)`, from the facts measured now.
fn queries(doc: &Document, outcome: &EvalOutcome, facts: Option<&[Fact]>) -> Vec<String> {
	let block = doc.kernel_block();
	let mut out = Vec::new();
	for q in &outcome.queries {
		match q {
			Query::Gap { text, .. } => out.push(text.clone()),
			Query::Facts { names, .. } => {
				for name in names {
					let Some(binding) = block.names.iter().find(|n| &n.name == name) else {
						out.push(format!("{name}: not in the scene"));
						continue;
					};
					if binding.kind == "thing" {
						if let Some(r) = cc_lang::value::rec_from_value(&binding.value) {
							if let cc_lang::value::Rec::Thing(t) = r {
								let b = cc_lang::value::thing_bounds(&t);
								let r2 = |v: f64| fmt_number(cc_doc::math::round_to(v, 2));
								out.push(format!("{name}: x {}..{}, y {}..{}, z {}..{}, {} boxes, id {}", r2(b.minx), r2(b.maxx), r2(b.miny), r2(b.maxy), r2(b.minz), r2(b.maxz), t.blocks.len(), binding.id));
							}
						}
					}
					match facts {
						None => out.push(format!("{name}: facts not measured")),
						Some(all) => {
							let mine: Vec<&Fact> = all.iter().filter(|f| f.subject == binding.id && f.kind != FactKind::NotMeasured).collect();
							if mine.is_empty() && binding.kind != "thing" {
								out.push(format!("{name}: no facts measured"));
							}
							out.extend(mine.iter().map(|f| fact_line(doc, f)));
						}
					}
				}
			}
		}
	}
	out
}

/// The observation of an applied eval and the fact identities it leaves told. `told`: what was told before.
pub fn observe(doc: &Document, outcome: &EvalOutcome, measure: &dyn Measure, told: &[String]) -> KernelResult<(Value, Vec<String>)> {
	let measured = measure.facts(doc, &MeasureOptions::default());
	let names_of = |list: &[String]| Value::Arr(list.iter().map(|n| Value::str(n.clone())).collect());
	let changed = Value::obj(vec![
		("added", names_of(&outcome.added)),
		("changed", names_of(&outcome.changed)),
		("removed", names_of(&outcome.removed)),
		("reframed", names_of(&outcome.reframed)),
		("same", Value::num(outcome.same.len() as f64)),
	]);
	let (things, boxes, people, shots) = counts(doc);
	let counts_value = Value::obj(vec![("things", Value::num(things as f64)), ("boxes", Value::num(boxes as f64)), ("people", Value::num(people as f64)), ("shots", Value::num(shots as f64))]);
	let delta: Vec<String> = outcome.added.iter().map(|n| format!("+{n}")).chain(outcome.changed.iter().map(|n| format!("~{n}"))).chain(outcome.removed.iter().map(|n| format!("-{n}"))).chain(outcome.reframed.iter().map(|n| format!("reframed {n}"))).collect();
	let head = format!(
		"ok: {}{} | {} ({}), {}, {}",
		if delta.is_empty() { "no change".to_string() } else { delta.join(" ") },
		if outcome.same.is_empty() { String::new() } else { format!(" ({} unchanged)", outcome.same.len()) },
		plural(things, "thing", "things"),
		plural(boxes, "box", "boxes"),
		plural(people, "person", "people"),
		plural(shots, "shot", "shots"),
	);
	let mut lines = vec![head];
	lines.extend(outcome.notes.iter().cloned());
	let mut notes: Vec<String> = outcome.notes.clone();
	let (facts_value, standing, gone, next_told) = match &measured {
		Ok(all) => {
			// the shots this eval made or framed again tell their size; a person never tells "clear"
			let block = doc.kernel_block();
			let focus: Vec<String> = outcome.added.iter().chain(outcome.changed.iter()).chain(outcome.reframed.iter()).filter_map(|n| block.names.iter().find(|b| &b.name == n && b.kind == "shot").map(|b| b.id.clone())).collect();
			let current: Vec<&Fact> = all.iter().filter(|f| f.kind != FactKind::NotMeasured && f.kind != FactKind::Clear).collect();
			let now_ids: Vec<String> = current.iter().map(|f| f.identity()).collect();
			let tellable = |f: &&&Fact| !of_the_picture(f) || focus.contains(&f.subject);
			let fresh: Vec<&Fact> = current.iter().filter(tellable).filter(|f| !told.contains(&f.identity())).copied().collect();
			let standing = told.iter().filter(|t| now_ids.contains(t)).count();
			let gone = told.iter().filter(|t| !now_ids.contains(t)).count();
			let mut next: Vec<String> = told.iter().filter(|t| now_ids.contains(t)).cloned().collect();
			for f in &fresh {
				let id = f.identity();
				if !next.contains(&id) {
					next.push(id);
				}
			}
			lines.extend(fresh.iter().map(|f| fact_line(doc, f)));
			(Value::Arr(fresh.iter().map(|f| fact_value(doc, f)).collect()), standing, gone, next)
		}
		Err(e) => {
			let note = format!("facts not measured: {}", e.message);
			lines.push(note.clone());
			notes.push(note);
			(Value::Arr(vec![]), 0, 0, told.to_vec())
		}
	};
	let query_lines = queries(doc, outcome, measured.as_ref().ok().map(|v| v.as_slice()));
	lines.extend(query_lines.iter().cloned());
	if let Some(line) = earlier_line(standing, gone).filter(|_| measured.is_ok()) {
		lines.push(line);
	}
	let unmeasured = not_measured(doc);
	for u in unmeasured.as_arr().unwrap_or(&[]) {
		lines.push(format!("not measured: {} {}: {}", u.get("what").and_then(Value::as_str).unwrap_or(""), u.get("id").and_then(Value::as_str).unwrap_or(""), u.get("reason").and_then(Value::as_str).unwrap_or("")));
	}
	let mut fields = vec![
		("changed", changed),
		("counts", counts_value),
		("notes", Value::Arr(notes.into_iter().map(Value::Str).collect())),
		("facts", facts_value),
	];
	if measured.is_ok() {
		fields.push(("standing", Value::num(standing as f64)));
		fields.push(("gone", Value::num(gone as f64)));
	}
	fields.push(("queries", Value::Arr(query_lines.into_iter().map(Value::Str).collect())));
	fields.push(("notMeasured", unmeasured));
	fields.push(("text", Value::str(lines.join("\n"))));
	Ok((Value::obj(fields), next_told))
}
