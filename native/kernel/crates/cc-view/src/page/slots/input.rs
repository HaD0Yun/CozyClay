//! Entry slot `view.event` (page/entry.rs). Owner: lane bind-input (PORT-BIND.md).
//!
//! Today: the events in the oracle's shape (`types::Input`, as `view.input` takes them) go to the session as the DOM
//! order delivers them (`Studio::input`), then the session settles. To bind: the page's own DOM events with three.js
//! not mounted (pointer capture, wheel, keys, resize of the panes, pointer lock, focus), edits answered as kernel
//! transactions, the cursor the page shows.
use crate::oracle;
use crate::page::session::Studio;
use crate::types::Input;
use cc_doc::json::Value;

pub fn event(s: &mut Studio, params: &Value) -> Result<Value, String> {
	let events: Vec<Input> = params.get("events").and_then(Value::as_arr).ok_or("view.event needs \"events\"")?.iter().map(oracle::parse_input).collect();
	for e in &events {
		s.input(e);
	}
	s.settle();
	Ok(Value::obj(vec![("state", oracle::state_value(&s.state()))]))
}
