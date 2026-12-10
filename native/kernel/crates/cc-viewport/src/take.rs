//! The take reads the page's plain modules make of an installed take v3 (lane tr-m3edit), answered by cc-pose's ports
//! of `src/motion3/take-edit.js` (motion3_take_edit.rs) and `src/motion3/take-baked.js` (motion3_take_baked.rs), one
//! synchronous JSON call each (the page's glue is `src/kernel/rig-kernel.js`):
//! - `take.edit` { op, ... }: the timing edit of a take: create { frames }, duration { edit }, layout { edit },
//!   split { edit, frame } (null: unchanged), speed { edit, id, speed }, remove { edit, id } (null: unchanged),
//!   trim { edit, start, end }, remap { keys, previous, next }, identity { edit, frames }, normalize { value, frames },
//!   toSource { edit, frame }, toTimeline { edit, source } (null: cut away), speedForFrames { segment, frames },
//!   trimMin (TRIM_MIN_FRAMES),
//!   render { take } (renderTakeEdit: { frameCount, rot, hips, objects, edit }, or null when the take plays as compiled).
//!   A refusal is an error with the JS's words.
//! - `take.baked` { op: "normalize", value } | { op: "sourcePatch", patch, edit, sourceFrames }: normalizeBaked and
//!   sourcePatch.
use cc_doc::json::Value;
use cc_pose::m::motion3_take_baked::{normalize_baked, source_patch};
use cc_pose::m::motion3_take_edit::{self as te, js};
use cc_pose::trace::TVal;
use std::sync::Arc;

pub const METHODS: [&str; 2] = ["take.edit", "take.baked"];

