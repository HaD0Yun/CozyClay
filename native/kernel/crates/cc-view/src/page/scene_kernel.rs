//! Port of `src/kernel/scene-kernel.js` (377 lines at 251d40bb), lane screen-page. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `journalRoom`.
pub fn journal_room(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/scene-kernel.js journalRoom")
}

/// JS `createSceneKernel`.
pub fn create_scene_kernel(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/scene-kernel.js createSceneKernel")
}

/// JS `JOURNAL_KEY_PREFIX` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn journal_key_prefix() -> Value {
	todo!("screen-page: src/kernel/scene-kernel.js JOURNAL_KEY_PREFIX")
}

/// JS `JOURNAL_LIMIT`.
pub const JOURNAL_LIMIT: f64 = 2000000.0;

/// JS `STORAGE_ROOM`.
pub const STORAGE_ROOM: f64 = 5000000.0;

/// JS `MIRRORED` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn mirrored() -> Value {
	todo!("screen-page: src/kernel/scene-kernel.js MIRRORED")
}
