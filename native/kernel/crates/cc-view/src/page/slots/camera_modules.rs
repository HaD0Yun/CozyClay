//! Entry slot `view.camera` (page/entry.rs). Owner: lane bind-camera (PORT-BIND.md).
//!
//! To bind: the camera modules the screen group did not port (cuts.js editors, shot-lens.js shotWithLens, camera-move.js slates, presets and captureFraming, camera-travel.js, use-rail-recording.jsx, sculpt-stage.jsx orbit, pointer lock), each an `op` with the JS's arguments. Answers an error naming the lane until bound.
use crate::page::session::Studio;
use cc_doc::json::Value;

pub fn call(_s: &mut Studio, _params: &Value) -> Result<Value, String> {
	Err("view.camera: not bound yet (lane bind-camera, PORT-BIND.md)".into())
}
