//! The page's motion math (lane page-math), answered by cc-view's ports of the JS modules the panels called:
//! object-path.js (`cc_view::scene::object_path`), speed-envelope.js (`cc_view::camera::speed_envelope`),
//! camera-follow.js (`cc_view::camera::camera_follow`) and motion/waypoints.js (`cc_view::scene::waypoints`). One
//! synchronous JSON call each; the page's glue is `src/kernel/page-math.js`, whose exports keep the JS names.
//!
//! - Each `route.*` call may carry `world` { position, pathHeight }: the page's world scale (world-scale.js), whose
//!   bounds clamp a route's points as the JS's WORLD did; without it the room's.
//! - `route.create` { path }: `createObjectPath`, the normalized record or null.
//! - `route.translate` { path, delta }: `translateObjectPath`, the moved record or null.
//! - `route.marks` { path }: `pathMarks`; `route.markFractions` { path }: `pathMarkFractions`.
//! - `route.insertMark` { path, t }: `insertPathMark`, { marks, index } or null.
//! - `route.metrics` { path }: `pathMetrics`, { cumulative, length }.
//! - `route.pointAt` { path, t }: `pathPointAtFraction`, { x, y, z } or null.
//! - `route.progressAt` { path, frame, frameCount, fps }: `pathProgressAt`, a number or null.
//! - `route.transformAt` { object, frame, frameCount, fps }: `objectTransformAt`, { x, y, z, rot, bank, pitch } or null.
//! - `timing.create` { value }: `createTiming`, a timing or null; `timing.flat`: `flatTiming()`.
//! - `timing.isFlat` { timing }: `timingIsFlat`.
//! - `timing.drag` { envelope, at, value, radius }: `envelopeDrag`, the new envelope.
//! - `timing.insertCut` { timing, u }, `timing.removeCut` { timing, index }: the new timing, or null where the JS
//!   hands back the timing it was given (the glue then does).
//! - `rail.build` { points, spacing }: `buildRail`, { points, cumLen, length } or null.
//! - `rail.point` { rail, s }: `railPoint`, { x, z }.
//! - `rail.craneHeight` { crane, progress }: `craneHeightAt` (null for NaN, which JSON cannot carry).
//! - `rail.simplify` { points, epsilon }: the indices `simplifyStroke` keeps (the glue answers those points).
//! - `rail.followFraming` { position, pitch, subject, aimHeight, travelDir }: `followFramingFromCamera`.
//! - `waypoint.judge` { last, candidate, fps, prev, slowLegs }: `judgeNextWaypoint`'s verdict, its messages as kinds
//!   with their numbers written as the JS wrote them.
//! - `pageMath.constants`: MAX_PATH_LEAN, CUT_MIN_GAP.
use cc_doc::json::Value;
use cc_view::camera::camera_follow::{build_rail, crane_height_at, crane_points, follow_framing_from_camera, rail_point, simplify_stroke_keep, Rail};
use cc_view::camera::speed_envelope::{self as env, Timing};
use cc_view::camera::three_math::Vector3;
use cc_view::scene::object_path as op;
use cc_view::scene::waypoints::{judge_next_waypoint, verdict_value, Pin};

pub const METHODS: [&str; 21] = [
	"route.create",
	"route.translate",
	"route.marks",
	"route.markFractions",
	"route.insertMark",
	"route.metrics",
	"route.pointAt",
	"route.progressAt",
	"route.transformAt",
	"timing.create",
	"timing.flat",
	"timing.isFlat",
	"timing.drag",
	"timing.insertCut",
	"timing.removeCut",
	"rail.build",
	"rail.point",
	"rail.craneHeight",
	"rail.simplify",
	"rail.followFraming",
	"waypoint.judge",
];

/// `pageMath.constants` is answered too (not in METHODS' count to keep the list of the JS functions plain).
pub fn handles(method: &str) -> bool {
	method == "pageMath.constants" || METHODS.contains(&method)
}

const NULL: Value = Value::Null;

