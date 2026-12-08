//! Things that move over time, read from the fields the Studio already plays: an object's travel route (`path`,
//! src/object-path.js), its speed over time (`path.timing`, src/speed-envelope.js), an object carried by a routed
//! group parent (`parent`, src/object-travel.js) and a cast row carried by an object (`parent` on a character,
//! src/object-travel.js carriedPointAt). The same arithmetic as those files, so the kernel's answer at a frame is
//! the place the Studio draws. A route's compiled take tracks (a human project's motion moving a prop) are not read
//! here: the take's own reader places those (cc_body).

use crate::json::Value;
use crate::math;
use crate::model::{Document, ObjectRecord, SCULPT_RENDERER};

/// Most points of a route (src/object-path.js MAX_PATH_POINTS).
pub const MAX_POINTS: usize = 64;
/// Largest |x| and |z| of a route point (src/world-scale.js room `position`).
pub const ROOM_LIMIT: f64 = 240.0;
/// Highest route point (src/world-scale.js room `pathHeight`).
pub const MAX_HEIGHT: f64 = 60.0;
/// The stored average speed's limits, m/s (src/object-path.js createObjectPath).
pub const MIN_SPEED: f64 = 0.01;
pub const MAX_SPEED: f64 = 50.0;
/// Samples of a speed envelope (src/speed-envelope.js ENVELOPE_POINTS).
pub const ENVELOPE_POINTS: usize = 24;
/// The Studio's timeline rate.
pub const FPS: f64 = 24.0;

const MAX_MARKS: usize = 8;
const MARK_GAP: f64 = 0.03;
const MAX_LEAN: f64 = 90.0;
const CURVE_SPACING: f64 = 0.05;
const CURVE_MAX_STEPS: f64 = 400.0;
const CURVE_ALPHA: f64 = 0.5;

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
	v.max(lo).min(hi)
}
fn finite(v: Option<&Value>, fallback: f64) -> f64 {
	v.and_then(Value::as_finite).unwrap_or(fallback)
}

/// An object the kernel places per frame by its route (cc-measure travel, cc-render): a sculpt of plain boxes, or in
/// a human project one read by its bounding box, that has a route or a group parent and rides no character. What
/// the not-measured list says of it and what is drawn and told read this one test.
pub fn travel_placed(o: &ObjectRecord, human: bool) -> bool {
	let plain = !o.parts.is_empty() && o.parts.iter().all(|p| p.plain_box);
	let bounded = human && o.footprint.is_some_and(|(w, d)| w > 0.0 && d > 0.0) && o.height.is_some_and(|h| h > 0.0);
	o.renderer == SCULPT_RENDERER && !o.attached && (o.routed || o.parent.is_some()) && (plain || bounded)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct P3 {
	pub x: f64,
	pub y: f64,
	pub z: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
	pub t: f64,
	pub bank: f64,
	pub pitch: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
	pub t: f64,
	pub d: f64,
}

/// A route's speed over time: pins of (time, distance) fractions and one envelope per segment between them.
#[derive(Clone, Debug, PartialEq)]
pub struct Timing {
	pub cuts: Vec<Cut>,
	pub envelopes: Vec<Vec<f64>>,
}

/// A route as src/object-path.js createObjectPath normalizes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
	pub points: Vec<P3>,
	pub marks: Vec<Mark>,
	pub timing: Option<Timing>,
	/// Metres per second on average; 0 fills the timeline.
	pub speed: f64,
	pub face_travel: bool,
	pub looped: bool,
	pub extend: bool,
}

fn tidy_degrees(v: f64) -> f64 {
	let r = math::round(v * 1e4) / 1e4;
	if r == 0.0 {
		0.0
	} else {
		r
	}
}

fn read_mark(entry: &Value) -> Mark {
	if entry.as_obj().is_some() {
		return Mark { t: finite(entry.get("t"), -1.0), bank: tidy_degrees(clamp(finite(entry.get("bank"), 0.0), -MAX_LEAN, MAX_LEAN)), pitch: tidy_degrees(clamp(finite(entry.get("pitch"), 0.0), -MAX_LEAN, MAX_LEAN)) };
	}
	Mark { t: entry.as_finite().unwrap_or(-1.0), bank: 0.0, pitch: 0.0 }
}

