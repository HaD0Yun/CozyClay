//! The screen oracle's files read into the shared types, Rust states written back in the oracle's JSON shape, and the
//! comparison rule of `tools/oracle/screen/compare.mjs` (the map's; lanes read it). See PORT-screen.md.

use crate::types::*;
use cc_doc::json::{self, Value};

/// One recorded case (`cases/<id>.json`): the page around the viewport and, per step, the gesture (for the record)
/// and the concrete inputs.
#[derive(Debug, Clone)]
pub struct Case {
	pub id: String,
	pub setup: Setup,
	pub gestures: Vec<Value>,
	pub inputs: Vec<Vec<Input>>,
}

fn num(v: Option<&Value>) -> f64 {
	v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn opt_num(v: Option<&Value>) -> Option<f64> {
	v.and_then(Value::as_f64)
}
fn arr<const N: usize>(v: Option<&Value>) -> [f64; N] {
	let mut out = [f64::NAN; N];
	if let Some(items) = v.and_then(Value::as_arr) {
		for (slot, item) in out.iter_mut().zip(items) {
			*slot = item.as_f64().unwrap_or(f64::NAN);
		}
	}
	out
}

pub fn read_json(path: &std::path::Path) -> Value {
	let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
	json::parse(&text).unwrap_or_else(|e| panic!("{}: {e:?}", path.display()))
}

pub fn parse_setup(v: &Value) -> Setup {
	Setup {
		window: arr(v.get("window")),
		dpr: num(v.get("dpr")),
		canvas: arr(v.get("canvas")),
		buffer: arr(v.get("buffer")),
		main_pane: arr(v.get("mainPane")),
		inset_pane: arr(v.get("insetPane")),
		look_through_shot: v.get("lookThroughShot").and_then(Value::as_bool).unwrap_or(false),
		frame_count: num(v.get("frameCount")) as u32,
	}
}

pub fn parse_input(v: &Value) -> Input {
	let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
	let mods = num(v.get("modifiers")).max(0.0) as u32;
	let mods = if v.get("modifiers").is_none() { 0 } else { mods };
	match kind {
		"frame" => Input::Frame(num(v.get("frame")) as u32),
		"mouseWheel" => Input::Wheel { x: num(v.get("x")), y: num(v.get("y")), delta_y: num(v.get("deltaY")), modifiers: mods },
		"mouseMoved" | "mousePressed" | "mouseReleased" => Input::Mouse {
			kind: match kind {
				"mouseMoved" => MouseKind::Moved,
				"mousePressed" => MouseKind::Pressed,
				_ => MouseKind::Released,
			},
			x: num(v.get("x")),
			y: num(v.get("y")),
			button: match v.get("button").and_then(Value::as_str) {
				Some("left") => Button::Left,
				Some("middle") => Button::Middle,
				Some("right") => Button::Right,
				_ => Button::None,
			},
			buttons: num(v.get("buttons")).max(0.0) as u32,
			click_count: opt_num(v.get("clickCount")).unwrap_or(0.0) as u32,
			modifiers: mods,
		},
		_ => Input::Key {
			kind: if kind == "keyUp" { KeyKind::Up } else { KeyKind::Down },
			code: v.get("code").and_then(Value::as_str).unwrap_or("").to_string(),
			key: v.get("key").and_then(Value::as_str).unwrap_or("").to_string(),
			modifiers: mods,
		},
	}
}

pub fn read_case(path: &std::path::Path) -> Case {
	let v = read_json(path);
	let steps = v.get("inputs").and_then(Value::as_arr).unwrap_or(&[]);
	Case {
		id: v.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
		setup: parse_setup(v.get("setup").unwrap_or(&Value::Null)),
		gestures: steps.iter().map(|s| s.get("gesture").cloned().unwrap_or(Value::Null)).collect(),
		inputs: steps.iter().map(|s| s.get("events").and_then(Value::as_arr).unwrap_or(&[]).iter().map(parse_input).collect()).collect(),
	}
}

pub fn parse_cam(v: &Value) -> Option<CamState> {
	if v.is_null() {
		return None;
	}
	// JSON has no NaN: a bound the page left NaN (an unset plan camera's left and right) reads back as null
	let bounds = ["left", "right", "top", "bottom"].map(|k| num(v.get(k)));
	let ortho = bounds.iter().any(|b| !b.is_nan()).then_some(bounds);
	let view_offset = v.get("viewOffset").filter(|o| !o.is_null()).map(|o| {
		["fullWidth", "fullHeight", "offsetX", "offsetY", "width", "height"].map(|k| num(o.get(k)))
	});
	Some(CamState {
		kind: v.get("type").and_then(Value::as_str).unwrap_or("").to_string(),
		position: arr(v.get("position")),
		quaternion: arr(v.get("quaternion")),
		up: arr(v.get("up")),
		world: arr(v.get("world")),
		projection: arr(v.get("projection")),
		fov: opt_num(v.get("fov")),
		aspect: opt_num(v.get("aspect")),
		near: num(v.get("near")),
		far: num(v.get("far")),
		zoom: num(v.get("zoom")),
		ortho,
		view_offset,
	})
}

fn handles(v: Option<&Value>) -> Vec<Handle> {
	v.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.map(|h| Handle { axis: h.get("axis").and_then(Value::as_str).unwrap_or("").to_string(), x: num(h.get("x")), y: num(h.get("y")) })
		.collect()
}

/// A JS state; `doc: "same"` takes the document of `before` (the state the step started from).
pub fn parse_state(v: &Value, before: Option<&ViewState>) -> ViewState {
	let cams = v.get("cameras").unwrap_or(&Value::Null);
	let cam = |k: &str| cams.get(k).and_then(parse_cam);
	let doc = match v.get("doc") {
		Some(Value::Str(s)) if s == "same" => before.map(|b| b.doc.clone()).unwrap_or(Value::Null),
		Some(d) => d.clone(),
		None => Value::Null,
	};
	ViewState {
		editor: cam("editor"),
		active: cam("active"),
		shot: cam("shot"),
		plan: cam("plan"),
		active_is: v.get("activeIs").and_then(Value::as_str).unwrap_or("").to_string(),
		look_through_shot: v.get("lookThroughShot").and_then(Value::as_bool).unwrap_or(false),
		frame: num(v.get("frame")) as u32,
		playing: v.get("playing").and_then(Value::as_bool).unwrap_or(false),
		selection: v.get("selection").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|s| s.as_str().map(str::to_string)).collect(),
		handles: handles(v.get("handles")),
		char_handles: handles(v.get("charHandles")),
		path_point_index: opt_num(v.get("pathPointIndex")).map(|n| n as u32),
		object_path_owner_id: v.get("objectPathOwnerId").and_then(Value::as_str).map(str::to_string),
		history: v.get("history").filter(|h| !h.is_null()).map(|h| History {
			past: num(h.get("past")) as u32,
			future: num(h.get("future")) as u32,
			settled: h.get("settled").and_then(Value::as_bool).unwrap_or(false),
		}),
		cursor: v.get("cursor").and_then(Value::as_str).unwrap_or("").to_string(),
		doc,
	}
}

