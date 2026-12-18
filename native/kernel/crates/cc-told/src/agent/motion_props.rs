//! bin/agent/motion-props.mjs (72 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_props
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
#![allow(unused_variables, clippy::all)]
use crate::studio::attach::same_key;
use crate::studio::scene::jsx::*;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

const PLACE: f64 = 0.01;
const TURN: f64 = 0.5;
fn r2(v: f64) -> f64 {
	round(v * 100.0) / 100.0
}
fn angle(x: f64, y: f64) -> f64 {
	(rem(rem(x - y, 360.0) + 540.0, 360.0) - 180.0).abs()
}
struct Shape {
	base: [f64; 3],
	size: [f64; 3],
	turn: f64,
}
fn shape_of(row: &JsVal) -> Shape {
	Shape {
		base: [fin(row.get("x"), 0.0), fin(row.get("y"), 0.0), fin(row.get("z"), 0.0)],
		size: [fin(row.get("footprint").get("width"), 0.0) * fin(row.get("scaleX"), 1.0), fin(row.get("height"), 0.0) * fin(row.get("scaleY"), 1.0), fin(row.get("footprint").get("depth"), 0.0) * fin(row.get("scaleZ"), 1.0)],
		turn: fin(row.get("rot"), 0.0),
	}
}
fn list(v: &[f64]) -> String {
	format!("[{}]", v.iter().map(|x| ns(r2(*x))).collect::<Vec<_>>().join(", "))
}
fn bx(v: &[f64]) -> String {
	format!("{} m", v.iter().map(|x| ns(r2(*x))).collect::<Vec<_>>().join(" x "))
}
fn place_of(sh: &Shape) -> String {
	format!("{}, base {}{}", bx(&sh.size), list(&sh.base), if r2(sh.turn) != 0.0 { format!(", turn {}°", ns(r2(sh.turn))) } else { String::new() })
}
/// A Map(id -> row) given as rows: the row of an id.
fn row_in<'a>(rows: &'a JsVal, id: &JsVal) -> Option<&'a JsVal> {
	match rows {
		JsVal::Map(m) => m.iter().find(|(k, _)| same_key(k, id)).map(|(_, v)| v),
		JsVal::Obj(_) => Some(rows.get(&js_string(id))).filter(|v| !matches!(v, JsVal::Undef)),
		_ => None,
	}
}
/// `standInLines(made, rows)`.
pub fn stand_in_lines(made: &JsVal, rows: &JsVal) -> Res<JsVal> {
	Ok(a(entries(made).iter().filter_map(|(prop, e)| row_in(rows, e.get("id")).filter(|r| truthy(r)).map(|r| s(format!("{prop} ({}): {}", js_string(e.get("id")), place_of(&shape_of(r)))))).collect()))
}
fn changes(was: &Shape, now: &Shape) -> Vec<String> {
	let mut out = Vec::new();
	if hypot(&(0..3).map(|k| now.base[k] - was.base[k]).collect::<Vec<_>>()) > PLACE {
		out.push(format!("base {} (was {})", list(&now.base), list(&was.base)));
	}
	if angle(now.turn, was.turn) > TURN {
		out.push(format!("turn {}° (was {}°)", ns(r2(now.turn)), ns(r2(was.turn))));
	}
	if now.size.iter().enumerate().any(|(k, v)| (v - was.size[k]).abs() > PLACE) {
		out.push(format!("size {} (was {})", bx(&now.size), bx(&was.size)));
	}
	out
}
fn why_new(plan: &JsVal, prop: &str, now: &JsVal) -> String {
	let lost = plan.get("lost").get(prop);
	let old = plan.get("replaced").get(prop);
	if truthy(old) {
		return format!("it replaces the draft's stand-in {}, {}: the final box needs another kind of object", js_string(old), if row_in(now, old).is_some() { "which could not be removed" } else { "removed" });
	}
	if lost.get("why").str() == Some("gone") {
		return format!("the draft's stand-in {} is no longer in the scene", js_string(lost.get("id")));
	}
	if truthy(lost) {
		return format!("the draft's stand-in {} is {} and stays as it is", js_string(lost.get("id")), js_string(lost.get("why")));
	}
	"the draft did not have it".into()
}
/// `propsSetOf({ props, placed, done, plan, start, at, now })`: start, at, now are Maps (id -> describe row).
pub fn props_set_of(arg0: &JsVal) -> Res<JsVal> {
	let g = |k: &str, d: JsVal| if matches!(arg0.get(k), JsVal::Undef) { d } else { arg0.get(k).clone() };
	let (props, placed, done, plan) = (g("props", a(vec![])), g("placed", o(vec![])), g("done", o(vec![])), arg0.get("plan").clone());
	let empty = JsVal::map(vec![]);
	let (start, at, now) = (g("start", empty.clone()), g("at", empty.clone()), g("now", empty));
	let has = |list: &JsVal, id: &JsVal| arr(list).iter().any(|x| same_key(x, id));
	let mut out: Vec<String> = Vec::new();
	for prop in arr(&props) {
		let pid = js_string(prop.get("id"));
		let id = placed.get(&pid).clone();
		let row = row_in(&now, &id);
		let draft = plan.get("drafted").get(&pid);
		if !truthy(&id) || row.is_none() {
			continue;
		}
		let row = row.unwrap();
		let shape = shape_of(row);
		let starts = if has(done.get("moving"), &id) { "; the motion moves it from there" } else { "" };
		let name = if row.get("name").is_nullish() { pid.clone() } else { js_string(row.get("name")) };
		let ids = js_string(&id);
		let on_bone = arr(done.get("attached")).iter().find(|e| same_key(e.get("id"), &id));
		if let Some(ob) = on_bone {
			let where_ = format!("{}'s {}, which carries it the whole motion", js_string(ob.get("characterId")), js_string(ob.get("bone")));
			let was = row_in(&start, &id).map(|r| r.get("attach").clone()).unwrap_or(U);
			if truthy(draft) {
				out.push(format!("{name} ({ids}), the draft's stand-in of {pid}{}: now attached to {where_}.", if truthy(draft.get("untouched")) { "" } else { ", changed meanwhile and keeping its look" }));
			} else if has(done.get("objectIds"), &id) {
				out.push(format!("{pid} ({ids}): the motion added it as a stand-in, {}, attached to {where_}; {}.", bx(&shape.size), why_new(&plan, &pid, &now)));
			} else if !(truthy(&was) && same_key(was.get("characterId"), ob.get("characterId")) && same_key(or(was.get("bone"), &NULL), ob.get("bone"))) {
				out.push(format!("{name} ({ids}): the motion attached it to {where_}."));
			}
		} else if truthy(draft) && row_in(&at, &id).is_some() {
			let differs = changes(&shape_of(row_in(&at, &id).unwrap()), &shape);
			if !differs.is_empty() {
				out.push(format!("{name} ({ids}), the draft's stand-in of {pid}{}: {}{starts}.", if truthy(draft.get("untouched")) { "" } else { ", changed meanwhile and keeping its look" }, differs.join(", ")));
			}
		} else if row_in(&start, &id).is_some_and(|r| truthy(r.get("attach"))) {
			if has(done.get("moved"), &id) {
				let a0 = row_in(&start, &id).unwrap().get("attach");
				out.push(format!("{name} ({ids}): the motion took it off {}'s {}: {}{starts}.", js_string(a0.get("characterId")), if a0.get("bone").is_nullish() { "root".into() } else { js_string(a0.get("bone")) }, place_of(&shape)));
			}
		} else if has(done.get("moved"), &id) && row_in(&start, &id).is_some() {
			let differs = changes(&shape_of(row_in(&start, &id).unwrap()), &shape);
			if !differs.is_empty() {
				out.push(format!("{name} ({ids}): the motion moved it: {}{starts}.", differs.join(", ")));
			}
		} else if has(done.get("objectIds"), &id) {
			out.push(format!("{pid} ({ids}): the motion added it as a stand-in, {}{starts}; {}.", place_of(&shape), why_new(&plan, &pid, &now)));
		}
	}
	for e in arr(plan.get("remove")) {
		if !truthy(e.get("replaced")) {
			out.push(format!("{} ({}): the final motion does not have this prop; the draft's stand-in {}.", js_string(e.get("prop")), js_string(e.get("id")), if row_in(&now, e.get("id")).is_some() { "could not be removed" } else { "was removed" }));
		}
	}
	for e in arr(plan.get("kept")) {
		if let Some(r) = row_in(&now, e.get("id")) {
			out.push(format!("{} ({}): the final motion does not have the draft's prop {}; it stays as it was changed meanwhile, and the motion does not use it.", if r.get("name").is_nullish() { js_string(e.get("prop")) } else { js_string(r.get("name")) }, js_string(e.get("id")), js_string(e.get("prop"))));
		}
	}
	Ok(if out.is_empty() { NULL } else { strs(&out) })
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("propsSetOf", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let result_ = props_set_of(&arg0);
			call.done(result_)
		}),
		("standInLines", |call: &mut Call| {
			let made: JsVal = call.arg(0);
			let rows: JsVal = call.arg(1);
			let result_ = stand_in_lines(&made, &rows);
			call.done(result_)
		}),
	]
}
