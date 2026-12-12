//! src/lowvis/pi/span.mjs (85 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_span
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;

/// Runs of consecutive frames of a sorted list: [[a, b], ...].
fn runs_of(frames: &[f64]) -> Vec<(f64, f64)> {
	let mut out: Vec<(f64, f64)> = Vec::new();
	for &f in frames {
		match out.last_mut() {
			Some(r) if f == r.1 + 1.0 => r.1 = f,
			_ => out.push((f, f)),
		}
	}
	out
}
fn tag(r: (f64, f64)) -> String {
	crate::pi::instances::tag(&n(r.0), &n(r.1))
}
fn runs_js(r: &[(f64, f64)]) -> JsVal {
	arr(r.iter().map(|(a, b)| nums(&[*a, *b])).collect())
}
fn runs_read(v: &JsVal) -> Vec<(f64, f64)> {
	items(v).iter().map(|x| (num(&jsv::at(x, 0)), num(&jsv::at(x, 1)))).collect()
}
fn nullish_or_null(v: &JsVal) -> JsVal {
	if v.is_nullish() {
		JsVal::Null
	} else {
		v.clone()
	}
}
/// The frames on which one list of an entry differs, added to out.
fn list_frames(x: &JsVal, y: &JsVal, ff: usize, width: usize, out: &mut std::collections::BTreeSet<usize>) {
	let framed = |l: &JsVal| !l.is_nullish() && (match l {
		JsVal::Arr(a) => a.len(),
		JsVal::Typed(_, a) => a.len(),
		JsVal::Str(t) => len16(t),
		_ => usize::MAX,
	}) == ff * width;
	if !framed(x) || !framed(y) {
		if json(&nullish_or_null(x)) != json(&nullish_or_null(y)) {
			for f in 0..ff {
				out.insert(f);
			}
		}
		return;
	}
	let (xs, ys) = (items(x), items(y));
	let same_at = |i: usize| {
		let (a, b) = (&xs[i], &ys[i]);
		same(a, b) || (matches!(a, JsVal::Null | JsVal::Obj(_) | JsVal::Arr(_)) && json(a) == json(b))
	};
	for f in 0..ff {
		for i in f * width..(f + 1) * width {
			if !same_at(i) {
				out.insert(f);
				break;
			}
		}
	}
}
fn fixed_of(e: &JsVal) -> String {
	let g = |k: &str, d: JsVal| or(&get(e, k), d);
	json(&arr(vec![get(e, "id"), g("scale", n(1.0)), g("tint", JsVal::Null), g("size", JsVal::Null), g("shape", JsVal::Null), g("length", JsVal::Null), g("thick", JsVal::Null), g("segments", JsVal::Null)]))
}
fn entries_of(c: &JsVal) -> Vec<JsVal> {
	let mut v = items(&get(c, "characters"));
	v.extend(items(&get(c, "props")));
	v.extend(items(&get(c, "lines")));
	v
}
/// The frames of a diff that are byte-equal, as runs.
fn same_runs(frames: f64, changed: &[(f64, f64)]) -> Vec<(f64, f64)> {
	let mut out = Vec::new();
	let mut f = 0.0;
	for &(a, b) in changed {
		if a > f {
			out.push((f, a - 1.0));
		}
		f = b + 1.0;
	}
	if f < frames {
		out.push((f, frames - 1.0));
	}
	out
}
const RUNS: usize = 8;
const PER_ID: usize = 4;
const IDS: usize = 6;

