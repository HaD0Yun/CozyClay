//! Entry slot `view.event` (page/entry.rs). Owner: lane bind-input (PORT-BIND.md).
//!
//! The page's own DOM events with three.js not mounted (src/kernel/view-events.js shapes them): pointer, wheel and
//! key events in the oracle's event shape (`types::Input`), as the DOM delivers them to the kernel canvas (pointer
//! capture) and the window (keys), go to the session in that order (`Studio::input`, the listener order of App.jsx,
//! controls.jsx and object-gizmo.jsx); then the session settles (a drawn frame). Besides them, events of the page
//! around the viewport:
//!
//! | `type` | fields | what the session does |
//! |---|---|---|
//! | `frame` | `frame` | the playhead (the timeline's scrub) |
//! | `resize` | `setup` (oracle setup), `chrome` | the panes moved or resized: rectangles and the editor's visible view offset (dualview `updateVisibleViewOffsets`) |
//! | `blur` | | the window lost focus, or the pointer lock went: FlyControls `endGesture()` with no pointer |
//! | `select` | `id` | the hierarchy panel selected a row (App.jsx `selectHierarchy`) |
//! | `tool` | `name`, `on` | viewport-tools.js `setViewportTool(name, on)` (the measure tool and the rest) |
//! | `overlays` | `ghosts`, `physics`, `draftShown`, `draft`, `now`, `active` (each optional) | the page's ghost and physics settings, the draft ghost's switch, the latest draft and the page's clock, the active character (page/overlays.rs) |
//!
//! Answers `{ state, moves, navigating }`: the oracle state after the events, the editor camera after each move while a
//! button is held (what the page's QA hook `takeMoves` gives), and whether a camera navigation is held (FlyControls
//! `gesture`: the page asks for the pointer lock then). The cursor the canvas shows is `state.cursor`. Edits the
//! gestures make are in `state.doc` and `state.history`; the page shows them in its stores (view-shadow.js).
use crate::camera::viewport_visible_rect::{Chrome, DomRect};
use crate::handles::{self, HandleCtx};
use crate::oracle;
use crate::page::session::{PageStart, Studio};
use crate::types::{Input, MouseKind};
use cc_doc::json::Value;

fn rect_of(v: Option<&Value>) -> Option<DomRect> {
	let a = v?.as_arr()?;
	if a.len() != 4 {
		return None;
	}
	let n = |i: usize| a[i].as_f64().unwrap_or(f64::NAN);
	Some(DomRect::from_rect([n(0), n(1), n(2), n(3)]))
}

/// The chrome rectangles `{ leftColumn, rightColumn, topbar, dock }` (each `[x, y, width, height]` or null).
pub fn chrome_of(v: Option<&Value>) -> Chrome {
	let Some(v) = v else { return Chrome::default() };
	Chrome { left_column: rect_of(v.get("leftColumn")), right_column: rect_of(v.get("rightColumn")), topbar: rect_of(v.get("topbar")), dock: rect_of(v.get("dock")) }
}

/// What `view.open` takes from the page beside the oracle state when it makes the cameras.
pub fn page_start(params: &Value) -> PageStart {
	PageStart {
		chrome: chrome_of(params.get("chrome")),
		plan_zoom: params.get("planZoom").and_then(Value::as_f64),
		active_character: params.get("activeCharacter").and_then(Value::as_str).map(str::to_string),
	}
}

/// `__objectPick(x, y)` on the session's draw at the playhead.
pub fn pick(s: &Studio, x: f64, y: f64) -> Option<String> {
	let draw = crate::page::session::view_draw(s);
	let view = if s.look_through_shot { s.shot_camera() } else { s.eye.cam.clone() };
	let mut doc = s.doc.clone();
	let ctx = HandleCtx { setup: &s.setup, doc: &mut doc, view: &view, draw: Some(&draw), frame: s.frame, frame_count: s.setup.frame_count, recorded_pick: None };
	handles::pick(&ctx, x, y)
}

pub fn event(s: &mut Studio, params: &Value) -> Result<Value, String> {
	let events = params.get("events").and_then(Value::as_arr).ok_or("view.event needs \"events\"")?;
	let settle = params.get("settle").and_then(Value::as_bool).unwrap_or(true);
	let mut moves = Vec::new();
	// nav-signal.js: only this call's gesture starts are answered (one made outside a page event call is dropped)
	crate::camera::nav_signal::take_signals();
	for e in events {
		match e.get("type").and_then(Value::as_str).unwrap_or("") {
			"resize" => {
				let setup = oracle::parse_setup(e.get("setup").ok_or("a resize event needs \"setup\"")?);
				s.resize(setup, &chrome_of(e.get("chrome")));
			}
			"blur" => s.blur(),
			"select" => {
				let id = e.get("id").and_then(Value::as_str).ok_or("a select event needs \"id\"")?.to_string();
				s.handles.select_hierarchy(&id, &mut s.doc);
			}
			"overlays" => s.overlays.apply(e),
			"tool" => {
				let name = e.get("name").and_then(Value::as_str).ok_or("a tool event needs \"name\"")?.to_string();
				s.set_viewport_tool(&name, e.get("on").and_then(Value::as_bool).unwrap_or(false));
			}
			"" => return Err("an event has no \"type\"".into()),
			_ => {
				let input = oracle::parse_input(e);
				s.input(&input);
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
		}
	}
	if settle {
		s.settle();
	}
	let mut out = vec![("state", oracle::state_value(&s.state())), ("moves", Value::Arr(moves)), ("navigating", Value::Bool(s.eye.gesture.is_some()))];
	// the gesture starts FlyControls announced (nav-signal.js), for the page to dispatch as `cozyclay:nav` events
	let nav = crate::camera::nav_signal::take_signals();
	if !nav.is_empty() {
		out.push(("nav", Value::Arr(nav.into_iter().map(|n| Value::obj(vec![("kind", Value::Str(n.kind)), ("key", n.key.map(Value::Str).unwrap_or(Value::Null))])).collect())));
	}
	Ok(Value::obj(out))
}
