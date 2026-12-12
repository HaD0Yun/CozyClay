//! engine-simple/body-parts.js (36 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion body_parts` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;
use crate::m::spec_layers::jsv;

/// The looks' drawn parts as body-parts.js works them out from each look's solids (src/lowvis/looks/solids.js): cc-body's
/// data file holds them (looks.<look>.parts, checked equal to bodyParts of every look, number for number).
const BODY_DATA: &str = include_str!("../../../cc-body/data/body-data.json");

/// One drawn part: its joint's name and index, centre from the joint and half sizes (rig size).
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
	pub name: String,
	pub joint: usize,
	pub c: V3,
	pub h: V3,
}
impl Part {
	pub fn to_js(&self) -> JsVal {
		jsv::obj(vec![("name", jsv::s(&self.name)), ("joint", jsv::n(self.joint as f64)), ("c", jsv::v3(self.c)), ("h", jsv::v3(self.h))])
	}
}

fn looks() -> &'static Vec<(String, Vec<Part>)> {
	static LOOKS: std::sync::OnceLock<Vec<(String, Vec<Part>)>> = std::sync::OnceLock::new();
	LOOKS.get_or_init(|| {
		let d = cc_doc::json::parse(BODY_DATA).expect("body-data.json parses");
		let mut out = Vec::new();
		if let Some(cc_doc::json::Value::Obj(ls)) = d.get("looks") {
			for (look, v) in ls {
				let parts = v.get("parts").and_then(|p| p.as_arr()).unwrap_or(&[]);
				let v3 = |x: Option<&cc_doc::json::Value>| {
					let a = x.and_then(|a| a.as_arr()).unwrap_or(&[]);
					[0, 1, 2].map(|k| a.get(k).and_then(|n| n.as_f64()).unwrap_or(f64::NAN))
				};
				out.push((
					look.clone(),
					parts
						.iter()
						.map(|p| Part { name: p.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string(), joint: p.get("joint").and_then(|n| n.as_f64()).unwrap_or(0.0) as usize, c: v3(p.get("c")), h: v3(p.get("h")) })
						.collect(),
				));
			}
		}
		out
	})
}

/// `bodyLook(name)`: the look whose parts are read: the one named when the looks state its solids, else the block look.
pub fn body_look(name: &JsVal) -> String {
	match name.str() {
		Some(n) if looks().iter().any(|(l, _)| l == n) => n.to_string(),
		_ => "block".to_string(),
	}
}

/// The drawn parts of look `name` (bodyParts), typed.
pub fn parts_of(name: &JsVal) -> &'static [Part] {
	let look = body_look(name);
	looks().iter().find(|(l, _)| *l == look).map(|(_, p)| p.as_slice()).unwrap_or(&[])
}

/// `bodyParts(name)`: [{ name, joint, c, h }] in the rig's joint order, at the rig's size.
pub fn body_parts(name: &String) -> Res<JsVal> {
	Ok(jsv::arr(parts_of(&JsVal::Str(name.clone())).iter().map(|p| p.to_js()).collect()))
}

/// `bodyPartOf(look, name, who, where)`: the part `name` of a body of look `look`; a refusal names the parts there are.
pub fn body_part_of(look: &String, name: &String, who: &String, where_: &String) -> Res<JsVal> {
	body_part_of_js(&JsVal::Str(look.clone()), &JsVal::Str(name.clone()), who, where_)
}

/// bodyPartOf with the look and the part name as the JS values written.
pub fn body_part_of_js(look: &JsVal, name: &JsVal, who: &str, where_: &str) -> Res<JsVal> {
	let parts = parts_of(look);
	match parts.iter().find(|p| name.str() == Some(p.name.as_str())) {
		Some(p) => Ok(p.to_js()),
		None => jsv::refuse(format!("engine-simple: {where_}: {who} has no drawn part {}; its parts (named for their joints): {}", jsv::stringify(name), parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "))),
	}
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("bodyPartOf", |call: &mut Call| {
	let look = call.args.first().cloned().unwrap_or_default();
	let name = call.args.get(1).cloned().unwrap_or_default();
	let who = jsv::text(call.args.get(2).unwrap_or(&JsVal::Undef));
	let where_ = jsv::text(call.args.get(3).unwrap_or(&JsVal::Undef));
	let result_ = body_part_of_js(&look, &name, &who, &where_);
	call.done(result_)
	}),
	("bodyParts", |call: &mut Call| {
	let name = call.args.first().cloned().unwrap_or_default();
	let result_: Res<JsVal> = Ok(jsv::arr(parts_of(&name).iter().map(|p| p.to_js()).collect()));
	call.done(result_)
	}),
	]
}
