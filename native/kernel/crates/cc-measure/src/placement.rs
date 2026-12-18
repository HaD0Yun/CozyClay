//! The placement solver's arithmetic (src/studio-agent-commands.js, lane solver): the projections, boxes, overlaps,
//! steps, gaps, rests and turns the agent's placement commands (arrange_objects, arrange_characters) and the
//! frame_shot camera placement compute, ported one JS expression group per method. The page's glue keeps what is no
//! arithmetic: finding records by id or name, the domain's patch and clamp calls, the bounds port, the order of the
//! checks and the refusal words of the record lookups.
//!
//! Every method is session-free: arguments in, the answer in the shape the JS gave. The arithmetic is the JS's in its
//! own order (`Math.min(...)`, `Math.hypot`, `Math.atan2` through crate cc-doc's math), so a number may differ from
//! the JS only in the last digits of a double. A refusal the arithmetic makes is answered as `{ refused: { code,
//! message } }` with the JS's words; the glue throws it as the protocol error it was.

use cc_doc::json::Value;
use cc_doc::math;
use cc_view::handles::object_patch::to_fixed;

/// The methods this module answers (crate cc-viewport routes them here).
pub const METHODS: [&str; 18] = [
	"measure.aabb",
	"measure.frameHeight",
	"measure.interval",
	"measure.overlap",
	"measure.worldBox",
	"measure.overlapEvidence",
	"measure.facingToward",
	"measure.placeLocation",
	"measure.placeShift",
	"measure.settled",
	"measure.gap",
	"measure.lowestY",
	"measure.restOn",
	"measure.restsOn",
	"measure.supportTop",
	"measure.tilted",
	"measure.avoidance",
	"measure.frameCamera",
];

const DEG: f64 = math::PI / 180.0;
const EPS: f64 = 1e-8;
const CHARACTER_SUPPORT_TOLERANCE: f64 = 5e-3;
const AVOID_LIMIT_M: f64 = 0.3;

// ------------------------------------------------------------------------------------------------ plain data

/// A JS number read of a field: null is 0, a missing field NaN (as `undefined` is in arithmetic).
fn num(v: Option<&Value>) -> f64 {
	match v {
		Some(Value::Num(n)) => *n,
		Some(Value::Bool(b)) => f64::from(u8::from(*b)),
		Some(Value::Null) => 0.0,
		Some(Value::Str(s)) => {
			let s = s.trim();
			if s.is_empty() {
				0.0
			} else {
				s.parse().unwrap_or(f64::NAN)
			}
		}
		_ => f64::NAN,
	}
}
/// `value ?? or`.
fn num_or(v: Option<&Value>, or: f64) -> f64 {
	match v {
		None | Some(Value::Null) => or,
		other => num(other),
	}
}
fn n(x: f64) -> Value {
	Value::Num(x)
}
type V3 = [f64; 3];
fn xyz(v: Option<&Value>) -> V3 {
	match v {
		Some(Value::Arr(a)) => [num(a.first()), num(a.get(1)), num(a.get(2))],
		Some(o @ Value::Obj(_)) => [num(o.get("x")), num(o.get("y")), num(o.get("z"))],
		_ => [f64::NAN; 3],
	}
}
fn points(v: Option<&Value>) -> Vec<V3> {
	v.and_then(Value::as_arr).unwrap_or(&[]).iter().map(|p| xyz(Some(p))).collect()
}
fn obj_xyz(p: V3) -> Value {
	Value::obj(vec![("x", n(p[0])), ("y", n(p[1])), ("z", n(p[2]))])
}
/// JS `Math.min(...xs)`: Infinity for none, NaN wins.
fn js_min(xs: impl IntoIterator<Item = f64>) -> f64 {
	let mut m = f64::INFINITY;
	for x in xs {
		if x.is_nan() {
			return f64::NAN;
		}
		if x < m {
			m = x;
		}
	}
	m
}
/// JS `Math.max(...xs)`: -Infinity for none, NaN wins.
fn js_max(xs: impl IntoIterator<Item = f64>) -> f64 {
	let mut m = f64::NEG_INFINITY;
	for x in xs {
		if x.is_nan() {
			return f64::NAN;
		}
		if x > m {
			m = x;
		}
	}
	m
}
fn refused(code: &str, message: &str) -> Value {
	Value::obj(vec![("refused", Value::obj(vec![("code", Value::str(code)), ("message", Value::str(message))]))])
}

