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
/// unchanged; the error names the op (`$.ops[i]`). Core lane.
pub fn apply(_doc: &mut Document, _ops: &[Op]) -> KernelResult<()> {
	Err(KernelError::not_built("cc_doc::ops::apply"))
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
