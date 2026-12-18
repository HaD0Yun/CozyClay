//! Generic edits of document records by id: how a Studio page's own edits reach the kernel (`patch`), and what a
//! delta and a journal entry are made of (CONTRACT.md, "patch" and "delta"). The request form is parsed here; the
//! validated application is the core lane's (`apply`).

use crate::error::{ErrorCode, KernelError, KernelResult};
use crate::json::Value;
use crate::model::Document;

/// A list of records of the active scene that carry an `id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collection {
	/// `scene.objects`
	Objects,
	/// `scene.stage.characters`
	Characters,
	/// `scene.shotDocument.shots`
	Shots,
}

impl Collection {
	pub fn as_str(self) -> &'static str {
		match self {
			Collection::Objects => "objects",
			Collection::Characters => "characters",
			Collection::Shots => "shots",
		}
	}
	pub fn parse(text: &str) -> Option<Collection> {
		match text {
			"objects" => Some(Collection::Objects),
			"characters" => Some(Collection::Characters),
			"shots" => Some(Collection::Shots),
			_ => None,
		}
	}
}

/// One edit. Nested lists (a character's `layer.waypoints`, a shot's `cameraKeys`) are edited by setting the
/// whole field with `Set`.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
	/// `{"op":"set","in":"objects","id":"sculpt-k1","fields":{"x":1.5,"rot":90}}`: each named field replaces the
	/// record's field of that name; other fields stay. A field set to JSON null is stored as null.
	Set { collection: Collection, id: String, fields: Value },
	/// `{"op":"unset","in":"shots","id":"shot-k1","keys":["subjectIds"]}`: the named fields leave the record.
	Unset { collection: Collection, id: String, keys: Vec<String> },
	/// `{"op":"add","in":"characters","record":{...},"before":"character-k2"}`: a new record, before the record
	/// `before` names or last. The record must carry an id no record of the collection has.
	Add { collection: Collection, record: Value, before: Option<String> },
	/// `{"op":"remove","in":"shots","id":"shot-k1"}`.
	Remove { collection: Collection, id: String },
	/// `{"op":"stage","fields":{"shotAspect":"2.39:1"}}`: fields of the scene's stage envelope other than
	/// `characters` and `kernel`.
	Stage { fields: Value },
	/// `{"op":"timeline","frameCount":240}`: the scene's length in frames (24 to 28800).
	Timeline { frame_count: u32 },
	/// `{"op":"project","fields":{"name":"..."}}`: top-level project fields other than `scenes`, `app`, `kind`,
	/// `version` and `form` (the form is fixed when a project is made).
	Project { fields: Value },
}

fn bad(index: usize, what: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, what).at_path(format!("$.ops[{index}]"))
}

