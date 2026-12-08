//! Port of `src/kernel/kernel-doc.js` (129 lines at 251d40bb), lane screen-page. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! The page's side of the kernel's document (CONTRACT.md 4, 7.1, 7.2): the active scene read as the three record
//! collections, the stage envelope, the timeline length; what a page scene and a kernel scene differ in, written as
//! patch ops; a delta applied to a copy of the document. Pure functions over JSON. `same` compares JSON texts, as the
//! JS's `JSON.stringify` does (key order counts).
#![allow(dead_code)]

use cc_doc::json::Value;

const NULL: Value = Value::Null;

/// JS `activeScene(doc)`: the named scene, else the first (CONTRACT.md 4.1).
pub fn active_scene(doc: &Value) -> Option<&Value> {
	let scenes = doc.path(&["scenes", "scenes"]).and_then(Value::as_arr).unwrap_or(&[]);
	let active = doc.path(&["scenes", "activeSceneId"]);
	scenes.iter().find(|s| match (s.get("id"), active) {
		(Some(a), Some(b)) => a == b,
		(None, None) => true,
		_ => false,
	}).or(scenes.first())
}

/// Where `active_scene` finds the scene in `doc.scenes.scenes`.
fn active_scene_index(doc: &Value) -> Option<usize> {
	let scenes = doc.path(&["scenes", "scenes"]).and_then(Value::as_arr)?;
	let active = doc.path(&["scenes", "activeSceneId"]);
	let at = scenes.iter().position(|s| match (s.get("id"), active) {
		(Some(a), Some(b)) => a == b,
		(None, None) => true,
		_ => false,
	});
	at.or(if scenes.is_empty() { None } else { Some(0) })
}

/// `a ?? b` over an optional JSON field.
fn defined(v: Option<&Value>) -> Option<&Value> {
	v.filter(|v| !v.is_null())
}

/// JS `frameCountOf(scene)`: its shot document's, else the Studio's default 360 (CONTRACT.md 4.4).
pub fn frame_count_of(scene: Option<&Value>) -> Value {
	defined(scene.and_then(|s| defined(s.get("shotDocument"))).and_then(|d| d.get("frameCount"))).cloned().unwrap_or(Value::Num(360.0))
}

pub const COLLECTIONS: [&str; 3] = ["objects", "characters", "shots"];
const STAGE_OWN: [&str; 2] = ["characters", "kernel"];

fn text(v: Option<&Value>) -> String {
	defined(v).map_or("null".into(), Value::to_json)
}
fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
	text(a) == text(b)
}

/// JS `recordsOf(scene, name)`: the records of collection `name`, in document order.
pub fn records_of<'a>(scene: Option<&'a Value>, name: &str) -> &'a [Value] {
	let Some(scene) = scene else { return &[] };
	let v = match name {
		"objects" => defined(scene.get("objects")),
		"characters" => defined(scene.get("stage")).and_then(|s| defined(s.get("characters"))),
		_ => defined(scene.get("shotDocument")).and_then(|s| defined(s.get("shots"))),
	};
	v.and_then(Value::as_arr).unwrap_or(&[])
}

fn id_of(row: &Value) -> Value {
	row.get("id").cloned().unwrap_or(Value::Null)
}

