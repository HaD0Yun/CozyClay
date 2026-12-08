//! Port of `src/held-object-pose.js` (175 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `trackedMoverOf`.
pub fn tracked_mover_of(_args: &[Value]) -> Value {
	todo!("screen-scene: src/held-object-pose.js trackedMoverOf")
}

/// JS `editKindAt`.
pub fn edit_kind_at(_args: &[Value]) -> Value {
	todo!("screen-scene: src/held-object-pose.js editKindAt")
}

/// JS `drawnPose`.
pub fn drawn_pose(_args: &[Value]) -> Value {
	todo!("screen-scene: src/held-object-pose.js drawnPose")
}

/// JS `rootTrackPose`.
pub fn root_track_pose(_args: &[Value]) -> Value {
	todo!("screen-scene: src/held-object-pose.js rootTrackPose")
}

/// JS `movedRootPose`.
pub fn moved_root_pose(_args: &[Value]) -> Value {
	todo!("screen-scene: src/held-object-pose.js movedRootPose")
}

/// JS `hingedRootPose`.
pub fn hinged_root_pose(_args: &[Value]) -> Value {
	todo!("screen-scene: src/held-object-pose.js hingedRootPose")
}

/// JS `dragTravel`.
pub fn drag_travel(_args: &[Value]) -> Value {
	todo!("screen-scene: src/held-object-pose.js dragTravel")
}

/// JS `withPreview`.
pub fn with_preview(_args: &[Value]) -> Value {
	todo!("screen-scene: src/held-object-pose.js withPreview")
}

/// JS `keyObjectArgs`.
pub fn key_object_args(_args: &[Value]) -> Value {
	todo!("screen-scene: src/held-object-pose.js keyObjectArgs")
}

/// JS `tipTrail`.
pub fn tip_trail(_args: &[Value]) -> Value {
	todo!("screen-scene: src/held-object-pose.js tipTrail")
}

/// JS `dragTurn`.
pub fn drag_turn(_args: &[Value]) -> Value {
	todo!("screen-scene: src/held-object-pose.js dragTurn")
}
