//! Port of `src/motion3/settle.js` (141 lines). How a falling object (C17, free-motion.js) comes to rest. It falls with
//! its centre on a parabola, turning at the spin it was let go with, and lands on its lowest point. Then it rolls about
//! what touches the support: landing on an edge or a corner it rocks back onto the face nearest down, or falls over onto
//! the face it leans to when it leans past that edge; then it goes over an edge onto a lower face while the landing has
//! the energy (a share TIP of the drop), or at once from a precarious face. It only rolls onto a face that lowers its
//! centre by at least LOWER of its height. Every step is a rotation about a pivot on the support, paced by gravity:
//! closed form and deterministic. `g` is free-motion.js G and `flight_time` flight.js flightTime (the lanes').
use super::edit_lanes::{Body, Lanes};
use crate::math::{acos, atan2, sqrt, PI};
use cc_pose::m::motion3_compiler_math::r3::{add, apply, axis_rot, clamp, cross, dot, len, mul, norm, scale, sub, M3, V};

/// The share of the drop height a landing spends tipping the object over an edge.
pub const TIP: f64 = 0.3;
const LOWER: f64 = 0.2;
const FLAT: f64 = 0.5;
const PRECARIOUS: f64 = 15.0;
const MIN_SPIN: f64 = 1.0;
const MAX_SPIN: f64 = 6.0 * PI;
const MAX_STEPS: usize = 3;
const DOWN: V = [0.0, -1.0, 0.0];
const AXES: [V; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
fn deg(r: f64) -> f64 {
	(r * 180.0) / PI
}

/// The shape of part boxes: { com, lo, hi } (the box around the corners, the volume-weighted centre).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
	pub com: V,
	pub lo: V,
	pub hi: V,
}

pub use super::edit_lanes::Pose;

/// `shapeOf(boxes)`: the shape of part boxes given in the root frame; None without volume.
pub fn shape_of(boxes: &[Body]) -> Option<Shape> {
	let solid: Vec<&Body> = boxes.iter().filter(|b| b.half[0] * b.half[1] * b.half[2] > 1e-12).collect();
	if solid.is_empty() {
		return None;
	}
	let (mut vol, mut c) = (0.0, [0.0; 3]);
	let mut corners = Vec::new();
	for b in solid {
		let v = b.half[0] * b.half[1] * b.half[2];
		vol += v;
		c = add(c, scale(add(b.pos, apply(&b.r, [0.0, b.half[1], 0.0])), v));
		for x in [-1.0, 1.0] {
			for y in [0.0, 2.0] {
				for z in [-1.0, 1.0] {
					corners.push(add(b.pos, apply(&b.r, [x * b.half[0], y * b.half[1], z * b.half[2]])));
				}
			}
		}
	}
	let col = |i: usize| corners.iter().map(|p| p[i]).collect::<Vec<_>>();
	Some(Shape { com: scale(c, 1.0 / vol), lo: [0, 1, 2].map(|i| crate::math::min_of(&col(i))), hi: [0, 1, 2].map(|i| crate::math::max_of(&col(i))) })
}

fn box_corners(s: &Shape) -> [V; 8] {
	[0usize, 1, 2, 3, 4, 5, 6, 7].map(|i| [if i & 1 != 0 { s.hi[0] } else { s.lo[0] }, if i & 2 != 0 { s.hi[1] } else { s.lo[1] }, if i & 4 != 0 { s.hi[2] } else { s.lo[2] }])
}
fn world(pose: &Pose, p: V) -> V {
	add(pose.pos, apply(&pose.r, p))
}
fn lowest(s: &Shape, pose: &Pose) -> f64 {
	crate::math::min_of(&box_corners(s).map(|p| world(pose, p)[1]))
}
/// The pose moved up or down so its lowest corner sits on the support top.
fn snap(s: &Shape, pose: &Pose, top: f64) -> Pose {
	Pose { pos: [pose.pos[0], pose.pos[1] + top - lowest(s, pose), pose.pos[2]], r: pose.r }
}
fn about(pose: &Pose, pivot: V, q: &M3) -> Pose {
	Pose { pos: add(pivot, apply(q, sub(pose.pos, pivot))), r: mul(q, &pose.r) }
}
/// The face whose outward normal points most nearly down.
fn down_face(r: &M3) -> usize {
	(0..6).fold(0, |best, k| if dot(apply(r, AXES[k]), DOWN) > dot(apply(r, AXES[best]), DOWN) { k } else { best })
}
fn face_plane(s: &Shape, k: usize) -> f64 {
	let a = k >> 1;
	if AXES[k][a] > 0.0 {
		s.hi[a]
	} else {
		s.lo[a]
	}
}
fn height_on(s: &Shape, k: usize) -> f64 {
	(face_plane(s, k) - s.com[k >> 1]).abs()
}

