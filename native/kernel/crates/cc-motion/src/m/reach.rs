//! engine-simple/reach.js (51 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion reach` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;
use crate::m::spec_layers::jsv;

// ---- the module's exported values, as the JS has them at load ----
/// The JS value as JSON (an object or list of objects): parse it, or type it, in this module's port.
pub const LIMBS_JSON: &str = r#"[{"end":7,"root":5,"length":0.5617035618790659,"part":"arm","from":"shoulder","joint":"wrist"},{"end":10,"root":8,"length":0.5617035618790659,"part":"arm","from":"shoulder","joint":"wrist"},{"end":13,"root":11,"length":0.8889923574165064,"part":"leg","from":"hip","joint":"ankle"},{"end":16,"root":14,"length":0.8889927605408137,"part":"leg","from":"hip","joint":"ankle"},{"end":6,"root":5,"length":0.27841521654197043,"part":"upper arm","from":"shoulder","joint":"elbow","exact":true},{"end":9,"root":8,"length":0.27841521654197043,"part":"upper arm","from":"shoulder","joint":"elbow","exact":true}]"#;

use crate::rig::{j as J, rig};

fn bone(j: usize) -> f64 {
	len(rig().offset[j])
}
/// LIMBS[slot]: (end, root, length at scale 1, part, exact).
pub fn limb(slot: usize) -> (usize, usize, f64, &'static str, bool) {
	let (upper, fore) = (bone(J::LEFT_FORE_ARM), bone(J::LEFT_HAND));
	match slot {
		0 => (J::LEFT_HAND, J::LEFT_ARM, upper + fore, "arm", false),
		1 => (J::RIGHT_HAND, J::RIGHT_ARM, upper + fore, "arm", false),
		2 => (J::LEFT_FOOT, J::LEFT_UP_LEG, bone(J::LEFT_LEG) + bone(J::LEFT_FOOT), "leg", false),
		3 => (J::RIGHT_FOOT, J::RIGHT_UP_LEG, bone(J::RIGHT_LEG) + bone(J::RIGHT_FOOT), "leg", false),
		4 => (J::LEFT_FORE_ARM, J::LEFT_ARM, upper, "upper arm", true),
		_ => (J::RIGHT_FORE_ARM, J::RIGHT_ARM, upper, "upper arm", true),
	}
}

/// The nearest an elbow can come to `t` with the shoulder at `sh` and the wrist at `w` (scale s).
fn elbow_circle(sh: V3, w: V3, t: V3, s: f64) -> f64 {
	let (l1, l2) = (bone(J::LEFT_FORE_ARM) * s, bone(J::LEFT_HAND) * s);
	let d = max(1e-6, len(sub(w, sh)));
	let dir = norm(sub(w, sh));
	let a = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
	let h = sqrt(max(0.0, l1 * l1 - a * a));
	let v = sub(t, sh);
	let across = sub(v, mul(dir, dot(v, dir)));
	let p = add(add(sh, mul(dir, a)), if len(across) > 1e-9 { mul(norm(across), h) } else { [0.0, 0.0, 0.0] });
	len(sub(t, p))
}

/// `reachEntry(c, slot, key, t, more = {})`: one reach entry of slot `slot` for character c on its solved pose c.solved.
pub fn reach_entry(c: &Char, slot: f64, key: f64, t: V3, more: &JsVal) -> Res<JsVal> {
	reach_entry_js(c, slot, &JsVal::Num(key), &jsv::v3(t), more)
}

/// reachEntry with the key and target as the JS values given.
pub fn reach_entry_js(c: &Char, slot: f64, key: &JsVal, t: &JsVal, more: &JsVal) -> Res<JsVal> {
	let si = slot as usize;
	let (end_j, root_j, length, part, exact) = limb(si);
	let Some(solved) = &c.solved else { return jsv::fail("c.solved is undefined") };
	let pos = solved.pos.clone().unwrap_or(JsVal::Undef);
	let r = jsv::at(&pos, root_j);
	let point = if si < 2 { solved.points.as_ref().map(|p| jsv::at(p, si)).unwrap_or(JsVal::Undef) } else { JsVal::Bool(false) };
	let end = if jsv::truthy(&point) { point } else { jsv::at(&pos, end_j) };
	let s = c.s.unwrap_or(f64::NAN);
	let tv = jsv::vec3(t);
	let mut out = jsv::obj(vec![("key", key.clone()), ("d", jsv::n(len(sub(jsv::vec3(&end), tv)))), ("t", t.clone()), ("r", r.clone()), ("beyond", jsv::n(len(sub(tv, jsv::vec3(&r))) - length * s))]);
	if exact && jsv::truthy(more.get("wrist")) {
		let w = jsv::at(&pos, if si == 4 { J::LEFT_HAND } else { J::RIGHT_HAND });
		jsv::set(&mut out, "circle", jsv::n(elbow_circle(jsv::vec3(&r), jsv::vec3(&w), tv, s)));
	}
	if part != "leg" {
		if let Some(a) = solved.assist.as_ref().filter(|a| jsv::truthy(a)) {
			jsv::set(&mut out, "bend", a.get("bend").clone());
			let sunk = a.get("sunk");
			jsv::set(&mut out, "drop", jsv::n(jsv::num(a.get("drop")) + if sunk.is_nullish() { 0.0 } else { jsv::num(sunk) }));
			if jsv::truthy(a.get("spent")) {
				jsv::set(&mut out, "spent", JsVal::Bool(true));
			}
		}
	}
	for (k, v) in jsv::entries(more) {
		if jsv::truthy(&v) {
			jsv::set(&mut out, &k, v);
		}
	}
	Ok(out)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("reachEntry", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut slot: f64 = call.arg(1);
	let key = call.args.get(2).cloned().unwrap_or_default();
	let t = call.args.get(3).cloned().unwrap_or_default();
	let more = call.args.get(4).cloned().filter(|m| *m != JsVal::Undef).unwrap_or_else(|| JsVal::object(Vec::new()));
	let result_ = reach_entry_js(&c, slot, &key, &t, &more);
	call.done(result_)
	}),
	]
}
