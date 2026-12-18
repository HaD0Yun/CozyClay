//! Entry slot `view.mode` (page/entry.rs). Owner: lane bind-playback (PORT-BIND.md).
//!
//! The editor, look-through, plan and poser cameras and their navigation, switched as the page switches them:
//! - `editor` / `look-through`: App.jsx `setLookThroughShot` (the main pane shows the shot camera through
//!   dualview.jsx's letterbox; the page's layout around the viewport changes with it, so the page sends its
//!   `setup` as it is now);
//! - `plan`: plan-navigation.js `usePlanNavigation` on the Top-View's host (`handles/plan_navigation.rs`): `on`
//!   opens it (its opening framing), `events` are the host's and the window's listeners (pointerdown, pointermove,
//!   pointerup, wheel, keydown, pointerenter, pointerleave, contextmenu), `planZoom` the layout's kept zoom, `host`
//!   the Top-View's rect and classes, `bounds` its content's (planContentBounds); each published view moves the
//!   plan's orthographic camera (`applyPlanView`) and the zooms it reports are answered (`onPlanZoom`);
//! - `poser`: the poser camera of pose mode (App.jsx's second PerspectiveCamera, FlyControls driving it with
//!   `poserLook` while `ikMode`): camera only, pose editing is the pose plan's.
//!
//! `events` (oracle event shape, as `view.input` takes them) on `look-through` drive the shot camera with FlyControls
//! (App.jsx: `camRef={ikMode ? poserCamRef : lookThroughShot ? shotCamRef : editorCamRef}`), on `poser` the poser
//! camera. Answers `{ state, mode, plan?, poser?, claims }`.
use crate::camera::{self, controls, CameraCtx, Claim, EditorEye};
use crate::handles::plan_navigation::{self as plan_nav, Bounds, PlanHost, PlanNavigation, Published};
use crate::page::session::Studio;
use crate::types::{CamState, Input};
use cc_doc::json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// App.jsx: the poser camera's mount (`position={[0.97, 1.62, 2.39]}`, near 0.1, far `WORLD.cameraFar`).
const POSER_POSITION: [f64; 3] = [0.97, 1.62, 2.39];

/// What the page holds beside the session for its other cameras.
#[derive(Default)]
struct Cameras {
	plan: Option<PlanNavigation>,
	/// The Top-View is up for a drawing (`open`): its effect frames the content each time it comes up.
	open: bool,
	/// The `planZoom` prop as last given: its effect runs when the prop changes (React's dependency check).
	plan_zoom: Option<f64>,
	host: Option<PlanHost>,
	bounds: Option<Bounds>,
	poser: Option<EditorEye>,
	/// FlyControls' look ref on the shot camera (App's `look`), made when look-through first navigates.
	shot_eye: Option<EditorEye>,
}

thread_local! {
	static CAMERAS: RefCell<BTreeMap<String, Cameras>> = RefCell::new(BTreeMap::new());
}

