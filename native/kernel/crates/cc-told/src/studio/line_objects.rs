//! src/lowvis/studio/line-objects.js (53 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_line_objects
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(clippy::all)]
use super::scene::jsx::*;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

fn segment_name(id: &str, k: usize) -> String {
	format!("{id}~{k:02}")
}
/// /^(.+)~(\d{2,})$/: [line id, k] or None.
fn segment_of(name: &str) -> Option<(String, f64)> {
	let (head, tail) = name.rsplit_once('~')?;
	if head.is_empty() || tail.chars().count() < 2 || !tail.chars().all(|c| c.is_ascii_digit()) {
		return None;
	}
	Some((head.to_string(), tail.parse::<f64>().ok()?))
}
fn f32s(v: &[f64]) -> JsVal {
	JsVal::Typed("f32".into(), v.iter().map(|x| *x as f32 as f64).collect())
}

/// One box of a line on a frame: centre, turn, size.
pub struct LineBox {
	pub c: [f64; 3],
	pub q: [f64; 4],
	pub size: [f64; 3],
}
/// lineBoxes over a line's numbers: points (frame-major), segments, thick.
pub fn line_boxes_of(points: &[f64], segments: usize, thick: f64, f: usize, min: f64) -> Vec<LineBox> {
	let t = max2(min, thick);
	let o = f * (segments + 1) * 3;
	let p = |i: usize| -> [f64; 3] { std::array::from_fn(|k| points.get(o + i * 3 + k).copied().unwrap_or(f64::NAN)) };
	let mut out = Vec::new();
	for i in 0..segments {
		let (pa, pb) = (p(i), p(i + 1));
		let d = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
		let nn = { let h = hypot(&d); if h == 0.0 || h.is_nan() { 1.0 } else { h } };
		let x = d.map(|v| v / nn);
		let w = 1.0 + x[0];
		let h = { let h = hypot(&[x[2], x[1], w]); if h == 0.0 || h.is_nan() { 1.0 } else { h } };
		out.push(LineBox { c: std::array::from_fn(|k| (pa[k] + pb[k]) / 2.0), q: if w < 1e-6 { [0.0, 0.0, 1.0, 0.0] } else { [0.0, -x[2] / h, x[1] / h, w / h] }, size: [nn + t, t, t] });
	}
	out
}

/// `lineBoxes(l, f, min = 0)`.
pub fn line_boxes(l: &JsVal, f: &JsVal, min: &JsVal) -> Res<JsVal> {
	let boxes = line_boxes_of(&fl(l.get("points")), or_n(l.get("segments"), 0.0) as usize, or_n(l.get("thick"), f64::NAN), f.num().unwrap_or(0.0) as usize, if min.is_nullish() { 0.0 } else { to_number(min) });
	Ok(a(boxes.iter().map(|x| o(vec![("c", nums(&x.c)), ("q", nums(&x.q)), ("size", nums(&x.size))])).collect()))
}

/// `lineSegments(l, F)`: the segments as clip props { id, size, pos, quat, by?, shown? } (Float32 tracks).
pub fn line_segments(l: &JsVal, f: &JsVal) -> Res<JsVal> {
	let frames = f.num().unwrap_or(0.0) as usize;
	let segs = or_n(l.get("segments"), 0.0) as usize;
	let t = or_n(l.get("thick"), f64::NAN);
	let length = or_n(l.get("length"), f64::NAN);
	let id = js_string(l.get("id"));
	let points = fl(l.get("points"));
	let mut pos = vec![vec![0.0; frames * 3]; segs];
	let mut quat = vec![vec![0.0; frames * 4]; segs];
	for fr in 0..frames {
		for (k, bx) in line_boxes_of(&points, segs, t, fr, 0.0).iter().enumerate() {
			pos[k][fr * 3..fr * 3 + 3].copy_from_slice(&bx.c);
			quat[k][fr * 4..fr * 4 + 4].copy_from_slice(&bx.q);
		}
	}
	Ok(a((0..segs)
		.map(|k| {
			let mut ob = Ob::new().with("id", s(segment_name(&id, k))).with("size", nums(&[length / segs as f64 + t, t, t])).with("pos", f32s(&pos[k])).with("quat", f32s(&quat[k]));
			if truthy(l.get("by")) {
				ob.set("by", l.get("by").clone());
			}
			if truthy(l.get("shown")) {
				ob.set("shown", l.get("shown").clone());
			}
			ob.done()
		})
		.collect()))
}