/// A box by axis, `{ x: { min, max }, y, z }` (the JS `aabb`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisBox(pub [(f64, f64); 3]);

impl AxisBox {
	fn of(v: Option<&Value>) -> AxisBox {
		let span = |a: &str| {
			let s = v.and_then(|v| v.get(a));
			(num(s.and_then(|s| s.get("min"))), num(s.and_then(|s| s.get("max"))))
		};
		AxisBox([span("x"), span("y"), span("z")])
	}
	fn value(&self) -> Value {
		let span = |(min, max): (f64, f64)| Value::obj(vec![("min", n(min)), ("max", n(max))]);
		Value::obj(vec![("x", span(self.0[0])), ("y", span(self.0[1])), ("z", span(self.0[2]))])
	}
}

// ------------------------------------------------------------------------------------------------ the solver's arithmetic

/// `aabb(points)`: per axis the least and greatest coordinate.
pub fn aabb(pts: &[V3]) -> AxisBox {
	AxisBox([0, 1, 2].map(|a| (js_min(pts.iter().map(|p| p[a])), js_max(pts.iter().map(|p| p[a])))))
}

/// `interval(points, axis)`: the least and greatest projection of the points on the axis.
pub fn interval(pts: &[V3], axis: V3) -> (f64, f64) {
	let values: Vec<f64> = pts.iter().map(|p| p[0] * axis[0] + p[1] * axis[1] + p[2] * axis[2]).collect();
	(js_min(values.iter().copied()), js_max(values.iter().copied()))
}

/// `overlap(a, b)`: when the boxes cross deeper than EPS on every axis, the lesser of their x and z depths, else 0.
pub fn overlap(a: &AxisBox, b: &AxisBox) -> f64 {
	let depth = [0, 1, 2].map(|i| js_min([a.0[i].1, b.0[i].1]) - js_max([a.0[i].0, b.0[i].0]));
	if depth.iter().all(|d| *d > EPS) {
		js_min([depth[0], depth[2]])
	} else {
		0.0
	}
}

/// `entityWorldBounds`'s box: `{ min, max }` of the points, each value `Number(v.toFixed(4))`.
pub fn world_box(pts: &[V3]) -> Value {
	let b = aabb(pts);
	let side = |pick: fn((f64, f64)) -> f64| Value::obj(vec![("x", n(to_fixed(pick(b.0[0]), 4))), ("y", n(to_fixed(pick(b.0[1]), 4))), ("z", n(to_fixed(pick(b.0[2]), 4)))]);
	Value::obj(vec![("min", side(|s| s.0)), ("max", side(|s| s.1))])
}

/// `overlapEvidence(overlaps)`: the ids (first 100, each once) and the deepest overlap (at least 0).
pub fn overlap_evidence(rows: &[Value]) -> Value {
	let mut ids: Vec<Value> = Vec::new();
	for row in rows {
		let id = row.get("id").cloned().unwrap_or(Value::Null);
		if !ids.contains(&id) {
			ids.push(id);
		}
	}
	ids.truncate(100);
	let deepest = js_max(std::iter::once(0.0).chain(rows.iter().map(|r| num(r.get("depth")))));
	Value::obj(vec![("coverage", Value::str("same-frame-world-AABB-proxies")), ("overlapIds", Value::Arr(ids)), ("maximumFootprintOverlapM", n(deepest))])
}

/// `facingYaw` toward or away from a target: the yaw in degrees from `from` to `to` (180 more when away), or None when
/// the two stand on one spot (the JS refuses "Coincident targets have no facing direction.").
pub fn facing_toward(from: V3, to: V3, away: bool) -> Option<f64> {
	let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
	if math::hypot(dx, dz) < EPS {
		return None;
	}
	Some(math::atan2(dx, dz) / DEG + if away { 180.0 } else { 0.0 })
}

/// `place`'s first location: between two records at a fraction, on an object at an offset, or one axis step from the
/// reference; y is the support's top.
fn place_location(p: &Value) -> Value {
	let y = p.get("y").cloned().unwrap_or(Value::Null);
	if let Some(pair) = p.get("between").and_then(Value::as_arr) {
		let (a, b, fraction) = (xyz(pair.first()), xyz(pair.get(1)), num(p.get("fraction")));
		return Value::obj(vec![("x", n(a[0] + (b[0] - a[0]) * fraction)), ("y", y), ("z", n(a[2] + (b[2] - a[2]) * fraction))]);
	}
	if let Some(on) = p.get("on") {
		let offset = p.get("offsetXZ").filter(|o| !o.is_null());
		let (ox, oz) = (num_or(offset.and_then(|o| o.get("x")), 0.0), num_or(offset.and_then(|o| o.get("z")), 0.0));
		return Value::obj(vec![("x", n(num(on.get("x")) + ox)), ("y", y), ("z", n(num(on.get("z")) + oz))]);
	}
	let (r, axis) = (p.get("reference"), xyz(p.get("axis")));
	Value::obj(vec![("x", n(num(r.and_then(|r| r.get("x"))) + axis[0])), ("y", y), ("z", n(num(r.and_then(|r| r.get("z"))) + axis[2]))])
}

