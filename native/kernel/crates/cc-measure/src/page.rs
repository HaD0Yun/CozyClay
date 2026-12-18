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
//! - `measure.world`  { id }: props.jsx SceneObject `world()` (SetProps' worldRef): the matrixWorld of the group the
//!   record is drawn in at the playhead (16 numbers), or null when it is not drawn
//! An error is `Err(text)`.

use crate::page_scene::{Drawn, SetView};
use cc_doc::json::Value;
use cc_motion::js::JsVal;
use std::cell::RefCell;

/// The methods this module answers.
pub const METHODS: [&str; 14] = ["measure.tops", "measure.gaps", "measure.set", "measure.column", "measure.along", "measure.front", "measure.bounds", "measure.attach", "measure.world", "measure.solidModel", "measure.solidOf", "measure.solidAsk", "measure.restHeight", "measure.personFacts"];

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

/// props.jsx SceneObject's `world(out)`: `group.updateWorldMatrix(true, false)` and its matrixWorld, the group SetProps
/// mounted for record `id` (userData `sceneObjectId`) in the scene drawn at `frame`; None when SetProps mounts none
/// (a hidden record, or no such id).
pub fn object_world(doc: &Value, frame: u32, show: &cc_view::scene::EditorShow, id: &str) -> Option<cc_view::scene::three_object::M4> {
	let graph = cc_view::scene::build::graph_at(doc, frame, show);
	let node = graph.traverse().into_iter().find(|&n| graph.nodes[n].user.iter().any(|(k, v)| k == "sceneObjectId" && v.as_str() == Some(id)))?;
	Some(graph.world(node))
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
				let scene = s.doc.get("scene").cloned().unwrap_or(Value::Null);
				crate::page_rig::rig_bounds(&scene, s.frame, &entity, frame, &look).unwrap_or(Value::Null)
			})
		}
		"measure.attach" => {
			let character = params.get("characterId").and_then(Value::as_str).unwrap_or("").to_string();
			let bone = params.get("bone").and_then(Value::as_str).map(str::to_string);
			cc_view::page::surface::with_view(&view_name(params), |s| {
				let scene = s.doc.get("scene").cloned().unwrap_or(Value::Null);
				crate::page_rig::attach_frame_in(&scene, s.frame, &character, bone.as_deref()).map_or(Value::Null, |m| Value::Arr(m.iter().map(|x| Value::Num(*x)).collect()))
			})
		}
		"measure.world" => {
			let id = params.get("id").and_then(Value::as_str).unwrap_or("").to_string();
			cc_view::page::surface::with_view(&view_name(params), |s| object_world(&s.doc, s.frame, &s.show(), &id).map_or(Value::Null, |m| Value::Arr(m.iter().map(|x| Value::Num(*x)).collect())))
		}
		// src/box-person-path.js restHeight and boxPersonFacts against a drawn set (lane facts): person.rs over the set
		"measure.restHeight" => with_set(params, |set| {
			let view = PageSet { set, names: Vec::new() };
			let posture = params.get("posture").and_then(Value::as_str).and_then(cc_doc::model::Posture::parse);
			let scale = params.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
			let rest = match posture {
				Some(p) => crate::person::rest_height(&view, p, num(params.get("x")), num(params.get("z")), params.get("heading").and_then(Value::as_f64).unwrap_or(0.0), scale),
				None => cc_doc::probe::Rest { y: 0.0, on: None },
			};
			Value::obj(vec![("y", Value::Num(rest.y)), ("on", rest.on.map_or(Value::Null, Value::Str))])
		}),
		"measure.personFacts" => with_set(params, |set| {
			let objects = params.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
			let names = objects.iter().filter_map(|o| Some((o.get("id")?.as_str()?.to_string(), o.get("name").and_then(Value::as_str).unwrap_or("").to_string()))).collect();
			let view = PageSet { set, names };
			let frame_count = params.get("frameCount").and_then(Value::as_f64).unwrap_or(1.0);
			let rows = params.get("characters").and_then(Value::as_arr).unwrap_or(&[]);
			let mut out = Vec::new();
			for c in characters_of(rows) {
				if !c.is_box_person() || c.hidden {
					continue;
				}
				let row = rows.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(c.id.as_str())).cloned().unwrap_or(Value::Null);
				let facts = crate::person::figure_facts_with(&c, frame_count.max(0.0) as u32, &view, &|frame| placement_of(&row, frame));
				out.push(Value::Arr(vec![Value::Str(c.id.clone()), Value::Arr(facts.iter().map(|f| fact_row(&c.id, f)).collect())]));
			}
			Value::Arr(out)
		}),
		// the solid shape of a record (page_solid.rs, src/solid-shape.js): no viewport session needed
		m if crate::page_solid::METHODS.contains(&m) => crate::page_solid::call(m, params),
		other => Err(format!("\"{other}\" is not a measure method")),
	}
}

