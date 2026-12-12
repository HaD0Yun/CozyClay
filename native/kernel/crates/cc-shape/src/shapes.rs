//! `src/sculpt-shapes.js` (138 lines). Lane shapes-recipe.
//! The shape table: each shape kind's own keys, reader, mirror and silhouette samples (blob, box, cylinder,
//! torus, frame here; lathe, tube, extrude in shapes_curved; loft, convex in shapes_loft_convex; scatter in
//! scatter_shape).

use crate::recipe_read::{is_finite_number, js_sign, num, read_unit, size_of, stringify, tidy, RecipeError};
use crate::{scatter_shape, shapes_curved, shapes_loft_convex, Json};
use std::f64::consts::PI;

/// `BLOB_TAPER`: how much a blob's taper narrows an end.
pub const BLOB_TAPER: f64 = 0.6;

/// One entry of `SCULPT_SHAPE_SPECS`: the keys only this shape takes, its reader (`read(raw, part, where, read)`
/// fills `part` or refuses; `read` lines go to `notes`), its mirror, and its samples (local points, in groups that
/// are each hulled by the silhouette compare). `hole` is the local front-face outline of a see-through hole.
pub struct ShapeSpec {
	pub keys: &'static [&'static str],
	pub read: fn(raw: &Json, part: &mut Json, at: &str, notes: &mut Vec<String>) -> Result<(), RecipeError>,
	pub mirror: Option<fn(copy: &mut Json)>,
	pub samples: fn(part: &Json) -> Vec<Vec<[f64; 3]>>,
	pub hole: Option<fn(part: &Json) -> Option<Vec<[f64; 3]>>>,
}

fn half(part: &Json) -> [f64; 3] {
	size_of(part).map(|v| v / 2.0)
}

/// Sample rings from bottom (v = -1) to top (v = 1), `point(v, t)` per ring.
pub(crate) fn rings(point: impl Fn(f64, f64) -> Vec<[f64; 3]>) -> Vec<[f64; 3]> {
	let mut points = Vec::new();
	for i in 0..=16 {
		let v = -1.0 + (2.0 * i as f64) / 16.0;
		for j in 0..24 {
			points.extend(point(v, (j as f64 / 24.0) * 2.0 * PI));
		}
	}
	points
}

fn num_field(part: &Json, key: &str) -> f64 {
	crate::recipe_read::f(part, key)
}

fn blob_samples(part: &Json) -> Vec<Vec<[f64; 3]>> {
	let [sx, sy, sz] = half(part);
	let p = 2.0 + 6.0 * num_field(part, "roundness");
	let taper = num_field(part, "taper");
	vec![rings(|v, t| {
		let k = if taper > 0.0 {
			1.0 - taper * BLOB_TAPER * ((v + 1.0) / 2.0)
		} else if taper < 0.0 {
			1.0 + taper * BLOB_TAPER * ((1.0 - v) / 2.0)
		} else {
			1.0
		};
		let ring = cc_doc::math::pow(crate::recipe_read::js_max(0.0, 1.0 - cc_doc::math::pow(v.abs(), p)), 1.0 / p);
		let (c, s) = (cc_doc::math::cos(t), cc_doc::math::sin(t));
		let norm = cc_doc::math::pow(cc_doc::math::pow(c.abs(), p) + cc_doc::math::pow(s.abs(), p), 1.0 / p);
		vec![[(c / norm) * sx * ring * k, v * sy, (s / norm) * sz * ring * k]]
	})]
}

fn box_samples(part: &Json) -> Vec<Vec<[f64; 3]>> {
	let [sx, sy, sz] = half(part);
	let mut points = Vec::new();
	for x in [-sx, sx] {
		for y in [-sy, sy] {
			for z in [-sz, sz] {
				points.push([x, y, z]);
			}
		}
	}
	vec![points]
}

fn cylinder_samples(part: &Json) -> Vec<Vec<[f64; 3]>> {
	let [sx, sy, sz] = half(part);
	let taper = num_field(part, "taper");
	vec![rings(|v, t| {
		let r = 1.0 - crate::recipe_read::js_max(0.0, taper) * ((v + 1.0) / 2.0) - crate::recipe_read::js_max(0.0, -taper) * ((1.0 - v) / 2.0);
		vec![[cc_doc::math::cos(t) * sx * r, v * sy, cc_doc::math::sin(t) * sz * r]]
	})]
}

fn ring_samples(part: &Json) -> Vec<Vec<[f64; 3]>> {
	let [sx, sy, sz] = half(part);
	let frame = part.get("shape").and_then(Json::as_str) == Some("frame");
	vec![rings(|v, t| {
		let mut points = vec![[cc_doc::math::cos(t) * sx, cc_doc::math::sin(t) * sy, v * sz]];
		if frame {
			points.push([js_sign(cc_doc::math::cos(t)) * sx, js_sign(cc_doc::math::sin(t)) * sy, v * sz]);
		}
		points
	})]
}