/// `spinOf(Ra, Rb, fps)`: the spin (rad/s, world axis times rate) that takes rotation Ra to Rb in one frame; capped at
/// MAX_SPIN, none under MIN_SPIN (a hand's jitter).
pub fn spin_of(ra: &M3, rb: &M3, fps: f64) -> V {
	let d = mul(rb, &[[ra[0][0], ra[1][0], ra[2][0]], [ra[0][1], ra[1][1], ra[2][1]], [ra[0][2], ra[1][2], ra[2][2]]]);
	let a = acos(clamp((d[0][0] + d[1][1] + d[2][2] - 1.0) / 2.0, -1.0, 1.0));
	if a * fps < MIN_SPIN {
		return [0.0; 3];
	}
	let axis = norm([d[2][1] - d[1][2], d[0][2] - d[2][0], d[1][0] - d[0][1]]);
	let rate = crate::math::min(MAX_SPIN, a * fps);
	if len(axis) > 0.0 {
		scale(axis, rate)
	} else {
		[0.0; 3]
	}
}

/// `airPath`'s answer: the time to land (s) and the pose at t.
pub struct AirPath {
	pub tl: f64,
	s: Shape,
	start: Pose,
	spin: V,
	v0: V,
	g: f64,
}

impl AirPath {
	pub fn at(&self, t: f64) -> Pose {
		let rate = len(self.spin);
		let still = !self.v0.iter().any(|v| *v != 0.0);
		let r = if rate > 0.0 { mul(&axis_rot(self.spin, deg(rate * t)), &self.start.r) } else { self.start.r };
		let com0 = world(&self.start, self.s.com);
		let fall = if still { [0.0, -0.5 * self.g * t * t, 0.0] } else { [self.v0[0] * t, self.v0[1] * t - 0.5 * self.g * t * t, self.v0[2] * t] };
		Pose { pos: sub(add(com0, fall), apply(&r, self.s.com)), r }
	}
}

/// `airPath(s, start, spin, top, fps, v0)`: the fall through the air from `start` onto the support top, the centre on
/// a parabola, turning at `spin`, leaving at v0 m/s (zero: straight down).
pub fn air_path<L: Lanes>(l: &L, s: &Shape, start: &Pose, spin: V, top: f64, fps: f64, v0: V) -> AirPath {
	let g = l.free_g();
	let rate = len(spin);
	let still = !v0.iter().any(|v| *v != 0.0);
	let mut path = AirPath { tl: 0.0, s: *s, start: *start, spin, v0, g };
	let h = crate::math::max(0.0, lowest(s, start) - top);
	if rate == 0.0 {
		path.tl = if still { sqrt((2.0 * h) / g) } else { l.flight_time(h, v0[1], g) };
		return path;
	}
	// spinning: the first sub-frame step whose lowest corner reaches the top, then halved down to the touch
	let dt = 1.0 / (fps * 8.0);
	let span = len(sub(s.hi, s.lo));
	let cap = (if still { sqrt((2.0 * (h + span)) / g) } else { l.flight_time(h + span, v0[1], g) }) + dt;
	let (mut a, mut b) = (0.0, dt);
	while b < cap && lowest(s, &path.at(b)) > top {
		a = b;
		b += dt;
	}
	let mut i = 0;
	while i < 24 && b - a > 1e-7 {
		let m = (a + b) / 2.0;
		if lowest(s, &path.at(m)) > top {
			a = m;
		} else {
			b = m;
		}
		i += 1;
	}
	path.tl = b;
	path
}

