//! Port of `src/draft-ghost.jsx` (129 lines at 251d40bb), lane screen-page. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS component `DraftGhost`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn draft_ghost(_props: &Value) -> Value {
	todo!("screen-page: src/draft-ghost.jsx DraftGhost")
}
