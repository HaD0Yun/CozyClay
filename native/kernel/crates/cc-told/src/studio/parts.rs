//! src/lowvis/studio/parts.js (77 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_parts
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): MAX_PARTS.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use cc_motion::math::{q_axis_angle, q_mul, q_rotate, Q, V3};

/// The most parts one object is told with.
pub const MAX_PARTS: usize = 16;
const NAMES: usize = 6;
const SEEDS: usize = 64;
const RAD: f64 = std::f64::consts::PI / 180.0;
fn r3(v: f64) -> f64 {
	round(v * 1000.0) / 1000.0
}
fn r1(v: f64) -> f64 {
	round(v * 10.0) / 10.0
}
fn quat_of(t: &Option<Vec<f64>>) -> Q {
	match t {
		Some(t) => {
			let g = |i: usize| t.get(i).copied().unwrap_or(f64::NAN);
			q_mul(q_mul(q_axis_angle([1.0, 0.0, 0.0], g(0) * RAD), q_axis_angle([0.0, 1.0, 0.0], g(1) * RAD)), q_axis_angle([0.0, 0.0, 1.0], g(2) * RAD))
		}
		None => [0.0, 0.0, 0.0, 1.0],
	}
}
fn axes(t: &Option<Vec<f64>>) -> [V3; 3] {
	let q = quat_of(t);
	[q_rotate(q, [1.0, 0.0, 0.0]), q_rotate(q, [0.0, 1.0, 0.0]), q_rotate(q, [0.0, 0.0, 1.0])]
}
/// A part as mergeParts works on it.
#[derive(Clone, Debug)]
struct P {
	name: JsVal,
	names: Vec<JsVal>,
	at: V3,
	size: V3,
	turn: Option<Vec<f64>>,
	bx: (V3, V3),
}
fn v3n(v: &JsVal) -> V3 {
	[num(&jsv::at(v, 0)), num(&jsv::at(v, 1)), num(&jsv::at(v, 2))]
}
fn read(b: &JsVal) -> P {
	let turn = match get(b, "turn") {
		JsVal::Arr(t) => Some(t.iter().map(num).collect()),
		JsVal::Undef | JsVal::Null => None,
		other => if truthy(&other) { Some(vec![f64::NAN; 3]) } else { None },
	};
	P { name: get(b, "name"), names: vec![], at: v3n(&get(b, "at")), size: v3n(&get(b, "size")), turn, bx: ([0.0; 3], [0.0; 3]) }
}
fn bounds(b: &P) -> (V3, V3) {
	let a = axes(&b.turn);
	let half = [b.size[0] / 2.0, b.size[1] / 2.0, b.size[2] / 2.0];
	let r: V3 = [0, 1, 2].map(|k| {
		let mut s = 0.0;
		for nn in 0..3 {
			s += half[nn] * a[nn][k].abs();
		}
		s
	});
	([0, 1, 2].map(|k| b.at[k] - r[k]), [0, 1, 2].map(|k| b.at[k] + r[k]))
}
fn volume(lo: V3, hi: V3) -> f64 {
	(hi[0] - lo[0]) * (hi[1] - lo[1]) * (hi[2] - lo[2])
}
fn squared(b: P) -> P {
	if b.turn.is_none() {
		return b;
	}
	let a = axes(&b.turn);
	if !a.iter().all(|ax| ax.iter().all(|v| v.abs() < 0.02 || (v.abs() - 1.0).abs() < 0.02)) {
		return b;
	}
	let (lo, hi) = bounds(&b);
	P { name: b.name, names: vec![], at: b.at, size: [0, 1, 2].map(|k| hi[k] - lo[k]), turn: None, bx: b.bx }
}
fn grown(a: &(V3, V3), b: &(V3, V3)) -> f64 {
	let mut v = 1.0;
	for k in 0..3 {
		v *= max_of(&[a.1[k], b.1[k]]) - min_of(&[a.0[k], b.0[k]]);
	}
	v - volume(a.0, a.1) - volume(b.0, b.1)
}
fn both(a: &P, b: &P) -> P {
	let lo = [0, 1, 2].map(|k| min_of(&[a.bx.0[k], b.bx.0[k]]));
	let hi = [0, 1, 2].map(|k| max_of(&[a.bx.1[k], b.bx.1[k]]));
	let mut names = a.names.clone();
	names.extend(b.names.iter().cloned());
	P { name: JsVal::Undef, names, at: [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0), size: [0, 1, 2].map(|k| hi[k] - lo[k]), turn: None, bx: (lo, hi) }
}
fn merge(parts: Vec<P>, max: usize) -> JsVal {
	let mut list: Vec<P> = parts.into_iter().map(squared).map(|mut b| {
		b.names = vec![b.name.clone()];
		b.bx = bounds(&b);
		b
	}).collect();
	if list.len() > SEEDS {
		let mut by_size = list.clone();
		sort_by(&mut by_size, |a, b| volume(b.bx.0, b.bx.1) - volume(a.bx.0, a.bx.1));
		let mut seeds: Vec<P> = by_size[..SEEDS].to_vec();
		for b in &by_size[SEEDS..] {
			let mut k = 0;
			for i in 1..SEEDS {
				if grown(&seeds[i].bx, &b.bx) < grown(&seeds[k].bx, &b.bx) {
					k = i;
				}
			}
			seeds[k] = both(&seeds[k], b);
		}
		list = seeds;
	}
	while list.len() > max {
		let mut best: Option<(usize, usize, f64)> = None;
		for i in 0..list.len() {
			for j in i + 1..list.len() {
				let cost = grown(&list[i].bx, &list[j].bx);
				if best.is_none_or(|b| cost < b.2) {
					best = Some((i, j, cost));
				}
			}
		}
		let (i, j, _) = best.unwrap();
		let m = both(&list[i], &list[j]);
		let mut next: Vec<P> = list.iter().enumerate().filter(|(k, _)| *k != i && *k != j).map(|(_, p)| p.clone()).collect();
		next.push(m);
		list = next;
	}
	let name_of = |names: &[JsVal]| -> String {
		let join = |v: &[JsVal]| v.iter().map(|x| if x.is_nullish() { String::new() } else { text(x) }).collect::<Vec<_>>().join("+");
		if names.len() > NAMES + 1 {
			format!("{}+{} more", join(&names[..NAMES]), names.len() - NAMES)
		} else {
			join(names)
		}
	};
	arr(list.iter().map(|p| {
		let mut f = vec![("name", s(name_of(&p.names))), ("at", nums(&p.at.map(r3))), ("size", nums(&p.size.map(|v| max_of(&[0.001, r3(v)]))))];
		if let Some(t) = &p.turn {
			if t.iter().any(|v| v.abs() >= 0.05) {
				f.push(("turn", nums(&t.iter().map(|v| r1(*v)).collect::<Vec<_>>())));
			}
		}
		obj(f)
	}).collect())
}
/// mergeParts on parts given as JS values.
pub fn merge_js(parts: &[JsVal], max: usize) -> JsVal {
	merge(parts.iter().map(read).collect(), max)
}

