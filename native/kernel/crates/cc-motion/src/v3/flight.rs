//! src/motion3/flight.js: a fall that leaves with a velocity: a thrown thing. fall.v is the velocity its root leaves
//! with, m/s, or "hand" on a carry: the velocity the hand gives it at the release, its pose a frame after minus a frame
//! before, x fps. It flies on a parabola and lands on the first surface its path comes down onto: the highest top whose
//! point under the path at that height lies on that body (closed form per top, no stepping).
use crate::v3::compiler::math::{add, scale, sub, M3, V as V3};
use crate::v3::jsv::{self, vec_n};
use cc_doc::Value;

/// A rigid pose { pos, R }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
	pub pos: V3,
	pub r: M3,
}

/// Where a body comes down: the support's id (None: the floor), its top height and the body's height h above its root.
#[derive(Clone, Debug, PartialEq)]
pub struct Landing {
	pub support: Option<String>,
	pub top: f64,
	pub h: f64,
}

const ZERO: V3 = [0.0, 0.0, 0.0];

/// The velocity fall leaves with from root pose `start` (`before`: its pose a frame earlier, a hand's release), m/s.
pub fn fall_velocity(fall: Option<&Value>, start: &Pose, before: Option<&Pose>, fps: f64) -> V3 {
	let v = fall.and_then(|f| f.get("v"));
	if let Some(Value::Arr(_)) = v {
		// the JS hands the array on as it is; a fall's v is three numbers (validated)
		return vec_n::<3>(v).unwrap_or([f64::NAN; 3]);
	}
	if let (Some(Value::Str(h)), Some(before)) = (v, before) {
		if h == "hand" {
			return scale(sub(start.pos, before.pos), fps);
		}
	}
	ZERO
}

pub fn moves(v0: V3) -> bool {
	v0.iter().any(|v| *v != 0.0)
}

/// Seconds until a point h m above its landing, leaving upward at vy m/s, comes down to it (G m/s^2).
pub fn flight_time(h: f64, vy: f64, g: f64) -> f64 {
	(vy + cc_doc::math::sqrt(vy * vy + 2.0 * g * jsv::max(0.0, h))) / g
}

/// The x/z drift of a flight t s in (at most tl s, where it lands).
pub fn drift(v0: V3, t: f64, tl: f64) -> V3 {
	let u = jsv::min(t, tl);
	[v0[0] * u, 0.0, v0[2] * u]
}

/// landingOf (free-motion) for a fall from `start` leaving at v0: the landing under where it comes down. `land` is
/// landingOf(spec, scene, id, pose, onto), `tops` the heights of the bodies it may come down on, G gravity. Each top
/// from the highest down: the drift to that height, and the support there kept when it is that top (else the next
/// lower; the floor last).
pub fn landing_with(land: &dyn Fn(&Pose) -> Landing, start: &Pose, v0: V3, g: f64, tops: &[f64]) -> Landing {
	let here = land(start);
	let low = here.top + here.h;
	let at = |top: f64| Pose { pos: add(start.pos, drift(v0, flight_time(low - top, v0[1], g), f64::INFINITY)), r: start.r };
	let mut uniq: Vec<f64> = Vec::new();
	for &t in tops {
		if !uniq.iter().any(|u| *u == t || (u.is_nan() && t.is_nan())) {
			uniq.push(t);
		}
	}
	let mut below: Vec<f64> = uniq.into_iter().filter(|t| *t <= low).collect();
	below.sort_by(|a, b| jsv::order(b - a));
	for top in below {
		let there = land(&at(top));
		if (there.top - top).abs() < 1e-9 {
			return there;
		}
	}
	land(&at(0.0))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::compiler::math::i3;

	#[test]
	fn flights_as_the_js() {
		// node: flightTime(1, 0, 9.81) === 0.45152364098573080
		assert!((flight_time(1.0, 0.0, 9.81) - 0.4515236409857309).abs() < 1e-15);
		assert_eq!(drift([1.0, 2.0, 3.0], 2.0, 1.0), [1.0, 0.0, 3.0]);
		let start = Pose { pos: [0.0, 1.0, 0.0], r: i3() };
		// a table top at 0.5 under x in [0.5, 2]; the floor elsewhere
		let land = |p: &Pose| if p.pos[0] >= 0.5 && p.pos[0] <= 2.0 { Landing { support: Some("table".into()), top: 0.5, h: 0.1 } } else { Landing { support: None, top: 0.0, h: 0.1 } };
		let here = |p: &Pose| if p.pos[0] == 0.0 { Landing { support: None, top: 0.9, h: 0.1 } } else { land(p) };
		let l = landing_with(&here, &start, [2.0, 0.0, 0.0], 9.81, &[0.5, 0.5]);
		assert_eq!(l.support.as_deref(), Some("table"));
		assert_eq!(fall_velocity(None, &start, None, 24.0), ZERO);
	}
}
