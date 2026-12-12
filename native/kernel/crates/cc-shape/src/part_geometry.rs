//! `src/sculpt-geometry.js`, the shape builders (lines 1-115: blob, box, cylinder, torus, frame, the builder table
//! and `sculptPartGeometry`). Lane shapes-solids. The group assembly of the same file is `group.rs`.

use crate::buffer::Geometry;
use crate::geometry_shapes;
use crate::shapes::BLOB_TAPER;
use crate::three_box::{box_geometry, rounded_box_geometry};
use crate::three_cylinder::cylinder_geometry;
use crate::three_extrude::{extrude_geometry, Shape};
use crate::three_sphere::sphere_geometry;
use crate::three_torus::torus_geometry;
use crate::Json;

/// Whether `BUILDERS` has the shape (every shape but scatter, which draws its own mesh).
pub fn has_builder(shape: &str) -> bool {
	matches!(shape, "blob" | "box" | "cylinder" | "torus" | "frame" | "lathe" | "tube" | "extrude" | "loft" | "convex")
}

fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}
fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}
/// A number field of the part (`undefined` reads as NaN in arithmetic).
fn num(part: &Json, key: &str) -> f64 {
	part.get(key).and_then(Json::as_f64).unwrap_or(f64::NAN)
}
fn size(part: &Json) -> [f64; 3] {
	let s = part.get("size").and_then(Json::as_arr).unwrap_or(&[]);
	let at = |k: usize| s.get(k).and_then(Json::as_f64).unwrap_or(f64::NAN);
	[at(0), at(1), at(2)]
}

/// roundness 0..1 → superellipse exponent 2..8
fn blob_exponent(roundness: f64) -> f64 {
	2.0 + 6.0 * roundness
}

/// The x/z scale at height fraction t (−1 bottom, +1 top).
fn taper_scale(taper: f64, t: f64, strength: f64) -> f64 {
	if taper > 0.0 {
		return 1.0 - taper * strength * ((t + 1.0) / 2.0);
	}
	if taper < 0.0 {
		return 1.0 + taper * strength * ((1.0 - t) / 2.0);
	}
	1.0
}

fn blob_geometry(part: &Json) -> Geometry {
	let [w, h, d] = size(part);
	let (a, b, c) = (w / 2.0, h / 2.0, d / 2.0);
	let p = blob_exponent(num(part, "roundness"));
	let taper = num(part, "taper");
	let mut geometry = sphere_geometry(1.0, 64, 48);
	let position = geometry.attribute_mut("position").unwrap();
	for i in 0..position.count() {
		let mut v = position.xyz(i);
		let s = cc_doc::math::pow(v[0].abs(), p) + cc_doc::math::pow(v[1].abs(), p) + cc_doc::math::pow(v[2].abs(), p);
		let scalar = if s > 0.0 { cc_doc::math::pow(s, -1.0 / p) } else { 0.0 };
		v = [v[0] * scalar, v[1] * scalar, v[2] * scalar];
		let k = taper_scale(taper, v[1], BLOB_TAPER);
		position.set_xyz(i, [v[0] * a * k, v[1] * b, v[2] * c * k]);
	}
	geometry.compute_vertex_normals();
	geometry
}

fn box_part_geometry(part: &Json) -> Geometry {
	let [w, h, d] = size(part);
	let radius = (num(part, "roundness") * js_min(js_min(w, h), d)) / 2.0;
	if radius <= 1e-4 {
		return box_geometry(w, h, d);
	}
	rounded_box_geometry(w, h, d, 4, radius)
}

/// An upright cylinder with an elliptical section (size x by size z).
fn cylinder_part_geometry(part: &Json) -> Geometry {
	let [w, h, d] = size(part);
	let taper = num(part, "taper");
	let r = w / 2.0;
	let top = r * js_max(0.0, 1.0 - js_max(0.0, taper));
	let bottom = r * js_max(0.0, 1.0 - js_max(0.0, -taper));
	let mut geometry = cylinder_geometry(top, bottom, h, 40, 1);
	geometry.scale(1.0, 1.0, d / w);
	geometry
}

