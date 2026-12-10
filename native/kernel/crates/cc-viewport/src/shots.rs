//! The page's shot words and floor sketches (lane shots), answered by the kernel's ports of the JS modules the panels
//! called: src/shot.js (cc_view::camera::shot), src/route-sketch.js (route_sketch.rs) and src/plan-diagram.js
//! (tool_picture/plan_diagram.rs). One synchronous JSON call each; the page's glue is `src/shot.js` (its word tables
//! stay data there), `src/kernel/page-math.js` (the route sketch) and `src/kernel/plan-picture.js` (the Top View).
//!
//! - `shot.derive` { cameraPos, subject, fovRad, height?, filmback? }: `deriveShot`, the JS object. A number JSON
//!   cannot carry (NaN) arrives and leaves as null.
//! - `shot.slate` { shot }: `slateLine`, the text.
//! - `shot.prompt` { args }: `composePrompt(args)`, the text.
//! - `sketch.route` { stroke, start }: `routeFromStroke`, { points, lengthM } or null.
//! - `sketch.walk` { points, fps, maxPins }: `walkWaypoints`, [{ frame, x, z }].
//! - `sketch.simplify` { points, max?, epsilon? }: the indices route-sketch.js `simplifyStroke` keeps (the glue answers
//!   those points, each with its height).
//!
//! The lens arithmetic (`usedSensorHeightMm`, `fovToFocalMm`, `focalMmToFov`, `nearestPrime`) is called often and
//! must carry NaN and Infinity, so it is a plain number export of the page's module (web.rs `shot_lens`, `lens`
//! here); the Top View picture is web.rs `plan_picture` over `plan_picture` here.
use cc_doc::json::Value;
use cc_view::camera::shot;

use crate::route_sketch::{self as sketch, Xz};
use crate::tool_picture::plan_diagram::{figure_label, legend_box, plan_diagram_labels, Options, State};
use crate::tool_picture::plan_occlusion::Ports;

pub const METHODS: [&str; 6] = ["shot.derive", "shot.slate", "shot.prompt", "sketch.route", "sketch.walk", "sketch.simplify"];

const NULL: Value = Value::Null;

fn arg<'a>(params: &'a Value, key: &str) -> &'a Value {
	params.get(key).unwrap_or(&NULL)
}
/// A number argument; NaN when missing or not a number (a JS NaN arrives as null).
fn num(params: &Value, key: &str) -> f64 {
	params.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn n(x: f64) -> Value {
	Value::Num(x)
}
fn ground(v: &Value) -> Xz {
	[num(v, "x"), num(v, "z")]
}
fn grounds(v: &Value) -> Vec<Xz> {
	v.as_arr().unwrap_or(&[]).iter().map(ground).collect()
}
fn xz(p: Xz) -> Value {
	Value::obj(vec![("x", n(p[0])), ("z", n(p[1]))])
}

/// `undefined ?? fallback` and `null ?? fallback` for a number field; a value that is there but not a number is NaN.
fn num_or(params: &Value, key: &str, fallback: f64) -> f64 {
	match params.get(key) {
		None | Some(Value::Null) => fallback,
		Some(v) => v.as_f64().unwrap_or(f64::NAN),
	}
}

pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"shot.derive" => {
			let pos = arg(params, "cameraPos");
			let subject = arg(params, "subject");
			let filmback = arg(params, "filmback");
			// `height = SUBJECT_HEIGHT_M`: the default stands in for a height that is not given
			let height = match params.get("height") {
				None => shot::SUBJECT_HEIGHT_M,
				Some(v) => v.as_f64().unwrap_or(f64::NAN),
			};
			let aspect = match filmback.get("aspectRatio") {
				None | Some(Value::Null) => None,
				Some(v) => Some(v.as_f64().unwrap_or(f64::NAN)),
			};
			let derived = shot::derive_shot(
				[num(pos, "x"), num(pos, "y"), num(pos, "z")],
				(num(subject, "x"), num(subject, "z"), num(subject, "rot")),
				num(params, "fovRad"),
				height,
				filmback.get("sensorId").and_then(Value::as_str),
				aspect,
			);
			Ok(shot::derived_value(&derived))
		}
		"shot.slate" => Ok(Value::str(shot::slate_line_of(arg(params, "shot")))),
		"shot.prompt" => Ok(Value::str(shot::compose_prompt(arg(params, "args")))),
		"sketch.route" => {
			let start = arg(params, "start");
			Ok(match sketch::route_from_stroke(&grounds(arg(params, "stroke")), ground(start)) {
				Some((points, length)) => Value::obj(vec![("points", Value::Arr(points.into_iter().map(xz).collect())), ("lengthM", n(length))]),
				None => Value::Null,
			})
		}
		"sketch.walk" => {
			let max_pins = num(params, "maxPins");
			let max_pins = if max_pins.is_finite() { max_pins as i64 } else { i64::MAX - 1 };
			let pins = sketch::walk_waypoints(&grounds(arg(params, "points")), num(params, "fps"), max_pins);
			Ok(Value::Arr(pins.into_iter().map(|(frame, x, z)| Value::obj(vec![("frame", n(frame)), ("x", n(x)), ("z", n(z))])).collect()))
		}
		"sketch.simplify" => {
			let max = num_or(params, "max", sketch::ROUTE_MAX_POINTS as f64);
			let max = if max.is_nan() || max == f64::INFINITY { usize::MAX } else if max > 0.0 { max as usize } else { 0 };
			let epsilon = num_or(params, "epsilon", sketch::FIRST_EPSILON);
			let kept = sketch::fit_route(&grounds(arg(params, "points")), max, epsilon);
			Ok(Value::Arr(kept.into_iter().map(|i| n(i as f64)).collect()))
		}
		_ => Err(format!("unknown method {method}")),
	}
}

