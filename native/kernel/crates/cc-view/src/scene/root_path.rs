//! Port of `src/root-path.js` (100 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `sampleRootPath`.
pub fn sample_root_path(_args: &[Value]) -> Value {
	todo!("screen-scene: src/root-path.js sampleRootPath")
}

/// JS `resolveCharacterPlacement`.
pub fn resolve_character_placement(_args: &[Value]) -> Value {
	todo!("screen-scene: src/root-path.js resolveCharacterPlacement")
}

/// JS `placementAt`.
pub fn placement_at(_args: &[Value]) -> Value {
	todo!("screen-scene: src/root-path.js placementAt")
}

/// JS `PIN_TRANSITION_SECONDS`.
pub const PIN_TRANSITION_SECONDS: f64 = 0.5;