fn normalize_marks(value: Option<&Value>) -> Vec<Mark> {
	let mut sorted: Vec<Mark> = value.and_then(Value::as_arr).unwrap_or(&[]).iter().map(read_mark).filter(|m| m.t > MARK_GAP && m.t < 1.0 - MARK_GAP).collect();
	sorted.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
	let mut marks: Vec<Mark> = Vec::new();
	for mark in sorted {
		let previous = marks.last().map(|m| m.t).unwrap_or(0.0);
		if mark.t - previous < MARK_GAP || 1.0 - mark.t < MARK_GAP {
			continue;
		}
		if marks.len() >= MAX_MARKS - 2 {
			break;
		}
		marks.push(mark);
	}
	marks
}

// ---------- speed envelopes (src/speed-envelope.js) ----------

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
	let n = ENVELOPE_POINTS;
	if values.is_empty() {
		return vec![1.0; n];
	}
	if values.len() == 1 {
		return vec![values[0]; n];
	}
	(0..n).map(|i| envelope_value_at(values, i as f64 / (n as f64 - 1.0))).collect()
}

fn normalize_envelope(values: &[f64]) -> Vec<f64> {
	let cleaned: Vec<f64> = values.iter().map(|v| if v.is_finite() { v.max(0.0) } else { 0.0 }).collect();
	let mean = trapezoid_area(&cleaned) / (cleaned.len() as f64 - 1.0);
	if mean <= 1e-9 {
		return cleaned.iter().map(|_| 1.0).collect();
	}
	cleaned.iter().map(|v| v / mean).collect()
}

/// src/speed-envelope.js createTiming: whatever arrives becomes a legal timing, or none.
pub fn create_timing(value: Option<&Value>) -> Option<Timing> {
	let value = value.filter(|v| v.as_obj().is_some())?;
	let mut cuts: Vec<Cut> = Vec::new();
	for raw in value.get("cuts").and_then(Value::as_arr).unwrap_or(&[]) {
		let t = raw.get("t").and_then(Value::as_finite).unwrap_or(f64::NAN);
		let d = raw.get("d").and_then(Value::as_finite).unwrap_or(f64::NAN);
		if !(t > 0.0 && t < 1.0 && d > 0.0 && d < 1.0) {
			continue;
		}
		if let Some(previous) = cuts.last() {
			if t <= previous.t + 1e-6 || d <= previous.d + 1e-6 {
				continue;
			}
		}
		cuts.push(Cut { t, d });
	}
	let raw_envelopes = value.get("envelopes").and_then(Value::as_arr).unwrap_or(&[]);
	let mut envelopes = Vec::new();
	for i in 0..=cuts.len() {
		let raw: Vec<f64> = raw_envelopes.get(i).and_then(Value::as_arr).map(|a| a.iter().map(|v| v.as_finite().unwrap_or(1.0)).collect()).unwrap_or_default();
		let source = if raw.len() >= 2 { raw } else { vec![1.0, 1.0] };
		envelopes.push(normalize_envelope(&resample(&source)));
	}
	Some(Timing { cuts, envelopes })
}