/// A ring in the x/y plane: size [outer x, outer y, tube diameter].
fn torus_part_geometry(part: &Json) -> Geometry {
	let [w, h, d] = size(part);
	let tube = d / 2.0;
	let mut geometry = torus_geometry(w / 2.0 - tube, tube, 20, 64);
	geometry.scale(1.0, (h - d) / (w - d), 1.0);
	geometry
}

/// A rectangular ring in the x/y plane, `border` metres wide, size z deep. `Err` with the JS's message where
/// ExtrudeGeometry throws (a border of half the smaller side, after the recipe rounds it, closes the hole to a point).
fn frame_geometry(part: &Json) -> Result<Geometry, String> {
	let [w, h, d] = size(part);
	let border = num(part, "border");
	let (outer_x, outer_y) = (w / 2.0, h / 2.0);
	let (inner_x, inner_y) = (outer_x - border, outer_y - border);
	let shape = Shape {
		outline: vec![[-outer_x, -outer_y], [outer_x, -outer_y], [outer_x, outer_y], [-outer_x, outer_y]],
		holes: vec![vec![[-inner_x, -inner_y], [-inner_x, inner_y], [inner_x, inner_y], [inner_x, -inner_y]]],
	};
	let mut geometry = extrude_geometry(&shape, d, 1)?;
	geometry.translate(0.0, 0.0, -d / 2.0);
	Ok(geometry)
}

/// The shape's geometry before detail (`BUILDERS[part.shape](part)`). Lathe, tube, loft and convex take their
/// points from lane shapes-recipe (`lathe_rows`, `tube_centre`, `tube_radii`) or are built by lane shapes-cut
/// (`geometry_loft_convex`).
pub fn build_raw(part: &Json) -> Result<Geometry, String> {
	let shape = part.get("shape");
	match shape.and_then(Json::as_str) {
		Some("blob") => Ok(blob_geometry(part)),
		Some("box") => Ok(box_part_geometry(part)),
		Some("cylinder") => Ok(cylinder_part_geometry(part)),
		Some("torus") => Ok(torus_part_geometry(part)),
		Some("frame") => frame_geometry(part),
		Some("lathe") => Ok(geometry_shapes::lathe_geometry_with(part, &|steps| crate::shapes_curved::lathe_rows(part, steps))),
		Some("tube") => Ok(geometry_shapes::tube_geometry_with(part, &|steps| crate::shapes_curved::tube_centre(part, steps), &|centre| crate::shapes_curved::tube_radii(part, centre))),
		Some("extrude") => Ok(geometry_shapes::extrude_geometry(part)),
		Some("loft") => Ok(crate::geometry_loft_convex::loft_geometry_with(part, &crate::loft_rings::loft_rings(part))),
		Some("convex") => Ok(crate::geometry_loft_convex::convex_geometry_with(part, &crate::shapes_loft_convex::convex_points(part))),
		_ => {
			let text = match shape {
				None => "undefined".to_string(),
				Some(Json::Str(s)) => s.clone(),
				Some(Json::Num(n)) => cc_doc::json::fmt_number(*n),
				Some(Json::Bool(b)) => b.to_string(),
				Some(Json::Null) => "null".to_string(),
				Some(Json::Arr(_)) | Some(Json::Obj(_)) => "[object Object]".to_string(),
			};
			Err(format!("unknown sculpt shape \"{text}\""))
		}
	}
}

/// `sculptPartGeometry(part)`: the builder's geometry with the part's `detail` applied (detail.rs, lane
/// shapes-surface). `Err` with the JS's message for an unknown shape. Shared boundary: lanes shapes-surface (group)
/// and shapes-cut (a cutter's geometry).
pub fn sculpt_part_geometry(part: &Json) -> Result<Geometry, String> {
	let raw = build_raw(part)?;
	Ok(crate::detail::apply_sculpt_detail(raw, part))
}