/// `place`'s step along the axis: the placed body moved so its near face stands `gapM` past the reference's far face.
pub fn place_shift(reference: &[V3], own: &[V3], axis: V3, gap: f64, at: (f64, f64)) -> (f64, f64) {
	let shift = interval(reference, axis).1 + gap - interval(own, axis).0;
	(at.0 + axis[0] * shift, at.1 + axis[2] * shift)
}

/// `actualGapM`: the placed body's near face past the reference's far face along the axis, whether it is the asked gap
/// within EPS (`exact`) and whether it is at least the asked gap less EPS (`atLeast`).
pub fn gap(own: &[V3], reference: &[V3], axis: V3, asked: f64) -> (f64, bool, bool) {
	let actual = interval(own, axis).0 - interval(reference, axis).1;
	(actual, !((actual - asked).abs() > EPS), !(actual < asked - EPS))
}

/// `avoid`'s outward step: the greatest of the distances along the axis that clear each blocking box, the new x and z,
/// and whether it stays within the authorized 0.3 m.
pub fn avoidance(axis: V3, own: &AxisBox, blocked: &[AxisBox], at: (f64, f64)) -> (f64, f64, f64, bool) {
	let distance = js_max(blocked.iter().map(|other| {
		js_min([0usize, 2].into_iter().filter(|a| axis[*a].abs() > EPS).map(|a| {
			if axis[a] > 0.0 {
				(other.0[a].1 - own.0[a].0) / axis[a]
			} else {
				(other.0[a].0 - own.0[a].1) / axis[a]
			}
		}))
	}));
	(distance, at.0 + axis[0] * distance, at.1 + axis[2] * distance, !(distance > AVOID_LIMIT_M + EPS))
}

/// frameDraft's camera: from the subjects' box and the asked size, level and view (or the exact camera given), the
/// camera, whether its sight line is vertical, and the framing it captures (place, yaw, pitch, vertical fov in degrees).
fn frame_camera(p: &Value) -> Result<Value, String> {
	let fov = num(p.get("fov"));
	if fov / DEG < 14.0 || fov / DEG > 90.0 {
		return Ok(refused("INVALID_ARGUMENT", "Requested lens is outside the editor FOV range."));
	}
	let camera = match p.get("intent").filter(|i| !i.is_null()) {
		Some(intent) => {
			let b = AxisBox::of(p.get("bounds"));
			let height = b.0[1].1 - b.0[1].0;
			let aspect = num(p.get("aspect"));
			let look_at = [(b.0[0].0 + b.0[0].1) / 2.0, b.0[1].0 + height * (1.3 / 1.8), (b.0[2].0 + b.0[2].1) / 2.0];
			let width = if p.get("multi").and_then(Value::as_bool) == Some(true) { math::hypot(b.0[0].1 - b.0[0].0, b.0[2].1 - b.0[2].0) } else { 0.0 };
			let distance = js_max([height, width / aspect]) / (2.0 * num(intent.get("fraction")) * math::tan(fov / 2.0));
			let y = b.0[1].0 + height * num(intent.get("level"));
			let dy = y - look_at[1];
			if distance * distance <= dy * dy + EPS {
				return Ok(refused("INVALID_ARGUMENT", "The exact lens cannot satisfy both requested size and level."));
			}
			let horizontal = math::sqrt(distance * distance - dy * dy);
			let side = if intent.get("side").and_then(Value::as_str) == Some("right") { -1.0 } else { 1.0 };
			let angle = (num(p.get("rot")) + side * num(intent.get("angle"))) * DEG;
			Value::obj(vec![
				("position", obj_xyz([look_at[0] + math::sin(angle) * horizontal, y, look_at[2] + math::cos(angle) * horizontal])),
				("lookAt", obj_xyz(look_at)),
				("focalMm", p.get("focalMm").cloned().unwrap_or(Value::Null)),
			])
		}
		None => p.get("exact").filter(|e| !e.is_null()).cloned().ok_or("frameCamera needs \"intent\" or \"exact\"")?,
	};
	let (from, to) = (xyz(camera.get("position")), xyz(camera.get("lookAt")));
	let direction = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
	if math::hypot3(direction[0], direction[1], direction[2]) <= EPS {
		return Ok(refused("INVALID_ARGUMENT", "Camera position and aim must differ."));
	}
	// a vertical sight line keeps the key's yaw (else 0), so the screen's top stays where it was
	let level = math::hypot(direction[0], direction[2]);
	let vertical = level < 1e-10;
	let yaw = if vertical { num_or(p.get("keyYaw"), 0.0) } else { math::atan2(-direction[0], -direction[2]) };
	let framing = Value::obj(vec![
		("pos", camera.get("position").cloned().unwrap_or(Value::Null)),
		("yaw", n(yaw)),
		("pitch", n(math::atan2(direction[1], level))),
		("fovDeg", n(fov / DEG)),
	]);
	Ok(Value::obj(vec![("camera", camera), ("vertical", Value::Bool(vertical)), ("framing", framing)]))
}

