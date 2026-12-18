//! Port of `src/part-colours.js` (115 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `paletteViolations`.
pub fn palette_violations(_args: &[Value]) -> Value {
	todo!("screen-scene: src/part-colours.js paletteViolations")
}

/// JS `partForBone`.
pub fn part_for_bone(_args: &[Value]) -> Value {
	todo!("screen-scene: src/part-colours.js partForBone")
}

/// JS `applyPartColours`.
pub fn apply_part_colours(_args: &[Value]) -> Value {
	todo!("screen-scene: src/part-colours.js applyPartColours")
}

/// JS `PART_COLOURS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn part_colours() -> Value {
	todo!("screen-scene: src/part-colours.js PART_COLOURS")
}
