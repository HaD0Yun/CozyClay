//! Lane tr-camera: the page's camera, travel and placement modules answered by the kernel through `view.camera`
//! (page/slots/camera_modules.rs), one op per JS function by its JS name, the JS's arguments as JSON. The page's glue is
//! `src/kernel/camera-kernel.js`. Each op names the JS file it replaces; the Rust it calls is the port beside it:
//!
//! - fly-speed.js: `clampFlySpeed`, `stepFlySpeed` (fly_speed.rs)
//! - dolly-spring.js: `substeppedSpringStep`, `pullReach`, `joinedStep` (dolly_spring.rs)
//! - controls.jsx: `forwardFrom`, `aimAt` (controls.rs; FlyControls itself is the kernel view's, controls.rs)
//! - editor-view-frame.js: `frameEditorView` answers the look angles and the rotation the camera takes
//! - plan-navigation.js: `planZoomLabel`, `applyPlanView` (the frustum), `planContentBounds`, `openingPlanView`,
//!   `pannedPlanView`, `zoomedPlanView` (handles/plan_navigation.rs)
//! - route-owner.js: `routeOwnerFor` answers the owner's index in the list (handles/route_owner.rs)
//! - root-path.js: `sampleRootPath`, `resolveCharacterPlacement`, `placementAt` (scene/root_path.rs)
//! - object-travel.js: `travelPose`, `trackShown`, `trackLevel`, `sceneObjectTravelMatrixAt`,
//!   `sceneObjectCarryMatrixAt`, `carriedPointAt`, `sceneObjectsAt` (scene/object_travel_page.rs); a take's tracks are
//!   kept here by the page's key (`keepTracks`) so a reader that asks every frame sends them once
//! - camera-move.js: `cameraPresets` (CAMERA_PRESETS), `ease` (EASES[name](t)), `easeNames`, `cameraMoveAtKeyed`
//!   (cameraMoveAt with `subject` a function of the frame, given as its answer at each key)
//! - camera-direction.js: `buildShotCameraTracks` (its callbacks as tables: `yaws` per shot, `aims` per `id|frame`,
//!   `bodies` per frame), `cameraKeyStops`, `cameraKeyWarnings` (camera_direction.rs)
//! - closeup-framing.js: `closeupTargets`, `figureSpot`, `closeupCameras` (closeup_framing.rs)
use super::controls::{aim_at, forward_from};
use super::cuts::js_num;
use super::{dolly_spring, fly_speed};
use crate::handles::plan_navigation as plan;
use crate::scene::js::{finite, to_number};
use crate::scene::object_travel_page::{self as travel, PageTake};
use crate::scene::root_path;
use crate::scene::world_scale::WORLD;
use cc_doc::json::Value;
use std::cell::RefCell;

/// The ops this file answers.
pub const OPS: [&str; 36] = [
	"cameraMoveAtKeyed",
	"buildShotCameraTracks",
	"cameraKeyStops",
	"cameraKeyWarnings",
	"clampFlySpeed",
	"stepFlySpeed",
	"substeppedSpringStep",
	"pullReach",
	"joinedStep",
	"forwardFrom",
	"aimAt",
	"frameEditorView",
	"planZoomLabel",
	"applyPlanView",
	"planContentBounds",
	"openingPlanView",
	"pannedPlanView",
	"zoomedPlanView",
	"routeOwnerFor",
	"sampleRootPath",
	"resolveCharacterPlacement",
	"placementAt",
	"keepTracks",
	"travelPose",
	"trackShown",
	"trackLevel",
	"sceneObjectTravelMatrixAt",
	"sceneObjectCarryMatrixAt",
	"carriedPointAt",
	"sceneObjectsAt",
	"cameraPresets",
	"ease",
	"easeNames",
	"closeupTargets",
	"figureSpot",
	"closeupCameras",
];

/// How many takes' tracks are kept at once (the page asks with a handful: the timeline's, a ghost's, an export's).
const KEPT: usize = 16;

thread_local! {
	static TRACKS: RefCell<Vec<(String, Value)>> = const { RefCell::new(Vec::new()) };
}