/// JS `sceneOps(page, kernel, { pageName, kernelName })`: patch ops that turn kernel scene `kernel` into page scene
/// `page`. `names`: `Some((pageName, kernelName))` when the page's name is given.
pub fn scene_ops(page: Option<&Value>, kernel: Option<&Value>, names: Option<(Value, Value)>) -> Vec<Value> {
	let mut ops = Vec::new();
	for name in COLLECTIONS {
		let now = records_of(page, name);
		let was = records_of(kernel, name);
		let now_ids: Vec<Value> = now.iter().map(id_of).collect();
		let was_by_id = |id: &Value| was.iter().rev().find(|r| &id_of(r) == id);
		let kept: Vec<Value> = now_ids.iter().filter(|id| was_by_id(id).is_some()).cloned().collect();
		let kept_before: Vec<Value> = was.iter().map(id_of).filter(|id| now_ids.contains(id)).collect();
		let moved = kept_before.iter().enumerate().position(|(i, id)| kept.get(i) != Some(id));
		let replaced: Vec<Value> = match moved {
			None => Vec::new(),
			Some(m) => kept[m.min(kept.len())..].to_vec(),
		};
		for row in was {
			let id = id_of(row);
			if !now_ids.contains(&id) || replaced.contains(&id) {
				ops.push(Value::obj(vec![("op", Value::str("remove")), ("in", Value::str(name)), ("id", id)]));
			}
		}
		for (i, row) in now.iter().enumerate() {
			let id = id_of(row);
			let before = was_by_id(&id);
			if before.is_none() || replaced.contains(&id) {
				let next = now[i + 1..].iter().find(|after| was_by_id(&id_of(after)).is_some() && !replaced.contains(&id_of(after)));
				ops.push(Value::obj(vec![("op", Value::str("add")), ("in", Value::str(name)), ("record", row.clone()), ("before", next.map_or(Value::Null, id_of))]));
				continue;
			}
			let before = before.unwrap();
			let mut fields: Vec<(String, Value)> = Vec::new();
			for (key, value) in row.as_obj().unwrap_or(&[]) {
				if key != "id" && !same(Some(value), before.get(key)) {
					fields.push((key.clone(), value.clone()));
				}
			}
			let keys: Vec<Value> = before.as_obj().unwrap_or(&[]).iter().filter(|(k, _)| row.get(k).is_none()).map(|(k, _)| Value::str(k.clone())).collect();
			if !fields.is_empty() {
				ops.push(Value::obj(vec![("op", Value::str("set")), ("in", Value::str(name)), ("id", id.clone()), ("fields", Value::Obj(fields))]));
			}
			if !keys.is_empty() {
				ops.push(Value::obj(vec![("op", Value::str("unset")), ("in", Value::str(name)), ("id", id), ("keys", Value::Arr(keys))]));
			}
		}
	}
	let mut stage: Vec<(String, Value)> = Vec::new();
	let kernel_stage = kernel.and_then(|k| defined(k.get("stage")));
	for (key, value) in page.and_then(|p| defined(p.get("stage"))).and_then(Value::as_obj).unwrap_or(&[]) {
		if !STAGE_OWN.contains(&key.as_str()) && !same(Some(value), kernel_stage.and_then(|s| s.get(key))) {
			stage.push((key.clone(), value.clone()));
		}
	}
	if !stage.is_empty() {
		ops.push(Value::obj(vec![("op", Value::str("stage")), ("fields", Value::Obj(stage))]));
	}
	let (fp, fk) = (frame_count_of(page), frame_count_of(kernel));
	if fp != fk {
		ops.push(Value::obj(vec![("op", Value::str("timeline")), ("frameCount", fp)]));
	}
	if let Some((page_name, kernel_name)) = names {
		if page_name != kernel_name {
			ops.push(Value::obj(vec![("op", Value::str("project")), ("fields", Value::obj(vec![("name", page_name)]))]));
		}
	}
	ops
}

