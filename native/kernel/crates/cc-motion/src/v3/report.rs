//! Port of `src/motion3/report.js` (108 lines). C7. Output budget: a motion action's output must fit the receipt, so
//! fit_output keeps the most useful parts within MOTION_OUTPUT_BUDGET bytes of JSON and says what it cut in `more`;
//! the cut parts stay in the spec store (spec_store.rs) and motion.report pages through them. Keep order (first =
//! last cut):
//!   1. brief, frames, fps, installed, specId, qa.ok/total/goals, observations, delta, repair  (always)
//!   2. the first MIN_FULL qa.groups in full
//!   3. probes
//!   4. timeline (the planted spans go first, then entries from the end)
//!   5. the other groups as one-liners { kind, subject, count, severity, first, last }
//!   6. qa.warnings, as many lines as fit
//!   7. fixed, search, skills, ms
//! brief (brief_of) is the answer in a few fixed-shape lines:
//!   "<specId> qa ok|<problems> problems (<total> issues)[, installed|not installed]"
//!   "goals <n ok>/<n>[; MISS <name> <value> f<at> (<= or >= need)]...[; <n> more]"
//!   "<KIND> <subject> x<count> f<first>-<last>"
use super::edit_vals::{arr, entries, get, has, list, s, size, spread, text, truthy, without};
use cc_doc::json::Value;

pub const MOTION_OUTPUT_BUDGET: usize = 6000;
const MIN_FULL: usize = 4;
const BRIEF_GROUPS: usize = 2;
const BRIEF_MISSES: usize = 3;
const BRIEF_SUBJECT: usize = 48;
const UNITS_SEEN: &str = "as in the base's answer";

fn one_line(g: &Value) -> Value {
	let mut f = Vec::new();
	for k in ["kind", "subject", "count", "severity", "first", "last"] {
		// { kind: g.kind, ... }: an undefined field is left out by JSON.stringify
		if let Some(v) = g.get(k) {
			f.push((k, v.clone()));
		}
	}
	Value::obj(f)
}

/// JS `String.prototype.slice(0, n)` on UTF-16 code units, for the texts here (no lone surrogates).
fn slice16(text: &str, n: usize) -> String {
	let mut units = 0;
	let mut out = String::new();
	for c in text.chars() {
		units += c.len_utf16();
		if units > n {
			break;
		}
		out.push(c);
	}
	out
}

/// `briefOf({ specId, installed, qa })`: the fixed-shape summary lines of an answer with qa, or None without qa.
pub fn brief_of(answer: &Value) -> Option<Vec<String>> {
	let qa = get(answer, "qa");
	if !truthy(qa) {
		return None;
	}
	let spec_id = match get(answer, "specId") {
		Value::Null => "spec".to_string(),
		v => text(v),
	};
	let state = if truthy(get(qa, "ok")) {
		"ok".to_string()
	} else {
		let problems = match get(qa, "problems") {
			Value::Null => match get(qa, "groups") {
				Value::Null => "0".to_string(),
				g => crate::math::num_str(arr(g).len() as f64),
			},
			p => text(p),
		};
		format!("{problems} problems ({} issues)", text_or_undefined(qa.get("total")))
	};
	let installed = match answer.get("installed") {
		None => "",
		Some(v) if truthy(v) => ", installed",
		Some(_) => ", not installed",
	};
	let head = format!("{spec_id} qa {state}{installed}");
	let goals = arr(get(qa, "goals"));
	let failed: Vec<&Value> = goals.iter().filter(|g| !truthy(get(g, "ok"))).collect();
	let miss: String = failed
		.iter()
		.take(BRIEF_MISSES)
		.map(|g| {
			let value = match get(g, "value") {
				Value::Null => "never".to_string(),
				v => text(v),
			};
			let at = match g.get("at") {
				Some(Value::Null) => String::new(),
				a => format!(" f{}", text_or_undefined(a)),
			};
			let kind = text(get(g, "kind"));
			let op = if kind == "near" || kind == "still" { "<=" } else { ">=" };
			format!("; MISS {} {value}{at} ({op} {})", text_or_undefined(g.get("name")), text_or_undefined(g.get("need")))
		})
		.collect();
	let more = if failed.len() > BRIEF_MISSES { format!("; {} more", failed.len() - BRIEF_MISSES) } else { String::new() };
	let mut lines = vec![head];
	if !goals.is_empty() {
		lines.push(format!("goals {}/{}{miss}{more}", goals.len() - failed.len(), goals.len()));
	}
	for g in arr(get(qa, "groups")).iter().filter(|g| text(get(g, "kind")) != "GOAL").take(BRIEF_GROUPS) {
		lines.push(format!(
			"{} {} x{} f{}-{}",
			text_or_undefined(g.get("kind")),
			slice16(&text(get(g, "subject")), BRIEF_SUBJECT),
			text_or_undefined(g.get("count")),
			text_or_undefined(g.get("first")),
			text_or_undefined(g.get("last"))
		));
	}
	Some(lines)
}