/// The lens arithmetic of src/shot.js on the used gate: `kind` 0 `usedSensorHeightMm(sensorId, aspectRatio)`, 1
/// `fovToFocalMm(value, ...)`, 2 `focalMmToFov(value, ...)`, 3 `nearestPrime(value, ...)`. An unknown `sensor_id`
/// (the glue sends "" for one that is not a text) and an `aspect` that is not a finite positive number take the
/// defaults, as the JS's defaults and checks did.
pub fn lens(kind: u32, value: f64, sensor_id: &str, aspect: f64) -> f64 {
	let (sensor, aspect) = (Some(sensor_id), Some(aspect));
	match kind {
		0 => shot::used_sensor_height_mm(sensor, aspect),
		1 => shot::fov_to_focal_mm(value, sensor, aspect),
		2 => shot::focal_mm_to_fov(value, sensor, aspect),
		3 => shot::nearest_prime(value, sensor, aspect),
		_ => f64::NAN,
	}
}

/// The Top View (App.jsx capturePlanPng over plan-diagram.js `drawPlanDiagram`): `request` is `{ frame, frameCount,
/// objects, characters, shots, camera: { position, lookAt } | null, width, height, currentShotId, aspect, figure }`
/// (the editor state the page read); the blocked sight lines are measured on the scene the viewport session `main`
/// holds, as the page's `ports.bounds` (studioBounds, measure.bounds) measured them. Answers RGBA rows top first
/// without the texts, and `{ font, legend: [x, y, width, height], labels: [Label] }` (plan_diagram.rs `Label`): the
/// page writes the texts with the browser's font, as drawPlanDiagram did, so every script is drawn.
pub fn plan_picture(request: &Value) -> (Vec<u8>, Value) {
	fn list(v: Option<&Value>) -> &[Value] {
		v.and_then(Value::as_arr).unwrap_or(&[])
	}
	let xyz = |v: &Value| [num(v, "x"), num(v, "y"), num(v, "z")];
	let camera = request.get("camera").filter(|c| !c.is_null()).map(|c| (xyz(arg(c, "position")), xyz(arg(c, "lookAt"))));
	let width = num_or(request, "width", 1280.0).max(1.0) as u32;
	let height = num_or(request, "height", 720.0).max(1.0) as u32;
	let figure = request.get("figure").and_then(Value::as_str);
	let scene = cc_view::page::surface::with_view("main", |s| s.doc.get("scene").cloned()).ok().flatten().filter(|s| !s.is_null());
	let stage = scene.as_ref().and_then(|s| s.get("stage").cloned()).unwrap_or(Value::Null);
	let ports = scene.as_ref().map(|scene| Ports {
		scene,
		stage: &stage,
		frame_count: num_or(request, "frameCount", 360.0),
		look: figure.filter(|f| !f.is_empty()).unwrap_or("block").to_string(),
	});
	let state = State {
		frame: num_or(request, "frame", 0.0),
		objects: list(request.get("objects")),
		characters: list(request.get("characters")),
		shots: list(request.get("shots")),
		camera,
		ports,
	};
	let options = Options {
		width,
		height,
		current_shot_id: request.get("currentShotId").filter(|v| !v.is_null()).cloned(),
		aspect: num_or(request, "aspect", 16.0 / 9.0),
		figure_label: figure_label(figure),
		log: false,
	};
	let (canvas, _, labels) = plan_diagram_labels(&state, &options);
	let texts = Value::obj(vec![
		("font", Value::str("500 13px system-ui, sans-serif")),
		("legend", Value::Arr(legend_box(width as f64).iter().map(|v| Value::Num(*v)).collect())),
		("labels", Value::Arr(labels.iter().map(|l| l.to_value()).collect())),
	]);
	(canvas.rgba, texts)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn ask(method: &str, params: &str) -> Value {
		call(method, &parse(params).unwrap()).unwrap()
	}

	#[test]
	fn the_lens_answers_the_used_gate() {
		// full frame at 16:9: 36 / (16/9) = 20.25 mm high
		assert!((lens(0, 0.0, "", f64::NAN) - 20.25).abs() < 1e-12);
		assert_eq!(lens(0, 0.0, "super16", 9.0 / 16.0), 7.41);
		let fov = lens(2, 35.0, "fullFrame", 16.0 / 9.0);
		assert!((lens(1, fov, "fullFrame", 16.0 / 9.0) - 35.0).abs() < 1e-9);
		assert_eq!(lens(3, fov, "", f64::NAN), 35.0);
		assert!(lens(1, 0.0, "", f64::NAN).is_infinite());
	}

	#[test]
	fn a_derived_shot_reads_as_the_js_object() {
		let shot = ask("shot.derive", r#"{"cameraPos":{"x":0,"y":1.6,"z":4},"subject":{"x":0,"z":0,"rot":0},"fovRad":0.6}"#);
		assert_eq!(shot.get("viewShort").and_then(Value::as_str), Some("front"));
		assert_eq!(shot.get("levelLabel").and_then(Value::as_str), Some("eye level"));
		assert_eq!(shot.get("sensorId").and_then(Value::as_str), Some("fullFrame"));
		let slate = call("shot.slate", &Value::obj(vec![("shot", shot)])).unwrap();
		assert!(slate.as_str().unwrap().ends_with(" · FRONT · EYE LEVEL · 35MM"), "{slate:?}");
	}

	#[test]
	fn the_sketch_methods_answer_points_and_indices() {
		assert_eq!(ask("sketch.route", r#"{"stroke":[{"x":0,"z":0},{"x":0.05,"z":0}],"start":{"x":0,"z":0}}"#), Value::Null);
		let route = ask("sketch.route", r#"{"stroke":[{"x":9,"z":9},{"x":1,"z":0},{"x":2,"z":0}],"start":{"x":0,"z":0}}"#);
		assert_eq!(route.to_json(), r#"{"points":[{"x":0,"z":0},{"x":2,"z":0}],"lengthM":2}"#);
		assert_eq!(ask("sketch.simplify", r#"{"points":[{"x":0,"z":0,"y":3},{"x":1,"z":0},{"x":2,"z":0}]}"#).to_json(), "[0,2]");
		let walk = ask("sketch.walk", r#"{"points":[{"x":0,"z":0},{"x":2,"z":0}],"fps":24,"maxPins":32}"#);
		assert_eq!(walk.to_json(), r#"[{"frame":34,"x":2,"z":0}]"#);
	}
}