/// A drawn set as src/box-person-path.js reads its view, with the names its labels carry (boxPersonFacts `label`).
struct PageSet<'a> {
	set: &'a SetView,
	names: Vec<(String, String)>,
}

impl crate::person::SetQuery for PageSet<'_> {
	fn column(&self, x: f64, z: f64) -> Vec<crate::set::Interval> {
		self.set.column(x, z).into_iter().map(|(id, bottom, top)| crate::set::Interval { id, bottom, top }).collect()
	}
	fn along(&self, origin: [f64; 3], dir_xz: (f64, f64), far: f64) -> Vec<(String, f64)> {
		self.set.along(origin, dir_xz, far)
	}
	fn front(&self, id: &str) -> Option<f64> {
		self.set.front(id)
	}
	/// `id "name"` (the name cut to 40 UTF-16 units) when the record has a name other than its id, else the id;
	/// "the floor" for none.
	fn label(&self, id: Option<&str>) -> String {
		let Some(id) = id else { return "the floor".to_string() };
		match self.names.iter().find(|(i, _)| i == id) {
			Some((_, name)) if !name.is_empty() && name != id => format!("{id} \"{}\"", crate::set::js_slice(name, 40)),
			_ => id.to_string(),
		}
	}
}

/// camera-kernel.js `placementAt(character, frame)` read as box-person-path.js reads it: x and z (0 when missing),
/// y as given, heading its `rot` (0), posture (standing).
fn placement_of(row: &Value, frame: f64) -> cc_doc::probe::Placement {
	let mut placed: Vec<(String, Value)> = Vec::new();
	for key in ["x", "y", "z", "rot", "posture", "model", "scale"] {
		if let Some(v) = row.get(key) {
			placed.push((key.to_string(), v.clone()));
		}
	}
	if let Some(w) = row.path(&["layer", "waypoints"]).filter(|w| !w.is_null()) {
		placed.push(("layer".to_string(), Value::obj(vec![("waypoints", w.clone())])));
	}
	if let Some(k) = row.get("placementKeys") {
		placed.push(("placementKeys".to_string(), k.clone()));
	}
	let answer = cc_view::camera::tr_camera::answer("placementAt", &[Value::Obj(placed), Value::Num(frame), Value::Null]).unwrap_or(Ok(Value::Null)).unwrap_or(Value::Null);
	let merge = answer.get("$merge").cloned();
	let at = |key: &str| -> Option<Value> {
		match (&answer, &merge) {
			(Value::Null, _) => row.get(key).cloned(),
			(_, Some(m)) => m.get(key).or_else(|| row.get(key)).cloned(),
			(a, None) => a.get(key).cloned(),
		}
	};
	let or0 = |v: Option<Value>| v.filter(|v| !v.is_null()).map_or(0.0, |v| v.as_f64().unwrap_or(f64::NAN));
	cc_doc::probe::Placement {
		x: or0(at("x")),
		y: at("y").and_then(|v| v.as_f64()).unwrap_or(f64::NAN),
		z: or0(at("z")),
		heading: or0(at("rot")),
		posture: at("posture").and_then(|v| v.as_str().and_then(cc_doc::model::Posture::parse)).unwrap_or(cc_doc::model::Posture::Stand),
	}
}

