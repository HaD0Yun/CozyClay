//! A box person's root path and box (src/root-path.js sampleRootPath, src/proxy-figure-shape.js,
//! src/character-kind.js proxyFigureBounds), from the cast row alone.

use cc_doc::math;
use cc_doc::model::{CharacterRecord, Posture, FPS};
use cc_doc::probe::{Aabb, Placement};

use crate::geom::{self, SolidBox, V3};

pub const BOX_WIDTH: f64 = 0.5;
pub const BOX_DEPTH: f64 = 0.22;
pub const BOX_HEIGHT: f64 = 1.7;
pub const BOX_SIT_HEIGHT: f64 = 0.9;
/// Seconds a pin's turn, posture or height change takes before its frame (src/root-path.js PIN_TRANSITION_SECONDS).
pub const PIN_TRANSITION_SECONDS: f64 = 0.5;

/// The box of a person in `posture` in its own frame, metres at scale 1: (min, max).
pub fn person_box(posture: Posture) -> (V3, V3) {
	let (w, d) = (BOX_WIDTH / 2.0, BOX_DEPTH / 2.0);
	match posture {
		Posture::Lie => ([-w, 0.0, 0.0], [w, BOX_DEPTH, BOX_HEIGHT]),
		Posture::Sit => ([-w, 0.0, -d], [w, BOX_SIT_HEIGHT, d]),
		Posture::Stand => ([-w, 0.0, -d], [w, BOX_HEIGHT, d]),
	}
}

/// How high the hips are over the pin, metres at scale 1 (src/proxy-figure-shape.js proxyHipLift).
pub fn hip_lift(posture: Posture) -> f64 {
	match posture {
		Posture::Sit => 0.0,
		Posture::Lie => BOX_DEPTH / 2.0,
		Posture::Stand => BOX_HEIGHT - BOX_SIT_HEIGHT,
	}
}

fn smooth(u: f64) -> f64 {
	if u <= 0.0 {
		0.0
	} else if u >= 1.0 {
		1.0
	} else {
		u * u * (3.0 - 2.0 * u)
	}
}

/// From one heading to another the short way round, degrees (src/root-path.js turn).
fn turn(from: f64, to: f64, u: f64) -> f64 {
	if u >= 1.0 {
		to
	} else if u <= 0.0 {
		from
	} else {
		from + ((((to - from) % 360.0) + 540.0) % 360.0 - 180.0) * u
	}
}

#[derive(Clone, Copy, Debug)]
struct Resolved {
	frame: f64,
	x: f64,
	z: f64,
	travel: f64,
	heading: f64,
	posture: Posture,
	y: f64,
}

fn sample_leg(from: &Resolved, to: &Resolved, frame: f64, scale: f64) -> Placement {
	let frames = to.frame - from.frame;
	let moving = to.x - from.x != 0.0 || to.z - from.z != 0.0;
	let weight = if frames > 0.0 { ((frame - from.frame) / frames).max(0.0).min(1.0) } else { 1.0 };
	let span = (PIN_TRANSITION_SECONDS * FPS).min(frames.max(0.0));
	let (left, since) = (to.frame - frame, frame - from.frame);
	let heading = if moving {
		let turn_span = span.min(frames / 2.0);
		if turn_span > 0.0 && left < turn_span {
			turn(to.travel, to.heading, smooth(1.0 - left / turn_span))
		} else {
			turn(from.heading, to.travel, if turn_span > 0.0 { smooth(since / turn_span) } else { 1.0 })
		}
	} else {
		turn(from.heading, to.heading, if span > 0.0 { smooth(1.0 - left / span) } else { 1.0 })
	};
	let (posture, y);
	if moving && to.posture == from.posture {
		posture = to.posture;
		y = from.y + (to.y - from.y) * weight;
	} else {
		let u = if span > 0.0 { (1.0 - left / span).max(0.0).min(1.0) } else { 1.0 };
		posture = if u >= 0.5 { to.posture } else { from.posture };
		let hips = |a: &Resolved| a.y + hip_lift(a.posture) * scale;
		y = hips(from) + (hips(to) - hips(from)) * smooth(u) - hip_lift(posture) * scale;
	}
	Placement { x: from.x + (to.x - from.x) * weight, z: from.z + (to.z - from.z) * weight, heading, posture, y }
}

/// The person's scale as the Studio reads it: a positive number, else 1.
pub fn scale_of(c: &CharacterRecord) -> f64 {
	if c.scale.is_finite() && c.scale > 0.0 {
		c.scale
	} else {
		1.0
	}
}

/// src/root-path.js sampleRootPath (24 fps) for any cast row with pins; the row's own spot without pins. The model
/// is not checked here (placement_at in lib.rs refuses a row that is no box person).
pub fn root_path(c: &CharacterRecord, frame: f64) -> Placement {
	let start = Resolved { frame: 0.0, x: c.x, z: c.z, travel: c.rot, heading: c.rot, posture: c.posture, y: c.y };
	if c.waypoints.is_empty() || frame <= 0.0 {
		return Placement { x: c.x, y: c.y, z: c.z, heading: c.rot, posture: c.posture };
	}
	let scale = scale_of(c);
	let mut previous = start;
	for pin in &c.waypoints {
		let (dx, dz) = (pin.x - previous.x, pin.z - previous.z);
		let travel = if dx != 0.0 || dz != 0.0 { math::atan2(dx, dz) * 180.0 / math::PI } else { previous.heading };
		let resolved = Resolved { frame: pin.frame, x: pin.x, z: pin.z, travel, heading: pin.heading.unwrap_or(travel), posture: pin.posture.unwrap_or(previous.posture), y: pin.y.unwrap_or(previous.y) };
		if frame <= pin.frame {
			return sample_leg(&previous, &resolved, frame, scale);
		}
		previous = resolved;
	}
	Placement { x: previous.x, y: previous.y, z: previous.z, heading: previous.heading, posture: previous.posture }
}

