//! src/lowvis/pi/placed.mjs (40 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_placed
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;

fn is_term(c: char) -> bool {
	matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}
/// The line starts of a text (regular expression `^` with the m flag), as char indices.
fn line_starts(t: &[char]) -> Vec<usize> {
	let mut out = vec![0];
	for (i, c) in t.iter().enumerate() {
		if is_term(*c) {
			out.push(i + 1);
		}
	}
	out
}
fn word_at(t: &[char], at: usize, w: &str) -> bool {
	let w: Vec<char> = w.chars().collect();
	at + w.len() <= t.len() && (0..w.len()).all(|k| t[at + k].to_ascii_lowercase() == w[k] && (t[at + k].is_ascii() || t[at + k] == w[k]))
}
/// `/^\s*Missing:\s*(.+)$/im.exec(text)?.[1]`.
pub fn missing_group(text: &str) -> Option<String> {
	let t: Vec<char> = text.chars().collect();
	for st in line_starts(&t) {
		let mut i = st;
		while i < t.len() && is_space(t[i]) {
			i += 1;
		}
		if !word_at(&t, i, "missing:") {
			continue;
		}
		let from = i + 8;
		let mut e = from;
		while e < t.len() && is_space(t[e]) {
			e += 1;
		}
		if e < t.len() {
			// a character that is no space: .+ runs from it to the line's end
			let mut z = e;
			while z < t.len() && !is_term(t[z]) {
				z += 1;
			}
			return Some(t[e..z].iter().collect());
		}
		// the end of the text: .+ takes the last space that is no line terminator, up to the line's end
		if let Some(k) = (from..e).rev().find(|k| !is_term(t[*k])) {
			let mut z = k;
			while z < t.len() && !is_term(t[z]) {
				z += 1;
			}
			return Some(t[k..z].iter().collect());
		}
	}
	None
}
/// `/^\s*Install:\s*no\b/im.test(text)`.
pub fn install_no(text: &str) -> bool {
	let t: Vec<char> = text.chars().collect();
	for st in line_starts(&t) {
		let mut i = st;
		while i < t.len() && is_space(t[i]) {
			i += 1;
		}
		if !word_at(&t, i, "install:") {
			continue;
		}
		let mut e = i + 8;
		while e < t.len() && is_space(t[e]) {
			e += 1;
		}
		if word_at(&t, e, "no") && (e + 2 >= t.len() || !(t[e + 2].is_ascii_alphanumeric() || t[e + 2] == '_')) {
			return true;
		}
	}
	false
}

/// `placedText(n, scene, report, said = "")`.
pub fn placed_text(n: &JsVal, scene: &JsVal, report: &JsVal, said: &JsVal) -> Res<JsVal> {
	let count = |list: &JsVal, word: &str| {
		let l = match list {
			JsVal::Arr(a) => Some(a.len()),
			JsVal::Str(t) => Some(len16(t)),
			_ => None,
		};
		format!("{} {word}{}", l.unwrap_or(0), if l == Some(1) { "" } else { "s" })
	};
	let said = if *said == JsVal::Undef { s("") } else { said.clone() };
	let mut lines = vec![s(format!("motion {}: scene placed ({}, {}), no spec yet: no motion compiled, nothing measured", text(n), count(&get(scene, "characters"), "character"), count(&get(scene, "props"), "prop"))), said];
	if matches!(report, JsVal::Str(r) if !trim(r).is_empty()) {
		lines.push(s("The report was not taken: there is no motion to report on."));
	}
	Ok(s(lines.iter().filter(|x| truthy(x)).map(text).collect::<Vec<_>>().join("\n")))
}

/// `fieldsOf(words, reported, text)`.
pub fn fields_of(words: &JsVal, reported: &JsVal, text: &JsVal) -> Res<JsVal> {
	let tx = if truthy(text) { Some(jsx_text(text)) } else { None };
	let line_missing = tx.as_ref().and_then(|t| missing_group(t)).map(|g| s(trim(&g).to_string())).unwrap_or(JsVal::Null);
	let line_install = if tx.as_ref().is_some_and(|t| install_no(t)) { b(false) } else { JsVal::Null };
	if !truthy(words) {
		return Ok(obj(vec![("missing", line_missing)]));
	}
	let line = |k: &str| if k == "missing" { line_missing.clone() } else { line_install.clone() };
	let given: Vec<String> = ["missing", "install"].iter().filter(|k| !or(&get(reported, k), JsVal::Null).is_nullish()).map(|k| k.to_string()).collect();
	let from_text: Vec<String> = ["missing", "install"].iter().filter(|k| !given.contains(&k.to_string()) && line(k) != JsVal::Null).map(|k| k.to_string()).collect();
	let fields = if truthy(reported) {
		obj(vec![("via", s("report call")), ("given", strs(&given)), ("fromText", strs(&from_text))])
	} else {
		obj(vec![("via", if tx.is_some() { s("text") } else { JsVal::Null }), ("given", strs(&from_text))])
	};
	Ok(obj(vec![("missing", or(&get(reported, "missing"), line_missing.clone())), ("install", or(&get(reported, "install"), line_install.clone())), ("fields", fields)]))
}

/// `reportTaken(report, seen, told, prevRows)`.
pub fn report_taken(report: &JsVal, seen: &JsVal, told: &JsVal, prev_rows: &JsVal) -> Res<JsVal> {
	let r = match report {
		JsVal::Str(r) if !trim(r).is_empty() => r.clone(),
		_ => return Ok(obj(vec![("line", s(""))])),
	};
	let list = items(told);
	let moved = if truthy(prev_rows) { list.iter().filter(|t| !truthy(&get(t, "was")) || truthy(&get(t, "worse"))).count() } else { list.len() };
	if !truthy(seen) {
		return Ok(obj(vec![("line", s("The report was not taken: you have read no compile before this one; the run goes on."))]));
	}
	if moved > 0 {
		return Ok(obj(vec![("line", s(format!("The report was not taken: {moved} of this compile's rows {} new or worse than in the compile before; the run goes on.", if moved == 1 { "is" } else { "are" })))]));
	}
	Ok(obj(vec![("report", s(trim(&r).to_string())), ("line", s(""))]))
}

/// `hasMissingLine(text)`.
pub fn has_missing_line(text: &JsVal) -> Res<JsVal> {
	Ok(b(matches!(text, JsVal::Str(t) if missing_group(t).is_some())))
}

fn jsx_text(v: &JsVal) -> String {
	text(v)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("placedText", |call: &mut Call| {
			let n: JsVal = call.arg(0);
			let scene: JsVal = call.arg(1);
			let report: JsVal = call.arg(2);
			let said: JsVal = call.arg(3);
			let result_ = placed_text(&n, &scene, &report, &said);
			call.done(result_)
		}),
		("fieldsOf", |call: &mut Call| {
			let words: JsVal = call.arg(0);
			let reported: JsVal = call.arg(1);
			let text: JsVal = call.arg(2);
			let result_ = fields_of(&words, &reported, &text);
			call.done(result_)
		}),
		("reportTaken", |call: &mut Call| {
			let report: JsVal = call.arg(0);
			let seen: JsVal = call.arg(1);
			let told: JsVal = call.arg(2);
			let prev_rows: JsVal = call.arg(3);
			let result_ = report_taken(&report, &seen, &told, &prev_rows);
			call.done(result_)
		}),
		("hasMissingLine", |call: &mut Call| {
			let text: JsVal = call.arg(0);
			let result_ = has_missing_line(&text);
			call.done(result_)
		}),
	]
}