/// Cast rows read as the kernel reads a document's cast.
fn characters_of(rows: &[Value]) -> Vec<cc_doc::model::CharacterRecord> {
	let mut doc = cc_doc::model::Document::new_project(cc_doc::model::Form::Box);
	if let Some(scene) = doc.scene_mut() {
		match scene.get_mut("stage") {
			Some(stage) => stage.set("characters", Value::Arr(rows.to_vec())),
			None => scene.set("stage", Value::obj(vec![("characters", Value::Arr(rows.to_vec()))])),
		}
	}
	doc.characters()
}

/// A fact in the shape src/box-person-path.js figureFacts gives it: the sentence with its frames in front.
fn fact_row(character: &str, f: &crate::Fact) -> Value {
	use crate::FactKind;
	let (first, last) = (f.frames.0 as f64, f.frames.1 as f64);
	let sep = if matches!(f.kind, FactKind::Travel | FactKind::Clear) { ": " } else { " " };
	let text = Value::Str(format!("{}{sep}{}", crate::person::frame_text(first, last), f.text));
	let mut fields = vec![("characterId", Value::str(character)), ("frames", Value::Arr(vec![Value::Num(first), Value::Num(last)])), ("kind", Value::str(f.kind.as_str()))];
	let data = |k: &str| f.data.get(k).cloned().unwrap_or(Value::Null);
	if f.kind == FactKind::Travel {
		fields.push(("distanceM", data("distanceM")));
		fields.push(("text", text));
		return Value::obj(fields);
	}
	fields.push(("text", text));
	match f.kind {
		FactKind::Support => fields.extend([("posture", data("posture")), ("y", data("y"))]),
		FactKind::Inside => fields.extend([("objectId", data("objectId")), ("depthM", data("depthM"))]),
		FactKind::Facing => fields.extend([("objectId", data("objectId")), ("angleDeg", data("angleDeg")), ("backGapM", data("backGapM"))]),
		_ => {}
	}
	Value::obj(fields)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn doc(objects: &str) -> Value {
		cc_doc::json::parse(&format!("{{\"scene\":{{\"stage\":{{}},\"objects\":{objects}}}}}")).unwrap()
	}

	/// The group of a record stands where its numbers put it: place, XYZ turn in degrees, scale (props.jsx).
	#[test]
	fn world_of_a_drawn_record() {
		let d = doc(r#"[{"id":"box-1","renderer":"box","x":1,"y":0.5,"z":-2,"rotX":0,"rot":90,"rotZ":0,"scaleX":2,"scaleY":1,"scaleZ":1,"height":1,"footprint":{"width":1,"depth":1}}]"#);
		let m = object_world(&d, 0, &cc_view::scene::EditorShow::default(), "box-1").expect("drawn");
		assert!((m[12] - 1.0).abs() < 1e-9 && (m[13] - 0.5).abs() < 1e-9 && (m[14] + 2.0).abs() < 1e-9);
		// rot 90 about y, x scaled by 2: the x column is (0, 0, -2)
		assert!(m[0].abs() < 1e-9 && (m[2] + 2.0).abs() < 1e-9);
	}

	/// A hidden record and an unknown id have no group.
	#[test]
	fn no_world_for_what_is_not_drawn() {
		let d = doc(r#"[{"id":"box-1","renderer":"box","hidden":true,"x":0,"y":0,"z":0,"rot":0,"height":1,"footprint":{"width":1,"depth":1}}]"#);
		let show = cc_view::scene::EditorShow::default();
		assert!(object_world(&d, 0, &show, "box-1").is_none());
		assert!(object_world(&d, 0, &show, "nothing").is_none());
	}
}