impl Op {
	/// Parse the JSON form of one op; `index` is its place in the request, for the error path.
	pub fn from_value(value: &Value, index: usize) -> KernelResult<Op> {
		let kind = value.get("op").and_then(Value::as_str).ok_or_else(|| bad(index, "an op needs \"op\""))?;
		let collection = || value.get("in").and_then(Value::as_str).and_then(Collection::parse).ok_or_else(|| bad(index, "\"in\" is objects, characters or shots"));
		let id = || value.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string).ok_or_else(|| bad(index, "\"id\" names the record"));
		let fields = || value.get("fields").filter(|f| f.as_obj().is_some()).cloned().ok_or_else(|| bad(index, "\"fields\" is an object"));
		match kind {
			"set" => Ok(Op::Set { collection: collection()?, id: id()?, fields: fields()? }),
			"unset" => {
				let keys = value.get("keys").and_then(Value::as_arr).ok_or_else(|| bad(index, "\"keys\" is a list of field names"))?;
				let keys = keys.iter().map(|k| k.as_str().map(str::to_string)).collect::<Option<Vec<_>>>().ok_or_else(|| bad(index, "\"keys\" is a list of field names"))?;
				Ok(Op::Unset { collection: collection()?, id: id()?, keys })
			}
			"add" => {
				let record = value.get("record").filter(|r| r.get("id").and_then(Value::as_str).is_some()).cloned().ok_or_else(|| bad(index, "\"record\" is an object with an id"))?;
				let before = match value.get("before") {
					None | Some(Value::Null) => None,
					Some(Value::Str(s)) => Some(s.clone()),
					Some(_) => return Err(bad(index, "\"before\" is a record id or null")),
				};
				Ok(Op::Add { collection: collection()?, record, before })
			}
			"remove" => Ok(Op::Remove { collection: collection()?, id: id()? }),
			"stage" => Ok(Op::Stage { fields: fields()? }),
			"timeline" => {
				let n = value.get("frameCount").and_then(Value::as_finite).filter(|n| *n >= 24.0 && *n <= 28800.0 && n.fract() == 0.0).ok_or_else(|| bad(index, "\"frameCount\" is a whole number from 24 to 28800"))?;
				Ok(Op::Timeline { frame_count: n as u32 })
			}
			"project" => Ok(Op::Project { fields: fields()? }),
			_ => Err(bad(index, "\"op\" is set, unset, add, remove, stage, timeline or project")),
		}
	}

	/// Parse a request's `ops` list.
	pub fn list_from_value(ops: &Value) -> KernelResult<Vec<Op>> {
		let items = ops.as_arr().ok_or_else(|| KernelError::new(ErrorCode::InvalidArgument, "\"ops\" is a list").at_path("$.ops"))?;
		items.iter().enumerate().map(|(i, v)| Op::from_value(v, i)).collect()
	}

	/// The JSON form, the inverse of `from_value`.
	pub fn to_value(&self) -> Value {
		fn s(text: impl Into<String>) -> Value {
			Value::Str(text.into())
		}
		match self {
			Op::Set { collection, id, fields } => Value::obj(vec![("op", s("set")), ("in", s(collection.as_str())), ("id", s(id.clone())), ("fields", fields.clone())]),
			Op::Unset { collection, id, keys } => Value::obj(vec![("op", s("unset")), ("in", s(collection.as_str())), ("id", s(id.clone())), ("keys", Value::Arr(keys.iter().map(|k| s(k.clone())).collect()))]),
			Op::Add { collection, record, before } => Value::obj(vec![("op", s("add")), ("in", s(collection.as_str())), ("record", record.clone()), ("before", before.clone().map(Value::Str).unwrap_or(Value::Null))]),
			Op::Remove { collection, id } => Value::obj(vec![("op", s("remove")), ("in", s(collection.as_str())), ("id", s(id.clone()))]),
			Op::Stage { fields } => Value::obj(vec![("op", s("stage")), ("fields", fields.clone())]),
			Op::Timeline { frame_count } => Value::obj(vec![("op", s("timeline")), ("frameCount", Value::num(*frame_count as f64))]),
			Op::Project { fields } => Value::obj(vec![("op", s("project")), ("fields", fields.clone())]),
		}
	}
}

/// Apply `ops` to the document's active scene, in order, validated against the document model (CONTRACT.md,
/// "patch": ids exist or are new, numbers are finite and inside the Studio's limits, a shot's range lies in the
/// timeline and overlaps no other shot, a protected field is refused). Either every op lands or the document is
/// unchanged; the error names the op (`$.ops[i]`). The rules are per field of a collection, never per record.
pub fn apply(doc: &mut Document, ops: &[Op]) -> KernelResult<()> {
	let mut next = doc.clone();
	for (i, op) in ops.iter().enumerate() {
		apply_one(&mut next, op).map_err(|m| bad(i, &m))?;
	}
	// the whole result is checked once more, so an op that is fine alone but not with the others is refused too
	check_scene(doc, &next).map_err(|(i, m)| bad(i.unwrap_or(ops.len().saturating_sub(1)), &m))?;
	*doc = next;
	Ok(())
}

