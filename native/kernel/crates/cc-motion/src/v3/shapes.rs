//! Port of `src/motion3/shapes.js` (70 lines). The shape of a motion-scene entry to a hand (#816): a sphere and a
//! cylinder are round, not the box they sit in. Derived from what every entry carries (renderer, half: scene.rs).
//!   sphere    renderer "sphere" whose three halves agree within EVEN: r = their mean (an uneven one: its box)
//!   cylinder  renderer "cylinder": its axis along the entry's local +Y, r the smaller cross half, h = 2 half[1]
//!   box       anything else: the oriented box on the base pivot (qa/geometry.js sdBox)
//! An entry's pos is its base pivot (the bottom centre); its centre is pos + R [0, half[1], 0].
use super::edit_lanes::{Body, Lanes};
use cc_pose::m::motion3_compiler_math::r3::{add, apply, len, scale, sub, t, V};

const EVEN: f64 = 0.05;

/// A motion-scene entry as a hand sees it: its renderer and box.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
	pub renderer: String,
	pub body: Body,
}

impl Entry {
	/// A motion-scene entry (scene.rs: { renderer, pos, R, half, ... }) as the hand reads it.
	pub fn from_value(v: &cc_doc::json::Value) -> Entry {
		Entry { renderer: super::edit_vals::text(super::edit_vals::get(v, "renderer")), body: Body::from_value(v) }
	}
}

/// `shapeOf(entry)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
	Sphere { r: f64 },
	Cylinder { r: f64, h: f64 },
	Box,
}

pub fn shape_of(e: &Entry) -> Shape {
	if !e.body.has_half {
		return Shape::Box;
	}
	let h = e.body.half;
	if e.renderer == "sphere" {
		let r = (h[0] + h[1] + h[2]) / 3.0;
		return if crate::math::max_of(&h) - crate::math::min_of(&h) <= EVEN * r { Shape::Sphere { r } } else { Shape::Box };
	}
	if e.renderer == "cylinder" {
		return Shape::Cylinder { r: crate::math::min(h[0], h[2]), h: 2.0 * h[1] };
	}
	Shape::Box
}

fn local(e: &Entry, p: V) -> V {
	let mut q = apply(&t(&e.body.r), sub(p, e.body.pos));
	q[1] -= e.body.half[1];
	q
}
fn centre(e: &Entry) -> V {
	add(e.body.pos, apply(&e.body.r, [0.0, e.body.half[1], 0.0]))
}

/// `signedDistance(entry, p)`: m from p to the entry's shape, negative inside.
pub fn signed_distance<L: Lanes>(l: &L, e: &Entry, p: V) -> f64 {
	match shape_of(e) {
		Shape::Sphere { r } => len(sub(p, centre(e))) - r,
		Shape::Cylinder { r, h } => {
			let q = local(e, p);
			let radial = crate::math::hypot2(q[0], q[2]) - r;
			let axial = q[1].abs() - h / 2.0;
			crate::math::hypot2(crate::math::max(radial, 0.0), crate::math::max(axial, 0.0)) + crate::math::min(crate::math::max(radial, axial), 0.0)
		}
		Shape::Box => l.sd_box(p, &e.body),
	}
}

/// `normalAt(entry, p)`: the outward unit normal of the entry's shape at p (the nearest surface's from inside).
pub fn normal_at<L: Lanes>(l: &L, e: &Entry, p: V) -> V {
	match shape_of(e) {
		Shape::Sphere { .. } => {
			let d = sub(p, centre(e));
			let ln = len(d);
			if ln > 1e-12 {
				scale(d, 1.0 / ln)
			} else {
				apply(&e.body.r, [0.0, 1.0, 0.0])
			}
		}
		Shape::Cylinder { r, h } => {
			let q = local(e, p);
			let rq = crate::math::hypot2(q[0], q[2]);
			let radial = rq - r;
			let axial = q[1].abs() - h / 2.0;
			let out = if rq > 1e-12 { [q[0] / rq, 0.0, q[2] / rq] } else { [1.0, 0.0, 0.0] };
			let sg = crate::math::sign(q[1]);
			let cap = [0.0, if sg == 0.0 || sg.is_nan() { 1.0 } else { sg }, 0.0];
			let n = if radial <= 0.0 && axial <= 0.0 {
				if radial > axial {
					out
				} else {
					cap
				}
			} else {
				add(scale(out, crate::math::max(radial, 0.0)), scale(cap, crate::math::max(axial, 0.0)))
			};
			let ln = len(n);
			apply(&e.body.r, if ln > 1e-12 { scale(n, 1.0 / ln) } else { out })
		}
		Shape::Box => l.box_normal(p, &e.body),
	}
}

/// `closestPoint(entry, p)`.
pub fn closest_point<L: Lanes>(l: &L, e: &Entry, p: V) -> V {
	sub(p, scale(normal_at(l, e, p), signed_distance(l, e, p)))
}

/// `capsuleDepth(entry, a, b, radius)`: how far a capsule (segment a-b, `radius` m) goes into the entry's shape:
/// positive the depth of its skin inside, negative the gap. Sampled on the segment as the QA capsules are (segPoints).
pub fn capsule_depth<L: Lanes>(l: &L, e: &Entry, a: V, b: V, radius: f64) -> f64 {
	let mut depth = f64::NEG_INFINITY;
	for p in l.seg_points(a, b) {
		depth = crate::math::max(depth, radius - signed_distance(l, e, p));
	}
	depth
}

#[cfg(test)]
mod tests {
	use super::*;
	const I: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

	fn entry(renderer: &str, half: V) -> Entry {
		Entry { renderer: renderer.into(), body: Body::new([0.0, 0.0, 0.0], I, half) }
	}

	#[test]
	fn shapes_read_from_renderer_and_halves() {
		// (0.1 + 0.1 + 0.1) / 3, as the JS has it
		assert_eq!(shape_of(&entry("sphere", [0.1, 0.1, 0.1])), Shape::Sphere { r: 0.10000000000000002 });
		assert_eq!(shape_of(&entry("sphere", [0.1, 0.2, 0.1])), Shape::Box);
		assert_eq!(shape_of(&entry("cylinder", [0.1, 0.3, 0.05])), Shape::Cylinder { r: 0.05, h: 0.6 });
		assert_eq!(shape_of(&entry("box", [0.1, 0.3, 0.05])), Shape::Box);
	}

	#[test]
	fn round_distances() {
		let l = super::super::edit_lanes::tests::Fake::default();
		let ball = entry("sphere", [0.1, 0.1, 0.1]);
		assert!((signed_distance(&l, &ball, [0.0, 0.1, 0.3]) - 0.2).abs() < 1e-12);
		assert_eq!(normal_at(&l, &ball, [0.0, 0.1, 0.3]), [0.0, 0.0, 1.0]);
		let can = entry("cylinder", [0.05, 0.1, 0.05]);
		assert!((signed_distance(&l, &can, [0.15, 0.1, 0.0]) - 0.1).abs() < 1e-12);
		assert!((signed_distance(&l, &can, [0.0, 0.1, 0.0]) + 0.05).abs() < 1e-12);
		assert_eq!(normal_at(&l, &can, [0.0, 0.3, 0.0]), [0.0, 1.0, 0.0]);
		let c = closest_point(&l, &ball, [0.0, 0.1, 0.3]);
		assert!((c[2] - 0.1).abs() < 1e-12);
	}
}
