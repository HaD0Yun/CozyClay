//! Port of `src/object-path.js` (468 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// What `objectTransformAt` answers: the route's point, its heading (when the record faces its travel) and lean.
#[derive(Debug, Clone, Copy)]
pub struct At {
	pub x: f64,
	pub y: f64,
	pub z: f64,
	pub rot: Option<f64>,
	pub bank: f64,
	pub pitch: f64,
}

/// JS `objectTransformAt(object, frame, take)` (take: the timeline's frame count).
pub fn object_transform_at(object: &Value, frame: f64, frame_count: f64) -> Option<At> {
	if object.get("path").map_or(true, Value::is_null) {
		return None;
	}
	let _ = (frame, frame_count);
	todo!("screen-scene: src/object-path.js objectTransformAt (routes)")
}

/// JS `createObjectPath`.
pub fn create_object_path(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js createObjectPath")
}

/// JS `translateObjectPath`.
pub fn translate_object_path(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js translateObjectPath")
}

/// JS `pathCurvePointBetween`.
pub fn path_curve_point_between(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js pathCurvePointBetween")
}

/// JS `pathMarks`.
pub fn path_marks(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js pathMarks")
}

/// JS `pathMarkFractions`.
pub fn path_mark_fractions(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js pathMarkFractions")
}

/// JS `insertPathMark`.
pub fn insert_path_mark(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js insertPathMark")
}

/// JS `pathLeanAt`.
pub fn path_lean_at(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js pathLeanAt")
}

/// JS `pathPointAtFraction`.
pub fn path_point_at_fraction(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js pathPointAtFraction")
}

/// JS `nearestPathFraction`.
pub fn nearest_path_fraction(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js nearestPathFraction")
}

/// JS `pathCurve`.
pub fn path_curve(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js pathCurve")
}

/// JS `pathMetrics`.
pub fn path_metrics(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js pathMetrics")
}

/// JS `pathProgressAt`.
pub fn path_progress_at(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js pathProgressAt")
}



/// JS `strokeToPathPoints`.
pub fn stroke_to_path_points(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-path.js strokeToPathPoints")
}

/// JS `MAX_PATH_POINTS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn max_path_points() -> Value {
	todo!("screen-scene: src/object-path.js MAX_PATH_POINTS")
}

/// JS `MAX_PATH_MARKS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn max_path_marks() -> Value {
	todo!("screen-scene: src/object-path.js MAX_PATH_MARKS")
}

/// JS `MARK_GAP` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn mark_gap() -> Value {
	todo!("screen-scene: src/object-path.js MARK_GAP")
}

/// JS `MAX_PATH_LEAN` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn max_path_lean() -> Value {
	todo!("screen-scene: src/object-path.js MAX_PATH_LEAN")
}

/// JS `STROKE_MAX_POINTS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn stroke_max_points() -> Value {
	todo!("screen-scene: src/object-path.js STROKE_MAX_POINTS")
}
