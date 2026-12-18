//! src/lowvis/pi/palm-rows.mjs (26 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_palm_rows
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::held_rows::{inst, seen_of};
use crate::pi::instances::jsx::*;
use crate::pi::instances::{runs, Run};

const SIDE: [&str; 2] = ["L", "R"];
const OFF: f64 = 20.0;
/// palmRows(clip, aux).
pub fn palm_rows_r(clip: &JsVal, aux: &JsVal) -> Vec<JsVal> {
	let seen = seen_of(clip);
	let mut out = Vec::new();
	for (who, list) in entries(&or(&get(aux, "touch"), obj(vec![]))) {
		let list = items(&list);
		for i in 0..2usize {
			let mut by_f: Vec<(f64, f64)> = Vec::new();
			let mut at: Vec<(f64, JsVal)> = Vec::new();
			for (f, row) in list.iter().enumerate() {
				let e = jsv::at(row, i);
				if fnum(&e, "off") > OFF {
					by_f.push((f as f64, fnum(&e, "off")));
					at.push((f as f64, e));
				}
			}
			let rs: Vec<Run> = runs(&by_f, 1.0).into_iter().filter(|r| r.b - r.a + 1.0 >= seen).collect();
			if rs.is_empty() {
				continue;
			}
			let note = |r: &Run| {
				let e = at.iter().find(|x| x.0 == r.frame).map(|x| x.1.clone()).unwrap_or(JsVal::Undef);
				let nn = by_f.iter().filter(|x| x.0 >= r.a && x.0 <= r.b).count();
				let (flex, ulnar) = (fnum(&e, "flex"), fnum(&e, "ulnar"));
				format!("{} hand on {}, the action at f{}: its {} turned toward the surface within the wrist's range (toward the palm 80 deg, the back 70, the thumb 20, the little finger 30, the forearm's twist 85) and left off it; at the worst frame twist {}, bend {} toward the {}, {} toward the {}; over {} deg on {nn} frame{}, f{}-{}", SIDE[i], text(&or(&get(&e, "on"), s("a point"))), text(&get(&e, "key")), text(&get(&e, "with")), ns(round(fnum(&e, "twist"))), ns(round(flex).abs()), if flex >= 0.0 { "palm" } else { "back" }, ns(round(ulnar).abs()), if ulnar >= 0.0 { "little finger" } else { "thumb" }, ns(OFF), if nn == 1 { "" } else { "s" }, ns(r.a), ns(r.b))
			};
			let w = &rs[0];
			out.push(obj(vec![("key", s(format!("palm:{who}:{i}"))), ("label", s(format!("{} hand's face off the surface it meets", SIDE[i]))), ("short", s("palm off")), ("value", n(w.value)), ("unit", s("deg")), ("frame", n(w.frame)), ("who", s(who.clone())), ("note", s(note(w))), ("worse", n(1.0)), ("inst", arr(rs.iter().map(|r| inst(r, note(r))).collect()))]));
		}
	}
	out
}

/// `palmRows(clip, aux)`.
pub fn palm_rows(clip: &JsVal, aux: &JsVal) -> Res<JsVal> {
	Ok(arr(palm_rows_r(clip, aux)))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("palmRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let result_ = palm_rows(&clip, &aux);
			call.done(result_)
		}),
	]
}
