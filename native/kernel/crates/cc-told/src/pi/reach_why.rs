//! src/lowvis/pi/reach-why.mjs (65 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_reach_why
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use cc_motion::m::solve::MAX_STEP;

const NAMED: f64 = 0.005;
const TOLD: f64 = 0.01;
/// LIMBS[slot] of engine-simple/reach.js.
pub struct Limb {
	pub length: f64,
	pub part: String,
	pub from: String,
	pub joint: String,
	pub exact: bool,
}
pub fn limb(slot: usize) -> Limb {
	let all = cc_motion::js::parse(cc_motion::m::reach::LIMBS_JSON).unwrap_or(JsVal::Undef);
	let l = jsv::at(&all, slot);
	Limb { length: fnum(&l, "length"), part: text(&get(&l, "part")), from: text(&get(&l, "from")), joint: text(&get(&l, "joint")), exact: truthy(&get(&l, "exact")) }
}
fn mm(v: f64) -> String {
	format!("{} mm", ns(round(v * 1000.0)))
}
fn m(v: f64) -> String {
	format!("{} m", to_fixed(v, 2))
}
fn dist(a: &JsVal, b: &JsVal) -> f64 {
	hypot(&[at_n(a, 0) - at_n(b, 0), at_n(a, 1) - at_n(b, 1), at_n(a, 2) - at_n(b, 2)])
}
#[derive(Clone)]
struct Fact {
	v: f64,
	length: bool,
	own: bool,
	text: String,
}
fn facts(e: &JsVal, e0: &JsVal, first: i64, lm: &Limb, sc: f64) -> Res<Vec<Fact>> {
	let mut out: Vec<Fact> = Vec::new();
	let length = lm.length * sc;
	let beyond = get(e, "beyond");
	let off = if beyond.is_nullish() { 0.0 } else if lm.exact { num(&beyond).abs() } else { num(&beyond) };
	if off > NAMED {
		let bv = num(&beyond);
		let where_ = if !lm.exact {
			format!("{} beyond the {}'s reach ({}) from the {}", mm(bv), lm.part, m(length), lm.from)
		} else if bv > 0.0 {
			format!("{} farther from the {} than the {} is long ({})", mm(bv), lm.from, lm.part, m(length))
		} else {
			format!("{} nearer the {} than the {} is long ({}); an elbow is always that far from the {}", mm(-bv), lm.from, lm.part, m(length), lm.from)
		};
		let moved = if truthy(&get(e0, "r")) && truthy(&get(e, "r")) { dist(&get(e, "r"), &get(e0, "r")) } else { 0.0 };
		let (b0, b1, d0, d1) = (num_or(&get(e0, "bend"), 0.0), num_or(&get(e, "bend"), 0.0), num_or(&get(e0, "drop"), 0.0), num_or(&get(e, "drop"), 0.0));
		let assisted = (b1 - b0).abs() >= 0.01 || (d1 - d0).abs() >= 0.005;
		let since = if moved > TOLD {
			format!("; the {} is {} from where it was at f{}, the first frame after the blend{}", lm.from, mm(moved), first, if assisted { format!(", and the reach assist moved the body in between (hinge {} to {} rad, hips lowered {} to {})", to_fixed(b0, 2), to_fixed(b1, 2), mm(d0), mm(d1)) } else { String::new() })
		} else {
			String::new()
		};
		out.push(Fact { v: off, length: lm.exact, own: false, text: format!("on that frame the target is {where_}{since}{}", if truthy(&get(e, "spent")) { "; the reach assist was hinged at the hips as far as it goes" } else { "" }) });
	}
	let circle = get(e, "circle");
	if gt(&circle, NAMED) {
		out.push(Fact { v: num(&circle), length: false, own: true, text: format!("the wrist's own target holds the elbow: with the wrist there the elbow comes no nearer than {}", mm(num(&circle))) });
	}
	let slow = get(e, "slow");
	if gt(&slow, NAMED) {
		let sl = num(&slow);
		out.push(Fact { v: sl, length: false, own: false, text: if lm.exact {
			format!("late: this elbow turns its free wrist with it, a wrist moves at most {} a frame in the body frame unless the key says fast, and that held the elbow {} from where its blend had it on that frame", mm(MAX_STEP * sc), mm(sl))
		} else {
			format!("late: a wrist moves at most {} a frame in the body frame unless its key says fast, and on that frame it was still {} short of where its blend had it", mm(MAX_STEP * sc), mm(sl))
		} });
	}
	let floor = get(e, "floor");
	if gt(&floor, NAMED) {
		out.push(Fact { v: num(&floor), length: false, own: false, text: format!("the floor holds the foot: the target is {} lower than the floor lets the ankle go", mm(num(&floor))) });
	}
	let drift = get(e, "drift");
	if gt(&drift, NAMED) {
		let dr = num(&drift);
		let on = get(e, "on");
		let t = if on.is_nullish() {
			format!("the target is on the own body and moved {} with the pose that reached for it", mm(dr))
		} else {
			let assist = if num_or(&get(e, "bend"), 0.0) >= 0.01 || num_or(&get(e, "drop"), 0.0) >= NAMED {
				format!("; on that frame the reach assist has this body hinged {} rad at the hips and its hips {} lower", tf(&get(e, "bend"), 2)?, mm(fnum(e, "drop")))
			} else {
				String::new()
			};
			format!("the target is on {}, which moved it {} on that frame after this pose was aimed at it{}{assist}", text(&on), mm(dr), if truthy(&get(e, "back")) { format!("; {} has a target on this body too, so each aims at where the other was", text(&on)) } else { String::new() })
		};
		out.push(Fact { v: dr, length: false, own: false, text: t });
	}
	sort_by(&mut out, |x, y| y.v - x.v);
	Ok(out)
}
fn first_of(list: &[JsVal], key: &JsVal) -> i64 {
	list.iter().position(|x| truthy(x) && same(&get(x, "key"), key)).map(|i| i as i64).unwrap_or(-1)
}
fn entry(list: &[JsVal], i: i64) -> JsVal {
	if i < 0 {
		JsVal::Undef
	} else {
		list.get(i as usize).cloned().unwrap_or(JsVal::Undef)
	}
}
/// reachWhy(list, f, slot, s).
pub fn reach_why_r(list: &[JsVal], f: usize, slot: usize, sc: f64) -> Res<String> {
	let e = list.get(f).cloned().unwrap_or(JsVal::Undef);
	let lm = limb(slot);
	let first = first_of(list, &get(&e, "key"));
	let all = facts(&e, &entry(list, first), first, &lm, sc)?;
	let top = all.first().map(|x| x.v).unwrap_or(0.0);
	let d = fnum(&e, "d");
	let rest = d - all.iter().fold(0.0, |s, x| s + x.v);
	if all.is_empty() {
		return Ok(format!("engine limit: {}no fact the engine knows holds the {} on that frame; it misses by {}", if get(&e, "beyond").is_nullish() { String::new() } else { format!("the target is in the {}'s reach and ", lm.part) }, lm.joint, mm(d)));
	}
	let why = format!("why: {}", all.iter().map(|x| x.text.clone()).collect::<Vec<_>>().join("; also: "));
	if rest <= TOLD {
		return Ok(why);
	}
	Ok(if rest > top { format!("engine limit: no fact the engine knows accounts for {} of the {}; {why}", mm(rest), mm(d)) } else { format!("{why}; {} of the {} no fact the engine knows accounts for", mm(rest), mm(d)) })
}
/// settledBy(list, k, slot, s): false or TOLD in millimetres.
pub fn settled_by_r(list: &[JsVal], k: &JsVal, slot: usize, sc: f64) -> Res<JsVal> {
	let lm = limb(slot);
	let key = get(k, "key");
	let first = first_of(list, &key);
	let (a, b) = (fnum(k, "a"), fnum(k, "b"));
	let mut f = a;
	while f <= b {
		let e = entry(list, f as i64);
		f += 1.0;
		if !truthy(&e) || !same(&get(&e, "key"), &key) || fnum(&e, "d") <= TOLD {
			continue;
		}
		let all = facts(&e, &entry(list, first), first, &lm, sc)?;
		let own = all.iter().find(|x| x.own);
		match own {
			None => return Ok(JsVal::Bool(false)),
			Some(o) => {
				if all.iter().any(|x| !x.own && !x.length) || fnum(&e, "d") - o.v > TOLD {
					return Ok(JsVal::Bool(false));
				}
			}
		}
	}
	Ok(n(TOLD * 1000.0))
}

/// `reachWhy(list, f, slot, s = 1)`.
pub fn reach_why(list: &JsVal, f: &JsVal, slot: &JsVal, s: &JsVal) -> Res<JsVal> {
	Ok(JsVal::Str(reach_why_r(&items(list), num(f) as usize, num(slot) as usize, if *s == JsVal::Undef { 1.0 } else { num(s) })?))
}

/// `settledBy(list, k, slot, s = 1)`.
pub fn settled_by(list: &JsVal, k: &JsVal, slot: &JsVal, s: &JsVal) -> Res<JsVal> {
	settled_by_r(&items(list), k, num(slot) as usize, if *s == JsVal::Undef { 1.0 } else { num(s) })
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("reachWhy", |call: &mut Call| {
			let list: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let slot: JsVal = call.arg(2);
			let s: JsVal = call.arg(3);
			let result_ = reach_why(&list, &f, &slot, &s);
			call.done(result_)
		}),
		("settledBy", |call: &mut Call| {
			let list: JsVal = call.arg(0);
			let k: JsVal = call.arg(1);
			let slot: JsVal = call.arg(2);
			let s: JsVal = call.arg(3);
			let result_ = settled_by(&list, &k, &slot, &s);
			call.done(result_)
		}),
	]
}