/// A step's duration (s): gravity-paced by the centre's height and the angle it rolls through.
fn step_time(height: f64, angle: f64, g: f64) -> f64 {
	0.12 + 0.9 * sqrt(crate::math::max(height, 1e-4) / g) * sqrt(angle / 90.0)
}

/// One roll: { from, pivot, axis, angle, time }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
	pub from: Pose,
	pub pivot: V,
	pub axis: V,
	pub angle: f64,
	pub time: f64,
}

/// `settlePath`'s answer: { steps, rest, time }.
#[derive(Clone, Debug, PartialEq)]
pub struct SettlePath {
	pub steps: Vec<Step>,
	pub rest: Pose,
	pub time: f64,
}

/// `settlePath(s, impact, top, energy, lean)`: from the pose it lands in, how it rolls to rest on the support top with
/// `energy` (m of drop) to tip over edges. `lean` (horizontal) is the way a spin tips it.
pub fn settle_path<L: Lanes>(l: &L, s: &Shape, impact: &Pose, top: f64, energy: f64, lean: V) -> SettlePath {
	let g = l.free_g();
	let mut steps = Vec::new();
	let mut pose = snap(s, impact, top);
	let mut time = 0.0;
	let mut push = |pose: &mut Pose, pivot: V, axis: V, angle: f64| {
		let height = world(pose, s.com)[1] - top;
		let t = step_time(height, angle, g);
		steps.push(Step { from: *pose, pivot, axis, angle, time: t });
		*pose = snap(s, &about(pose, pivot, &axis_rot(axis, angle)), top);
		time += t;
	};
	let mut k = down_face(&pose.r);
	let tilt_of = |pose: &Pose, j: usize| deg(acos(clamp(dot(apply(&pose.r, AXES[j]), DOWN), -1.0, 1.0)));
	let tilt = tilt_of(&pose, k);
	if tilt > FLAT {
		let init = if k == 0 || k == 1 { 2 } else { 0 };
		let side = (0..6).filter(|j| j >> 1 != k >> 1).fold(init, |a, j| if tilt_of(&pose, j) < tilt_of(&pose, a) { j } else { a });
		if tilt > deg(atan2(height_on(s, side), height_on(s, k))) {
			k = side;
		}
		let touching: Vec<V> = box_corners(s).iter().map(|p| world(&pose, *p)).filter(|p| p[1] <= top + 1e-4).collect();
		let n = apply(&pose.r, AXES[k]);
		let pivot = scale(touching.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / touching.len() as f64);
		let angle = tilt_of(&pose, k);
		push(&mut pose, pivot, norm(cross(n, DOWN)), angle);
	}
	let mut left = if tilt > FLAT || len(lean) > 0.0 { energy } else { 0.0 };
	for _ in 0..MAX_STEPS {
		let com = world(&pose, s.com);
		let ck = com[1] - top;
		let mut best: Option<(usize, V, V, f64, f64)> = None;
		for j in 0..6 {
			if j >> 1 == k >> 1 {
				continue;
			}
			let out = apply(&pose.r, AXES[j]);
			let local = [0, 1, 2].map(|a| if AXES[j][a] != 0.0 { face_plane(s, j) } else if a == k >> 1 { face_plane(s, k) } else { s.com[a] });
			let edge = world(&pose, local);
			let w = -dot(sub(com, edge), out);
			let cj = height_on(s, j);
			if !(w < 0.0 || cj < ck * (1.0 - LOWER)) {
				continue;
			}
			let cost = if w < 0.0 || deg(atan2(w, ck)) < PRECARIOUS { 0.0 } else { crate::math::hypot2(ck, w) - ck };
			let side = dot(out, lean);
			if best.is_none_or(|b| cost < b.3 - 1e-9 || ((cost - b.3).abs() <= 1e-9 && side > b.4)) {
				best = Some((j, out, edge, cost, side));
			}
		}
		let Some((j, out, edge, cost, _)) = best else { break };
		if cost > left {
			break;
		}
		left -= cost;
		let touching: Vec<V> = box_corners(s).iter().map(|p| world(&pose, *p)).filter(|p| p[1] <= top + 1e-4 && dot(sub(*p, edge), out) >= -1e-4).collect();
		let pivot = if touching.is_empty() { [edge[0], top, edge[2]] } else { scale(touching.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / touching.len() as f64) };
		push(&mut pose, pivot, norm(cross(out, DOWN)), 90.0);
		k = j;
	}
	SettlePath { steps, rest: pose, time }
}

