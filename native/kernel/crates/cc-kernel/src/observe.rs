//! What an eval answers (CONTRACT.md 8): delta first and compact. The facts are the ones not told before in this
//! session; the ones told before are counted (still standing, gone), never repeated. Every number in the text is
//! the same number the JSON fields carry, and what was not measured is said (rule 7).

use cc_doc::json::fmt_number;
use cc_doc::model::{Document, Form, KERNEL_BLOCK_KEY};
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
	if doc.form() == Form::Human {
		// a human project's things are of parts of any shape, and the Studio's recipe functions may leave a part out:
		// the parts its records hold (CONTRACT-HUMAN.md 3.2)
		let objects = doc.objects();
		let parts = block.names.iter().filter(|n| n.kind == "thing").filter_map(|n| objects.iter().find(|o| o.id == n.id)).map(|o| o.parts.len()).sum();
		return (kind("thing"), parts, kind("person"), kind("shot"));
	}
	let boxes = block.names.iter().filter(|n| n.kind == "thing").map(|n| n.value.get("blocks").and_then(Value::as_arr).map(|b| b.len()).unwrap_or(0)).sum();
	(kind("thing"), boxes, kind("person"), kind("shot"))
}

/// The word of a thing's pieces in the head line: a box project's boxes, a human project's parts.
fn pieces(doc: &Document, n: usize) -> String {
	if doc.form() == Form::Human {
		plural(n, "part", "parts")
	} else {
		plural(n, "box", "boxes")
	}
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
								// a box project's line is round 1's (`2 boxes`, also for one); a human project's things are of parts
								let count = if doc.form() == Form::Human { pieces(doc, t.blocks.len()) } else { format!("{} boxes", t.blocks.len()) };
								out.push(format!("{name}: x {}..{}, y {}..{}, z {}..{}, {count}, id {}", r2(b.minx), r2(b.maxx), r2(b.miny), r2(b.maxy), r2(b.minz), r2(b.maxz), binding.id));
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

/// `asked: m1 (motion-k1) for ana, bo: not made yet`: a motion ask an eval wrote (CONTRACT-HUMAN.md 4.1). Nothing
/// is made before the host's answer installs it (rule 7).
fn asked_line(ask: &Value) -> String {
	let text = |k: &str| ask.get(k).and_then(Value::as_str).unwrap_or("").to_string();
	let who: Vec<String> = ask.get("who").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|w| w.get("name").and_then(Value::as_str).map(str::to_string)).collect();
	let who = if who.is_empty() { "every person".to_string() } else { who.join(", ") };
	let frames = ask.get("frames").and_then(Value::as_finite).map(|f| format!(", {} frames", fmt_number(f))).unwrap_or_default();
	format!("asked: {} ({}) for {who}{frames}: not made yet", text("name"), text("id"))
}

/// `motion asks not made yet: m1 (motion-k1), m2 (motion-k2)`: the asks of the scene still waiting for the host,
/// leaving out `except` (the ones the observation tells with their own line).
fn pending_line(doc: &Document, except: &[String]) -> Option<String> {
	let pending: Vec<String> = cc_lang::human::asks_of(doc).ok()?.into_iter().filter(|a| a.status == cc_lang::human::AskStatus::Asked && !except.contains(&a.id)).map(|a| format!("{} ({})", a.name, a.id)).collect();
	(!pending.is_empty()).then(|| format!("motion asks not made yet: {}", pending.join(", ")))
}

/// The cast rows whose saved take a change set, replaced or removed, in cast order.
pub fn takes_changed(before: &Document, after: &Document) -> Vec<String> {
	let take = |doc: &Document, id: &str| doc.character_value(id).and_then(|r| r.get("motionTake")).filter(|t| !t.is_null()).cloned();
	after.characters().into_iter().filter(|c| c.has_take && take(before, &c.id) != take(after, &c.id)).map(|c| c.id).collect()
}

/// The frames of a cast row's saved take (`motionTake.spec.frames`), read from the document.
fn take_frames(doc: &Document, id: &str) -> Option<f64> {
	doc.character_value(id).and_then(|r| r.path(&["motionTake", "spec", "frames"])).and_then(Value::as_finite)
}

