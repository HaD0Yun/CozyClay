//! engine-simple/floor-place.js (30 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion floor_place` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;
use crate::m::spec_layers::jsv;

const FLOOR: [&str; 4] = ["walk", "run", "push", "launch"];
fn vec_n(v: &JsVal, k: usize) -> bool {
	jsv::is_arr(v) && jsv::len(v) == k && jsv::items(v).iter().all(jsv::finite)
}
fn placed(o: &JsVal) -> bool {
	jsv::truthy(o) && jsv::is_obj(o) && { let to = o.get("to"); jsv::truthy(to) && jsv::is_obj(to) && !jsv::is_arr(to) }
}
fn floor_verb(a: &JsVal) -> bool {
	a.get("1").str().is_some_and(|v| FLOOR.contains(&v))
}

/// `resolveFloor(spec, def)`: the spec with every floor target on a prop written as world [x, z].
pub fn resolve_floor(spec: &Spec, def: &Def) -> Res<JsVal> {
	resolve_floor_js(&spec.to_js(), def)
}

/// resolveFloor on the spec as a JS value.
pub fn resolve_floor_js(spec: &JsVal, def: &Def) -> Res<JsVal> {
	let any = jsv::entries(spec).iter().any(|(_, acts)| jsv::is_arr(acts) && jsv::items(acts).iter().any(|a| jsv::is_arr(a) && floor_verb(a) && placed(a.get("2"))));
	if !any {
		return Ok(spec.clone());
	}
	let lines: Vec<&str> = def.lines.as_ref().map(|l| l.iter().map(|x| x.id.as_str()).collect()).unwrap_or_default();
	let mut out = JsVal::object(Vec::new());
	for (id, acts) in jsv::entries(spec) {
		if !jsv::is_arr(&acts) {
			jsv::set(&mut out, &id, acts);
			continue;
		}
		let mut list = Vec::new();
		for a in jsv::items(&acts) {
			if !jsv::is_arr(&a) || !floor_verb(&a) || !placed(a.get("2")) {
				list.push(a);
				continue;
			}
			let (f, verb, o) = (a.get("0").clone(), a.get("1").clone(), a.get("2").clone());
			let to = o.get("to");
			let where_ = format!("{id} {} at frame {}", jsv::text(&verb), jsv::text(&f));
			let on = to.get("on");
			// props: a Map by id (a later prop of the same id wins; the keys keep the first one's place)
			let p = on.str().and_then(|k| def.props.iter().rev().find(|p| p.id == k));
			if !jsv::is_str(on) {
				return jsv::refuse(format!("engine-simple: {where_}: to wants [x, z] or {{on: propId, part?, at?}}, got {}", jsv::stringify(to)));
			}
			let Some(p) = p else {
				let mut ids: Vec<&str> = Vec::new();
				for q in &def.props {
					if !ids.contains(&q.id.as_str()) {
						ids.push(&q.id);
					}
				}
				let names = if ids.is_empty() { "none".to_string() } else { ids.join(", ") };
				let what = if lines.contains(&on.str().unwrap_or("")) { "a line, which has no place of its own on the floor" } else { "which is no prop of the scene" };
				return jsv::refuse(format!("engine-simple: {where_}: to names {}, {what} (props: {names})", jsv::text(on)));
			};
			let at = to.get("at");
			if *at != JsVal::Undef && !vec_n(at, 3) {
				return jsv::refuse(format!("engine-simple: {where_}: to.at wants [x, y, z] from {}'s centre, got {}", p.id, jsv::stringify(at)));
			}
			let (x, z) = if at.is_nullish() { (0.0, 0.0) } else { (jsv::num(&jsv::at(at, 0)), jsv::num(&jsv::at(at, 2))) };
			let t = p.turn.unwrap_or(0.0) * PI / 180.0;
			let (cs, sn) = (cos(t), sin(t));
			let place = jsv::nums(&[p.at[0] + x * cs + z * sn, p.at[2] + z * cs - x * sn]);
			let rest = vec![f, verb, jsv::spread(&o, vec![("to", place)])];
			list.push(jsv::arr(rest));
		}
		jsv::set(&mut out, &id, jsv::arr(list));
	}
	Ok(out)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("resolveFloor", |call: &mut Call| {
	let mut spec: Spec = call.arg(0);
	let mut def: Def = call.arg(1);
	let result_ = resolve_floor(&spec, &def);
	call.done(result_)
	}),
	]
}
