//! Port of `src/object-colors.js` (98 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `normalizeObjectColor`.
pub fn normalize_object_color(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-colors.js normalizeObjectColor")
}

/// JS `rememberObjectColor`.
pub fn remember_object_color(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-colors.js rememberObjectColor")
}

/// JS `readStoredObjectColors`.
pub fn read_stored_object_colors(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-colors.js readStoredObjectColors")
}

/// JS `writeStoredObjectColors`.
pub fn write_stored_object_colors(_args: &[Value]) -> Value {
	todo!("screen-scene: src/object-colors.js writeStoredObjectColors")
}

/// JS `GREY_BOX` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn grey_box() -> Value {
	todo!("screen-scene: src/object-colors.js GREY_BOX")
}

/// JS `OBJECT_COLORS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn object_colors() -> Value {
	todo!("screen-scene: src/object-colors.js OBJECT_COLORS")
}