/// studioLines over rows: (props, ids, the indices of the rows taken).
pub fn studio_lines_of(rows: &[JsVal], lines: &dyn Fn(&str) -> Option<JsVal>) -> (Vec<JsVal>, JsVal, Vec<usize>) {
	let r3 = |v: f64| round(v * 1000.0) / 1000.0;
	let fin1 = |v: &JsVal| fin(v, 1.0);
	let mut sets: Vec<(String, Vec<(f64, usize)>)> = Vec::new();
	for (i, row) in rows.iter().enumerate() {
		if row.is_nullish() || truthy(row.get("hidden")) {
			continue;
		}
		let name = if row.get("name").is_nullish() { String::new() } else { js_string(row.get("name")) };
		if let Some((id, k)) = segment_of(&name) {
			match sets.iter_mut().find(|(x, _)| *x == id) {
				Some((_, list)) => list.push((k, i)),
				None => sets.push((id, vec![(k, i)])),
			}
		}
	}
	let (mut props, mut ids, mut taken) = (Vec::new(), Ob::new(), Vec::new());
	for (id, mut list) in sets {
		list.sort_by(|x, y| super::scene_pick::cmp_num(x.0 - y.0));
		let whole = list.len() >= 4 && list.iter().enumerate().all(|(k, e)| e.0 == k as f64);
		let bx = &rows[list[0].1];
		let thick = fin1(bx.get("height")) * fin1(bx.get("scaleY"));
		let kept = lines(&id).map(|p| p.get("line").clone()).filter(|v| !v.is_nullish());
		let line = match kept {
			Some(v) => Some((v.get("length").clone(), v.get("thick").clone())),
			None => {
				if whole && thick > 0.0 {
					Some((n(r3(list.len() as f64 * (fin1(bx.get("footprint").get("width")) * fin1(bx.get("scaleX")) - thick))), n(r3(thick))))
				} else {
					None
				}
			}
		};
		let Some((length, lthick)) = line else { continue };
		if !(to_number(&length) > 0.0) {
			continue;
		}
		let mean = |k: &str| r3(list.iter().fold(0.0, |sum, e| { let v = to_number(rows[e.1].get(k)); sum + if v == 0.0 || v.is_nan() { 0.0 } else { v } }) / list.len() as f64);
		props.push(o(vec![("id", s(id.clone())), ("line", o(vec![("length", length.clone()), ("thick", lthick.clone())])), ("at", nums(&[mean("x"), r3(mean("y") + to_number(&lthick) / 2.0), mean("z")]))]));
		ids.set(&id, o(vec![("ids", a(list.iter().map(|e| rows[e.1].get("id").clone()).collect())), ("length", length), ("thick", lthick)]));
		for e in &list {
			taken.push(e.1);
		}
	}
	(props, ids.done(), taken)
}

/// `studioLines(rows, lines)`: lines a Map(id -> a kept scene's line prop).
pub fn studio_lines(rows: &JsVal, lines: &JsVal) -> Res<JsVal> {
	let list = arr(rows).to_vec();
	let find = |id: &str| -> Option<JsVal> {
		match lines {
			JsVal::Map(m) => m.iter().find(|(k, _)| k.str() == Some(id)).map(|(_, v)| v.clone()),
			_ => None,
		}
	};
	let (props, ids, taken) = studio_lines_of(&list, &find);
	Ok(o(vec![("props", a(props)), ("ids", ids), ("rows", JsVal::set(taken.iter().map(|&i| list[i].clone()).collect()))]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("lineSegments", |call: &mut Call| {
			let l: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let result_ = line_segments(&l, &f);
			call.done(result_)
		}),
		("lineBoxes", |call: &mut Call| {
			let l: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let min: JsVal = call.arg(2);
			let result_ = line_boxes(&l, &f, &min);
			call.done(result_)
		}),
		("studioLines", |call: &mut Call| {
			let rows: JsVal = call.arg(0);
			let lines: JsVal = call.arg(1);
			let result_ = studio_lines(&rows, &lines);
			call.done(result_)
		}),
	]
}
