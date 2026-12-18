//! Port of `src/crane-turn-rings.jsx` (185 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS component `CraneTurnRings`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn crane_turn_rings(_props: &Value) -> Value {
	todo!("screen-handles: src/crane-turn-rings.jsx CraneTurnRings")
}
