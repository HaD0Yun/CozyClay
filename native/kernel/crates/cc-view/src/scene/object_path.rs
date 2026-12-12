//! Port of `src/object-path.js` (468 lines at 251d40bb), lane screen-scene: a record's travel route (points, marks
//! with lean, a speed envelope), its dense centripetal Catmull-Rom curve, and where the record stands at a frame.
//! With `src/speed-envelope.js` (createTiming, timingIsFlat, timingProgress) and `src/monotone-cubic.js`
//! (monotoneCubicAt), which the route reads. The curve cache of the JS is a speed-up only and is left out.

use super::world_scale::WORLD;
use cc_doc::json::Value;
use cc_doc::math;

pub const MAX_PATH_POINTS: usize = 64;
pub const MAX_PATH_MARKS: usize = 8;
pub const MARK_GAP: f64 = 0.03;
pub const MAX_LEAN: f64 = 90.0;
const CURVE_SPACING: f64 = 0.05;
const CURVE_MAX_STEPS: f64 = 400.0;
const CURVE_ALPHA: f64 = 0.5;

fn clamp(value: f64, min: f64, max: f64) -> f64 {
	max.min(min.max(value))
}
/// object-path.js `finite(value, fallback)`: a finite number value, else the fallback.
fn finite(v: Option<&Value>, fallback: f64) -> f64 {
	match v {
		Some(Value::Num(n)) if n.is_finite() => *n,
		_ => fallback,
	}
}
fn tidy_degrees(value: f64) -> f64 {
	let rounded = math::round(value * 1e4) / 1e4;
	if rounded == 0.0 {
		0.0
	} else {
		rounded
	}
}
/// `Math.hypot` of three as V8 computes it.
fn hypot3(a: f64, b: f64, c: f64) -> f64 {
	super::character_playback::js_hypot(&[a, b, c])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
	pub t: f64,
	pub bank: f64,
	pub pitch: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct P3 {
	pub x: f64,
	pub y: f64,
	pub z: f64,
}

/// speed-envelope.js timing: cuts and one envelope per piece.
#[derive(Debug, Clone, PartialEq)]
pub struct Timing {
	pub cuts: Vec<(f64, f64)>,
	pub envelopes: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPath {
	pub points: Vec<P3>,
	pub marks: Vec<Mark>,
	pub timing: Option<Timing>,
	pub speed: f64,
	pub face_travel: bool,
	pub r#loop: bool,
	pub extend: bool,
}

fn read_mark(entry: &Value) -> Mark {
	if let Value::Obj(_) = entry {
		return Mark {
			t: finite(entry.get("t"), -1.0),
			bank: tidy_degrees(clamp(finite(entry.get("bank"), 0.0), -MAX_LEAN, MAX_LEAN)),
			pitch: tidy_degrees(clamp(finite(entry.get("pitch"), 0.0), -MAX_LEAN, MAX_LEAN)),
		};
	}
	Mark { t: finite(Some(entry), -1.0), bank: 0.0, pitch: 0.0 }
}

fn normalize_marks(value: Option<&Value>) -> Vec<Mark> {
	let mut sorted: Vec<Mark> = value.and_then(Value::as_arr).unwrap_or(&[]).iter().map(read_mark).filter(|m| m.t > MARK_GAP && m.t < 1.0 - MARK_GAP).collect();
	// Array.prototype.sort is stable, as sort_by is
	sorted.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
	let mut marks: Vec<Mark> = Vec::new();
	for mark in sorted {
		let previous = marks.last().map_or(0.0, |m| m.t);
		if mark.t - previous < MARK_GAP || 1.0 - mark.t < MARK_GAP {
			continue;
		}
		if marks.len() >= MAX_PATH_MARKS - 2 {
			break;
		}
		marks.push(mark);
	}
	marks
}

thread_local! {
	/// The world's bounds a caller gave for its calls (`with_world`): the page's own scale; else WORLD (the room).
	static LIMITS: std::cell::Cell<Option<(f64, f64)>> = const { std::cell::Cell::new(None) };
}

/// Run `f` with the route's clamps read from a world scale the caller knows (world-scale.js `WORLD.position` and
/// `WORLD.pathHeight`: the page picks its scale at load), as the JS reads its WORLD.
pub fn with_world<T>(position: f64, path_height: f64, f: impl FnOnce() -> T) -> T {
	let before = LIMITS.with(|l| l.replace(Some((position, path_height))));
	let out = f();
	LIMITS.with(|l| l.set(before));
	out
}

fn create_path_point(value: &Value) -> P3 {
	let (room, top) = LIMITS.with(|l| l.get()).unwrap_or((WORLD.position, WORLD.path_height));
	let src = if matches!(value, Value::Obj(_)) { Some(value) } else { None };
	let g = |k: &str| finite(src.and_then(|s| s.get(k)), 0.0);
	P3 { x: clamp(g("x"), -room, room), y: clamp(g("y"), 0.0, top), z: clamp(g("z"), -room, room) }
}

// --- speed-envelope.js ---------------------------------------------------------------------------------------

const ENVELOPE_POINTS: usize = 24;

fn trapezoid_area(values: &[f64]) -> f64 {
	let mut area = 0.0;
	for i in 0..values.len().saturating_sub(1) {
		area += (values[i] + values[i + 1]) / 2.0;
	}
	area
}
fn envelope_value_at(envelope: &[f64], x: f64) -> f64 {
	let position = clamp(x, 0.0, 1.0) * (envelope.len() as f64 - 1.0);
	let index = ((envelope.len() - 2) as f64).min(math::floor(position)) as usize;
	let fraction = position - index as f64;
	envelope[index] * (1.0 - fraction) + envelope[index + 1] * fraction
}
fn resample(values: &[f64]) -> Vec<f64> {
	if values.is_empty() {
		return vec![1.0; ENVELOPE_POINTS];
	}
	if values.len() == 1 {
		return vec![values[0]; ENVELOPE_POINTS];
	}
	(0..ENVELOPE_POINTS).map(|i| envelope_value_at(values, i as f64 / (ENVELOPE_POINTS - 1) as f64)).collect()
}
fn normalize_envelope(values: &[f64]) -> Vec<f64> {
	let cleaned: Vec<f64> = values.iter().map(|v| if v.is_finite() { v.max(0.0) } else { 0.0 }).collect();
	let mean = trapezoid_area(&cleaned) / (cleaned.len() as f64 - 1.0);
	if mean <= 1e-9 {
		return cleaned.iter().map(|_| 1.0).collect();
	}
	cleaned.iter().map(|v| v / mean).collect()
}
/// speed-envelope.js `createTiming(value)`.
pub fn create_timing(value: Option<&Value>) -> Option<Timing> {
	let value = value.filter(|v| matches!(v, Value::Obj(_)))?;
	let mut cuts: Vec<(f64, f64)> = Vec::new();
	for raw in value.get("cuts").and_then(Value::as_arr).unwrap_or(&[]) {
		let t = finite(raw.get("t"), f64::NAN);
		let d = finite(raw.get("d"), f64::NAN);
		if !(t > 0.0 && t < 1.0 && d > 0.0 && d < 1.0) {
			continue;
		}
		if let Some(&(pt, pd)) = cuts.last() {
			if t <= pt + 1e-6 || d <= pd + 1e-6 {
				continue;
			}
		}
		cuts.push((t, d));
	}
	let raw_envelopes = value.get("envelopes").and_then(Value::as_arr).unwrap_or(&[]);
	let mut envelopes = Vec::new();
	for i in 0..=cuts.len() {
		let raw: Vec<f64> = raw_envelopes.get(i).and_then(Value::as_arr).map(|a| a.iter().map(|v| finite(Some(v), 1.0)).collect()).unwrap_or_default();
		envelopes.push(normalize_envelope(&resample(if raw.len() >= 2 { &raw } else { &[1.0, 1.0] })));
	}
	Some(Timing { cuts, envelopes })
}
fn timing_is_flat(timing: &Option<Timing>) -> bool {
	match timing {
		None => true,
		Some(t) => t.cuts.is_empty() && t.envelopes.iter().all(|e| e.iter().all(|v| (v - 1.0).abs() < 1e-6)),
	}
}
fn envelope_prefix(envelope: &[f64], x: f64) -> f64 {
	let n = envelope.len();
	let total = trapezoid_area(envelope);
	if total <= 1e-9 {
		return clamp(x, 0.0, 1.0);
	}
	let position = clamp(x, 0.0, 1.0) * (n as f64 - 1.0);
	let index = ((n - 2) as f64).min(math::floor(position)) as usize;
	let fraction = position - index as f64;
	let mut area = 0.0;
	for i in 0..index {
		area += (envelope[i] + envelope[i + 1]) / 2.0;
	}
	let edge = envelope[index] * (1.0 - fraction) + envelope[index + 1] * fraction;
	area += ((envelope[index] + edge) / 2.0) * fraction;
	area / total
}
/// speed-envelope.js `timingProgress(timing, u)`.
pub fn timing_progress(timing: &Option<Timing>, u: f64) -> f64 {
	let clamped = clamp(if u.is_finite() { u } else { 0.0 }, 0.0, 1.0);
	let Some(timing) = timing else { return clamped };
	let mut bounds = vec![(0.0, 0.0)];
	bounds.extend_from_slice(&timing.cuts);
	bounds.push((1.0, 1.0));
	let mut segment = 0;
	while segment < bounds.len() - 2 && clamped > bounds[segment + 1].0 {
		segment += 1;
	}
	let (a, b) = (bounds[segment], bounds[segment + 1]);
	let span = b.0 - a.0;
	let local = if span > 1e-9 { (clamped - a.0) / span } else { 1.0 };
	a.1 + (b.1 - a.1) * envelope_prefix(&timing.envelopes[segment], local)
}

// --- monotone-cubic.js ---------------------------------------------------------------------------------------

/// monotone-cubic.js `monotoneCubicAt(knots, x)` over (t, value) knots.
pub fn monotone_cubic_at(knots: &[(f64, f64)], x: f64) -> f64 {
	let last = knots.len() - 1;
	let clamped = knots[0].0.max(knots[last].0.min(x));
	if clamped <= knots[0].0 {
		return knots[0].1;
	}
	if clamped >= knots[last].0 {
		return knots[last].1;
	}
	let mut i = 0;
	while i < knots.len() - 2 && clamped > knots[i + 1].0 {
		i += 1;
	}
	let (p0, p1) = (knots[i], knots[i + 1]);
	let h = p1.0 - p0.0;
	if h < 1e-9 {
		return p1.1;
	}
	let (v0, v1) = (p0.1, p1.1);
	let secant = |a: (f64, f64), b: (f64, f64)| (b.1 - a.1) / (b.0 - a.0).max(1e-9);
	let d = secant(p0, p1);
	let mono = |sa: f64, sb: f64| if sa * sb <= 0.0 { 0.0 } else { (2.0 * sa * sb) / (sa + sb) };
	let m0 = if i > 0 { mono(secant(knots[i - 1], p0), d) } else { d };
	let m1 = if i < knots.len() - 2 { mono(d, secant(p1, knots[i + 2])) } else { d };
	let u = (clamped - p0.0) / h;
	let u2 = u * u;
	let u3 = u2 * u;
	(2.0 * u3 - 3.0 * u2 + 1.0) * v0 + (u3 - 2.0 * u2 + u) * h * m0 + (-2.0 * u3 + 3.0 * u2) * v1 + (u3 - u2) * h * m1
}

// --- the route -----------------------------------------------------------------------------------------------

/// JS `createObjectPath(value)`.
pub fn create_object_path(value: &Value) -> Option<ObjectPath> {
	if !matches!(value, Value::Obj(_)) {
		return None;
	}
	let mut points: Vec<P3> = Vec::new();
	for raw in value.get("points").and_then(Value::as_arr).unwrap_or(&[]) {
		let point = create_path_point(raw);
		if let Some(prev) = points.last() {
			if hypot3(point.x - prev.x, point.z - prev.z, point.y - prev.y) < 1e-4 {
				continue;
			}
		}
		points.push(point);
		if points.len() >= MAX_PATH_POINTS {
			break;
		}
	}
	if points.len() < 2 {
		return None;
	}
	let speed = finite(value.get("speed"), 0.0);
	let timing = create_timing(value.get("timing"));
	Some(ObjectPath {
		points,
		marks: normalize_marks(value.get("marks")),
		timing: if timing_is_flat(&timing) { None } else { timing },
		speed: if speed > 0.0 { clamp(speed, 0.01, 50.0) } else { 0.0 },
		face_travel: value.get("faceTravel") != Some(&Value::Bool(false)),
		r#loop: value.get("loop") == Some(&Value::Bool(true)),
		extend: value.get("extend") == Some(&Value::Bool(true)),
	})
}

fn mirror(point: P3, n: P3) -> P3 {
	P3 { x: 2.0 * point.x - n.x, y: 2.0 * point.y - n.y, z: 2.0 * point.z - n.z }
}
fn span(a: P3, b: P3) -> f64 {
	hypot3(b.x - a.x, b.y - a.y, b.z - a.z)
}
fn catmull_rom(p0: P3, p1: P3, p2: P3, p3: P3, t: f64) -> P3 {
	let t0 = 0.0;
	let t1 = t0 + math::pow(span(p0, p1), CURVE_ALPHA).max(1e-6);
	let t2 = t1 + math::pow(span(p1, p2), CURVE_ALPHA).max(1e-6);
	let t3 = t2 + math::pow(span(p2, p3), CURVE_ALPHA).max(1e-6);
	let at = t1 + (t2 - t1) * t;
	let lerp = |a: P3, b: P3, ta: f64, tb: f64| {
		let w = if tb - ta < 1e-12 { 0.0 } else { (at - ta) / (tb - ta) };
		P3 { x: a.x + (b.x - a.x) * w, y: a.y + (b.y - a.y) * w, z: a.z + (b.z - a.z) * w }
	};
	let a1 = lerp(p0, p1, t0, t1);
	let a2 = lerp(p1, p2, t1, t2);
	let a3 = lerp(p2, p3, t2, t3);
	lerp(lerp(a1, a2, t0, t2), lerp(a2, a3, t1, t3), t1, t2)
}
fn segment_controls(points: &[P3], index: usize) -> (P3, P3, P3, P3) {
	let p1 = points[index];
	let p2 = points[index + 1];
	let p0 = if index > 0 { points[index - 1] } else { mirror(p1, p2) };
	let p3 = if index + 2 < points.len() { points[index + 2] } else { mirror(p2, p1) };
	(p0, p1, p2, p3)
}

/// JS `pathCurvePointBetween(points, index, t)`.
pub fn path_curve_point_between(points: &[P3], index: i64, t: f64) -> Option<P3> {
	if index < 0 || index as usize + 1 >= points.len() {
		return None;
	}
	let (p0, p1, p2, p3) = segment_controls(points, index as usize);
	let at = catmull_rom(p0, p1, p2, p3, clamp(if t.is_finite() { t } else { 0.0 }, 0.0, 1.0));
	Some(P3 { x: at.x, y: at.y.max(0.0), z: at.z })
}

/// JS `pathMarks(path)` / `pathMarkFractions(path)`.
pub fn path_marks(path: &Value) -> Vec<Mark> {
	normalize_marks(path.get("marks"))
}
pub fn path_mark_fractions(path: &Value) -> Vec<f64> {
	let mut out = vec![0.0];
	out.extend(path_marks(path).iter().map(|m| m.t));
	out.push(1.0);
	out
}

/// JS `pathLeanAt(path, t)`: (bank, pitch).
pub fn path_lean_at(marks: &[Mark], t: f64) -> (f64, f64) {
	if !marks.iter().any(|m| m.bank != 0.0 || m.pitch != 0.0) {
		return (0.0, 0.0);
	}
	let mut knots = vec![Mark { t: 0.0, bank: 0.0, pitch: 0.0 }];
	knots.extend_from_slice(marks);
	knots.push(Mark { t: 1.0, bank: 0.0, pitch: 0.0 });
	let at = clamp(if t.is_finite() { t } else { 0.0 }, 0.0, 1.0);
	let tidy = |v: f64| if v.abs() < 1e-12 { 0.0 } else { v };
	let bank: Vec<(f64, f64)> = knots.iter().map(|k| (k.t, k.bank)).collect();
	let pitch: Vec<(f64, f64)> = knots.iter().map(|k| (k.t, k.pitch)).collect();
	(tidy(monotone_cubic_at(&bank, at)), tidy(monotone_cubic_at(&pitch, at)))
}

/// The dense curve: points, cumulative length, length, heading at each point.
#[derive(Debug, Clone)]
pub struct Curve {
	pub points: Vec<P3>,
	pub cumulative: Vec<f64>,
	pub length: f64,
	pub headings: Vec<Option<f64>>,
}

fn heading_between(a: P3, b: P3) -> Option<f64> {
	let (dx, dz) = (b.x - a.x, b.z - a.z);
	if dx.abs() < 1e-9 && dz.abs() < 1e-9 {
		return None;
	}
	Some((math::atan2(dx, dz) * 180.0) / math::PI)
}

/// JS `pathCurve(path)`.
pub fn path_curve(points: &[P3]) -> Curve {
	let mut dense: Vec<P3> = points.first().map(|p| vec![*p]).unwrap_or_default();
	for index in 0..points.len().saturating_sub(1) {
		let (p0, p1, p2, p3) = segment_controls(points, index);
		let steps = clamp(math::ceil(span(points[index], points[index + 1]) / CURVE_SPACING), 2.0, CURVE_MAX_STEPS) as usize;
		for step in 1..=steps {
			let at = if step == steps { points[index + 1] } else { catmull_rom(p0, p1, p2, p3, step as f64 / steps as f64) };
			dense.push(P3 { x: at.x, y: at.y.max(0.0), z: at.z });
		}
	}
	let mut cumulative = if dense.is_empty() { Vec::new() } else { vec![0.0] };
	for i in 1..dense.len() {
		cumulative.push(cumulative[i - 1] + span(dense[i - 1], dense[i]));
	}
	let n = dense.len();
	let headings = (0..n).map(|i| heading_between(dense[i.saturating_sub(1)], dense[(i + 1).min(n - 1)])).collect();
	let length = cumulative.last().copied().unwrap_or(0.0);
	Curve { points: dense, cumulative, length, headings }
}

fn blend_heading(a: Option<f64>, b: Option<f64>, weight: f64) -> Option<f64> {
	match (a, b) {
		(None, b) => b,
		(a, None) => a,
		(Some(a), Some(b)) => {
			let delta = (((b - a) % 360.0 + 540.0) % 360.0) - 180.0;
			Some(a + delta * weight)
		}
	}
}

fn point_at_distance(extend: bool, curve: &Curve, distance: f64) -> (P3, Option<f64>) {
	let Curve { points, cumulative, length, headings } = curve;
	if distance <= 0.0 {
		return (points[0], headings[0]);
	}
	let last_index = points.len() - 1;
	if distance >= *length {
		let last = points[last_index];
		let heading = headings[last_index];
		if !extend {
			return (last, heading);
		}
		let overshoot = distance - length;
		let previous = points[last_index - 1];
		let s = span(previous, last);
		let step = if s == 0.0 || s.is_nan() { 1.0 } else { s };
		return (
			P3 { x: last.x + ((last.x - previous.x) / step) * overshoot, y: (last.y + ((last.y - previous.y) / step) * overshoot).max(0.0), z: last.z + ((last.z - previous.z) / step) * overshoot },
			heading,
		);
	}
	let (mut lo, mut hi) = (0usize, last_index);
	while hi - lo > 1 {
		let mid = (lo + hi) >> 1;
		if cumulative[mid] <= distance {
			lo = mid;
		} else {
			hi = mid;
		}
	}
	let (a, b) = (points[lo], points[hi]);
	let segment = cumulative[hi] - cumulative[lo];
	let weight = if segment > 1e-9 { (distance - cumulative[lo]) / segment } else { 0.0 };
	(P3 { x: a.x + (b.x - a.x) * weight, y: a.y + (b.y - a.y) * weight, z: a.z + (b.z - a.z) * weight }, blend_heading(headings[lo], headings[hi], weight))
}

/// JS `pathPointAtFraction(path, t)`.
pub fn path_point_at_fraction(path: &ObjectPath, t: f64) -> Option<P3> {
	let curve = path_curve(&path.points);
	if curve.points.is_empty() {
		return None;
	}
	Some(point_at_distance(false, &curve, clamp(if t.is_finite() { t } else { 0.0 }, 0.0, 1.0) * curve.length).0)
}

/// JS `pathMetrics(path)`: (cumulative, length).
pub fn path_metrics(path: &ObjectPath) -> (Vec<f64>, f64) {
	let c = path_curve(&path.points);
	(c.cumulative, c.length)
}

fn travelled_distance(path: &ObjectPath, curve: &Curve, frame: f64, frame_count: f64, fps: f64) -> f64 {
	let frame_count = math::round(if frame_count.is_finite() { frame_count } else { 1.0 }).max(1.0);
	let fps = (if fps.is_finite() { fps } else { 24.0 }).max(1.0);
	let sampled = clamp(if frame.is_finite() { frame } else { 0.0 }, 0.0, (frame_count - 1.0).max(0.0));
	let seconds = sampled / fps;
	let duration = ((frame_count - 1.0) / fps).max(1e-6);
	let speed = if path.speed > 0.0 { path.speed } else { curve.length / duration };
	let window = curve.length / speed;
	let u = seconds / window.max(1e-6);
	if path.r#loop && curve.length > 1e-9 {
		return curve.length * timing_progress(&path.timing, u - math::floor(u));
	}
	if u >= 1.0 {
		return curve.length + if path.extend { speed * (seconds - window) } else { 0.0 };
	}
	curve.length * timing_progress(&path.timing, u)
}

/// JS `pathProgressAt(path, frame, take)` on a 24 fps take.
pub fn path_progress_at(path: &Value, frame: f64, frame_count: f64) -> Option<f64> {
	path_progress_at_fps(path, frame, frame_count, 24.0)
}

/// JS `pathProgressAt(path, frame, { frameCount, fps })`: the take at its own rate.
pub fn path_progress_at_fps(path: &Value, frame: f64, frame_count: f64, fps: f64) -> Option<f64> {
	let normal = create_object_path(path)?;
	let curve = path_curve(&normal.points);
	if curve.length <= 1e-9 {
		return None;
	}
	Some(clamp(travelled_distance(&normal, &curve, frame, frame_count, fps) / curve.length, 0.0, 1.0))
}

/// What `objectTransformAt` answers: the route's point, its heading (when the record faces its travel) and lean.
#[derive(Debug, Clone, Copy)]
pub struct At {
	pub x: f64,
	pub y: f64,
	pub z: f64,
	pub rot: Option<f64>,
	pub bank: f64,
	pub pitch: f64,
}

/// JS `objectTransformAt(object, frame, take)`; the take's timeline is `frame_count` frames at 24 fps.
pub fn object_transform_at(object: &Value, frame: f64, frame_count: f64) -> Option<At> {
	object_transform_at_fps(object, frame, frame_count, 24.0)
}

/// JS `objectTransformAt(object, frame, { frameCount, fps })`: the take's timeline at its own rate.
pub fn object_transform_at_fps(object: &Value, frame: f64, frame_count: f64, fps: f64) -> Option<At> {
	let path = create_object_path(object.get("path")?)?;
	let curve = path_curve(&path.points);
	if curve.length <= 1e-9 {
		return None;
	}
	let distance = travelled_distance(&path, &curve, frame, frame_count, fps);
	let (at, heading) = point_at_distance(path.extend, &curve, distance);
	let (bank, pitch) = path_lean_at(&path.marks, distance / curve.length);
	Some(At { x: at.x, y: at.y, z: at.z, rot: if path.face_travel { heading } else { None }, bank, pitch })
}

/// JS `translateObjectPath(path, delta)`.
pub fn translate_object_path(path: &Value, dx: f64, dy: f64, dz: f64) -> Option<ObjectPath> {
	let source = create_object_path(path)?;
	if dx == 0.0 && dy == 0.0 && dz == 0.0 {
		return Some(source);
	}
	// `createObjectPath({ ...source, points })`: the normalized source, its points moved
	let mut moved = source.to_value();
	let pts = Value::Arr(source.points.iter().map(|p| Value::obj(vec![("x", Value::Num(p.x + dx)), ("y", Value::Num(p.y + dy)), ("z", Value::Num(p.z + dz))])).collect());
	moved.set("points", pts);
	create_object_path(&moved)
}

/// JS `insertPathMark(path, t)`: (marks, index of the new dot counting the start as 0).
pub fn insert_path_mark(path: &Value, t: f64) -> Option<(Vec<Mark>, usize)> {
	let marks = normalize_marks(path.get("marks"));
	let at = if t.is_finite() { t } else { -1.0 };
	if marks.len() >= MAX_PATH_MARKS - 2 || !(at > MARK_GAP && at < 1.0 - MARK_GAP) || marks.iter().any(|m| (m.t - at).abs() < MARK_GAP) {
		return None;
	}
	let (bank, pitch) = path_lean_at(&marks, at);
	let mut next = marks;
	next.push(Mark { t: at, bank: tidy_degrees(bank), pitch: tidy_degrees(pitch) });
	next.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
	let index = next.iter().position(|m| m.t == at).map_or(0, |i| i + 1);
	Some((next, index))
}

impl ObjectPath {
	/// The record `createObjectPath` answers, keys in its order: points, marks, timing (or null), speed, faceTravel,
	/// loop, extend.
	pub fn to_value(&self) -> Value {
		let num = Value::Num;
		let timing = self.timing.as_ref().map_or(Value::Null, |tm| {
			Value::obj(vec![
				("cuts", Value::Arr(tm.cuts.iter().map(|(t, d)| Value::obj(vec![("t", num(*t)), ("d", num(*d))])).collect())),
				("envelopes", Value::Arr(tm.envelopes.iter().map(|e| Value::Arr(e.iter().map(|v| num(*v)).collect())).collect())),
			])
		});
		Value::obj(vec![
			("points", Value::Arr(self.points.iter().map(|q| Value::obj(vec![("x", num(q.x)), ("y", num(q.y)), ("z", num(q.z))])).collect())),
			("marks", marks_value(&self.marks)),
			("timing", timing),
			("speed", num(self.speed)),
			("faceTravel", Value::Bool(self.face_travel)),
			("loop", Value::Bool(self.r#loop)),
			("extend", Value::Bool(self.extend)),
		])
	}
}

/// Marks as the JS writes them: `[{ t, bank, pitch }]`.
pub fn marks_value(marks: &[Mark]) -> Value {
	Value::Arr(marks.iter().map(|m| Value::obj(vec![("t", Value::Num(m.t)), ("bank", Value::Num(m.bank)), ("pitch", Value::Num(m.pitch))])).collect())
}

/// JS `(path?.points ?? []).map(asPoint)`: a held path's points as they are (a coordinate that is not a finite
/// number reads 0), not normalized: what `pathCurve` reads.
pub fn as_points(path: &Value) -> Vec<P3> {
	path.get("points")
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.map(|p| P3 { x: finite(p.get("x"), 0.0), y: finite(p.get("y"), 0.0), z: finite(p.get("z"), 0.0) })
		.collect()
}

/// JS `pathPointAtFraction(path, t)` over the held path as it is.
pub fn path_point_at_fraction_held(path: &Value, t: f64) -> Option<P3> {
	let curve = path_curve(&as_points(path));
	if curve.points.is_empty() {
		return None;
	}
	Some(point_at_distance(false, &curve, clamp(if t.is_finite() { t } else { 0.0 }, 0.0, 1.0) * curve.length).0)
}

/// JS `pathMetrics(path)` over the held path as it is: (cumulative, length).
pub fn path_metrics_held(path: &Value) -> (Vec<f64>, f64) {
	let c = path_curve(&as_points(path));
	(c.cumulative, c.length)
}

#[cfg(test)]
mod page_tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn creates_and_refuses_as_the_js() {
		assert!(create_object_path(&parse(r#"{"points":[{"x":0,"z":0},{"x":0,"z":0.00001}]}"#).unwrap()).is_none());
		let p = create_object_path(&parse(r#"{"points":[{"x":0,"z":0},{"x":3,"z":0,"y":-1}],"speed":80,"marks":[0.5,{"t":0.51}]}"#).unwrap()).unwrap();
		assert_eq!(p.points[1], P3 { x: 3.0, y: 0.0, z: 0.0 });
		assert_eq!(p.speed, 50.0);
		assert_eq!(p.marks.len(), 1);
		assert!(p.face_travel && !p.r#loop && !p.extend && p.timing.is_none());
		let v = p.to_value();
		assert_eq!(create_object_path(&v).unwrap(), p);
	}

	#[test]
	fn travels_a_straight_route_at_its_ends() {
		let o = parse(r#"{"path":{"points":[{"x":0,"z":0},{"x":0,"z":4}]}}"#).unwrap();
		let first = object_transform_at_fps(&o, 0.0, 25.0, 24.0).unwrap();
		let last = object_transform_at_fps(&o, 24.0, 25.0, 24.0).unwrap();
		assert_eq!((first.x, first.z, first.rot), (0.0, 0.0, Some(0.0)));
		assert!((last.z - 4.0).abs() < 1e-12);
		let half = path_progress_at_fps(o.get("path").unwrap(), 12.0, 25.0, 24.0).unwrap();
		assert!((half - 0.5).abs() < 1e-9);
		let (cum, length) = path_metrics_held(o.get("path").unwrap());
		assert!((length - 4.0).abs() < 1e-9 && cum[0] == 0.0);
		let mid = path_point_at_fraction_held(o.get("path").unwrap(), 0.25).unwrap();
		assert!((mid.z - 1.0).abs() < 1e-9);
	}

	#[test]
	fn a_new_mark_takes_the_lean_already_there() {
		let path = parse(r#"{"points":[{"x":0,"z":0},{"x":0,"z":4}],"marks":[{"t":0.5,"bank":30}]}"#).unwrap();
		let (marks, index) = insert_path_mark(&path, 0.25).unwrap();
		assert_eq!(index, 1);
		assert_eq!(marks.len(), 2);
		let (bank, _) = path_lean_at(&path_marks(&path), 0.25);
		assert_eq!(marks[0].bank, tidy_degrees(bank));
		assert!(insert_path_mark(&path, 0.51).is_none());
		let moved = translate_object_path(&path, 1.0, 0.0, 0.0).unwrap();
		assert_eq!(moved.points[0].x, 1.0);
		// the large world's clamps, when the caller gives them
		let far = parse(r#"{"points":[{"x":-2400,"y":600,"z":0},{"x":2400,"z":0}]}"#).unwrap();
		assert_eq!(create_object_path(&far).unwrap().points[0], P3 { x: -240.0, y: 60.0, z: 0.0 });
		let large = with_world(3000.0, 3000.0, || create_object_path(&far).unwrap());
		assert_eq!(large.points[0], P3 { x: -2400.0, y: 600.0, z: 0.0 });
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::oracle::{diff, read_json};

	/// Seeded routes from the JS module's own vocabulary (tools/route-ref.mjs in the lane notes) against the JS
	/// objectTransformAt, when the file is given.
	#[test]
	fn routes_as_the_js() {
		let Ok(path) = std::env::var("CC_VIEW_ROUTE_REF") else { return };
		let cases = read_json(std::path::Path::new(&path));
		let (mut n, mut same) = (0, 0);
		for c in cases.as_arr().unwrap() {
			let record = c.get("record").unwrap();
			let frame_count = c.get("frameCount").and_then(Value::as_f64).unwrap();
			let p = create_object_path(record.get("path").unwrap()).unwrap();
			let curve = path_curve(&p.points);
			let mut got = vec![Value::Num(curve.length), Value::Num(curve.points.len() as f64)];
			let mut want = vec![c.get("length").cloned().unwrap(), c.get("dense").cloned().unwrap()];
			for (f, w) in c.get("frames").and_then(Value::as_arr).unwrap().iter().zip(c.get("at").and_then(Value::as_arr).unwrap()) {
				let at = object_transform_at(record, f.as_f64().unwrap(), frame_count).unwrap();
				got.push(Value::obj(vec![("x", Value::Num(at.x)), ("y", Value::Num(at.y)), ("z", Value::Num(at.z)), ("rot", at.rot.map_or(Value::Null, Value::Num)), ("bank", Value::Num(at.bank)), ("pitch", Value::Num(at.pitch))]));
				want.push(w.clone());
			}
			n += 1;
			match diff(&Value::Arr(want), &Value::Arr(got), record.get("id").and_then(Value::as_str).unwrap(), 1e-5) {
				None => same += 1,
				Some(d) => println!("{d:?}"),
			}
		}
		println!("routes: {same} of {n} the same");
		assert_eq!(same, n);
	}
}
