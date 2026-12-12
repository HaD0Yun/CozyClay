//! The page's camera modes on the kernel view (lane page-modes), answered through `view.camera` on the open session:
//! - `sculptTurntable({ id, call, ... })`: Sculpt mode's turntable camera (sculpt_turntable.rs). `open` (`clientHeight`
//!   of the canvas, `aspect` of the main pane, `busy`) puts the turntable's camera in the main pane in place of the
//!   editor camera (DualRender's editor slot: `sculptMode ? sculptCamRef : editorCamRef`), `close` gives the editor
//!   camera back as it was; `busy`, `place` (`position`, `target`: sculptFraming), `input` (`event`: `{ type:
//!   "pointerdown" | "pointermove" | "pointerup" | "pointercancel" | "wheel", pointerId, button, clientX, clientY,
//!   modified, deltaY }`), `frame` (`pane`, `dock`: `[left, top, width, height]`). Answers `{ camera, grabbed,
//!   spinning, events }`.
//! - `navLock({ id, call, held, locked, pointerType })`: the navigation pointer lock of FlyControls (nav_lock.rs),
//!   `call`: `press`, `move`, `end`, `lost`, `change`, `error`, `refused`, `escape`, `unmount`. Answers `{ request,
//!   exit, end, stop }`.
//! - `shotHold({ on })`: App's `isInterrupted()` for the shot rigs (a take holds the shot camera).
//! - `shotShow({ position, pitch, yaw, roll, fov })`: the rail take's tick on the shot camera (use-rail-recording.jsx
//!   `tick`: position set, YXZ rotation, the lens when it changed).
//! - `shotLook()`: the shot camera as framingFromCamera reads it with App's `look`: `{ camera: { position, fov }, look:
//!   { yaw, pitch, roll } }` (the YXZ angles of its rotation, as syncShotCameraFromKernel reads them back).
//! - `walkEye({ id, call, events?, dt? })`: FlyControls on the shot camera during a walked performance (`camRef` is
//!   the shot camera while looking through it): `start` from the shot camera, `input` (oracle events, as view.event
//!   takes them), `frame` (`dt` seconds: the look and WASD walking), `end`. Answers `{ claims, navigating, cursor,
//!   moved }` (`moved`: the shot camera changed, so the page paints again).
//! - `orbitRun(steps)`, `navLockRun(steps)`: the same driven by a list of steps (the measure's form).
use super::nav_lock::{self, LockOut, NavLock};
use super::orbit_controls::{OrbitEvent, OrbitInput};
use super::sculpt_turntable::SculptTurntable;
use super::three_math::{perspective_projection, Euler, EulerOrder, Quaternion};
use super::{controls, CameraCtx, Claim, EditorEye};
use crate::page::session::Studio;
use crate::types::CamState;
use cc_doc::json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// What a run shows when this file answered.
pub const SIGN: &str = "PAGE-MODES-KERNEL";

pub const OPS: [&str; 9] = ["editorShow", "sculptTurntable", "navLock", "shotHold", "shotShow", "shotLook", "walkEye", "orbitRun", "navLockRun"];

struct Turntable {
	table: SculptTurntable,
	/// The editor eye the turntable stood in for.
	editor: EditorEye,
}

thread_local! {
	static TURNTABLES: RefCell<BTreeMap<String, Turntable>> = RefCell::new(BTreeMap::new());
	static LOCKS: RefCell<BTreeMap<String, NavLock>> = RefCell::new(BTreeMap::new());
	static WALKS: RefCell<BTreeMap<String, EditorEye>> = RefCell::new(BTreeMap::new());
}

