//! `src/sculpt-geometry-loft-convex.js` (100 lines). Lane shapes-cut.
//! loft and convex geometry: three.js LoftGeometry and ConvexGeometry skins over the points of lane
//! shapes-recipe, with crease normals and box uvs.

use std::collections::HashMap;

use crate::buffer::{Attribute, Geometry};
use crate::loft_rings::LoftRings;
use crate::Json;

type V3 = [f64; 3];

fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// `normalize()`: `divideScalar(length() || 1)`.
fn normalize(a: V3) -> V3 {
	let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
	let s = 1.0 / if l == 0.0 || l.is_nan() { 1.0 } else { l };
	[a[0] * s, a[1] * s, a[2] * s]
}

/// JS truthiness of a part field.
fn truthy(v: Option<&Json>) -> bool {
	match v {
		None | Some(Json::Null) => false,
		Some(Json::Bool(b)) => *b,
		Some(Json::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Json::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

/// `LOFT_CREASE`: an unsmoothed loft keeps edges sharper than this crisp; a rounded corner's small steps still
/// shade as one curve.
fn loft_crease() -> f64 {
	(40.0 * std::f64::consts::PI) / 180.0
}

/// `creaseNormals(geometry, crease)`: normals for a non-indexed mesh: each corner averages the area-weighted
/// normals of the faces that share its exact position and turn less than `crease` from its own face.
fn crease_normals(geometry: &mut Geometry, crease: f64) {
	let position = geometry.attribute("position").unwrap().clone();
	// the JS keys a Map by the coordinates' number text: equal numbers give equal text, -0 and 0 the same
	let key = |i: usize| {
		let f = |x: f64| if x == 0.0 { 0u64 } else { x.to_bits() };
		(f(position.get(i, 0)), f(position.get(i, 1)), f(position.get(i, 2)))
	};
	let count = position.count();
	let mut face_normals: Vec<V3> = Vec::new();
	let mut faces_at: HashMap<(u64, u64, u64), Vec<usize>> = HashMap::new();
	for f in 0..count / 3 {
		let (a, b, c) = (position.xyz(3 * f), position.xyz(3 * f + 1), position.xyz(3 * f + 2));
		face_normals.push(cross(sub(c, b), sub(a, b)));
		for k in 0..3 {
			faces_at.entry(key(3 * f + k)).or_default().push(f);
		}
	}
	let limit = cc_doc::math::cos(crease);
	let previous = geometry.attribute("normal").cloned();
	let mut normals = vec![0f32; count * 3];
	for i in 0..count {
		// a corner of a trailing partial triangle has no face (the JS reads undefined there and throws)
		let own = normalize(face_normals[i / 3]);
		let mut sum = [0.0; 3];
		for &f in &faces_at[&key(i)] {
			let other = normalize(face_normals[f]);
			if other[0] * own[0] + other[1] * own[1] + other[2] * own[2] >= limit {
				let n = face_normals[f];
				sum = [sum[0] + n[0], sum[1] + n[1], sum[2] + n[2]];
			}
		}
		// A zero-area face has no direction of its own: it keeps the one it had.
		if sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2] == 0.0 {
			sum = previous.as_ref().map_or([f64::NAN; 3], |p| p.xyz(i));
		}
		let n = normalize(sum);
		normals[3 * i] = n[0] as f32;
		normals[3 * i + 1] = n[1] as f32;
		normals[3 * i + 2] = n[2] as f32;
	}
	geometry.set_attribute("normal", Attribute::new(3, normals));
}

/// `boxUvs(geometry, size)`: box-projected uvs per triangle: each facet maps the two axes it faces most squarely,
/// scaled by size, so a facet's texture is never smeared.
fn box_uvs(geometry: &mut Geometry, size: &[f64]) {
	let position = geometry.attribute("position").unwrap();
	let count = position.count();
	let mut uvs = vec![0f32; count * 2];
	for f in 0..count / 3 {
		let (a, b, c) = (position.xyz(3 * f), position.xyz(3 * f + 1), position.xyz(3 * f + 2));
		let n = cross(sub(c, b), sub(a, b));
		let facing = [n[0].abs(), n[1].abs(), n[2].abs()];
		// facing.indexOf(Math.max(...facing)): the first largest (no axis when one is NaN)
		let largest = if facing.iter().any(|x| x.is_nan()) { f64::NAN } else { facing[0].max(facing[1]).max(facing[2]) };
		let axis = facing.iter().position(|&x| x == largest);
		for k in 0..3 {
			let at = 3 * f + k;
			match axis {
				Some(axis) => {
					let [u, v] = [[2, 1], [0, 2], [0, 1]][axis];
					uvs[at * 2] = (position.get(at, u) / size[u] + 0.5) as f32;
					uvs[at * 2 + 1] = (position.get(at, v) / size[v] + 0.5) as f32;
				}
				// the JS destructures undefined there and throws; the facet keeps uv 0
				None => {}
			}
		}
	}
	geometry.set_attribute("uv", Attribute::new(2, uvs));
}

/// `loftGeometry(part)` with `loftRings(part)` given. Where three.js builds nothing (fewer than two rings) the JS
/// throws reading the normals of the empty geometry; here the answer is an empty geometry (a known
/// difference).
pub fn loft_geometry_with(part: &Json, rings: &LoftRings) -> Geometry {
	let sections = &rings.rings;
	let Some(mut geometry) = crate::three_loft::loft_geometry(sections) else { return Geometry::new() };
	// The caps come last, one vertex per ring point each, and are level (every section is horizontal). Earcut
	// leaves zero-area slivers between collinear samples, whose computed normals can be zero, so the caps are set
	// outright.
	let columns = sections[0].len();
	let normal = geometry.attribute_mut("normal").unwrap();
	let first = normal.count() - 2 * columns;
	for i in first..normal.count() {
		normal.set_xyz(i, [0.0, if i < first + columns { -1.0 } else { 1.0 }, 0.0]);
	}
	if truthy(part.get("smooth")) {
		return geometry;
	}
	let mut faceted = geometry.to_non_indexed();
	crease_normals(&mut faceted, loft_crease());
	faceted
}

/// `convexGeometry(part)` with `convexPoints(part)` given. ConvexGeometry gives flat facet normals; `facets: false`
/// smooths them all.
pub fn convex_geometry_with(part: &Json, points: &[[f64; 3]]) -> Geometry {
	let mut geometry = crate::three_convex::convex_geometry(points);
	let mut size = [f64::NAN; 3];
	if let Some(Json::Arr(items)) = part.get("size") {
		for (k, slot) in size.iter_mut().enumerate() {
			*slot = items.get(k).and_then(Json::as_f64).unwrap_or(f64::NAN);
		}
	}
	box_uvs(&mut geometry, &size);
	if !truthy(part.get("facets")) {
		crease_normals(&mut geometry, std::f64::consts::PI);
	}
	geometry
}