fn timing_is_flat(timing: &Timing) -> bool {
	timing.cuts.is_empty() && timing.envelopes.iter().all(|e| e.iter().all(|v| (v - 1.0).abs() < 1e-6))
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

/// src/speed-envelope.js timingProgress: normalized time to normalized distance.
pub fn timing_progress(timing: Option<&Timing>, u: f64) -> f64 {
	let clamped = clamp(if u.is_finite() { u } else { 0.0 }, 0.0, 1.0);
	let Some(timing) = timing else { return clamped };
	let mut bounds = vec![Cut { t: 0.0, d: 0.0 }];
	bounds.extend(timing.cuts.iter().copied());
	bounds.push(Cut { t: 1.0, d: 1.0 });
	let mut segment = 0;
	while segment < bounds.len() - 2 && clamped > bounds[segment + 1].t {
		segment += 1;
	}
	let (a, b) = (bounds[segment], bounds[segment + 1]);
	let span = b.t - a.t;
	let local = if span > 1e-9 { (clamped - a.t) / span } else { 1.0 };
	a.d + (b.d - a.d) * envelope_prefix(&timing.envelopes[segment], local)
}

// ---------- the route ----------

fn point_of(v: &Value) -> P3 {
	P3 { x: clamp(finite(v.get("x"), 0.0), -ROOM_LIMIT, ROOM_LIMIT), y: clamp(finite(v.get("y"), 0.0), 0.0, MAX_HEIGHT), z: clamp(finite(v.get("z"), 0.0), -ROOM_LIMIT, ROOM_LIMIT) }
}

/// src/object-path.js createObjectPath: none for anything that cannot describe travel.
pub fn create(value: Option<&Value>) -> Option<Route> {
	let value = value.filter(|v| v.as_obj().is_some())?;
	let mut points: Vec<P3> = Vec::new();
	for raw in value.get("points").and_then(Value::as_arr).unwrap_or(&[]) {
		let p = if raw.as_obj().is_some() { point_of(raw) } else { P3 { x: 0.0, y: 0.0, z: 0.0 } };
		if let Some(prev) = points.last() {
			if math::hypot3(p.x - prev.x, p.z - prev.z, p.y - prev.y) < 1e-4 {
				continue;
			}
		}
		points.push(p);
		if points.len() >= MAX_POINTS {
			break;
		}
	}
	if points.len() < 2 {
		return None;
	}
	let speed = finite(value.get("speed"), 0.0);
	let timing = create_timing(value.get("timing")).filter(|t| !timing_is_flat(t));
	Some(Route {
		points,
		marks: normalize_marks(value.get("marks")),
		timing,
		speed: if speed > 0.0 { clamp(speed, MIN_SPEED, MAX_SPEED) } else { 0.0 },
		face_travel: value.get("faceTravel") != Some(&Value::Bool(false)),
		looped: value.get("loop") == Some(&Value::Bool(true)),
		extend: value.get("extend") == Some(&Value::Bool(true)),
	})
}

/// The route in the form createObjectPath returns it, field for field: what the Studio holds after it loads it.
pub fn to_value(route: &Route) -> Value {
	let n = Value::num;
	Value::obj(vec![
		("points", Value::Arr(route.points.iter().map(|p| Value::obj(vec![("x", n(p.x)), ("y", n(p.y)), ("z", n(p.z))])).collect())),
		("marks", Value::Arr(route.marks.iter().map(|m| Value::obj(vec![("t", n(m.t)), ("bank", n(m.bank)), ("pitch", n(m.pitch))])).collect())),
		(
			"timing",
			match &route.timing {
				None => Value::Null,
				Some(t) => Value::obj(vec![
					("cuts", Value::Arr(t.cuts.iter().map(|c| Value::obj(vec![("t", n(c.t)), ("d", n(c.d))])).collect())),
					("envelopes", Value::Arr(t.envelopes.iter().map(|e| Value::Arr(e.iter().map(|v| n(*v)).collect())).collect())),
				]),
			},
		),
		("speed", n(route.speed)),
		("faceTravel", Value::Bool(route.face_travel)),
		("loop", Value::Bool(route.looped)),
		("extend", Value::Bool(route.extend)),
	])
}

/// The travelled curve: dense points, their arc length, the total and a heading at each (none where it does not
/// move on the floor).
#[derive(Clone, Debug)]
pub struct Curve {
	pub points: Vec<P3>,
	pub cumulative: Vec<f64>,
	pub length: f64,
	pub headings: Vec<Option<f64>>,
	/// The index in `points` of each authored point.
	pub authored: Vec<usize>,
}

fn span(a: P3, b: P3) -> f64 {
	math::hypot3(b.x - a.x, b.y - a.y, b.z - a.z)
}
fn mirror(p: P3, q: P3) -> P3 {
	P3 { x: 2.0 * p.x - q.x, y: 2.0 * p.y - q.y, z: 2.0 * p.z - q.z }
}

fn catmull_rom(p0: P3, p1: P3, p2: P3, p3: P3, t: f64) -> P3 {
	let t0 = 0.0;
	let t1 = t0 + math::pow(span(p0, p1), CURVE_ALPHA).max(1e-6);
	let t2 = t1 + math::pow(span(p1, p2), CURVE_ALPHA).max(1e-6);
	let t3 = t2 + math::pow(span(p2, p3), CURVE_ALPHA).max(1e-6);
	let at = t1 + (t2 - t1) * t;
	let lerp = |a: P3, b: P3, ta: f64, tb: f64| -> P3 {
		let w = if tb - ta < 1e-12 { 0.0 } else { (at - ta) / (tb - ta) };
		P3 { x: a.x + (b.x - a.x) * w, y: a.y + (b.y - a.y) * w, z: a.z + (b.z - a.z) * w }
	};
	let a1 = lerp(p0, p1, t0, t1);
	let a2 = lerp(p1, p2, t1, t2);
	let a3 = lerp(p2, p3, t2, t3);
	lerp(lerp(a1, a2, t0, t2), lerp(a2, a3, t1, t3), t1, t2)
}

fn heading_between(a: P3, b: P3) -> Option<f64> {
	let (dx, dz) = (b.x - a.x, b.z - a.z);
	if dx.abs() < 1e-9 && dz.abs() < 1e-9 {
		return None;
	}
	Some((math::atan2(dx, dz) * 180.0) / math::PI)
}

/// src/object-path.js pathCurve.
pub fn curve(points: &[P3]) -> Curve {
	let mut dense: Vec<P3> = points.first().map(|p| vec![*p]).unwrap_or_default();
	let mut authored = vec![0];
	for index in 0..points.len().saturating_sub(1) {
		let p1 = points[index];
		let p2 = points[index + 1];
		let p0 = if index > 0 { points[index - 1] } else { mirror(p1, p2) };
		let p3 = if index + 2 < points.len() { points[index + 2] } else { mirror(p2, p1) };
		let steps = clamp(math::ceil(span(p1, p2) / CURVE_SPACING), 2.0, CURVE_MAX_STEPS) as usize;
		for step in 1..=steps {
			let at = if step == steps { p2 } else { catmull_rom(p0, p1, p2, p3, step as f64 / steps as f64) };
			dense.push(P3 { x: at.x, y: at.y.max(0.0), z: at.z });
		}
		authored.push(dense.len() - 1);
	}
	let mut cumulative = if dense.is_empty() { vec![] } else { vec![0.0] };
	for i in 1..dense.len() {
		cumulative.push(cumulative[i - 1] + span(dense[i - 1], dense[i]));
	}
	let last = dense.len().saturating_sub(1);
	let headings = (0..dense.len()).map(|i| heading_between(dense[i.saturating_sub(1)], dense[(i + 1).min(last)])).collect();
	let length = cumulative.last().copied().unwrap_or(0.0);
	Curve { points: dense, cumulative, length, headings, authored }
}

fn blend_heading(a: Option<f64>, b: Option<f64>, weight: f64) -> Option<f64> {
	match (a, b) {
		(None, b) => b,
		(a, None) => a,
		(Some(a), Some(b)) => {
			let delta = js_rem(js_rem(b - a, 360.0) + 540.0, 360.0) - 180.0;
			Some(a + delta * weight)
		}
	}
}
/// JavaScript's `%`: the remainder with the sign of the dividend.
fn js_rem(a: f64, b: f64) -> f64 {
	libm::fmod(a, b)
}

/// A place on the curve with its heading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Along {
	pub x: f64,
	pub y: f64,
	pub z: f64,
	pub heading: Option<f64>,
}

