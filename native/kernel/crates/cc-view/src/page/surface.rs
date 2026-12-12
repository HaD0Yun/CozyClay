//! The JSON requests the page sends cc-view through WASM (lane screen-page): one Studio viewport session per name,
//! fed the page's DOM events in the oracle's event shape and read back in the oracle's state and draw shapes, so the
//! page under the switch and the oracle speak one language.
//!
//! Methods (params; the answer):
//! - `view.open`   { view, setup, state }: a session from the page around the viewport (oracle `setup`) and what it
//!                 shows now (oracle `state`, with `doc` `{ activeSceneId, scene }`); answers { view, state }. A state
//!                 without cameras (three.js not mounted) opens a session that makes them (`Studio::fresh`), with
//!                 `chrome`, `planZoom` and `activeCharacter` from the page (`slots/input.rs page_start`).
//! - `view.input`  { view, events: [oracle case events], settle = true }: the events in the order the page got
//!                 them (one call per event or many); answers { state, moves } (moves: the editor camera after each
//!                 move while a button is held, as the oracle reads them).
//! - `view.doc`    { view, doc }: the page's stores changed outside the viewport (a panel, the agent, an undo the
//!                 kernel bridge showed): the session takes the document as it is now; answers { state }.
//! - `view.state`  { view }: answers { state }.
//! - `view.draw`   { view, frame? }: the draw at the playhead (or `frame`, which moves it) in the oracle's draw shape.
//! - `view.pick`   { view, x, y }: `__objectPick(x, y)`, the hierarchy id under a window pixel (null: none).
//! - `view.close`  { view }.
//! Errors are `Err(text)`: the WASM layer answers them as INVALID_ARGUMENT.
#![allow(dead_code)]

use crate::oracle;
use crate::page::session::Studio;
use crate::types::*;
use cc_doc::json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
	static VIEWS: RefCell<BTreeMap<String, Studio>> = RefCell::new(BTreeMap::new());
}

/// The methods this surface answers (a WASM router sends these here).
pub const METHODS: [&str; 7] = ["view.open", "view.input", "view.doc", "view.state", "view.draw", "view.pick", "view.close"];

fn name_of(params: &Value) -> String {
	params.get("view").and_then(Value::as_str).unwrap_or("main").to_string()
}

fn with<T>(name: &str, f: impl FnOnce(&mut Studio) -> T) -> Result<T, String> {
	VIEWS.with(|views| views.borrow_mut().get_mut(name).map(f).ok_or_else(|| format!("no viewport session \"{name}\" is open (view.open)")))
}

/// The open session `name`, for a caller that draws it (the page's viewport, crate cc-viewport).
pub fn with_view<T>(name: &str, f: impl FnOnce(&mut Studio) -> T) -> Result<T, String> {
	with(name, f)
}

fn state_of(s: &Studio) -> Value {
	oracle::state_value(&s.state())
}

