//! src/lowvis/pi/hush.mjs (46 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_hush
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;

/// How a block names an entry: labelOf (the default), "" (a block of one line), `f<first word>` (a table row).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Label {
	Default,
	Empty,
	Row,
}
/// One block of an answer (compile-tool.mjs).
#[derive(Clone, Debug)]
pub struct Block {
	pub key: String,
	pub lines: Vec<String>,
	pub head: usize,
	pub label: Label,
	pub caption: bool,
	pub keep: bool,
}
impl Block {
	/// `block(key, lines, head = 0, more = {})` with lines.filter(Boolean).
	pub fn new(key: &str, lines: Vec<String>, head: usize, label: Label) -> Block {
		Block { key: key.into(), lines: lines.into_iter().filter(|l| !l.is_empty()).collect(), head, label, caption: false, keep: false }
	}
}
#[derive(Clone, Debug, Default)]
struct Told {
	title: String,
	told: Vec<(String, f64)>,
}
fn map_get(m: &[(String, f64)], k: &str) -> Option<f64> {
	m.iter().find(|(x, _)| x == k).map(|(_, v)| *v)
}
fn map_set(m: &mut Vec<(String, f64)>, k: &str, v: f64) {
	match m.iter_mut().find(|(x, _)| x == k) {
		Some(e) => e.1 = v,
		None => m.push((k.to_string(), v)),
	}
}
fn entries_of(lines: &[String]) -> Vec<String> {
	let mut out: Vec<String> = Vec::new();
	for line in lines {
		if !out.is_empty() && line.chars().next().is_some_and(is_space) {
			let l = out.last_mut().unwrap();
			l.push('\n');
			l.push_str(line);
		} else {
			out.push(line.clone());
		}
	}
	out
}
fn first_colon(t: &str) -> &str {
	t.split(':').next().unwrap_or("")
}
fn label_of(entry: &str) -> String {
	let first = entry.split('\n').next().unwrap_or("");
	let first = first.strip_prefix("- ").unwrap_or(first);
	trim(first_colon(first)).to_string()
}
fn line_count(list: &[String]) -> usize {
	list.iter().map(|t| t.split('\n').count()).sum()
}
/// What an answer did not repeat: { lines, chars }.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Saved {
	pub lines: f64,
	pub chars: f64,
}
/// createHush(): what the answers before told, block by block.
#[derive(Clone, Debug, Default)]
pub struct Hush {
	before: Vec<(String, Told)>,
}
impl Hush {
	pub fn new() -> Hush {
		Hush::default()
	}
	/// `hush.tell(n, blocks)` -> (the lines of each block, saved).
	pub fn tell(&mut self, n: f64, blocks: &[Block]) -> (Vec<Vec<String>>, Saved) {
		let mut outs: Vec<Vec<String>> = Vec::new();
		let mut next: Vec<(String, Told)> = Vec::new();
		let mut saved = Saved::default();
		let set_next = |next: &mut Vec<(String, Told)>, k: &str, v: Told| match next.iter_mut().find(|(x, _)| x == k) {
			Some(e) => e.1 = v,
			None => next.push((k.to_string(), v)),
		};
		for bl in blocks {
			let mut out: Vec<String> = Vec::new();
			let had = self.before.iter().find(|(k, _)| *k == bl.key).map(|(_, v)| v.clone());
			if bl.lines.is_empty() {
				if bl.keep {
					if let Some(h) = &had {
						set_next(&mut next, &bl.key, h.clone());
					}
				}
				outs.push(out);
				continue;
			}
			let head = bl.head.min(bl.lines.len());
			let title: Vec<String> = bl.lines[..head].to_vec();
			let entries = if bl.caption { bl.lines.clone() } else { entries_of(&bl.lines[head..]) };
			let mut told: Vec<(String, f64)> = Vec::new();
			let title_text = title.join("\n");
			if bl.caption {
				for line in &entries {
					let at = had.as_ref().and_then(|h| map_get(&h.told, line));
					let mark = match at {
						None => line.clone(),
						Some(a) => format!("{}: as in the answer to motion {}", first_colon(line), ns(a)),
					};
					if len16(&mark) < len16(line) {
						saved.lines += 1.0;
						saved.chars += (len16(line) - len16(&mark)) as f64;
						map_set(&mut told, line, at.unwrap());
						out.push(mark);
					} else {
						map_set(&mut told, line, n);
						out.push(line.clone());
					}
				}
				set_next(&mut next, &bl.key, Told { title: title_text, told });
				outs.push(out);
				continue;
			}
			let mut from: Vec<(f64, Vec<String>)> = Vec::new();
			let had_told = |e: &str| had.as_ref().and_then(|h| map_get(&h.told, e));
			let fresh: Vec<String> = entries.iter().filter(|e| had_told(e).is_none()).cloned().collect();
			for entry in &entries {
				if let Some(at) = had_told(entry) {
					let label = match bl.label {
						Label::Default => label_of(entry),
						Label::Empty => String::new(),
						Label::Row => format!("f{}", split_ws(entry)[0]),
					};
					match from.iter_mut().find(|(a, _)| *a == at) {
						Some(e) => e.1.push(label),
						None => from.push((at, vec![label])),
					}
				}
			}
			sort_by(&mut from, |a, b| a.0 - b.0);
			let marks: Vec<String> = from.iter().map(|(at, labels)| format!("({} as in the answer to motion {}{})", bl.key, ns(*at), if labels.iter().any(|l| !l.is_empty()) { format!(": {}", labels.join("; ")) } else { String::new() })).collect();
			let had_title = had.as_ref().map(|h| h.title.clone());
			let mut shown: Vec<String> = Vec::new();
			if !fresh.is_empty() || had_title.as_deref() != Some(title_text.as_str()) {
				shown.extend(title.iter().cloned());
			}
			shown.extend(fresh.iter().cloned());
			shown.extend(marks.iter().cloned());
			let chars = len16(&bl.lines.join("\n")) as f64 - len16(&shown.join("\n")) as f64;
			if marks.is_empty() || chars <= 0.0 {
				out.extend(bl.lines.iter().cloned());
				for e in &entries {
					map_set(&mut told, e, n);
				}
				set_next(&mut next, &bl.key, Told { title: title_text, told });
				outs.push(out);
				continue;
			}
			for e in &entries {
				map_set(&mut told, e, had_told(e).unwrap_or(n));
			}
			saved.lines += line_count(&bl.lines) as f64 - line_count(&fresh) as f64 - (shown.len() - fresh.len() - marks.len()) as f64;
			saved.chars += chars;
			out.extend(shown);
			set_next(&mut next, &bl.key, Told { title: title_text, told });
			outs.push(out);
		}
		self.before = next;
		(outs, saved)
	}
}

/// `createHush()`.
pub fn create_hush() -> Res<JsVal> {
	Ok(obj(vec![("tell", JsVal::Fn("tell".into(), None))]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("createHush", |call: &mut Call| {
			let result_ = create_hush();
			call.done(result_)
		}),
	]
}