fn num(x: f64) -> Value {
	Value::Num(x)
}
fn xyz(v: super::three_math::Vector3) -> Value {
	Value::obj(vec![("x", num(v.x)), ("y", num(v.y)), ("z", num(v.z))])
}
fn vec3(v: Option<&Value>) -> super::three_math::Vector3 {
	let n = |k: &str| v.and_then(|v| v.get(k)).map(to_number).unwrap_or(f64::NAN);
	super::three_math::Vector3::new(n("x"), n("y"), n("z"))
}

/// The take an op reads: `{ frameCount, fps, objectTracks }` or `{ frameCount, fps, tracks: key }` (kept by
/// `keepTracks`). A key not kept is an error the glue answers by keeping it again.
fn take_of(v: Option<&Value>) -> Result<PageTake, String> {
	let Some(v) = v else { return Ok(PageTake::from_value(None)) };
	if let Some(key) = v.get("tracks").and_then(Value::as_str) {
		let tracks = TRACKS.with(|t| t.borrow().iter().find(|(k, _)| k == key).map(|(_, x)| x.clone())).ok_or_else(|| format!("$tracks {key}"))?;
		let mut take = PageTake::from_value(Some(v));
		take.tracks = travel::tracks_of(Some(&tracks));
		return Ok(take);
	}
	Ok(PageTake::from_value(Some(v)))
}

fn objects_of(v: Option<&Value>) -> &[Value] {
	v.and_then(Value::as_arr).unwrap_or(&[])
}

fn plan_view(v: Option<&Value>) -> plan::PlanView {
	let n = |k: &str| v.and_then(|v| v.get(k)).map(to_number).unwrap_or(f64::NAN);
	plan::PlanView { x: n("x"), z: n("z"), zoom: n("zoom") }
}
fn plan_view_value(v: &plan::PlanView) -> Value {
	Value::obj(vec![("x", num(v.x)), ("z", num(v.z)), ("zoom", num(v.zoom))])
}
fn bounds_of(v: Option<&Value>) -> Option<plan::Bounds> {
	let v = v.filter(|v| !v.is_null())?;
	let n = |k: &str| v.get(k).map(to_number).unwrap_or(f64::NAN);
	Some(plan::Bounds { min_x: n("minX"), max_x: n("maxX"), min_z: n("minZ"), max_z: n("maxZ") })
}

/// root-path.js `base` of resolveCharacterPlacement: { x, y? (when finite), z, rot, posture, pose }.
fn placement_base(character: &Value) -> Value {
	let mut out = Value::obj(Vec::<(&str, Value)>::new());
	let mut copy = |k: &str| {
		if let Some(v) = character.get(k) {
			out.set(k, v.clone());
		}
	};
	copy("x");
	if finite(character.get("y")).is_some() {
		copy("y");
	}
	copy("z");
	copy("rot");
	copy("posture");
	// the page's glue puts the character's own pose here (it is not sent)
	out.set("pose", Value::Null);
	out
}

/// `{ ...a, ...b }`.
fn spread(a: &Value, b: &Value) -> Value {
	let mut out = a.clone();
	if let Some(fields) = b.as_obj() {
		for (k, v) in fields {
			out.set(k, v.clone());
		}
	}
	out
}

/// root-path.js `resolveCharacterPlacement(character, frame, { takeRoot })`.
fn resolve_character_placement(character: &Value, frame: f64, take_root: Option<&Value>) -> Value {
	let base = placement_base(character);
	if let Some(root) = take_root.filter(|r| !r.is_null()) {
		return spread(&base, root);
	}
	match root_path::sample_root_path(character, frame) {
		Some((x, z, heading, posture, y)) => {
			let mut out = base;
			out.set("x", num(x));
			out.set("z", num(z));
			out.set("rot", num(heading));
			out.set("posture", Value::Str(posture));
			out.set("y", num(y));
			out
		}
		None => base,
	}
}