/// A template literal's text of a field that may be undefined.
fn text_or_undefined(v: Option<&Value>) -> String {
	v.map(text).unwrap_or_else(|| "undefined".into())
}

fn strings(v: &[String]) -> Value {
	list(v.iter().map(|x| s(x.clone())).collect())
}

/// `{ ...out, ...extra, more }`'s byte size.
fn fits_with(out: &Value, extra: &[(&str, Value)], more: &Value, budget: usize) -> bool {
	let mut v = out.clone();
	for (k, x) in extra {
		v.set(k, x.clone());
	}
	v.set("more", more.clone());
	size(&v) + 32 <= budget
}

/// `fitOutput(answer, budget)`: the full output within `budget` bytes of JSON, with brief first. When something was
/// cut it carries more: { specId, groups, timeline, probes[, repair] }.
pub fn fit_output(answer: &Value, budget: usize) -> Value {
	let brief = brief_of(answer);
	let full = match &brief {
		Some(b) => {
			let mut f = vec![("brief".to_string(), strings(b))];
			f.extend(entries(answer).iter().filter(|(k, _)| k != "brief").cloned());
			// { brief, ...answer }: an answer's own brief takes brief's place
			if let Some(own) = answer.get("brief") {
				f[0].1 = own.clone();
			}
			Value::Obj(f)
		}
		None => answer.clone(),
	};
	if size(&full) <= budget {
		return full;
	}
	let pick = |k: &str| full.get(k).cloned();
	let qa = pick("qa");
	let all = pick("observations");
	let probes = pick("probes");
	let timeline = pick("timeline");
	let rest = ["fixed", "search", "skills", "ms"].map(|k| (k, pick(k)));
	let head: Vec<(String, Value)> = entries(&full).iter().filter(|(k, _)| !["qa", "observations", "probes", "timeline", "fixed", "search", "skills", "ms"].contains(&k.as_str())).cloned().collect();
	// an answer to base + patch leaves out the units the base's answer gave
	let observations = match &all {
		Some(a) if truthy(get(a, "units")) && truthy(get(&full, "delta")) => Some(super::edit_vals::with(a, "units", s(UNITS_SEEN))),
		a => a.clone(),
	};
	let groups: Vec<Value> = qa.as_ref().map(|q| arr(get(q, "groups")).to_vec()).unwrap_or_default();
	let mut more = Value::obj(vec![("specId", get(&full, "specId").clone()), ("groups", Value::Num(0.0)), ("timeline", Value::Num(0.0)), ("probes", Value::Num(0.0))]);
	if full.get("specId").is_none() {
		// JSON.stringify leaves an undefined specId out
		more.remove("specId");
	}
	let warnings = qa.as_ref().and_then(|q| q.get("warnings")).cloned();
	let mut out = Value::Obj(head);
	if let Some(q) = &qa {
		out.set("qa", super::edit_vals::with(&without(q, "warnings"), "groups", list(Vec::new())));
	}
	if let Some(o) = &observations {
		out.set("observations", o.clone());
	}
	let n_full = MIN_FULL.min(groups.len());
	if qa.is_some() {
		set_groups(&mut out, groups[..n_full].to_vec());
	}
	if let Some(p) = &probes {
		let mut kept: Vec<(String, Value)> = Vec::new();
		for (k, v) in entries(p) {
			let mut trial = kept.clone();
			trial.push((k.clone(), v.clone()));
			if fits_with(&out, &[("probes", Value::Obj(trial))], &more, budget) {
				kept.push((k.clone(), v.clone()));
			}
		}
		let cut = entries(p).len() - kept.len();
		out.set("probes", Value::Obj(kept));
		more.set("probes", Value::Num(cut as f64));
	}
	if let Some(t) = &timeline {
		let t_list = arr(t).to_vec();
		let lean: Vec<Value> = t_list.iter().map(|e| without(e, "planted")).collect();
		let use_full = fits_with(&out, &[("timeline", t.clone())], &more, budget);
		let chosen = if use_full { t_list.clone() } else { lean };
		let mut n = chosen.len();
		while n > 0 && !fits_with(&out, &[("timeline", list(chosen[..n].to_vec()))], &more, budget) {
			n -= 1;
		}
		out.set("timeline", list(chosen[..n].to_vec()));
		more.set("timeline", Value::Num(if use_full { (t_list.len() - n) as f64 } else { t_list.len() as f64 }));
	}
	let mut i = n_full;
	while i < groups.len() {
		let mut g = qa_groups(&out);
		g.push(one_line(&groups[i]));
		if !fits_with(&out, &[("qa", super::edit_vals::with(get(&out, "qa"), "groups", list(g.clone())))], &more, budget) {
			break;
		}
		set_groups(&mut out, g);
		i += 1;
	}
	if let Some(w) = &warnings {
		let w = arr(w);
		let mut n = w.len();
		while n > 0 {
			let q = super::edit_vals::with(get(&out, "qa"), "warnings", list(w[..n].to_vec()));
			if fits_with(&out, &[("qa", q.clone())], &more, budget) {
				out.set("qa", q);
				break;
			}
			n -= 1;
		}
	}
	for (k, v) in rest {
		if let Some(v) = v {
			if fits_with(&out, &[(k, v.clone())], &more, budget) {
				out.set(k, v);
			}
		}
	}
	let mut i = n_full;
	while i < qa_groups(&out).len() {
		let mut g = qa_groups(&out);
		g[i] = groups[i].clone();
		if !fits_with(&out, &[("qa", super::edit_vals::with(get(&out, "qa"), "groups", list(g.clone())))], &more, budget) {
			break;
		}
		set_groups(&mut out, g);
		i += 1;
	}
	// last resort (huge hints): observations.asked loses its goal and contact lines from the end, the brief its group
	// lines, then full groups become one-liners from the end, then asked loses its skill lines
	let asked = out.get("observations").and_then(|o| o.get("asked")).cloned().filter(|a| truthy(a));
	let cut_asked = |out: &mut Value, keep: usize, more: &Value| loop {
		let n = arr(get(get(out, "observations"), "asked")).len();
		if n <= keep || fits_with(out, &[], more, budget) {
			break;
		}
		if let Some(Value::Arr(a)) = out.get_mut("observations").and_then(|o| o.get_mut("asked")) {
			a.pop();
		}
	};
	if let Some(a) = &asked {
		let skills = arr(a).iter().filter(|l| text(l).starts_with("use[")).count();
		cut_asked(&mut out, skills, &more);
	}
	// the brief's group lines repeat qa.groups
	loop {
		let b = arr(get(&out, "brief")).to_vec();
		if b.len() <= 1 || text(&b[b.len() - 1]).starts_with("goals ") || fits_with(&out, &[], &more, budget) {
			break;
		}
		out.set("brief", list(b[..b.len() - 1].to_vec()));
	}
	let mut i = n_full as i64 - 1;
	while i >= 0 && !fits_with(&out, &[], &more, budget) {
		let mut g = qa_groups(&out);
		g[i as usize] = one_line(&groups[i as usize]);
		set_groups(&mut out, g);
		i -= 1;
	}
	// a long repair (each applied patch in full) keeps its newest changes; the stored spec holds them all
	let applied = get(get(&out, "repair"), "applied").clone();
	if let Value::Arr(applied) = &applied {
		if !fits_with(&out, &[], &more, budget) {
			let mut n = applied.len();
			while n > 0 && !fits_with(&out, &[("repair", super::edit_vals::with(get(&out, "repair"), "applied", list(applied[applied.len() - n..].to_vec())))], &more, budget) {
				n -= 1;
			}
			let r = super::edit_vals::with(get(&out, "repair"), "applied", list(applied[applied.len() - n..].to_vec()));
			out.set("repair", r);
			more.set("repair", Value::Num((applied.len() - n) as f64));
		}
	}
	if asked.is_some() {
		cut_asked(&mut out, 0, &more);
		if arr(get(get(&out, "observations"), "asked")).is_empty() {
			if let Some(o) = out.get_mut("observations") {
				o.remove("asked");
			}
		}
	}
	let full_kept = qa_groups(&out).iter().filter(|g| has(g, "worst")).count();
	more.set("groups", Value::Num(groups.len() as f64 - full_kept as f64));
	spread(&out, &Value::obj(vec![("more", more)]))
}