/// What `fulfil` answers (CONTRACT-HUMAN.md 4.5): the head line `motion m1 installed: <n> frames on ana, bo |
/// <counts>` (n: the longest take the answer set, read from the document) or `motion m1 not installed: <text>`,
/// then the facts not told before, then the host's report and its Missing line word for word.
/// `wrote`: the objects the install's records added or changed (the things the bodies handle).
pub fn observe_motion(doc: &Document, ask: &cc_lang::human::MotionAsk, took: &[String], wrote: &[String], reframed: &cc_lang::human::Reframed, measure: &dyn Measure, told: &[String]) -> KernelResult<(Value, Vec<String>)> {
	let result = ask.result.clone().unwrap_or(Value::Null);
	let (things, boxes, people, shots) = counts(doc);
	let takes = doc.characters().iter().filter(|c| c.has_take).count();
	let tally = format!("{} ({}), {}, {}, {}", plural(things, "thing", "things"), pieces(doc, boxes), plural(people, "person", "people"), plural(shots, "shot", "shots"), plural(takes, "take", "takes"));
	let head = if ask.status == cc_lang::human::AskStatus::Installed {
		let frames = took.iter().filter_map(|id| take_frames(doc, id)).fold(0.0f64, f64::max);
		let on: Vec<String> = took.iter().map(|id| name_of(doc, id).unwrap_or_else(|| id.clone())).collect();
		format!("motion {} installed: {} frames on {} | {tally}", ask.name, fmt_number(frames), on.join(", "))
	} else {
		let why = result.get("notInstalled").and_then(Value::as_str).unwrap_or("the host gave no reason");
		format!("motion {} not installed: {why} | {tally}", ask.name)
	};
	let mut tail: Vec<String> = Vec::new();
	if let Some(report) = result.get("report").and_then(Value::as_str).filter(|r| !r.trim().is_empty()) {
		tail.push(report.to_string());
	}
	match result.get("missing") {
		Some(Value::Str(m)) if !m.trim().is_empty() => tail.push(m.clone()),
		Some(Value::Arr(items)) => tail.extend(items.iter().filter_map(Value::as_str).map(str::to_string)),
		_ => {}
	}
	// what the host's motion tool tells of the motion beside the report (CONTRACT-HUMAN.md 13), line by line
	if let Some(told) = result.get("told") {
		told_lines("", told, &mut tail);
	}
	// the shots framed again on the installed bodies are a change the answer names (`changed.reframed`, one line)
	let mut notes = Vec::new();
	if !reframed.shots.is_empty() {
		notes.push(format!("reframed {}: framed again from {} where the installed motion puts them at {} first frame", reframed.shots.join(", "), if reframed.shots.len() == 1 { "its subjects" } else { "their subjects" }, if reframed.shots.len() == 1 { "its" } else { "each shot's" }));
	}
	notes.extend(reframed.notes.iter().cloned());
	let outcome = EvalOutcome { reframed: reframed.shots.clone(), notes, ..EvalOutcome::default() };
	// an installed motion changes what every shot shows of its bodies: each shot's picture is told where it is new
	let touched: Vec<String> = took.iter().chain(wrote.iter()).cloned().collect();
	let (mut value, next) = observe_with(doc, &outcome, measure, told, Some(head), tail, ask.status == cc_lang::human::AskStatus::Installed, &touched)?;
	if let Value::Obj(fields) = &mut value {
		fields.insert(0, ("ask".to_string(), ask.to_value()));
	}
	Ok((value, next))
}

/// The lines of a motion result's `told` (CONTRACT-HUMAN.md 13), the host's fields as they are, no word added: a field
/// of a field is named by both names, `facts actions ana`; a text is one line per line of it, `path: text`; a number
/// or a true / false is `path: value` (numbers as JSON writes them); a list gives one line per item, a text item as
/// a text, any other item as its JSON; an empty list or object and a null give no line.
pub fn told_lines(path: &str, value: &Value, out: &mut Vec<String>) {
	let named = |text: &str| if path.is_empty() { text.to_string() } else { format!("{path}: {text}") };
	match value {
		Value::Null => {}
		Value::Str(text) => out.extend(text.split('\n').map(named)),
		Value::Num(_) | Value::Bool(_) => out.push(named(&value.to_json())),
		Value::Arr(items) => {
			for item in items {
				match item {
					Value::Str(_) | Value::Num(_) | Value::Bool(_) | Value::Null => told_lines(path, item, out),
					_ => out.push(named(&item.to_json())),
				}
			}
		}
		Value::Obj(fields) => {
			for (key, field) in fields {
				let at = if path.is_empty() { key.clone() } else { format!("{path} {key}") };
				told_lines(&at, field, out);
			}
		}
	}
}

