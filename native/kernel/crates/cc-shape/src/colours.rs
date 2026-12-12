//! `src/sculpt-colours.js` (65 lines). Lane shapes-surface.
//! Gradient vertex colours, and a scatter's per-item tint jitter.

use crate::buffer::{Attribute, Geometry};
use crate::noise::{is_mirror_copy, part_seed, SeededRandom};
use crate::group::truthy;
use crate::scatter::{clamp, part_id, part_size, seed_of};
use crate::three_color::{color_from_hex, Color};
use crate::Json;

/// Item-to-item spread: hue ± this (of the wheel), brightness × 1 ± this.
const JITTER_HUE: f64 = 0.025;
const JITTER_SHADE: f64 = 0.16;

fn axis_index(axis: Option<&str>) -> Option<usize> {
	match axis {
		Some("x") => Some(0),
		Some("y") => Some(1),
		Some("z") => Some(2),
		_ => None,
	}
}

/// How far a local point is along the gradient: 0 at `from` (part colour), 1 at `to`.
fn blend(part: &Json, x: f64, y: f64, z: f64) -> f64 {
	let gradient = part.get("gradient");
	let field = |k: &str| gradient.and_then(|g| g.get(k)).and_then(Json::as_f64).unwrap_or(f64::NAN);
	let (from, to) = (field("from"), field("to"));
	let x = if is_mirror_copy(part_id(part)) { -x } else { x };
	let along = match axis_index(gradient.and_then(|g| g.get("axis")).and_then(Json::as_str)) {
		Some(i) => [x, y, z][i] / part_size(part)[i] + 0.5,
		None => f64::NAN,
	};
	// `to === from`: two missing fields are the same `undefined` in the JS (a gradient that skipped normalizing).
	let raw = |k: &str| gradient.and_then(|g| g.get(k));
	let same = match (raw("from"), raw("to")) {
		(None, None) => true,
		(Some(a), Some(b)) => a == b || to == from,
		_ => false,
	};
	if same {
		return if along >= to { 1.0 } else { 0.0 };
	}
	clamp((along - from) / (to - from), 0.0, 1.0)
}

fn colour_of(value: Option<&Json>) -> Color {
	color_from_hex(value.and_then(Json::as_str).unwrap_or(""))
}

/// `applySculptColours(mesh, part)` on a plain mesh: the `color` attribute a gradient adds (nothing without one).
/// Returns whether the material turns `vertexColors` on (false: the function returned before touching it).
pub fn apply_gradient_colours(geometry: &mut Geometry, part: &Json) -> bool {
	let Some(gradient) = part.get("gradient").filter(|g| truthy(Some(g))) else { return false };
	let base = colour_of(part.get("color"));
	let end = colour_of(gradient.get("color"));
	let Some(position) = geometry.attribute("position") else { return geometry.has_attribute("color") };
	let mut colours = vec![0f32; position.count() * 3];
	for i in 0..position.count() {
		let [x, y, z] = position.xyz(i);
		let mut c = base;
		c.lerp(&end, blend(part, x, y, z));
		colours[3 * i] = c.r as f32;
		colours[3 * i + 1] = c.g as f32;
		colours[3 * i + 2] = c.b as f32;
	}
	geometry.set_attribute("color", Attribute::new(3, colours));
	true
}

/// `applySculptColours(mesh, part)` on a scatter: one linear RGB per instance, from the instance matrices.
pub fn instance_colours(matrices: &[f32], count: usize, part: &Json) -> Vec<f32> {
	let base = colour_of(part.get("color"));
	let end = part.get("gradient").filter(|g| truthy(Some(g))).map(|g| colour_of(g.get("color")));
	let mut random = SeededRandom::new(part_seed(part_id(part), &seed_of(part.get("seed")), 1.0) as f64);
	let mut out = vec![1f32; count * 3];
	for i in 0..count {
		let mut c = base;
		if let Some(end) = &end {
			let m = &matrices[i * 16..i * 16 + 16];
			c.lerp(end, blend(part, m[12] as f64, m[13] as f64, m[14] as f64));
		}
		let h = (random.next() * 2.0 - 1.0) * JITTER_HUE;
		c.offset_hsl(h, 0.0, 0.0);
		let s = 1.0 + (random.next() * 2.0 - 1.0) * JITTER_SHADE;
		c.multiply_scalar(s);
		out[3 * i] = c.r as f32;
		out[3 * i + 1] = c.g as f32;
		out[3 * i + 2] = c.b as f32;
	}
	out
}
