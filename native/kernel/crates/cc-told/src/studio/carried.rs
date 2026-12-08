//! src/lowvis/studio/carried.js (42 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_carried
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(clippy::all)]
use super::scene::jsx::*;
use super::scene_pick::cmp_num;
use cc_motion::math::{acos, q_conj, q_mul, q_rotate};
use cc_motion::rig::{rig, JOINT_COUNT};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use std::sync::OnceLock;

/// src/lowvis/looks/drawn-solids.js (the one source of the looks' solids: corners and triangles per joint).
const DRAWN_JS: &str = include_str!("../../../../../../src/lowvis/looks/drawn-solids.js");

/// One solid: its joint, corners v and triangles t.
#[derive(Clone, Debug)]
pub struct Solid {
	pub joint: usize,
	pub v: Vec<[f64; 3]>,
	pub t: Vec<[usize; 3]>,
	pub v_js: JsVal,
	pub t_js: JsVal,
}
/// DRAWN, read from the JS module's text (an object literal: keys unquoted, trailing commas).
fn drawn() -> &'static Vec<(String, Vec<Solid>)> {
	static D: OnceLock<Vec<(String, Vec<Solid>)>> = OnceLock::new();
	D.get_or_init(|| {
		let body = DRAWN_JS.split_once("export const DRAWN =").expect("drawn-solids.js DRAWN").1.trim().trim_end_matches(';');
		let mut json = String::new();
		let c: Vec<char> = body.chars().collect();
		let mut i = 0;
		while i < c.len() {
			let ch = c[i];
			if ch.is_ascii_alphabetic() || ch == '_' {
				let mut j = i;
				while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '_' || c[j] == '-') {
					j += 1;
				}
				let word: String = c[i..j].iter().collect();
				let mut k = j;
				while k < c.len() && c[k].is_whitespace() {
					k += 1;
				}
				if c.get(k) == Some(&':') {
					json.push('"');
					json.push_str(&word);
					json.push('"');
				} else {
					json.push_str(&word);
				}
				i = j;
				continue;
			}
			if ch == ',' {
				let mut k = i + 1;
				while k < c.len() && c[k].is_whitespace() {
					k += 1;
				}
				if matches!(c.get(k), Some(']') | Some('}')) {
					i += 1;
					continue;
				}
			}
			json.push(ch);
			i += 1;
		}
		let v = cc_motion::js::parse(&json).expect("drawn-solids.js parses as JSON");
		entries(&v)
			.into_iter()
			.map(|(look, rows)| {
				let list = arr(&rows)
					.iter()
					.map(|r| Solid {
						joint: r.get("joint").num().unwrap_or(-1.0) as usize,
						v: arr(r.get("v")).iter().map(|p| { let x = fl(p); [x[0], x[1], x[2]] }).collect(),
						t: arr(r.get("t")).iter().map(|p| { let x = fl(p); [x[0] as usize, x[1] as usize, x[2] as usize] }).collect(),
						v_js: r.get("v").clone(),
						t_js: r.get("t").clone(),
					})
					.collect();
				(look, list)
			})
			.collect()
	})
}

/// partSolids(look, joint): the solids of a joint by its name (none named: the block look); [] for a look with none.
pub fn part_solids_of(look: Option<&str>, joint: &str) -> Vec<Solid> {
	let name = match look { Some(l) if !l.is_empty() => l, _ => "block" };
	let Some(j) = rig().index(joint) else { return Vec::new() };
	drawn().iter().find(|(l, _)| l == name).map(|(_, list)| list.iter().filter(|x| x.joint == j).cloned().collect()).unwrap_or_default()
}
/// `partSolids(look, joint)`.
pub fn part_solids(look: &JsVal, joint: &JsVal) -> Res<JsVal> {
	let l = if truthy(look) { Some(js_string(look)) } else { None };
	let name = l.clone().unwrap_or_else(|| "block".into());
	if !drawn().iter().any(|(x, _)| *x == name) {
		return Ok(a(vec![]));
	}
	let jn = js_string(joint);
	if rig().index(&jn).is_none() {
		return Ok(a(vec![]));
	}
	Ok(a(part_solids_of(l.as_deref(), &jn).iter().map(|x| o(vec![("v", x.v_js.clone()), ("t", x.t_js.clone())])).collect()))
}

/// posed: each solid's corners in the world on frame f, at body c's scale about its joint.
pub fn posed_of(solids: &[Vec<[f64; 3]>], pos: &[f64], quat: &[f64], scale: f64, j: usize, f: usize) -> Vec<Vec<[f64; 3]>> {
	let i = f * JOINT_COUNT + j;
	let at: [f64; 3] = std::array::from_fn(|k| pos.get(i * 3 + k).copied().unwrap_or(f64::NAN));
	let q: [f64; 4] = std::array::from_fn(|k| quat.get(i * 4 + k).copied().unwrap_or(f64::NAN));
	solids.iter().map(|v| v.iter().map(|p| { let w = q_rotate(q, [p[0] * scale, p[1] * scale, p[2] * scale]); [at[0] + w[0], at[1] + w[1], at[2] + w[2]] }).collect()).collect()
}
fn corners_of(solids: &JsVal) -> Vec<Vec<[f64; 3]>> {
	arr(solids).iter().map(|x| arr(x.get("v")).iter().map(|p| { let y = fl(p); [y[0], y[1], y[2]] }).collect()).collect()
}
/// `posed(solids, c, joint, f)`.
pub fn posed(solids: &JsVal, c: &JsVal, joint: &JsVal, f: &JsVal) -> Res<JsVal> {
	let j = rig().index(&js_string(joint)).unwrap_or(usize::MAX);
	let out = posed_of(&corners_of(solids), &fl(c.get("pos")), &fl(c.get("quat")), or_n(c.get("scale"), 1.0), j, f.num().unwrap_or(0.0) as usize);
	Ok(a(out.iter().map(|v| a(v.iter().map(|p| nums(p)).collect())).collect()))
}