/// The opening of a torus or frame, as the four corners of its front face.
fn ring_hole(part: &Json) -> Option<Vec<[f64; 3]>> {
	let size = size_of(part);
	let inset = if part.get("shape").and_then(Json::as_str) == Some("frame") { num_field(part, "border") } else { size[2] };
	let (ix, iy) = (size[0] / 2.0 - inset, size[1] / 2.0 - inset);
	if ix <= 0.0 || iy <= 0.0 {
		return None;
	}
	let z = -size[2] / 2.0;
	Some(vec![[-ix, -iy, z], [ix, -iy, z], [ix, iy, z], [-ix, iy, z]])
}

fn blob_read(raw: &Json, part: &mut Json, at: &str, _notes: &mut Vec<String>) -> Result<(), RecipeError> {
	part.set("roundness", Json::Num(read_unit(raw.get("roundness"), &format!("{at}.roundness"), 0.5, 0.0, 1.0)?));
	part.set("taper", Json::Num(read_unit(raw.get("taper"), &format!("{at}.taper"), 0.0, -1.0, 1.0)?));
	Ok(())
}

fn box_read(raw: &Json, part: &mut Json, at: &str, _notes: &mut Vec<String>) -> Result<(), RecipeError> {
	part.set("roundness", Json::Num(read_unit(raw.get("roundness"), &format!("{at}.roundness"), 0.1, 0.0, 1.0)?));
	Ok(())
}

fn cylinder_read(raw: &Json, part: &mut Json, at: &str, _notes: &mut Vec<String>) -> Result<(), RecipeError> {
	part.set("taper", Json::Num(read_unit(raw.get("taper"), &format!("{at}.taper"), 0.0, -1.0, 1.0)?));
	Ok(())
}

fn torus_read(_raw: &Json, part: &mut Json, at: &str, _notes: &mut Vec<String>) -> Result<(), RecipeError> {
	let size = size_of(part);
	if size[2] >= size[0].min(size[1]) {
		return Err(RecipeError::new(format!("{at}.size"), "a torus's tube (size[2]) must be thinner than its outer diameter"));
	}
	Ok(())
}

fn frame_read(raw: &Json, part: &mut Json, at: &str, _notes: &mut Vec<String>) -> Result<(), RecipeError> {
	let size = size_of(part);
	let limit = size[0].min(size[1]) / 2.0;
	let border = match raw.get("border") {
		None => Json::Num(tidy(size[0].min(size[1]) * 0.15)),
		Some(v) => v.clone(),
	};
	let ok = is_finite_number(&border) && border.as_f64().is_some_and(|b| !(b <= 0.0 || b >= limit));
	if !ok {
		return Err(RecipeError::new(
			format!("{at}.border"),
			format!("must be above 0 and below half the frame's smaller side ({} m), got {}", num(tidy(limit)), stringify(raw.get("border"))),
		));
	}
	part.set("border", Json::Num(tidy(border.as_f64().unwrap())));
	Ok(())
}

static SPECS: [(&str, ShapeSpec); 11] = [
	("blob", ShapeSpec { keys: &["roundness", "taper"], read: blob_read, mirror: None, samples: blob_samples, hole: None }),
	("box", ShapeSpec { keys: &["roundness"], read: box_read, mirror: None, samples: box_samples, hole: None }),
	("cylinder", ShapeSpec { keys: &["taper"], read: cylinder_read, mirror: None, samples: cylinder_samples, hole: None }),
	("torus", ShapeSpec { keys: &[], read: torus_read, mirror: None, samples: ring_samples, hole: Some(ring_hole) }),
	("frame", ShapeSpec { keys: &["border"], read: frame_read, mirror: None, samples: ring_samples, hole: Some(ring_hole) }),
	("lathe", shapes_curved::LATHE),
	("tube", shapes_curved::TUBE),
	("extrude", shapes_curved::EXTRUDE),
	("loft", shapes_loft_convex::LOFT),
	("convex", shapes_loft_convex::CONVEX),
	("scatter", scatter_shape::SCATTER_SHAPE),
];

/// `SCULPT_SHAPE_SPECS` in the JS's key order (the order `SCULPT_SHAPES` lists and refusals name).
pub fn sculpt_shape_specs() -> &'static [(&'static str, ShapeSpec)] {
	&SPECS
}

/// `SCULPT_SHAPE_SPECS[name]`.
pub fn shape_spec(name: &str) -> Option<&'static ShapeSpec> {
	sculpt_shape_specs().iter().find(|(n, _)| *n == name).map(|(_, s)| s)
}

/// `SCULPT_SHAPES`.
pub fn sculpt_shapes() -> Vec<&'static str> {
	SPECS.iter().map(|(n, _)| *n).collect()
}

/// `SCULPT_SHAPE_KEYS`: every shape-only key, in first-seen order.
pub fn sculpt_shape_keys() -> Vec<&'static str> {
	let mut keys: Vec<&'static str> = Vec::new();
	for (_, spec) in SPECS.iter() {
		for key in spec.keys {
			if !keys.contains(key) {
				keys.push(key);
			}
		}
	}
	keys
}
