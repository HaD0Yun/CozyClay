//! The route sketch's geometry (the page's `src/route-sketch.js`, ported one to one): a freehand floor stroke (world
//! x/z metres) turned into the few points a route needs, and the walk's root pins along it. The page's glue is
//! `src/kernel/page-math.js` (`sketch.*` methods of page_math.rs); Annotate's pen (annotate_pen.rs) cuts its drawn
//! strokes with `fit_route` too.
use cc_doc::math as m;

/// What the agent context carries (`ROUTE_MAX_POINTS`).
pub const ROUTE_MAX_POINTS: usize = 64;
/// A root waypoint needs >= 8 frames (about 0.47 m at a walk) (`WALK_MIN_STEP_M`).
const WALK_MIN_STEP_M: f64 = 0.5;
/// `WALK_SPEED_MPS`.
const WALK_SPEED_MPS: f64 = 1.4;
/// The first tolerance of the Douglas-Peucker cut, metres (`fitRoute`'s `epsilon`).
pub const FIRST_EPSILON: f64 = 0.05;

/// A floor point (x, z).
pub type Xz = [f64; 2];

/// `Math.round(value * 100) / 100`.
fn round(value: f64) -> f64 {
	m::round(value * 100.0) / 100.0
}

fn gap(a: Xz, b: Xz) -> f64 {
	m::hypot(a[0] - b[0], a[1] - b[1])
}

/// `routeLength(points)`.
fn route_length(points: &[Xz]) -> f64 {
	let mut length = 0.0;
	for i in 1..points.len() {
		length += gap(points[i], points[i - 1]);
	}
	length
}