fn point_at_distance(extend: bool, c: &Curve, distance: f64) -> Along {
	let at = |p: P3, h: Option<f64>| Along { x: p.x, y: p.y, z: p.z, heading: h };
	if distance <= 0.0 {
		return at(c.points[0], c.headings[0]);
	}
	let last_index = c.points.len() - 1;
	if distance >= c.length {
		let last = c.points[last_index];
		let heading = c.headings[last_index];
		if !extend {
			return at(last, heading);
		}
		let overshoot = distance - c.length;
		let previous = c.points[last_index - 1];
		let step = {
			let s = span(previous, last);
			if s == 0.0 {
				1.0
			} else {
				s
			}
		};
		return Along { x: last.x + ((last.x - previous.x) / step) * overshoot, y: (last.y + ((last.y - previous.y) / step) * overshoot).max(0.0), z: last.z + ((last.z - previous.z) / step) * overshoot, heading };
	}
	let (mut lo, mut hi) = (0usize, last_index);
	while hi - lo > 1 {
		let mid = (lo + hi) >> 1;
		if c.cumulative[mid] <= distance {
			lo = mid;
		} else {
			hi = mid;
		}
	}
	let (a, b) = (c.points[lo], c.points[hi]);
	let segment = c.cumulative[hi] - c.cumulative[lo];
	let weight = if segment > 1e-9 { (distance - c.cumulative[lo]) / segment } else { 0.0 };
	Along { x: a.x + (b.x - a.x) * weight, y: a.y + (b.y - a.y) * weight, z: a.z + (b.z - a.z) * weight, heading: blend_heading(c.headings[lo], c.headings[hi], weight) }
}

