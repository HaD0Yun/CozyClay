//! bin/agent/motion-kept.mjs (72 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_kept
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
#![allow(unused_variables, clippy::all)]
use crate::studio::attach::same_key;
use crate::studio::scene::jsx::*;
use crate::studio::scene::word_of;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// keptTakes(read) -> { kept: { <Studio character id>: entry }, bare: [ids] }.
pub fn kept_takes_v(read: &JsVal) -> JsVal {
	let document = read.get("document");
	let open = arr(document.get("scenes")).iter().find(|sc| same_key(sc.get("id"), document.get("activeSceneId"))).cloned().unwrap_or(U);
	let mut kept = Ob::new();
	let mut bare: Vec<JsVal> = Vec::new();
	let mut made: Vec<(String, Ob)> = Vec::new();
	let fb = open.get("stage").get("figureBody");
	let body = if is_fin(fb) && fb.num().unwrap() > 0.0 { fb.num().unwrap() } else { 1.0 };
	for row in arr(open.get("stage").get("characters")) {
		let Some(rid) = row.get("id").str() else { continue };
		if !plain(row.get("motionTake")) {
			continue;
		}
		let entry = row.get("motionTake").get("spec").get("lowvis");
		let raw = row.get("motionTake").get("spec").get("raw");
		let size = if truthy(raw) { or(raw.get("scale"), &n(1.0)).clone() } else { NULL };
		if !(plain(entry) && entry.get("name").str().is_some() && plain(entry.get("scene")) && is_arr(entry.get("scene").get("characters")) && plain(entry.get("spec"))) {
			bare.push(s(rid));
			continue;
		}
		kept.set(rid, entry.clone());
		let told = word_of(rid.strip_prefix("lowvis-").unwrap_or(rid));
		let chars = arr(entry.get("scene").get("characters"));
		let as_ = if !entry.get("as").is_nullish() {
			entry.get("as").clone()
		} else {
			let c = if chars.len() == 1 { Some(&chars[0]) } else { chars.iter().find(|c| js_string(c.get("id")) == told) };
			c.map(|c| c.get("id").clone()).unwrap_or(U)
		};
		if is_fin(&size) && !matches!(as_, JsVal::Undef) {
			let name = js_string(entry.get("name"));
			let i = match made.iter().position(|(k, _)| *k == name) { Some(i) => i, None => { made.push((name, Ob::new())); made.len() - 1 } };
			made[i].1.set(&js_string(&as_), n(round(size.num().unwrap() / body * 1e6) / 1e6));
		}
	}
	let mut kept = kept.done();
	for (id, entry) in entries(&kept.clone()) {
		let name = js_string(entry.get("name"));
		let sizes = made.iter().find(|(k, _)| *k == name).map(|(_, o)| o.clone().done()).unwrap_or_else(|| o(vec![]));
		let differs = |c: &JsVal| { let v = sizes.get(&js_string(c.get("id"))); !matches!(v, JsVal::Undef) && (to_number(v) - or_n(c.get("scale"), 1.0)).abs() > 1e-6 };
		let chars = arr(entry.get("scene").get("characters"));
		if chars.iter().any(|c| differs(c)) {
			let scene = Ob::new().spread(entry.get("scene")).with("characters", a(chars.iter().map(|c| if differs(c) { Ob::new().spread(c).with("scale", sizes.get(&js_string(c.get("id"))).clone()).done() } else { c.clone() }).collect())).done();
			set(&mut kept, &id, Ob::new().spread(&entry).with("scene", scene).done());
		}
	}
	o(vec![("kept", kept), ("bare", a(bare))])
}
/// `keptTakes(read)`.
pub fn kept_takes(read: &JsVal) -> Res<JsVal> {
	Ok(kept_takes_v(read))
}
/// playingMotions(kept, ids): [{ ...entry, cast }] the latest first.
pub fn playing_motions_v(kept: &JsVal, ids: &JsVal) -> Vec<JsVal> {
	let mut by_name: Vec<(String, JsVal, Vec<JsVal>)> = Vec::new();
	for (studio_id, entry) in entries(kept) {
		let name = js_string(entry.get("name"));
		match by_name.iter_mut().find(|(k, _, _)| *k == name) {
			Some(m) => m.2.push(s(studio_id)),
			None => by_name.push((name, entry.clone(), vec![s(studio_id)])),
		}
	}
	let mut list: Vec<(String, JsVal)> = by_name
		.into_iter()
		.filter(|(name, m, _)| {
			let chars = arr(m.get("scene").get("characters"));
			chars.iter().any(|c| truthy(ids.get(&js_string(c.get("id"))))) && chars.iter().all(|c| { let id = ids.get(&js_string(c.get("id"))); !truthy(id) || js_string(kept.get(&js_string(id)).get("name")) == *name && !kept.get(&js_string(id)).get("name").is_nullish() })
		})
		.map(|(name, m, cast)| (name, Ob::new().spread(&m).with("cast", a(cast)).done()))
		.collect();
	list.sort_by(|x, y| y.0.cmp(&x.0));
	list.into_iter().map(|(_, m)| m).collect()
}
/// `playingMotions(kept, ids)`.
pub fn playing_motions(kept: &JsVal, ids: &JsVal) -> Res<JsVal> {
	Ok(a(playing_motions_v(kept, ids)))
}
/// keptMotion(kept, ids, prefer).
pub fn kept_motion_v(kept: &JsVal, ids: &JsVal, prefer: &JsVal) -> JsVal {
	let whole = playing_motions_v(kept, ids);
	whole.iter().find(|m| same_key(m.get("name"), prefer)).or(whole.first()).cloned().unwrap_or(NULL)
}
/// `keptMotion(kept, ids, prefer = null)`.
pub fn kept_motion(kept: &JsVal, ids: &JsVal, prefer: &JsVal) -> Res<JsVal> {
	Ok(kept_motion_v(kept, ids, if matches!(prefer, JsVal::Undef) { &NULL } else { prefer }))
}
/// attachedBefore({ kept, bare }).
pub fn attached_before_v(arg0: &JsVal) -> JsVal {
	let kept = if arg0.get("kept").is_nullish() { o(vec![]) } else { arg0.get("kept").clone() };
	let mut objects = Ob::new();
	let mut older: Vec<JsVal> = arr(arg0.get("bare")).to_vec();
	for (cid, entry) in entries(&kept) {
		if !is_arr(entry.get("attached")) {
			older.push(s(cid));
			continue;
		}
		for row in arr(entry.get("attached")) {
			if let Some(id) = row.get("id").str() {
				if is_arr(row.get("at")) && is_arr(row.get("quat")) {
					objects.set(id, o(vec![("characterId", s(cid.clone())), ("bone", row.get("bone").clone()), ("at", row.get("at").clone()), ("quat", row.get("quat").clone())]));
				}
			}
		}
	}
	o(vec![("objects", objects.done()), ("older", a(older))])
}
/// `attachedBefore({ kept = {}, bare = [] } = {})`.
pub fn attached_before(arg0: &JsVal) -> Res<JsVal> {
	Ok(attached_before_v(arg0))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("keptTakes", |call: &mut Call| {
			let read: JsVal = call.arg(0);
			let result_ = kept_takes(&read);
			call.done(result_)
		}),
		("keptMotion", |call: &mut Call| {
			let kept: JsVal = call.arg(0);
			let ids: JsVal = call.arg(1);
			let prefer: JsVal = call.arg(2);
			let result_ = kept_motion(&kept, &ids, &prefer);
			call.done(result_)
		}),
		("attachedBefore", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let result_ = attached_before(&arg0);
			call.done(result_)
		}),
		("playingMotions", |call: &mut Call| {
			let kept: JsVal = call.arg(0);
			let ids: JsVal = call.arg(1);
			let result_ = playing_motions(&kept, &ids);
			call.done(result_)
		}),
	]
}
