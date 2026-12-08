//! src/lowvis/pi/balance.mjs (195 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_balance
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): BALANCE, BALANCE_TEXT.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use cc_motion::math::{pow, V3};
use cc_motion::m::load::BODY_MASS;

/// BALANCE: metres at scale 1 (frames: a count).
pub struct Balance {
	pub still: f64,
	pub frames: f64,
	pub outside: f64,
	pub foot: f64,
	pub heel: f64,
	pub near: f64,
	pub on: f64,
}
pub const BALANCE: Balance = Balance { still: 0.002, frames: 12.0, outside: 0.03, foot: 0.09, heel: 0.06, near: 0.1, on: 0.01 };
/// withHeld(m, who, f, clip, aux, s) on Rust values.
pub fn with_held_r(m: V3, who: &JsVal, f: usize, clip: &JsVal, aux: &JsVal, s: f64) -> V3 {
	let mass = get(aux, "mass");
	if !truthy(&mass) {
		return m;
	}
	let mut kg = 0.0;
	let mut at = [0.0; 3];
	let holders = get(aux, "holders");
	for p in items(&get(clip, "props")).iter() {
		let id = text(&get(p, "id"));
		let hv = jsv::at(&get(&holders, &id), f);
		let hs = if hv.is_nullish() { String::new() } else { text(&hv) };
		let h: Vec<&str> = hs.split('+').filter(|x| !x.is_empty()).collect();
		let mine = h.iter().filter(|x| same(&JsVal::Str(x.split(':').next().unwrap_or("").to_string()), who)).count();
		let pm = get(&mass, &id);
		if !truthy(&pm) || mine == 0 || alen(&get(p, "pos")) == 3 {
			continue;
		}
		let w = num(&pm) * mine as f64 / h.len() as f64;
		kg += w;
		let pos = get(p, "pos");
		for k in 0..3 {
			at[k] += w * at_n(&pos, f * 3 + k);
		}
	}
	let mm = BODY_MASS * pow(s, 3.0);
	if kg != 0.0 && !kg.is_nan() {
		[0, 1, 2].map(|k| (mm * m[k] + at[k]) / (mm + kg))
	} else {
		m
	}
}

/// `withHeld(m, who, f, clip, aux, s)`.
pub fn with_held(m: &JsVal, who: &JsVal, f: &JsVal, clip: &JsVal, aux: &JsVal, s: &JsVal) -> Res<JsVal> {
	let mv = [at_n(m, 0), at_n(m, 1), at_n(m, 2)];
	if !truthy(&get(aux, "mass")) {
		return Ok(m.clone());
	}
	let r = with_held_r(mv, who, num(f) as usize, clip, aux, num(s));
	if r == mv && r.iter().all(|x| !x.is_nan()) {
		return Ok(m.clone());
	}
	Ok(nums(&r))
}

/// `balanceRows(clip, aux, spec, scene)`.
pub fn balance_rows(clip: &JsVal, aux: &JsVal, spec: &JsVal, scene: &JsVal) -> Res<JsVal> {
	todo!("pi/balance.balanceRows")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("withHeld", |call: &mut Call| {
			let m: JsVal = call.arg(0);
			let who: JsVal = call.arg(1);
			let f: JsVal = call.arg(2);
			let clip: JsVal = call.arg(3);
			let aux: JsVal = call.arg(4);
			let s: JsVal = call.arg(5);
			let result_ = with_held(&m, &who, &f, &clip, &aux, &s);
			call.done(result_)
		}),
		("balanceRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let spec: JsVal = call.arg(2);
			let scene: JsVal = call.arg(3);
			let result_ = balance_rows(&clip, &aux, &spec, &scene);
			call.done(result_)
		}),
	]
}
