//! The page's entry points into the viewport session (PORT-BIND.md), beside `surface.rs`'s oracle-shaped methods:
//! every DOM event and page action the viewport reacts to arrives here as one JSON request and goes to the slot that
//! owns it. With three.js not mounted, these are the only way the page drives the viewport.
//!
//! | method | params (besides `view`) | slot (owner) |
//! |---|---|---|
//! | `view.event` | `{ events: [...] }` pointer, wheel, key, resize, pointer lock, focus, as the DOM gives them | `slots/input.rs` (bind-input) |
//! | `view.tick` | `{ now_ms, playing?, frame? }` a drawn frame of the page's clock | `slots/playback.rs` (bind-playback) |
//! | `view.mode` | `{ mode: "editor" \| "look-through" \| "plan" \| "poser", on }` | `slots/navigation.rs` (bind-playback) |
//! | `view.camera` | `{ op, args }` the camera modules (cuts, lens, slates, presets, framing, travel, rail recording) | `slots/camera_modules.rs` (bind-camera) |
//! | `view.commit` | `{ changes }` a panel's change after load, as kernel transactions | `slots/commits.rs` (bind-panels) |
//! | `view.furniture` | `{}` what each furniture slot draws now (counts by kind; for the measure) | furniture/mod.rs |
//!
//! Each answers `{ state, ... }` (oracle state shape) or an error text; a slot not bound answers an error naming it.
use crate::furniture;
use crate::page::session::Studio;
use crate::page::slots;
use cc_doc::json::Value;

pub const METHODS: [&str; 6] = ["view.event", "view.tick", "view.mode", "view.camera", "view.commit", "view.furniture"];

/// One entry request on the open session `s`.
pub fn call(s: &mut Studio, method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"view.event" => slots::input::event(s, params),
		"view.tick" => slots::playback::tick(s, params),
		"view.mode" => slots::navigation::mode(s, params),
		"view.camera" => slots::camera_modules::call(s, params),
		"view.commit" => slots::commits::commit(s, params),
		"view.furniture" => {
			let draw = crate::page::session::view_draw(s);
			let parts = furniture::all(&furniture::Ctx { studio: s, draw: &draw });
			Ok(Value::Arr(
				parts
					.iter()
					.map(|(k, f)| Value::obj(vec![("kind", Value::str(format!("{k:?}"))), ("items", Value::Num(f.fragment.items.len() as f64)), ("overlays", Value::Num(f.overlays.len() as f64))]))
					.collect(),
			))
		}
		_ => Err(format!("\"{method}\" is not an entry method")),
	}
}