fn num(v: &Value, k: &str) -> f64 {
	v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn arr<const N: usize>(v: Option<&Value>) -> Option<[f64; N]> {
	let a = v?.as_arr()?;
	if a.len() != N {
		return None;
	}
	let mut out = [f64::NAN; N];
	for (i, x) in a.iter().enumerate() {
		out[i] = x.as_f64().unwrap_or(f64::NAN);
	}
	Some(out)
}

fn id_of(p: &Value) -> String {
	p.get("id").and_then(Value::as_str).unwrap_or("main").to_string()
}

/// One orbit input from its JSON: `{ type, pointerId, button, clientX, clientY, modified, deltaY }`.
pub fn orbit_input(e: &Value) -> Option<OrbitInput> {
	let id = e.get("pointerId").and_then(Value::as_f64).unwrap_or(1.0) as i64;
	Some(match e.get("type").and_then(Value::as_str)? {
		"pointerdown" => OrbitInput::Down { pointer_id: id, button: num(e, "button") as i32, client_x: num(e, "clientX"), client_y: num(e, "clientY"), modified: e.get("modified").and_then(Value::as_bool).unwrap_or(false) },
		"pointermove" => OrbitInput::Move { client_x: num(e, "clientX"), client_y: num(e, "clientY") },
		"pointerup" => OrbitInput::Up { pointer_id: id },
		"pointercancel" => OrbitInput::Cancel { pointer_id: id },
		"wheel" => OrbitInput::Wheel { delta_y: num(e, "deltaY") },
		_ => return None,
	})
}

fn events_value(events: &[OrbitEvent]) -> Value {
	Value::Arr(events.iter().map(|e| Value::str(match e {
		OrbitEvent::Start => "start",
		OrbitEvent::Change => "change",
		OrbitEvent::End => "end",
	})).collect())
}

fn table_value(t: &mut SculptTurntable) -> Value {
	let events = events_value(&t.orbit.events);
	t.orbit.events.clear();
	Value::obj(vec![
		("camera", crate::oracle::cam_value(&Some(t.camera.clone()))),
		("target", Value::Arr(t.orbit.target.to_arr().iter().map(|x| Value::Num(*x)).collect())),
		("grabbed", Value::Bool(t.grabbed)),
		("spinning", Value::Bool(t.spinning())),
		("events", events),
	])
}

/// One turntable call (`open` makes it) on `t`.
fn table_call(t: &mut SculptTurntable, p: &Value) -> Result<(), String> {
	match p.get("call").and_then(Value::as_str).unwrap_or("") {
		"busy" => t.set_busy(p.get("busy").and_then(Value::as_bool).unwrap_or(false)),
		"place" => t.place(arr(p.get("position")).ok_or("place needs \"position\"")?, arr(p.get("target")).ok_or("place needs \"target\"")?),
		"input" => {
			if let Some(i) = p.get("event").and_then(orbit_input) {
				t.input(i);
			}
		}
		"frame" => t.frame(arr(p.get("pane")).unwrap_or([0.0; 4]), arr(p.get("dock"))),
		"open" | "state" => {}
		other => return Err(format!("sculptTurntable: \"{other}\" is not a call (open, busy, place, input, frame, state, close)")),
	}
	Ok(())
}

fn open_table(p: &Value) -> SculptTurntable {
	SculptTurntable::new(num(p, "clientHeight"), num(p, "aspect"), p.get("busy").and_then(Value::as_bool).unwrap_or(false))
}

/// The turntable's camera as the session's editor eye (the main pane draws it; the eye's frames turn it by its own
/// yaw and pitch, read back from the camera).
fn eye_of(cam: &CamState, speed: f64) -> EditorEye {
	let mut eye = EditorEye::from_cam(cam);
	eye.speed = speed;
	eye
}

fn sculpt_turntable(s: &mut Studio, p: &Value) -> Result<Value, String> {
	let id = id_of(p);
	let call = p.get("call").and_then(Value::as_str).unwrap_or("");
	TURNTABLES.with(|all| {
		let mut all = all.borrow_mut();
		if call == "open" {
			let editor = all.remove(&id).map_or_else(|| s.eye.clone(), |old| old.editor);
			all.insert(id.clone(), Turntable { table: open_table(p), editor });
		}
		if call == "close" {
			if let Some(old) = all.remove(&id) {
				s.eye = old.editor;
			}
			return Ok(Value::Null);
		}
		let t = all.get_mut(&id).ok_or_else(|| format!("sculptTurntable: no turntable \"{id}\" is open"))?;
		table_call(&mut t.table, p)?;
		s.eye = eye_of(&t.table.camera, s.eye.speed);
		Ok(table_value(&mut t.table))
	})
}

/// `orbitRun(steps)`: `{ op: "open", clientHeight, aspect, busy }` then `busy`, `place`, `input` (`event`), `frame`
/// steps; one row per step after `open`.
pub fn orbit_run(steps: &[Value]) -> Result<Value, String> {
	let mut table: Option<SculptTurntable> = None;
	let mut rows = Vec::new();
	for step in steps {
		let op = step.get("op").and_then(Value::as_str).unwrap_or("");
		if op == "open" {
			table = Some(open_table(step));
			continue;
		}
		let t = table.as_mut().ok_or("orbitRun: open first")?;
		let mut call = step.clone();
		call.set("call", Value::str(op));
		table_call(t, &call)?;
		rows.push(table_value(t));
	}
	Ok(Value::Arr(rows))
}

fn nav_lock(p: &Value) -> Result<Value, String> {
	let id = id_of(p);
	let held = p.get("held").and_then(Value::as_bool).unwrap_or(false);
	let locked = p.get("locked").and_then(Value::as_bool).unwrap_or(false);
	let pointer_type = p.get("pointerType").and_then(Value::as_str).unwrap_or("mouse");
	LOCKS.with(|all| {
		let mut all = all.borrow_mut();
		let lock = all.entry(id.clone()).or_default();
		let out = match p.get("call").and_then(Value::as_str).unwrap_or("") {
			"press" => lock.pressed(pointer_type, locked),
			"move" => lock.moved(held, pointer_type, locked),
			"end" => lock.ended(locked),
			"lost" => lock.lost_capture(held, locked),
			"change" => lock.lock_changed(held, locked),
			"error" => {
				lock.lock_error();
				LockOut::default()
			}
			"refused" => {
				lock.refused();
				LockOut::default()
			}
			"escape" => lock.escape(held, locked),
			"unmount" => {
				let o = lock.unmounted(held, locked);
				all.remove(&id);
				o
			}
			other => return Err(format!("navLock: \"{other}\" is not a call")),
		};
		Ok(nav_lock::out_value(&out))
	})
}

/// A panel or a framing command moved the working eye. Keep the same yaw/pitch for the next drag.
fn editor_show(s: &mut Studio, p: &Value) -> Result<Value, String> {
	let position = arr(p.get("position")).ok_or("editorShow needs a position")?;
	let (yaw, pitch) = (num(p, "yaw"), num(p, "pitch"));
	if !position.iter().all(|v| v.is_finite()) || !yaw.is_finite() || !pitch.is_finite() {
		return Err("editorShow needs finite coordinates".into());
	}
	s.eye.cam.position = position;
	s.eye.yaw = yaw;
	s.eye.pitch = pitch;
	controls::set_rotation(&mut s.eye.cam, pitch, yaw, 0.0);
	Ok(Value::Bool(true))
}

/// `camera.rotation.order = "YXZ"; camera.rotation.set(pitch, yaw, roll)`, the position and the lens of a rail take's
/// shown frame on the session's shot camera.
fn shot_show(s: &mut Studio, p: &Value) -> Result<Value, String> {
	let mut cam = s.shot_camera();
	cam.position = arr(p.get("position")).ok_or("shotShow needs \"position\"")?;
	controls::set_rotation(&mut cam, num(p, "pitch"), num(p, "yaw"), num(p, "roll"));
	let fov = num(p, "fov");
	if cam.fov != Some(fov) && !fov.is_nan() {
		cam.fov = Some(fov);
		if let Some(aspect) = cam.aspect {
			cam.projection = perspective_projection(fov, aspect, cam.near, cam.far, cam.zoom, cam.view_offset).e;
		}
	}
	s.shot = Some(cam);
	Ok(Value::Null)
}

fn shot_look(s: &Studio) -> Value {
	let cam = s.shot_camera();
	let e = Euler::from_quaternion(Quaternion::from_arr(cam.quaternion), EulerOrder::YXZ);
	let [x, y, z] = cam.position;
	Value::obj(vec![
		("camera", Value::obj(vec![("position", Value::obj(vec![("x", Value::Num(x)), ("y", Value::Num(y)), ("z", Value::Num(z))])), ("fov", cam.fov.map_or(Value::Null, Value::Num))])),
		("look", Value::obj(vec![("yaw", Value::Num(e.y)), ("pitch", Value::Num(e.x)), ("roll", Value::Num(e.z))])),
	])
}

fn walk_eye(s: &mut Studio, p: &Value) -> Result<Value, String> {
	let id = id_of(p);
	WALKS.with(|all| {
		let mut all = all.borrow_mut();
		match p.get("call").and_then(Value::as_str).unwrap_or("") {
			"start" => {
				// one FlyControls in the page: the fly speed it walks with is the one the editor flies with
				let mut eye = EditorEye::from_cam(&s.shot_camera());
				eye.speed = s.eye.speed;
				all.insert(id, eye);
				return Ok(Value::Null);
			}
			"end" => {
				if let Some(eye) = all.remove(&id) {
					s.eye.speed = eye.speed;
				}
				return Ok(Value::Null);
			}
			_ => {}
		}
		let eye = all.get_mut(&id).ok_or_else(|| format!("walkEye: no walk \"{id}\" is on"))?;
		let mut claims = Vec::new();
		let before = (eye.cam.position, eye.cam.quaternion);
		if p.get("call").and_then(Value::as_str) == Some("frame") {
			controls::fly_controls_frame(eye, true, num(p, "dt"));
		} else {
			// App's getPivot: the selection's centre, as the session gives it to the editor's FlyControls
			let ctx = CameraCtx { setup: &s.setup, enabled: true, pivot: s.pivot() };
			for e in p.get("events").and_then(Value::as_arr).unwrap_or(&[]) {
				let c = super::pointer(eye, &crate::oracle::parse_input(e), &ctx);
				claims.push(Value::str(if c == Claim::Taken { "taken" } else { "passed" }));
			}
		}
		s.shot = Some(eye.cam.clone());
		let moved = before != (eye.cam.position, eye.cam.quaternion);
		Ok(Value::obj(vec![("claims", Value::Arr(claims)), ("navigating", Value::Bool(eye.gesture.is_some())), ("cursor", Value::str(eye.cursor.clone())), ("moved", Value::Bool(moved))]))
	})
}

/// One call by its JS name on the session `s`; None when the op is not one of these.
pub fn answer(s: &mut Studio, op: &str, args: &[Value]) -> Option<Result<Value, String>> {
	let null = Value::Null;
	let a0 = args.first().unwrap_or(&null);
	Some(match op {
		"sculptTurntable" => sculpt_turntable(s, a0),
		"navLock" => nav_lock(a0),
		"shotHold" => {
			s.interrupted = a0.get("on").and_then(Value::as_bool).unwrap_or(false);
			Ok(Value::Null)
		}
		"editorShow" => editor_show(s, a0),
		"shotShow" => shot_show(s, a0),
		"shotLook" => Ok(shot_look(s)),
		"walkEye" => walk_eye(s, a0),
		"orbitRun" => orbit_run(a0.as_arr().unwrap_or(&[])),
		"navLockRun" => Ok(nav_lock::run_steps(a0.as_arr().unwrap_or(&[]))),
		"pageModesSign" => Ok(Value::str(SIGN)),
		_ => return None,
	})
}

/// The JS rows of the measure in one shape: the turntable rows as the recorder writes them (`camera.view` an array),
/// the kernel's (`cam_value`: `viewOffset` an object) turned into it.
pub fn orbit_row_js_shape(row: &Value) -> Value {
	let cam = row.get("camera").cloned().unwrap_or(Value::Null);
	let view = match cam.get("viewOffset") {
		Some(Value::Null) | None => cam.get("view").cloned().unwrap_or(Value::Null),
		Some(v) => Value::Arr(["fullWidth", "fullHeight", "offsetX", "offsetY", "width", "height"].iter().map(|k| v.get(k).cloned().unwrap_or(Value::Null)).collect()),
	};
	let pick = |k: &str| cam.get(k).cloned().unwrap_or(Value::Null);
	Value::obj(vec![
		("camera", Value::obj(vec![("position", pick("position")), ("quaternion", pick("quaternion")), ("fov", pick("fov")), ("aspect", pick("aspect")), ("projection", pick("projection")), ("view", view)])),
		("target", row.get("target").cloned().unwrap_or(Value::Null)),
		("grabbed", row.get("grabbed").cloned().unwrap_or(Value::Null)),
		("spinning", row.get("spinning").cloned().unwrap_or(Value::Null)),
		("events", row.get("events").cloned().unwrap_or(Value::Null)),
	])
}

/// The comparator of PORT-FULL.md line 1: numbers within 1e-5 (relative above 1), keys and the rest exact.
pub fn differ(a: &Value, b: &Value, path: &str) -> Option<String> {
	match (a, b) {
		(Value::Num(x), Value::Num(y)) => {
			if x == y || (x - y).abs() <= 1e-5 * x.abs().max(y.abs()).max(1.0) {
				None
			} else {
				Some(format!("{path}: {x} != {y}"))
			}
		}
		(Value::Arr(x), Value::Arr(y)) => {
			if x.len() != y.len() {
				return Some(format!("{path}: length {} != {}", x.len(), y.len()));
			}
			x.iter().zip(y).enumerate().find_map(|(i, (p, q))| differ(p, q, &format!("{path}[{i}]")))
		}
		(Value::Obj(oa), Value::Obj(ob)) => {
			let (ka, kb): (Vec<String>, Vec<String>) = (oa.iter().map(|(k, _)| k.clone()).collect(), ob.iter().map(|(k, _)| k.clone()).collect());
			let (mut sa, mut sb) = (ka.clone(), kb.clone());
			sa.sort();
			sb.sort();
			if sa != sb {
				return Some(format!("{path}: keys {sa:?} != {sb:?}"));
			}
			ka.iter().find_map(|k| differ(a.get(k).unwrap(), b.get(k).unwrap(), &format!("{path}.{k}")))
		}
		_ => {
			if a == b {
				None
			} else {
				Some(format!("{path}: {} != {}", a.to_json(), b.to_json()))
			}
		}
	}
}

#[cfg(test)]
mod corpus {
	use super::*;
	use std::io::BufRead;

	/// The recorded JS of the page's camera modes (tools/oracle/bind/modes-record.mjs) against this file's answers:
	/// CC_PAGE_MODES=<its out dir>. Prints `PAGE-MODES-KERNEL RUST n of N same`.
	#[test]
	fn page_modes_corpus() {
		let Ok(dir) = std::env::var("CC_PAGE_MODES") else { return };
		let started = std::time::Instant::now();
		let mut answering = std::time::Duration::ZERO;
		let (mut all, mut same) = (0usize, 0usize);
		let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
		let mut shown = 0;
		for (file, fname) in [("orbit.jsonl", "orbitRun"), ("navlock.jsonl", "navLockRun")] {
			let f = std::fs::File::open(std::path::Path::new(&dir).join(file)).unwrap();
			let (mut n, mut s) = (0, 0);
			for line in std::io::BufReader::new(f).lines() {
				let line = line.unwrap();
				if line.trim().is_empty() {
					continue;
				}
				let rec = cc_doc::json::parse(&line).unwrap();
				let args = rec.get("args").and_then(Value::as_arr).unwrap();
				let steps = args[0].as_arr().unwrap();
				let t = std::time::Instant::now();
				let got = if fname == "orbitRun" { orbit_run(steps).unwrap() } else { nav_lock::run_steps(steps) };
				answering += t.elapsed();
				let want = rec.get("out").and_then(Value::as_arr).unwrap();
				let got = got.as_arr().unwrap();
				assert_eq!(got.len(), want.len(), "{fname} rows");
				for (k, (g, w)) in got.iter().zip(want).enumerate() {
					n += 1;
					let g = if fname == "orbitRun" { orbit_row_js_shape(g) } else { g.clone() };
					match differ(&g, w, "") {
						None => s += 1,
						Some(d) => {
							*kinds.entry(format!("{fname} {}", d.split(':').next().unwrap_or("").split('[').next().unwrap_or(""))).or_default() += 1;
							if shown < 12 {
								shown += 1;
								eprintln!("DIFF {fname} {} step {k} ({}): {d}", rec.get("doc").and_then(Value::as_str).unwrap_or(""), steps[k + usize::from(fname == "orbitRun")].to_json());
							}
						}
					}
				}
			}
			eprintln!("{fname}: {n} steps, {s} same");
			all += n;
			same += s;
		}
		for (k, n) in &kinds {
			eprintln!("kind {k}: {n}");
		}
		eprintln!("{SIGN} RUST {same} of {all} same; answers {:.3} s, whole {:.3} s", answering.as_secs_f64(), started.elapsed().as_secs_f64());
		assert_eq!(same, all);
	}
}
