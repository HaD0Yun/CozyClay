//! src/lowvis/pi/told.mjs (153 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_told
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use crate::pi::measure::{is_spike_r, row_id_r};
use crate::pi::span::all_same as all_same_js;

const MAX_ROWS: f64 = 20.0;
const MORE: usize = 4;
const PER: f64 = 240.0;
const ROW_CHARS: f64 = 400.0;
const SAME: f64 = 0.05;
const ASKED: [&str; 18] = ["carryGap", "carryIn", "gripDrift", "gripTurn", "cut:", "place:", "seat:", "ride:", "balance:", "jump:", "gap:", "body:", "heldTurn:", "assist:", "load:", "lift:", "low:", "palm:"];

/// The bound on listed rows of a clip of F frames.
pub fn row_bound_n(ff: f64) -> f64 {
	max_of(&[MAX_ROWS, round(MAX_ROWS * ff / PER)])
}
fn badness(r: &JsVal) -> f64 {
	let w = fnum(r, "worse");
	if w > 0.0 {
		fnum(r, "value")
	} else if w < 0.0 {
		max_of(&[0.0, -fnum(r, "value")])
	} else {
		0.0
	}
}
fn numd(v: f64, d: usize) -> String {
	let lim = 0.5 * if d == 2 { 0.01 } else { 0.1 };
	to_fixed(if v.abs() < lim { 0.0 } else { v }, d)
}
fn shown(r: &JsVal, v: f64) -> String {
	numd(v, if same(&get(r, "unit"), &s("m/s")) { 2 } else { 1 })
}
fn none_r(r: &JsVal) -> bool {
	let (nm, tol) = (get(r, "normal"), get(r, "tol"));
	(!nm.is_nullish() && (fnum(r, "value") - num(&nm)).abs() < SAME) || (!tol.is_nullish() && fnum(r, "value") <= num(&tol))
}
fn in_span(r: &JsVal, i: &JsVal) -> bool {
	let f = get(r, "frame");
	!f.is_nullish() && num(&f) >= fnum(i, "a") && num(&f) <= fnum(i, "b")
}
fn kind(r: &JsVal) -> JsVal {
	or(&get(r, "short"), get(r, "label"))
}
fn name_of(i: &JsVal) -> JsVal {
	or(&get(i, "of"), get(i, "tag"))
}
/// rowText(t).
pub fn row_text(t: &JsVal) -> String {
	let (frame, who, note, more) = (get(t, "frame"), get(t, "who"), get(t, "note"), get(t, "moreText"));
	format!(
		"{}: {} {}{}{}{}{}",
		text(&get(t, "label")),
		shown(t, fnum(t, "value")),
		text(&get(t, "unit")),
		if frame.is_nullish() { String::new() } else { format!(" @f{}", text(&frame)) },
		if truthy(&who) { format!(" {}", text(&who)) } else { String::new() },
		if truthy(&note) { format!(" ({})", text(&note)) } else { String::new() },
		if truthy(&more) { format!("; {}", text(&more)) } else { String::new() }
	)
}
/// trim(listed, F): indices taken out of `listed` until the bound holds.
fn trim(rows: &[JsVal], listed: &mut Vec<usize>, ff: f64) -> Vec<usize> {
	let bound = row_bound_n(ff);
	let mut gone = Vec::new();
	let chars = |l: &Vec<usize>| l.iter().map(|k| len16(&row_text(&rows[*k]))).sum::<usize>() as f64;
	while listed.len() as f64 > bound || (listed.len() as f64 > MAX_ROWS && chars(listed) > bound * ROW_CHARS) {
		let mut nk: Vec<(JsVal, usize)> = Vec::new();
		for k in listed.iter() {
			let kd = kind(&rows[*k]);
			match nk.iter_mut().find(|(x, _)| includes(std::slice::from_ref(x), &kd)) {
				Some(e) => e.1 += 1,
				None => nk.push((kd, 1)),
			}
		}
		let mut most = nk[0].clone();
		for y in nk.iter().skip(1) {
			if y.1 > most.1 {
				most = y.clone();
			}
		}
		let of: Vec<usize> = listed.iter().copied().filter(|k| includes(std::slice::from_ref(&most.0), &kind(&rows[*k]))).collect();
		let mut least = of[0];
		for y in of.iter().skip(1) {
			if badness(&rows[*y]) < badness(&rows[least]) {
				least = *y;
			}
		}
		gone.push(least);
		let at = listed.iter().position(|k| *k == least).unwrap();
		listed.remove(at);
	}
	gone
}
/// toldRows(rows, feature, said, frames); said: (id, value) in Map order.
pub fn told_rows_r(rows: &[JsVal], feature: &JsVal, said: &mut Vec<(String, f64)>, frames: f64) -> Vec<JsVal> {
	let lean = same(&get(feature, "text"), &s("lean"));
	let mut out: Vec<JsVal> = Vec::new();
	let id = |r: &JsVal, i: &JsVal| format!("{}|{}", row_id_r(r), text(&get(i, "tag")));
	let said_get = |said: &Vec<(String, f64)>, k: &str| said.iter().find(|x| x.0 == k).map(|x| x.1);
	for r in rows {
		let key = text(&get(r, "key"));
		let reach = key.starts_with("reach:");
		let wanted = if key.starts_with("inside:") { truthy(&get(feature, "inside")) } else if lean { ASKED.iter().any(|p| key.starts_with(p)) || (truthy(&get(feature, "reach")) && reach && fnum(r, "value") > 10.0) } else { !reach };
		if !wanted || (lean && none_r(r)) {
			continue;
		}
		let stays = |i: &JsVal| {
			let st = get(i, "settled");
			truthy(&st) && said_get(said, &id(r, i)).is_some_and(|v| (v - fnum(i, "value")).abs() <= num(&st))
		};
		let rinst = get(r, "inst");
		let inst: Vec<JsVal> = if reach { items(&rinst).into_iter().filter(|i| !stays(i) && (!lean || fnum(i, "value") > 10.0)).collect() } else { items(&rinst) };
		if truthy(&rinst) && inst.is_empty() {
			continue;
		}
		let rv = fnum(r, "value");
		let main = inst.iter().position(|i| in_span(r, i) && (fnum(i, "value") - rv).abs() < 1e-6).or_else(|| inst.iter().position(|i| in_span(r, i))).or(if inst.is_empty() { None } else { Some(0) });
		let mut t = match main {
			Some(m) if get(&inst[m], "note") != JsVal::Undef && (fnum(&inst[m], "value") - rv).abs() > 1e-6 => spread(r, vec![("value", get(&inst[m], "value")), ("frame", get(&inst[m], "frame")), ("note", get(&inst[m], "note"))]),
			_ => spread(r, vec![]),
		};
		if let Some(m) = main {
			let spans = arr(inst.iter().map(|i| obj(vec![("a", get(i, "a")), ("b", get(i, "b")), ("value", get(i, "value")), ("of", name_of(i))])).collect());
			let more = if truthy(&get(r, "listed")) { arr(vec![]) } else { arr(inst.iter().enumerate().filter(|(k, _)| *k != m).map(|(_, i)| i.clone()).collect()) };
			jsv::set(&mut t, "span", inst[m].clone());
			jsv::set(&mut t, "spans", spans);
			jsv::set(&mut t, "more", more);
		}
		let more = items(&get(&t, "more"));
		let more_text = if more.is_empty() {
			String::new()
		} else {
			format!("also {}{}", more.iter().take(MORE).map(|i| format!("{}: {} {} @f{}", text(&get(i, "tag")), shown(&t, fnum(i, "value")), text(&get(&t, "unit")), text(&get(i, "frame")))).collect::<Vec<_>>().join(", "), if more.len() > MORE { format!(", and {} more", more.len() - MORE) } else { String::new() })
		};
		jsv::set(&mut t, "moreText", s(more_text));
		out.push(t);
	}
	let mut listed: Vec<usize> = (0..out.len()).collect();
	for k in trim(&out, &mut listed, frames) {
		jsv::set(&mut out[k], "unlisted", b(true));
	}
	for k in listed {
		let t = out[k].clone();
		let mut list: Vec<(bool, JsVal)> = vec![(true, get(&t, "span"))];
		list.extend(items(&get(&t, "more")).into_iter().take(MORE).map(|i| (false, i)));
		for (is_span, i) in list {
			if !truthy(&get(&i, "settled")) {
				continue;
			}
			let key = id(&t, &i);
			if is_span {
				if let Some(v) = said_get(said, &key) {
					jsv::set(&mut out[k], "before", n(v));
				}
			}
			match said.iter_mut().find(|x| x.0 == key) {
				Some(e) => e.1 = fnum(&i, "value"),
				None => said.push((key, fnum(&i, "value"))),
			}
		}
	}
	out
}
fn overlaps(x: &JsVal, y: &JsVal) -> bool {
	fnum(x, "a") <= fnum(y, "b") && fnum(y, "a") <= fnum(x, "b")
}
fn same_instance(x: &JsVal, y: &JsVal) -> bool {
	let nx = name_of(x);
	(!nx.is_nullish() && same(&nx, &name_of(y))) || overlaps(x, y)
}
fn previous(t: &JsVal, p: Option<&JsVal>) -> Option<JsVal> {
	let span = get(t, "span");
	let mut best: Option<JsVal> = None;
	if truthy(&span) {
		if let Some(p) = p {
			let ns_ = name_of(&span);
			best = items(&get(p, "spans")).into_iter().find(|i| !get(i, "of").is_nullish() && same(&get(i, "of"), &ns_));
		}
	}
	if let Some(p) = p {
		if !truthy(&span) || !truthy(&get(p, "spans")) {
			return Some(p.clone());
		}
	}
	let mut most = 0.0;
	if let Some(p) = p {
		if best.is_none() {
			for i in items(&get(p, "spans")) {
				if overlaps(&span, &i) {
					let nn = min_of(&[fnum(&span, "b"), fnum(&i, "b")]) - max_of(&[fnum(&span, "a"), fnum(&i, "a")]) + 1.0;
					if nn > most {
						best = Some(i);
						most = nn;
					}
				}
			}
		}
	}
	match (best, p) {
		(Some(bst), Some(p)) => Some(spread(p, vec![("value", get(&bst, "value"))])),
		_ => {
			let bf = get(t, "before");
			if !bf.is_nullish() {
				Some(spread(t, vec![("value", bf)]))
			} else {
				None
			}
		}
	}
}
fn against(row: &JsVal, prev: &Option<JsVal>) -> (String, bool) {
	let Some(prev) = prev else { return (" [new]".into(), false) };
	if (fnum(row, "value") - fnum(prev, "value")).abs() < SAME {
		return (" [same]".into(), false);
	}
	let worse = badness(row) - badness(prev) > max_of(&[0.05, 0.05 * badness(prev)]);
	(format!(" [was {}{}]", shown(row, fnum(prev, "value")), if worse { format!(", {}", text(&or(&get(row, "word"), s("worse")))) } else { String::new() }), worse)
}
/// streakOf(told, before).
pub fn streak_of_r(told: &[JsVal], before: &JsVal) -> JsVal {
	let mut kept = obj(vec![]);
	for t in told {
		let id = row_id_r(t);
		let sp = get(&get(before, "spans"), &id);
		let c = get(&get(before, "counts"), &id);
		let span = get(t, "span");
		if truthy(&c) && (!truthy(&span) || !truthy(&sp) || same_instance(&span, &sp)) {
			jsv::set(&mut kept, &id, c);
		}
	}
	let mut counts = obj(vec![]);
	for r in told {
		if !get(r, "spike").is_nullish() && badness(r) > fnum(r, "spike") {
			let id = row_id_r(r);
			jsv::set(&mut counts, &id, n(num_or(&get(&kept, &id), 0.0) + 1.0));
		}
	}
	let mut spans = obj(vec![]);
	for t in told {
		let span = get(t, "span");
		let id = row_id_r(t);
		if truthy(&span) && truthy(&get(&counts, &id)) {
			jsv::set(&mut spans, &id, obj(vec![("a", get(&span, "a")), ("b", get(&span, "b")), ("of", name_of(&span))]));
		}
	}
	let _ = is_spike_r;
	obj(vec![("counts", counts), ("spans", spans)])
}
fn frames_of_t(t: &JsVal) -> Option<(f64, f64)> {
	let spans = items(&get(t, "spans"));
	if !spans.is_empty() {
		return Some((min_of(&spans.iter().map(|i| fnum(i, "a")).collect::<Vec<_>>()), max_of(&spans.iter().map(|i| fnum(i, "b")).collect::<Vec<_>>())));
	}
	let f = get(t, "frame");
	if f.is_nullish() {
		None
	} else {
		Some((num(&f), num(&f)))
	}
}
fn stretch_of(f: f64, ff: f64) -> String {
	let a = (f / PER).floor() * PER;
	format!("f{}-{}", ns(a), ns(min_of(&[ff, a + PER]) - 1.0))
}
fn counted(rows: &[JsVal], ff: f64) -> String {
	let mut kinds: Vec<(JsVal, f64, JsVal, Vec<(String, f64)>)> = Vec::new();
	for r in rows {
		let kd = kind(r);
		let i = match kinds.iter().position(|x| includes(std::slice::from_ref(&x.0), &kd)) {
			Some(i) => i,
			None => {
				kinds.push((kd, 0.0, r.clone(), vec![]));
				kinds.len() - 1
			}
		};
		let e = &mut kinds[i];
		e.1 += 1.0;
		if badness(r) > badness(&e.2) {
			e.2 = r.clone();
		}
		let f = get(r, "frame");
		let st = if f.is_nullish() { "no frame".to_string() } else { stretch_of(num(&f), ff) };
		match e.3.iter_mut().find(|x| x.0 == st) {
			Some(x) => x.1 += 1.0,
			None => e.3.push((st, 1.0)),
		}
	}
	kinds.iter().map(|(k, nn, top, at)| format!("{} x{} up to {} {}{}", text(k), ns(*nn), shown(top, fnum(top, "value")), text(&get(top, "unit")), if ff > PER { format!(" ({})", at.iter().map(|(st, c)| format!("{st}: {}", ns(*c))).collect::<Vec<_>>().join(", ")) } else { String::new() })).collect::<Vec<_>>().join(", ")
}
/// `from.replace(/ \(.*\)$/, "")`.
fn cut_paren(from: &str) -> String {
	let mut i = 0;
	while let Some(k) = from[i..].find(" (").map(|k| k + i) {
		let rest = &from[k + 2..];
		if rest.ends_with(')') && !rest.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
			return from[..k].to_string();
		}
		i = k + 1;
	}
	from.to_string()
}
/// The memo of checkLines kept over a run: the rows an answer has listed, and whether the way to see the others was said.
#[derive(Clone, Debug, Default)]
pub struct Memo {
	pub seen: Vec<String>,
	pub way: bool,
}
/// What checkLines is given besides the rows.
pub struct At<'a> {
	pub diff: JsVal,
	pub frames: f64,
	pub look: Option<(f64, f64)>,
	pub against: String,
	pub unseen: bool,
	pub hushed: Option<&'a [JsVal]>,
}
/// What checkLines gives.
pub struct Checks {
	pub lines: Vec<String>,
	pub same: bool,
	pub hushed: Vec<JsVal>,
	pub told: Vec<JsVal>,
}
pub fn check_lines_r(told: &[JsVal], prev_told: Option<&[JsVal]>, counts: &JsVal, at: &At, memo: &mut Memo) -> Res<Checks> {
	let ff = at.frames;
	let from = at.against.as_str();
	let key_of = |r: &JsVal| text(&get(r, "key"));
	let now_count = |k: &str| told.iter().filter(|r| key_of(r) == k).count();
	let then: Vec<&JsVal> = prev_told.map(|p| p.iter().collect()).unwrap_or_default();
	let prev_of = |t: &JsVal| -> Option<JsVal> {
		let k = key_of(t);
		let p: Vec<&&JsVal> = then.iter().filter(|r| key_of(r) == k).collect();
		if p.len() == 1 && now_count(&k) == 1 {
			return Some((*p[0]).clone());
		}
		p.into_iter().find(|r| same(&get(r, "frame"), &get(t, "frame"))).map(|r| (*r).clone())
	};
	let prev = prev_told.is_some();
	let row: Vec<f64> = told.iter().map(|r| num(&get(counts, &row_id_r(r)))).collect();
	let many: Vec<f64> = row.iter().copied().filter(|k| *k > 1.0).collect();
	let was: Vec<Option<JsVal>> = told.iter().map(|r| if prev { previous(r, prev_of(r).as_ref()) } else { None }).collect();
	let mut marks: Vec<(String, bool)> = told.iter().enumerate().map(|(k, r)| if prev { against(r, &was[k]) } else { (String::new(), false) }).collect();
	let same_all = !at.unseen && prev && marks.iter().all(|m| m.0 == " [same]") && told.len() == prev_told.map(|p| p.len()).unwrap_or(0) && told.iter().all(|t| prev_of(t).is_some_and(|p| get(&p, "moreText") == get(t, "moreText")) || (prev_of(t).is_none() && get(t, "moreText") == JsVal::Undef));
	let worse = marks.iter().filter(|m| m.1).count();
	let mut quiet: Vec<bool> = Vec::new();
	for (k, t) in told.iter().enumerate() {
		let q = if let Some(before) = at.hushed {
			before.iter().any(|x| x == t)
		} else {
			let f = frames_of_t(t);
			let p = prev_of(t);
			if truthy(&at.diff) && p.is_some() && marks[k].0 == " [same]" && !truthy(&get(t, "unlisted")) && row_text(t) == row_text(p.as_ref().unwrap()) && f.is_some() {
				let f = f.unwrap();
				let mut named: Vec<JsVal> = vec![get(t, "who"), get(t, "prop")];
				let key = key_of(t);
				named.extend(key.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).map(|x| s(x.to_string())));
				let named: Vec<JsVal> = named.into_iter().filter(truthy).collect();
				truthy(&all_same_js(&at.diff, &n(f.0), &n(f.1), &arr(named))?)
			} else {
				false
			}
		};
		quiet.push(q);
	}
	for (k, m) in marks.iter_mut().enumerate() {
		if row[k] > 1.0 && m.0.ends_with(']') {
			m.0 = format!("{}; spike {} compiles in a row]", &m.0[..m.0.len() - 1], ns(row[k]));
		}
	}
	let line = |k: usize| format!("- {}{}", row_text(&told[k]), marks[k].0);
	let all: Vec<usize> = (0..told.len()).collect();
	let listed: Vec<usize> = all.iter().copied().filter(|k| !truthy(&get(&told[*k], "unlisted")) && !quiet[*k]).collect();
	let rest: Vec<JsVal> = all.iter().filter(|k| truthy(&get(&told[**k], "unlisted"))).map(|k| told[*k].clone()).collect();
	let hushed: Vec<JsVal> = all.iter().filter(|k| quiet[**k]).map(|k| told[*k].clone()).collect();
	let id = |t: &JsVal| format!("{}\u{0}{}", key_of(t), row_text(t));
	let hidden: Vec<JsVal> = rest.iter().chain(hushed.iter()).filter(|t| !memo.seen.contains(&id(t))).cloned().collect();
	let again = hushed.iter().all(|t| memo.seen.contains(&id(t)));
	let mut met: Vec<JsVal> = match at.look {
		Some((a, bb)) => hidden.iter().filter(|t| match frames_of_t(t) { None => true, Some(f) => f.0 <= bb && a <= f.1 }).cloned().collect(),
		None => vec![],
	};
	let mut met_idx: Vec<usize> = (0..met.len()).collect();
	let more_idx = trim(&met, &mut met_idx, ff);
	let more: Vec<JsVal> = more_idx.iter().map(|k| met[*k].clone()).collect();
	met = met_idx.iter().map(|k| met[*k].clone()).collect();
	let mut looked: Vec<String> = Vec::new();
	if !met.is_empty() {
		let (a, bb) = at.look.unwrap();
		looked.push(format!("rows no answer has listed, at f{}-{}:", ns(a), ns(bb)));
		looked.extend(met.iter().map(|t| format!("- {}", row_text(t))));
		if !more.is_empty() {
			looked.push(format!("and {} more of them: {}", more.len(), counted(&more, ff)));
		}
	}
	let head = !same_all && (!listed.is_empty() || !rest.is_empty());
	let mut tail: Vec<String> = Vec::new();
	if !hushed.is_empty() {
		tail.push(format!("as in {}, where what they name is byte-equal, not listed{}: {}", if head { cut_paren(from) } else { from.to_string() }, if again { " again" } else { "" }, counted(&hushed, ff)));
	}
	if !rest.is_empty() {
		tail.push(format!("and {} more row{} not listed, the least of their kind: {}", rest.len(), if rest.len() == 1 { "" } else { "s" }, counted(&rest, ff)));
	}
	if !same_all && !tail.is_empty() && !hidden.is_empty() && !memo.way {
		let l = tail.pop().unwrap();
		tail.push(format!("{l}; a call that only looks, with frames, lists the rows no answer has listed, from its first to its last frame"));
		memo.way = true;
	}
	let lines: Vec<String> = if told.is_empty() {
		vec![]
	} else if same_all {
		let mut v = vec![format!("checks: every number is the same as in {from}{}", if many.is_empty() { String::new() } else { let (lo, hi) = (min_of(&many), max_of(&many)); format!("; {} past {} spike for {} compiles in a row", many.len(), if many.len() == 1 { "its" } else { "their" }, if lo == hi { ns(many[0]) } else { format!("{} to {}", ns(lo), ns(hi)) }) })];
		v.extend(looked.clone());
		v
	} else if !head {
		let mut v = vec![format!("checks: {}", tail.first().cloned().unwrap_or_else(|| "undefined".into()))];
		v.extend(looked.clone());
		v
	} else {
		let mut v = vec![format!("checks, each at its worst frame{}:", if prev { format!("; [was ..] is {from}{}", if worse > 0 { format!(", {worse} got worse") } else { String::new() }) } else { String::new() })];
		v.extend(listed.iter().map(|k| line(*k)));
		v.extend(tail.clone());
		v.extend(looked.clone());
		v
	};
	let mut seen_now: Vec<String> = if same_all { vec![] } else { listed.iter().map(|k| id(&told[*k])).collect() };
	seen_now.extend(met.iter().map(id));
	for x in seen_now {
		if !memo.seen.contains(&x) {
			memo.seen.push(x);
		}
	}
	let mut out_told = Vec::new();
	for k in listed.iter().copied().chain(all.iter().copied().filter(|k| quiet[*k])) {
		let mut f = vec![("key", get(&told[k], "key")), ("line", s(line(k))), ("was", b(was[k].is_some())), ("worse", b(marks[k].1))];
		if quiet[k] {
			f.push(("quiet", b(true)));
		}
		out_told.push(obj(f));
	}
	Ok(Checks { lines, same: same_all, hushed, told: out_told })
}

