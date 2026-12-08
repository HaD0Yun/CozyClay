//! Entry slot `view.tick` (page/entry.rs). Owner: lane bind-playback (PORT-BIND.md).
//!
//! To bind: playback as the page plays it (the clock, the playhead, loop and end, the cast posed and the shot rigs following at each drawn frame), from App.jsx's play loop and character-playback.js. Answers an error naming the lane until bound.
use crate::page::session::Studio;
use cc_doc::json::Value;

pub fn tick(_s: &mut Studio, _params: &Value) -> Result<Value, String> {
	Err("view.tick: not bound yet (lane bind-playback, PORT-BIND.md)".into())
}
