//! src/scenes.js (501 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_scenes
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only createCharacterEntry, the paths an install of a motion reaches.
#![allow(unused_variables, clippy::all)]
use super::scene_form::normalize_character_look;
use super::scene_objects::wrap_angle;
use super::take_source::normalize_take_source_v;
use crate::studio::scene::jsx::*;
use crate::studio::scene::local;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::{Res, Thrown};

const MODELS: [&str; 3] = ["y-bot-tpose", "x-bot-tpose", "proxy-figure"];
const POSTURES: [&str; 3] = ["stand", "sit", "lie"];
const PLACEHOLDER_SUBJECTS: [&str; 3] = ["a young woman in a tan coat", "a man in a dark coat", "a person"];
const POSITION: f64 = 240.0;

/// cloneValue: numbers that are not finite become null, functions and the like null.
fn clone_value(v: &JsVal) -> JsVal {
	match v {
		JsVal::Null | JsVal::Str(_) | JsVal::Bool(_) => v.clone(),
		JsVal::Num(x) => if x.is_finite() { v.clone() } else { NULL },
		JsVal::Arr(x) => a(x.iter().map(clone_value).collect()),
		JsVal::Obj(f) => JsVal::object(f.iter().map(|(k, x)| (k.clone(), clone_value(x))).collect()),
		_ => NULL,
	}
}
fn imported(s_: &JsVal) -> Result<bool, Thrown> {
	// character-rig.js rigPlays: an entry with no rigImport and adaptedRig is no imported character
	if s_.get("rigImport").is_nullish() && s_.get("adaptedRig").is_nullish() {
		return Ok(false);
	}
	Err(thrown("createCharacterEntry: an imported character's rig is not ported (a motion's install reaches the rig figure only)"))
}
fn normalize_layer(layer: &JsVal) -> Result<JsVal, Thrown> {
	let src = if plain(layer) { layer.clone() } else { o(vec![]) };
	let wps = clone_value(src.get("waypoints"));
	let mut seen: Vec<String> = Vec::new();
	let mut items = Vec::new();
	for e in arr(&wps) {
		let source = if plain(e) { e.clone() } else { o(vec![]) };
		match source.get("id").str().filter(|x| !x.is_empty()) {
			Some(id) if !seen.contains(&id.to_string()) => {
				seen.push(id.to_string());
				items.push(Ob::new().spread(&source).with("id", s(id)).done());
			}
			_ => return Err(thrown("createCharacterEntry: a waypoint without an id of its own is not ported (its hashed id)")),
		}
	}
	if !src.get("notes").is_nullish() && !(is_arr(src.get("notes")) && arr(src.get("notes")).is_empty()) {
		return Err(thrown("createCharacterEntry: timeline notes are not ported (a motion's install writes none)"));
	}
	Ok(o(vec![("waypoints", a(items))]))
}
fn normalize_ik_edits(v: &JsVal) -> Result<JsVal, Thrown> {
	if !plain(v) {
		return Ok(NULL);
	}
	let rows = |list: &JsVal, ok: &dyn Fn(&JsVal) -> bool| -> Vec<JsVal> { if is_arr(list) { arr(list).iter().filter(|x| ok(x)).map(clone_value).collect() } else { vec![] } };
	let keys_ = rows(v.get("keys"), &|r| plain(r) && is_fin(r.get("frame")) && plain(r.get("tracks")));
	let pins = rows(v.get("pins"), &|p| plain(p) && p.get("id").str().is_some());
	let res = rows(v.get("pinResiduals"), &|r| is_arr(r) && r.get("0").str().is_some());
	Ok(if !keys_.is_empty() || !pins.is_empty() { o(vec![("keys", a(keys_)), ("pins", a(pins)), ("pinResiduals", a(res))]) } else { NULL })
}
/// createCharacterEntry(source, index).
pub fn create_character_entry_v(source: &JsVal, index: usize) -> Result<JsVal, Thrown> {
	let s_ = if plain(source) { source.clone() } else { o(vec![]) };
	let model = s_.get("model");
	let is_imp = imported(&s_)?;
	let model_v = if model.str().is_some_and(|m| MODELS.contains(&m)) || is_imp { model.clone() } else { s("y-bot-tpose") };
	let clampc = |v: f64, lo: f64, hi: f64| max2(lo, min2(hi, v));
	let (min, max) = local::scale_room(0.2, 3.0, model, local::launched().as_deref());
	let sc = s_.get("scale");
	let scale = if is_fin(sc) && sc.num().unwrap() > 0.0 { max2(min, min2(max, sc.num().unwrap())) } else { 1.0 };
	let tint = s_.get("tint").str().filter(|t| t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit()));
	let subject = s_.get("subject").str().filter(|t| !PLACEHOLDER_SUBJECTS.contains(t));
	let mut ob = Ob::new()
		.with("id", if s_.get("id").str().is_some_and(|x| !x.is_empty()) { s_.get("id").clone() } else { s(format!("char-{}", index + 1)) })
		.with("model", model_v)
		.with("posture", if s_.get("posture").str().is_some_and(|p| POSTURES.contains(&p)) { s_.get("posture").clone() } else { s("stand") })
		.with("x", n(clampc(fin(s_.get("x"), 0.0), -POSITION, POSITION)))
		.with("y", n(clampc(fin(s_.get("y"), 0.0), 0.0, POSITION)))
		.with("z", n(clampc(fin(s_.get("z"), 0.0), -POSITION, POSITION)))
		.with("rot", n(wrap_angle(fin(s_.get("rot"), 0.0))))
		.with("hidden", b(s_.get("hidden").bool() == Some(true)))
		.with("parent", if s_.get("parent").str().is_some_and(|p| !p.is_empty()) { s_.get("parent").clone() } else { NULL })
		.with("tint", tint.map(s).unwrap_or(NULL))
		.with("pose", if plain(s_.get("pose")) { clone_value(s_.get("pose")) } else { NULL })
		.with("identityImage", if s_.get("identityImage").str().is_some_and(|t| t.starts_with("data:image/")) { s_.get("identityImage").clone() } else { NULL })
		.with("scale", n(scale))
		.with("subject", s(subject.unwrap_or("")))
		.with("layer", normalize_layer(s_.get("layer"))?)
		.with("ikEdits", normalize_ik_edits(s_.get("ikEdits"))?)
		.with("motionTake", normalize_take_source_v(s_.get("motionTake"))?);
	if model.str() == Some("x-bot-tpose") && !is_imp && has(&s_, "look") {
		ob.set("look", normalize_character_look(s_.get("look")));
	}
	Ok(ob.done())
}
/// `createCharacterEntry(source = null, index = 0)`.
pub fn create_character_entry(source: &JsVal, index: &JsVal) -> Res<JsVal> {
	create_character_entry_v(source, or_n(index, 0.0) as usize)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("createCharacterEntry", |call: &mut Call| {
		let source: JsVal = call.arg(0);
		let index: JsVal = call.arg(1);
		let result_ = create_character_entry(&source, &index);
		call.done(result_)
	})]
}
