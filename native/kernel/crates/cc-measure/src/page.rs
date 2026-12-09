//! The page's measures of what the stage draws, answered from the viewport session (crate cc-view) of the page's
//! module (crate cc-viewport routes these methods here): the scene the session draws at its playhead, its cast posed.
//! The page's glue is `src/kernel/measure-kernel.js`. Methods (params; the answer), each with `view` the session:
//! - `measure.tops`   { ids: [[id, tops, parts]] }: per id `{ id, tops?, parts? }` (tops.js objectTops, objectParts)
//! - `measure.gaps`   { objects }: gaps.js contactGaps' answer `{ objects }`
//! - `measure.set`    { records? }: the drawn set of box-person-probe.js setView; answers `{ set }`, a handle for:
//! - `measure.column` { set, x, z }: `[{ id, bottom, top }]`
//! - `measure.along`  { set, origin: { x, y, z }, direction: { x, z }, far }: `[{ id, distance }]`
//! - `measure.front`  { set, id }: degrees, or null
//! - `measure.bounds` { entity, frame, look }: App.jsx studioBounds of a rig character `{ min, max, points, bones }`,
//!   or null where the page has no rig to measure
//! - `measure.attach` { characterId, bone }: stage-attach-frames.js attachFrameMatrix of the rig as mounted at the
//!   playhead (16 numbers), or null
//! An error is `Err(text)`.

use crate::page_scene::{Drawn, SetView};
use cc_doc::json::Value;
use cc_motion::js::JsVal;
use std::cell::RefCell;

/// The methods this module answers.
pub const METHODS: [&str; 11] = ["measure.tops", "measure.gaps", "measure.set", "measure.column", "measure.along", "measure.front", "measure.bounds", "measure.attach", "measure.solidModel", "measure.solidOf", "measure.solidAsk"];

/// The sets opened last (a probe's answer opens one and reads it many times), the newest last.
const KEPT: usize = 4;

thread_local! {
	static SETS: RefCell<(u32, Vec<(u32, SetView)>)> = const { RefCell::new((0, Vec::new())) };
}

fn view_name(params: &Value) -> String {
	params.get("view").and_then(Value::as_str).unwrap_or("main").to_string()
}

/// The drawn scene of the session `view` now.
fn drawn(params: &Value) -> Result<Drawn, String> {
	cc_view::page::surface::with_view(&view_name(params), |s| Drawn::of(&s.doc, s.frame, &s.show()))
}

/// A JS value as the JSON the page reads (JSON.stringify: an undefined field left out, in an array null; a number
/// that is not finite null).
fn plain(v: &JsVal) -> Value {
	match v {
		JsVal::Undef | JsVal::Null | JsVal::Fn(..) | JsVal::Sym(_) => Value::Null,
		JsVal::Bool(b) => Value::Bool(*b),
		JsVal::Num(n) => if n.is_finite() { Value::Num(*n) } else { Value::Null },
		JsVal::Str(s) => Value::Str(s.clone()),
		JsVal::Typed(_, xs) => Value::Arr(xs.iter().map(|x| if x.is_finite() { Value::Num(*x) } else { Value::Null }).collect()),
		JsVal::Arr(list) | JsVal::Set(list) => Value::Arr(list.iter().map(plain).collect()),
		JsVal::Obj(fields) => Value::Obj(fields.iter().filter(|(_, x)| !matches!(x, JsVal::Undef | JsVal::Fn(..) | JsVal::Sym(_))).map(|(k, x)| (k.clone(), plain(x))).collect()),
		JsVal::Map(_) => Value::Obj(Vec::new()),
	}
}

