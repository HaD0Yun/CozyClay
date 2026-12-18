//! three.js r187 `src/geometries/ExtrudeGeometry.js` (910 lines) with the parts of `Shape`, `Path`, `CurvePath`,
//! `LineCurve` and `ShapeUtils` the frame shape and the extrude caps use. Lane shapes-solids.
//!
//! Only the paths the shape maker reaches: straight segments (`moveTo`, `lineTo`, `closePath`), no bevel, no
//! extrude path, the default `WorldUVGenerator`.

use crate::buffer::Geometry;
use crate::three_sphere::f32_attribute;

/// A shape outline with holes, as straight segments: each list is the `moveTo` point then the `lineTo` points,
/// and `closePath` is implied (it adds the closing segment when the last point is not the first).
#[derive(Clone, Debug, Default)]
pub struct Shape {
	pub outline: Vec<[f64; 2]>,
	pub holes: Vec<Vec<[f64; 2]>>,
}

/// `Path.getPoints()` of a path of line curves built by `moveTo`, `lineTo` ... and `closePath()` (`autoClose` off):
/// each curve gives `getPoint(0)` and `getPoint(1)`, consecutive equal points are skipped.
pub(crate) fn path_points(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
	// curves as [v1, v2]
	let mut curves: Vec<([f64; 2], [f64; 2])> = Vec::new();
	for k in 0..points.len().saturating_sub(1) {
		curves.push((points[k], points[k + 1]));
	}
	if curves.is_empty() {
		// closePath reads curves[0] of an empty list and throws in the JS; the shape maker always draws segments.
		return Vec::new();
	}
	let start_point = line_point(curves[0], 0.0);
	let end_point = line_point(curves[curves.len() - 1], 1.0);
	if !(start_point[0] == end_point[0] && start_point[1] == end_point[1]) {
		curves.push((end_point, start_point));
	}
	let mut out: Vec<[f64; 2]> = Vec::new();
	for &curve in &curves {
		for t in [0.0, 1.0] {
			let point = line_point(curve, t);
			if let Some(last) = out.last() {
				if last[0] == point[0] && last[1] == point[1] {
					continue;
				}
			}
			out.push(point);
		}
	}
	out
}

/// `LineCurve.getPoint(t)`.
fn line_point((v1, v2): ([f64; 2], [f64; 2]), t: f64) -> [f64; 2] {
	if t == 1.0 {
		return v2;
	}
	[(v2[0] - v1[0]) * t + v1[0], (v2[1] - v1[1]) * t + v1[1]]
}

/// `ShapeUtils.area(contour)`.
pub fn area(contour: &[[f64; 2]]) -> f64 {
	let n = contour.len();
	let mut a = 0.0;
	if n == 0 {
		return a * 0.5;
	}
	let mut p = n - 1;
	for q in 0..n {
		a += contour[p][0] * contour[q][1] - contour[q][0] * contour[p][1];
		p = q;
	}
	a * 0.5
}

/// `ShapeUtils.isClockWise(pts)`.
pub fn is_clock_wise(pts: &[[f64; 2]]) -> bool {
	area(pts) < 0.0
}

/// `removeDupEndPts(points)` of ShapeUtils: the last point goes when it equals the first (more than two points).
pub(crate) fn remove_dup_end_pts(points: &mut Vec<[f64; 2]>) {
	let l = points.len();
	if l > 2 && points[l - 1][0] == points[0][0] && points[l - 1][1] == points[0][1] {
		points.pop();
	}
}

