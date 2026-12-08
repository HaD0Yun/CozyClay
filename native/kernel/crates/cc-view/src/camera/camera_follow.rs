//! Port of `src/camera-follow.js` (576 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `aimAngles`.
pub fn aim_angles(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-follow.js aimAngles")
}

/// JS `followFramingFromCamera`.
pub fn follow_framing_from_camera(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-follow.js followFramingFromCamera")
}

/// JS `travelDirections`.
pub fn travel_directions(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-follow.js travelDirections")
}

/// JS `buildFollowTrack`.
pub fn build_follow_track(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-follow.js buildFollowTrack")
}

/// JS `craneHeightAt`.
pub fn crane_height_at(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-follow.js craneHeightAt")
}

/// JS `simplifyStroke`.
pub fn simplify_stroke(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-follow.js simplifyStroke")
}

/// JS `buildRail`.
pub fn build_rail(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-follow.js buildRail")
}

/// JS `railPoint`.
pub fn rail_point(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-follow.js railPoint")
}

/// JS `buildRailFollowTrack`.
pub fn build_rail_follow_track(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-follow.js buildRailFollowTrack")
}

/// JS `prepareRailBend`.
pub fn prepare_rail_bend(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-follow.js prepareRailBend")
}

/// JS `followFixedTimestep`.
pub fn follow_fixed_timestep(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-follow.js followFixedTimestep")
}

/// JS `FOLLOW_DEFAULTS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn follow_defaults() -> Value {
	todo!("screen-camera: src/camera-follow.js FOLLOW_DEFAULTS")
}