fn num(v: &Value, key: &str) -> f64 {
	v.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn host_of(v: &Value) -> PlanHost {
	let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
	PlanHost { left: num(v, "left"), top: num(v, "top"), width: num(v, "width"), height: num(v, "height"), plan: flag("plan"), collapsed: flag("collapsed") }
}

fn bounds_of(v: Option<&Value>) -> Option<Bounds> {
	let v = v.filter(|v| !v.is_null())?;
	Some(Bounds { min_x: num(v, "minX"), max_x: num(v, "maxX"), min_z: num(v, "minZ"), max_z: num(v, "maxZ") })
}

/// `applyPlanView(camera, view, aspect)` on the plan camera the session holds: frustum, centre, projection, world.
pub fn apply_published(cam: &mut CamState, p: &Published) {
	let f = p.frustum;
	let bounds = [f.left, f.right, f.top, f.bottom];
	cam.ortho = Some(bounds);
	cam.position[0] = f.x;
	cam.position[2] = f.z;
	cam.projection = camera::three_math::orthographic_projection(bounds, cam.near, cam.far, cam.zoom, cam.view_offset).e;
	controls::update_world(cam);
}

fn published_value(p: &Published) -> Value {
	let mut fields = vec![("view", Value::obj(vec![("x", Value::Num(p.view.x)), ("z", Value::Num(p.view.z)), ("zoom", Value::Num(p.view.zoom))]))];
	if let Some((zoom, kept)) = p.reported {
		fields.push(("zoom", Value::Num(zoom)));
		fields.push(("kept", Value::Bool(kept)));
	}
	Value::obj(fields)
}

fn claim_value(c: Claim) -> Value {
	Value::str(if c == Claim::Taken { "taken" } else { "passed" })
}

/// One plan listener event: `{ type, button?, buttons?, altKey?, clientX, clientY, deltaX?, deltaY?, code?, typing? }`.
fn plan_event(nav: &mut PlanNavigation, host: &PlanHost, bounds: Option<&Bounds>, e: &Value) -> (Option<Published>, Value) {
	let client = [num(e, "clientX"), num(e, "clientY")];
	let int = |k: &str| e.get(k).and_then(Value::as_f64).unwrap_or(0.0) as i32;
	let flag = |k: &str| e.get(k).and_then(Value::as_bool).unwrap_or(false);
	let out = match e.get("type").and_then(Value::as_str).unwrap_or("") {
		"pointerdown" => nav.on_down(int("button"), flag("altKey"), client, host),
		"pointermove" => nav.on_move(int("buttons"), client, host),
		"pointerup" | "pointercancel" | "blur" => nav.end_pan(),
		"wheel" => nav.on_wheel(num(e, "deltaX"), num(e, "deltaY"), client, host),
		"keydown" => nav.on_key(e.get("code").and_then(Value::as_str).unwrap_or(""), flag("typing"), bounds, host),
		"pointerenter" => {
			nav.on_enter();
			Default::default()
		}
		"pointerleave" => {
			nav.on_leave();
			Default::default()
		}
		"contextmenu" => plan_nav::PlanEventOut { prevent_default: nav.on_menu(host), ..Default::default() },
		other => return (None, Value::str(format!("unknown plan event \"{other}\""))),
	};
	let answer = Value::obj(vec![
		("preventDefault", Value::Bool(out.prevent_default)),
		("stopPropagation", Value::Bool(out.stop_propagation)),
		("cursor", out.cursor.map_or(Value::Null, Value::str)),
		("published", out.published.as_ref().map_or(Value::Null, published_value)),
	]);
	(out.published, answer)
}

/// FlyControls on one of the other cameras (the shot camera while looking through it, the poser camera).
fn drive(eye: &mut EditorEye, events: &[Value], s: &Studio) -> Vec<Value> {
	let ctx = CameraCtx { setup: &s.setup, enabled: !s.playing, pivot: None };
	let mut claims = Vec::new();
	for e in events {
		let input = crate::oracle::parse_input(e);
		claims.push(claim_value(camera::pointer(eye, &input, &ctx)));
	}
	camera::tick(eye, 0.0);
	claims
}

/// One mode request on the open session `s` (see the module's head).
pub fn mode(s: &mut Studio, params: &Value) -> Result<Value, String> {
	let name = params.get("view").and_then(Value::as_str).unwrap_or("main").to_string();
	let which = params.get("mode").and_then(Value::as_str).ok_or("view.mode needs \"mode\"")?.to_string();
	let on = params.get("on").and_then(Value::as_bool);
	let events: &[Value] = params.get("events").and_then(Value::as_arr).unwrap_or(&[]);
	if let Some(setup) = params.get("setup").filter(|v| !v.is_null()) {
		s.setup = crate::oracle::parse_setup(setup);
	}
	let mut cams = CAMERAS.with(|c| c.borrow_mut().remove(&name)).unwrap_or_default();
	let mut extra: Vec<(&str, Value)> = Vec::new();
	let result = (|| -> Result<(), String> {
		match which.as_str() {
			"editor" | "look-through" => {
				let look = match (which.as_str(), on) {
					("editor", Some(o)) => Some(!o),
					("look-through", Some(o)) => Some(o),
					_ => None,
				};
				if let Some(look) = look {
					s.look_through_shot = look;
					s.setup.look_through_shot = look;
					// FlyControls takes the shot camera's look from where the rig left it
					cams.shot_eye = None;
				}
				if !events.is_empty() {
					if !s.look_through_shot {
						return Err("view.mode: navigation events on look-through need look-through on".into());
					}
					let mut eye = cams.shot_eye.take().unwrap_or_else(|| EditorEye::from_cam(&s.shot_camera()));
					let claims = drive(&mut eye, events, s);
					s.shot = Some(eye.cam.clone());
					cams.shot_eye = Some(eye);
					extra.push(("claims", Value::Arr(claims)));
				}
			}
			"plan" => {
				if let Some(h) = params.get("host") {
					cams.host = Some(host_of(h));
				}
				if params.get("bounds").is_some() {
					cams.bounds = bounds_of(params.get("bounds"));
				}
				let host = cams.host.ok_or("view.mode plan needs \"host\" (the Top-View's rect and classes) once")?;
				let world = crate::scene::world_scale::WORLD.position;
				let zoom = params.get("planZoom").and_then(Value::as_f64);
				let nav = cams.plan.get_or_insert_with(|| PlanNavigation::new(zoom.unwrap_or(1.0), world));
				let mut published: Vec<Published> = Vec::new();
				if let Some(z) = zoom.filter(|z| cams.plan_zoom.is_none_or(|last| last.to_bits() != z.to_bits())) {
					if cams.plan_zoom.is_some() {
						published.extend(nav.set_plan_zoom(z, &host));
					}
					cams.plan_zoom = Some(z);
				}
				if let Some(o) = on.filter(|o| *o != cams.open) {
					cams.open = o;
					published.extend(nav.set_open(o, cams.bounds.as_ref(), &host));
				}
				let mut answers = Vec::new();
				for e in events {
					let (p, a) = plan_event(nav, &host, cams.bounds.as_ref(), e);
					published.extend(p);
					answers.push(a);
				}
				if let Some(cam) = s.plan.as_mut() {
					for p in &published {
						apply_published(cam, p);
					}
				}
				extra.push((
					"plan",
					Value::obj(vec![
						("view", Value::obj(vec![("x", Value::Num(nav.view.x)), ("z", Value::Num(nav.view.z)), ("zoom", Value::Num(nav.view.zoom))])),
						("keptZoom", Value::Num(nav.kept_zoom)),
						("events", Value::Arr(answers)),
						// every view published by this request in order (the effects' and the listeners'), with the zoom
						// each reported to the layout (`onPlanZoom(zoom, kept)`)
						("published", Value::Arr(published.iter().map(published_value).collect())),
					]),
				));
			}
			"poser" => {
				if on == Some(false) {
					cams.poser = None;
				} else {
					let fov = params.get("fov").and_then(Value::as_f64);
					let eye = cams.poser.get_or_insert_with(|| {
						let mut cam = s.eye.cam.clone();
						cam.position = POSER_POSITION;
						controls::set_rotation(&mut cam, 0.0, 0.0, 0.0);
						EditorEye::from_cam(&cam)
					});
					if let Some(f) = fov {
						eye.cam.fov = Some(f);
					}
					let claims = drive(eye, events, s);
					extra.push(("poser", crate::oracle::cam_value(&Some(eye.cam.clone()))));
					extra.push(("claims", Value::Arr(claims)));
				}
			}
			other => return Err(format!("view.mode: \"{other}\" is not a mode (editor, look-through, plan, poser)")),
		}
		Ok(())
	})();
	CAMERAS.with(|c| c.borrow_mut().insert(name, cams));
	result?;
	s.settle();
	let mut fields = vec![("state", crate::oracle::state_value(&s.state())), ("mode", Value::str(which))];
	fields.extend(extra);
	Ok(Value::obj(fields))
}

#[cfg(test)]
mod tests {
	use crate::page::surface::call;
	use cc_doc::json::Value;

	/// The listeners against the JS hook run in Node (tools/oracle/bind/playback-plan-listeners.mjs), through the
	/// entry `view.mode` on a session opened from a recorded state: CC_BIND_PLAN_LISTENERS=<its output>,
	/// CC_BIND_FURNITURE=<the bind furniture corpus> (any rest show opens the session).
	#[test]
	fn plan_listeners_as_the_js() {
		let (Ok(reference), Ok(corpus)) = (std::env::var("CC_BIND_PLAN_LISTENERS"), std::env::var("CC_BIND_FURNITURE")) else { return };
		let reference = crate::oracle::read_json(std::path::Path::new(&reference));
		let corpus = std::path::Path::new(&corpus);
		let rest = std::fs::read_dir(corpus).unwrap().filter_map(|e| e.ok()).map(|e| e.path().join("rest.json")).filter(|p| p.exists()).min().unwrap();
		let rest = crate::oracle::read_json(&rest);
		let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
		let close = |a: f64, b: f64| a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0);
		let (mut steps, mut same, mut sequences) = (0, 0, 0);
		let mut first: Vec<String> = Vec::new();
		for (n, seq) in reference.get("sequences").and_then(Value::as_arr).unwrap().iter().enumerate() {
			sequences += 1;
			let view = Value::str(format!("plan-{n}"));
			let v = |extra: Vec<(&str, Value)>| {
				let mut fields = vec![("view", view.clone()), ("mode", Value::str("plan"))];
				fields.extend(extra);
				Value::obj(fields)
			};
			call("view.open", &Value::obj(vec![("view", view.clone()), ("setup", rest.get("setup").cloned().unwrap()), ("state", rest.get("state").cloned().unwrap())])).unwrap();
			let start = seq.get("start").unwrap();
			call("view.mode", &v(vec![("host", start.get("host").cloned().unwrap()), ("planZoom", start.get("planZoom").cloned().unwrap()), ("bounds", start.get("bounds").cloned().unwrap())])).unwrap();
			let (mut cursor, mut published) = (String::new(), false);
			for (k, step) in seq.get("steps").and_then(Value::as_arr).unwrap().iter().enumerate() {
				steps += 1;
				let input = step.get("input").unwrap();
				let answer = match input.get("type").and_then(Value::as_str).unwrap() {
					"open" => call("view.mode", &v(vec![("on", input.get("on").cloned().unwrap())])),
					"planZoom" => call("view.mode", &v(vec![("planZoom", input.get("planZoom").cloned().unwrap())])),
					_ => call("view.mode", &v(vec![("events", Value::Arr(vec![input.clone()]))])),
				}
				.unwrap();
				let events = answer.path(&["plan", "events"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
				let flag = |k: &str| events.first().and_then(|e| e.get(k)).and_then(Value::as_bool).unwrap_or(false);
				if let Some(c) = events.first().and_then(|e| e.get("cursor")).and_then(Value::as_str) {
					cursor = c.to_string();
				}
				let all = answer.path(&["plan", "published"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
				let reports: Vec<(f64, bool)> = all.iter().filter(|p| p.get("zoom").is_some()).map(|p| (num(p, "zoom"), p.get("kept").and_then(Value::as_bool).unwrap())).collect();
				let want_reports: Vec<(f64, bool)> = step.get("reports").and_then(Value::as_arr).unwrap().iter().map(|r| (num(r, "zoom"), r.get("kept").and_then(Value::as_bool).unwrap())).collect();
				let cam = answer.path(&["state", "cameras", "plan"]).cloned().unwrap_or(Value::Null);
				let want_cam = step.get("camera").unwrap();
				published |= num(want_cam, "top") != 1.0;
				let mut why = Vec::new();
				if flag("preventDefault") != step.get("prevented").and_then(Value::as_bool).unwrap() {
					why.push("preventDefault");
				}
				if flag("stopPropagation") != step.get("stopped").and_then(Value::as_bool).unwrap() {
					why.push("stopPropagation");
				}
				if cursor != step.get("cursor").and_then(Value::as_str).unwrap() {
					why.push("cursor");
				}
				let kind = input.get("type").and_then(Value::as_str).unwrap();
				if reports.len() != want_reports.len() || reports.iter().zip(&want_reports).any(|(a, b)| !close(a.0, b.0) || a.1 != b.1) {
					why.push("reports");
				}
				if published {
					let pos = cam.get("position").and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
					let got = [num(&cam, "top"), num(&cam, "bottom"), num(&cam, "left"), num(&cam, "right"), pos.first().and_then(Value::as_f64).unwrap_or(f64::NAN), pos.get(2).and_then(Value::as_f64).unwrap_or(f64::NAN)];
					let want = [num(want_cam, "top"), num(want_cam, "bottom"), num(want_cam, "left"), num(want_cam, "right"), num(want_cam, "x"), num(want_cam, "z")];
					if got.iter().zip(&want).any(|(a, b)| !close(*a, *b)) {
						why.push("camera");
					}
				}
				if why.is_empty() {
					same += 1;
				} else if first.len() < 12 {
					first.push(format!("sequence {n} step {k} {kind}: {}", why.join(",")));
				}
			}
			let _ = call("view.close", &Value::obj(vec![("view", view.clone())]));
		}
		eprintln!("plan listeners: {sequences} sequences, {steps} steps, {same} the same as the JS");
		for f in &first {
			eprintln!("  {f}");
		}
		assert_eq!(same, steps);
	}
}