/// JS `sceneDifferences(page, kernel, { ignoreStage })`: `{ path, page, kernel }` rows (empty: equal). A value the
/// JS leaves `undefined` is left out of its row here, as JSON would write it.
pub fn scene_differences(page: Option<&Value>, kernel: Option<&Value>, ignore_stage: &[&str]) -> Vec<Value> {
	let mut rows = Vec::new();
	let row = |path: String, a: Option<&Value>, b: Option<&Value>| {
		let mut fields = vec![("path".to_string(), Value::str(path))];
		if let Some(a) = a {
			fields.push(("page".into(), a.clone()));
		}
		if let Some(b) = b {
			fields.push(("kernel".into(), b.clone()));
		}
		Value::Obj(fields)
	};
	for name in COLLECTIONS {
		let now = records_of(page, name);
		let was = records_of(kernel, name);
		let now_ids = Value::Arr(now.iter().map(id_of).collect());
		let was_ids = Value::Arr(was.iter().map(id_of).collect());
		if now_ids.to_json() != was_ids.to_json() {
			rows.push(row(format!("{name}.order"), Some(&now_ids), Some(&was_ids)));
		}
		for r in now {
			let id = id_of(r);
			let Some(other) = was.iter().rev().find(|w| id_of(w) == id) else { continue };
			let mut keys: Vec<&str> = Vec::new();
			for (k, _) in r.as_obj().unwrap_or(&[]).iter().chain(other.as_obj().unwrap_or(&[]).iter()) {
				if !keys.contains(&k.as_str()) {
					keys.push(k);
				}
			}
			for k in keys {
				if !same(r.get(k), other.get(k)) {
					rows.push(row(format!("{name}.{}.{k}", js_string(&id)), r.get(k), other.get(k)));
				}
			}
		}
	}
	let ps = page.and_then(|p| defined(p.get("stage")));
	let ks = kernel.and_then(|k| defined(k.get("stage")));
	let mut keys: Vec<&str> = Vec::new();
	for (k, _) in ps.and_then(Value::as_obj).unwrap_or(&[]).iter().chain(ks.and_then(Value::as_obj).unwrap_or(&[]).iter()) {
		if !keys.contains(&k.as_str()) {
			keys.push(k);
		}
	}
	for k in keys {
		if STAGE_OWN.contains(&k) || ignore_stage.contains(&k) {
			continue;
		}
		let (a, b) = (ps.and_then(|s| s.get(k)), ks.and_then(|s| s.get(k)));
		if !same(a, b) {
			rows.push(row(format!("stage.{k}"), a, b));
		}
	}
	let (fp, fk) = (frame_count_of(page), frame_count_of(kernel));
	if fp != fk {
		rows.push(row("shotDocument.frameCount".into(), Some(&fp), Some(&fk)));
	}
	rows
}

/// A JS value in a template literal (`${id}`).
fn js_string(v: &Value) -> String {
	match v {
		Value::Str(s) => s.clone(),
		Value::Null => "null".into(),
		Value::Num(n) => cc_doc::json::fmt_number(*n),
		Value::Bool(b) => b.to_string(),
		_ => v.to_json(),
	}
}

fn new_shot_document() -> Value {
	Value::obj(vec![("version", Value::Num(8.0)), ("frameCount", Value::Num(360.0)), ("waypoints", Value::Arr(vec![])), ("shots", Value::Arr(vec![]))])
}

/// JS `collectionOf(scene, name, make)` as a mutable list (None where the JS answers a throwaway `[]`).
fn collection_of<'a>(scene: &'a mut Value, name: &str, make: bool) -> Option<&'a mut Vec<Value>> {
	match name {
		"objects" => {
			if defined(scene.get("objects")).is_none() {
				scene.set("objects", Value::Arr(vec![]));
			}
			scene.get_mut("objects")?.as_arr_mut()
		}
		"characters" => {
			if make && defined(scene.get("stage")).is_none() {
				scene.set("stage", Value::obj::<&str>(vec![]));
			}
			let stage = scene.get_mut("stage").filter(|s| !s.is_null())?;
			if defined(stage.get("characters")).is_none() {
				stage.set("characters", Value::Arr(vec![]));
			}
			stage.get_mut("characters")?.as_arr_mut()
		}
		_ => {
			if make && defined(scene.get("shotDocument")).is_none() {
				scene.set("shotDocument", new_shot_document());
			}
			let sd = scene.get_mut("shotDocument").filter(|s| !s.is_null())?;
			if defined(sd.get("shots")).is_none() {
				sd.set("shots", Value::Arr(vec![]));
			}
			sd.get_mut("shots")?.as_arr_mut()
		}
	}
}

