//! qa/ground.js: the ground under a foot: the floor (y 0) or the top of a scene obstacle the sole stands on. Every
//! ground measurement reads sole heights from here (QA's air runs, FLOAT and balance, SLIDE, the timeline's planted
//! runs, the fixes that keep to QA's planted definition). The obstacles are out.objectsAt(i): carried and follow
//! objects are not ground, a hinge is at its turned pose.
use super::geometry::{sole_points, Sole};
use super::host::*;
use crate::math as jm;

/// A top up to this far (m) above a sole point is still the ground under it: a sole sunk into a top stands on it.
const SINK: f64 = 0.05;

/// An obstacle box with what the vertical-line test needs.
struct Prepared {
	rt: M3,
	c: V3,
	half: V3,
	up: V3,
	r: f64,
}

/// The obstacle boxes of one frame's map.
fn boxes_of(objs: &[(String, ObjBox)]) -> Vec<Prepared> {
	objs.iter()
		.filter(|(_, b)| b.half.is_some() && !b.ignore)
		.map(|(_, b)| {
			let half = b.h();
			let c = [b.pos[0] + b.r[0][1] * half[1], b.pos[1] + b.r[1][1] * half[1], b.pos[2] + b.r[2][1] * half[1]];
			Prepared { rt: t(&b.r), c, half, up: [b.r[1][0], b.r[1][1], b.r[1][2]], r: len(half) }
		})
		.collect()
}

/// Height of the box's top on the vertical line through p (any rotation), or None when the line misses it.
fn top_over(b: &Prepared, p: V3) -> Option<f64> {
	if jm::hypot2(p[0] - b.c[0], p[2] - b.c[2]) > b.r {
		return None;
	}
	let q = apply(&b.rt, sub(p, b.c));
	let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
	for k in 0..3 {
		let (d, h) = (b.up[k], b.half[k]);
		if d.abs() < 1e-9 {
			if q[k].abs() > h {
				return None;
			}
			continue;
		}
		let t1 = (-h - q[k]) / d;
		let t2 = (h - q[k]) / d;
		lo = jm::max(lo, jm::min(t1, t2));
		hi = jm::min(hi, jm::max(t1, t2));
	}
	if lo <= hi {
		Some(p[1] + hi)
	} else {
		None
	}
}

fn ground_over(list: &[Prepared], p: V3) -> f64 {
	let mut g = 0.0;
	for b in list {
		if let Some(top) = top_over(b, p) {
			if top <= p[1] + SINK && top > g {
				g = top;
			}
		}
	}
	g
}

/// World height of the ground under point p at frame index i of out.
pub fn ground_y(out: &dyn Out, i: usize, p: V3) -> f64 {
	ground_over(&boxes_of(&out.objects_at(i)), p)
}

/// solePoints of frame index i with y the height above the ground under each point (x, z are world), and the ground
/// heights those were measured from (heel, ball, tip).
#[derive(Clone, Copy, Debug)]
pub struct GroundSole {
	pub sole: Sole,
	/// heel, ball, tip.
	pub ground: [f64; 3],
}

impl GroundSole {
	pub fn get(&self, key: &str) -> V3 {
		self.sole.get(key)
	}
	pub fn ground_of(&self, key: &str) -> f64 {
		self.ground[KEYS.iter().position(|k| *k == key).unwrap_or(2)]
	}
}

const KEYS: [&str; 3] = ["heel", "ball", "tip"];

/// groundSole(out, i, side).
pub fn ground_sole(out: &dyn Out, i: usize, side: &str) -> GroundSole {
	let mut sp = sole_points(out.sk(), &out.frames()[i].s, side);
	let list = boxes_of(&out.objects_at(i));
	let mut ground = [0.0; 3];
	for (j, key) in KEYS.iter().enumerate() {
		let p = sp.get(key);
		let g = ground_over(&list, p);
		ground[j] = g;
		sp.set(key, [p[0], p[1] - g, p[2]]);
	}
	GroundSole { sole: sp, ground }
}

#[cfg(test)]
mod tests {
	use super::super::geometry::tests::cube;
	use super::*;
	#[test]
	fn tops() {
		let objs = vec![("a".to_string(), cube([0.0, 0.0, 0.0], [0.5, 0.35, 0.5]))];
		let list = boxes_of(&objs);
		assert!((ground_over(&list, [0.1, 0.72, 0.1]) - 0.7).abs() < 1e-12);
		assert!((ground_over(&list, [0.1, 0.66, 0.1]) - 0.7).abs() < 1e-12);
		assert_eq!(ground_over(&list, [0.1, 0.6, 0.1]), 0.0);
		assert_eq!(ground_over(&list, [2.0, 1.0, 0.0]), 0.0);
	}
}
