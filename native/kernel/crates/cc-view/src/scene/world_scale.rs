//! Port of `src/world-scale.js` (71 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `setWorldScale`.
pub fn set_world_scale(_args: &[Value]) -> Value {
	todo!("screen-scene: src/world-scale.js setWorldScale")
}

/// JS `WORLD_SCALES` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn world_scales() -> Value {
	todo!("screen-scene: src/world-scale.js WORLD_SCALES")
}

/// JS `WORLD_SCALE` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn world_scale() -> Value {
	todo!("screen-scene: src/world-scale.js WORLD_SCALE")
}

/// JS `WORLD` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn world() -> Value {
	todo!("screen-scene: src/world-scale.js WORLD")
}
