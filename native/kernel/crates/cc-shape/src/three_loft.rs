//! three.js r187 `examples/jsm/geometries/LoftGeometry.js` (355 lines). Lane shapes-cut.
//! Every number is computed in the JS's order of operations (`divideScalar(s)` is `multiplyScalar(1 / s)`,
//! `normalize()` divides by `length() || 1`), and stored as float32 where the JS builds a `Float32BufferAttribute`.

use crate::buffer::{Attribute, Geometry};

type V3 = [f64; 3];

fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// `Vector3.crossVectors(a, b)`.
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// `multiplyScalar(s)`.
fn scale(a: V3, s: f64) -> V3 {
	[a[0] * s, a[1] * s, a[2] * s]
}
/// `normalize()`: `divideScalar(length() || 1)`.
fn normalize(a: V3) -> V3 {
	let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
	scale(a, 1.0 / if l == 0.0 || l.is_nan() { 1.0 } else { l })
}
/// `a.distanceTo(b)`.
fn distance(a: V3, b: V3) -> f64 {
	let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
	(dx * dx + dy * dy + dz * dz).sqrt()
}

/// The ear cutter's triangles for a cap, `None` where it throws. `three_extrude::triangulate_shape` answers a bare
/// list in the map's stub and a `Result` in lane shapes-solids; both are taken, so the lanes join without an edit.
trait CapFaces {
	fn faces(self) -> Option<Vec<[usize; 3]>>;
}
impl CapFaces for Vec<[usize; 3]> {
	fn faces(self) -> Option<Vec<[usize; 3]>> {
		Some(self)
	}
}
impl CapFaces for Result<Vec<[usize; 3]>, String> {
	fn faces(self) -> Option<Vec<[usize; 3]>> {
		self.ok()
	}
}

