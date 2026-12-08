//! Port of `src/stage-canvas-rigs.jsx` (375 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS component `ShotRig`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn shot_rig(_props: &Value) -> Value {
	todo!("screen-camera: src/stage-canvas-rigs.jsx ShotRig")
}

/// JS component `MoveRig`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn move_rig(_props: &Value) -> Value {
	todo!("screen-camera: src/stage-canvas-rigs.jsx MoveRig")
}

/// JS component `FollowCamRig`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn follow_cam_rig(_props: &Value) -> Value {
	todo!("screen-camera: src/stage-canvas-rigs.jsx FollowCamRig")
}

/// JS component `ShotLookApplier`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn shot_look_applier(_props: &Value) -> Value {
	todo!("screen-camera: src/stage-canvas-rigs.jsx ShotLookApplier")
}

/// JS component `CameraGlide`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn camera_glide(_props: &Value) -> Value {
	todo!("screen-camera: src/stage-canvas-rigs.jsx CameraGlide")
}

/// JS component `EditorCamSeed`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn editor_cam_seed(_props: &Value) -> Value {
	todo!("screen-camera: src/stage-canvas-rigs.jsx EditorCamSeed")
}

/// JS component `RenderLoopController`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn render_loop_controller(_props: &Value) -> Value {
	todo!("screen-camera: src/stage-canvas-rigs.jsx RenderLoopController")
}

/// JS component `ViewportLayoutInvalidator`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn viewport_layout_invalidator(_props: &Value) -> Value {
	todo!("screen-camera: src/stage-canvas-rigs.jsx ViewportLayoutInvalidator")
}