/// The timeline a route is played on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Take {
	pub frame_count: f64,
	pub fps: f64,
}

impl Take {
	pub fn of(doc: &Document) -> Take {
		Take { frame_count: doc.frame_count() as f64, fps: FPS }
	}
}

/// src/object-path.js travelledDistance: metres along the curve at `frame`.
pub fn travelled(route: &Route, c: &Curve, frame: f64, take: Take) -> f64 {
	let frame_count = math::round(take.frame_count).max(1.0);
	let fps = take.fps.max(1.0);
	let sampled = clamp(if frame.is_finite() { frame } else { 0.0 }, 0.0, (frame_count - 1.0).max(0.0));
	let seconds = sampled / fps;
	let duration = ((frame_count - 1.0) / fps).max(1e-6);
	let speed = if route.speed > 0.0 { route.speed } else { c.length / duration };
	let window = c.length / speed;
	let u = seconds / window.max(1e-6);
	if route.looped && c.length > 1e-9 {
		return c.length * timing_progress(route.timing.as_ref(), u - math::floor(u));
	}
	if u >= 1.0 {
		return c.length + if route.extend { speed * (seconds - window) } else { 0.0 };
	}
	c.length * timing_progress(route.timing.as_ref(), u)
}

/// The frame a route arrives at its last point (the end of its travel window), or none for a looping route.
pub fn arrival_frame(route: &Route, c: &Curve, take: Take) -> Option<f64> {
	if route.looped {
		return None;
	}
	let fps = take.fps.max(1.0);
	let duration = ((math::round(take.frame_count).max(1.0) - 1.0) / fps).max(1e-6);
	let speed = if route.speed > 0.0 { route.speed } else { c.length / duration };
	Some(c.length / speed * fps)
}

/// src/monotone-cubic.js monotoneCubicAt over (t, value) knots.
fn monotone_cubic_at(knots: &[(f64, f64)], x: f64) -> f64 {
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
	let secant = |a: (f64, f64), b: (f64, f64)| (b.1 - a.1) / (b.0 - a.0).max(1e-9);
	let d = secant(p0, p1);
	let mono = |sa: f64, sb: f64| if sa * sb <= 0.0 { 0.0 } else { (2.0 * sa * sb) / (sa + sb) };
	let m0 = if i > 0 { mono(secant(knots[i - 1], p0), d) } else { d };
	let m1 = if i < knots.len() - 2 { mono(d, secant(p1, knots[i + 2])) } else { d };
	let u = (clamped - p0.0) / h;
	let (u2, u3) = (u * u, u * u * u);
	(2.0 * u3 - 3.0 * u2 + 1.0) * p0.1 + (u3 - 2.0 * u2 + u) * h * m0 + (-2.0 * u3 + 3.0 * u2) * p1.1 + (u3 - u2) * h * m1
}

/// src/object-path.js pathLeanAt: (bank, pitch) at arc fraction `t`.
pub fn lean_at(route: &Route, t: f64) -> (f64, f64) {
	if !route.marks.iter().any(|m| m.bank != 0.0 || m.pitch != 0.0) {
		return (0.0, 0.0);
	}
	let mut knots = vec![Mark { t: 0.0, bank: 0.0, pitch: 0.0 }];
	knots.extend(route.marks.iter().copied());
	knots.push(Mark { t: 1.0, bank: 0.0, pitch: 0.0 });
	let at = clamp(if t.is_finite() { t } else { 0.0 }, 0.0, 1.0);
	let tidy = |v: f64| if v.abs() < 1e-12 { 0.0 } else { v };
	let bank: Vec<(f64, f64)> = knots.iter().map(|k| (k.t, k.bank)).collect();
	let pitch: Vec<(f64, f64)> = knots.iter().map(|k| (k.t, k.pitch)).collect();
	(tidy(monotone_cubic_at(&bank, at)), tidy(monotone_cubic_at(&pitch, at)))
}

/// Where a route puts its object at a frame: place, yaw (none: the object's own turn) and lean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteAt {
	pub x: f64,
	pub y: f64,
	pub z: f64,
	pub rot: Option<f64>,
	pub bank: f64,
	pub pitch: f64,
}