fn list_mut<'a>(doc: &'a mut Document, collection: Collection) -> Result<&'a mut Vec<Value>, String> {
	let frames = doc.frame_count();
	let scene = doc.scene_mut().ok_or("the document has no scene")?;
	match collection {
		Collection::Objects => scene.get_mut("objects").and_then(Value::as_arr_mut).ok_or_else(|| "the scene has no objects list".into()),
		Collection::Characters => {
			if scene.get("stage").and_then(Value::as_obj).is_none() {
				scene.set("stage", Value::Obj(vec![]));
			}
			let stage = scene.get_mut("stage").ok_or("no stage")?;
			if stage.get("characters").and_then(Value::as_arr).is_none() {
				stage.set("characters", Value::Arr(vec![]));
			}
			stage.get_mut("characters").and_then(Value::as_arr_mut).ok_or_else(|| "no cast list".into())
		}
		Collection::Shots => {
			if scene.get("shotDocument").map(Value::is_null).unwrap_or(true) {
				scene.set("shotDocument", Value::obj(vec![("version", Value::num(crate::model::SHOT_DOCUMENT_VERSION)), ("frameCount", Value::num(frames as f64)), ("waypoints", Value::Arr(vec![])), ("shots", Value::Arr(vec![]))]));
			}
			let sd = scene.get_mut("shotDocument").ok_or("no shot document")?;
			if sd.get("shots").and_then(Value::as_arr).is_none() {
				sd.set("shots", Value::Arr(vec![]));
			}
			sd.get_mut("shots").and_then(Value::as_arr_mut).ok_or_else(|| "no shots list".into())
		}
	}
}

fn id_of(v: &Value) -> Option<&str> {
	v.get("id").and_then(Value::as_str)
}

fn apply_one(doc: &mut Document, op: &Op) -> Result<(), String> {
	match op {
		Op::Set { collection, id, fields } => {
			let fields = fields.as_obj().ok_or("\"fields\" is an object")?;
			if fields.iter().any(|(k, _)| k == "id") {
				return Err("a record's id is not changed by set: remove it and add a new one".into());
			}
			let list = list_mut(doc, *collection)?;
			let row = list.iter_mut().find(|r| id_of(r) == Some(id)).ok_or_else(|| format!("no record {id} in {}", collection.as_str()))?;
			for (k, v) in fields {
				row.set(k, v.clone());
			}
			check_record(*collection, row)?;
		}
		Op::Unset { collection, id, keys } => {
			if keys.iter().any(|k| k == "id") {
				return Err("a record's id is not removed".into());
			}
			let list = list_mut(doc, *collection)?;
			let row = list.iter_mut().find(|r| id_of(r) == Some(id)).ok_or_else(|| format!("no record {id} in {}", collection.as_str()))?;
			for k in keys {
				row.remove(k);
			}
			check_record(*collection, row)?;
		}
		Op::Add { collection, record, before } => {
			if record.as_obj().is_none() {
				return Err("\"record\" is an object with an id".into());
			}
			check_record(*collection, record)?;
			let list = list_mut(doc, *collection)?;
			let id = id_of(record).ok_or("\"record\" is an object with an id")?;
			if id.is_empty() || list.iter().any(|r| id_of(r) == Some(id)) {
				return Err(format!("a record {id} is in {} already: an added record needs a new id", collection.as_str()));
			}
			let at = match before {
				None => list.len(),
				Some(b) => list.iter().position(|r| id_of(r) == Some(b)).ok_or_else(|| format!("no record {b} to add before"))?,
			};
			list.insert(at, record.clone());
		}
		Op::Remove { collection, id } => {
			let list = list_mut(doc, *collection)?;
			let at = list.iter().position(|r| id_of(r) == Some(id)).ok_or_else(|| format!("no record {id} in {}", collection.as_str()))?;
			list.remove(at);
		}
		Op::Stage { fields } => {
			let fields = fields.as_obj().ok_or("\"fields\" is an object")?;
			if let Some((k, _)) = fields.iter().find(|(k, _)| k == "characters" || k == crate::model::KERNEL_BLOCK_KEY) {
				return Err(format!("stage.{k} is not set by a stage op (the cast is edited record by record; the kernel block is the kernel's)"));
			}
			for (k, v) in fields {
				match k.as_str() {
					"shotAspect" if !matches!(v.as_str(), Some("16:9" | "2.39:1" | "9:16" | "1:1" | "4:3" | "12:7" | "fal 480P")) => return Err("stage.shotAspect is one of 16:9, 2.39:1, 9:16, 1:1, 4:3, 12:7, fal 480P".into()),
					"sensorId" if !matches!(v.as_str(), Some("super16" | "super35" | "fullFrame" | "65mm")) => return Err("stage.sensorId is one of super16, super35, fullFrame, 65mm".into()),
					_ => {}
				}
			}
			let scene = doc.scene_mut().ok_or("the document has no scene")?;
			if scene.get("stage").and_then(Value::as_obj).is_none() {
				scene.set("stage", Value::Obj(vec![]));
			}
			let stage = scene.get_mut("stage").ok_or("no stage")?;
			for (k, v) in fields {
				stage.set(k, v.clone());
			}
		}
		Op::Timeline { frame_count } => {
			let shorter = *frame_count < doc.frame_count();
			list_mut(doc, Collection::Shots)?;
			let scene = doc.scene_mut().ok_or("the document has no scene")?;
			if let Some(sd) = scene.get_mut("shotDocument") {
				sd.set("frameCount", Value::num(*frame_count as f64));
				if shorter {
					fit_shots(sd, *frame_count as f64);
				}
			}
		}
		Op::Project { fields } => {
			let fields = fields.as_obj().ok_or("\"fields\" is an object")?;
			if let Some((k, _)) = fields.iter().find(|(k, _)| ["app", "kind", "version", "form", "scenes"].contains(&k.as_str())) {
				return Err(format!("{k} is not set by a project op"));
			}
			for (k, v) in fields {
				doc.root.set(k, v.clone());
			}
		}
	}
	Ok(())
}

