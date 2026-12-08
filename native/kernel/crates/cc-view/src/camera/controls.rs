//! Port of `src/controls.jsx` (384 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `forwardFrom`.
pub fn forward_from(_args: &[Value]) -> Value {
	todo!("screen-camera: src/controls.jsx forwardFrom")
}

/// JS `aimAt`.
pub fn aim_at(_args: &[Value]) -> Value {
	todo!("screen-camera: src/controls.jsx aimAt")
}

/// JS component `FlyControls`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn fly_controls(_props: &Value) -> Value {
	todo!("screen-camera: src/controls.jsx FlyControls")
}