/// `clipDiff(before, after)`.
pub fn clip_diff(before: &JsVal, after: &JsVal) -> Res<JsVal> {
	if !truthy(before) || !truthy(after) || !same(&get(before, "frameCount"), &get(after, "frameCount")) {
		return Ok(JsVal::Null);
	}
	let fv = get(after, "frameCount");
	let ff = num(&fv).max(0.0) as usize;
	let jn = match get(after, "joints") {
		JsVal::Arr(a) => a.len(),
		_ => 17,
	};
	let (ea, eb) = (entries_of(before), entries_of(after));
	let fa: Vec<String> = ea.iter().map(fixed_of).collect();
	let fb: Vec<String> = eb.iter().map(fixed_of).collect();
	if fa.join("\u{0}") != fb.join("\u{0}") || items(&get(before, "characters")).len() != items(&get(after, "characters")).len() || items(&get(before, "props")).len() != items(&get(after, "props")).len() {
		return Ok(JsVal::Null);
	}
	let mut all = std::collections::BTreeSet::new();
	let mut by = obj(vec![]);
	let mut track = |e: &JsVal, o: &JsVal, lists: &[(&str, usize)], all: &mut std::collections::BTreeSet<usize>, by: &mut JsVal| {
		let mut set = std::collections::BTreeSet::new();
		for (key, width) in lists {
			list_frames(&get(o, key), &get(e, key), ff, *width, &mut set);
		}
		if !set.is_empty() {
			let frames: Vec<f64> = set.iter().map(|x| *x as f64).collect();
			set_key(by, &text(&get(e, "id")), runs_js(&runs_of(&frames)));
			all.extend(set);
		}
	};
	let held = |c: &JsVal| if truthy(&get(c, "holds")) { c.clone() } else { spread(c, vec![("holds", arr(vec![n(0.0); ff]))]) };
	let (ca, cb) = (items(&get(before, "characters")), items(&get(after, "characters")));
	for (k, c) in cb.iter().enumerate() {
		track(&held(c), &held(&ca[k]), &[("pos", jn * 3), ("quat", jn * 4), ("holds", 1)], &mut all, &mut by);
	}
	let (pa, pb) = (items(&get(before, "props")), items(&get(after, "props")));
	for (k, p) in pb.iter().enumerate() {
		track(p, &pa[k], &[("pos", 3), ("quat", 4), ("by", 1), ("shown", 1)], &mut all, &mut by);
	}
	let (la, lb) = (items(&get(before, "lines")), items(&get(after, "lines")));
	for (k, l) in lb.iter().enumerate() {
		let segs = num(&get(l, "segments"));
		let w = ((segs + 1.0) * 3.0) as usize;
		let o = la.get(k).cloned().unwrap_or(JsVal::Undef);
		track(l, &o, &[("points", w), ("by", 1), ("shown", 1)], &mut all, &mut by);
	}
	let frames: Vec<f64> = all.iter().map(|x| *x as f64).collect();
	Ok(obj(vec![("frames", fv.clone()), ("changed", runs_js(&runs_of(&frames))), ("by", by), ("same", n(num(&fv) - all.len() as f64)), ("ids", arr(eb.iter().map(|e| get(e, "id")).collect()))]))
}

/// `allSame(diff, a, b, named = [])`.
pub fn all_same(diff: &JsVal, a: &JsVal, b: &JsVal, named: &JsVal) -> Res<JsVal> {
	if !truthy(diff) || a.is_nullish() || b.is_nullish() {
		return Ok(b_(false));
	}
	let (a, b) = (num(a), num(b));
	let ids = items(&get(diff, "ids"));
	let by = get(diff, "by");
	let mine: Vec<JsVal> = items(named).into_iter().filter(|id| includes(&ids, id)).collect();
	let runs: Vec<(f64, f64)> = if !mine.is_empty() { mine.iter().flat_map(|id| runs_read(&get(&by, &text(id)))).collect() } else { runs_read(&get(diff, "changed")) };
	Ok(b_(!runs.iter().any(|&(x, y)| x <= b && a <= y)))
}

/// `spanText(diff, against = "the previous compile")`.
pub fn span_text(diff: &JsVal, against: &JsVal) -> Res<JsVal> {
	let against = if *against == JsVal::Undef { "the previous compile".to_string() } else { text(against) };
	Ok(s(span_line(diff, &against)))
}

/// `specDiff(before, after)`.
pub fn spec_diff(before: &JsVal, after: &JsVal) -> Res<JsVal> {
	Ok(spec_diff_js(before, after))
}

/// `resentLines(held, sent)`.
pub fn resent_lines(held: &JsVal, sent: &JsVal) -> Res<JsVal> {
	let is = |v: &JsVal| matches!(v, JsVal::Obj(_));
	let (hs, ss) = (get(held, "scene"), get(sent, "scene"));
	let (hp, sp) = (get(held, "spec"), get(sent, "spec"));
	let mut out = Vec::new();
	if is(&ss) && is(&hs) && json(&ss) == json(&hs) {
		out.push(s("scene: the same as the one the tool held"));
	}
	if is(&sp) && is(&hp) {
		let d = spec_diff_js(&hp, &sp);
		let g = |k: &str| num(&get(&d, k));
		let by = entries(&get(&d, "by"));
		out.push(s(if json(&sp) == json(&hp) {
			"spec: the same as the one the tool held".to_string()
		} else {
			format!("spec: as sent, {} of its actions differ from the spec the tool held ({} replaced, {} added, {} removed{}); {} the same", ns(g("replaced") + g("added") + g("removed")), ns(g("replaced")), ns(g("added")), ns(g("removed")), if by.is_empty() { String::new() } else { format!(": {}", by.iter().map(|(id, k)| format!("{id} {}", text(k))).collect::<Vec<_>>().join(", ")) }, ns(g("same")))
		}));
	}
	Ok(arr(out))
}

