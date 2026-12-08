//! Port of `src/room.jsx` (191 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS component `Room`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn room(_props: &Value) -> Value {
	todo!("screen-scene: src/room.jsx Room")
}

/// JS `keyLightColor`.
pub fn key_light_color(_args: &[Value]) -> Value {
	todo!("screen-scene: src/room.jsx keyLightColor")
}

/// JS component `StageLights`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn stage_lights(_props: &Value) -> Value {
	todo!("screen-scene: src/room.jsx StageLights")
}

/// JS `STAGE_SIZE`.
pub const STAGE_SIZE: f64 = 500.0;

/// JS component `StageAtmosphere`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn stage_atmosphere(_props: &Value) -> Value {
	todo!("screen-scene: src/room.jsx StageAtmosphere")
}
