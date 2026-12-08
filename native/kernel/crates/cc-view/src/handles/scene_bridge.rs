//! The calls the handles make into screen-scene's ports, in one place. The scene lane ran beside this one and types
//! its functions as it ports them; at the join only this file changes to its signatures (the join patch in the
//! lane's notes does that). Each function names the JS it stands for.

use cc_doc::json::Value;

/// root-path.js `placementAt(character, frame, { takeRoot })` as `{ x, z, rot, ... }`. Its early return (a row that
/// is neither keyed nor a proxy figure and has no take root stands where the row says) reads nothing else.
pub fn placement_at(entry: &Value, frame: u32, take_root: Option<Value>) -> Value {
	let keyed = entry.get("placementKeys").and_then(Value::as_arr).is_some_and(|k| !k.is_empty());
	let proxy = entry.get("model").and_then(Value::as_str) == Some("proxy-figure");
	if take_root.is_none() && !keyed && !proxy {
		return entry.clone();
	}
	let opts = Value::obj(vec![("takeRoot", take_root.unwrap_or(Value::Null))]);
	crate::scene::root_path::placement_at(&[entry.clone(), Value::Num(frame as f64), opts])
}

/// sample-at.js `sampleAt({ frameCount, motion: clip }, null, frame).subject`: the take's root at `frame`.
pub fn take_root(clip: &Value, frame: u32) -> Value {
	let frames = clip.get("frames").cloned().unwrap_or(Value::Null);
	let sample = crate::scene::sample_at::sample_at(&[Value::obj(vec![("frameCount", frames), ("motion", clip.clone())]), Value::Null, Value::Num(frame as f64)]);
	sample.get("subject").cloned().unwrap_or(Value::Null)
}

/// The active character's take as the motion layer compiled it (`motion`: `{ frames, hips }`), or None. Until the
/// join, the session hands takes in (`Handles::clips`); after it, screen-scene's `compile_take_source` of the row's
/// `motionTake`.
pub fn clip_of(entry: &Value, handed: &[(String, Value)]) -> Option<Value> {
	let id = entry.get("id").and_then(Value::as_str)?;
	handed.iter().find(|(c, _)| c == id).map(|(_, v)| v.clone())
}

/// object-path.js `translateObjectPath(path, delta)`: the normalized route moved bodily, or null.
pub fn translate_object_path(path: &Value, delta: [f64; 3]) -> Value {
	let d = Value::obj(vec![("x", Value::Num(delta[0])), ("y", Value::Num(delta[1])), ("z", Value::Num(delta[2]))]);
	crate::scene::object_path::translate_object_path(&[path.clone(), d])
}