/// `segmentDistance(p, a, b)`.
fn segment_distance(p: Xz, a: Xz, b: Xz) -> f64 {
	let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
	let span = dx * dx + dz * dz;
	let t = if span != 0.0 { 0f64.max(1f64.min(((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / span)) } else { 0.0 };
	m::hypot(p[0] - (a[0] + t * dx), p[1] - (a[1] + t * dz))
}

/// `simplifyRoute(points, epsilon)`: the indices of the points that keep the stroke within `epsilon` metres.
fn simplify_route(points: &[Xz], epsilon: f64) -> Vec<usize> {
	if points.len() < 3 {
		return (0..points.len()).collect();
	}
	let mut keep = vec![false; points.len()];
	keep[0] = true;
	keep[points.len() - 1] = true;
	let mut stack = vec![(0usize, points.len() - 1)];
	while let Some((first, last)) = stack.pop() {
		let (mut worst, mut index) = (-1.0, 0usize);
		for i in first + 1..last {
			let distance = segment_distance(points[i], points[first], points[last]);
			if distance > worst {
				worst = distance;
				index = i;
			}
		}
		if worst > epsilon {
			keep[index] = true;
			stack.push((first, index));
			stack.push((index, last));
		}
	}
	(0..points.len()).filter(|i| keep[*i]).collect()
}

/// `fitRoute(points, maxPoints, epsilon)`: the indices kept by a tolerance growing by half until at most
/// `max_points` remain. The two ends always stay: below two the JS never stopped, here it stops at the two ends.
pub fn fit_route(points: &[Xz], max_points: usize, epsilon: f64) -> Vec<usize> {
	let mut epsilon = epsilon;
	let mut fitted = simplify_route(points, epsilon);
	while fitted.len() > max_points && fitted.len() > 2 {
		epsilon *= 1.5;
		fitted = simplify_route(points, epsilon);
	}
	fitted
}

/// The chip's route (`routeFromStroke(stroke, start)`): the stroke with its first point on the character's feet,
/// consecutive duplicates dropped (each against the stroke's point before it), at most ROUTE_MAX_POINTS points rounded
/// to a centimetre, and the route's length. None when the stroke is too short to be a route.
pub fn route_from_stroke(stroke: &[Xz], start: Xz) -> Option<(Vec<Xz>, f64)> {
	let list: Vec<Xz> = std::iter::once(start).chain(stroke.iter().skip(1).copied()).collect();
	let raw: Vec<Xz> = list.iter().enumerate().filter(|(i, p)| *i == 0 || gap(**p, list[i - 1]) > 0.01).map(|(_, p)| *p).collect();
	if raw.len() < 2 || route_length(&raw) < 0.25 {
		return None;
	}
	let points: Vec<Xz> = fit_route(&raw, ROUTE_MAX_POINTS, FIRST_EPSILON).into_iter().map(|i| [round(raw[i][0]), round(raw[i][1])]).collect();
	let length = round(route_length(&points));
	Some((points, length))
}

/// JS `list.slice(0, end)` with a signed end.
fn slice_to<T: Copy>(list: &[T], end: i64) -> Vec<T> {
	let len = list.len() as i64;
	let end = if end < 0 { (len + end).max(0) } else { end.min(len) };
	list[..end as usize].to_vec()
}

/// `walkPins(points, maxPins)`: indices into `points` where "Apply as walk" pins the root: the route after its start,
/// points at least WALK_MIN_STEP_M apart, at most `max_pins`, the route's end always kept.
fn walk_pins(points: &[Xz], max_pins: i64) -> Vec<usize> {
	if points.is_empty() {
		return Vec::new();
	}
	let mut pins: Vec<usize> = Vec::new();
	let mut last = points[0];
	let fit_max = usize::try_from(max_pins + 1).unwrap_or(0);
	for i in fit_route(points, fit_max, FIRST_EPSILON).into_iter().skip(1) {
		if gap(points[i], last) < WALK_MIN_STEP_M {
			continue;
		}
		pins.push(i);
		last = points[i];
	}
	// The walk ends where the route does: a pin too close to the end gives way to it.
	let end = points.len() - 1;
	if pins.last() != Some(&end) {
		if let Some(&p) = pins.last() {
			if gap(points[end], points[p]) < WALK_MIN_STEP_M {
				pins.pop();
			}
		}
		match pins.last() {
			None => pins.push(end),
			Some(&p) if gap(points[end], points[p]) >= WALK_MIN_STEP_M => pins.push(end),
			_ => {}
		}
	}
	if pins.len() as i64 > max_pins {
		let mut cut = slice_to(&pins, max_pins - 1);
		cut.push(end);
		cut
	} else {
		pins
	}
}

/// "Apply as walk" (`walkWaypoints(points, { fps, maxPins })`): the root waypoints (frame, x, z) that walk `points` at
/// a constant WALK_SPEED_MPS. Each pin's frame is the metres walked to it along the pins over the speed, at `fps`.
pub fn walk_waypoints(points: &[Xz], fps: f64, max_pins: i64) -> Vec<(f64, f64, f64)> {
	let pins = walk_pins(points, max_pins);
	let mut walked = 0.0;
	let mut previous = match points.first() {
		Some(p) => *p,
		None => return Vec::new(),
	};
	pins.into_iter()
		.map(|i| {
			let pin = points[i];
			walked += gap(pin, previous);
			previous = pin;
			let frame = m::round((walked / WALK_SPEED_MPS) * fps);
			(if frame.is_nan() { f64::NAN } else { frame.max(1.0) }, pin[0], pin[1])
		})
		.collect()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_wavy_stroke_becomes_a_short_route_on_the_feet() {
		// the JS's own case (test/verify-route-sketch.mjs): 600 samples over about 12 m
		let stroke: Vec<Xz> = (0..600).map(|i| [0.3 + i as f64 * 0.02, (i as f64 / 25.0).sin() * 1.5]).collect();
		let (points, length) = route_from_stroke(&stroke, [0.0, 0.0]).unwrap();
		assert!(points.len() <= ROUTE_MAX_POINTS && points.len() > 4);
		assert_eq!(points[0], [0.0, 0.0]);
		assert_eq!(*points.last().unwrap(), [round(stroke[599][0]), round(stroke[599][1])]);
		assert!(length > 12.0 && length < 40.0);
		assert!(route_from_stroke(&[[0.0, 0.0], [0.05, 0.0]], [0.0, 0.0]).is_none());
		let pins = walk_waypoints(&points, 24.0, 32);
		assert!(pins.len() >= 2 && pins.len() <= 32);
		let (mut previous, mut walked) = ((0.0, points[0][0], points[0][1]), 0.0);
		for pin in &pins {
			walked += m::hypot(pin.1 - previous.1, pin.2 - previous.2);
			assert!((pin.0 - walked / 1.4 * 24.0).abs() <= 0.5);
			assert!(pin.0 - previous.0 >= 8.0);
			previous = *pin;
		}
		let end = points.last().unwrap();
		assert_eq!((pins.last().unwrap().1, pins.last().unwrap().2), (end[0], end[1]));
	}

	#[test]
	fn a_straight_line_keeps_its_ends_and_pins_its_end() {
		let line: Vec<Xz> = (0..11).map(|i| [i as f64 * 0.1, 0.0]).collect();
		assert_eq!(fit_route(&line, 64, 0.05), vec![0, 10]);
		// an L keeps its corner
		let ell = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [2.0, 2.0]];
		assert_eq!(fit_route(&ell, 64, 0.05), vec![0, 2, 4]);
		// 1 m then 0.3 m: the last pin gives way to the end
		let short = [[0.0, 0.0], [1.0, 0.0], [1.0, 0.3]];
		assert_eq!(walk_pins(&short, 32), vec![2]);
		let w = walk_waypoints(&short, 24.0, 32);
		assert_eq!(w, vec![(m::round(m::hypot(1.0, 0.3) / 1.4 * 24.0), 1.0, 0.3)]);
	}
}
