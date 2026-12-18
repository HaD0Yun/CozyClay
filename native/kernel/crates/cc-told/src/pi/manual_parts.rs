//! src/lowvis/pi/manual-parts.mjs (35 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_manual_parts
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use crate::pi::prompt::manual_part;

const PARTS: [&str; 5] = ["line", "launch", "mass", "tilt", "body"];
const TILT: [&str; 3] = ["tilt", "about", "shift"];
fn plain(v: &JsVal) -> bool {
	matches!(v, JsVal::Obj(_))
}
/// partsUsed({ scene, spec, bodies, feature }).
pub fn parts_used_r(scene: &JsVal, spec: &JsVal, bodies: &JsVal, feature: &JsVal) -> Vec<String> {
	let props = match get(scene, "props") {
		JsVal::Arr(a) => a.to_vec(),
		_ => vec![],
	};
	let characters = match get(scene, "characters") {
		JsVal::Arr(a) => a.to_vec(),
		_ => vec![],
	};
	let prop_ids: Vec<JsVal> = props.iter().map(|p| get(p, "id")).collect();
	let mut used: Vec<&str> = Vec::new();
	if props.iter().any(|p| matches!(p, JsVal::Obj(_) | JsVal::Arr(_)) && !get(p, "line").is_nullish()) {
		used.push("line");
	}
	if props.iter().any(|p| plain(p) && get(p, "mass") != JsVal::Undef) {
		used.push("mass");
	}
	if truthy(&get(feature, "body")) && (characters.iter().any(|c| plain(c) && (get(c, "scale") != JsVal::Undef || get(c, "tint") != JsVal::Undef)) || entries(&or(bodies, obj(vec![]))).iter().any(|(_, b)| !same(&or(&get(b, "scale"), n(1.0)), &n(1.0)) || truthy(&get(b, "tint")))) {
		used.push("body");
	}
	let sp = if plain(spec) { spec.clone() } else { obj(vec![]) };
	for (key, acts) in entries(&sp) {
		let JsVal::Arr(list) = acts else { continue };
		if key == "demo" {
			continue;
		}
		for a in list.iter() {
			if !matches!(a, JsVal::Arr(_)) {
				continue;
			}
			if same(&jsv::at(a, 1), &s("launch")) && !includes(&prop_ids, &s(key.clone())) {
				used.push("launch");
			}
			let o = jsv::at(a, 2);
			if truthy(&get(feature, "tilt")) && same(&jsv::at(a, 1), &s("pose")) && plain(&o) && TILT.iter().any(|k| jsv::has(&o, k)) {
				used.push("tilt");
			}
		}
	}
	PARTS.iter().filter(|p| used.contains(p)).map(|p| p.to_string()).collect()
}
/// partLines(names, variant, off).
pub fn part_lines_r(names: &[String], variant: &JsVal, off: &JsVal) -> Res<Vec<String>> {
	let mut out = Vec::new();
	for name in names {
		let t = manual_part(&s(name.clone()), variant, off)?;
		if truthy(&t) {
			out.push(format!("detail of {name} (said once): {}", text(&t)));
		}
	}
	Ok(out)
}

/// `partsUsed({ scene = null, spec = null, bodies = {}, feature = {} })`.
pub fn parts_used(arg0: &JsVal) -> Res<JsVal> {
	let d = |k: &str, v: JsVal| { let x = get(arg0, k); if x == JsVal::Undef { v } else { x } };
	Ok(strs(&parts_used_r(&d("scene", JsVal::Null), &d("spec", JsVal::Null), &d("bodies", obj(vec![])), &d("feature", obj(vec![])))))
}

/// `partLines(names, variant, off)`.
pub fn part_lines(names: &JsVal, variant: &JsVal, off: &JsVal) -> Res<JsVal> {
	Ok(strs(&part_lines_r(&items(names).iter().map(text).collect::<Vec<_>>(), variant, off)?))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("partsUsed", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let result_ = parts_used(&arg0);
			call.done(result_)
		}),
		("partLines", |call: &mut Call| {
			let names: JsVal = call.arg(0);
			let variant: JsVal = call.arg(1);
			let off: JsVal = call.arg(2);
			let result_ = part_lines(&names, &variant, &off);
			call.done(result_)
		}),
	]
}
