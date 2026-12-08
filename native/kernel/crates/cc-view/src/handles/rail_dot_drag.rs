//! Port of `src/rail-dot-drag.js` (23 lines) and the bend it starts, camera-follow.js `prepareRailBend` (lane
//! bind-furniture-stage). The JS is the specification: same inputs, same outputs.
//!
//! A free drag on a camera rail's dot in the 3D view (CraneHandles): the dot moves over the floor and the rail bends
//! under it, with the weighted bump the X and Z arrows use, on both floor axes at once. The same bend serves a
//! route's marks (ObjectPathHandles, with `max_controls`).
use super::three::{Plane, Ray, V3};
use cc_doc::math;

/// A control point of a rail or route (`{ x, z }`, a route's with `y`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Control {
	pub x: f64,
	pub y: Option<f64>,
	pub z: f64,
}

/// `prepareRailBend(...)`'s answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Bend {
	pub start_controls: Vec<Control>,
	pub weights: Vec<f64>,
	pub t0: f64,
	pub radius: f64,
}

/// camera-follow.js `prepareRailBend(controlPoints, base, marks, markIndex, { maxControls })`: `marks` are the
/// marks' arc fractions; `base` the mark's place (a route's with a height).
pub fn prepare_rail_bend(controls: &[Control], base: Control, marks: &[f64], mark_index: usize, max_controls: f64) -> Option<Bend> {
	let mut controls = controls.to_vec();
	if controls.len() < 2 {
		return None;
	}
	let (mut nearest_idx, mut nearest_d) = (0usize, f64::INFINITY);
	for (i, c) in controls.iter().enumerate() {
		let d = math::hypot(c.x - base.x, c.z - base.z);
		if d < nearest_d {
			nearest_d = d;
			nearest_idx = i;
		}
	}
	let interior = mark_index > 0 && mark_index < marks.len() - 1;
	let mut anchor_idx = nearest_idx;
	if interior && nearest_d > 0.25 && (controls.len() as f64) < max_controls {
		let (mut segment_idx, mut segment_d) = (0usize, f64::INFINITY);
		for i in 0..controls.len() - 1 {
			let (ax, az, bx, bz) = (controls[i].x, controls[i].z, controls[i + 1].x, controls[i + 1].z);
			let len_sq = ((bx - ax) * (bx - ax) + (bz - az) * (bz - az)).max(1e-9);
			let u = 0f64.max(1f64.min(((base.x - ax) * (bx - ax) + (base.z - az) * (bz - az)) / len_sq));
			let d = math::hypot(ax + (bx - ax) * u - base.x, az + (bz - az) * u - base.z);
			if d < segment_d {
				segment_d = d;
				segment_idx = i;
			}
		}
		controls.insert(segment_idx + 1, Control { x: base.x, y: base.y, z: base.z });
		anchor_idx = segment_idx + 1;
	}
	let mut ts = vec![0.0];
	for i in 1..controls.len() {
		ts.push(ts[i - 1] + math::hypot(controls[i].x - controls[i - 1].x, controls[i].z - controls[i - 1].z));
	}
	let total = ts[ts.len() - 1].max(1e-9);
	for t in ts.iter_mut() {
		*t /= total;
	}
	let t0 = ts[anchor_idx];
	let previous = (mark_index > 0).then(|| marks[mark_index - 1]);
	let next = (mark_index < marks.len() - 1).then(|| marks[mark_index + 1]);
	let radius = 0.15f64.max(previous.map_or(1.0, |p| t0 - p).min(next.map_or(1.0, |n| n - t0)));
	let last = ts.len() - 1;
	let weights = ts
		.iter()
		.enumerate()
		.map(|(i, t)| {
			if interior && (i == 0 || i == last) {
				return 0.0;
			}
			let d = (t - t0).abs();
			if d >= radius {
				0.0
			} else {
				0.5 * (1.0 + math::cos((math::PI * d) / radius))
			}
		})
		.collect();
	Some(Bend { start_controls: controls, weights, t0, radius })
}

/// The floor drag a free press on a crane mark starts (`axis: "floor"`).
#[derive(Debug, Clone)]
pub struct FloorDrag {
	pub index: usize,
	pub plane: Plane,
	pub hit_start: V3,
	pub bend: Bend,
}

/// rail-dot-drag.js `floorDragStart(s, index, ray, shiftKey)`: None for Shift (a slide), no rail or control points,
/// or a ray off the floor. `base` is the mark's place on the rail (`railPoint(rail, t * length)`), `marks` the crane
/// marks' fractions.
pub fn floor_drag_start(controls: Option<&[Control]>, base: Option<(f64, f64)>, marks: &[f64], index: usize, ray: &Ray, shift: bool) -> Option<FloorDrag> {
	if shift || index >= marks.len() {
		return None;
	}
	let (controls, base) = (controls?, base?);
	let bend = prepare_rail_bend(controls, Control { x: base.0, y: None, z: base.1 }, marks, index, f64::INFINITY)?;
	let floor = Plane { normal: [0.0, 1.0, 0.0], constant: 0.0 };
	let hit_start = ray.intersect_plane(&floor)?;
	Some(FloorDrag { index, plane: floor, hit_start, bend })
}