/// What the Studio does to the shots when the timeline gets shorter (src/commands/shot.js:170-176 setTimeline over
/// src/shot-authoring.js repairShots and repairKeys): a start past the new end moves to the last frame, of shots
/// that then start on one frame the one stored later stays, each end is cut to the frame before the next start and
/// to the last frame, and each camera key moves into its shot (of keys on one frame the one stored later stays).
/// Nothing else of a shot changes.
fn fit_shots(sd: &mut Value, frames: f64) {
	let Some(list) = sd.get("shots").and_then(Value::as_arr) else { return };
	let last = frames - 1.0;
	let mut candidates: Vec<(f64, Value)> = list.iter().filter_map(|s| s.get("startFrame").and_then(Value::as_finite).map(|a| (crate::math::round(a).max(0.0).min(last), s.clone()))).collect();
	candidates.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
	let mut by_start: Vec<(f64, Value)> = Vec::new();
	for (start, shot) in candidates {
		match by_start.iter_mut().find(|(s, _)| *s == start) {
			Some(slot) => slot.1 = shot,
			None => by_start.push((start, shot)),
		}
	}
	let starts: Vec<f64> = by_start.iter().map(|(s, _)| *s).collect();
	let mut out = Vec::with_capacity(by_start.len());
	for (i, (start, mut shot)) in by_start.into_iter().enumerate() {
		let next = starts.get(i + 1).copied().unwrap_or(frames);
		let stored = shot.get("endFrame").and_then(Value::as_finite).map(crate::math::round).unwrap_or(next - 1.0);
		let end = start.max(last.min(next - 1.0).min(stored));
		shot.set("startFrame", Value::num(start));
		shot.set("endFrame", Value::num(end));
		if let Some(keys) = shot.get("cameraKeys").and_then(Value::as_arr) {
			let mut by_frame: Vec<(f64, Value)> = Vec::new();
			for key in keys {
				let Some(f) = key.get("frame").and_then(Value::as_finite) else { continue };
				let f = crate::math::round(f).min(end).max(start);
				let mut key = key.clone();
				key.set("frame", Value::num(f));
				match by_frame.iter_mut().find(|(g, _)| *g == f) {
					Some(slot) => slot.1 = key,
					None => by_frame.push((f, key)),
				}
			}
			by_frame.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
			shot.set("cameraKeys", Value::Arr(by_frame.into_iter().map(|(_, k)| k).collect()));
		}
		out.push(shot);
	}
	sd.set("shots", Value::Arr(out));
}

