//! Port of `src/draft-ghost.js` (52 lines at 251d40bb), lane screen-page. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `draftGhostState`.
pub fn draft_ghost_state(_args: &[Value]) -> Value {
	todo!("screen-page: src/draft-ghost.js draftGhostState")
}

/// JS `setDraftGhostShown`.
pub fn set_draft_ghost_shown(_args: &[Value]) -> Value {
	todo!("screen-page: src/draft-ghost.js setDraftGhostShown")
}

/// JS `DRAFT_GHOST_COLOR` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn draft_ghost_color() -> Value {
	todo!("screen-page: src/draft-ghost.js DRAFT_GHOST_COLOR")
}

/// JS `DRAFT_GHOST_OPACITY`.
pub const DRAFT_GHOST_OPACITY: f64 = 0.42;

/// JS `DRAFT_GHOST_FADE_MS`.
pub const DRAFT_GHOST_FADE_MS: f64 = 1200.0;

/// JS `DRAFT_GHOST_STALE_MS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn draft_ghost_stale_ms() -> Value {
	todo!("screen-page: src/draft-ghost.js DRAFT_GHOST_STALE_MS")
}

/// JS `draftLabel`.
pub fn draft_label(_args: &[Value]) -> Value {
	todo!("screen-page: src/draft-ghost.js draftLabel")
}

/// JS `draftGhostShown`.
pub fn draft_ghost_shown(_args: &[Value]) -> Value {
	todo!("screen-page: src/draft-ghost.js draftGhostShown")
}

/// JS `useDraftGhostShown`.
pub fn use_draft_ghost_shown(_args: &[Value]) -> Value {
	todo!("screen-page: src/draft-ghost.js useDraftGhostShown")
}
