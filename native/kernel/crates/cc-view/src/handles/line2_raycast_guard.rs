//! Port of `src/line2-raycast-guard.js` (22 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `installLine2RaycastGuard`.
pub fn install_line2_raycast_guard(_args: &[Value]) -> Value {
	todo!("screen-handles: src/line2-raycast-guard.js installLine2RaycastGuard")
}