/// `new LoftGeometry(sections, { capStart: true, capEnd: true })` (closed sections); `None` where the JS refuses
/// (fewer than two sections, or sections of different point counts: it prints an error and builds nothing), and
/// where a cap's ear cutting throws (the JS's constructor throws).
pub fn loft_geometry(sections: &[Vec<[f64; 3]>]) -> Option<Geometry> {
	let (closed, cap_start, cap_end) = (true, true, true);
	let rows = sections.len();
	if rows < 2 {
		return None;
	}
	let columns = sections[0].len();
	if sections[1..].iter().any(|s| s.len() != columns) {
		return None;
	}
	// closed sections repeat their first point so the surface can wrap around with continuous uvs
	let points_per_row = if closed { columns + 1 } else { columns };
	let mut indices: Vec<u32> = Vec::new();
	let mut vertices: Vec<f64> = Vec::new();
	let mut uvs: Vec<f64> = Vec::new();
	// uvs follow arc length so uneven sections and points map evenly
	let mut row_u = vec![0.0];
	for i in 1..rows {
		let mut d = 0.0;
		for j in 0..columns {
			d += distance(sections[i][j], sections[i - 1][j]);
		}
		row_u.push(row_u[i - 1] + d / columns as f64);
	}
	let total_u = row_u[rows - 1];
	for (i, section) in sections.iter().enumerate() {
		let mut col_v = vec![0.0];
		for j in 1..points_per_row {
			col_v.push(col_v[j - 1] + distance(section[j % columns], section[(j - 1) % columns]));
		}
		let total_v = col_v[points_per_row - 1];
		for j in 0..points_per_row {
			let point = section[j % columns];
			vertices.extend_from_slice(&point);
			uvs.push(if total_u > 0.0 { row_u[i] / total_u } else { i as f64 / (rows - 1) as f64 });
			uvs.push(if total_v > 0.0 { col_v[j] / total_v } else { j as f64 / (points_per_row - 1) as f64 });
		}
	}
	for i in 0..rows - 1 {
		for j in 0..points_per_row - 1 {
			let a = i * points_per_row + j;
			let b = i * points_per_row + j + 1;
			let c = (i + 1) * points_per_row + j + 1;
			let d = (i + 1) * points_per_row + j;
			indices.extend_from_slice(&[a as u32, b as u32, d as u32, b as u32, c as u32, d as u32]);
		}
	}
	let mut cap_threw = false;
	let mut generate_cap = |section_index: usize| {
		let section = &sections[section_index];
		// the centroid of the section and the normal of its plane by Newell's method
		let mut centroid = [0.0; 3];
		let mut normal = [0.0; 3];
		for i in 0..columns {
			let p = section[i];
			let q = section[(i + 1) % columns];
			centroid = [centroid[0] + p[0], centroid[1] + p[1], centroid[2] + p[2]];
			normal[0] += (p[1] - q[1]) * (p[2] + q[2]);
			normal[1] += (p[2] - q[2]) * (p[0] + q[0]);
			normal[2] += (p[0] - q[0]) * (p[1] + q[1]);
		}
		centroid = scale(centroid, 1.0 / columns as f64);
		normal = normalize(normal);
		// make sure the cap faces away from the rest of the surface
		let neighbor = &sections[if section_index == 0 { 1 } else { rows - 2 }];
		let mut v = [0.0; 3];
		for p in neighbor.iter().take(columns) {
			v = [v[0] + p[0], v[1] + p[1], v[2] + p[2]];
		}
		v = sub(scale(v, 1.0 / columns as f64), centroid);
		if dot(normal, v) > 0.0 {
			normal = [-normal[0], -normal[1], -normal[2]];
		}
		// project the section onto the cap plane
		let mut tangent = [1.0, 0.0, 0.0];
		if normal[0].abs() > 0.9 {
			tangent = [0.0, 1.0, 0.0];
		}
		let bitangent = normalize(cross(normal, tangent));
		tangent = cross(bitangent, normal);
		let mut contour: Vec<[f64; 2]> = Vec::with_capacity(columns);
		let mut points: Vec<[f64; 3]> = section.clone();
		for point in points.iter().take(columns) {
			let w = sub(*point, centroid);
			contour.push([dot(w, tangent), dot(w, bitangent)]);
		}
		// triangulateShape() expects contours in counterclockwise order (ShapeUtils.isClockWise: area < 0)
		let n = contour.len();
		let mut area = 0.0;
		let mut p = n.wrapping_sub(1);
		for q in 0..n {
			area += contour[p][0] * contour[q][1] - contour[q][0] * contour[p][1];
			p = q;
		}
		if area * 0.5 < 0.0 {
			contour.reverse();
			points.reverse();
		}
		// where the ear cutter throws, the JS's constructor throws: no geometry here
		let Some(faces) = CapFaces::faces(crate::three_extrude::triangulate_shape(&contour, &[])) else {
			cap_threw = true;
			return;
		};
		// the bounding box of the contour for uv generation
		let (mut min, mut max) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
		for c in contour.iter().take(columns) {
			min = [min[0].min(c[0]), min[1].min(c[1])];
			max = [max[0].max(c[0]), max[1].max(c[1])];
		}
		let width = (max[0] - min[0]).max(f64::EPSILON);
		let height = (max[1] - min[1]).max(f64::EPSILON);
		// cap vertices are not shared with the wall so the cap is flat shaded with a hard edge
		let index_offset = vertices.len() / 3;
		for i in 0..columns {
			vertices.extend_from_slice(&points[i]);
			uvs.push((contour[i][0] - min[0]) / width);
			uvs.push((contour[i][1] - min[1]) / height);
		}
		for face in faces {
			indices.extend_from_slice(&[(index_offset + face[0]) as u32, (index_offset + face[1]) as u32, (index_offset + face[2]) as u32]);
		}
	};
	if cap_start {
		generate_cap(0);
	}
	if cap_end {
		generate_cap(rows - 1);
	}
	if cap_threw {
		return None;
	}
	let mut geometry = Geometry::new();
	geometry.index = Some(indices);
	geometry.set_attribute("position", Attribute::new(3, vertices.iter().map(|&x| x as f32).collect()));
	geometry.set_attribute("uv", Attribute::new(2, uvs.iter().map(|&x| x as f32).collect()));
	geometry.compute_vertex_normals();
	// the seam vertices of closed sections are duplicated so their computed normals are averaged
	if closed {
		let normals = geometry.attribute_mut("normal").unwrap();
		for i in 0..rows {
			let a = i * points_per_row;
			let b = i * points_per_row + (points_per_row - 1);
			let (na, nb) = (normals.xyz(a), normals.xyz(b));
			let v = normalize([na[0] + nb[0], na[1] + nb[1], na[2] + nb[2]]);
			normals.set_xyz(a, v);
			normals.set_xyz(b, v);
		}
	}
	Some(geometry)
}