/// A number argument; NaN when missing or not a number (JSON has no NaN: a JS NaN arrives as null).
fn num(params: &Value, key: &str) -> f64 {
	params.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn arg<'a>(params: &'a Value, key: &str) -> &'a Value {
	params.get(key).unwrap_or(&NULL)
}
fn n(x: f64) -> Value {
	Value::Num(x)
}
fn nums(values: &[f64]) -> Value {
	Value::Arr(values.iter().map(|v| n(*v)).collect())
}
fn xyz(p: op::P3) -> Value {
	Value::obj(vec![("x", n(p.x)), ("y", n(p.y)), ("z", n(p.z))])
}
fn xz(p: (f64, f64)) -> Value {
	Value::obj(vec![("x", n(p.0)), ("z", n(p.1))])
}
fn ground(v: &Value) -> (f64, f64) {
	(num(v, "x"), num(v, "z"))
}
fn grounds(v: &Value) -> Vec<(f64, f64)> {
	v.as_arr().unwrap_or(&[]).iter().map(ground).collect()
}
/// A held timing (null or missing: none).
fn held_timing(v: &Value) -> Result<Option<Timing>, String> {
	match v {
		Value::Null => Ok(None),
		v => env::timing_from_value(v).map(Some),
	}
}
fn opt_timing(t: Option<Timing>) -> Value {
	t.map_or(Value::Null, |t| env::timing_value(&t))
}
fn pin(v: &Value) -> Pin {
	Pin { frame: num(v, "frame"), x: num(v, "x"), z: num(v, "z") }
}
fn rail_of(v: &Value) -> Result<Rail, String> {
	let points = grounds(arg(v, "points"));
	let cum_len: Vec<f64> = arg(v, "cumLen").as_arr().unwrap_or(&[]).iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect();
	if points.is_empty() || cum_len.len() != points.len() {
		return Err("a rail needs its points and cumLen, one each per point".into());
	}
	Ok(Rail { points, cum_len, length: num(v, "length") })
}

pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	// a route's clamps are the page's world scale (`world`: { position, pathHeight }), when it gives them
	let world = arg(params, "world");
	let (position, path_height) = (num(world, "position"), num(world, "pathHeight"));
	if method.starts_with("route.") && position.is_finite() && path_height.is_finite() {
		return op::with_world(position, path_height, || answer(method, params));
	}
	answer(method, params)
}