/// `toldRows(rows, feature, said = new Map(), frames = PER)`.
pub fn told_rows(rows: &JsVal, feature: &JsVal, said: &mut Vec<(String, f64)>, frames: &JsVal) -> Res<JsVal> {
	let ff = if *frames == JsVal::Undef { PER } else { num(frames) };
	Ok(arr(told_rows_r(&items(rows), feature, said, ff)))
}

/// `streakOf(told, before)`.
pub fn streak_of(told: &JsVal, before: &JsVal) -> Res<JsVal> {
	Ok(streak_of_r(&items(told), before))
}

/// `checkLines(told, prevTold, counts, at = {})`.
pub fn check_lines(told: &JsVal, prev_told: &JsVal, counts: &JsVal, at: &JsVal, memo: &mut Memo) -> Res<JsVal> {
	let look = get(at, "look");
	let hushed_v = get(at, "hushed");
	let hushed_l = items(&hushed_v);
	let a = At {
		diff: if get(at, "diff") == JsVal::Undef { JsVal::Null } else { get(at, "diff") },
		frames: if get(at, "frames") == JsVal::Undef { PER } else { fnum(at, "frames") },
		look: if look.is_nullish() { None } else { Some((at_n(&look, 0), at_n(&look, 1))) },
		against: if get(at, "against") == JsVal::Undef { "the previous compile".into() } else { text(&get(at, "against")) },
		unseen: truthy(&get(at, "unseen")),
		hushed: if hushed_v.is_nullish() { None } else { Some(&hushed_l) },
	};
	let prev = items(prev_told);
	let c = check_lines_r(&items(told), if truthy(prev_told) { Some(&prev) } else { None }, counts, &a, memo)?;
	Ok(obj(vec![("lines", strs(&c.lines)), ("same", b(c.same)), ("hushed", arr(c.hushed)), ("told", arr(c.told))]))
}