/// `settledAt(path, u)`: the pose `u` seconds after it landed: each step rolls about its pivot, accelerating like a fall.
pub fn settled_at(path: &SettlePath, u: f64) -> Pose {
	let mut t = u;
	for st in &path.steps {
		if t < st.time {
			let s = t / st.time;
			return about(&st.from, st.pivot, &axis_rot(st.axis, st.angle * s * s));
		}
		t -= st.time;
	}
	path.rest
}

/// `spinEnergy(s, spin)`: the energy (m of drop) a spin adds: its kinetic energy over m g, for the box's radius of
/// gyration about its centre.
pub fn spin_energy<L: Lanes>(l: &L, s: &Shape, spin: V) -> f64 {
	let d = sub(s.hi, s.lo);
	(len(spin).powi(2) * (d[0].powi(2) + d[1].powi(2) + d[2].powi(2))) / (24.0 * l.free_g())
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::edit_lanes::tests::Fake;
	const I: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

	#[test]
	fn a_flat_box_stays_flat() {
		let l = Fake::default();
		let s = shape_of(&[Body::new([0.0, 0.0, 0.0], I, [0.1, 0.05, 0.1])]).unwrap();
		assert_eq!(s.com, [0.0, 0.05, 0.0]);
		assert_eq!((s.lo, s.hi), ([-0.1, 0.0, -0.1], [0.1, 0.1, 0.1]));
		let p = settle_path(&l, &s, &Pose { pos: [0.0, 0.5, 0.0], r: I }, 0.0, 0.3, [0.0; 3]);
		assert!(p.steps.is_empty());
		assert_eq!(p.rest.pos, [0.0, 0.0, 0.0]);
		let air = air_path(&l, &s, &Pose { pos: [0.0, 1.0, 0.0], r: I }, [0.0; 3], 0.0, 24.0, [0.0; 3]);
		assert!((air.tl - sqrt(2.0 / 9.8)).abs() < 1e-12);
		assert!((air.at(air.tl).pos[1]).abs() < 1e-12);
	}

	#[test]
	fn a_standing_board_falls_flat() {
		let l = Fake::default();
		// a phone on its edge: tall and thin, leaning a little to +x
		let s = shape_of(&[Body::new([0.0, 0.0, 0.0], I, [0.01, 0.08, 0.04])]).unwrap();
		let lean = axis_rot([0.0, 0.0, 1.0], -5.0);
		let p = settle_path(&l, &s, &Pose { pos: [0.0, 0.0, 0.0], r: lean }, 0.0, 0.3 * 0.5, [0.0; 3]);
		assert!(!p.steps.is_empty());
		// at rest its long axis lies flat
		let up = apply(&p.rest.r, [0.0, 1.0, 0.0]);
		assert!(up[1].abs() < 1e-6);
		assert_eq!(settled_at(&p, 1e9), p.rest);
		assert_eq!(spin_of(&I, &I, 24.0), [0.0; 3]);
	}
}