fn arg(params: &Value, key: &str) -> TVal {
	params.get(key).map(js::from_value).unwrap_or(TVal::Undef)
}
fn num(params: &Value, key: &str) -> f64 {
	params.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn out(v: &TVal) -> Value {
	js::to_value(v)
}

/// A take's number arrays as the typed arrays renderTakeEdit reads.
fn typed(v: &Value, kind: &str) -> TVal {
	match v {
		Value::Arr(a) => TVal::Typed(kind.into(), Arc::new(a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect())),
		other => js::from_value(other),
	}
}

fn take_of(v: &Value) -> TVal {
	let mut t = js::from_value(v);
	if let TVal::Obj(fields) = &mut t {
		for (k, x) in fields.iter_mut() {
			if k == "rot" || k == "hips" {
				*x = typed(v.get(k).unwrap_or(&Value::Null), "Float32Array");
			}
		}
	}
	if let (TVal::Obj(fields), Some(Value::Obj(objects))) = (&mut t, v.get("objects")) {
		let tracks = objects
			.iter()
			.map(|(id, track)| {
				let f = track.as_obj().unwrap_or(&[]).iter().map(|(k, a)| (k.clone(), typed(a, if ["vis", "hold", "world"].contains(&k.as_str()) { "Uint8Array" } else { "Float32Array" }))).collect();
				(id.clone(), TVal::Obj(f))
			})
			.collect();
		if let Some(slot) = fields.iter_mut().find(|(k, _)| k == "objects") {
			slot.1 = TVal::Obj(tracks);
		}
	}
	t
}

fn thrown(e: cc_pose::trace::Thrown) -> String {
	e.message
}

/// One `take.*` request, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	let op = params.get("op").and_then(Value::as_str).unwrap_or("");
	match (method, op) {
		("take.edit", "create") => te::create_take_edit(num(params, "frames")).map(|v| out(&v)).map_err(thrown),
		("take.edit", "duration") => Ok(Value::Num(te::take_edit_duration(&arg(params, "edit")))),
		("take.edit", "layout") => Ok(out(&te::take_edit_layout(&arg(params, "edit")))),
		("take.edit", "split") => Ok(te::split_take_edit(&arg(params, "edit"), num(params, "frame")).map(|v| out(&v)).unwrap_or(Value::Null)),
		("take.edit", "speed") => te::set_segment_speed(&arg(params, "edit"), &arg(params, "id"), num(params, "speed")).map(|v| out(&v)).map_err(thrown),
		("take.edit", "remove") => Ok(te::remove_segment(&arg(params, "edit"), &arg(params, "id")).map(|v| out(&v)).unwrap_or(Value::Null)),
		("take.edit", "trim") => te::trim_take_edit(&arg(params, "edit"), &arg(params, "start"), &arg(params, "end")).map(|v| out(&v)).map_err(thrown),
		("take.edit", "remap") => te::remap_frame_keys(&arg(params, "keys"), &arg(params, "previous"), &arg(params, "next")).map(|v| out(&v)).map_err(thrown),
		("take.edit", "identity") => Ok(Value::Bool(te::is_identity_edit(&arg(params, "edit"), num(params, "frames")))),
		("take.edit", "normalize") => Ok(out(&te::normalize_take_edit(&arg(params, "value"), num(params, "frames")))),
		("take.edit", "toSource") => te::timeline_to_source(&arg(params, "edit"), num(params, "frame")).map(Value::Num).ok_or_else(|| "Cannot read properties of undefined (reading 'timelineEnd')".to_string()),
		("take.edit", "toTimeline") => Ok(te::source_to_timeline(&arg(params, "edit"), num(params, "source")).map(Value::Num).unwrap_or(Value::Null)),
		("take.edit", "speedForFrames") => Ok(Value::Num(te::segment_speed_for_frames(&arg(params, "segment"), num(params, "frames")))),
		("take.edit", "trimMin") => Ok(Value::Num(te::TRIM_MIN_FRAMES)),
		("take.edit", "render") => {
			let take = take_of(params.get("take").unwrap_or(&Value::Null));
			let rendered = te::render_take_edit(&take);
			if !rendered.get("editRendered").truthy() || take.get("editRendered").truthy() {
				return Ok(Value::Null);
			}
			Ok(Value::obj(vec![
				("frameCount", out(rendered.get("frameCount"))),
				("rot", out(rendered.get("rot"))),
				("hips", out(rendered.get("hips"))),
				("objects", out(rendered.get("objects"))),
				("edit", out(rendered.get("edit"))),
			]))
		}
		("take.baked", "normalize") => Ok(out(&normalize_baked(&arg(params, "value")))),
		("take.baked", "sourcePatch") => Ok(out(&source_patch(&arg(params, "patch"), &arg(params, "edit"), num(params, "sourceFrames")))),
		_ => Err(format!("unknown method {method} {op}")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn edits_answer_as_take_edit_js() {
		let edit = call("take.edit", &parse(r#"{"op":"create","frames":48}"#).unwrap()).unwrap();
		assert_eq!(edit, parse(r#"[{"id":"motion-0","sourceStart":0,"sourceEnd":47,"speed":1}]"#).unwrap());
		let split = call("take.edit", &Value::obj(vec![("op", Value::str("split")), ("edit", edit.clone()), ("frame", Value::Num(20.0))])).unwrap();
		assert_eq!(split, parse(r#"[{"id":"motion-0-a","sourceStart":0,"sourceEnd":19,"speed":1},{"id":"motion-0-b","sourceStart":20,"sourceEnd":47,"speed":1}]"#).unwrap());
		let fast = call("take.edit", &Value::obj(vec![("op", Value::str("speed")), ("edit", split.clone()), ("id", Value::str("motion-0-b")), ("speed", Value::Num(2.0))])).unwrap();
		assert_eq!(call("take.edit", &Value::obj(vec![("op", Value::str("duration")), ("edit", fast.clone())])).unwrap(), Value::Num(34.0));
		let bad = call("take.edit", &Value::obj(vec![("op", Value::str("trim")), ("edit", fast), ("start", Value::Num(5.0)), ("end", Value::Num(40.0))]));
		assert_eq!(bad.unwrap_err(), "trim range 5..40 is outside 0..33");
		assert_eq!(call("take.edit", &Value::obj(vec![("op", Value::str("split")), ("edit", edit.clone()), ("frame", Value::Num(0.0))])).unwrap(), Value::Null);
		assert_eq!(call("take.edit", &Value::obj(vec![("op", Value::str("identity")), ("edit", edit), ("frames", Value::Num(48.0))])).unwrap(), Value::Bool(true));
	}

	#[test]
	fn a_take_renders_its_edit() {
		let take = parse(r#"{"frameCount":3,"bones":["Hips"],"rot":[0,0,0,1,0,0,0,1,0,0,0,1],"hips":[0,1,0,1,1,0,2,1,0],"objects":{"cup":{"pos":[0,0,0,1,0,0,2,0,0],"vis":[1,1,0]}},"edit":[{"id":"a","sourceStart":0,"sourceEnd":2,"speed":0.5}]}"#).unwrap();
		let r = call("take.edit", &Value::obj(vec![("op", Value::str("render")), ("take", take.clone())])).unwrap();
		assert_eq!(r.get("frameCount"), Some(&Value::Num(6.0)));
		assert_eq!(r.get("hips").and_then(Value::as_arr).map(|a| a.len()), Some(18));
		assert_eq!(r.get("objects").and_then(|o| o.get("cup")).and_then(|c| c.get("vis")), Some(&parse("[1,1,1,1,0,0]").unwrap()));
		let plain = parse(r#"{"frameCount":3,"bones":[],"rot":[],"hips":[]}"#).unwrap();
		assert_eq!(call("take.edit", &Value::obj(vec![("op", Value::str("render")), ("take", plain)])).unwrap(), Value::Null);
	}
}