fn nums(xs: &[f64]) -> Value {
	Value::Arr(xs.iter().map(|x| if x.is_nan() { Value::Null } else { Value::Num(*x) }).collect())
}
fn onum(x: Option<f64>) -> Value {
	x.filter(|n| !n.is_nan()).map(Value::Num).unwrap_or(Value::Null)
}

/// A camera in the oracle's JSON shape (page.js CAMERA).
pub fn cam_value(c: &Option<CamState>) -> Value {
	let Some(c) = c else { return Value::Null };
	let o = c.ortho;
	Value::obj(vec![
		("type", Value::str(c.kind.clone())),
		("position", nums(&c.position)),
		("quaternion", nums(&c.quaternion)),
		("up", nums(&c.up)),
		("world", nums(&c.world)),
		("projection", nums(&c.projection)),
		("fov", onum(c.fov)),
		("aspect", onum(c.aspect)),
		("near", Value::Num(c.near)),
		("far", Value::Num(c.far)),
		("zoom", Value::Num(c.zoom)),
		("left", onum(o.map(|o| o[0]))),
		("right", onum(o.map(|o| o[1]))),
		("top", onum(o.map(|o| o[2]))),
		("bottom", onum(o.map(|o| o[3]))),
		(
			"viewOffset",
			c.view_offset.map_or(Value::Null, |v| {
				Value::obj(vec![("fullWidth", Value::Num(v[0])), ("fullHeight", Value::Num(v[1])), ("offsetX", Value::Num(v[2])), ("offsetY", Value::Num(v[3])), ("width", Value::Num(v[4])), ("height", Value::Num(v[5]))])
			}),
		),
	])
}

fn handles_value(hs: &[Handle]) -> Value {
	Value::Arr(hs.iter().map(|h| Value::obj(vec![("axis", Value::str(h.axis.clone())), ("x", Value::Num(h.x)), ("y", Value::Num(h.y))])).collect())
}