/// `ShapeUtils.triangulateShape(contour, holes)`: triangles as index triples over the contour then the holes.
/// The JS drops a closing duplicate from the arrays it is handed (in place); this works on copies, and a caller
/// that reads its arrays after the call applies `remove_dup_end_pts` itself.
/// `Err` with the JS's message where the ear cutter throws.
pub fn triangulate_shape(contour: &[[f64; 2]], holes: &[Vec<[f64; 2]>]) -> Result<Vec<[usize; 3]>, String> {
	let mut vertices: Vec<f64> = Vec::new();
	let mut hole_indices: Vec<usize> = Vec::new();
	let mut contour = contour.to_vec();
	remove_dup_end_pts(&mut contour);
	for p in &contour {
		vertices.push(p[0]);
		vertices.push(p[1]);
	}
	let mut hole_index = contour.len();
	let mut holes = holes.to_vec();
	for h in holes.iter_mut() {
		remove_dup_end_pts(h);
	}
	for h in &holes {
		hole_indices.push(hole_index);
		hole_index += h.len();
		for p in h {
			vertices.push(p[0]);
			vertices.push(p[1]);
		}
	}
	let triangles = crate::earcut::earcut(&vertices, &hole_indices, 2)?;
	Ok(triangles.chunks(3).filter(|t| t.len() == 3).map(|t| [t[0], t[1], t[2]]).collect())
}

fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// `mergeOverlappingPoints(points)` of ExtrudeGeometry (in place).
fn merge_overlapping_points(points: &mut Vec<[f64; 2]>) {
	const THRESHOLD: f64 = 1e-10;
	const THRESHOLD_SQ: f64 = THRESHOLD * THRESHOLD;
	if points.is_empty() {
		return;
	}
	let mut prev_pos = points[0];
	let mut i = 1usize;
	while i <= points.len() {
		let current_index = i % points.len();
		let current_pos = points[current_index];
		let dx = current_pos[0] - prev_pos[0];
		let dy = current_pos[1] - prev_pos[1];
		let dist_sq = dx * dx + dy * dy;
		let scaling_factor_sqrt = js_max(js_max(js_max(current_pos[0].abs(), current_pos[1].abs()), prev_pos[0].abs()), prev_pos[1].abs());
		let threshold_sq_scaled = THRESHOLD_SQ * scaling_factor_sqrt * scaling_factor_sqrt;
		if dist_sq <= threshold_sq_scaled {
			points.remove(current_index);
			// i -- then the loop's i ++
			if points.is_empty() {
				break;
			}
			continue;
		}
		prev_pos = current_pos;
		i += 1;
	}
}

