//! Port of `src/cuts.js` (235 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `createShot`.
pub fn create_shot(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js createShot")
}

/// JS `initialShots`.
pub fn initial_shots(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js initialShots")
}

/// JS `shotIndexAtFrame`.
pub fn shot_index_at_frame(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js shotIndexAtFrame")
}

/// JS `shotAtFrame`.
pub fn shot_at_frame(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js shotAtFrame")
}

/// JS `cutAtFrame`.
pub fn cut_at_frame(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js cutAtFrame")
}

/// JS `addShotAtFrame`.
pub fn add_shot_at_frame(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js addShotAtFrame")
}

/// JS `appendShotGrowingTake`.
pub fn append_shot_growing_take(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js appendShotGrowingTake")
}

/// JS `resizeShot`.
pub fn resize_shot(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js resizeShot")
}

/// JS `removeShot`.
pub fn remove_shot(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js removeShot")
}

/// JS `renameShot`.
pub fn rename_shot(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js renameShot")
}

/// JS `reorderShot`.
pub fn reorder_shot(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js reorderShot")
}

/// JS `duplicateShot`.
pub fn duplicate_shot(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js duplicateShot")
}

/// JS `moveCameraKey`.
pub fn move_camera_key(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js moveCameraKey")
}

/// JS `removeCameraKey`.
pub fn remove_camera_key(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js removeCameraKey")
}

/// JS `cameraAtFrame`.
pub fn camera_at_frame(_args: &[Value]) -> Value {
	todo!("screen-camera: src/cuts.js cameraAtFrame")
}
