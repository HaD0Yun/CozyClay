//! src/lowvis/pi/gaps.mjs (91 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_gaps
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): GAP.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::held_rows::seen_of;
use crate::pi::instances::jsx::*;
use cc_motion::m::parts::{nearest_part, part_boxes_js, top_under};
use cc_motion::m::posture::SEAT_UP;
use cc_motion::m::solve::{SOLE, TOE};
use cc_motion::math::{q_conj, q_rotate, V3};
use cc_motion::rig::j;

/// The gap a contact is told past, metres at body scale 1.
pub const GAP: f64 = 0.03;
const SUNK: f64 = 0.1;
const BODY: [&str; 9] = ["idle", "walk", "run", "push", "turn", "sit", "stand", "kneel", "lie"];
const HAND: [usize; 2] = [j::LEFT_HAND, j::RIGHT_HAND];
const FOOT: [usize; 2] = [j::LEFT_FOOT, j::RIGHT_FOOT];
const LIMB: [&str; 4] = ["L hand", "R hand", "L foot", "R foot"];

/// The spec's body actions of one id: those that are arrays with a whole frame and a body verb, by frame.
pub fn body_acts(acts: &JsVal, verbs: &[&str]) -> Vec<JsVal> {
	let mut body: Vec<JsVal> = items(acts).into_iter().filter(|a| matches!(a, JsVal::Arr(_)) && is_int(&jsv::at(a, 0)) && verbs.iter().any(|v| same(&jsv::at(a, 1), &s(*v)))).collect();
	sort_by(&mut body, |x, y| num(&jsv::at(x, 0)) - num(&jsv::at(y, 0)));
	body
}
/// bodySpans(acts, id, F): (sit, stand) spans.
fn body_spans(acts: &JsVal, id: &JsVal, ff: f64) -> (Vec<(f64, f64)>, Vec<(f64, f64)>) {
	let body = body_acts(acts, &BODY);
	let (mut sit, mut stand) = (Vec::new(), Vec::new());
	let mut i = 0usize;
	while i < body.len() {
		let a = &body[i];
		let a0 = num(&jsv::at(a, 0));
		let end = body[i + 1..].iter().find(|b| num(&jsv::at(b, 0)) > a0).map(|b| num(&jsv::at(b, 0))).unwrap_or(ff);
		let o = jsv::at(a, 2);
		let verb = jsv::at(a, 1);
		if same(&verb, &s("sit")) && same(&get(&o, "on"), id) {
			let mut k = i + 1;
			while k < body.len() && same(&jsv::at(&body[k], 1), &s("idle")) {
				k += 1;
			}
			let over = get(&o, "over");
			let from = if is_finite(&over) { min_of(&[end, a0 + round(num(&over))]) } else { end - 1.0 };
			sit.push((from, body.get(k).map(|b| num(&jsv::at(b, 0))).unwrap_or(ff)));
			i = k;
			continue;
		} else if same(&get(&o, "on"), id) && !same(&verb, &s("lie")) && !same(&verb, &s("sit")) {
			stand.push((a0, end));
		}
		i += 1;
	}
	(sit, stand)
}
fn off(c: &JsVal, f: usize, jn: usize, v: V3) -> V3 {
	let a = joint_at(c, f, jn);
	let d = q_rotate(joint_rot(c, f, jn), v);
	let sc = num_or(&get(c, "scale"), 1.0);
	[a[0] + d[0] * sc, a[1] + d[1] * sc, a[2] + d[2] * sc]
}
fn hand_pts(c: &JsVal, f: usize, i: usize) -> Vec<V3> {
	let w = joint_at(c, f, HAND[i]);
	let t = off(c, f, HAND[i], tip_of(if i == 1 { "RightHand" } else { "LeftHand" }));
	(0..5).map(|nn| [0, 1, 2].map(|k| w[k] + (t[k] - w[k]) * nn as f64 / 4.0)).collect()
}
fn foot_pts(c: &JsVal, f: usize, i: usize) -> Vec<V3> {
	vec![off(c, f, FOOT[i], SOLE), off(c, f, FOOT[i], TOE)]
}
struct Gap {
	key: String,
	who: JsVal,
	prop: JsVal,
	limb: String,
	value: f64,
	frame: f64,
	part: JsVal,
	frames: f64,
	first: f64,
	last: f64,
	limit: f64,
}
/// gapRows(clip, aux, { def, spec }).
pub fn gap_rows_r(clip: &JsVal, aux: &JsVal, def: &JsVal, spec: &JsVal) -> Res<Vec<JsVal>> {
	let (ff, fu) = frames_of(clip);
	let seen = seen_of(clip);
	let mut shapes: Vec<(JsVal, JsVal)> = Vec::new();
	for p in items(&get(def, "props")) {
		let b = part_boxes_js(&get(&p, "parts"))?;
		if truthy(&b) {
			shapes.push((get(&p, "id"), b));
		}
	}
	if shapes.is_empty() {
		return Ok(vec![]);
	}
	let mut rows: Vec<Gap> = Vec::new();
	let mut note = |rows: &mut Vec<Gap>, key: String, who: &JsVal, prop: &JsVal, limb: &str, d: f64, f: usize, part: JsVal, limit: f64| {
		let i = match rows.iter().position(|r| r.key == key) {
			Some(i) => i,
			None => {
				rows.push(Gap { key: key.clone(), who: who.clone(), prop: prop.clone(), limb: limb.to_string(), value: 0.0, frame: f as f64, part: part.clone(), frames: 0.0, first: f as f64, last: f as f64, limit });
				rows.len() - 1
			}
		};
		if d.abs() <= limit {
			return;
		}
		let r = &mut rows[i];
		if r.frames == 0.0 {
			r.first = f as f64;
		}
		r.frames += 1.0;
		r.last = f as f64;
		if d.abs() > r.value.abs() {
			r.value = d;
			r.frame = f as f64;
			r.part = part;
		}
	};
	let props = items(&get(clip, "props"));
	let chars = items(&get(clip, "characters"));
	for (id, boxes) in &shapes {
		let Some(p) = props.iter().find(|x| same(&get(x, "id"), id)) else { continue };
		let (pp, pq) = (get(p, "pos"), get(p, "quat"));
		let still = alen(&pp) == 3;
		let local = |f: usize, v: V3| -> V3 {
			let i = if still { 0 } else { f };
			let c = [at_n(&pp, i * 3), at_n(&pp, i * 3 + 1), at_n(&pp, i * 3 + 2)];
			let q = [at_n(&pq, i * 4), at_n(&pq, i * 4 + 1), at_n(&pq, i * 4 + 2), at_n(&pq, i * 4 + 3)];
			q_rotate(q_conj(q), [v[0] - c[0], v[1] - c[1], v[2] - c[2]])
		};
		let nearest = |f: usize, pts: &[V3]| -> (f64, JsVal) {
			let mut best: Option<(f64, JsVal)> = None;
			for v in pts {
				let nr = nearest_part(boxes, local(f, *v));
				let d = fnum(&nr, "d");
				if best.as_ref().is_none_or(|b| d < b.0) {
					best = Some((d, get(&nr, "part")));
				}
			}
			best.unwrap()
		};
		let ids = text(id);
		for c in &chars {
			let cid = get(c, "id");
			let cids = text(&cid);
			let sc = num_or(&get(c, "scale"), 1.0);
			let limit = GAP * sc;
			let acts = get(spec, &cids);
			let (sit, stand) = body_spans(if matches!(acts, JsVal::Arr(_)) { &acts } else { &JsVal::Undef }, id, ff);
			let reach_c = get(&get(aux, "reach"), &cids);
			for f in 0..fu {
				let reach = jsv::at(&reach_c, f);
				let hv = jsv::at(&get(&get(aux, "holders"), &ids), f);
				let hs = if hv.is_nullish() { String::new() } else { text(&hv) };
				let held: Vec<&str> = hs.split('+').filter(|x| !x.is_empty()).collect();
				let grip = jsv::at(&get(&get(aux, "grips"), &ids), f);
				for i in 0..2 {
					let side = format!("{cids}:{}", if i == 0 { "L" } else { "R" });
					let mine = held.contains(&side.as_str()) || (held.contains(&cids.as_str()) && (!same(&get(&grip, "c"), &cid) || same(&get(&grip, "hand"), &n(i as f64))));
					if !mine && !same(&get(&jsv::at(&reach, i), "on"), id) {
						continue;
					}
					let (d, part) = nearest(f, &hand_pts(c, f, i));
					note(&mut rows, format!("gap:{cids}.{}>{ids}", LIMB[i]), &cid, id, LIMB[i], d, f, part, limit);
				}
				for i in 0..2 {
					if same(&get(&jsv::at(&reach, 2 + i), "on"), id) {
						let (d, part) = nearest(f, &foot_pts(c, f, i));
						note(&mut rows, format!("gap:{cids}.{}>{ids}", LIMB[2 + i]), &cid, id, LIMB[2 + i], d, f, part, limit);
					}
				}
				let ff_ = f as f64;
				if stand.iter().any(|&(a, b)| ff_ >= a && ff_ < b) {
					let x = nearest(f, &foot_pts(c, f, 0));
					let y = nearest(f, &foot_pts(c, f, 1));
					let (d, part) = if y.0 < x.0 { y } else { x };
					note(&mut rows, format!("gap:{cids}.feet>{ids}"), &cid, id, "feet", d, f, part, limit);
				}
				if sit.iter().any(|&(a, b)| ff_ >= a && ff_ < b) {
					let h = local(f, joint_at(c, f, j::HIPS));
					let top = top_under(boxes, h[0], h[2], &n(h[1] + SUNK * sc))?;
					match top {
						None => {
							let nr = nearest_part(boxes, h);
							note(&mut rows, format!("gap:{cids}.seat>{ids}"), &cid, id, "seat", fnum(&nr, "d"), f, get(&nr, "part"), limit);
						}
						Some(t) => note(&mut rows, format!("gap:{cids}.seat>{ids}"), &cid, id, "seat", h[1] - t - SEAT_UP * sc, f, JsVal::Null, limit),
					}
				}
			}
		}
	}
	Ok(rows.into_iter().filter(|r| r.frames >= seen).map(|r| obj(vec![("who", r.who.clone()), ("prop", r.prop.clone()), ("limb", s(r.limb.clone())), ("value", n(r.value * 1000.0)), ("frame", n(r.frame)), ("part", r.part.clone()), ("frames", n(r.frames)), ("first", n(r.first)), ("last", n(r.last)), ("limit", n(r.limit * 1000.0)), ("key", s(format!("gap:{}.{}>{}", text(&r.who), r.limb, text(&r.prop))))])).collect())
}

/// `gapRows(clip, aux, { def, spec })`.
pub fn gap_rows(clip: &JsVal, aux: &JsVal, arg2: &JsVal) -> Res<JsVal> {
	Ok(arr(gap_rows_r(clip, aux, &get(arg2, "def"), &get(arg2, "spec"))?))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("gapRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let arg2: JsVal = call.arg(2);
			let result_ = gap_rows(&clip, &aux, &arg2);
			call.done(result_)
		}),
	]
}
