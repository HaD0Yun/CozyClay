//! src/lowvis/pi/walk-told.mjs (69 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_walk_told
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use cc_motion::m::solve::LEG_LEN;
use cc_motion::m::step_up::STEP_MOST;
use cc_motion::m::walk_top::{walk_frames, WALK_TOP};

const JC: usize = 17;
fn m2(v: f64) -> String {
	to_fixed(v, 2)
}
const FAST_WALKS: f64 = 6.0;
struct Past {
	a: f64,
	most: f64,
	span: f64,
	top: f64,
	d: f64,
	has: f64,
	need: f64,
}
fn past_walk(c: &JsVal, a: f64, b: f64, fps: f64) -> Option<Past> {
	let s = num_or(&get(c, "scale"), 1.0);
	let top = WALK_TOP * s;
	let pos = get(c, "pos");
	let mut step: Vec<f64> = Vec::new();
	let mut f = a + 1.0;
	while f <= b {
		let p = f as usize * JC * 3;
		let q = p - JC * 3;
		step.push(hypot(&[at_n(&pos, p) - at_n(&pos, q), at_n(&pos, p + 2) - at_n(&pos, q + 2)]));
		f += 1.0;
	}
	let w = min_of(&[fps, step.len() as f64]);
	let mut most = 0.0;
	let wu = if w > 0.0 { w as usize } else { 0 };
	let mut k = 0usize;
	while (k as f64) + w <= step.len() as f64 {
		let sum = step[k..k + wu].iter().fold(0.0, |x, y| x + y);
		most = max_of(&[most, sum / w * fps]);
		k += 1;
	}
	if w == 0.0 || w.is_nan() || most <= top * 1.05 {
		return None;
	}
	let d = step.iter().fold(0.0, |x, y| x + y);
	Some(Past { a, most, span: w, top, d, has: b - a, need: walk_frames(d / s) })
}
/// fastWalks(c, body, a, b, F, fps, seen, moving) on Rust values; seen: the walks told so far.
pub fn fast_walks_r(c: &JsVal, body: &[JsVal], a: f64, b: f64, ff: f64, fps: f64, seen: &mut f64, moving: &[JsVal]) -> Vec<String> {
	let mut out = Vec::new();
	for (k, x) in body.iter().enumerate() {
		let o2 = jsv::at(x, 2);
		let x0 = num(&jsv::at(x, 0));
		if !same(&jsv::at(x, 1), &s("walk")) || x0 < a || x0 >= b || includes(moving, &get(&o2, "on")) || num(&get(&o2, "steps")) < 2.0 {
			continue;
		}
		let next = body.get(k + 1).map(|y| jsv::at(y, 0)).unwrap_or(JsVal::Undef);
		let end = min_of(&[ff - 1.0, num_or(&next, ff - 1.0)]);
		let Some(w) = past_walk(c, x0, end, fps) else { continue };
		let o = if o2.is_nullish() { obj(vec![]) } else { o2.clone() };
		let short = w.has < w.need && get(&o, "steps").is_nullish() && get(&o, "stepFrames").is_nullish() && get(&o, "ease").is_nullish() && !truthy(&get(&o, "burst")) && get(&o, "facing").is_nullish();
		let over = if w.span < fps { format!("its {} frames", ns(w.span)) } else { "its fastest second".to_string() };
		let n_ = *seen;
		*seen += 1.0;
		if n_ == 0.0 {
			out.push(format!("the walk at f{} goes faster than a walk: {} m/s over {over}, a walk's top {} m/s{}", ns(w.a), m2(w.most), m2(w.top), if short { format!("; its {} m need {} frames at a walk from a stand to a stand (it has {}), or run", m2(w.d), ns(w.need), ns(w.has)) } else { String::new() }));
		} else if n_ < FAST_WALKS {
			out.push(format!("also the walk at f{}: {} m/s over {over}{}", ns(w.a), m2(w.most), if short { format!(", its {} m need {} frames (it has {})", m2(w.d), ns(w.need), ns(w.has)) } else { String::new() }));
		} else {
			out.push(format!("also the walk at f{}{}", ns(w.a), if n_ == FAST_WALKS { format!(" (numbers: for a character's first {})", ns(FAST_WALKS)) } else { String::new() }));
		}
	}
	out
}
const RAISED: usize = 3;
/// raisedTold(c, raised, a, b).
pub fn raised_told_r(c: &JsVal, raised: &JsVal, a: f64, b: f64) -> Res<Vec<String>> {
	let most = STEP_MOST * LEG_LEN * num_or(&get(c, "scale"), 1.0);
	let id = get(c, "id");
	let list: Vec<JsVal> = items(raised).into_iter().filter(|e| same(&get(e, "who"), &id) && !truthy(&get(e, "on")) && fnum(e, "f") >= a && fnum(e, "f") <= b).collect();
	let mut groups: Vec<(String, Vec<JsVal>)> = Vec::new();
	for e in list {
		let key = [text_or_empty(&get(&e, "prop")), text_or_empty(&get(&e, "why")), tf(&get(&e, "y"), 2)?, tf(&get(&e, "high"), 2)?, m2(fnum(&e, "high") - fnum(&e, "from"))].join(",");
		match groups.last_mut() {
			Some(g) if g.0 == key => g.1.push(e),
			_ => groups.push((key, vec![e])),
		}
	}
	let one = |list: &[JsVal]| -> Res<String> {
		let e = &list[0];
		let more = list.len() > 1;
		let fs: Vec<String> = list.iter().map(|x| format!("f{}", text(&get(x, "f")))).collect();
		let plants = if more { format!("the plants at {}", fs.join(", ")) } else { format!("the {} foot planted at {}", if same(&get(e, "foot"), &s("L")) { "left" } else { "right" }, fs[0]) };
		let verb = if more { "stand" } else { "stands" };
		let top = format!("{}'s top {} m up", text(&get(e, "prop")), tf(&get(e, "high"), 2)?);
		let on = if fnum(e, "y") > 0.005 { format!("{} m up", tf(&get(e, "y"), 2)?) } else { "on the floor".to_string() };
		let why = get(e, "why");
		if same(&why, &s("run")) {
			return Ok(format!("{plants} {verb} {on}, under {top}: a run's plants do not step up"));
		}
		if same(&why, &s("high")) {
			return Ok(format!("{plants} {verb} {on}, under {top}: {} m over the plant before, a step goes up {} m at most", m2(fnum(e, "high") - fnum(e, "from")), m2((most * 100.0).floor() / 100.0)));
		}
		Ok(format!("{plants} {verb} {on} across the edge of {top}"))
	};
	let mut out = Vec::new();
	for g in groups.iter().take(RAISED) {
		out.push(one(&g.1)?);
	}
	let rest: Vec<JsVal> = groups.iter().skip(RAISED).flat_map(|g| g.1.clone()).collect();
	if !rest.is_empty() {
		out.push(format!("and {} more plant{} under a top (f{})", rest.len(), if rest.len() == 1 { "" } else { "s" }, rest.iter().map(|e| text(&get(e, "f"))).collect::<Vec<_>>().join(", f")));
	}
	Ok(out)
}
fn text_or_empty(v: &JsVal) -> String {
	if v.is_nullish() {
		String::new()
	} else {
		text(v)
	}
}
/// topsOf(c, raised, a, b) -> the fields { tops: { n, most } } or none.
pub fn tops_of_r(c: &JsVal, raised: &JsVal, a: f64, b: f64) -> Vec<(&'static str, JsVal)> {
	let id = get(c, "id");
	let on: Vec<f64> = items(raised).iter().filter(|e| same(&get(e, "who"), &id) && truthy(&get(e, "on")) && fnum(e, "y") > 0.005 && fnum(e, "f") >= a && fnum(e, "f") <= b).map(|e| fnum(e, "y")).collect();
	if on.is_empty() {
		vec![]
	} else {
		vec![("tops", obj(vec![("n", n(on.len() as f64)), ("most", n(max_of(&on)))]))]
	}
}