/// `new ExtrudeGeometry(shape, { depth, bevelEnabled: false, steps })`: non-indexed, position and uv from the
/// world UV generator, then `computeVertexNormals()`; group 0 the lids, group 1 the side walls. `Err` with the
/// JS's message where the JS throws.
pub fn extrude_geometry(shape: &Shape, depth: f64, steps: usize) -> Result<Geometry, String> {
	let mut vertices_array: Vec<f64> = Vec::new();
	let mut uv_array: Vec<f64> = Vec::new();
	let mut groups = Vec::new();
	// addShape(shape)
	let mut placeholder: Vec<f64> = Vec::new();
	let mut vertices = path_points(&shape.outline);
	let mut holes: Vec<Vec<[f64; 2]>> = shape.holes.iter().map(|h| path_points(h)).collect();
	let reverse = !is_clock_wise(&vertices);
	if reverse {
		vertices.reverse();
		for h in holes.iter_mut() {
			if is_clock_wise(h) {
				h.reverse();
			}
		}
	}
	merge_overlapping_points(&mut vertices);
	for h in holes.iter_mut() {
		merge_overlapping_points(h);
	}
	let mut contour = vertices.clone();
	for h in &holes {
		vertices.extend_from_slice(h);
	}
	let vlen = vertices.len();
	// (the bevel vectors the JS computes here are read only with a bevel)
	let faces = triangulate_shape(&contour, &holes)?;
	remove_dup_end_pts(&mut contour);
	for h in holes.iter_mut() {
		remove_dup_end_pts(h);
	}
	let flen = faces.len();
	for vert in vertices.iter().take(vlen) {
		placeholder.extend_from_slice(&[vert[0], vert[1], 0.0]);
	}
	for s in 1..=steps {
		for vert in vertices.iter().take(vlen) {
			placeholder.extend_from_slice(&[vert[0], vert[1], depth / steps as f64 * s as f64]);
		}
	}
	let add_vertex = |va: &mut Vec<f64>, index: usize| {
		va.push(placeholder[index * 3]);
		va.push(placeholder[index * 3 + 1]);
		va.push(placeholder[index * 3 + 2]);
	};
	let f3 = |va: &mut Vec<f64>, uva: &mut Vec<f64>, a: usize, b: usize, c: usize| {
		add_vertex(va, a);
		add_vertex(va, b);
		add_vertex(va, c);
		let next_index = va.len() / 3;
		// generateTopUV
		for idx in [next_index - 3, next_index - 2, next_index - 1] {
			uva.push(va[idx * 3]);
			uva.push(va[idx * 3 + 1]);
		}
	};
	let f4 = |va: &mut Vec<f64>, uva: &mut Vec<f64>, a: usize, b: usize, c: usize, d: usize| {
		add_vertex(va, a);
		add_vertex(va, b);
		add_vertex(va, d);
		add_vertex(va, b);
		add_vertex(va, c);
		add_vertex(va, d);
		let next_index = va.len() / 3;
		// generateSideWallUV
		let pick = |i: usize| [va[i * 3], va[i * 3 + 1], va[i * 3 + 2]];
		let (pa, pb, pc, pd) = (pick(next_index - 6), pick(next_index - 3), pick(next_index - 2), pick(next_index - 1));
		let uvs: [[f64; 2]; 4] = if (pa[1] - pb[1]).abs() < (pa[0] - pb[0]).abs() {
			[[pa[0], 1.0 - pa[2]], [pb[0], 1.0 - pb[2]], [pc[0], 1.0 - pc[2]], [pd[0], 1.0 - pd[2]]]
		} else {
			[[pa[1], 1.0 - pa[2]], [pb[1], 1.0 - pb[2]], [pc[1], 1.0 - pc[2]], [pd[1], 1.0 - pd[2]]]
		};
		for k in [0, 1, 3, 1, 2, 3] {
			uva.push(uvs[k][0]);
			uva.push(uvs[k][1]);
		}
	};
	// buildLidFaces
	let start = vertices_array.len() / 3;
	for face in faces.iter().take(flen) {
		f3(&mut vertices_array, &mut uv_array, face[2], face[1], face[0]);
	}
	for face in faces.iter().take(flen) {
		f3(&mut vertices_array, &mut uv_array, face[0] + vlen * steps, face[1] + vlen * steps, face[2] + vlen * steps);
	}
	groups.push(crate::buffer::Group { start, count: vertices_array.len() / 3 - start, material_index: 0 });
	// buildSideFaces
	let start = vertices_array.len() / 3;
	let sidewalls = |va: &mut Vec<f64>, uva: &mut Vec<f64>, contour: &[[f64; 2]], layeroffset: usize| {
		let mut i = contour.len();
		while i > 0 {
			i -= 1;
			let j = i;
			let k = if i == 0 { contour.len() - 1 } else { i - 1 };
			for s in 0..steps {
				let slen1 = vlen * s;
				let slen2 = vlen * (s + 1);
				let a = layeroffset + j + slen1;
				let b = layeroffset + k + slen1;
				let c = layeroffset + k + slen2;
				let d = layeroffset + j + slen2;
				f4(va, uva, a, b, c, d);
			}
		}
	};
	let mut layeroffset = 0;
	sidewalls(&mut vertices_array, &mut uv_array, &contour, layeroffset);
	layeroffset += contour.len();
	for h in &holes {
		sidewalls(&mut vertices_array, &mut uv_array, h, layeroffset);
		layeroffset += h.len();
	}
	groups.push(crate::buffer::Group { start, count: vertices_array.len() / 3 - start, material_index: 1 });

	let mut g = Geometry::new();
	g.groups = groups;
	g.set_attribute("position", f32_attribute(&vertices_array, 3));
	g.set_attribute("uv", f32_attribute(&uv_array, 2));
	g.compute_vertex_normals();
	Ok(g)
}