/// `mergeParts(parts, max = MAX_PARTS)`.
pub fn merge_parts(parts: &JsVal, max: &JsVal) -> Res<JsVal> {
	let max = if *max == JsVal::Undef { MAX_PARTS } else { num(max) as usize };
	Ok(merge_js(&items(parts), max))
}

/// `propParts(parts, { size, own = true, yaw = 0 })`.
pub fn prop_parts(parts: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	let list = match parts {
		JsVal::Arr(a) if !a.is_empty() => a.to_vec(),
		_ => return Ok(JsVal::Null),
	};
	let size = v3n(&get(arg1, "size"));
	let own = match get(arg1, "own") {
		JsVal::Undef => true,
		v => truthy(&v),
	};
	let yaw = match get(arg1, "yaw") {
		JsVal::Undef => 0.0,
		v => num(&v),
	};
	let quarter = round(yaw / 90.0);
	let turned = !own && (yaw - 90.0 * quarter).abs() > 0.5;
	if turned {
		return Ok(JsVal::Null);
	}
	let q = q_axis_angle([0.0, 1.0, 0.0], quarter * 90.0 * RAD);
	let base = if own || quarter == 0.0 {
		merge_js(&list, MAX_PARTS)
	} else {
		merge(list.iter().map(|b| {
			let p = read(b);
			let (lo, hi) = bounds(&p);
			let at = q_rotate(q, p.at);
			let r = q_rotate(q, [0, 1, 2].map(|k| (hi[k] - lo[k]) / 2.0)).map(f64::abs);
			P { name: p.name, names: vec![], at, size: r.map(|v| 2.0 * v), turn: None, bx: p.bx }
		}).collect(), MAX_PARTS)
	};
	let bl = items(&base);
	if bl.len() == 1 && !truthy(&get(&bl[0], "turn")) {
		let (bs, ba) = (v3n(&get(&bl[0], "size")), v3n(&get(&bl[0], "at")));
		if (0..3).all(|k| (bs[k] - size[k]).abs() <= 0.01) && hypot(&[ba[0], ba[1] - size[1] / 2.0, ba[2]]) <= 0.01 {
			return Ok(JsVal::Null);
		}
	}
	let centre = at_centre(&base, &n(size[1]))?;
	Ok(obj(vec![("base", base), ("centre", centre)]))
}

/// `atCentre(parts, h)`.
pub fn at_centre(parts: &JsVal, h: &JsVal) -> Res<JsVal> {
	let h = num(h);
	Ok(arr(items(parts).iter().map(|b| {
		let at = get(b, "at");
		spread(b, vec![("at", arr(vec![jsv::at(&at, 0), n(r3(num(&jsv::at(&at, 1)) - h / 2.0)), jsv::at(&at, 2)]))])
	}).collect()))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("mergeParts", |call: &mut Call| {
			let parts: JsVal = call.arg(0);
			let max: JsVal = call.arg(1);
			let result_ = merge_parts(&parts, &max);
			call.done(result_)
		}),
		("propParts", |call: &mut Call| {
			let parts: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = prop_parts(&parts, &arg1);
			call.done(result_)
		}),
		("atCentre", |call: &mut Call| {
			let parts: JsVal = call.arg(0);
			let h: JsVal = call.arg(1);
			let result_ = at_centre(&parts, &h);
			call.done(result_)
		}),
	]
}
