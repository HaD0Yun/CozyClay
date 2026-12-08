//! engine-simple/line-memo.js (34 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion line_memo` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::line_push::Solid;
use std::cell::RefCell;
use std::collections::HashMap;

/// A line's fastened points of a step: point index -> world point, in the order the JS's Map holds them.
pub type Pins = Vec<(usize, V3)>;
/// `pins.set(i, p)` of the JS's Map: in place when the index is there, else at the end.
pub fn pins_set(pins: &mut Pins, i: usize, p: V3) {
	match pins.iter_mut().find(|(k, _)| *k == i) {
		Some(slot) => slot.1 = p,
		None => pins.push((i, p)),
	}
}
/// A line's step (line.js step): (l, pins, solids, damp, len).
pub type StepFn<'a> = dyn FnMut(&mut Line, &Pins, &[Solid], f64, Option<&[f64]>) + 'a;

/// One kept step: the inputs it had and what it ended with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
	pub x0: Vec<f64>,
	pub v0: Vec<f64>,
	pub ins: Vec<f64>,
	pub x1: Vec<f64>,
	pub v1: Vec<f64>,
}

thread_local! {
	/// line-memo.js `kept`: the steps kept over the builds of one clip (None outside keepSteps).
	static KEPT: RefCell<Option<HashMap<String, Kept>>> = const { RefCell::new(None) };
}

/// `keepSteps(build)`: runs build with steps kept for its length only (nested: each its own).
pub fn keep_steps<R>(build: impl FnOnce() -> R) -> R {
	let was = KEPT.with(|k| k.borrow_mut().replace(HashMap::new()));
	struct Restore(Option<Option<HashMap<String, Kept>>>);
	impl Drop for Restore {
		fn drop(&mut self) {
			let was = self.0.take().unwrap_or(None);
			KEPT.with(|k| *k.borrow_mut() = was);
		}
	}
	let _restore = Restore(Some(was));
	build()
}

fn same(a: &[f64], b: &[f64]) -> bool {
	a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()))
}
/// The numbers of a step's inputs other than the line's points and speeds, in one order.
fn inputs_of(l: &Line, pins: &Pins, solids: &[Solid], damp: f64, len: Option<&[f64]>) -> Vec<f64> {
	let mut out = vec![l.n.unwrap_or(f64::NAN), l.seg.unwrap_or(f64::NAN), l.r.unwrap_or(f64::NAN), damp, pins.len() as f64, solids.len() as f64, len.map(|x| x.len() as f64).unwrap_or(-1.0)];
	for (i, p) in pins {
		out.extend([*i as f64, p[0], p[1], p[2]]);
	}
	for s in solids {
		out.push(s.r);
		out.extend(s.c);
		out.extend(s.q);
		out.extend(s.iq);
		out.extend(s.h);
	}
	if let Some(len) = len {
		out.extend_from_slice(len);
	}
	out
}

/// `keptStep(step, key, l, pins, solids, damp, len)`: step, or its kept result where `key` had the same inputs in an
/// earlier build of this clip.
pub fn kept_step(step: &mut StepFn, key: &str, l: &mut Line, pins: &Pins, solids: &[Solid], damp: f64, len: Option<&[f64]>) -> Res<()> {
	let on = KEPT.with(|k| k.borrow().is_some());
	if !on {
		step(l, pins, solids, damp, len);
		return Ok(());
	}
	let ins = inputs_of(l, pins, solids, damp, len);
	let hit = KEPT.with(|k| {
		let k = k.borrow();
		let e = k.as_ref().and_then(|m| m.get(key))?;
		(same(&e.x0, super::line_point::xs(l)) && same(&e.v0, vs(l)) && same(&e.ins, &ins)).then(|| (e.x1.clone(), e.v1.clone()))
	});
	if let Some((x1, v1)) = hit {
		set_from(super::line_point::xs_mut(l), &x1);
		set_from(super::line_point::vs_mut(l), &v1);
		return Ok(());
	}
	let x0 = super::line_point::xs(l).to_vec();
	let v0 = vs(l).to_vec();
	step(l, pins, solids, damp, len);
	let e = Kept { x0, v0, ins, x1: super::line_point::xs(l).to_vec(), v1: vs(l).to_vec() };
	KEPT.with(|k| {
		if let Some(m) = k.borrow_mut().as_mut() {
			m.insert(key.to_string(), e);
		}
	});
	Ok(())
}
fn vs(l: &Line) -> &[f64] {
	match &l.v {
		Some(JsVal::Typed(_, v)) => v,
		_ => &[],
	}
}
/// `a.set(b)` of a typed array.
fn set_from(a: &mut Vec<f64>, b: &[f64]) {
	for (i, x) in b.iter().enumerate() {
		if i < a.len() {
			a[i] = *x;
		}
	}
}

/// The kept steps of a trace's state ({ kept: Map | null }).
fn kept_of(state: &JsVal) -> Option<HashMap<String, Kept>> {
	let JsVal::Map(items) = state.get("kept") else { return None };
	let nums = |v: &JsVal| -> Vec<f64> {
		match v {
			JsVal::Typed(_, x) => x.clone(),
			JsVal::Arr(a) => a.iter().map(super::prop_frame::js_n).collect(),
			_ => Vec::new(),
		}
	};
	Some(items.iter().map(|(k, e)| (k.str().unwrap_or("").to_string(), Kept { x0: nums(e.get("x0")), v0: nums(e.get("v0")), ins: nums(e.get("ins")), x1: nums(e.get("x1")), v1: nums(e.get("v1")) })).collect())
}
/// A pins Map of the traces.
pub fn pins_in(v: &JsVal) -> Pins {
	match v {
		JsVal::Map(items) => items.iter().map(|(k, p)| (super::prop_frame::js_n(k) as usize, super::prop_frame::js_v3(p))).collect(),
		_ => Vec::new(),
	}
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("keptStep", |call: &mut Call| {
	let key: String = call.arg(1);
	let mut l: Line = super::line_point::line_from_js(&call.args.get(2).cloned().unwrap_or_default());
	let pins = pins_in(&call.args.get(3).cloned().unwrap_or_default());
	let solids: Vec<Solid> = call.args.get(4).and_then(|s| s.arr().map(|a| a.to_vec())).unwrap_or_default().iter().map(Solid::from_js).collect();
	let damp: f64 = call.arg(5);
	let len: Option<Vec<f64>> = match call.args.get(6) {
		Some(JsVal::Typed(_, v)) => Some(v.clone()),
		_ => None,
	};
	let kept = kept_of(&call.state);
	let was = KEPT.with(|k| std::mem::replace(&mut *k.borrow_mut(), kept));
	let mut step = |l: &mut Line, pins: &Pins, solids: &[Solid], damp: f64, len: Option<&[f64]>| super::line::step(l, pins, solids, damp, len);
	let result_ = kept_step(&mut step, &key, &mut l, &pins, &solids, damp, len.as_deref());
	KEPT.with(|k| *k.borrow_mut() = was);
	call.put(2, &l);
	call.done(result_)
	}),
	]
}