fn b_(x: bool) -> JsVal {
	JsVal::Bool(x)
}
fn set_key(o: &mut JsVal, k: &str, v: JsVal) {
	jsv::set(o, k, v)
}
/// spanText(diff, against): the one line an answer gives, "" when every frame changed.
pub fn span_line(diff: &JsVal, against: &str) -> String {
	if !truthy(diff) || !truthy(&get(diff, "same")) {
		return String::new();
	}
	let changed = runs_read(&get(diff, "changed"));
	if changed.is_empty() {
		return format!("unchanged: every frame, byte-equal to {against}");
	}
	let same = same_runs(num(&get(diff, "frames")), &changed);
	let shown = if same.len() > RUNS {
		let mut v = same.clone();
		sort_by(&mut v, |x, y| (y.1 - y.0) - (x.1 - x.0));
		v.truncate(RUNS);
		sort_by(&mut v, |x, y| x.0 - y.0);
		v
	} else {
		same.clone()
	};
	let ids = entries(&get(diff, "by"));
	let who = ids.iter().take(IDS).map(|(id, runs)| {
		let r = runs_read(runs);
		format!("{id} {}", if r.len() > PER_ID { format!("f{}-{} in {} stretches", ns(r[0].0), ns(r[r.len() - 1].1), r.len()) } else { r.iter().map(|x| tag(*x)).collect::<Vec<_>>().join(" ") })
	}).collect::<Vec<_>>().join("; ");
	format!(
		"unchanged: {}{}, byte-equal to {against}; changed: {who}{}",
		shown.iter().map(|x| tag(*x)).collect::<Vec<_>>().join(", "),
		if same.len() > RUNS { format!(" (the {RUNS} longest of {} stretches, {} frames in all)", same.len(), text(&get(diff, "same"))) } else { String::new() },
		if ids.len() > IDS { format!("; and {} more", ids.len() - IDS) } else { String::new() }
	)
}
/// specDiff(before, after).
pub fn spec_diff_js(before: &JsVal, after: &JsVal) -> JsVal {
	let (mut replaced, mut added, mut removed, mut same_n) = (0.0, 0.0, 0.0, 0.0);
	let mut by = obj(vec![]);
	let mut ids: Vec<String> = Vec::new();
	for k in keys(&or(before, obj(vec![]))).into_iter().chain(keys(&or(after, obj(vec![])))) {
		if !ids.contains(&k) {
			ids.push(k);
		}
	}
	let name = |list: &JsVal| -> Vec<(String, Option<String>)> {
		let mut seen: Vec<(String, usize)> = Vec::new();
		match list {
			JsVal::Arr(a) => a.iter().map(|x| {
				let k = if let JsVal::Arr(_) = x { format!("{}\u{0}{}", text(&jsv::at(x, 0)), text(&jsv::at(x, 1))) } else { json(x) };
				let i = seen.iter().find(|(s, _)| *s == k).map(|(_, i)| *i).unwrap_or(0);
				match seen.iter_mut().find(|(s, _)| *s == k) {
					Some(e) => e.1 = i + 1,
					None => seen.push((k.clone(), i + 1)),
				}
				let j = if matches!(x, JsVal::Undef) { None } else { Some(json(x)) };
				(format!("{k}\u{0}{i}"), j)
			}).collect(),
			_ => Vec::new(),
		}
	};
	for id in &ids {
		let dedup = |v: Vec<(String, Option<String>)>| {
			let mut m: Vec<(String, Option<String>)> = Vec::new();
			for (k, x) in v {
				match m.iter_mut().find(|(s, _)| *s == k) {
					Some(e) => e.1 = x,
					None => m.push((k, x)),
				}
			}
			m
		};
		let was = dedup(name(&get(before, id)));
		let now = dedup(name(&get(after, id)));
		let mut c = 0.0;
		for (k, v) in &now {
			match was.iter().find(|(s, _)| s == k) {
				None => {
					added += 1.0;
					c += 1.0;
				}
				Some((_, w)) if w != v => {
					replaced += 1.0;
					c += 1.0;
				}
				_ => same_n += 1.0,
			}
		}
		for (k, _) in &was {
			if !now.iter().any(|(s, _)| s == k) {
				removed += 1.0;
				c += 1.0;
			}
		}
		if c > 0.0 {
			jsv::set(&mut by, id, n(c));
		}
	}
	obj(vec![("replaced", n(replaced)), ("added", n(added)), ("removed", n(removed)), ("same", n(same_n)), ("by", by)])
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("clipDiff", |call: &mut Call| {
			let before: JsVal = call.arg(0);
			let after: JsVal = call.arg(1);
			let result_ = clip_diff(&before, &after);
			call.done(result_)
		}),
		("allSame", |call: &mut Call| {
			let diff: JsVal = call.arg(0);
			let a: JsVal = call.arg(1);
			let b: JsVal = call.arg(2);
			let named: JsVal = call.arg(3);
			let result_ = all_same(&diff, &a, &b, &named);
			call.done(result_)
		}),
		("spanText", |call: &mut Call| {
			let diff: JsVal = call.arg(0);
			let against: JsVal = call.arg(1);
			let result_ = span_text(&diff, &against);
			call.done(result_)
		}),
		("specDiff", |call: &mut Call| {
			let before: JsVal = call.arg(0);
			let after: JsVal = call.arg(1);
			let result_ = spec_diff(&before, &after);
			call.done(result_)
		}),
		("resentLines", |call: &mut Call| {
			let held: JsVal = call.arg(0);
			let sent: JsVal = call.arg(1);
			let result_ = resent_lines(&held, &sent);
			call.done(result_)
		}),
	]
}