/// A state in the oracle's JSON shape (page.js STATE), the document always written out. `pointerLocked` is the
/// JS page's, recorded for the record only: compare.mjs and [`view`] leave it out.
pub fn state_value(s: &ViewState) -> Value {
	Value::obj(vec![
		("cameras", Value::obj(vec![("editor", cam_value(&s.editor)), ("active", cam_value(&s.active)), ("shot", cam_value(&s.shot)), ("plan", cam_value(&s.plan))])),
		("activeIs", Value::str(s.active_is.clone())),
		("lookThroughShot", Value::Bool(s.look_through_shot)),
		("frame", Value::Num(s.frame as f64)),
		("playing", Value::Bool(s.playing)),
		("selection", Value::Arr(s.selection.iter().cloned().map(Value::Str).collect())),
		("handles", handles_value(&s.handles)),
		("charHandles", handles_value(&s.char_handles)),
		("pathPointIndex", onum(s.path_point_index.map(|n| n as f64))),
		("objectPathOwnerId", s.object_path_owner_id.clone().map_or(Value::Null, Value::Str)),
		(
			"history",
			s.history.map_or(Value::Null, |h| Value::obj(vec![("past", Value::Num(h.past as f64)), ("future", Value::Num(h.future as f64)), ("settled", Value::Bool(h.settled))])),
		),
		("cursor", Value::str(s.cursor.clone())),
		("doc", s.doc.clone()),
	])
}

/// The first difference of two values by the pass line's rule: `(path, a, b)`.
pub fn diff(a: &Value, b: &Value, path: &str, tol: f64) -> Option<(String, String, String)> {
	let show = |v: &Value| {
		let t = v.to_json();
		t.chars().take(120).collect::<String>()
	};
	match (a, b) {
		(Value::Num(x), Value::Num(y)) => {
			let same = if x.is_nan() || y.is_nan() {
				x.is_nan() && y.is_nan()
			} else if !x.is_finite() || !y.is_finite() {
				x == y
			} else {
				(x - y).abs() <= tol * 1f64.max(x.abs()).max(y.abs())
			};
			(!same).then(|| (path.to_string(), show(a), show(b)))
		}
		(Value::Arr(x), Value::Arr(y)) => {
			if x.len() != y.len() {
				return Some((format!("{path}.length"), x.len().to_string(), y.len().to_string()));
			}
			x.iter().zip(y).enumerate().find_map(|(i, (p, q))| diff(p, q, &format!("{path}[{i}]"), tol))
		}
		(Value::Obj(x), Value::Obj(y)) => {
			let mut kx: Vec<&str> = x.iter().map(|(k, _)| k.as_str()).collect();
			let mut ky: Vec<&str> = y.iter().map(|(k, _)| k.as_str()).collect();
			kx.sort_unstable();
			ky.sort_unstable();
			kx.dedup();
			ky.dedup();
			if kx != ky {
				return Some((format!("{path}{{keys}}"), kx.join(","), ky.join(",")));
			}
			kx.iter().find_map(|k| diff(a.get(k).unwrap(), b.get(k).unwrap(), &format!("{path}.{k}"), tol))
		}
		_ => (a != b).then(|| (path.to_string(), show(a), show(b))),
	}
}

fn pick(v: &Value, keys: &[&str]) -> Value {
	Value::Obj(keys.iter().filter_map(|k| v.get(k).map(|x| (k.to_string(), x.clone()))).collect())
}

/// What the JS itself does not repeat (compare.mjs): the hidden shot camera's aspect and projection.
fn strip_shot(state: &Value) -> Value {
	let mut s = state.clone();
	if let Some(shot) = s.get_mut("cameras").and_then(|c| c.get_mut("shot")) {
		shot.remove("aspect");
		shot.remove("projection");
	}
	s
}

/// The part of one state a lane is measured on (compare.mjs `--part`): camera, selection, doc or all.
pub fn state_part(state: &Value, part: &str) -> Value {
	let s = strip_shot(state);
	match part {
		"camera" => pick(&s, &["cameras", "activeIs", "lookThroughShot"]),
		"selection" => pick(&s, &["selection", "handles", "charHandles", "pathPointIndex", "objectPathOwnerId"]),
		"doc" => pick(&s, &["doc", "history"]),
		_ => {
			let mut all = s;
			all.remove("pointerLocked");
			all
		}
	}
}

/// The part of one draw a lane is measured on: `draw` (items, lights, background, fog; materials left to the picture
/// group's part `materials`), `materials`, `camera` (the draw's cameras and export camera) or all.
pub fn draw_part(draw: &Value, part: &str) -> Value {
	let mut d = draw.clone();
	if let Some(c) = d.get_mut("cameras") {
		*c = strip_shot(&Value::obj(vec![("cameras", c.clone())])).get("cameras").cloned().unwrap_or(Value::Null);
	}
	match part {
		"camera" => pick(&d, &["cameras", "exportCamera"]),
		"draw" | "materials" => {
			let mut out = pick(&d, &["items", "lights", "background", "fog"]);
			if let Some(Value::Arr(items)) = out.get_mut("items") {
				for item in items.iter_mut() {
					if part == "draw" {
						item.remove("materials");
					} else {
						*item = pick(item, &["materials"]);
					}
				}
			}
			out
		}
		_ => d,
	}
}
