//! bin/agent/motion-leftovers.mjs (66 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_leftovers
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Async in the JS (no trace; checked by the whole oracle): oldStandIns.
#![allow(unused_variables, clippy::all)]
use super::motion_kept::kept_takes_v;
use crate::studio::attach::same_key;
use crate::studio::scene::jsx::*;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use std::cell::RefCell;
use std::collections::HashMap;

const GREY_BOX: &str = "#c2c6c8";
thread_local! {
	/// `${scene} ${id}` -> the record an install left a stand-in it placed with (the module's Map: process-wide state).
	static LEFT: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}
/// recordOf(row): JSON of the row's fields but tops and parts, by key.
fn record_of(row: &JsVal) -> String {
	let mut ks: Vec<String> = keys(row).into_iter().filter(|k| k != "tops" && k != "parts").collect();
	ks.sort_by(|x, y| x.encode_utf16().cmp(y.encode_utf16()));
	stringify(&a(ks.iter().map(|k| a(vec![s(k.clone()), row.get(k).clone()])).collect()))
}
/// plainStandIn(row).
pub fn plain_stand_in_v(row: &JsVal) -> bool {
	let made = row.get("made");
	if !truthy(made.get("motion")) || truthy(row.get("note")) || truthy(row.get("parent")) || truthy(row.get("attach")) || truthy(row.get("hidden")) || js_string(row.get("name")) != (if made.get("prop").is_nullish() { String::new() } else { js_string(made.get("prop")) }) {
		return false;
	}
	if row.get("color").str() != Some(GREY_BOX) {
		return false;
	}
	if row.get("renderer").str() == Some("sculpt") {
		let parts = row.get("recipe").get("parts");
		let p0 = parts.get("0");
		let rotation = if p0.get("rotation").is_nullish() { vec![] } else { arr(p0.get("rotation")).to_vec() };
		return ["scaleX", "scaleY", "scaleZ"].iter().all(|k| row.get(k).num() == Some(1.0))
			&& is_arr(parts)
			&& arr(parts).len() == 1
			&& p0.get("id").str() == Some("box")
			&& p0.get("shape").str() == Some("box")
			&& !truthy(p0.get("roundness"))
			&& rotation.iter().all(|v| v.num() == Some(0.0))
			&& (if p0.get("color").is_nullish() { Some(GREY_BOX) } else { p0.get("color").str() }) == Some(GREY_BOX)
			&& keys(p0).iter().all(|k| ["id", "shape", "size", "position", "rotation", "color", "roundness"].contains(&k.as_str()));
	}
	matches!(row.get("renderer").str(), Some("cube") | Some("sphere")) && !truthy(row.get("recipe"))
}
/// `plainStandIn(row)`.
pub fn plain_stand_in(row: &JsVal) -> Res<JsVal> {
	Ok(b(plain_stand_in_v(row)))
}
/// rememberLeft(scene, rows, ids).
pub fn remember_left_v(scene: &str, rows: &JsVal, ids: &dyn Fn(&JsVal) -> bool) {
	for row in arr(rows) {
		if truthy(row.get("made").get("motion")) && ids(row.get("id")) {
			LEFT.with(|l| l.borrow_mut().insert(format!("{scene} {}", js_string(row.get("id"))), record_of(row)));
		}
	}
}
/// `rememberLeft(scene, rows, ids)`.
pub fn remember_left(scene: &JsVal, rows: &JsVal, ids: &JsVal) -> Res<JsVal> {
	remember_left_v(&js_string(scene), rows, &|id| arr(ids).iter().any(|x| same_key(x, id)));
	Ok(U)
}
/// leftoversOf(objects, { name, playing, used, scene }) -> (remove, kept).
pub fn leftovers_of_v(objects: &JsVal, name: &JsVal, playing: &[JsVal], used: &dyn Fn(&JsVal) -> bool, scene: &str) -> (Vec<JsVal>, Vec<JsVal>) {
	let (mut remove, mut kept) = (Vec::new(), Vec::new());
	for row in arr(objects) {
		let motion = row.get("made").get("motion");
		if !truthy(motion) || same_key(motion, name) || playing.iter().any(|p| same_key(p, motion)) || used(row.get("id")) {
			continue;
		}
		let same = LEFT.with(|l| l.borrow().get(&format!("{scene} {}", js_string(row.get("id")))).cloned()) == Some(record_of(row));
		if plain_stand_in_v(row) && same { remove.push(row.get("id").clone()) } else { kept.push(row.get("id").clone()) }
	}
	(remove, kept)
}
/// `leftoversOf(objects, { name, playing, used, scene })`.
pub fn leftovers_of(objects: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	let used = arr(arg1.get("used")).to_vec();
	let (remove, kept) = leftovers_of_v(objects, arg1.get("name"), arr(arg1.get("playing")), &|id| used.iter().any(|x| same_key(x, id)), &js_string(arg1.get("scene")));
	Ok(o(vec![("remove", a(remove)), ("kept", a(kept))]))
}
/// oldStandIns({ now, run, name, done, scene }) (run: the editor's action runner; Some(receipt) or None when refused).
pub fn old_stand_ins_v(now: &JsVal, run: &mut dyn FnMut(&str, JsVal) -> Option<JsVal>, name: &JsVal, done: &JsVal, scene: &str) -> JsVal {
	let playing: Vec<JsVal> = entries(kept_takes_v(now).get("kept")).iter().map(|(_, e)| e.get("name").clone()).collect();
	let mut used: Vec<JsVal> = Vec::new();
	let mut add = |v: &JsVal| if !used.iter().any(|x| same_key(x, v)) { used.push(v.clone()) };
	for (_, v) in entries(done.get("placed")) {
		add(&v);
	}
	for (_, v) in entries(done.get("lines")) {
		for x in arr(&v) {
			add(x);
		}
	}
	for x in arr(done.get("moving")) {
		add(x);
	}
	for x in arr(done.get("objectIds")) {
		add(x);
	}
	let (remove, kept) = leftovers_of_v(now.get("objects"), name, &playing, &|id| used.iter().any(|x| same_key(x, id)), scene);
	let removed: Vec<JsVal> = if !remove.is_empty() && run("object.remove", o(vec![("ids", a(remove.clone()))])).is_some_and(|r| truthy(&r)) { remove.clone() } else { vec![] };
	remember_left_v(scene, now.get("objects"), &|id| used.iter().any(|x| same_key(x, id)));
	let mut stays = kept;
	stays.extend(remove.iter().filter(|id| !removed.iter().any(|r| same_key(r, id))).cloned());
	if removed.is_empty() && stays.is_empty() {
		return NULL;
	}
	let mut ob = Ob::new();
	if !removed.is_empty() {
		ob.set("removed", a(removed));
	}
	if !stays.is_empty() {
		ob.set("kept", a(stays));
	}
	ob.done()
}
/// `oldStandIns({ now, run, name, done, scene })` (async in the JS; run is a function: called from Rust through old_stand_ins_v).
pub fn old_stand_ins(arg0: &JsVal) -> Res<JsVal> {
	Err(thrown("oldStandIns takes run as a Rust function: call old_stand_ins_v"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("plainStandIn", |call: &mut Call| {
			let row: JsVal = call.arg(0);
			let result_ = plain_stand_in(&row);
			call.done(result_)
		}),
		("rememberLeft", |call: &mut Call| {
			let scene: JsVal = call.arg(0);
			let rows: JsVal = call.arg(1);
			let ids: JsVal = call.arg(2);
			let result_ = remember_left(&scene, &rows, &ids);
			call.done(result_)
		}),
		("leftoversOf", |call: &mut Call| {
			let objects: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = leftovers_of(&objects, &arg1);
			call.done(result_)
		}),
	]
}
