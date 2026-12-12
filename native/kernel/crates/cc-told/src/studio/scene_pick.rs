//! src/lowvis/studio/scene-pick.js (37 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_scene_pick
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(clippy::all)]
use super::scene::jsx::*;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use std::cmp::Ordering;

/// A number's sign as an ordering (a comparator's result as Array.prototype.sort reads it: NaN as 0).
pub fn cmp_num(d: f64) -> Ordering {
	if d < 0.0 {
		Ordering::Less
	} else if d > 0.0 {
		Ordering::Greater
	} else {
		Ordering::Equal
	}
}
/// /[\p{L}\p{N}_-]/u.
fn in_word(c: Option<char>) -> bool {
	matches!(c, Some(ch) if ch.is_alphabetic() || ch.is_numeric() || ch == '_' || ch == '-')
}
/// A test of whether the texts name a string as a whole word (case ignored; under 2 characters never).
pub struct Namer {
	text: Vec<char>,
}
impl Namer {
	pub fn new(texts: &JsVal) -> Namer {
		let parts: Vec<String> = arr(texts).iter().filter_map(|t| t.str().filter(|x| !x.is_empty()).map(String::from)).collect();
		Namer { text: parts.join("\n").to_lowercase().chars().collect() }
	}
	pub fn says_str(&self, value: &str) -> bool {
		let s: Vec<char> = value.trim().to_lowercase().chars().collect();
		if self.text.is_empty() || s.len() < 2 {
			return false;
		}
		let t = &self.text;
		let mut i = 0;
		while i + s.len() <= t.len() {
			if t[i..i + s.len()] == s[..] {
				let before = if i == 0 { None } else { Some(t[i - 1]) };
				if !in_word(before) && !in_word(t.get(i + s.len()).copied()) {
					return true;
				}
			}
			i += 1;
		}
		false
	}
	/// says(value): String(value ?? "").
	pub fn says(&self, value: &JsVal) -> bool {
		self.says_str(&if value.is_nullish() { String::new() } else { js_string(value) })
	}
}

/// `namer(texts)`: a function (its trace compares any function as the same).
pub fn namer(texts: &JsVal) -> Res<JsVal> {
	let _ = Namer::new(texts);
	Ok(JsVal::Fn(String::new(), None))
}

/// One candidate: (class, index, the row's x and z).
pub struct Candidate<'a> {
	pub row: &'a JsVal,
	pub cls: String,
	pub index: f64,
}
/// The candidates chosen (their positions in `candidates`), per class in the order the classes first show; a class
/// within max whole, past it what `first` is true for and then the nearest to a character, then the oldest.
pub fn choose_of(candidates: &[Candidate], first: &mut dyn FnMut(&JsVal) -> bool, characters: &[[f64; 2]], max: f64) -> Vec<usize> {
	let away = |row: &JsVal| if characters.is_empty() { 0.0 } else { min_of(&characters.iter().map(|c| hypot(&[fin(row.get("x"), 0.0) - c[0], fin(row.get("z"), 0.0) - c[1]])).collect::<Vec<_>>()) };
	let mut chosen: Vec<usize> = Vec::new();
	let mut classes: Vec<String> = Vec::new();
	for c in candidates {
		if !classes.contains(&c.cls) {
			classes.push(c.cls.clone());
		}
	}
	for cls in classes {
		let list: Vec<usize> = (0..candidates.len()).filter(|&i| candidates[i].cls == cls).collect();
		if list.len() as f64 <= max {
			for i in list {
				if !chosen.contains(&i) {
					chosen.push(i);
				}
			}
			continue;
		}
		let mut keyed: Vec<(usize, f64, f64)> = list.iter().map(|&i| (i, if first(candidates[i].row) { 0.0 } else { 1.0 }, away(candidates[i].row))).collect();
		keyed.sort_by(|x, y| {
			let d = x.1 - y.1;
			if d != 0.0 && !d.is_nan() {
				return cmp_num(d);
			}
			let d = x.2 - y.2;
			if d != 0.0 && !d.is_nan() {
				return cmp_num(d);
			}
			cmp_num(candidates[x.0].index - candidates[y.0].index)
		});
		for (k, (i, r, _)) in keyed.iter().enumerate() {
			if *r == 0.0 || (k as f64) < max {
				if !chosen.contains(i) {
					chosen.push(*i);
				}
			}
		}
	}
	chosen
}

/// `choose(candidates, { first, characters, max })` -> Set of rows.
pub fn choose(candidates: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	Err(thrown(format!("choose takes its first() as a Rust function: call choose_of ({} candidates, {})", arr(candidates).len(), arg1.get("max").num().unwrap_or(0.0))))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("namer", |call: &mut Call| {
			let texts: JsVal = call.arg(0);
			let result_ = namer(&texts);
			call.done(result_)
		}),
		("choose", |call: &mut Call| {
			let candidates: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let mut first = call.callback(1);
			let list: Vec<Candidate> = arr(&candidates).iter().map(|c| Candidate { row: c.get("row"), cls: js_string(c.get("cls")), index: c.get("index").num().unwrap_or(f64::NAN) }).collect();
			let characters: Vec<[f64; 2]> = arr(arg1.get("characters")).iter().map(|c| [fin(c.get("at").get("0"), f64::NAN), fin(c.get("at").get("1"), f64::NAN)]).collect();
			let chosen = choose_of(&list, &mut |row: &JsVal| truthy(&first(std::slice::from_ref(row))), &characters, arg1.get("max").num().unwrap_or(0.0));
			let rows: Vec<JsVal> = chosen.iter().map(|&i| list[i].row.clone()).collect();
			call.done::<JsVal>(Ok(JsVal::set(rows)))
		}),
	]
}