/// root-path.js `placementAt(character, frame, { takeRoot })` over the fields it reads (x, y, z, rot, posture, model,
/// scale, layer.waypoints, placementKeys): `None` when the character itself is the answer, `{ $merge: { x, z, rot } }`
/// for `{ ...character, ...keyed }`, else the placement (its `pose` the glue's to fill).
fn placement_at(character: &Value, frame: f64, take_root: Option<&Value>) -> Option<Value> {
	if take_root.is_some_and(|r| !r.is_null()) {
		return Some(resolve_character_placement(character, frame, take_root));
	}
	if let Some(rows) = character.get("placementKeys").and_then(Value::as_arr) {
		if let Some((x, z, rot)) = root_path::sample_placement(rows, frame) {
			return Some(Value::obj(vec![("$merge", Value::obj(vec![("x", num(x)), ("z", num(z)), ("rot", num(rot))]))]));
		}
	}
	if character.get("model").and_then(Value::as_str) == Some("proxy-figure") {
		return Some(resolve_character_placement(character, frame, None));
	}
	None
}

fn opt_matrix(m: Option<[f64; 16]>) -> Value {
	m.map(|m| travel::matrix_value(&m)).unwrap_or(Value::Null)
}

fn point3(v: &Value) -> Option<[f64; 3]> {
	if v.is_null() {
		return None;
	}
	let n = |k: &str| v.get(k).map(to_number).unwrap_or(f64::NAN);
	Some([n("x"), n("y"), n("z")])
}

/// camera-direction.js `buildShotCameraTracks` over its callbacks' answers: `{ shots, subjectTrack, fps, filmback,
/// fovDeg, yaws: [deg per shot], aims: { "id|frame": point | null }, bodies: { frame: [[x, y, z]...] | null } }`.
fn build_shot_camera_tracks(o: &Value) -> Value {
	use super::camera_direction::{build_shot_camera_tracks as build, TrackInputs};
	let shots = o.get("shots").and_then(Value::as_arr).unwrap_or(&[]);
	let track: Vec<Option<[f64; 3]>> = o.get("subjectTrack").and_then(Value::as_arr).unwrap_or(&[]).iter().map(point3).collect();
	let yaws = o.get("yaws").and_then(Value::as_arr).unwrap_or(&[]);
	let aims = o.get("aims");
	let bodies = o.get("bodies");
	let yaw_deg_of = |shot: &Value| -> f64 {
		let i = shots.iter().position(|s| std::ptr::eq(s, shot)).unwrap_or(usize::MAX);
		yaws.get(i).map(to_number).unwrap_or(0.0)
	};
	let aim_at = |id: &str, frame: f64| -> Option<[f64; 3]> { aims.and_then(|a| a.get(&format!("{id}|{frame}"))).and_then(point3) };
	let body_at = |frame: f64| -> Option<Vec<[f64; 3]>> {
		let rows = bodies.and_then(|b| b.get(&format!("{frame}"))).and_then(Value::as_arr)?;
		Some(rows.iter().map(|p| {
			let p = p.as_arr().unwrap_or(&[]);
			let n = |i: usize| p.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
			[n(0), n(1), n(2)]
		}).collect())
	};
	let inputs = TrackInputs {
		subject_track: &track,
		fps: o.get("fps").map(to_number).unwrap_or(f64::NAN),
		yaw_deg_of: &yaw_deg_of,
		aim_at: &aim_at,
		filmback: super::camera_move::filmback_of(o.get("filmback")),
		body_at: &body_at,
		fov_deg: o.get("fovDeg").filter(|v| !v.is_null()).map(to_number).unwrap_or(45.0),
	};
	Value::Arr(
		build(shots, &inputs)
			.into_iter()
			.map(|s| match s {
				None => Value::Null,
				Some(s) => {
					let mut out = Value::obj(vec![("pos", xyz(s.pos)), ("yaw", num(s.yaw)), ("pitch", num(s.pitch))]);
					if let Some(v) = s.s {
						out.set("s", num(v));
					}
					if let Some(v) = s.fov_deg {
						out.set("fovDeg", num(v));
					}
					if let Some(v) = s.roll_deg {
						out.set("rollDeg", num(v));
					}
					out
				}
			})
			.collect(),
	)
}

