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
//! With `reuseDoc`, frames, idle hover and wheel events can return `sameDoc` and all state fields except `doc`.
//! With `cameraOnly`, held editor navigation can return `moves` and `cursor` instead of `state`.
//! A press, release, edit or unrecognized batch always gives the complete state.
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
	let ctx = HandleCtx { setup: &s.setup, doc: &*s.doc, view: &view, draw: Some(&draw), frame: s.frame, frame_count: s.setup.frame_count, recorded_pick: None };
	handles::pick(&ctx, x, y)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reply {
	Full,
	SameDocument,
	Camera,
}

// The caller opts in to each shortcut. Only the session knows whether an edit is in
// progress: a lost button report during a drag can still move a handle.
fn reply_for(s: &Studio, events: &[Value], params: &Value) -> Reply {
	if events.is_empty() {
		return Reply::Full;
	}
	let dragging = s.handles.dragging();
	let idle = !dragging && !s.pressed && s.eye.gesture.is_none();
	fn kind(e: &Value) -> Option<&str> { e.get("type").and_then(Value::as_str) }
	if params.get("cameraOnly").and_then(Value::as_bool) == Some(true)
		&& !dragging && s.pressed && s.eye.gesture.is_some() && !s.look_through_shot
		&& events.iter().all(|e| kind(e) == Some("mouseMoved")
			&& e.get("buttons").and_then(Value::as_f64).is_some_and(|b| b > 0.0))
	{
		return Reply::Camera;
	}
	if params.get("reuseDoc").and_then(Value::as_bool) == Some(true)
		&& events.iter().all(|e| match kind(e) {
			Some("frame") => true,
			Some("mouseWheel") => idle,
			Some("mouseMoved") => idle && e.get("buttons").and_then(Value::as_f64) == Some(0.0),
			_ => false,
		})
	{
		return Reply::SameDocument;
	}
	Reply::Full
}

pub fn event(s: &mut Studio, params: &Value) -> Result<Value, String> {
	let events = params.get("events").and_then(Value::as_arr).ok_or("view.event needs \"events\"")?;
	let settle = params.get("settle").and_then(Value::as_bool).unwrap_or(true);
	let mut moves = Vec::new();
	let initial_speed = s.eye.speed;
	let reply = reply_for(s, events, params);
	let mut settled = false;
	// nav-signal.js: only this call's gesture starts are answered (one made outside a page event call is dropped)
	crate::camera::nav_signal::take_signals();
	for e in events {
		settled = false;
		match e.get("type").and_then(Value::as_str).unwrap_or("") {
			"resize" => {
				let setup = oracle::parse_setup(e.get("setup").ok_or("a resize event needs \"setup\"")?);
				s.resize(setup, &chrome_of(e.get("chrome")));
			}
			"blur" => s.blur(),
			"flySpeed" => {
				let speed = e.get("speed").and_then(Value::as_f64).filter(|n| n.is_finite()).ok_or("a flySpeed event needs a number")?;
				s.eye.speed = crate::camera::fly_speed::clamp_fly_speed(speed);
			}
			"select" => {
				let id = e.get("id").and_then(Value::as_str).ok_or("a select event needs \"id\"")?.to_string();
				s.handles.select_hierarchy(&id, s.doc.edit());
			}
			"overlays" => s.overlays.apply(e),
			"tool" => {
				let name = e.get("name").and_then(Value::as_str).ok_or("a tool event needs \"name\"")?.to_string();
				s.set_viewport_tool(&name, e.get("on").and_then(Value::as_bool).unwrap_or(false));
				if name == "measure" {
					s.handles.measure.page_label = e.get("pageLabel").and_then(Value::as_bool) == Some(true);
				}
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
							if reply == Reply::Camera {
								// The playhead and shot are unchanged. Avoid sampling every motion track.
								crate::camera::tick(&mut s.eye, 0.0);
							} else {
								s.settle();
							}
							settled = true;
							moves.push(oracle::cam_value(&Some(s.eye.cam.clone())));
						}
						_ => {}
					}
				}
			}
		}
	}
	if settle && !settled {
		s.settle();
	}
	let mut out = vec![("navigating", Value::Bool(s.eye.gesture.is_some())), ("moves", Value::Arr(moves))];
	if initial_speed != s.eye.speed {
		out.push(("flySpeed", Value::num(s.eye.speed)));
	}
	match reply {
		Reply::Camera => out.push(("cursor", Value::str(s.cursor.clone()))),
		Reply::SameDocument => {
			out.push(("state", s.state_without_doc()));
			out.push(("sameDoc", Value::Bool(true)));
		}
		Reply::Full => out.push(("state", oracle::state_value(&s.state()))),
	}
	let ruler = &s.handles.measure;
	if ruler.page_label {
		out.push(("rulerPoints", if ruler.tools.measure { Value::num(ruler.points.len() as f64) } else { Value::Null }));
	}
	// the gesture starts FlyControls announced (nav-signal.js), for the page to dispatch as `cozyclay:nav` events
	let nav = crate::camera::nav_signal::take_signals();
	if !nav.is_empty() {
		out.push(("nav", Value::Arr(nav.into_iter().map(|n| Value::obj(vec![("kind", Value::Str(n.kind)), ("key", n.key.map(Value::Str).unwrap_or(Value::Null))])).collect())));
	}
	Ok(Value::obj(out))
}
