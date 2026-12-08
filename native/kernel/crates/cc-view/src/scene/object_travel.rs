//! Port of `src/object-travel.js` (292 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `travelPose`.
pub fn travel_pose(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-travel.js travelPose")
}

/// JS `trackShown`.
pub fn track_shown(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-travel.js trackShown")
}

/// JS `trackLevel`.
pub fn track_level(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-travel.js trackLevel")
}

/// JS `sceneObjectTravelMatrixAt`.
pub fn scene_object_travel_matrix_at(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-travel.js sceneObjectTravelMatrixAt")
}

/// JS `sceneObjectCarryMatrixAt`.
pub fn scene_object_carry_matrix_at(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-travel.js sceneObjectCarryMatrixAt")
}

/// JS `carriedPointAt`.
pub fn carried_point_at(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-travel.js carriedPointAt")
}

/// JS `sceneObjectsAt`.
pub fn scene_objects_at(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-travel.js sceneObjectsAt")
}