/// JS `applyDelta(doc, delta, revision)`: a copy of `doc` with `delta` applied (CONTRACT.md 7.2). `Err` is the JS's
/// throw (`DELTA_GAP`) when the delta does not start at `revision`.
pub fn apply_delta(doc: &Value, delta: &Value, revision: Option<f64>) -> Result<Value, String> {
	if let Some(d) = delta.get("document").filter(|d| crate::page::view_ghosts::truthy(d)) {
		return Ok(d.clone());
	}
	if let Some(rev) = revision {
		if delta.get("from").and_then(Value::as_f64) != Some(rev) {
			return Err(format!("the delta starts at revision {}, the copy is at {}", delta.get("from").map_or("undefined".into(), js_string), cc_doc::json::fmt_number(rev)));
		}
	}
	let mut next = doc.clone();
	// the JS reads the active scene once, before the changes: a project change that replaces or removes `scenes` leaves
	// that scene object out of `next`, and the later scene changes edit it there (they do not reach the result)
	let start = active_scene_index(&next);
	let mut detached: Option<Value> = None;
	for change in delta.get("changes").and_then(Value::as_arr).unwrap_or(&[]) {
		let inn = change.get("in").and_then(Value::as_str).unwrap_or("");
		if inn == "project" {
			for (key, value) in change.get("fields").and_then(Value::as_obj).unwrap_or(&[]) {
				if key == "scenes" && detached.is_none() {
					if let Some(i) = start {
						detached = next.path(&["scenes", "scenes"]).and_then(Value::as_arr).and_then(|rows| rows.get(i)).cloned();
					}
				}
				if value.is_null() {
					next.remove(key);
				} else {
					next.set(key, value.clone());
				}
			}
			continue;
		}
		let scene = match (detached.as_mut(), start) {
			(Some(d), _) => d,
			(None, Some(i)) => next.get_mut("scenes").and_then(|s| s.get_mut("scenes")).and_then(Value::as_arr_mut).and_then(|rows| rows.get_mut(i)).unwrap(),
			(None, None) => return Err("Cannot read properties of null".into()),
		};
		if inn == "stage" {
			if defined(scene.get("stage")).is_none() {
				scene.set("stage", Value::obj::<&str>(vec![]));
			}
			let stage = scene.get_mut("stage").unwrap();
			for (key, value) in change.get("fields").and_then(Value::as_obj).unwrap_or(&[]) {
				stage.set(key, value.clone());
			}
		} else if inn == "shotDocument" {
			if defined(scene.get("shotDocument")).is_none() {
				scene.set("shotDocument", new_shot_document());
			}
			let sd = scene.get_mut("shotDocument").unwrap();
			for (key, value) in change.get("fields").and_then(Value::as_obj).unwrap_or(&[]) {
				if value.is_null() {
					sd.remove(key);
				} else {
					sd.set(key, value.clone());
				}
			}
		} else if let Some(order) = change.get("order").filter(|o| crate::page::view_ghosts::truthy(o)) {
			if let Some(rows) = collection_of(scene, inn, true) {
				let order: Vec<Value> = order.as_arr().unwrap_or(&[]).to_vec();
				let by_id = |id: &Value| rows.iter().rev().find(|r| &id_of(r) == id).cloned();
				let next_rows: Vec<Value> = order.iter().filter_map(by_id).collect();
				*rows = next_rows;
			}
		} else if let Some(id) = change.get("id") {
			let record = change.get("record").cloned().unwrap_or(Value::Null);
			let make = !record.is_null() || change.get("record").is_none();
			if let Some(rows) = collection_of(scene, inn, make) {
				let at = rows.iter().position(|r| &id_of(r) == id);
				if change.get("record").is_some_and(Value::is_null) {
					if let Some(i) = at {
						rows.remove(i);
					}
				} else if let Some(i) = at {
					rows[i] = record;
				} else {
					rows.push(record);
				}
			}
		}
	}
	Ok(next)
}

/// The scene a page document shows (`{ scenes: { activeSceneId, scenes } }`) or `NULL`.
pub fn active_scene_or_null(doc: &Value) -> &Value {
	active_scene(doc).unwrap_or(&NULL)
}