fn finite(row: &Value, key: &str) -> Result<Option<f64>, String> {
	match row.get(key) {
		None => Ok(None),
		Some(Value::Num(n)) if n.is_finite() => Ok(Some(*n)),
		Some(_) => Err(format!("{key} is a finite number")),
	}
}
fn within(row: &Value, key: &str, lo: f64, hi: f64) -> Result<(), String> {
	if let Some(v) = finite(row, key)? {
		if v < lo || v > hi {
			return Err(format!("{key} {} is outside {}..{}", crate::json::fmt_number(v), crate::json::fmt_number(lo), crate::json::fmt_number(hi)));
		}
	}
	Ok(())
}
fn hex_color(row: &Value, key: &str, nullable: bool) -> Result<(), String> {
	match row.get(key) {
		None => Ok(()),
		Some(Value::Null) if nullable => Ok(()),
		Some(Value::Str(s)) if s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) => Ok(()),
		Some(_) => Err(format!("{key} is \"#rrggbb\"{}", if nullable { " or null" } else { "" })),
	}
}
fn boolean(row: &Value, key: &str) -> Result<(), String> {
	match row.get(key) {
		None | Some(Value::Bool(_)) => Ok(()),
		Some(_) => Err(format!("{key} is true or false")),
	}
}

/// The fields a record of `collection` must keep for the kernel to read it (CONTRACT.md 4).
fn check_record(collection: Collection, row: &Value) -> Result<(), String> {
	if id_of(row).map(|s| s.is_empty()).unwrap_or(true) {
		return Err("a record needs a text id".into());
	}
	match collection {
		Collection::Objects => {
			within(row, "x", -240.0, 240.0)?;
			within(row, "y", 0.0, 240.0)?;
			within(row, "z", -240.0, 240.0)?;
			for k in ["rot", "rotX", "rotZ"] {
				finite(row, k)?;
			}
			for k in ["scaleX", "scaleY", "scaleZ"] {
				if let Some(v) = finite(row, k)? {
					if v <= 0.0 {
						return Err(format!("{k} is above 0"));
					}
				}
			}
			boolean(row, "hidden")?;
			hex_color(row, "color", true)?;
			if let Some(recipe) = row.get("recipe").filter(|r| !r.is_null()) {
				let parts = recipe.get("parts").and_then(Value::as_arr).ok_or("recipe.parts is a list")?;
				if parts.is_empty() || parts.len() > 48 {
					return Err("recipe.parts holds 1 to 48 parts".into());
				}
				for (i, part) in parts.iter().enumerate() {
					if part.get("id").and_then(Value::as_str).is_none() {
						return Err(format!("recipe.parts[{i}] needs an id"));
					}
					if part.get("shape").and_then(Value::as_str) == Some("box") {
						let size = part.get("size").and_then(Value::as_arr).filter(|s| s.len() == 3).ok_or_else(|| format!("recipe.parts[{i}].size is three numbers"))?;
						if !size.iter().all(|v| v.as_finite().map(|n| (0.001..=240.0).contains(&n)).unwrap_or(false)) {
							return Err(format!("recipe.parts[{i}].size: each extent is 0.001 to 240 m"));
						}
						if let Some(p) = part.get("position") {
							let p = p.as_arr().filter(|s| s.len() == 3).ok_or_else(|| format!("recipe.parts[{i}].position is three numbers"))?;
							if !p.iter().all(|v| v.as_finite().map(|n| n.abs() <= 240.0).unwrap_or(false)) {
								return Err(format!("recipe.parts[{i}].position is within ±240 m"));
							}
						}
					}
				}
			}
		}
		Collection::Characters => {
			within(row, "x", -240.0, 240.0)?;
			within(row, "y", 0.0, 240.0)?;
			within(row, "z", -240.0, 240.0)?;
			finite(row, "rot")?;
			within(row, "scale", 0.2, 3.0)?;
			boolean(row, "hidden")?;
			hex_color(row, "tint", true)?;
			if let Some(p) = row.get("posture") {
				if !matches!(p.as_str(), Some("stand" | "sit" | "lie")) {
					return Err("posture is stand, sit or lie".into());
				}
			}
		}
		Collection::Shots => {
			for k in ["startFrame", "endFrame"] {
				let v = finite(row, k)?.ok_or_else(|| format!("a shot needs {k}"))?;
				if v < 0.0 || v.fract() != 0.0 {
					return Err(format!("{k} is a whole frame from 0"));
				}
			}
			if let Some(subjects) = row.get("subjectIds") {
				if !subjects.as_arr().map(|l| l.iter().all(|v| v.as_str().is_some())).unwrap_or(false) {
					return Err("subjectIds is a list of character ids".into());
				}
			}
		}
	}
	Ok(())
}

