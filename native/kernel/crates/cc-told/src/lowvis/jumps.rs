//! src/lowvis/jumps.js (57 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact lowvis_jumps
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): JUMP, RIDE_TURN.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use cc_motion::math::V3;

/// The least jump told, in metres.
pub const JUMP: f64 = 0.05;
/// Degrees: a ride's turn on its carrier in one frame that is told.
pub const RIDE_TURN: f64 = 20.0;

fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn len(v: V3) -> f64 {
	hypot(&v)
}

/// One jump: { f, size, steps }.
#[derive(Clone, Debug)]
pub struct Jump {
	pub f: f64,
	pub size: f64,
	pub steps: [f64; 3],
}
impl Jump {
	pub fn js(&self) -> JsVal {
		obj(vec![("f", n(self.f)), ("size", n(self.size)), ("steps", nums(&self.steps))])
	}
}

/// `jumpsOf(at, F, min = 0, a = 0, b = F)`.
pub fn jumps(at: &mut dyn FnMut(i64) -> V3, ff: i64, min: f64, a: i64, b: i64) -> Vec<Jump> {
	let mut out = Vec::new();
	let mut p: std::collections::HashMap<i64, V3> = std::collections::HashMap::new();
	let mut f = a;
	while f < b {
		p.insert(f, at(f));
		f += 1;
	}
	let get = |p: &std::collections::HashMap<i64, V3>, k: i64| p.get(&k).copied().unwrap_or([f64::NAN; 3]);
	let mut f = a + 2;
	while f <= b - 2 {
		if ![f - 2, f - 1, f, f + 1].iter().all(|k| get(&p, *k).iter().all(|x| x.is_finite())) {
			f += 1;
			continue;
		}
		let v = |k: i64| sub(get(&p, k), get(&p, k - 1));
		let (x, y, z) = (v(f - 1), v(f), v(f + 1));
		let size = min_of(&[len(sub(y, x)), len(sub(y, z))]) - len(sub(x, z)) / 2.0;
		if size > min {
			out.push(Jump { f: f as f64, size, steps: [len(x), len(y), len(z)] });
		}
		f += 1;
	}
	out
}

/// A point of groupJumps: its part name, its id, where it is on a frame, the stretches it is measured over.
pub struct Track<'a> {
	pub part: JsVal,
	pub id: JsVal,
	pub at: Box<dyn FnMut(i64) -> V3 + 'a>,
	pub runs: Option<Vec<(i64, i64)>>,
}

/// `groupJumps(tracks, F, min, told = () => true)`.
pub fn group(tracks: &mut [Track], ff: i64, min: f64, told: &mut dyn FnMut(&Track, f64) -> bool) -> Option<JsVal> {
	let mut worst: Option<(JsVal, Jump)> = None;
	let mut frames: Vec<f64> = Vec::new();
	let mut parts: Vec<(JsVal, f64)> = Vec::new();
	for t in tracks.iter_mut() {
		let runs = t.runs.clone().unwrap_or(vec![(0, ff)]);
		for (a, b) in runs {
			let js = jumps(&mut *t.at, ff, min, a, b);
			for j in js {
				if !told(t, j.f) {
					continue;
				}
				if !frames.contains(&j.f) {
					frames.push(j.f);
				}
				match parts.iter_mut().find(|(p, _)| same(p, &t.part)) {
					Some(e) => e.1 = max_of(&[e.1, j.size]),
					None => parts.push((t.part.clone(), max_of(&[0.0, j.size]))),
				}
				if worst.as_ref().is_none_or(|(_, w)| j.size > w.size) {
					worst = Some((t.part.clone(), j));
				}
			}
		}
	}
	let (part, w) = worst?;
	sort_by(&mut parts, |a, b| b.1 - a.1);
	Some(obj(vec![
		("part", part),
		("f", n(w.f)),
		("size", n(w.size)),
		("steps", nums(&w.steps)),
		("frames", n(frames.len() as f64)),
		("first", n(min_of(&frames))),
		("last", n(max_of(&frames))),
		("parts", arr(parts.into_iter().map(|p| p.0).collect())),
	]))
}

fn v3_of(v: &JsVal) -> V3 {
	let x = |i: usize| match jsv::at(v, i) {
		JsVal::Num(x) => x,
		_ => f64::NAN,
	};
	[x(0), x(1), x(2)]
}

/// `jumpsOf(at, F, min = 0, a = 0, b = F)` on JS values (the trace's form).
pub fn jumps_of(at: &mut dyn FnMut(i64) -> V3, f: &JsVal, min: &JsVal, a: &JsVal, b: &JsVal) -> Res<JsVal> {
	let ff = num(f) as i64;
	let min = if *min == JsVal::Undef { 0.0 } else { num(min) };
	let a = if *a == JsVal::Undef { 0 } else { num(a) as i64 };
	let b = if *b == JsVal::Undef { ff } else { num(b) as i64 };
	Ok(arr(jumps(at, ff, min, a, b).iter().map(|j| j.js()).collect()))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("jumpsOf", |call: &mut Call| {
			let mut at = call.callback(0);
			let f: JsVal = call.arg(1);
			let min: JsVal = call.arg(2);
			let a: JsVal = call.arg(3);
			let b: JsVal = call.arg(4);
			let result_ = jumps_of(&mut |k| v3_of(&at(&[n(k as f64)])), &f, &min, &a, &b);
			call.done(result_)
		}),
		("groupJumps", |call: &mut Call| {
			let tracks: JsVal = call.arg(0);
			let ff = num(&call.arg::<JsVal>(1)) as i64;
			let min = num(&call.arg::<JsVal>(2));
			let mut ts: Vec<Track> = items(&tracks).iter().map(|t| {
				let slot = match get(t, "at") {
					JsVal::Fn(_, Some(s)) => s,
					_ => usize::MAX,
				};
				let mut f = call.recorded(slot);
				Track {
					part: get(t, "part"),
					id: get(t, "id"),
					at: Box::new(move |k| v3_of(&f(&[n(k as f64)]))),
					runs: match get(t, "runs") {
						JsVal::Arr(r) => Some(r.iter().map(|x| (num(&jsv::at(x, 0)) as i64, num(&jsv::at(x, 1)) as i64)).collect()),
						_ => None,
					},
				}
			}).collect();
			let has_told = matches!(call.arg::<JsVal>(3), JsVal::Fn(..));
			let mut told = call.callback(3);
			let result_ = Ok(group(&mut ts, ff, min, &mut |t, f| if has_told { truthy(&told(&[t.part.clone(), n(f)])) } else { true }).unwrap_or(JsVal::Null));
			call.done(result_)
		}),
	]
}
