//! src/lowvis/pi/instances.mjs (37 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_instances
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
#[path = "jsx.rs"]
pub mod jsx;
use jsx::*;
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `byAction(list, value, least)`: list the entries by frame (nullish where none), value(e) the miss.
pub fn by_action(list: &JsVal, value: &mut dyn FnMut(&JsVal) -> f64, least: f64) -> Res<JsVal> {
	struct K {
		key: JsVal,
		a: f64,
		b: f64,
		frames: f64,
		v: f64,
		f: Option<f64>,
	}
	let mut acts: JsMap<usize> = JsMap::new();
	let mut ks: Vec<K> = Vec::new();
	for (f, e) in items(list).iter().enumerate() {
		if !truthy(e) {
			continue;
		}
		let key = get(e, "key");
		let at = match acts.get(&key) {
			Some(i) => *i,
			None => {
				ks.push(K { key: key.clone(), a: f as f64, b: f as f64, frames: 0.0, v: 0.0, f: None });
				acts.set(key.clone(), ks.len() - 1);
				ks.len() - 1
			}
		};
		let v = value(e);
		let k = &mut ks[at];
		k.b = f as f64;
		if num(&get(e, "d")) > 0.01 {
			k.frames += 1.0;
		}
		if v > max_of(&[k.v, least]) {
			k.v = v;
			k.f = Some(f as f64);
		}
	}
	let mut out: Vec<K> = ks.into_iter().filter(|k| k.f.is_some()).collect();
	let mut order: Vec<usize> = (0..out.len()).collect();
	sort_by(&mut order, |x, y| out[*y].v - out[*x].v);
	let list = order.into_iter().map(|i| {
		let k = &mut out[i];
		obj(vec![("key", k.key.clone()), ("a", n(k.a)), ("b", n(k.b)), ("frames", n(k.frames)), ("v", n(k.v)), ("f", n(k.f.unwrap()))])
	}).collect();
	Ok(arr(list))
}

/// One run of runsOf.
#[derive(Clone, Debug)]
pub struct Run {
	pub a: f64,
	pub b: f64,
	pub value: f64,
	pub frame: f64,
}
impl Run {
	pub fn js(&self) -> JsVal {
		obj(vec![("a", n(self.a)), ("b", n(self.b)), ("value", n(self.value)), ("frame", n(self.frame))])
	}
}
/// `runsOf(values, gap = 1)`: values (frame, value) in Map order.
pub fn runs(values: &[(f64, f64)], gap: f64) -> Vec<Run> {
	let mut out: Vec<Run> = Vec::new();
	let mut frames: Vec<f64> = values.iter().map(|x| x.0).collect();
	sort_nums(&mut frames);
	for f in frames {
		let v = values.iter().find(|x| x.0 == f).map(|x| x.1).unwrap_or(f64::NAN);
		match out.last_mut() {
			Some(r) if f - r.b <= gap => {
				r.b = f;
				if v > r.value {
					r.value = v;
					r.frame = f;
				}
			}
			_ => out.push(Run { a: f, b: f, value: v, frame: f }),
		}
	}
	sort_by(&mut out, |x, y| y.value - x.value);
	out
}
/// `runsOf(values, gap = 1)` on a JS Map.
pub fn runs_of(values: &JsVal, gap: &JsVal) -> Res<JsVal> {
	let pairs: Vec<(f64, f64)> = match values {
		JsVal::Map(m) => m.iter().map(|(k, v)| (num(k), num(v))).collect(),
		_ => Vec::new(),
	};
	let g = if *gap == JsVal::Undef { 1.0 } else { num(gap) };
	Ok(arr(runs(&pairs, g).iter().map(|r| r.js()).collect()))
}

/// `spanTag(r)`.
pub fn tag(a: &JsVal, b: &JsVal) -> String {
	if same(a, b) {
		format!("f{}", text(a))
	} else {
		format!("f{}-{}", text(a), text(b))
	}
}
pub fn span_tag(r: &JsVal) -> Res<JsVal> {
	Ok(s(tag(&get(r, "a"), &get(r, "b"))))
}

/// `overlaps(x, y)`.
pub fn overlaps(x: &JsVal, y: &JsVal) -> Res<JsVal> {
	Ok(b(num(&get(x, "a")) <= num(&get(y, "b")) && num(&get(y, "a")) <= num(&get(x, "b"))))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("byAction", |call: &mut Call| {
			let list: JsVal = call.arg(0);
			let mut value = call.callback(1);
			let least: f64 = num(&call.arg::<JsVal>(2));
			let result_ = by_action(&list, &mut |e| num(&value(&[e.clone()])), least);
			call.done(result_)
		}),
		("runsOf", |call: &mut Call| {
			let values: JsVal = call.arg(0);
			let gap: JsVal = call.arg(1);
			let result_ = runs_of(&values, &gap);
			call.done(result_)
		}),
		("spanTag", |call: &mut Call| {
			let r: JsVal = call.arg(0);
			let result_ = span_tag(&r);
			call.done(result_)
		}),
		("overlaps", |call: &mut Call| {
			let x: JsVal = call.arg(0);
			let y: JsVal = call.arg(1);
			let result_ = overlaps(&x, &y);
			call.done(result_)
		}),
	]
}
