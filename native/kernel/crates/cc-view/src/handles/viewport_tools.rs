//! Port of `src/viewport-tools.js` (25 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `viewportTools`.
pub fn viewport_tools(_args: &[Value]) -> Value {
	todo!("screen-handles: src/viewport-tools.js viewportTools")
}

/// JS `setViewportTool`.
pub fn set_viewport_tool(_args: &[Value]) -> Value {
	todo!("screen-handles: src/viewport-tools.js setViewportTool")
}

/// JS `toggleViewportTool`.
pub fn toggle_viewport_tool(_args: &[Value]) -> Value {
	todo!("screen-handles: src/viewport-tools.js toggleViewportTool")
}

/// JS `useViewportTools`.
pub fn use_viewport_tools(_args: &[Value]) -> Value {
	todo!("screen-handles: src/viewport-tools.js useViewportTools")
}
