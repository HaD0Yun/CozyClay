//! Port of `src/stage-editor-gizmos.jsx` (1227 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS component `KeyLightPuck`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn key_light_puck(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx KeyLightPuck")
}

/// JS component `ShotCameraGhost`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn shot_camera_ghost(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx ShotCameraGhost")
}

/// JS component `CameraRailScenePreview`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn camera_rail_scene_preview(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx CameraRailScenePreview")
}

/// JS component `GizmoLabel`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn gizmo_label(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx GizmoLabel")
}

/// JS component `ObjectPathHandles`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn object_path_handles(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx ObjectPathHandles")
}

/// JS component `CraneHandles`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn crane_handles(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx CraneHandles")
}

/// JS component `ShotPathPreview`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn shot_path_preview(_props: &Value) -> Value {
	todo!("screen-handles: src/stage-editor-gizmos.jsx ShotPathPreview")
}
