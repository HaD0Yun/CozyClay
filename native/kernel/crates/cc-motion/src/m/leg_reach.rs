//! engine-simple/leg-reach.js (48 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion leg_reach` against the module's traces.
//!
//! A leg is a length: the frames of a travel know each other so the solve lowers a frame by the need of the frames
//! around it. The JS's mark is an object a frame and its copies share (`{...B}` keeps it); here a JS object value
//! (JsVal::Obj) whose shared allocation is that identity: reachMarked makes a new one per frame, a copy of a body
//! clones the handle, and reachTogether tells a copy by it. A set's frames are kept without their marks (the JS's set
//! holds the frames themselves, marks and all: a cycle a value cannot hold; nothing reads a set frame's mark).
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::m::solve::jx;
use crate::math::*;
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

const REACH_EASE: i64 = 4;

/// gait.js travel: marks its frames (body states B). Each has its own mark.
pub fn reach_marked(frames: &mut JsVal) -> Res<JsVal> {
	if let JsVal::Arr(a) = frames {
		for b in a.iter_mut() {
			jx::set(b, "reach", JsVal::object(Vec::new()));
		}
	}
	Ok(frames.clone())
}

/// The identity of a mark (its object's allocation), or None for a value that is not an object.
fn mark_id(v: &JsVal) -> Option<usize> {
	match v {
		JsVal::Obj(s) => Some(std::sync::Arc::as_ptr(&s.0) as *const () as usize),
		JsVal::Arr(s) => Some(std::sync::Arc::as_ptr(&s.0) as *const () as usize),
		_ => None,
	}
}

/// size.js: the finished body frames of one character, in order. The marked frames in a row get in their mark
/// { set: those frames together, t: this one's place }; a later frame that shares a mark loses it.
pub fn reach_together(frames: &mut JsVal) -> Res<JsVal> {
	let JsVal::Arr(a) = frames else { return Ok(frames.clone()) };
	let mut seen: Vec<usize> = Vec::new();
	let mut groups: Vec<Vec<usize>> = Vec::new();
	let mut open = false;
	let mut copies = Vec::new();
	for (n, b) in a.iter().enumerate() {
		let mark = b.get("reach");
		let id = mark_id(mark);
		if !jx::truthy(mark) || id.is_some_and(|x| seen.contains(&x)) {
			if jx::truthy(mark) {
				copies.push(n);
			}
			open = false;
			continue;
		}
		if let Some(x) = id {
			seen.push(x);
		}
		if !open {
			groups.push(Vec::new());
			open = true;
		}
		groups.last_mut().unwrap().push(n);
	}
	for n in copies {
		jx::del(&mut a[n], "reach");
	}
	for g in groups {
		let list: Vec<JsVal> = g
			.iter()
			.map(|&n| {
				let mut f = a[n].clone();
				jx::del(&mut f, "reach");
				f
			})
			.collect();
		let set = jx::obj(vec![("frames", jx::arr(list)), ("over", jx::arr(Vec::new())), ("high", JsVal::Null)]);
		for (t, &n) in g.iter().enumerate() {
			let mark = jx::with(a[n].get("reach"), vec![("set", set.clone()), ("t", jx::n(t as f64))]);
			jx::set(&mut a[n], "reach", mark);
		}
	}
	Ok(frames.clone())
}

/// solve.js: metres the frame of a travel with mark { set, t } is lowered for the frames around it. overOf(B): metres
/// the pelvis is over its planted feet's reach (None: no foot planted); highOf(B): the Hips' height over the floor.
/// The mark's set keeps what it worked out (high, and over where plain), as the JS's does.
pub fn reach_around_x(mark: &mut JsVal, over_of: &mut dyn FnMut(&JsVal) -> Option<f64>, plain: bool, high_of: &mut dyn FnMut(&JsVal) -> f64) -> Res<f64> {
	let t = jx::num(mark.get("t"));
	let frames = jx::items(mark.get("set").get("frames"));
	if mark.get("set").get("high").is_nullish() {
		let high: Vec<JsVal> = frames.iter().map(|b| jx::n(high_of(b))).collect();
		if let Some(set) = mark.at_mut("/set") {
			jx::set(set, "high", jx::arr(high));
		}
	}
	let high = |m: &JsVal, i: f64| -> f64 { if i >= 0.0 { jx::num(jx::at(m.get("set").get("high"), i as usize)) } else { f64::NAN } };
	let mut lower = 0.0;
	for k in -REACH_EASE..=REACH_EASE {
		let at = t + k as f64;
		if k == 0 || at < 0.0 || at.fract() != 0.0 {
			continue;
		}
		let Some(b) = frames.get(at as usize) else { continue };
		if !jx::truthy(b) {
			continue;
		}
		let need: Option<f64> = if plain {
			let cached = jx::at(mark.get("set").get("over"), at as usize).clone();
			if matches!(cached, JsVal::Undef) {
				let v = over_of(b);
				if let Some(set) = mark.at_mut("/set") {
					let mut over = set.get("over").clone();
					if !matches!(over, JsVal::Arr(_)) {
						over = jx::arr(Vec::new());
					}
					jx::set(&mut over, &(at as usize).to_string(), v.map(jx::n).unwrap_or(JsVal::Null));
					jx::set(set, "over", over);
				}
				v
			} else {
				jx::on(&cached)
			}
		} else {
			over_of(b)
		};
		if let Some(need) = need {
			if need > 0.0 {
				let c = cos(PI * k as f64 / (2 * REACH_EASE + 2) as f64);
				lower = max(lower, min(need * pow(c, 2.0), need - (high(mark, at) - high(mark, t))));
			}
		}
	}
	Ok(lower)
}

/// `reachAround({ set, t }, overOf, plain, highOf)` with the functions it was given.
pub fn reach_around(opts0: &mut JsVal, over_of: &mut Callback, plain: bool, high_of: &mut Callback) -> Res<f64> {
	let mut o = |b: &JsVal| jx::on(&over_of(&[b.clone()]));
	let mut h = |b: &JsVal| jx::num(&high_of(&[b.clone()]));
	reach_around_x(opts0, &mut o, plain, &mut h)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("reachAround", |call: &mut Call| {
			let mut opts0: JsVal = call.arg(0);
			let mut over_of = call.callback(1);
			let plain: bool = call.arg(2);
			let mut high_of = call.callback(3);
			let result_ = reach_around(&mut opts0, &mut over_of, plain, &mut high_of);
			call.put(0, &opts0);
			call.done(result_)
		}),
		("reachMarked", |call: &mut Call| {
			let mut frames: JsVal = call.arg(0);
			let result_ = reach_marked(&mut frames);
			call.put(0, &frames);
			call.done(result_)
		}),
		("reachTogether", |call: &mut Call| {
			let mut frames: JsVal = call.arg(0);
			let result_ = reach_together(&mut frames);
			call.put(0, &frames);
			call.done(result_)
		}),
	]
}