fn answer(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"pageMath.constants" => Ok(Value::obj(vec![("MAX_PATH_LEAN", n(op::MAX_LEAN)), ("CUT_MIN_GAP", n(env::CUT_MIN_GAP))])),
		"route.create" => Ok(op::create_object_path(arg(params, "path")).map_or(Value::Null, |p| p.to_value())),
		"route.translate" => {
			let d = arg(params, "delta");
			let finite = |k: &str| d.get(k).and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(0.0);
			Ok(op::translate_object_path(arg(params, "path"), finite("x"), finite("y"), finite("z")).map_or(Value::Null, |p| p.to_value()))
		}
		"route.marks" => Ok(op::marks_value(&op::path_marks(arg(params, "path")))),
		"route.markFractions" => Ok(nums(&op::path_mark_fractions(arg(params, "path")))),
		"route.insertMark" => Ok(match op::insert_path_mark(arg(params, "path"), num(params, "t")) {
			Some((marks, index)) => Value::obj(vec![("marks", op::marks_value(&marks)), ("index", n(index as f64))]),
			None => Value::Null,
		}),
		"route.metrics" => {
			let (cumulative, length) = op::path_metrics_held(arg(params, "path"));
			Ok(Value::obj(vec![("cumulative", nums(&cumulative)), ("length", n(length))]))
		}
		"route.pointAt" => Ok(op::path_point_at_fraction_held(arg(params, "path"), num(params, "t")).map_or(Value::Null, xyz)),
		"route.progressAt" => Ok(op::path_progress_at_fps(arg(params, "path"), num(params, "frame"), num(params, "frameCount"), num(params, "fps")).map_or(Value::Null, n)),
		"route.transformAt" => Ok(match op::object_transform_at_fps(arg(params, "object"), num(params, "frame"), num(params, "frameCount"), num(params, "fps")) {
			Some(at) => Value::obj(vec![("x", n(at.x)), ("y", n(at.y)), ("z", n(at.z)), ("rot", at.rot.map_or(Value::Null, n)), ("bank", n(at.bank)), ("pitch", n(at.pitch))]),
			None => Value::Null,
		}),
		"timing.create" => Ok(opt_timing(env::create_timing(arg(params, "value")))),
		"timing.flat" => Ok(env::timing_value(&env::flat_timing())),
		"timing.isFlat" => Ok(Value::Bool(env::timing_is_flat(held_timing(arg(params, "timing"))?.as_ref()))),
		"timing.drag" => {
			let envelope: Vec<f64> = arg(params, "envelope").as_arr().ok_or("envelopeDrag needs an envelope (an array)")?.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect();
			let radius = params.get("radius").and_then(Value::as_f64).unwrap_or(0.18);
			Ok(nums(&env::envelope_drag(&envelope, num(params, "at"), num(params, "value"), radius)))
		}
		"timing.insertCut" => Ok(opt_timing(env::insert_cut(held_timing(arg(params, "timing"))?.as_ref(), num(params, "u")))),
		"timing.removeCut" => {
			let Some(timing) = held_timing(arg(params, "timing"))? else { return Ok(Value::Null) };
			let index = num(params, "index");
			if !(index >= 0.0 && index.fract() == 0.0) {
				return Ok(Value::Null);
			}
			Ok(opt_timing(env::remove_cut(&timing, index as usize)))
		}
		"rail.build" => {
			let spacing = params.get("spacing").and_then(Value::as_f64).unwrap_or(0.05);
			Ok(match build_rail(&grounds(arg(params, "points")), spacing) {
				Some(rail) => Value::obj(vec![("points", Value::Arr(rail.points.iter().copied().map(xz).collect())), ("cumLen", nums(&rail.cum_len)), ("length", n(rail.length))]),
				None => Value::Null,
			})
		}
		"rail.point" => Ok(xz(rail_point(&rail_of(arg(params, "rail"))?, num(params, "s")))),
		"rail.craneHeight" => {
			let crane = crane_points(arg(params, "crane"));
			let h = crane_height_at(crane.as_deref(), num(params, "progress"));
			Ok(if h.is_finite() { n(h) } else { Value::Null })
		}
		"rail.simplify" => {
			let epsilon = params.get("epsilon").and_then(Value::as_f64).unwrap_or(0.12);
			Ok(Value::Arr(simplify_stroke_keep(&grounds(arg(params, "points")), epsilon).into_iter().map(|i| n(i as f64)).collect()))
		}
		"rail.followFraming" => {
			let p = arg(params, "position");
			let s = arg(params, "subject");
			let travel = match arg(params, "travelDir") {
				Value::Null => None,
				t => Some(ground(t)),
			};
			let aim_height = params.get("aimHeight").and_then(Value::as_f64).unwrap_or(1.35);
			let f = follow_framing_from_camera(Vector3::new(num(p, "x"), num(p, "y"), num(p, "z")), num(params, "pitch"), ground(s), aim_height, travel);
			Ok(Value::obj(vec![("distance", n(f.distance)), ("height", n(f.height)), ("pitchOffsetDeg", n(f.pitch_offset_deg)), ("orbitOffsetDeg", n(f.orbit_offset_deg))]))
		}
		"waypoint.judge" => {
			let prev = match arg(params, "prev") {
				Value::Null => None,
				v => Some(pin(v)),
			};
			let slow = params.get("slowLegs").and_then(Value::as_bool).unwrap_or(false);
			Ok(verdict_value(&judge_next_waypoint(pin(arg(params, "last")), pin(arg(params, "candidate")), num(params, "fps"), prev, slow)))
		}
		_ => Err(format!("unknown method {method}")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn ask(method: &str, params: &str) -> Value {
		call(method, &parse(params).unwrap()).unwrap()
	}

	#[test]
	fn answers_in_the_shapes_the_js_returned() {
		let t = ask("route.transformAt", r#"{"object":{"path":{"points":[{"x":0,"z":0},{"x":0,"z":4}]}},"frame":0,"frameCount":25,"fps":24}"#);
		assert_eq!(t.get("rot").and_then(Value::as_f64), Some(0.0));
		assert_eq!(ask("route.create", r#"{"path":{"points":[{"x":0,"z":0}]}}"#), Value::Null);
		let rail = ask("rail.build", r#"{"points":[{"x":0,"z":0},{"x":2,"z":0}]}"#);
		assert_eq!(rail.get("length").and_then(Value::as_f64), Some(2.0));
		let at = call("rail.point", &Value::obj(vec![("rail", rail), ("s", Value::Num(1.0))])).unwrap();
		assert_eq!(at.get("x").and_then(Value::as_f64), Some(1.0));
		assert_eq!(ask("rail.craneHeight", r#"{"crane":null,"progress":0.5}"#), Value::Null);
		assert_eq!(ask("rail.craneHeight", r#"{"crane":{"start":1,"end":2},"progress":0.5}"#).as_f64(), Some(1.5));
		assert_eq!(ask("timing.isFlat", r#"{"timing":null}"#), Value::Bool(true));
		let flat = ask("timing.flat", "{}");
		assert_eq!(call("timing.isFlat", &Value::obj(vec![("timing", flat.clone())])).unwrap(), Value::Bool(true));
		let cut = call("timing.insertCut", &Value::obj(vec![("timing", flat), ("u", Value::Num(0.5))])).unwrap();
		assert_eq!(cut.get("cuts").and_then(Value::as_arr).map(<[Value]>::len), Some(1));
		assert_eq!(call("timing.removeCut", &Value::obj(vec![("timing", cut), ("index", Value::Num(3.0))])).unwrap(), Value::Null);
		let v = ask("waypoint.judge", r#"{"last":{"frame":0,"x":0,"z":0},"candidate":{"frame":2,"x":1,"z":0},"fps":24}"#);
		assert_eq!(v.get("ok"), Some(&Value::Bool(false)));
		assert_eq!(v.get("error").and_then(|e| e.get("kind")).and_then(Value::as_str), Some("gap"));
		assert_eq!(ask("rail.simplify", r#"{"points":[{"x":0,"z":0},{"x":1,"z":0},{"x":2,"z":0}],"epsilon":0.12}"#), parse("[0,2]").unwrap());
		assert!(call("rail.point", &parse(r#"{"rail":{"points":[],"cumLen":[]},"s":0}"#).unwrap()).is_err());
	}
}
