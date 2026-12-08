//! src/lowvis/pi/edit.mjs (75 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_edit
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;

const FIELDS: [&str; 14] = ["id", "at", "heading", "scale", "tint", "size", "turn", "moves", "mass", "shape", "hollow", "line", "parts", "kind"];
fn plain(v: &JsVal) -> bool {
	matches!(v, JsVal::Obj(_))
}
fn err(t: String) -> JsVal {
	obj(vec![("error", s(t))])
}
/// sceneEntry(scene, id, fields) -> Ok((scene, said)) | Err(error).
fn scene_entry(scene: &JsVal, id: &str, fields: &JsVal) -> Result<(JsVal, String), String> {
	let has = |k: &str| items(&get(scene, k)).iter().any(|e| same(&get(e, "id"), &s(id)));
	let kind = ["characters", "props"].into_iter().find(|k| has(k));
	let mut out = spread(scene, vec![]);
	if *fields == JsVal::Null {
		let Some(kind) = kind else { return Err(format!("edit.{id}: null takes an id out of the scene, and the scene has no {id}")) };
		jsv::set(&mut out, kind, arr(items(&get(scene, kind)).into_iter().filter(|e| !same(&get(e, "id"), &s(id))).collect()));
		return Ok((out, format!("{id} taken out")));
	}
	let set = |e: &JsVal| {
		let mut next = spread(e, vec![]);
		for (k, v) in entries(fields) {
			if k != "id" {
				if v == JsVal::Null {
					jsv::del(&mut next, &k);
				} else {
					jsv::set(&mut next, &k, v);
				}
			}
		}
		next
	};
	if let Some(kind) = kind {
		jsv::set(&mut out, kind, arr(items(&get(scene, kind)).iter().map(|e| if same(&get(e, "id"), &s(id)) { set(e) } else { e.clone() }).collect()));
		let named: Vec<String> = keys(fields).into_iter().filter(|k| k != "id").collect();
		return Ok((out, format!("{id} {}", if named.is_empty() { "unchanged".to_string() } else { named.join(", ") })));
	}
	let into = if get(fields, "heading") != JsVal::Undef { "characters" } else { "props" };
	let mut list = items(&get(scene, into));
	list.push(set(&obj(vec![("id", s(id))])));
	jsv::set(&mut out, into, arr(list));
	Ok((out, format!("{id} added")))
}

