//! Port of `src/sculpt-pick.js` (53 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `pickSculptPart`.
pub fn pick_sculpt_part(_args: &[Value]) -> Value {
	todo!("screen-handles: src/sculpt-pick.js pickSculptPart")
}

/// JS `sculptPartTree`.
pub fn sculpt_part_tree(_args: &[Value]) -> Value {
	todo!("screen-handles: src/sculpt-pick.js sculptPartTree")
}

/// JS `sculptPartMeshIds`.
pub fn sculpt_part_mesh_ids(_args: &[Value]) -> Value {
	todo!("screen-handles: src/sculpt-pick.js sculptPartMeshIds")
}

/// JS `overlayOwnsEscape`.
pub fn overlay_owns_escape(_args: &[Value]) -> Value {
	todo!("screen-handles: src/sculpt-pick.js overlayOwnsEscape")
}