/// The observation of an applied eval and the fact identities it leaves told. `told`: what was told before.
pub fn observe(doc: &Document, outcome: &EvalOutcome, measure: &dyn Measure, told: &[String]) -> KernelResult<(Value, Vec<String>)> {
	observe_with(doc, outcome, measure, told, None, Vec::new(), false, &[])
}

/// `every_picture`: the facts of a shot's picture as a whole are told for every shot (where not told before), not
/// only for the shots the outcome names. `touched`: record ids the step changed besides the names the outcome lists.
#[allow(clippy::too_many_arguments)]
fn observe_with(doc: &Document, outcome: &EvalOutcome, measure: &dyn Measure, told: &[String], head_line: Option<String>, tail: Vec<String>, every_picture: bool, touched: &[String]) -> KernelResult<(Value, Vec<String>)> {
	let human = doc.form() == Form::Human;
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
	let counts_value = Value::obj(vec![("things", Value::num(things as f64)), (if human { "parts" } else { "boxes" }, Value::num(boxes as f64)), ("people", Value::num(people as f64)), ("shots", Value::num(shots as f64))]);
	let delta: Vec<String> = outcome.added.iter().map(|n| format!("+{n}")).chain(outcome.changed.iter().map(|n| format!("~{n}"))).chain(outcome.removed.iter().map(|n| format!("-{n}"))).chain(outcome.reframed.iter().map(|n| format!("reframed {n}"))).collect();
	let head = format!(
		"ok: {}{} | {} ({}), {}, {}",
		if delta.is_empty() { "no change".to_string() } else { delta.join(" ") },
		if outcome.same.is_empty() { String::new() } else { format!(" ({} unchanged)", outcome.same.len()) },
		plural(things, "thing", "things"),
		pieces(doc, boxes),
		plural(people, "person", "people"),
		plural(shots, "shot", "shots"),
	);
	let mut lines = vec![head_line.unwrap_or(head)];
	lines.extend(outcome.notes.iter().cloned());
	if human {
		lines.extend(outcome.asks.iter().map(asked_line));
		let written: Vec<String> = outcome.asks.iter().filter_map(|a| a.get("id").and_then(Value::as_str).map(str::to_string)).collect();
		lines.extend(pending_line(doc, &written));
	}
	let mut notes: Vec<String> = outcome.notes.clone();
	let mut views_left: Vec<(String, usize)> = Vec::new();
	let (facts_value, standing, gone, next_told) = match &measured {
		Ok(all) => {
			// the shots this eval made or framed again tell their size; a person never tells "clear"
			let block = doc.kernel_block();
			let focus: Vec<String> = outcome.added.iter().chain(outcome.changed.iter()).chain(outcome.reframed.iter()).filter_map(|n| block.names.iter().find(|b| &b.name == n && b.kind == "shot").map(|b| b.id.clone())).collect();
			let current: Vec<&Fact> = all.iter().filter(|f| f.kind != FactKind::NotMeasured && f.kind != FactKind::Clear).collect();
			let now_ids: Vec<String> = current.iter().map(|f| f.identity()).collect();
			let tellable = |f: &&&Fact| !of_the_picture(f) || every_picture || focus.contains(&f.subject);
			let fresh: Vec<&Fact> = current.iter().filter(tellable).filter(|f| !told.contains(&f.identity())).copied().collect();
			let mut changed_ids: Vec<String> = outcome.added.iter().chain(outcome.changed.iter()).filter_map(|n| block.names.iter().find(|b| &b.name == n).map(|b| b.id.clone())).collect();
			changed_ids.extend(touched.iter().cloned());
			let (fresh, left) = choose_views(doc, all, fresh, &changed_ids);
			let standing = told.iter().filter(|t| now_ids.contains(t)).count();
			let gone = told.iter().filter(|t| !now_ids.contains(t)).count();
			let mut next: Vec<String> = told.iter().filter(|t| now_ids.contains(t)).cloned().collect();
			for (_, id) in &fresh {
				if !next.contains(id) {
					next.push(id.clone());
				}
			}
			lines.extend(fresh.iter().map(|(f, _)| fact_line(doc, f)));
			if !left.is_empty() {
				lines.push(left_out_line(doc, &left));
				views_left = left;
			}
			(Value::Arr(fresh.iter().map(|(f, _)| fact_value(doc, f)).collect()), standing, gone, next)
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
	lines.extend(tail);
	if let Some(line) = earlier_line(standing, gone).filter(|_| measured.is_ok()) {
		lines.push(line);
	}
	let unmeasured = not_measured(doc);
	for u in unmeasured.as_arr().unwrap_or(&[]) {
		lines.push(format!("not measured: {} {}: {}", u.get("what").and_then(Value::as_str).unwrap_or(""), u.get("id").and_then(Value::as_str).unwrap_or(""), u.get("reason").and_then(Value::as_str).unwrap_or("")));
	}
	let mut fields = Vec::new();
	if human {
		// the sign of a human project's eval (the host's step log reads it)
		fields.push(("form", Value::str("human")));
	}
	fields.extend(vec![("changed", changed), ("counts", counts_value), ("notes", Value::Arr(notes.into_iter().map(Value::Str).collect()))]);
	if human {
		fields.push(("asks", Value::Arr(outcome.asks.clone())));
	}
	fields.push(("facts", facts_value));
	if !views_left.is_empty() {
		fields.push(("viewsLeftOut", Value::Arr(views_left.iter().map(|(shot, n)| {
			let mut row = vec![("shot", Value::str(shot.clone()))];
			if let Some(name) = name_of(doc, shot) {
				row.push(("name", Value::str(name)));
			}
			row.push(("things", Value::num(*n as f64)));
			Value::obj(row)
		}).collect())));
	}
	if measured.is_ok() {
		fields.push(("standing", Value::num(standing as f64)));
		fields.push(("gone", Value::num(gone as f64)));
	}
	fields.push(("queries", Value::Arr(query_lines.into_iter().map(Value::Str).collect())));
	fields.push(("notMeasured", unmeasured));
	fields.push(("text", Value::str(lines.join("\n"))));
	Ok((Value::obj(fields), next_told))
}

// ---- Which `view` facts an answer tells (CONTRACT.md 20)

/// The things whose `view` facts a shot's answer tells: every person; the shot's subjects; what the step changed;
/// what a person's or subject's `view` or `hidden` fact of the shot names as hiding it; what holds the camera
/// (`the camera is inside`); what a person's own facts name (`objectId`: what it overlaps, sits on, holds); and
/// what the camera is in or looks through toward a person or subject (cc_measure::shot::sight_things). One measure
/// over the document and the shot's frames: no name, kind or size decides.
fn kept_things(doc: &Document, all: &[Fact], shot: &cc_doc::model::ShotRecord, changed: &[String], set: &cc_measure::Set) -> Vec<String> {
	let people: Vec<String> = doc.characters().into_iter().map(|c| c.id).collect();
	let mut keep: Vec<String> = people.iter().chain(shot.subject_ids.iter()).chain(changed.iter()).cloned().collect();
	let central = |id: &str| people.iter().any(|p| p == id) || shot.subject_ids.iter().any(|s| s == id);
	let ids_in = |v: Option<&Value>| v.and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|b| b.get("id").or(Some(b)).and_then(Value::as_str).map(str::to_string)).collect::<Vec<String>>();
	for f in all {
		if f.subject == shot.id {
			match f.kind {
				FactKind::View if f.data.get("inFrame").and_then(Value::as_bool) == Some(true) => {
					if f.data.get("of").and_then(Value::as_str).is_some_and(central) {
						keep.extend(ids_in(f.data.get("by")));
					}
				}
				FactKind::View if f.data.get("where").and_then(Value::as_str) == Some("around") => keep.extend(ids_in(f.data.get("things"))),
				FactKind::Hidden => keep.extend(ids_in(f.data.get("by"))),
				_ => {}
			}
		} else if people.iter().any(|p| *p == f.subject) {
			if let Some(id) = f.data.get("objectId").and_then(Value::as_str) {
				keep.push(id.to_string());
			}
		}
	}
	keep.extend(cc_measure::shot::sight_things(doc, set, shot, &[]));
	keep
}

/// The facts an answer tells out of `fresh`, each with the identity it is told under, and per shot how many things
/// its `view` facts were left out for. Only `view` facts are chosen: one about a thing outside `kept_things` is left
/// out, a list of things out of the frame keeps its kept things (told under the whole list's identity, so it stands
/// as long as the list does). `inspect` of the shot and `measure` give every one.
fn choose_views(doc: &Document, all: &[Fact], fresh: Vec<&Fact>, changed: &[String]) -> (Vec<(Fact, String)>, Vec<(String, usize)>) {
	if !fresh.iter().any(|f| f.kind == FactKind::View) {
		return (fresh.into_iter().map(|f| (f.clone(), f.identity())).collect(), Vec::new());
	}
	let set = cc_measure::Set::of(doc);
	let shots = doc.shots();
	let mut kept: Vec<(String, Vec<String>)> = Vec::new();
	let mut left: Vec<(String, Vec<String>)> = Vec::new();
	let mut out = Vec::new();
	for f in fresh {
		if f.kind != FactKind::View {
			out.push((f.clone(), f.identity()));
			continue;
		}
		if !kept.iter().any(|(s, _)| *s == f.subject) {
			let things = shots.iter().find(|s| s.id == f.subject).map(|s| kept_things(doc, all, s, changed, &set)).unwrap_or_default();
			kept.push((f.subject.clone(), things));
		}
		let keep = &kept.iter().find(|(s, _)| *s == f.subject).unwrap().1;
		let mut drop = |id: &str| match left.iter_mut().find(|(s, _)| *s == f.subject) {
			Some((_, ids)) => {
				if !ids.iter().any(|i| i == id) {
					ids.push(id.to_string())
				}
			}
			None => left.push((f.subject.clone(), vec![id.to_string()])),
		};
		if let Some(of) = f.data.get("of").and_then(Value::as_str) {
			if keep.iter().any(|k| k == of) {
				out.push((f.clone(), f.identity()));
			} else {
				drop(of);
			}
			continue;
		}
		let things: Vec<String> = f.data.get("things").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_str).map(str::to_string).collect();
		let (mine, others): (Vec<String>, Vec<String>) = things.into_iter().partition(|id| keep.iter().any(|k| k == id));
		for id in &others {
			drop(id);
		}
		if others.is_empty() {
			out.push((f.clone(), f.identity()));
		} else if !mine.is_empty() {
			let place = f.data.get("where").and_then(Value::as_str).unwrap_or("outside");
			out.push((cc_measure::shot::out_of_frame_fact(doc, &f.subject, f.frames, place, &mine), f.identity()));
		}
	}
	(out, left.into_iter().map(|(s, ids)| (s, ids.len())).collect())
}

/// `view notes left out: s1 9 things, s2 4 things (...); inspect(s1) and inspect(s2) give them all`: the count of
/// things per shot whose view facts this answer leaves out, why, and where all of them are (rule 7). Each shot is
/// named in an `inspect`, as `inspect` of one shot gives that shot's facts only.
fn left_out_line(doc: &Document, left: &[(String, usize)]) -> String {
	let shot = |id: &str| name_of(doc, id).unwrap_or_else(|| id.to_string());
	let each: Vec<String> = left.iter().map(|(s, n)| format!("{} {}", shot(s), plural(*n, "thing", "things"))).collect();
	let asks: Vec<String> = left.iter().map(|(s, _)| format!("inspect({})", shot(s))).collect();
	let (asks, verb) = match asks.split_last() {
		Some((last, rest)) if !rest.is_empty() => (format!("{} and {last}", rest.join(", ")), "give"),
		_ => (asks.join(""), "gives"),
	};
	format!("view notes left out: {} (unchanged by this step, no person or subject, hiding no person or subject, named in no person's notes, neither around the camera nor on its sight line to a person or subject); {asks} {verb} them all", each.join(", "))
}
