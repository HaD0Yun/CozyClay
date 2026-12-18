//! src/lowvis/pi/load-rows.mjs (56 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_load_rows
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::held_rows::{inst, seen_of};
use crate::pi::instances::jsx::*;
use crate::pi::instances::{runs, Run};
use cc_motion::m::load::{carries_of, LIMIT};
use cc_motion::math::pow;

fn r2(v: f64) -> f64 {
	round(v * 100.0) / 100.0
}
fn r1(v: f64) -> f64 {
	round(v * 10.0) / 10.0
}
/// handsOf(aux, id, f): (who, hands) in insertion order and the count in all.
fn hands_of(aux: &JsVal, id: &str, f: usize) -> (Vec<(String, f64)>, f64) {
	let h = jsv::at(&get(&get(aux, "holders"), id), f);
	let mut out: Vec<(String, f64)> = Vec::new();
	if !truthy(&h) {
		return (out, 0.0);
	}
	let hs = text(&h);
	if !hs.contains(':') {
		let g = jsv::at(&get(&get(aux, "grips"), id), f);
		let k = if truthy(&g) { 1.0 } else { 2.0 };
		out.push((hs, k));
		return (out, k);
	}
	let list: Vec<String> = hs.split('+').map(|x| if x.len() >= 2 && x.as_bytes()[x.len() - 2] == b':' && (x.ends_with('L') || x.ends_with('R')) { x[..x.len() - 2].to_string() } else { x.to_string() }).collect();
	for c in &list {
		match out.iter_mut().find(|(w, _)| w == c) {
			Some(e) => e.1 += 1.0,
			None => out.push((c.clone(), 1.0)),
		}
	}
	let all = list.len() as f64;
	(out, all)
}
/// loadRows(clip, aux).
pub fn load_rows_r(clip: &JsVal, aux: &JsVal) -> Vec<JsVal> {
	let mass = get(aux, "mass");
	if !truthy(&mass) {
		return vec![];
	}
	let ff = num(&get(clip, "frameCount"));
	let fu = if ff > 0.0 { ff as usize } else { 0 };
	let seen = seen_of(clip);
	let chars = items(&get(clip, "characters"));
	let mut out = Vec::new();
	for p in items(&get(clip, "props")) {
		let id = text(&get(&p, "id"));
		let kg = get(&mass, &id);
		let pos = get(&p, "pos");
		if !truthy(&kg) || alen(&pos) == 3 {
			continue;
		}
		let kg = num(&kg);
		struct Case {
			who: String,
			by_f: Vec<(f64, f64)>,
			at: Vec<(f64, (f64, f64, f64))>,
			s: f64,
		}
		let mut cases: Vec<Case> = Vec::new();
		for f in 0..fu {
			let (hands, all) = hands_of(aux, &id, f);
			for (who, k) in hands {
				let Some(c) = chars.iter().find(|q| same(&get(q, "id"), &JsVal::Str(who.clone()))) else { continue };
				let sc = num_or(&get(c, "scale"), 1.0);
				let at = f * 17 * 3;
				let cp = get(c, "pos");
				let d = hypot(&[at_n(&pos, f * 3) - at_n(&cp, at), at_n(&pos, f * 3 + 2) - at_n(&cp, at + 2)]);
				let m = kg * k / all;
				let can = carries_of(sc, d);
				if m <= can {
					continue;
				}
				let i = match cases.iter().position(|e| e.who == who) {
					Some(i) => i,
					None => {
						cases.push(Case { who: who.clone(), by_f: vec![], at: vec![], s: sc });
						cases.len() - 1
					}
				};
				cases[i].by_f.push((f as f64, m - can));
				cases[i].at.push((f as f64, (m, d, can)));
			}
		}
		for e in &cases {
			let rs: Vec<Run> = runs(&e.by_f, seen).into_iter().filter(|r| r.b - r.a + 1.0 >= seen || r.a == 0.0 || r.b == ff - 1.0).collect();
			if rs.is_empty() {
				continue;
			}
			let note = |r: &Run| {
				let x = e.at.iter().find(|x| x.0 == r.frame).map(|x| x.1).unwrap_or((f64::NAN, f64::NAN, f64::NAN));
				let most = LIMIT * pow(e.s, 4.0);
				let near = most / x.0;
				format!("{} kg held {} m from {}'s Hips line (horizontal), f{}-{}; {} carries {} kg there (mass x distance up to {} kg m at its scale, and {} kg at most){}", ns(r1(x.0)), ns(r2(x.1)), e.who, ns(r.a), ns(r.b), e.who, ns(r1(x.2)), ns(r2(most)), ns(r1(most / (0.25 * e.s))), if near >= 0.25 * e.s { format!("; it carries this within {} m", ns(r2(near))) } else { "; it carries this at no distance".to_string() })
			};
			let w = &rs[0];
			out.push(obj(vec![("key", s(format!("load:{id}"))), ("label", s(format!("{id} held past what its holder carries at that distance"))), ("short", s("load")), ("value", n(w.value)), ("unit", s("kg")), ("frame", n(w.frame)), ("who", s(e.who.clone())), ("prop", get(&p, "id")), ("note", s(note(w))), ("worse", n(1.0)), ("inst", arr(rs.iter().map(|r| inst(r, note(r))).collect()))]));
		}
	}
	out
}
/// liftRows(aux).
pub fn lift_rows_r(aux: &JsVal) -> Vec<JsVal> {
	items(&get(aux, "lifts")).iter().map(|l| {
		let prop = get(l, "prop");
		obj(vec![
			("key", s(format!("lift:{}", text(&prop)))),
			("label", s(format!("{}'s lift: too few frames for the rest its mass asks before it rises", text(&prop)))),
			("short", s("lift rest")),
			("value", n(fnum(l, "want") - fnum(l, "got"))),
			("unit", s("frames")),
			("frame", get(l, "f")),
			("who", get(l, "who")),
			("prop", prop.clone()),
			("note", s(format!("{}'s key at f{} (over {}) starts {} frames before the {} kg {} has rested its time in the hand; it waits {}, so its lift keeps {} frames", text(&get(l, "who")), text(&get(l, "f")), text(&get(l, "over")), text(&get(l, "want")), text(&get(&get(aux, "mass"), &text(&prop))), text(&prop), text(&get(l, "got")), ns(max_of(&[0.0, fnum(l, "over") - fnum(l, "got")]))))),
			("worse", n(1.0)),
		])
	}).collect()
}

/// `loadRows(clip, aux)`.
pub fn load_rows(clip: &JsVal, aux: &JsVal) -> Res<JsVal> {
	Ok(arr(load_rows_r(clip, aux)))
}

/// `liftRows(aux)`.
pub fn lift_rows(aux: &JsVal) -> Res<JsVal> {
	Ok(arr(lift_rows_r(aux)))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("loadRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let result_ = load_rows(&clip, &aux);
			call.done(result_)
		}),
		("liftRows", |call: &mut Call| {
			let aux: JsVal = call.arg(0);
			let result_ = lift_rows(&aux);
			call.done(result_)
		}),
	]
}