fn qa_groups(out: &Value) -> Vec<Value> {
	arr(get(get(out, "qa"), "groups")).to_vec()
}
fn set_groups(out: &mut Value, g: Vec<Value>) {
	if let Some(q) = out.get_mut("qa") {
		q.set("groups", list(g));
	}
}

/// `reportPage(parts, specId, part, from, budget)`: one page of a stored part for motion.report: items from index
/// `from` on, as many as fit the budget (at least one). parts = { groups: [], timeline: [], probes: { name: result } }.
pub fn report_page(parts: &Value, spec_id: &Value, part: &str, from: usize, budget: usize) -> Value {
	let all: Vec<Value> = if part == "probes" {
		entries(get(parts, "probes")).iter().map(|(name, r)| spread(&Value::obj(vec![("name", s(name.clone()))]), r)).collect()
	} else {
		arr(get(parts, part)).to_vec()
	};
	let page = |items: &[Value], next: Value| Value::obj(vec![("specId", spec_id.clone()), ("part", s(part)), ("from", Value::Num(from as f64)), ("items", list(items.to_vec())), ("next", next)]);
	let mut items: Vec<Value> = Vec::new();
	let mut next = Value::Null;
	for (i, item) in all.iter().enumerate().skip(from) {
		let mut trial = items.clone();
		trial.push(item.clone());
		if !items.is_empty() && size(&page(&trial, Value::Num((i + 1) as f64))) > budget {
			next = Value::Num(i as f64);
			break;
		}
		items.push(item.clone());
	}
	page(&items, next)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn brief_lines() {
		let a = parse(r#"{"specId":"spec-1","installed":false,"qa":{"ok":false,"problems":2,"total":5,"goals":[{"name":"g1","ok":false,"kind":"near","value":0.2,"at":10,"need":0.05},{"name":"g2","ok":true}],"groups":[{"kind":"GOAL","subject":"g1"},{"kind":"POP","subject":"hips","count":3,"first":4,"last":9}]}}"#).unwrap();
		assert_eq!(brief_of(&a).unwrap(), vec!["spec-1 qa 2 problems (5 issues), not installed", "goals 1/2; MISS g1 0.2 f10 (<= 0.05)", "POP hips x3 f4-9"]);
		assert!(brief_of(&parse(r#"{"specId":"x"}"#).unwrap()).is_none());
		let ok = parse(r#"{"qa":{"ok":true,"total":0}}"#).unwrap();
		assert_eq!(brief_of(&ok).unwrap(), vec!["spec qa ok"]);
	}

	#[test]
	fn small_answers_pass_and_pages_split() {
		let a = parse(r#"{"specId":"spec-1","frames":24}"#).unwrap();
		assert_eq!(fit_output(&a, MOTION_OUTPUT_BUDGET), a);
		let parts = parse(r#"{"groups":[{"a":"xxxxxxxxxx"},{"a":"yyyyyyyyyy"},{"a":"zzzzzzzzzz"}]}"#).unwrap();
		let p = report_page(&parts, &s("spec-1"), "groups", 0, 90);
		assert_eq!(arr(get(&p, "items")).len(), 1);
		assert_eq!(get(&p, "next"), &Value::Num(1.0));
		let p = report_page(&parts, &s("spec-1"), "groups", 2, 6000);
		assert_eq!(get(&p, "next"), &Value::Null);
		assert_eq!(arr(get(&p, "items")).len(), 1);
	}

	#[test]
	fn a_big_answer_is_cut_to_the_budget() {
		let groups: Vec<String> = (0..40).map(|i| format!(r#"{{"kind":"POP","subject":"part{i}","count":1,"severity":1,"first":{i},"last":{i},"worst":1,"hint":"{}"}}"#, "h".repeat(200))).collect();
		let a = parse(&format!(r#"{{"specId":"spec-9","qa":{{"ok":false,"total":40,"groups":[{}]}},"timeline":[],"ms":{{"total":3}}}}"#, groups.join(","))).unwrap();
		let out = fit_output(&a, MOTION_OUTPUT_BUDGET);
		assert!(size(&out) <= MOTION_OUTPUT_BUDGET);
		let more = get(&out, "more");
		assert_eq!(get(more, "specId"), &s("spec-9"));
		let cut = get(more, "groups").as_f64().unwrap();
		assert!(cut > 0.0 && cut < 40.0);
		assert_eq!(arr(get(get(&out, "qa"), "groups")).len(), 40);
		assert_eq!(text(&arr(get(&out, "brief"))[0]), "spec-9 qa 40 problems (40 issues)");
	}
}