/// `fastWalks(c, body, a, b, F, fps, seen, moving)`.
pub fn fast_walks(c: &JsVal, body: &JsVal, a: &JsVal, b: &JsVal, f: &JsVal, fps: &JsVal, seen: &mut f64, moving: &JsVal) -> Res<JsVal> {
	Ok(strs(&fast_walks_r(c, &items(body), num(a), num(b), num(f), num(fps), seen, &items(moving))))
}

/// `raisedTold(c, raised, a, b)`.
pub fn raised_told(c: &JsVal, raised: &JsVal, a: &JsVal, b: &JsVal) -> Res<JsVal> {
	Ok(strs(&raised_told_r(c, raised, num(a), num(b))?))
}

/// `topsOf(c, raised, a, b)`.
pub fn tops_of(c: &JsVal, raised: &JsVal, a: &JsVal, b: &JsVal) -> Res<JsVal> {
	Ok(obj(tops_of_r(c, raised, num(a), num(b))))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("fastWalks", |call: &mut Call| {
			let c: JsVal = call.arg(0);
			let body: JsVal = call.arg(1);
			let a: JsVal = call.arg(2);
			let b: JsVal = call.arg(3);
			let f: JsVal = call.arg(4);
			let fps: JsVal = call.arg(5);
			let seen: JsVal = call.arg(6);
			let moving: JsVal = call.arg(7);
			let mut sn = num(&get(&seen, "n"));
			let result_ = fast_walks(&c, &body, &a, &b, &f, &fps, &mut sn, &moving);
			call.put(6, &obj(vec![("n", n(sn))]));
			call.done(result_)
		}),
		("raisedTold", |call: &mut Call| {
			let c: JsVal = call.arg(0);
			let raised: JsVal = call.arg(1);
			let a: JsVal = call.arg(2);
			let b: JsVal = call.arg(3);
			let result_ = raised_told(&c, &raised, &a, &b);
			call.done(result_)
		}),
		("topsOf", |call: &mut Call| {
			let c: JsVal = call.arg(0);
			let raised: JsVal = call.arg(1);
			let a: JsVal = call.arg(2);
			let b: JsVal = call.arg(3);
			let result_ = tops_of(&c, &raised, &a, &b);
			call.done(result_)
		}),
	]
}
