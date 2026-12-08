//! Port of `src/camera-block.js` (170 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `cameraRoll`.
pub fn camera_roll(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-block.js cameraRoll")
}

/// JS `railShotFields`.
pub fn rail_shot_fields(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-block.js railShotFields")
}

/// JS `createCameraBlock`.
pub fn create_camera_block(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-block.js createCameraBlock")
}

/// JS `cloneCameraBlock`.
pub fn clone_camera_block(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-block.js cloneCameraBlock")
}

/// JS `updateCameraBlock`.
pub fn update_camera_block(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-block.js updateCameraBlock")
}

/// JS `removeCameraRail`.
pub fn remove_camera_rail(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-block.js removeCameraRail")
}
