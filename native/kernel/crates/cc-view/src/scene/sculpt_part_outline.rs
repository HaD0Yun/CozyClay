//! Port of `src/sculpt-part-outline.jsx` (72 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS component `SculptPartOutline`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn sculpt_part_outline(_props: &Value) -> Value {
	todo!("screen-scene: src/sculpt-part-outline.jsx SculptPartOutline")
}
