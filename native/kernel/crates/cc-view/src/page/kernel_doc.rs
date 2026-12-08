//! Port of `src/kernel/kernel-doc.js` (129 lines at 251d40bb), lane screen-page. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `activeScene`.
pub fn active_scene(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/kernel-doc.js activeScene")
}

/// JS `sceneOps`.
pub fn scene_ops(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/kernel-doc.js sceneOps")
}

/// JS `sceneDifferences`.
pub fn scene_differences(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/kernel-doc.js sceneDifferences")
}

/// JS `applyDelta`.
pub fn apply_delta(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/kernel-doc.js applyDelta")
}

/// JS `frameCountOf`.
pub fn frame_count_of(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/kernel-doc.js frameCountOf")
}

/// JS `recordsOf`.
pub fn records_of(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/kernel-doc.js recordsOf")
}
