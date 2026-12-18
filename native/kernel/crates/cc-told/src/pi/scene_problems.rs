//! src/lowvis/pi/scene-problems.mjs (52 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_scene_problems
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use crate::pi::prompt::{BODY_SCALE_MAX, BODY_SCALE_MIN};
use cc_motion::m::line::line_problems;
use cc_motion::m::parts::check_parts;

const MAX_FRAMES: f64 = 1440.0;
fn plain(v: &JsVal) -> bool {
	matches!(v, JsVal::Obj(_))
}
fn tint_ok(v: &JsVal) -> bool {
	let t = text(v);
	let b = t.as_bytes();
	b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}
/// problems(scene, spec, { turn, body, hollow, parts }).
pub fn problems_r(scene: &JsVal, spec: &JsVal, turn: bool, body: bool, hollow: bool, parts: bool) -> Vec<String> {
	let mut out: Vec<String> = Vec::new();
	if !plain(scene) {
		return vec!["scene: missing. Send scene: { frames, characters: [{ id, at: [x, z], heading }], props: [...] }".into()];
	}
	if !plain(spec) {
		return vec!["spec: missing. Send spec: { <characterId>: [[frame, verb, options], ...] }".into()];
	}
	let frames = get(scene, "frames");
	if !is_int(&frames) || num(&frames) < 2.0 || num(&frames) > MAX_FRAMES {
		out.push(format!("scene.frames: want a whole number from 2 to {}, got {}", ns(MAX_FRAMES), json(&frames)));
	}
	let pair = |v: &JsVal, nn: usize| matches!(v, JsVal::Arr(a) if a.len() == nn && a.iter().all(is_finite));
	let mut ids: Vec<String> = Vec::new();
	let chars = get(scene, "characters");
	if !matches!(&chars, JsVal::Arr(a) if !a.is_empty()) {
		out.push("scene.characters: want at least one { id, at: [x, z], heading }".into());
	}
	for (kind, list) in [("characters", chars.clone()), ("props", or(&get(scene, "props"), arr(vec![])))] {
		let JsVal::Arr(list) = list else {
			out.push(format!("scene.{kind}: want a list"));
			continue;
		};
		for (i, e) in list.iter().enumerate() {
			let where_ = format!("scene.{kind}[{i}]");
			let id = get(e, "id");
			let ids_ = match &id {
				JsVal::Str(t) if !t.is_empty() && plain(e) => t.clone(),
				_ => {
					out.push(format!("{where_}: want an object with a text id"));
					continue;
				}
			};
			if ids.contains(&ids_) || ids_ == "demo" {
				out.push(format!("{where_}: id \"{ids_}\" is taken"));
			}
			if !ids.contains(&ids_) {
				ids.push(ids_.clone());
			}
			if kind == "characters" {
				if !pair(&get(e, "at"), 2) {
					out.push(format!("{where_}.at: want [x, z], got {}", json(&get(e, "at"))));
				}
				if !is_finite(&get(e, "heading")) {
					out.push(format!("{where_}.heading: want degrees, got {}", json(&get(e, "heading"))));
				}
				let sc = get(e, "scale");
				if body && sc != JsVal::Undef && !(is_finite(&sc) && num(&sc) >= BODY_SCALE_MIN && num(&sc) <= BODY_SCALE_MAX) {
					out.push(format!("{where_}.scale: want a number from {} to {}, got {}", ns(BODY_SCALE_MIN), ns(BODY_SCALE_MAX), json(&sc)));
				}
				let tint = get(e, "tint");
				if body && tint != JsVal::Undef && !tint_ok(&tint) {
					out.push(format!("{where_}.tint: want \"#rrggbb\", got {}", json(&tint)));
				}
			} else if !get(e, "line").is_nullish() {
				out.extend(line_problems(e, &where_));
			} else {
				let size = get(e, "size");
				if !pair(&size, 3) || items(&size).iter().any(|v| num(v) <= 0.0) {
					out.push(format!("{where_}.size: want [w, h, d] over 0, got {}", json(&size)));
				}
				if !pair(&get(e, "at"), 3) {
					out.push(format!("{where_}.at: want the centre [x, y, z], got {}", json(&get(e, "at"))));
				}
				let tr = get(e, "turn");
				if tr != JsVal::Undef && !turn && !same(&tr, &n(0.0)) {
					out.push(format!("{where_}.turn: a prop stands square to the axes here; give the box around it with turn left out"));
				} else if tr != JsVal::Undef && !is_finite(&tr) {
					out.push(format!("{where_}.turn: want degrees about Y, got {}", json(&tr)));
				}
				let hl = get(e, "hollow");
				if hollow && hl != JsVal::Undef && !matches!(hl, JsVal::Bool(_)) {
					out.push(format!("{where_}.hollow: want true or false, got {}", json(&hl)));
				}
				let mass = get(e, "mass");
				if mass != JsVal::Undef && !(is_finite(&mass) && num(&mass) >= 0.0) {
					out.push(format!("{where_}.mass: want kilograms, 0 or more, got {}", json(&mass)));
				}
				let pp = get(e, "parts");
				if parts && pp != JsVal::Undef {
					if let Err(e) = check_parts(&pp, &where_) {
						out.push(match e {
							Thrown::Refusal(m) | Thrown::Other(m) => m,
						});
					}
				}
			}
		}
	}
	for (key, acts) in entries(spec) {
		if key == "demo" {
			continue;
		}
		if !ids.contains(&key) {
			out.push(format!("spec.{key}: no character or prop has this id (scene ids: {})", ids.join(", ")));
			continue;
		}
		let JsVal::Arr(list) = acts else {
			out.push(format!("spec.{key}: want a list of [frame, verb, options]"));
			continue;
		};
		for (i, a) in list.iter().enumerate() {
			let where_ = format!("spec.{key}[{i}] = {}", json(a));
			let a2 = jsv::at(a, 2);
			if !matches!(a, JsVal::Arr(_)) || !is_int(&jsv::at(a, 0)) || !matches!(jsv::at(a, 1), JsVal::Str(_)) || (a2 != JsVal::Undef && !plain(&a2)) {
				out.push(format!("{where_}: want [frame, verb, options]"));
			} else if num(&jsv::at(a, 0)) < 0.0 || num(&jsv::at(a, 0)) >= num(&frames) {
				out.push(format!("{where_}: frame {} is outside 0..{}", text(&jsv::at(a, 0)), ns(num(&frames) - 1.0)));
			}
		}
	}
	out
}

/// `problems(scene, spec, { turn = false, body = false, hollow = false, parts = false } = {})`.
pub fn problems(scene: &JsVal, spec: &JsVal, arg2: &JsVal) -> Res<JsVal> {
	Ok(strs(&problems_r(scene, spec, truthy(&get(arg2, "turn")), truthy(&get(arg2, "body")), truthy(&get(arg2, "hollow")), truthy(&get(arg2, "parts")))))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("problems", |call: &mut Call| {
			let scene: JsVal = call.arg(0);
			let spec: JsVal = call.arg(1);
			let arg2: JsVal = call.arg(2);
			let result_ = problems(&scene, &spec, &arg2);
			call.done(result_)
		}),
	]
}