/// The camera keys as camera_key_stops reads them.
fn key_stops(keys: Option<&Value>) -> Vec<f64> {
	let keys: Vec<(f64, [f64; 3], f64, f64, f64, Option<String>)> = keys
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.map(|k| {
			let f = k.get("framing").unwrap_or(&Value::Null);
			let n = |v: Option<&Value>| v.map(to_number).unwrap_or(f64::NAN);
			let pos = f.get("pos");
			(
				n(k.get("frame")),
				[n(pos.and_then(|p| p.get("x"))), n(pos.and_then(|p| p.get("y"))), n(pos.and_then(|p| p.get("z")))],
				n(f.get("yaw")),
				n(f.get("pitch")),
				n(f.get("fovDeg")),
				k.get("ease").and_then(Value::as_str).map(str::to_string),
			)
		})
		.collect();
	super::camera_direction::camera_key_stops(&keys)
}

/// camera-direction.js `cameraKeyWarnings(shot)`: a receipt warning for keys that halt a move.
fn camera_key_warnings(shot: &Value) -> Value {
	let stops = key_stops(shot.get("cameraKeys"));
	if stops.is_empty() {
		return Value::Arr(Vec::new());
	}
	let text = |f: &f64| cc_doc::json::fmt_number(*f);
	let mut listed = stops.iter().take(4).map(text).collect::<Vec<_>>().join(", ");
	if stops.len() > 4 {
		listed.push_str(&format!(" +{}", stops.len() - 4));
	}
	let message: String = format!("Camera stops at keys {listed} (keys ease in/out); use a rail (shot.setCameraRail) or 2 keys.").chars().take(120).collect();
	Value::Arr(vec![Value::obj(vec![("code", Value::str("CAMERA_KEY_STOPS")), ("id", shot.get("id").cloned().unwrap_or(Value::Null)), ("count", num(stops.len() as f64)), ("message", Value::Str(message))])])
}

