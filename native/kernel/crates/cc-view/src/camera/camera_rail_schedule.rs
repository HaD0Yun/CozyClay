//! Port of `src/camera-rail-schedule.js` (182 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `isRailUsable`.
pub fn is_rail_usable(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js isRailUsable")
}

/// JS `defaultRailRange`.
pub fn default_rail_range(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js defaultRailRange")
}

/// JS `railFollowForNewGeometry`.
pub fn rail_follow_for_new_geometry(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js railFollowForNewGeometry")
}

/// JS `clampRailRange`.
pub fn clamp_rail_range(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js clampRailRange")
}

/// JS `moveRailRange`.
pub fn move_rail_range(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js moveRailRange")
}

/// JS `resizeRailRange`.
pub fn resize_rail_range(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js resizeRailRange")
}

/// JS `resolveRailSchedule`.
pub fn resolve_rail_schedule(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js resolveRailSchedule")
}

/// JS `activeAt`.
pub fn active_at(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js activeAt")
}

/// JS `railCameraOwner`.
pub fn rail_camera_owner(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js railCameraOwner")
}

/// JS `RAIL_FOLLOW_MIN_FRAMES`.
pub const RAIL_FOLLOW_MIN_FRAMES: f64 = 10.0;

/// JS `RAIL_SCHEDULE_NONE` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn rail_schedule_none() -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js RAIL_SCHEDULE_NONE")
}

/// JS `RAIL_SCHEDULE_TOO_SHORT` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn rail_schedule_too_short() -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js RAIL_SCHEDULE_TOO_SHORT")
}

/// JS `RAIL_SCHEDULE_OFF` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn rail_schedule_off() -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js RAIL_SCHEDULE_OFF")
}

/// JS `RAIL_SCHEDULE_RANGE` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn rail_schedule_range() -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js RAIL_SCHEDULE_RANGE")
}

/// JS `RAIL_SCHEDULE_LEGACY` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn rail_schedule_legacy() -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js RAIL_SCHEDULE_LEGACY")
}

/// JS `RAIL_OWNER_NONE` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn rail_owner_none() -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js RAIL_OWNER_NONE")
}

/// JS `RAIL_OWNER_RAIL` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn rail_owner_rail() -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js RAIL_OWNER_RAIL")
}

/// JS `RAIL_OWNER_KEYS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn rail_owner_keys() -> Value {
	todo!("screen-camera: src/camera-rail-schedule.js RAIL_OWNER_KEYS")
}
