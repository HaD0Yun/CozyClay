//! Port of `src/rail-dot-drag.js` (23 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `floorDragStart`.
pub fn floor_drag_start(_args: &[Value]) -> Value {
	todo!("screen-handles: src/rail-dot-drag.js floorDragStart")
}