/// `rowBound(F = PER)`.
pub fn row_bound(f: &JsVal) -> Res<JsVal> {
	Ok(n(row_bound_n(if *f == JsVal::Undef { PER } else { num(f) })))
}

fn said_of(v: &JsVal) -> Vec<(String, f64)> {
	match v {
		JsVal::Map(m) => m.iter().map(|(k, x)| (text(k), num(x))).collect(),
		_ => vec![],
	}
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("toldRows", |call: &mut Call| {
			let rows: JsVal = call.arg(0);
			let feature: JsVal = call.arg(1);
			let said_v: JsVal = call.arg(2);
			let frames: JsVal = call.arg(3);
			let mut said = said_of(&said_v);
			let result_ = told_rows(&rows, &feature, &mut said, &frames);
			if matches!(said_v, JsVal::Map(_)) {
				call.put(2, &JsVal::map(said.iter().map(|(k, v)| (s(k.clone()), n(*v))).collect()));
			}
			call.done(result_)
		}),
		("streakOf", |call: &mut Call| {
			let told: JsVal = call.arg(0);
			let before: JsVal = call.arg(1);
			let result_ = streak_of(&told, &before);
			call.done(result_)
		}),
		("checkLines", |call: &mut Call| {
			let told: JsVal = call.arg(0);
			let prev_told: JsVal = call.arg(1);
			let counts: JsVal = call.arg(2);
			let at: JsVal = call.arg(3);
			let m = get(&at, "memo");
			let mut memo = Memo { seen: items(&get(&m, "seen")).iter().map(text).collect(), way: truthy(&get(&m, "way")) };
			let result_ = check_lines(&told, &prev_told, &counts, &at, &mut memo);
			if m != JsVal::Undef {
				let mut at2 = at.clone();
				jsv::set(&mut at2, "memo", obj(vec![("seen", JsVal::set(memo.seen.iter().map(|x| s(x.clone())).collect())), ("way", b(memo.way))]));
				call.put(3, &at2);
			}
			call.done(result_)
		}),
		("rowBound", |call: &mut Call| {
			let f: JsVal = call.arg(0);
			let result_ = row_bound(&f);
			call.done(result_)
		}),
	]
}