/// A local point of the person's box frame in the world at a placement: x to its right, +z the way it faces.
pub fn person_world(place: &Placement, scale: f64, local: V3) -> V3 {
	let yaw = place.heading * math::PI / 180.0;
	let (s, c) = (math::sin(yaw), math::cos(yaw));
	let (sx, sy, sz) = (local[0] * scale, local[1] * scale, local[2] * scale);
	[place.x + sx * c + sz * s, place.y + sy, place.z - sx * s + sz * c]
}

/// The person's box at a placement as a solid.
pub fn person_solid(place: &Placement, scale: f64) -> Option<SolidBox> {
	let (min, max) = person_box(place.posture);
	let mid = geom::scale(geom::add(min, max), 0.5);
	let center = person_world(place, scale, mid);
	let axis = |k: usize| {
		let mut e = mid;
		e[k] = max[k];
		geom::sub(person_world(place, scale, e), center)
	};
	let (ax, ay, az) = (axis(0), axis(1), axis(2));
	SolidBox::new(center, [[ax[0], ay[0], az[0]], [ax[1], ay[1], az[1]], [ax[2], ay[2], az[2]]])
}

/// The world axis-aligned box of the person at a placement (src/character-kind.js proxyFigureBounds).
pub fn bounds_at(place: &Placement, scale: f64) -> Aabb {
	let (b0, b1) = person_box(place.posture);
	let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for lx in [b0[0], b1[0]] {
		for ly in [b0[1], b1[1]] {
			for lz in [b0[2], b1[2]] {
				let w = person_world(place, scale, [lx, ly, lz]);
				for k in 0..3 {
					min[k] = min[k].min(w[k]);
					max[k] = max[k].max(w[k]);
				}
			}
		}
	}
	Aabb { min, max }
}

/// The step between two core points, metres (src/character-kind.js CORE_STEP_M).
const CORE_STEP_M: f64 = 0.1;

/// The box as lines of points along its longest side with a radius each (src/character-kind.js proxyFigureCore):
/// (points, radii), in world metres.
pub fn core_points(place: &Placement, scale: f64) -> (Vec<V3>, Vec<f64>) {
	let (min, max) = person_box(place.posture);
	let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
	let mid = [(max[0] + min[0]) / 2.0, (max[1] + min[1]) / 2.0, (max[2] + min[2]) / 2.0];
	let mut order = [0usize, 1, 2];
	order.sort_by(|a, b| size[*b].partial_cmp(&size[*a]).unwrap_or(std::cmp::Ordering::Equal));
	let (long, across, thin) = (order[0], order[1], order[2]);
	let r = size[thin] / 2.0;
	let count = (math::ceil((size[across] - 2.0 * r) / (2.0 * r)) + 1.0).max(1.0) as usize;
	let (mut points, mut radii) = (Vec::new(), Vec::new());
	for j in 0..count {
		let (mut a, mut b) = (mid, mid);
		let off = if count == 1 { 0.0 } else { -size[across] / 2.0 + r + (j as f64 * (size[across] - 2.0 * r)) / (count as f64 - 1.0) };
		a[long] = min[long] + r;
		b[long] = max[long] - r;
		a[across] += off;
		b[across] += off;
		let steps = math::ceil(geom::hypot3(b[0] - a[0], b[1] - a[1], b[2] - a[2]) / CORE_STEP_M).max(1.0) as usize;
		for i in 0..=steps {
			let p = [a[0] + (i as f64 / steps as f64) * (b[0] - a[0]), a[1] + (i as f64 / steps as f64) * (b[1] - a[1]), a[2] + (i as f64 / steps as f64) * (b[2] - a[2])];
			points.push(person_world(place, scale, p));
			radii.push(r * scale);
		}
	}
	(points, radii)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::model::Waypoint;

	fn person(waypoints: Vec<Waypoint>) -> CharacterRecord {
		CharacterRecord { id: "c".into(), model: "proxy-figure".into(), posture: Posture::Stand, x: 0.0, y: 0.0, z: 0.0, rot: 0.0, hidden: false, parent: None, tint: None, scale: 1.0, look: None, waypoints, has_placement_keys: false, has_take: false }
	}

	#[test]
	fn a_walk_faces_its_way_and_sits_at_the_pin() {
		let pin = Waypoint { id: "w".into(), frame: 48.0, x: 2.0, z: 0.0, heading: Some(180.0), posture: Some(Posture::Sit), y: Some(0.45) };
		let c = person(vec![pin]);
		let mid = root_path(&c, 24.0);
		assert_eq!(mid.heading, 90.0);
		assert_eq!(mid.posture, Posture::Stand);
		let end = root_path(&c, 48.0);
		assert_eq!((end.x, end.y, end.heading, end.posture), (2.0, 0.45, 180.0, Posture::Sit));
		let after = root_path(&c, 100.0);
		assert_eq!((after.x, after.y), (2.0, 0.45));
	}

	#[test]
	fn the_core_of_a_standing_box() {
		let place = Placement { x: 0.0, y: 0.0, z: 0.0, heading: 0.0, posture: Posture::Stand };
		let (points, radii) = core_points(&place, 1.0);
		// three lines along the height, 15 steps each (1.48 m / 0.1 m), 16 points each
		assert_eq!(points.len(), 48);
		assert!(radii.iter().all(|r| (*r - 0.11).abs() < 1e-12));
	}
}
