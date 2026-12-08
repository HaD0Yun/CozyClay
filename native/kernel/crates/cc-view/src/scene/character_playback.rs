//! Port of `src/character-playback.js` (71 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `canonicalFrame`.
pub fn canonical_frame(_args: &[Value]) -> Value {
	todo!("screen-scene: src/character-playback.js canonicalFrame")
}

/// JS `restoreImportedBind`.
pub fn restore_imported_bind(_args: &[Value]) -> Value {
	todo!("screen-scene: src/character-playback.js restoreImportedBind")
}

/// JS `playTakeFrame`.
pub fn play_take_frame(_args: &[Value]) -> Value {
	todo!("screen-scene: src/character-playback.js playTakeFrame")
}