/// src/object-path.js objectTransformAt for a stored `path` value.
pub fn transform_at(path: Option<&Value>, frame: f64, take: Take) -> Option<RouteAt> {
	let route = create(path)?;
	let c = curve(&route.points);
	if c.length <= 1e-9 {
		return None;
	}
	let distance = travelled(&route, &c, frame, take);
	let at = point_at_distance(route.extend, &c, distance);
	let (bank, pitch) = lean_at(&route, distance / c.length);
	Some(RouteAt { x: at.x, y: at.y, z: at.z, rot: if route.face_travel { at.heading } else { None }, bank, pitch })
}

// ---------- rigid placement over time (src/object-travel.js, without compiled take tracks) ----------

/// A 4 x 4 matrix, column-major as three.js keeps it: element (row r, column c) at `c * 4 + r`.
pub type M4 = [f64; 16];

pub const IDENTITY: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

pub fn mul(a: &M4, b: &M4) -> M4 {
	let mut out = [0.0; 16];
	for c in 0..4 {
		for r in 0..4 {
			out[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
		}
	}
	out
}

/// The inverse of a matrix made of a move, a turn and a scale (no shear); identity when the scale is 0.
pub fn invert_affine(m: &M4) -> M4 {
	let a = [[m[0], m[4], m[8]], [m[1], m[5], m[9]], [m[2], m[6], m[10]]];
	let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0]) + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
	if det == 0.0 || !det.is_finite() {
		return IDENTITY;
	}
	let inv = [
		[(a[1][1] * a[2][2] - a[1][2] * a[2][1]) / det, (a[0][2] * a[2][1] - a[0][1] * a[2][2]) / det, (a[0][1] * a[1][2] - a[0][2] * a[1][1]) / det],
		[(a[1][2] * a[2][0] - a[1][0] * a[2][2]) / det, (a[0][0] * a[2][2] - a[0][2] * a[2][0]) / det, (a[0][2] * a[1][0] - a[0][0] * a[1][2]) / det],
		[(a[1][0] * a[2][1] - a[1][1] * a[2][0]) / det, (a[0][1] * a[2][0] - a[0][0] * a[2][1]) / det, (a[0][0] * a[1][1] - a[0][1] * a[1][0]) / det],
	];
	let t = [m[12], m[13], m[14]];
	let mut out = IDENTITY;
	for r in 0..3 {
		for c in 0..3 {
			out[c * 4 + r] = inv[r][c];
		}
		out[12 + r] = -(inv[r][0] * t[0] + inv[r][1] * t[1] + inv[r][2] * t[2]);
	}
	out
}

/// A world point through a matrix.
pub fn apply(m: &M4, p: [f64; 3]) -> [f64; 3] {
	[m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12], m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13], m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]]
}

/// The yaw in degrees a matrix turns the local +z to, on the floor (none when +z points straight up or down).
pub fn yaw_of(m: &M4) -> Option<f64> {
	let (x, z) = (m[8], m[10]);
	if math::hypot(x, z) < 1e-9 {
		return None;
	}
	Some(math::atan2(x, z) * 180.0 / math::PI)
}

fn rot3(axis: usize, deg: f64) -> [[f64; 3]; 3] {
	let r = deg * math::PI / 180.0;
	let (s, c) = (math::sin(r), math::cos(r));
	match axis {
		0 => [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]],
		1 => [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
		_ => [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
	}
}
fn mul3(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
	let mut out = [[0.0; 3]; 3];
	for (r, row) in out.iter_mut().enumerate() {
		for (c, cell) in row.iter_mut().enumerate() {
			*cell = (0..3).map(|k| a[r][k] * b[k][c]).sum();
		}
	}
	out
}

/// three.js Matrix4.compose of a place, an Euler turn in degrees (`yxz`: order "YXZ", else "XYZ") and a scale.
pub fn compose(at: [f64; 3], rot_x: f64, rot_y: f64, rot_z: f64, scale: [f64; 3], yxz: bool) -> M4 {
	let (rx, ry, rz) = (rot3(0, rot_x), rot3(1, rot_y), rot3(2, rot_z));
	let r = if yxz { mul3(mul3(ry, rx), rz) } else { mul3(mul3(rx, ry), rz) };
	let mut out = IDENTITY;
	for row in 0..3 {
		for col in 0..3 {
			out[col * 4 + row] = r[row][col] * scale[col];
		}
		out[12 + row] = at[row];
	}
	out
}

/// One object row's fields that place it.
#[derive(Clone, Debug)]
struct Row<'a> {
	id: String,
	parent: Option<String>,
	attached: bool,
	path: Option<&'a Value>,
	at: [f64; 3],
	rot: [f64; 3],
	scale: [f64; 3],
}

