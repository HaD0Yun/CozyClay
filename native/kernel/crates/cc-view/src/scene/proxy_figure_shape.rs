//! Port of `src/proxy-figure-shape.js` (28 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `boxPersonBox`.
pub fn box_person_box(_args: &[Value]) -> Value {
	todo!("screen-scene: src/proxy-figure-shape.js boxPersonBox")
}

/// JS `proxyHipLift`.
pub fn proxy_hip_lift(_args: &[Value]) -> Value {
	todo!("screen-scene: src/proxy-figure-shape.js proxyHipLift")
}

/// JS `BOX_WIDTH`.
pub const BOX_WIDTH: f64 = 0.5;

/// JS `BOX_DEPTH`.
pub const BOX_DEPTH: f64 = 0.22;

/// JS `BOX_HEIGHT`.
pub const BOX_HEIGHT: f64 = 1.7;

/// JS `BOX_SIT_HEIGHT`.
pub const BOX_SIT_HEIGHT: f64 = 0.9;