fn num(v: Option<&Value>) -> f64 {
	v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn with_set<T>(params: &Value, f: impl FnOnce(&SetView) -> T) -> Result<T, String> {
	let handle = params.get("set").and_then(Value::as_f64).ok_or("needs \"set\" (measure.set)")? as u32;
	SETS.with(|s| s.borrow().1.iter().find(|(k, _)| *k == handle).map(|(_, set)| f(set))).ok_or_else(|| format!("no drawn set {handle} is open"))
}

/// One request: `method` and its `params`, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"measure.tops" => {
			let d = drawn(params)?;
			let asked = params.get("ids").and_then(Value::as_arr).map(|r| r.to_vec()).unwrap_or_default();
			let mut out = Vec::new();
			for row in &asked {
				let id = row.as_arr().and_then(|r| r.first()).and_then(Value::as_str).unwrap_or("");
				let flag = |k: usize| row.as_arr().and_then(|r| r.get(k)).and_then(Value::as_bool).unwrap_or(false);
				let mut fields = vec![("id", Value::str(id))];
				if flag(1) {
					fields.push(("tops", plain(&d.tops(id))));
				}
				if flag(2) {
					fields.push(("parts", plain(&d.parts(id))));
				}
				out.push(Value::obj(fields));
			}
			Ok(Value::Arr(out))
		}
		"measure.gaps" => {
			let d = drawn(params)?;
			let args = cc_motion::js::from_json(&Value::obj(vec![("objects", params.get("objects").cloned().unwrap_or(Value::Null))]), &|_, _, _| Vec::new());
			Ok(plain(&d.gaps(&args)))
		}
		"measure.set" => {
			let d = drawn(params)?;
			let records = params.get("records").and_then(Value::as_arr).map(|r| r.to_vec());
			let set = SetView::of(d, records);
			let handle = SETS.with(|s| {
				let mut s = s.borrow_mut();
				s.0 = s.0.wrapping_add(1);
				let handle = s.0;
				s.1.push((handle, set));
				if s.1.len() > KEPT {
					s.1.remove(0);
				}
				handle
			});
			Ok(Value::obj(vec![("set", Value::Num(handle as f64))]))
		}
		"measure.column" => with_set(params, |set| {
			Value::Arr(set.column(num(params.get("x")), num(params.get("z"))).into_iter().map(|(id, bottom, top)| Value::obj(vec![("id", Value::Str(id)), ("bottom", Value::Num(bottom)), ("top", Value::Num(top))])).collect())
		}),
		"measure.along" => with_set(params, |set| {
			let o = params.get("origin");
			let d = params.get("direction");
			let origin = [num(o.and_then(|o| o.get("x"))), num(o.and_then(|o| o.get("y"))), num(o.and_then(|o| o.get("z")))];
			let direction = (num(d.and_then(|d| d.get("x"))), num(d.and_then(|d| d.get("z"))));
			Value::Arr(set.along(origin, direction, num(params.get("far"))).into_iter().map(|(id, distance)| Value::obj(vec![("id", Value::Str(id)), ("distance", Value::Num(distance))])).collect())
		}),
		"measure.front" => with_set(params, |set| set.front(params.get("id").and_then(Value::as_str).unwrap_or("")).map_or(Value::Null, Value::Num)),
		"measure.bounds" => {
			let entity = params.get("entity").cloned().unwrap_or(Value::Null);
			let frame = num(params.get("frame"));
			let look = params.get("look").and_then(Value::as_str).unwrap_or("block").to_string();
			cc_view::page::surface::with_view(&view_name(params), |s| {
				let stage = s.doc.get("scene").and_then(|x| x.get("stage")).cloned().unwrap_or(Value::Null);
				crate::page_rig::rig_bounds(&stage, s.frame, &entity, frame, &look).unwrap_or(Value::Null)
			})
		}
		"measure.attach" => {
			let character = params.get("characterId").and_then(Value::as_str).unwrap_or("").to_string();
			let bone = params.get("bone").and_then(Value::as_str).map(str::to_string);
			cc_view::page::surface::with_view(&view_name(params), |s| {
				let stage = s.doc.get("scene").and_then(|x| x.get("stage")).cloned().unwrap_or(Value::Null);
				crate::page_rig::attach_frame(&stage, s.frame, &character, bone.as_deref()).map_or(Value::Null, |m| Value::Arr(m.iter().map(|x| Value::Num(*x)).collect()))
			})
		}
		// the solid shape of a record (page_solid.rs, src/solid-shape.js): no viewport session needed
		m if crate::page_solid::METHODS.contains(&m) => crate::page_solid::call(m, params),
		other => Err(format!("\"{other}\" is not a measure method")),
	}
}