fn rows_of(doc: &Document) -> Vec<Row<'_>> {
	let list = doc.scene().and_then(|s| s.get("objects")).and_then(Value::as_arr).unwrap_or(&[]);
	list.iter()
		.filter_map(|r| {
			let id = r.get("id")?.as_str()?.to_string();
			let num = |k: &str, d: f64| r.get(k).and_then(Value::as_finite).unwrap_or(d);
			Some(Row {
				id,
				parent: r.get("parent").and_then(Value::as_str).filter(|p| !p.is_empty()).map(str::to_string),
				attached: r.get("attach").is_some_and(|a| !a.is_null()),
				path: r.get("path").filter(|p| !p.is_null()),
				at: [num("x", 0.0), num("y", 0.0), num("z", 0.0)],
				rot: [num("rotX", 0.0), num("rot", 0.0), num("rotZ", 0.0)],
				scale: [num("scaleX", 1.0), num("scaleY", 1.0), num("scaleZ", 1.0)],
			})
		})
		.collect()
}

/// The objects of a document, read once to be placed at many frames.
pub struct Placer<'a> {
	rows: Vec<Row<'a>>,
	take: Take,
}

impl<'a> Placer<'a> {
	pub fn of(doc: &'a Document) -> Placer<'a> {
		Placer { rows: rows_of(doc), take: Take::of(doc) }
	}
	fn row(&self, id: &str) -> Option<&Row<'a>> {
		self.rows.iter().find(|r| r.id == id)
	}
	fn authored(row: &Row) -> M4 {
		compose(row.at, row.rot[0], row.rot[1], row.rot[2], row.scale, false)
	}
	/// src/object-travel.js ownTravelMatrix without a take track.
	fn own(&self, row: &Row, frame: f64) -> Option<M4> {
		let at = transform_at(row.path, frame, self.take)?;
		let rot_x = row.rot[0] - at.pitch;
		let rot = at.rot.unwrap_or(row.rot[1]);
		let rot_z = row.rot[2] + at.bank;
		Some(compose([at.x, at.y, at.z], rot_x, rot, rot_z, row.scale, true))
	}
	/// Parent first up to the root; stops at a cycle, a missing record or one carried by a character.
	fn ancestors(&self, row: &Row) -> Vec<&Row<'a>> {
		let mut chain = Vec::new();
		let mut seen = vec![row.id.clone()];
		let mut parent = row.parent.clone();
		while let Some(id) = parent {
			if seen.contains(&id) {
				break;
			}
			seen.push(id.clone());
			let Some(p) = self.row(&id) else { break };
			if p.attached {
				break;
			}
			chain.push(p);
			parent = p.parent.clone();
		}
		chain
	}
	/// Whether the object moves over time: its own route, or a routed record above it.
	pub fn moves(&self, id: &str) -> bool {
		let Some(row) = self.row(id) else { return false };
		if row.attached {
			return false;
		}
		create(row.path).is_some() || self.ancestors(row).iter().any(|a| create(a.path).is_some())
	}
	/// src/object-travel.js sceneObjectTravelMatrixAt: the world matrix the object is drawn with at `frame`, or
	/// none when neither it nor anything above it travels (its record is then the answer).
	pub fn world_at(&self, id: &str, frame: f64) -> Option<M4> {
		let row = self.row(id)?;
		if row.attached {
			return None;
		}
		let chain = self.ancestors(row);
		let mut motion = IDENTITY;
		let mut moved = false;
		for ancestor in chain.iter().rev() {
			let Some(own) = self.own(ancestor, frame) else { continue };
			motion = mul(&mul(&motion, &own), &invert_affine(&Self::authored(ancestor)));
			moved = true;
		}
		let own = self.own(row, frame);
		if !moved && own.is_none() {
			return None;
		}
		Some(mul(&motion, &own.unwrap_or_else(|| Self::authored(row))))
	}
	/// src/object-travel.js sceneObjectCarryMatrixAt: what the object's travel hands to whatever rides it at
	/// `frame` (where it is drawn against where it was authored); none when it does not travel.
	pub fn carry_at(&self, id: &str, frame: f64) -> Option<M4> {
		let row = self.row(id)?;
		let world = self.world_at(id, frame)?;
		Some(mul(&world, &invert_affine(&Self::authored(row))))
	}
	/// The object's authored matrix (its record), for one that does not travel.
	pub fn authored_of(&self, id: &str) -> Option<M4> {
		self.row(id).map(Self::authored)
	}
	pub fn take(&self) -> Take {
		self.take
	}
}