/// One op of this lane, or None for an op it does not answer.
pub fn answer(op: &str, args: &[Value]) -> Option<Result<Value, String>> {
	let a = |i: usize| args.get(i);
	let n = |i: usize| js_num(a(i));
	let id = |i: usize| a(i).and_then(Value::as_str).unwrap_or("");
	Some(Ok(match op {
		"clampFlySpeed" => num(fly_speed::clamp_fly_speed(to_number(a(0).unwrap_or(&Value::Num(f64::NAN))))),
		"stepFlySpeed" => num(fly_speed::step_fly_speed(n(0), n(1))),
		"substeppedSpringStep" => {
			let (p, v) = dolly_spring::substepped_spring_step(n(0), n(1), n(2), n(3), n(4));
			Value::Arr(vec![num(p), num(v)])
		}
		"pullReach" => num(dolly_spring::pull_reach(n(0), n(1), n(2))),
		"joinedStep" => {
			let (s, ahead) = dolly_spring::joined_step(n(0), n(1), n(2), n(3), n(4), n(5));
			Value::Arr(vec![num(s), num(ahead)])
		}
		"forwardFrom" => xyz(forward_from(n(0), n(1))),
		"aimAt" => {
			let (yaw, pitch) = aim_at(vec3(a(0)), vec3(a(1)));
			Value::obj(vec![("yaw", num(yaw)), ("pitch", num(pitch))])
		}
		// editor-view-frame.js: the look angles, and the camera's position and YXZ rotation (x pitch, y yaw, z 0)
		"frameEditorView" => {
			let (yaw, pitch) = aim_at(vec3(a(0)), vec3(a(1)));
			Value::obj(vec![("yaw", num(yaw)), ("pitch", num(pitch)), ("position", xyz(vec3(a(0)))), ("rotation", Value::Arr(vec![num(pitch), num(yaw), num(0.0)]))])
		}
		"planZoomLabel" => Value::Str(plan::plan_zoom_label(n(0))),
		"applyPlanView" => {
			let f = plan::apply_plan_view(&plan_view(a(0)), n(1), WORLD.position);
			Value::obj(vec![("top", num(f.top)), ("bottom", num(f.bottom)), ("left", num(f.left)), ("right", num(f.right)), ("x", num(f.x)), ("z", num(f.z))])
		}
		"planContentBounds" => {
			let c = a(0);
			let points: Vec<(f64, f64)> = c.and_then(|c| c.get("points")).and_then(Value::as_arr).unwrap_or(&[]).iter().filter(|p| !p.is_null()).map(|p| (p.get("x").map(to_number).unwrap_or(f64::NAN), p.get("z").map(to_number).unwrap_or(f64::NAN))).collect();
			let boxes: Vec<plan::PlanBox> = c
				.and_then(|c| c.get("boxes"))
				.and_then(Value::as_arr)
				.unwrap_or(&[])
				.iter()
				.map(|b| {
					let g = |k: &str| b.get(k).map(to_number).unwrap_or(f64::NAN);
					plan::PlanBox { x: g("x"), z: g("z"), yaw: b.get("yaw").filter(|v| !v.is_null()).map(to_number), width: g("width"), depth: g("depth") }
				})
				.collect();
			match plan::plan_content_bounds(&points, &boxes) {
				Some(b) => Value::obj(vec![("minX", num(b.min_x)), ("maxX", num(b.max_x)), ("minZ", num(b.min_z)), ("maxZ", num(b.max_z))]),
				None => Value::Null,
			}
		}
		"openingPlanView" => plan_view_value(&plan::opening_plan_view(bounds_of(a(0)).as_ref(), n(1), n(2), WORLD.position)),
		"pannedPlanView" => {
			let moved = plan::panned_plan_view(&plan_view(a(0)), n(1), n(2), n(3), WORLD.position);
			spread(a(0).unwrap_or(&Value::Null), &Value::obj(vec![("x", num(moved.x)), ("z", num(moved.z))]))
		}
		"zoomedPlanView" => plan_view_value(&plan::zoomed_plan_view(&plan_view(a(0)), n(1), n(2), n(3), n(4), WORLD.position)),
		"routeOwnerFor" => {
			let selected = a(1).and_then(Value::as_str);
			match crate::handles::route_owner::route_owner_for(objects_of(a(0)), selected) {
				Some(i) => num(i as f64),
				None => Value::Null,
			}
		}
		"sampleRootPath" => match root_path::sample_root_path(a(0).unwrap_or(&Value::Null), n(1)) {
			Some((x, z, heading, posture, y)) => Value::obj(vec![("x", num(x)), ("z", num(z)), ("heading", num(heading)), ("posture", Value::Str(posture)), ("y", num(y))]),
			None => Value::Null,
		},
		"resolveCharacterPlacement" => resolve_character_placement(a(0).unwrap_or(&Value::Null), n(1), a(2)),
		// null: the character itself is the placement (the glue hands back the caller's object)
		"placementAt" => placement_at(a(0).unwrap_or(&Value::Null), n(1), a(2)).unwrap_or(Value::Null),
		"keepTracks" => {
			let key = id(0).to_string();
			let tracks = a(1).cloned().unwrap_or(Value::Null);
			TRACKS.with(|t| {
				let mut t = t.borrow_mut();
				t.retain(|(k, _)| *k != key);
				t.push((key, tracks));
				while t.len() > KEPT {
					t.remove(0);
				}
			});
			Value::Bool(true)
		}
		"travelPose" => {
			let at = a(1).unwrap_or(&Value::Null);
			let opt = |k: &str| at.get(k).filter(|v| !v.is_null()).map(to_number);
			let (rx, r, rz) = travel::travel_pose(a(0).unwrap_or(&Value::Null), opt("rot"), opt("bank"), opt("pitch"));
			Value::obj(vec![("rotX", num(rx)), ("rot", num(r)), ("rotZ", num(rz))])
		}
		"trackShown" => {
			let take = match take_of(a(2)) {
				Ok(t) => t,
				Err(e) => return Some(Err(e)),
			};
			let objects = a(3).and_then(Value::as_arr);
			Value::Bool(travel::track_shown(id(0), n(1), &take, objects))
		}
		"trackLevel" => match take_of(a(2)) {
			Ok(take) => num(travel::track_level(id(0), n(1), &take)),
			Err(e) => return Some(Err(e)),
		},
		"sceneObjectTravelMatrixAt" => match take_of(a(3)) {
			Ok(take) => opt_matrix(travel::scene_object_travel_matrix_at(objects_of(a(0)), id(1), n(2), &take)),
			Err(e) => return Some(Err(e)),
		},
		"sceneObjectCarryMatrixAt" => match take_of(a(3)) {
			Ok(take) => opt_matrix(travel::scene_object_carry_matrix_at(objects_of(a(0)), id(1), n(2), &take)),
			Err(e) => return Some(Err(e)),
		},
		// null: the point comes back unchanged (the glue hands back the caller's object)
		"carriedPointAt" => match take_of(a(4)) {
			Ok(take) => travel::carried_point_at(objects_of(a(0)), a(1).and_then(Value::as_str), a(2).unwrap_or(&Value::Null), n(3), &take).unwrap_or(Value::Null),
			Err(e) => return Some(Err(e)),
		},
		// null: the list as it is; else one entry per record, null for a record left as it is
		"sceneObjectsAt" => match take_of(a(2)) {
			Ok(take) => match travel::scene_objects_at(objects_of(a(0)), n(1), &take) {
				Some(list) => Value::Arr(list.into_iter().map(|r| r.unwrap_or(Value::Null)).collect()),
				None => Value::Null,
			},
			Err(e) => return Some(Err(e)),
		},
		"cameraPresets" => Value::Obj(
			super::camera_move::CAMERA_PRESETS
				.iter()
				.map(|(id, label, azimuth, height, focal, fraction)| {
					(
						id.to_string(),
						Value::obj(vec![("id", Value::str(*id)), ("label", Value::str(*label)), ("azimuthDeg", num(*azimuth)), ("height", num(*height)), ("focalMm", num(*focal)), ("subjectFraction", num(*fraction))]),
					)
				})
				.collect(),
		),
		"ease" => match super::camera_move::ease_named(a(0).and_then(Value::as_str)) {
			Some(f) => num(f(n(1))),
			None => return Some(Err(format!("EASES has no \"{}\"", id(0)))),
		},
		"easeNames" => Value::Arr(["easeInOut", "linear", "easeIn", "easeOut"].iter().map(|s| Value::str(*s)).collect()),
		// camera-move.js cameraMoveAt(keys, subject, frame, filmback) with subject(frame) answered at each key (`at`)
		"cameraMoveAtKeyed" => {
			let keys = a(0).and_then(Value::as_arr).unwrap_or(&[]);
			let at = a(1).and_then(Value::as_arr).unwrap_or(&[]);
			let frame = n(2);
			let (Some(first), Some(last)) = (keys.first(), keys.last()) else { return Some(Ok(Value::Null)) };
			let kf = |k: &Value| js_num(k.get("frame"));
			let stored = |k: &Value| k.get("framing").cloned().unwrap_or(Value::Null);
			if frame <= kf(first) {
				return Some(Ok(stored(first)));
			}
			if frame >= kf(last) {
				return Some(Ok(stored(last)));
			}
			for i in 0..keys.len() - 1 {
				let (ka, kb) = (&keys[i], &keys[i + 1]);
				if frame <= kf(kb) {
					let anchor = Value::obj(vec![("from", at.get(i).cloned().unwrap_or(Value::Null)), ("to", at.get(i + 1).cloned().unwrap_or(Value::Null))]);
					let t = num((frame - kf(ka)) / (kf(kb) - kf(ka)));
					return Some(super::camera_move::interpolate_framing_value(ka.get("framing"), kb.get("framing"), Some(&anchor), Some(&t), ka.get("ease").and_then(Value::as_str), a(3)));
				}
			}
			stored(last)
		}
		"buildShotCameraTracks" => build_shot_camera_tracks(a(0).unwrap_or(&Value::Null)),
		"cameraKeyStops" => Value::Arr(key_stops(a(0)).into_iter().map(num).collect()),
		"cameraKeyWarnings" => camera_key_warnings(a(0).unwrap_or(&Value::Null)),
		"closeupTargets" | "figureSpot" | "closeupCameras" => return super::closeup_framing::answer(op, args),
		_ => return None,
	}))
}

