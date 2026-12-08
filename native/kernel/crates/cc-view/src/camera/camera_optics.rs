//! Port of `src/camera-optics.js` (40 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `repairOptics`.
pub fn repair_optics(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-optics.js repairOptics")
}

/// JS `applyCameraOptics`.
pub fn apply_camera_optics(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-optics.js applyCameraOptics")
}

/// JS `focusDistance`.
pub fn focus_distance(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-optics.js focusDistance")
}
