//! Entry slot `view.mode` (page/entry.rs). Owner: lane bind-playback (PORT-BIND.md).
//!
//! To bind: the editor, look-through, plan and poser cameras and their navigation (dualview.jsx, plan-navigation.js, posestudio.jsx's orbit, controls.jsx's look-through path), switched as the page switches them. Answers an error naming the lane until bound.
use crate::page::session::Studio;
use cc_doc::json::Value;

pub fn mode(_s: &mut Studio, _params: &Value) -> Result<Value, String> {
	Err("view.mode: not bound yet (lane bind-playback, PORT-BIND.md)".into())
}
