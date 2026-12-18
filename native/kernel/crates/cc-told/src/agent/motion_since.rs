//! bin/agent/motion-since.mjs (55 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_since
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
#![allow(unused_variables, clippy::all)]
use crate::studio::attach::same_key;
use crate::studio::scene::jsx::*;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

const NEAR: f64 = 0.006;
/// near(a, b, by): arrays of one length, each within by.
pub fn near(x: &JsVal, y: &JsVal, by: f64) -> bool {
	is_arr(x) && is_arr(y) && arr(x).len() == arr(y).len() && arr(x).iter().zip(arr(y)).all(|(p, q)| (to_number(p) - to_number(q)).abs() <= by)
}

/// `notGivenOf(left)`.
pub fn not_given_of(left: &JsVal) -> Res<JsVal> {
	Ok(if !arr(left).is_empty() {
		o(vec![("notGiven", s(format!("{} of the scene's objects went to the motion writer by id only, not whole (the start's held lists the ones it has); a request that names one, by its id or name, gives it whole.", arr(left).len())))])
	} else {
		o(vec![])
	})
}
/// madeBeside(left, placed).
pub fn made_beside_of(left: &JsVal, placed: &JsVal) -> String {
	let twice: Vec<&JsVal> = arr(left).iter().filter(|x| { let p = placed.get(&js_string(x.get("id"))); truthy(p) && !same_key(p, x.get("studio")) }).collect();
	if twice.is_empty() {
		return String::new();
	}
	format!(
		" The motion writer made its own {}: new, beside {} of the Studio, which it was not given.",
		twice.iter().map(|x| format!("{} ({})", js_string(x.get("id")), js_string(placed.get(&js_string(x.get("id")))))).collect::<Vec<_>>().join(", "),
		twice.iter().map(|x| js_string(x.get("studio"))).collect::<Vec<_>>().join(", ")
	)
}
/// `madeBeside(left, placed)`.
pub fn made_beside(left: &JsVal, placed: &JsVal) -> Res<JsVal> {
	Ok(s(made_beside_of(left, placed)))
}
fn lower(v: &JsVal) -> String {
	if v.is_nullish() { String::new() } else { js_string(v).to_lowercase() }
}
/// heldOf(entry, studio) -> { held, since }.
pub fn held_of_v(entry: &JsVal, studio: &JsVal) -> JsVal {
	let sc = studio.get("scene");
	let now = |id: &JsVal| arr(sc.get("props")).iter().rev().find(|p| same_key(p.get("id"), id)).cloned();
	let cast = |id: &JsVal| arr(sc.get("characters")).iter().rev().find(|c| same_key(c.get("id"), id)).cloned();
	let on_bone: Vec<JsVal> = arr(sc.get("attached")).iter().map(|x| x.get("id").clone()).collect();
	let (mut moved, mut resized, mut turned, mut gone, mut left, mut bodies, mut characters, mut props): (Vec<String>, Vec<String>, Vec<String>, Vec<String>, Vec<String>, Vec<String>, Vec<JsVal>, Vec<JsVal>) = Default::default();
	let es = entry.get("scene");
	for c in arr(es.get("characters")) {
		let Some(nw) = cast(c.get("id")) else {
			left.push(js_string(c.get("id")));
			continue;
		};
		let scale = (or_n(c.get("scale"), 1.0) - or_n(nw.get("scale"), 1.0)).abs() > 1e-6;
		let tint = lower(c.get("tint")) != lower(nw.get("tint"));
		if !scale && !tint {
			characters.push(c.clone());
			continue;
		}
		let mut rest = c.clone();
		del(&mut rest, "scale");
		del(&mut rest, "tint");
		let mut ob = Ob::new().spread(&rest);
		if !matches!(nw.get("scale"), JsVal::Undef) && nw.get("scale").num() != Some(1.0) {
			ob.set("scale", nw.get("scale").clone());
		}
		if truthy(nw.get("tint")) {
			ob.set("tint", nw.get("tint").clone());
		}
		characters.push(ob.done());
		let sv = |v: &JsVal, d: &str| if v.is_nullish() { d.to_string() } else { js_string(v) };
		bodies.push(format!("{}{}{}", js_string(c.get("id")), if scale { format!(" scale {} -> {}", sv(c.get("scale"), "1"), sv(nw.get("scale"), "1")) } else { String::new() }, if tint { format!(" tint {} -> {}", sv(c.get("tint"), "none"), sv(nw.get("tint"), "none")) } else { String::new() }));
	}
	for p in arr(es.get("props")) {
		let nw = now(p.get("id"));
		if truthy(p.get("line")) || (nw.is_none() && (truthy(p.get("moves")) || on_bone.iter().any(|x| same_key(x, p.get("id"))))) {
			props.push(p.clone());
			continue;
		}
		let Some(nw) = nw else {
			gone.push(js_string(p.get("id")));
			continue;
		};
		let mut q = p.clone();
		if !near(p.get("size"), nw.get("size"), NEAR) {
			q = Ob::new().spread(&q).with("size", nw.get("size").clone()).done();
			resized.push(format!("{} {} -> {}", js_string(p.get("id")), stringify(p.get("size")), stringify(nw.get("size"))));
		}
		if (or_n(p.get("turn"), 0.0) - or_n(nw.get("turn"), 0.0)).abs() > 0.5 {
			let mut rest = q.clone();
			del(&mut rest, "turn");
			let mut ob = Ob::new().spread(&rest);
			if truthy(nw.get("turn")) {
				ob.set("turn", nw.get("turn").clone());
			}
			q = ob.done();
			let tv = |v: &JsVal| if v.is_nullish() { "0".to_string() } else { js_string(v) };
			turned.push(format!("{} {} -> {}", js_string(p.get("id")), tv(p.get("turn")), tv(nw.get("turn"))));
		}
		if !truthy(p.get("moves")) && !near(p.get("at"), nw.get("at"), NEAR) {
			q = Ob::new().spread(&q).with("at", nw.get("at").clone()).done();
			moved.push(format!("{} {} -> {}", js_string(p.get("id")), stringify(p.get("at")), stringify(nw.get("at"))));
		}
		props.push(q);
	}
	let had: Vec<JsVal> = arr(es.get("props")).iter().map(|p| p.get("id").clone()).collect();
	let given = entry.get("given");
	let fresh: Vec<JsVal> = if plain(given) {
		arr(sc.get("props"))
			.iter()
			.filter(|p| {
				if truthy(p.get("line")) || had.iter().any(|h| same_key(h, p.get("id"))) {
					return false;
				}
				let sid = studio.get("ids").get("props").get(&js_string(p.get("id"))).get("id");
				let g = if sid.is_nullish() { given.get("undefined") } else { given.get(&js_string(sid)) };
				!same_key(g, p.get("id"))
			})
			.cloned()
			.collect()
	} else {
		vec![]
	};
	props.extend(fresh.iter().cloned());
	let mut since: Vec<String> = Vec::new();
	for (list, label) in [(&moved, "moved"), (&resized, "resized"), (&turned, "turned")] {
		if !list.is_empty() {
			since.push(format!("{label} {}", list.join(", ")));
		}
	}
	if !fresh.is_empty() {
		since.push(format!("new {}", fresh.iter().map(|p| js_string(p.get("id"))).collect::<Vec<_>>().join(", ")));
	}
	for (list, label) in [(&gone, "gone"), (&left, "characters gone"), (&bodies, "bodies")] {
		if !list.is_empty() {
			since.push(format!("{label} {}", list.join(", ")));
		}
	}
	let held = if !since.is_empty() { Ob::new().spread(es).with("characters", a(characters)).with("props", a(props)).done() } else { es.clone() };
	o(vec![("held", held), ("since", strs(&since))])
}
/// `heldOf(entry, studio)`.
pub fn held_of(entry: &JsVal, studio: &JsVal) -> Res<JsVal> {
	Ok(held_of_v(entry, studio))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("madeBeside", |call: &mut Call| {
			let left: JsVal = call.arg(0);
			let placed: JsVal = call.arg(1);
			let result_ = made_beside(&left, &placed);
			call.done(result_)
		}),
		("heldOf", |call: &mut Call| {
			let entry: JsVal = call.arg(0);
			let studio: JsVal = call.arg(1);
			let result_ = held_of(&entry, &studio);
			call.done(result_)
		}),
		("notGivenOf", |call: &mut Call| {
			let left: JsVal = call.arg(0);
			let result_ = not_given_of(&left);
			call.done(result_)
		}),
	]
}
