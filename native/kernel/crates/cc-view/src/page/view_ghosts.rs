//! Port of `src/view-ghosts.js` (97 lines at 251d40bb), lane screen-page. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `normalizeGhostSettings`.
pub fn normalize_ghost_settings(_args: &[Value]) -> Value {
	todo!("screen-page: src/view-ghosts.js normalizeGhostSettings")
}

/// JS `setGhostSettings`.
pub fn set_ghost_settings(_args: &[Value]) -> Value {
	todo!("screen-page: src/view-ghosts.js setGhostSettings")
}

/// JS `describeGhosts`.
pub fn describe_ghosts(_args: &[Value]) -> Value {
	todo!("screen-page: src/view-ghosts.js describeGhosts")
}

/// JS `ghostFrames`.
pub fn ghost_frames(_args: &[Value]) -> Value {
	todo!("screen-page: src/view-ghosts.js ghostFrames")
}

/// JS `ghostLook`.
pub fn ghost_look(_args: &[Value]) -> Value {
	todo!("screen-page: src/view-ghosts.js ghostLook")
}

/// JS `takeKeyFrames`.
pub fn take_key_frames(_args: &[Value]) -> Value {
	todo!("screen-page: src/view-ghosts.js takeKeyFrames")
}

/// JS `GHOST_MODES` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn ghost_modes() -> Value {
	todo!("screen-page: src/view-ghosts.js GHOST_MODES")
}

/// JS `GHOST_COUNT` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn ghost_count() -> Value {
	todo!("screen-page: src/view-ghosts.js GHOST_COUNT")
}

/// JS `GHOST_STEP` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn ghost_step() -> Value {
	todo!("screen-page: src/view-ghosts.js GHOST_STEP")
}

/// JS `GHOST_COLORS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn ghost_colors() -> Value {
	todo!("screen-page: src/view-ghosts.js GHOST_COLORS")
}

/// JS `ghostSettings`.
pub fn ghost_settings(_args: &[Value]) -> Value {
	todo!("screen-page: src/view-ghosts.js ghostSettings")
}

/// JS `sheetGhostSettings`.
pub fn sheet_ghost_settings(_args: &[Value]) -> Value {
	todo!("screen-page: src/view-ghosts.js sheetGhostSettings")
}

/// JS `useGhostSettings`.
pub fn use_ghost_settings(_args: &[Value]) -> Value {
	todo!("screen-page: src/view-ghosts.js useGhostSettings")
}
