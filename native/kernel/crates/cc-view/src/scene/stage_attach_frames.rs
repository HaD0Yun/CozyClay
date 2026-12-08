//! Port of `src/stage-attach-frames.js` (169 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `attachFrameMatrix`.
pub fn attach_frame_matrix(_args: &[Value]) -> Value {
	todo!("screen-scene: src/stage-attach-frames.js attachFrameMatrix")
}

/// JS `sceneObjectMatrix`.
pub fn scene_object_matrix(_args: &[Value]) -> Value {
	todo!("screen-scene: src/stage-attach-frames.js sceneObjectMatrix")
}

/// JS `attachPlacementPatch`.
pub fn attach_placement_patch(_args: &[Value]) -> Value {
	todo!("screen-scene: src/stage-attach-frames.js attachPlacementPatch")
}

/// JS `placeSceneObject`.
pub fn place_scene_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/stage-attach-frames.js placeSceneObject")
}

/// JS `ATTACH_BONE_ROWS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn attach_bone_rows() -> Value {
	todo!("screen-scene: src/stage-attach-frames.js ATTACH_BONE_ROWS")
}

/// JS `attachWorldMatrix` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn attachworldmatrix() -> Value {
	todo!("screen-scene: src/stage-attach-frames.js attachWorldMatrix")
}