/// What holds across records: shot ranges in the timeline without overlap, camera keys inside their shot, a box
/// person's pins in frame order, 8 frames apart, inside the timeline. Only records the patch changed are held to
/// it (every shot when the timeline's length changed: a shorter one fits them first, `fit_shots`), so a document
/// that came in breaking a rule can still be edited elsewhere. `(op index, message)`; the index is not known here.
fn check_scene(before: &Document, doc: &Document) -> Result<(), (Option<usize>, String)> {
	let frames = doc.frame_count() as f64;
	let all = before.frame_count() != doc.frame_count();
	let was = |path: &[&str], row: &Value| -> bool {
		let id = id_of(row);
		before.scene().and_then(|s| s.path(path)).and_then(Value::as_arr).map(|l| l.iter().any(|r| id_of(r) == id && r == row)).unwrap_or(false)
	};
	let scene = doc.scene().ok_or((None, "the document has no scene".to_string()))?;
	let mut ranges: Vec<(f64, f64, String)> = Vec::new();
	for shot in scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).unwrap_or(&[]) {
		let id = id_of(shot).unwrap_or("").to_string();
		let (a, b) = (shot.get("startFrame").and_then(Value::as_f64).unwrap_or(0.0), shot.get("endFrame").and_then(Value::as_f64).unwrap_or(0.0));
		if !all && was(&["shotDocument", "shots"], shot) {
			ranges.push((a, b, id));
			continue;
		}
		if a > b || b > frames - 1.0 {
			return Err((None, format!("shot {id}: frames {}-{} do not lie in the timeline's frames 0-{}", crate::json::fmt_number(a), crate::json::fmt_number(b), crate::json::fmt_number(frames - 1.0))));
		}
		let others: Vec<(f64, f64, String)> = scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).unwrap_or(&[]).iter().filter(|o| id_of(o) != Some(&id)).map(|o| (o.get("startFrame").and_then(Value::as_f64).unwrap_or(0.0), o.get("endFrame").and_then(Value::as_f64).unwrap_or(0.0), id_of(o).unwrap_or("").to_string())).collect();
		if let Some((_, _, other)) = others.iter().find(|(c, d, _)| *c <= b && a <= *d) {
			return Err((None, format!("shot {id} overlaps shot {other}; shots may not overlap")));
		}
		let mut last = -1.0;
		for key in shot.get("cameraKeys").and_then(Value::as_arr).unwrap_or(&[]) {
			let f = key.get("frame").and_then(Value::as_finite).ok_or((None, format!("shot {id}: a camera key needs a frame")))?;
			if f < a || f > b {
				return Err((None, format!("shot {id}: a camera key at frame {} lies outside the shot", crate::json::fmt_number(f))));
			}
			if f <= last {
				return Err((None, format!("shot {id}: camera keys go in frame order, one per frame")));
			}
			last = f;
			let framing = key.get("framing").ok_or((None, format!("shot {id}: a camera key needs a framing")))?;
			let pos = framing.get("pos");
			let ok = ["x", "y", "z"].iter().all(|k| pos.and_then(|p| p.get(k)).and_then(Value::as_finite).is_some()) && ["yaw", "pitch", "fovDeg"].iter().all(|k| framing.get(k).and_then(Value::as_finite).is_some());
			if !ok {
				return Err((None, format!("shot {id}: a camera key's framing is pos {{x, y, z}}, yaw, pitch and fovDeg as numbers")));
			}
		}
		ranges.push((a, b, id));
	}
	for c in scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]) {
		if c.get("model").and_then(Value::as_str) != Some(crate::model::BOX_PERSON_MODEL) {
			continue; // a rig character's path is carried as it is
		}
		// a shorter timeline leaves a pin past it where it is, as the Studio keeps it; a row the patch changed is held
		// to the timeline
		if was(&["stage", "characters"], c) {
			continue;
		}
		let id = id_of(c).unwrap_or("");
		let pins = c.path(&["layer", "waypoints"]).and_then(Value::as_arr).unwrap_or(&[]);
		if pins.len() > 32 {
			return Err((None, format!("{id}: the root path is capped at 32 waypoints")));
		}
		let mut last = 0.0;
		for pin in pins {
			let f = pin.get("frame").and_then(Value::as_finite).ok_or((None, format!("{id}: a pin needs a frame")))?;
			if f < 1.0 || f > frames - 1.0 || f.fract() != 0.0 {
				return Err((None, format!("{id}: a pin's frame {} is outside the root path's frames 1-{}", crate::json::fmt_number(f), crate::json::fmt_number(frames - 1.0))));
			}
			if f <= last {
				return Err((None, format!("{id}: pins go in frame order, one per frame")));
			}
			if f - last < 8.0 {
				return Err((None, format!("{id}: Pins need at least 8 frames (0.3 s) between them — the pin at frame {} is {} after the one before", crate::json::fmt_number(f), crate::json::fmt_number(f - last))));
			}
			last = f;
			for k in ["x", "z"] {
				let v = pin.get(k).and_then(Value::as_finite).ok_or((None, format!("{id}: a pin needs {k}")))?;
				if v.abs() > 11.0 {
					return Err((None, format!("{id}: a pin's {k} {} is outside the root room's ±11 m", crate::json::fmt_number(v))));
				}
			}
		}
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::json;

	#[test]
	fn ops_parse_and_write_back() {
		let text = r#"[{"op":"set","in":"objects","id":"sculpt-k1","fields":{"x":1.5,"rot":90}},{"op":"unset","in":"shots","id":"shot-k1","keys":["subjectIds"]},{"op":"add","in":"characters","record":{"id":"character-k2","model":"proxy-figure"},"before":null},{"op":"remove","in":"shots","id":"shot-k1"},{"op":"stage","fields":{"shotAspect":"2.39:1"}},{"op":"timeline","frameCount":240},{"op":"project","fields":{"name":"Kitchen"}}]"#;
		let ops = Op::list_from_value(&json::parse(text).unwrap()).unwrap();
		assert_eq!(ops.len(), 7);
		assert_eq!(Value::Arr(ops.iter().map(Op::to_value).collect()).to_json(), text);
	}

	#[test]
	fn a_bad_op_names_its_place() {
		let ops = json::parse(r#"[{"op":"remove","in":"shots","id":"a"},{"op":"set","in":"props","id":"a","fields":{}}]"#).unwrap();
		let error = Op::list_from_value(&ops).unwrap_err();
		assert_eq!(error.code, ErrorCode::InvalidArgument);
		assert_eq!(error.path.as_deref(), Some("$.ops[1]"));
	}
}