/// `applyEdit(spec, edit, scene = null)`.
pub fn apply_edit(spec: &JsVal, edit: &JsVal, scene: &JsVal) -> Res<JsVal> {
	let scene = if *scene == JsVal::Undef { JsVal::Null } else { scene.clone() };
	if !plain(edit) {
		return Ok(err(format!("edit: want {{ <id>: [[frame, verb, options], ...] }}, got {}", json(edit))));
	}
	let all = entries(edit);
	let acting = all.iter().any(|(_, v)| matches!(v, JsVal::Arr(_)));
	let scenic: Vec<(String, JsVal)> = all.iter().filter(|(_, v)| !matches!(v, JsVal::Arr(_))).cloned().collect();
	if !plain(spec) && (!spec.is_nullish() || (acting && !plain(&scene)) || (!acting && scenic.is_empty())) {
		return Ok(err("edit: there is no spec yet. Send spec first".into()));
	}
	if !scenic.is_empty() && !plain(&scene) {
		return Ok(err("edit: there is no scene yet. Send scene first".into()));
	}
	let mut out = if plain(spec) { spec.clone() } else { obj(vec![]) };
	let mut place = scene.clone();
	let (mut replaced, mut added, mut removed) = (0.0, 0.0, 0.0);
	let mut changed: Vec<String> = Vec::new();
	for (id, value) in &scenic {
		if id == "frames" && matches!(value, JsVal::Num(_)) {
			place = spread(&place, vec![("frames", value.clone())]);
			changed.push(format!("frames {}", text(value)));
			continue;
		}
		if *value != JsVal::Null && !plain(value) {
			return Ok(err(format!("edit.{id}: want a list of [frame, verb, options], an object of scene fields, or null, got {}", json(value))));
		}
		let odd: Vec<String> = keys(value).into_iter().filter(|k| !FIELDS.contains(&k.as_str())).collect();
		if !odd.is_empty() {
			return Ok(err(format!("edit.{id}: {} {} of a scene entry (fields: {})", odd.join(", "), if odd.len() == 1 { "is no field" } else { "are no fields" }, FIELDS.join(", "))));
		}
		match scene_entry(&place, id, value) {
			Err(e) => return Ok(err(e)),
			Ok((p, said)) => {
				place = p;
				changed.push(said);
			}
		}
		if *value == JsVal::Null && truthy(&get(&out, id)) {
			if let JsVal::Arr(a) = get(&out, id) {
				removed += a.len() as f64;
			}
			jsv::del(&mut out, id);
		}
	}
	for (id, list_v) in &all {
		let JsVal::Arr(edits) = list_v else { continue };
		// the list as (index in the spec's list before this edit, action): identity of the actions named
		let orig: Vec<JsVal> = match get(&out, id) {
			JsVal::Arr(a) => a.to_vec(),
			_ => Vec::new(),
		};
		let mut list: Vec<(Option<usize>, JsVal)> = orig.iter().cloned().enumerate().map(|(i, a)| (Some(i), a)).collect();
		let mut taken: Vec<(String, usize)> = Vec::new();
		let mut gone: Vec<usize> = Vec::new();
		for e in edits.iter() {
			let ok = match e {
				JsVal::Arr(x) => x.len() >= 2 && x.len() <= 3 && is_int(&x[0]) && matches!(x[1], JsVal::Str(_)) && (x.len() != 3 || x[2] == JsVal::Null || plain(&x[2])),
				_ => false,
			};
			if !ok {
				return Ok(err(format!("edit.{id}: want [frame, verb, options] (options an object, or null to remove), got {}", json(e))));
			}
			let (e0, e1) = (jsv::at(e, 0), jsv::at(e, 1));
			let key = format!("{}\u{0}{}", text(&e0), text(&e1));
			let nth = taken.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).unwrap_or(0);
			match taken.iter_mut().find(|(k, _)| *k == key) {
				Some(t) => t.1 = nth + 1,
				None => taken.push((key, nth + 1)),
			}
			let such: Vec<usize> = orig.iter().enumerate().filter(|(_, a)| matches!(a, JsVal::Arr(_)) && same(&jsv::at(a, 0), &e0) && same(&jsv::at(a, 1), &e1)).map(|(i, _)| i).collect();
			let target = such.get(nth).copied();
			if jsv::at(e, 2) == JsVal::Null && jsv::len(e) == 3 {
				let Some(t) = target else {
					return Ok(err(format!("edit.{id}: {} removes an action that is not there: {id} has {} action{} at frame {} with verb \"{}\"", json(e), if such.is_empty() { "no".to_string() } else { format!("only {}", such.len()) }, if such.len() == 1 { "" } else { "s" }, text(&e0), text(&e1))));
				};
				gone.push(t);
				removed += 1.0;
			} else if let Some(t) = target {
				let pos = list.iter().position(|(o, _)| *o == Some(t));
				match pos {
					Some(p) => list[p] = (None, e.clone()),
					None => list.push((None, e.clone())),
				}
				replaced += 1.0;
			} else {
				list.push((None, e.clone()));
				added += 1.0;
			}
		}
		let left: Vec<JsVal> = list.into_iter().filter(|(o, _)| !o.is_some_and(|i| gone.contains(&i))).map(|(_, a)| a).collect();
		if !left.is_empty() {
			jsv::set(&mut out, id, arr(left));
		} else {
			jsv::del(&mut out, id);
		}
	}
	if !acting && !plain(spec) {
		out = spec.clone();
	}
	let count: usize = entries(&or(&out, obj(vec![]))).iter().map(|(_, a)| if let JsVal::Arr(x) = a { x.len() } else { 0 }).sum();
	let actions = if acting || removed != 0.0 || changed.is_empty() { format!("{} replaced, {} added, {} removed; ", ns(replaced), ns(added), ns(removed)) } else { String::new() };
	let did = {
		let mut d = vec![("replaced", n(replaced)), ("added", n(added)), ("removed", n(removed))];
		if !changed.is_empty() {
			d.push(("scene", n(changed.len() as f64)));
		}
		obj(d)
	};
	let said = format!("edit: {actions}{}{}", if changed.is_empty() { String::new() } else { format!("scene: {}; ", changed.join("; ")) }, if plain(&out) { format!("the spec now has {count} actions") } else { "no spec yet".to_string() });
	Ok(obj(vec![("spec", out), ("scene", place), ("did", did), ("said", s(said))]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("applyEdit", |call: &mut Call| {
			let spec: JsVal = call.arg(0);
			let edit: JsVal = call.arg(1);
			let scene: JsVal = call.arg(2);
			let result_ = apply_edit(&spec, &edit, &scene);
			call.done(result_)
		}),
	]
}
