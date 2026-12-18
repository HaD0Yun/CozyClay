//! Port of `src/motion3/sightline.js` (54 lines). What stands between a camera and the character at a frame: straight
//! rays from the eye to the joints against the scene's boxes, and against a body's own solid where the caller hands one
//! over (`solids`: id -> a hit test), so the empty part of a stair's, a table's or an arch's box hides nothing.
use super::edit_lanes::{Body, CompiledOut};
use super::refs::frame_index;
use cc_pose::m::motion3_compiler_math::r3::{dot, sub, V};
use std::collections::BTreeSet;

const EPS: f64 = 1e-6;
/// Share of the joints a box must hide to count: a hand resting on a table is not the table hiding the character.
const MIN_HIDDEN: f64 = 0.05;
/// Share of the body hidden at which the character counts as hidden from a camera.
pub const HIDDEN_SHARE: f64 = 0.5;

/// A body's own solid (solid-shape.js solidsOf): whether the segment eye -> p hits it, the body on `box`.
pub trait Solid {
	fn hits(&self, b: &Body, eye: V, p: V) -> bool;
}
/// `solids`: { id: solid } for the bodies whose shape is not their box.
pub type Solids<'a> = &'a [(String, &'a dyn Solid)];

fn solid_of<'a>(solids: Solids<'a>, id: &str) -> Option<&'a dyn Solid> {
	solids.iter().find(|(k, _)| k == id).map(|(_, s)| *s)
}

/// `entry(eye, p, box)`: where a segment from eye to p enters a box { pos (base centre), R, half }, as 0..1 of its
/// length; None when it misses.
pub fn entry(eye: V, p: V, b: &Body) -> Option<f64> {
	let axis = |i: usize| [b.r[0][i], b.r[1][i], b.r[2][i]];
	let c = [0, 1, 2].map(|i| b.pos[i] + b.r[i][1] * b.half[1]);
	let d = sub(p, eye);
	let o = sub(eye, c);
	let (mut lo, mut hi) = (0.0f64, 1.0f64);
	for i in 0..3 {
		let a = axis(i);
		let (start, step, h) = (dot(o, a), dot(d, a), b.half[i]);
		if step.abs() < EPS {
			if start.abs() > h {
				return None;
			}
			continue;
		}
		let (t0, t1) = ((-h - start) / step, (h - start) / step);
		lo = crate::math::max(lo, crate::math::min(t0, t1));
		hi = crate::math::min(hi, crate::math::max(t0, t1));
		if lo > hi {
			return None;
		}
	}
	Some(lo)
}

/// `hiddenBy(boxes, eye, points, skip, solids)`: the ids of the boxes that hide each point from eye, { id: count }
/// in the boxes' order. A box with a solid hides a point only when the solid does.
pub fn hidden_by(boxes: &[(String, Body)], eye: V, points: &[V], skip: &BTreeSet<String>, solids: Solids) -> Vec<(String, usize)> {
	let mut by: Vec<(String, usize)> = Vec::new();
	for (id, b) in boxes {
		if !b.has_half || b.ignore || b.carried || skip.contains(id) {
			continue;
		}
		for p in points {
			if entry(eye, *p, b).is_some() && solid_of(solids, id).is_none_or(|s| s.hits(b, eye, *p)) {
				match by.iter_mut().find(|(k, _)| k == id) {
					Some(slot) => slot.1 += 1,
					None => by.push((id.clone(), 1)),
				}
			}
		}
	}
	by
}

/// A focus point that must show too, `own` the bodies it is on.
#[derive(Clone, Debug, PartialEq)]
pub struct FocusPoint {
	pub p: V,
	pub own: Vec<String>,
}

/// `blockersAt`'s answer: the share (0..1, 2 decimals) of the joints behind any box, and the ids that hide at least
/// MIN_HIDDEN of them or a focus point, sorted.
#[derive(Clone, Debug, PartialEq)]
pub struct Blockers {
	pub share: f64,
	pub by: Vec<String>,
}

/// `blockersAt(out, eye, f, focus, solids)`: what hides the character from eye at frame f.
pub fn blockers_at<O: CompiledOut + ?Sized>(out: &O, eye: V, f: i64, focus: &[FocusPoint], solids: Solids) -> Blockers {
	let joints: Vec<V> = frame_index(out, f).and_then(|i| out.state(i)).map(|s| s.p.iter().flatten().copied().collect()).unwrap_or_default();
	let boxes = out.objects_at(f).unwrap_or_default();
	if joints.is_empty() {
		return Blockers { share: 0.0, by: Vec::new() };
	}
	let none = BTreeSet::new();
	let by = hidden_by(&boxes, eye, &joints, &none, solids);
	let mut ids: BTreeSet<String> = by.iter().filter(|(_, n)| *n as f64 / joints.len() as f64 >= MIN_HIDDEN).map(|(id, _)| id.clone()).collect();
	for fp in focus {
		let own: BTreeSet<String> = fp.own.iter().cloned().collect();
		for (id, _) in hidden_by(&boxes, eye, &[fp.p], &own, solids) {
			ids.insert(id);
		}
	}
	let hidden = joints.iter().filter(|p| !hidden_by(&boxes, eye, &[**p], &none, solids).is_empty()).count();
	Blockers { share: crate::math::round((hidden as f64 / joints.len() as f64) * 100.0) / 100.0, by: ids.into_iter().collect() }
}

#[cfg(test)]
mod tests {
	use super::*;
	const I: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

	#[test]
	fn entry_finds_where_a_ray_enters() {
		let b = Body::new([0.0, 0.0, 0.0], I, [0.5, 0.5, 0.5]);
		// a wall 1 m tall, 1 m wide, between z -0.5 and 0.5; the eye at z -2 looks at z 2 through y 0.5
		assert_eq!(entry([0.0, 0.5, -2.0], [0.0, 0.5, 2.0], &b), Some(0.375));
		assert_eq!(entry([0.0, 2.0, -2.0], [0.0, 2.0, 2.0], &b), None);
		assert_eq!(entry([0.0, 0.5, -2.0], [0.0, 0.5, -1.0], &b), None);
		// starting inside: 0
		assert_eq!(entry([0.0, 0.5, 0.0], [0.0, 0.5, 2.0], &b), Some(0.0));
	}

	#[test]
	fn hidden_by_counts_and_skips() {
		let mut carried = Body::new([0.0, 0.0, 0.0], I, [0.5, 0.5, 0.5]);
		carried.carried = true;
		let boxes = vec![("wall".to_string(), Body::new([0.0, 0.0, 0.0], I, [0.5, 0.5, 0.5])), ("held".to_string(), carried)];
		let by = hidden_by(&boxes, [0.0, 0.5, -2.0], &[[0.0, 0.5, 2.0], [0.0, 0.2, 2.0], [3.0, 0.5, 2.0]], &BTreeSet::new(), &[]);
		assert_eq!(by, vec![("wall".to_string(), 2)]);
		let skip: BTreeSet<String> = ["wall".to_string()].into();
		assert!(hidden_by(&boxes, [0.0, 0.5, -2.0], &[[0.0, 0.5, 2.0]], &skip, &[]).is_empty());
	}
}