fn r2(v: f64) -> f64 {
	round(v * 100.0) / 100.0
}
pub fn median(list: &[f64]) -> f64 {
	let mut x = list.to_vec();
	x.sort_by(|p, q| cmp_num(p - q));
	if x.is_empty() {
		return f64::NAN;
	}
	x[(x.len() - 1) >> 1]
}
/// drawnPart(solids, c, joint, frames, local, turnOf): { size, lo, hi, turn } or None.
pub fn drawn_part_of(solids: &[Vec<[f64; 3]>], pos: &[f64], quat: &[f64], scale: f64, joint: &str, frames: &[usize], local: &mut dyn FnMut(usize, [f64; 3]) -> [f64; 3], turn_of: &mut dyn FnMut(usize) -> [f64; 4]) -> Option<JsVal> {
	if solids.is_empty() || frames.is_empty() {
		return None;
	}
	let j = rig().index(joint).unwrap_or(usize::MAX);
	let all: Vec<[f64; 3]> = solids.iter().flatten().copied().collect();
	let size: Vec<f64> = (0..3).map(|k| { let xs: Vec<f64> = all.iter().map(|p| p[k]).collect(); r2((max_of(&xs) - min_of(&xs)) * scale) }).collect();
	let mut spans: Vec<[[f64; 2]; 3]> = Vec::new();
	for &f in frames {
		let pts: Vec<[f64; 3]> = posed_of(solids, pos, quat, scale, j, f).into_iter().flatten().map(|x| local(f, x)).collect();
		spans.push(std::array::from_fn(|k| { let xs: Vec<f64> = pts.iter().map(|p| p[k]).collect(); [min_of(&xs), max_of(&xs)] }));
	}
	let turns: Vec<f64> = frames
		.iter()
		.map(|&f| {
			let i = (f * JOINT_COUNT + j) * 4;
			let cq: [f64; 4] = std::array::from_fn(|k| quat.get(i + k).copied().unwrap_or(f64::NAN));
			let q = q_mul(q_conj(turn_of(f)), cq);
			(2.0 * acos(min2(1.0, q[3].abs())) * 180.0) / std::f64::consts::PI
		})
		.collect();
	let lo: Vec<f64> = (0..3).map(|k| r2(median(&spans.iter().map(|x| x[k][0]).collect::<Vec<_>>()))).collect();
	let hi: Vec<f64> = (0..3).map(|k| r2(median(&spans.iter().map(|x| x[k][1]).collect::<Vec<_>>()))).collect();
	Some(o(vec![("size", nums(&size)), ("lo", nums(&lo)), ("hi", nums(&hi)), ("turn", n(round(median(&turns))))]))
}
/// `drawnPart(solids, c, joint, frames, local, turnOf)` (local, turnOf: functions; called from Rust through drawn_part_of).
pub fn drawn_part(solids: &JsVal, c: &JsVal, joint: &JsVal, frames: &JsVal, local: &JsVal, turn_of: &JsVal) -> Res<JsVal> {
	Err(thrown("drawnPart takes local and turnOf as Rust functions: call drawn_part_of"))
}
fn v3(v: &JsVal) -> [f64; 3] {
	let x = fl(v);
	std::array::from_fn(|k| x.get(k).copied().unwrap_or(f64::NAN))
}
fn q4(v: &JsVal) -> [f64; 4] {
	let x = fl(v);
	std::array::from_fn(|k| x.get(k).copied().unwrap_or(f64::NAN))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("partSolids", |call: &mut Call| {
			let look: JsVal = call.arg(0);
			let joint: JsVal = call.arg(1);
			let result_ = part_solids(&look, &joint);
			call.done(result_)
		}),
		("posed", |call: &mut Call| {
			let solids: JsVal = call.arg(0);
			let c: JsVal = call.arg(1);
			let joint: JsVal = call.arg(2);
			let f: JsVal = call.arg(3);
			let result_ = posed(&solids, &c, &joint, &f);
			call.done(result_)
		}),
		("drawnPart", |call: &mut Call| {
			let solids: JsVal = call.arg(0);
			let c: JsVal = call.arg(1);
			let joint: JsVal = call.arg(2);
			let frames: JsVal = call.arg(3);
			let mut local = call.callback(4);
			let mut turn_of = call.callback(5);
			let fr: Vec<usize> = fl(&frames).iter().map(|x| *x as usize).collect();
			let r = drawn_part_of(&corners_of(&solids), &fl(c.get("pos")), &fl(c.get("quat")), or_n(c.get("scale"), 1.0), &js_string(&joint), &fr, &mut |f, x| v3(&local(&[n(f as f64), nums(&x)])), &mut |f| q4(&turn_of(&[n(f as f64)])));
			call.done::<JsVal>(Ok(r.unwrap_or(NULL)))
		}),
	]
}