/// One request: `method` and its `params` (the WASM envelope's), answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	let name = name_of(params);
	match method {
		"view.open" => {
			let setup = oracle::parse_setup(params.get("setup").ok_or("view.open needs \"setup\"")?);
			let raw = params.get("state").ok_or("view.open needs \"state\"")?;
			let start = oracle::parse_state(raw, None);
			// no editor camera: the page has no three.js viewport, the session makes the cameras (bind-input)
			let studio = if raw.path(&["cameras", "editor"]).map_or(true, Value::is_null) {
				Studio::fresh(&setup, &start, &crate::page::slots::input::page_start(params))
			} else {
				Studio::seeded(&setup, &start)
			};
			let state = state_of(&studio);
			VIEWS.with(|views| views.borrow_mut().insert(name.clone(), studio));
			Ok(Value::obj(vec![("view", Value::str(name)), ("state", state)]))
		}
		"view.input" => {
			let events: Vec<Input> = params.get("events").and_then(Value::as_arr).ok_or("view.input needs \"events\"")?.iter().map(oracle::parse_input).collect();
			let settle = params.get("settle").and_then(Value::as_bool).unwrap_or(true);
			with(&name, |s| {
				let mut moves = Vec::new();
				for input in &events {
					s.input(input);
					if let Input::Mouse { kind, .. } = input {
						match kind {
							MouseKind::Pressed => s.pressed = true,
							MouseKind::Released => s.pressed = false,
							MouseKind::Moved if s.pressed => {
								s.settle();
								moves.push(oracle::cam_value(&Some(s.eye.cam.clone())));
							}
							_ => {}
						}
					}
				}
				if settle {
					s.settle();
				}
				Value::obj(vec![("state", state_of(s)), ("moves", Value::Arr(moves))])
			})
		}
		"view.doc" => {
			let doc = params.get("doc").cloned().ok_or("view.doc needs \"doc\"")?;
			with(&name, |s| {
				let previous = std::mem::replace(s.doc.edit(), doc);
				if params.get("preview").and_then(Value::as_bool) == Some(true) {
					s.before_preview.get_or_insert(previous);
				} else {
					s.before_preview = None;
				}
				s.settle();
				Value::obj(vec![("state", state_of(s))])
			})
		}
		"view.state" => with(&name, |s| Value::obj(vec![("state", state_of(s))])),
		"view.draw" => {
			let frame = params.get("frame").and_then(Value::as_f64);
			with(&name, |s| {
				if let Some(f) = frame {
					s.input(&Input::Frame(f.max(0.0) as u32));
					s.settle();
				}
				if params.get("transforms").and_then(Value::as_bool) == Some(true) {
					return crate::scene::build::transforms(&s.doc, s.frame, &s.show());
				}
				s.draw()
			})
		}
		"view.pick" => {
			let (x, y) = (params.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), params.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN));
			with(&name, |s| {
				if params.get("gizmo").and_then(Value::as_bool) == Some(true) {
					let camera = if s.look_through_shot { s.shot_camera() } else { s.eye.cam.clone() };
					let hit = s.handles.primary_gizmo_at(&s.doc, s.frame)
						.and_then(|g| crate::handles::object_gizmo::pick_handle(&g, &camera, &s.setup.main_pane, x, y));
					return Value::Bool(hit.is_some());
				}
				crate::page::slots::input::pick(s, x, y).map_or(Value::Null, Value::str)
			})
		}
		"view.close" => Ok(Value::obj(vec![("closed", Value::Bool(VIEWS.with(|views| views.borrow_mut().remove(&name).is_some())))])),
		// PORT-BIND.md: the page's entry points, each answered by its slot
		m if crate::page::entry::METHODS.contains(&m) => with(&name, |s| crate::page::entry::call(s, m, params))?,
		_ => Err(format!("\"{method}\" is not a viewport method")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The surface on a recorded case gives the state the replay's whole mode gives (same session underneath).
	#[test]
	fn surface_replays_a_recorded_case() {
		let (Ok(cases), Ok(js)) = (std::env::var("CC_VIEW_CASES"), std::env::var("CC_VIEW_ORACLE")) else { return };
		let id = std::env::var("CC_VIEW_ONLY").unwrap_or_else(|_| "render-new-q1-r1".into());
		let case = oracle::read_json(&std::path::PathBuf::from(&cases).join(format!("{id}.json")));
		let out = oracle::read_json(&std::path::PathBuf::from(&js).join(format!("{id}.json")));
		let opened = call("view.open", &Value::obj(vec![("view", Value::str("t")), ("setup", case.get("setup").cloned().unwrap()), ("state", out.get("start").cloned().unwrap())])).unwrap();
		assert!(opened.get("state").is_some());
		let first = &case.get("inputs").and_then(Value::as_arr).unwrap()[0];
		let answer = call("view.input", &Value::obj(vec![("view", Value::str("t")), ("events", first.get("events").cloned().unwrap())])).unwrap();
		assert!(answer.path(&["state", "cameras", "editor"]).is_some());
		let draw = call("view.draw", &Value::obj(vec![("view", Value::str("t")), ("frame", Value::Num(0.0))])).unwrap();
		assert!(draw.get("items").and_then(Value::as_arr).is_some());
		assert!(call("view.state", &Value::obj(vec![("view", Value::str("nope"))])).is_err());
		assert_eq!(call("view.close", &Value::obj(vec![("view", Value::str("t"))])).unwrap().get("closed"), Some(&Value::Bool(true)));
	}
}