fn pair(a: f64, b: f64) -> Value {
	Value::obj(vec![("min", n(a)), ("max", n(b))])
}
fn at_of(p: &Value) -> (f64, f64) {
	let at = p.get("at");
	(num(at.and_then(|a| a.get("x"))), num(at.and_then(|a| a.get("z"))))
}

/// One request: `method` and its `params`, answered as the result value. An error is `Err(text)`.
pub fn call(method: &str, p: &Value) -> Result<Value, String> {
	match method {
		"measure.aabb" => Ok(aabb(&points(p.get("points"))).value()),
		"measure.interval" => {
			let (min, max) = interval(&points(p.get("points")), xyz(p.get("axis")));
			Ok(pair(min, max))
		}
		"measure.overlap" => Ok(n(overlap(&AxisBox::of(p.get("a")), &AxisBox::of(p.get("b"))))),
		"measure.worldBox" => Ok(world_box(&points(p.get("points")))),
		"measure.overlapEvidence" => Ok(overlap_evidence(p.get("overlaps").and_then(Value::as_arr).unwrap_or(&[]))),
		"measure.facingToward" => Ok(facing_toward(xyz(p.get("from")), xyz(p.get("to")), p.get("away").and_then(Value::as_bool) == Some(true))
			.map_or_else(|| refused("AMBIGUOUS_BASIS", "Coincident targets have no facing direction."), n)),
		"measure.placeLocation" => Ok(place_location(p)),
		"measure.placeShift" => {
			let (x, z) = place_shift(&points(p.get("reference")), &points(p.get("own")), xyz(p.get("axis")), num(p.get("gapM")), at_of(p));
			Ok(Value::obj(vec![("x", n(x)), ("z", n(z))]))
		}
		// place's fixed point: the step moved the body and its turn less than EPS
		"measure.settled" => {
			let (a, b) = (p.get("previous"), p.get("current"));
			let d = |k: &str| num(b.and_then(|v| v.get(k))) - num(a.and_then(|v| v.get(k)));
			Ok(Value::Bool(math::hypot3(d("x"), d("z"), d("rot")) < EPS))
		}
		"measure.gap" => {
			let (actual, exact, at_least) = gap(&points(p.get("points")), &points(p.get("reference")), xyz(p.get("axis")), num(p.get("gapM")));
			Ok(Value::obj(vec![("actualGapM", n(actual)), ("exact", Value::Bool(exact)), ("atLeast", Value::Bool(at_least))]))
		}
		"measure.lowestY" => Ok(n(js_min(points(p.get("points")).iter().map(|q| q[1])))),
		// a pitched or rolled part rests its lowest corner on the support: its y moved by the support less that corner
		"measure.restOn" => Ok(n(num(p.get("y")) + num(p.get("surfaceY")) - js_min(points(p.get("points")).iter().map(|q| q[1])))),
		// whether the lowest point stands on the support: within 5 mm for a character on the floor (`loose`), else EPS
		"measure.restsOn" => {
			let tolerance = if p.get("loose").and_then(Value::as_bool) == Some(true) { CHARACTER_SUPPORT_TOLERANCE } else { EPS };
			let lowest = js_min(points(p.get("points")).iter().map(|q| q[1]));
			Ok(Value::Bool(!((lowest - num(p.get("surfaceY"))).abs() > tolerance)))
		}
		// a support object's top: its y plus its support height times its y scale
		"measure.supportTop" => Ok(n(num(p.get("y")) + num(p.get("height")) * num(p.get("scaleY")))),
		// pitched or rolled more than EPS
		"measure.tilted" => Ok(Value::Bool(num(p.get("rotX")).abs() > EPS || num(p.get("rotZ")).abs() > EPS)),
		"measure.avoidance" => {
			let blocked: Vec<AxisBox> = p.get("blocked").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|b| AxisBox::of(Some(b))).collect();
			let (distance, x, z, within) = avoidance(xyz(p.get("axis")), &AxisBox::of(p.get("own")), &blocked, at_of(p));
			Ok(Value::obj(vec![("distance", n(distance)), ("x", n(x)), ("z", n(z)), ("within", Value::Bool(within))]))
		}
		// frameDraft's subjects: the height of their box, and whether it is more than EPS
		"measure.frameHeight" => {
			let b = aabb(&points(p.get("points")));
			let height = b.0[1].1 - b.0[1].0;
			Ok(Value::obj(vec![("height", n(height)), ("measurable", Value::Bool(!(height <= EPS)))]))
		}
		"measure.frameCamera" => frame_camera(p),
		other => Err(format!("\"{other}\" is not a placement method")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn close(a: f64, b: f64) -> bool {
		(a - b).abs() < 1e-9
	}
	fn v(text: &str) -> Value {
		parse(text).unwrap()
	}
	fn corners(min: V3, max: V3) -> Vec<V3> {
		let mut out = Vec::new();
		for x in [min[0], max[0]] {
			for y in [min[1], max[1]] {
				for z in [min[2], max[2]] {
					out.push([x, y, z]);
				}
			}
		}
		out
	}

	/// aabb, interval and overlap as the JS: two unit boxes half crossed on x and z overlap by 0.5; touching is none.
	#[test]
	fn boxes_and_overlap() {
		let a = aabb(&corners([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]));
		assert_eq!(a.0, [(0.0, 1.0); 3]);
		let b = aabb(&corners([0.5, 0.0, 0.25], [1.5, 1.0, 1.25]));
		assert!(close(overlap(&a, &b), 0.5));
		let c = aabb(&corners([1.0, 0.0, 0.0], [2.0, 1.0, 1.0]));
		assert_eq!(overlap(&a, &c), 0.0);
		assert_eq!(interval(&corners([0.0, 0.0, 0.0], [1.0, 1.0, 2.0]), [0.0, 0.0, 1.0]), (0.0, 2.0));
		assert_eq!(aabb(&[]).0[0], (f64::INFINITY, f64::NEG_INFINITY));
	}

	/// facingYaw: toward +x is 90, away adds 180, one spot refuses.
	#[test]
	fn facing() {
		assert!(close(facing_toward([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], false).unwrap(), 90.0));
		assert!(close(facing_toward([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], true).unwrap(), 360.0));
		assert!(facing_toward([1.0, 0.0, 1.0], [1.0, 5.0, 1.0], false).is_none());
	}

	/// place: a 1 m box stepped 0.1 m past a reference ending at z = 1 stands with its near face at 1.1.
	#[test]
	fn shift_and_gap() {
		let reference = corners([-0.5, 0.0, 0.0], [0.5, 1.0, 1.0]);
		let own = corners([-0.5, 0.0, -0.5], [0.5, 1.0, 0.5]);
		let (x, z) = place_shift(&reference, &own, [0.0, 0.0, 1.0], 0.1, (0.0, 0.0));
		assert!(close(x, 0.0) && close(z, 1.6));
		let moved = corners([-0.5, 0.0, 1.1], [0.5, 1.0, 2.1]);
		let (actual, exact, at_least) = gap(&moved, &reference, [0.0, 0.0, 1.0], 0.1);
		assert!(close(actual, 0.1) && exact && at_least);
		let (_, exact, at_least) = gap(&moved, &reference, [0.0, 0.0, 1.0], 0.05);
		assert!(!exact && at_least);
	}

	/// avoid: a blocking box 0.2 m into the placed one along +z moves it 0.2 m; one 0.5 m in is beyond the limit.
	#[test]
	fn avoid_steps() {
		let own = AxisBox([(0.0, 1.0), (0.0, 1.0), (0.0, 1.0)]);
		let near = AxisBox([(0.0, 1.0), (0.0, 1.0), (-1.0, 0.2)]);
		let (d, x, z, within) = avoidance([0.0, 0.0, 1.0], &own, &[near], (0.0, 0.0));
		assert!(close(d, 0.2) && close(x, 0.0) && close(z, 0.2) && within);
		let deep = AxisBox([(0.0, 1.0), (0.0, 1.0), (-1.0, 0.5)]);
		assert!(!avoidance([0.0, 0.0, 1.0], &own, &[deep], (0.0, 0.0)).3);
	}

	/// The world box rounds to four places; the evidence names each id once and the deepest overlap.
	#[test]
	fn world_box_and_evidence() {
		let b = world_box(&[[0.123456, 0.0, -0.000001], [1.0, 2.00004, 3.0]]);
		assert_eq!(b.path(&["min", "x"]).and_then(Value::as_f64), Some(0.1235));
		assert_eq!(b.path(&["max", "y"]).and_then(Value::as_f64), Some(2.0));
		let e = overlap_evidence(v(r#"[{"id":"a","depth":0.2},{"id":"a","depth":0.4},{"id":"b","depth":0.1}]"#).as_arr().unwrap());
		assert_eq!(e.get("overlapIds"), Some(&v(r#"["a","b"]"#)));
		assert_eq!(e.get("maximumFootprintOverlapM").and_then(Value::as_f64), Some(0.4));
		assert_eq!(overlap_evidence(&[]).get("maximumFootprintOverlapM").and_then(Value::as_f64), Some(0.0));
	}

	/// The three first locations: between at a fraction, on an object at an offset, one axis step from the reference.
	#[test]
	fn locations() {
		let between = place_location(&v(r#"{"between":[{"x":0,"z":0},{"x":2,"z":4}],"fraction":0.25,"y":0}"#));
		assert_eq!(between, v(r#"{"x":0.5,"y":0,"z":1}"#));
		let on = place_location(&v(r#"{"on":{"x":1,"z":1},"offsetXZ":{"x":0.5},"y":0.75}"#));
		assert_eq!(on, v(r#"{"x":1.5,"y":0.75,"z":1}"#));
		let step = place_location(&v(r#"{"reference":{"x":1,"z":1},"axis":{"x":0,"y":0,"z":1},"y":0}"#));
		assert_eq!(step, v(r#"{"x":1,"y":0,"z":2}"#));
	}

	/// frameDraft: a 1.8 m subject at a medium shot from the front stands on the subject's +z side, level with the
	/// eye; a lens outside 14..90 degrees and an exact camera aimed at itself refuse.
	#[test]
	fn frame_camera_places() {
		let params = v(r#"{"bounds":{"x":{"min":-0.3,"max":0.3},"y":{"min":0,"max":1.8},"z":{"min":-0.2,"max":0.2}},"multi":false,
			"aspect":1.7777777777777777,"fov":0.6981317007977318,"focalMm":35,"rot":0,
			"intent":{"fraction":0.975,"level":0.9166666666666666,"angle":0,"side":"left"}}"#);
		let out = frame_camera(&params).unwrap();
		let pos = xyz(out.path(&["camera", "position"]));
		assert!(pos[2] > 1.0 && close(pos[0], 0.0) && close(pos[1], 1.65));
		assert_eq!(out.get("vertical"), Some(&Value::Bool(false)));
		assert!(close(out.path(&["framing", "fovDeg"]).and_then(Value::as_f64).unwrap(), 40.0));
		let wide = frame_camera(&v(r#"{"fov":2,"intent":{}}"#)).unwrap();
		assert_eq!(wide.path(&["refused", "message"]).and_then(Value::as_str), Some("Requested lens is outside the editor FOV range."));
		let same = frame_camera(&v(r#"{"fov":0.7,"exact":{"position":{"x":1,"y":1,"z":1},"lookAt":{"x":1,"y":1,"z":1}}}"#)).unwrap();
		assert_eq!(same.path(&["refused", "message"]).and_then(Value::as_str), Some("Camera position and aim must differ."));
		let down = frame_camera(&v(r#"{"fov":0.7,"keyYaw":0.5,"exact":{"position":{"x":0,"y":5,"z":0},"lookAt":{"x":0,"y":0,"z":0},"focalMm":35}}"#)).unwrap();
		assert_eq!(down.get("vertical"), Some(&Value::Bool(true)));
		assert_eq!(down.path(&["framing", "yaw"]).and_then(Value::as_f64), Some(0.5));
	}
}
