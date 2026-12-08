//! Entry slot `view.commit` (page/entry.rs). Owner: lane bind-panels (PORT-BIND.md).
//!
//! To bind: a panel's change after load (timeline, storyboard, settings, inspector) as kernel transactions on the session's document, the same document the page's stores hold after the JS change. Answers an error naming the lane until bound.
use crate::page::session::Studio;
use cc_doc::json::Value;

pub fn commit(_s: &mut Studio, _params: &Value) -> Result<Value, String> {
	Err("view.commit: not bound yet (lane bind-panels, PORT-BIND.md)".into())
}
