//! Port of `src/camera-rail-head.js` (115 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `cloneRailHead`.
pub fn clone_rail_head(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-head.js cloneRailHead")
}

/// JS `craneMarkTurn`.
pub fn crane_mark_turn(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-head.js craneMarkTurn")
}

/// JS `railTurnAt`.
pub fn rail_turn_at(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-head.js railTurnAt")
}

/// JS `railViewAt`.
pub fn rail_view_at(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-head.js railViewAt")
}

/// JS `applyRailHead`.
pub fn apply_rail_head(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-head.js applyRailHead")
}

/// JS `headFromLook`.
pub fn head_from_look(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-head.js headFromLook")
}

/// JS `railHandTurn`.
pub fn rail_hand_turn(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-head.js railHandTurn")
}

/// JS `railShownPitchDeg`.
pub fn rail_shown_pitch_deg(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-head.js railShownPitchDeg")
}

/// JS `toggleRailHeadFollow`.
pub fn toggle_rail_head_follow(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-rail-head.js toggleRailHeadFollow")
}
