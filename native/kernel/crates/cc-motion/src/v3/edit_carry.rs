//! src/motion3/edit-carry.js: a take's timing edit (take-edit: cuts, segment speeds, removed segments, a trim) carried
//! onto the next take compiled for the same character, so a recompile does not throw away timing the user (or the
//! agent) set on the take it replaces. The segments keep their source frames: the same frame count keeps the edit as
//! it is; on another count a segment that ran to the old last frame runs to the new one, segments past the new end drop
//! out and one across it is clipped. The take-edit functions are cc-pose's port (motion3_take_edit.rs).
use crate::v3::jsv::{self, num_string};
use cc_doc::Value;
use cc_pose::m::motion3_compiler_skeleton::tval_of_json;
use cc_pose::m::motion3_take_edit::{is_identity_edit, normalize_take_edit};
use cc_pose::m::motion_ik::tval_to_value;
use cc_pose::trace::TVal;

const RESET: &str = "motion.resetTiming plays the take as compiled";

/// carryEdit(edit, oldFrames, newFrames) -> None (nothing to carry) | { edit (null: dropped), note }.
pub fn carry_edit(edit: &Value, old_frames: f64, new_frames: f64) -> Option<Value> {
	let previous = normalize_take_edit(&tval_of_json(edit), old_frames);
	if !previous.truthy() || is_identity_edit(&previous, old_frames) {
		return None;
	}
	let TVal::Arr(segments) = &previous else { return None };
	let answer = |edit: Value, note: String| Some(Value::obj(vec![("edit", edit), ("note", Value::Str(note))]));
	if old_frames == new_frames {
		return answer(tval_to_value(&previous), format!("kept the timing edit of the take it replaced ({} segments); {RESET}", segments.len()));
	}
	let last = new_frames - 1.0;
	let fin = segments.len() - 1;
	let next: Vec<TVal> = segments
		.iter()
		.enumerate()
		.map(|(i, segment)| {
			let end = segment.get("sourceEnd").num();
			let to = if i == fin && end == old_frames - 1.0 { last } else { jsv::min(end, last) };
			let TVal::Obj(fields) = segment else { return segment.clone() };
			let mut fields = fields.clone();
			match fields.iter_mut().find(|(k, _)| k == "sourceEnd") {
				Some(slot) => slot.1 = TVal::Num(to),
				None => fields.push(("sourceEnd".into(), TVal::Num(to))),
			}
			TVal::Obj(fields)
		})
		.filter(|segment| segment.get("sourceStart").num() <= segment.get("sourceEnd").num())
		.collect();
	let next = TVal::Arr(next);
	if !matches!(&next, TVal::Arr(a) if !a.is_empty()) || is_identity_edit(&next, new_frames) {
		return answer(Value::Null, format!("dropped the timing edit of the take it replaced: nothing of it is left on the new {} frames (it had {})", num_string(new_frames), num_string(old_frames)));
	}
	let n = match &next { TVal::Arr(a) => a.len(), _ => 0 };
	answer(tval_to_value(&next), format!("kept the timing edit of the take it replaced ({n} segments) on the new {} frames (it had {}); {RESET}", num_string(new_frames), num_string(old_frames)))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn carries_as_the_js() {
		let edit = parse(r#"[{"id":"s0","sourceStart":0,"sourceEnd":49,"speed":1},{"id":"s1","sourceStart":50,"sourceEnd":99,"speed":0.5}]"#).unwrap();
		let same = carry_edit(&edit, 100.0, 100.0).unwrap();
		assert_eq!(same.get("note").and_then(Value::as_str), Some("kept the timing edit of the take it replaced (2 segments); motion.resetTiming plays the take as compiled"));
		let longer = carry_edit(&edit, 100.0, 120.0).unwrap();
		assert_eq!(longer.get("edit").unwrap().to_json(), r#"[{"id":"s0","sourceStart":0,"sourceEnd":49,"speed":1},{"id":"s1","sourceStart":50,"sourceEnd":119,"speed":0.5}]"#);
		let gone = carry_edit(&edit, 100.0, 40.0).unwrap();
		// node: the one segment left (0..39 at speed 1) plays the 40 frames as compiled, so it is dropped
		assert_eq!(gone.to_json(), r#"{"edit":null,"note":"dropped the timing edit of the take it replaced: nothing of it is left on the new 40 frames (it had 100)"}"#);
		assert_eq!(longer.get("note").and_then(Value::as_str), Some("kept the timing edit of the take it replaced (2 segments) on the new 120 frames (it had 100); motion.resetTiming plays the take as compiled"));
		assert!(carry_edit(&Value::Null, 100.0, 100.0).is_none());
	}
}