/// The frames a stored route is worth telling at: 0, each frame its timing pins (a wait's end, each pin) and the
/// frame it arrives, rounded to a millionth. Empty for an object with no route.
pub fn key_frames(doc: &Document, id: &str) -> Vec<f64> {
	let Some(row) = doc.object_value(id) else { return vec![] };
	let Some(r) = create(row.get("path").filter(|p| !p.is_null())) else { return vec![] };
	let c = curve(&r.points);
	let Some(arrive) = arrival_frame(&r, &c, Take::of(doc)) else { return vec![0.0] };
	let mut frames = vec![0.0];
	for cut in r.timing.iter().flat_map(|t| t.cuts.iter()) {
		frames.push(math::round(cut.t * arrive * 1e6) / 1e6);
	}
	frames.push(math::round(arrive * 1e6) / 1e6);
	frames.dedup();
	frames
}

/// `key_frames` of an object and of every record above it (its `parent` chain), sorted, each once.
pub fn carried_key_frames(doc: &Document, id: &str) -> Vec<f64> {
	let mut frames: Vec<f64> = vec![];
	let mut next = Some(id.to_string());
	let mut seen: Vec<String> = vec![];
	while let Some(at) = next {
		if seen.contains(&at) {
			break;
		}
		frames.extend(key_frames(doc, &at));
		next = doc.object_value(&at).and_then(|r| r.get("parent")).and_then(Value::as_str).filter(|p| !p.is_empty()).map(str::to_string);
		seen.push(at);
	}
	frames.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
	frames.dedup();
	frames
}

#[cfg(test)]
mod tests {
	use super::*;

	fn path(points: &[(f64, f64, f64)]) -> Value {
		Value::obj(vec![("points", Value::Arr(points.iter().map(|(x, y, z)| Value::obj(vec![("x", Value::num(*x)), ("y", Value::num(*y)), ("z", Value::num(*z))])).collect()))])
	}

	#[test]
	fn a_straight_route_fills_the_timeline() {
		let take = Take { frame_count: 97.0, fps: 24.0 };
		let p = path(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0)]);
		let start = transform_at(Some(&p), 0.0, take).unwrap();
		let mid = transform_at(Some(&p), 48.0, take).unwrap();
		let end = transform_at(Some(&p), 96.0, take).unwrap();
		assert!(start.x.abs() < 1e-9 && (mid.x - 5.0).abs() < 1e-9 && (end.x - 10.0).abs() < 1e-9);
		assert_eq!(mid.rot.map(math::round), Some(90.0));
	}

	#[test]
	fn a_cut_pins_time_to_distance() {
		let take = Take { frame_count: 200.0, fps: 24.0 };
		let mut p = path(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0)]);
		p.set("speed", Value::num(10.0 * 24.0 / 100.0));
		p.set("timing", Value::obj(vec![("cuts", Value::Arr(vec![Value::obj(vec![("t", Value::num(0.5)), ("d", Value::num(0.2))])]))]));
		let at = transform_at(Some(&p), 50.0, take).unwrap();
		assert!((at.x - 2.0).abs() < 1e-9, "{}", at.x);
		let after = transform_at(Some(&p), 150.0, take).unwrap();
		assert!((after.x - 10.0).abs() < 1e-9);
	}

	#[test]
	fn a_matrix_and_its_inverse_cancel() {
		let m = compose([1.0, 2.0, 3.0], 10.0, 40.0, -20.0, [1.0, 2.0, 0.5], true);
		let i = mul(&m, &invert_affine(&m));
		for (k, v) in i.iter().enumerate() {
			assert!((v - IDENTITY[k]).abs() < 1e-12);
		}
	}
}
