//! Port of `src/scene-light-place.js` (121 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `placeObjectLook`.
pub fn place_object_look(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-light-place.js placeObjectLook")
}

/// JS `SHADOW_FAR`.
pub const SHADOW_FAR: f64 = 40.0;

/// JS `aimAtFor`.
pub fn aim_at_for(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-light-place.js aimAtFor")
}
