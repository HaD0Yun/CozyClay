//! The calls the handles make into screen-scene's ports, in one place (the join version: screen-scene's typed
//! functions at eb6cdd40). Each function names the JS it stands for.

use cc_doc::json::Value;

/// root-path.js `placementAt(character, frame, { takeRoot })` as `{ x, z, rot }`. screen-scene ports it without a
/// take root (a take v3 has none: sample-at.js rootAt answers null without `motion.rootPos`).
pub fn placement_at(entry: &Value, frame: u32, _take_root: Option<Value>) -> Value {
	let p = crate::scene::root_path::placement_at(entry, frame as f64);
	Value::obj(vec![("x", Value::Num(p.x)), ("z", Value::Num(p.z)), ("rot", Value::Num(p.rot))])
}

/// sample-at.js `sampleAt({ frameCount, motion: clip }, null, frame).subject`: null for a take v3 (no `rootPos`),
/// the only takes the motion layer compiles here.
pub fn take_root(clip: &Value, _frame: u32) -> Value {
	if clip.get("rootPos").is_some() {
		todo!("screen-scene: sample-at.js rootAt for a clip with a root channel")
	}
	Value::Null
}

/// The active character's take as the motion layer compiles it (take-source.js `compileTakeSource`:
/// `{ ...take, frames: take.frameCount }`), from the row's `motionTake`; None where screen-scene does not compile it
/// (a motion3 spec).
pub fn clip_of(entry: &Value, _handed: &[(String, Value)]) -> Option<Value> {
	let source = entry.get("motionTake").filter(|m| !m.is_null())?;
	let take = crate::scene::character_playback::compile_take_source(source)?;
	Some(Value::obj(vec![
		("frames", Value::Num(take.frame_count as f64)),
		("hips", Value::Arr(take.hips.iter().map(|h| Value::Num(*h as f64)).collect())),
	]))
}

/// object-path.js `translateObjectPath(path, delta)`: the normalized route moved bodily (the record createObjectPath
/// returns: points, marks, timing or null, speed, faceTravel, loop, extend), or null.
pub fn translate_object_path(path: &Value, delta: [f64; 3]) -> Value {
	use crate::scene::object_path as op;
	match op::translate_object_path(path, delta[0], delta[1], delta[2]) {
		Some(p) => path_value(&p),
		None => Value::Null,
	}
}

/// object-path.js `createObjectPath(value)` as the record stores it (null when it refuses the value).
pub fn create_object_path(value: &Value) -> Value {
	crate::scene::object_path::create_object_path(value).map_or(Value::Null, |p| path_value(&p))
}

/// A normalized route as its record.
pub fn path_value(p: &crate::scene::object_path::ObjectPath) -> Value {
	let num = Value::Num;
	let points = Value::Arr(p.points.iter().map(|q| Value::obj(vec![("x", num(q.x)), ("y", num(q.y)), ("z", num(q.z))])).collect());
	let marks = Value::Arr(p.marks.iter().map(|m| Value::obj(vec![("t", num(m.t)), ("bank", num(m.bank)), ("pitch", num(m.pitch))])).collect());
	let timing = p.timing.as_ref().map_or(Value::Null, |t| {
		Value::obj(vec![
			("cuts", Value::Arr(t.cuts.iter().map(|(ct, cd)| Value::obj(vec![("t", num(*ct)), ("d", num(*cd))])).collect())),
			("envelopes", Value::Arr(t.envelopes.iter().map(|e| Value::Arr(e.iter().map(|v| num(*v)).collect())).collect())),
		])
	});
	Value::obj(vec![
		("points", points),
		("marks", marks),
		("timing", timing),
		("speed", num(p.speed)),
		("faceTravel", Value::Bool(p.face_travel)),
		("loop", Value::Bool(p.r#loop)),
		("extend", Value::Bool(p.extend)),
	])
}