#[cfg(test)]
mod tests {
	use super::answer;
	use cc_doc::json::{self, Value};

	fn call(op: &str, args: &str) -> Value {
		let args = json::parse(args).unwrap();
		answer(op, args.as_arr().unwrap()).unwrap().unwrap()
	}

	#[test]
	fn fly_speed_and_spring() {
		assert_eq!(call("stepFlySpeed", "[1, 3]").as_f64(), Some(0.9));
		assert_eq!(call("clampFlySpeed", r#"["9"]"#).as_f64(), Some(6.0));
		assert!(call("clampFlySpeed", r#"["x"]"#).as_f64().map_or(true, f64::is_nan));
		// one step at omega*dt <= 0.5: vel += (w^2 (t - p) - 2 w v) h; pos += vel h
		let out = call("substeppedSpringStep", "[0, 0, 1, 4, 0.1]");
		let pv = out.as_arr().unwrap();
		assert!((pv[1].as_f64().unwrap() - 1.6).abs() < 1e-12 && (pv[0].as_f64().unwrap() - 0.16).abs() < 1e-12);
		assert!((call("pullReach", "[2, 1, 3.141592653589793]").as_f64().unwrap() - 1.0).abs() < 1e-12);
	}

	#[test]
	fn aim_and_forward() {
		let f = call("forwardFrom", "[0, 0]");
		assert_eq!(f.get("z").and_then(Value::as_f64), Some(-1.0));
		let a = call("aimAt", r#"[{"x":0,"y":0,"z":0},{"x":0,"y":0,"z":-5}]"#);
		assert_eq!(a.get("yaw").and_then(Value::as_f64), Some(0.0));
		assert_eq!(a.get("pitch").and_then(Value::as_f64), Some(0.0));
	}

	#[test]
	fn plan_label_and_view() {
		assert_eq!(call("planZoomLabel", "[1]").as_str(), Some("1"));
		assert_eq!(call("planZoomLabel", "[0.25]").as_str(), Some("0.25"));
		assert_eq!(call("planZoomLabel", "[0.0041234]").as_str(), Some("0.0041"));
		let f = call("applyPlanView", r#"[{"x":1,"z":2,"zoom":2},2]"#);
		assert_eq!(f.get("top").and_then(Value::as_f64), Some(6.2));
		assert_eq!(f.get("left").and_then(Value::as_f64), Some(-12.4));
	}

	#[test]
	fn route_owner_and_placement() {
		let objects = r#"[{"id":"car","renderer":"empty"},{"id":"chassis","parent":"car","path":{"points":[]}}]"#;
		assert_eq!(call("routeOwnerFor", &format!("[{objects}, \"car\"]")).as_f64(), Some(1.0));
		assert!(call("routeOwnerFor", &format!("[{objects}, null]")).is_null());
		// a rigged character without keys is its own placement
		assert!(call("placementAt", r#"[{"id":"a","x":1,"z":2,"model":"x-bot"}, 5]"#).is_null());
		let keyed = call("placementAt", r#"[{"id":"a","x":1,"z":2,"placementKeys":[{"frame":0,"x":0,"z":0,"rot":0},{"frame":10,"x":10,"z":0,"rot":90}]}, 5]"#);
		assert_eq!(keyed.to_json(), r#"{"$merge":{"x":5,"z":0,"rot":45}}"#);
		let rooted = call("placementAt", r#"[{"id":"a","x":1,"z":2,"rot":0}, 5, {"x":3,"z":4}]"#);
		assert_eq!(rooted.to_json(), r#"{"x":3,"z":4,"rot":0,"pose":null}"#);
	}

	#[test]
	fn kept_tracks_answer_by_key() {
		call("keepTracks", r#"["k1", {"a":{"frameCount":2,"lvl":[2,3]}}]"#);
		assert_eq!(call("trackLevel", r#"["a", 1, {"frameCount":2,"fps":24,"tracks":"k1"}]"#).as_f64(), Some(3.0));
		let missing = answer("trackLevel", json::parse(r#"["a", 1, {"tracks":"nope"}]"#).unwrap().as_arr().unwrap()).unwrap();
		assert!(missing.unwrap_err().starts_with("$tracks"));
	}

	/// Expected values from object-travel.js and closeup-framing.js run once in Node.
	#[test]
	fn as_the_js_answered() {
		let (qy, qw) = (0.3826834f32 as f64, 0.9238795f32 as f64);
		let tracks = format!(r#"{{"p":{{"frameCount":2,"pos":[0,0,0,1,0,0],"quat":[0,0,0,1,0,{qy},0,{qw}]}}}}"#);
		let objects = r#"[{"id":"p","x":0,"y":0,"z":0},{"id":"c","parent":"p","x":2,"y":0,"z":0,"rotX":10},{"id":"r","x":0,"z":0,"path":{"points":[{"x":0,"y":0,"z":0},{"x":4,"y":0,"z":0}],"faceTravel":true}}]"#;
		let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * 1f64.max(b.abs());
		for (frame, fps, rx) in [(1.0, 24.0, 0.4444444444444444), (5.0, 30.0, 2.2222222222222223)] {
			let out = call("sceneObjectsAt", &format!(r#"[{objects}, {frame}, {{"frameCount":10,"fps":{fps},"objectTracks":{tracks}}}]"#));
			let list = out.as_arr().unwrap();
			let f = |i: usize, k: &str| list[i].get(k).and_then(Value::as_f64).unwrap();
			assert!(close(f(0, "x"), 1.0) && close(f(0, "rot"), 44.99999419114647));
			assert!(close(f(1, "x"), 2.4142136726645163) && close(f(1, "z"), -1.4142133859083401));
			assert!(close(f(1, "rotX"), 14.001940798657078) && close(f(1, "rot"), 44.136023816043036) && close(f(1, "rotZ"), -9.851074061089815));
			assert!(close(f(2, "x"), rx) && f(2, "rot") == 90.0 && f(2, "y") == 0.0);
			let keys: Vec<&str> = list[2].as_obj().unwrap().iter().map(|(k, _)| k.as_str()).collect();
			assert_eq!(keys, ["id", "x", "z", "path", "y", "rot"]);
		}
		let cams = call("closeupCameras", r#"[{"min":[-0.5,0,-0.25],"max":[0.5,1,0.25]},{"figureHeight":1.7385}]"#);
		let c = cams.as_arr().unwrap();
		let v = |i: usize, k: &str, j: usize| c[i].get(k).and_then(Value::as_arr).unwrap()[j].as_f64().unwrap();
		assert!(close(v(0, "eye", 0), 2.3207333884792516) && close(v(0, "eye", 2), 4.067076645026573));
		assert!(close(v(0, "quaternion", 0), -0.1656112105074912) && close(v(0, "quaternion", 3), 0.939227847276016));
		assert!(close(v(1, "eye", 1), 1.0902317367288608) && close(v(2, "eye", 1), 3.4396949279193123));
		assert_eq!(c[0].get("near").and_then(Value::as_f64), Some(0.1));
	}

	#[test]
	fn key_stops_and_warning() {
		// a straight push through five keys, all resting eases: the three interior keys halt it
		let key = |f: i32, z: f64| format!(r#"{{"id":"k{f}","frame":{f},"framing":{{"pos":{{"x":0,"y":1.6,"z":{z}}},"yaw":0,"pitch":0,"fovDeg":40}}}}"#);
		let keys = format!("[{},{},{},{},{}]", key(0, 5.0), key(10, 4.0), key(20, 3.0), key(30, 2.0), key(40, 1.0));
		assert_eq!(call("cameraKeyStops", &format!("[{keys}]")).to_json(), "[10,20,30]");
		let w = call("cameraKeyWarnings", &format!(r#"[{{"id":"s1","cameraKeys":{keys}}}]"#));
		assert_eq!(w.to_json(), r#"[{"code":"CAMERA_KEY_STOPS","id":"s1","count":3,"message":"Camera stops at keys 10, 20, 30 (keys ease in/out); use a rail (shot.setCameraRail) or 2 keys."}]"#);
		assert_eq!(call("cameraKeyWarnings", r#"[{"id":"s","cameraKeys":[]}]"#).to_json(), "[]");
	}

	#[test]
	fn a_keys_shot_builds_nothing() {
		let out = call("buildShotCameraTracks", r#"[{"shots":[{"id":"a","startFrame":0,"endFrame":2,"camera":null}],"subjectTrack":[{"x":0,"y":0,"z":0},{"x":0,"y":0,"z":0},{"x":0,"y":0,"z":0}],"fps":24,"filmback":{},"yaws":[0],"aims":{},"bodies":{}}]"#);
		assert_eq!(out.to_json(), "[null,null,null]");
	}
}
