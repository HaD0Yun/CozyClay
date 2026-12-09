//! three.js r187 `src/geometries/BoxGeometry.js` (219 lines) and `examples/jsm/geometries/RoundedBoxGeometry.js`
//! (216 lines). Lane shapes-solids.

use crate::buffer::{normalize, Geometry};
use crate::three_sphere::f32_attribute;
use cc_doc::math::PI;

/// `new BoxGeometry(width, height, depth)`.
pub fn box_geometry(width: f64, height: f64, depth: f64) -> Geometry {
	box_geometry_segments(width, height, depth, 1, 1, 1)
}

/// `new BoxGeometry(width, height, depth, widthSegments, heightSegments, depthSegments)`.
pub fn box_geometry_segments(width: f64, height: f64, depth: f64, width_segments: usize, height_segments: usize, depth_segments: usize) -> Geometry {
	let mut b = BoxBuild::default();
	// axes: 0 x, 1 y, 2 z
	b.build_plane(2, 1, 0, -1.0, -1.0, depth, height, width, depth_segments, height_segments, 0); // px
	b.build_plane(2, 1, 0, 1.0, -1.0, depth, height, -width, depth_segments, height_segments, 1); // nx
	b.build_plane(0, 2, 1, 1.0, 1.0, width, depth, height, width_segments, depth_segments, 2); // py
	b.build_plane(0, 2, 1, 1.0, -1.0, width, depth, -height, width_segments, depth_segments, 3); // ny
	b.build_plane(0, 1, 2, 1.0, -1.0, width, height, depth, width_segments, height_segments, 4); // pz
	b.build_plane(0, 1, 2, -1.0, -1.0, width, height, -depth, width_segments, height_segments, 5); // nz
	let mut g = Geometry::new();
	g.index = Some(b.indices);
	g.set_attribute("position", f32_attribute(&b.vertices, 3));
	g.set_attribute("normal", f32_attribute(&b.normals, 3));
	g.set_attribute("uv", f32_attribute(&b.uvs, 2));
	g.groups = b.groups;
	g
}

#[derive(Default)]
struct BoxBuild {
	indices: Vec<u32>,
	vertices: Vec<f64>,
	normals: Vec<f64>,
	uvs: Vec<f64>,
	number_of_vertices: u32,
	group_start: usize,
	groups: Vec<crate::buffer::Group>,
}

impl BoxBuild {
	#[allow(clippy::too_many_arguments)]
	fn build_plane(&mut self, u: usize, v: usize, w: usize, udir: f64, vdir: f64, width: f64, height: f64, depth: f64, grid_x: usize, grid_y: usize, material_index: usize) {
		let segment_width = width / grid_x as f64;
		let segment_height = height / grid_y as f64;
		let width_half = width / 2.0;
		let height_half = height / 2.0;
		let depth_half = depth / 2.0;
		let grid_x1 = grid_x + 1;
		let grid_y1 = grid_y + 1;
		let mut vertex_counter = 0u32;
		let mut group_count = 0usize;
		let mut vector = [0.0f64; 3];
		for iy in 0..grid_y1 {
			let y = iy as f64 * segment_height - height_half;
			for ix in 0..grid_x1 {
				let x = ix as f64 * segment_width - width_half;
				vector[u] = x * udir;
				vector[v] = y * vdir;
				vector[w] = depth_half;
				self.vertices.extend_from_slice(&vector);
				vector[u] = 0.0;
				vector[v] = 0.0;
				vector[w] = if depth > 0.0 { 1.0 } else { -1.0 };
				self.normals.extend_from_slice(&vector);
				self.uvs.push(ix as f64 / grid_x as f64);
				self.uvs.push(1.0 - (iy as f64 / grid_y as f64));
				vertex_counter += 1;
			}
		}
		let nv = self.number_of_vertices;
		let gx1 = grid_x1 as u32;
		for iy in 0..grid_y as u32 {
			for ix in 0..grid_x as u32 {
				let a = nv + ix + gx1 * iy;
				let b = nv + ix + gx1 * (iy + 1);
				let c = nv + (ix + 1) + gx1 * (iy + 1);
				let d = nv + (ix + 1) + gx1 * iy;
				self.indices.extend_from_slice(&[a, b, d]);
				self.indices.extend_from_slice(&[b, c, d]);
				group_count += 6;
			}
		}
		self.groups.push(crate::buffer::Group { start: self.group_start, count: group_count, material_index });
		self.group_start += group_count;
		self.number_of_vertices += vertex_counter;
	}
}

/// `Math.sign`: -1, 1, the zero itself (±0), or NaN.
fn js_sign(x: f64) -> f64 {
	if x > 0.0 {
		1.0
	} else if x < 0.0 {
		-1.0
	} else {
		x
	}
}

/// `Vector3.angleTo(v)`.
fn angle_to(a: [f64; 3], b: [f64; 3]) -> f64 {
	let denominator = ((a[0] * a[0] + a[1] * a[1] + a[2] * a[2]) * (b[0] * b[0] + b[1] * b[1] + b[2] * b[2])).sqrt();
	if denominator == 0.0 {
		return PI / 2.0;
	}
	let theta = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / denominator;
	// MathUtils.clamp(theta, -1, 1) = Math.max(-1, Math.min(1, theta))
	cc_doc::math::acos(js_max(-1.0, js_min(1.0, theta)))
}

fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}
fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// RoundedBoxGeometry's `getUv`.
fn get_uv(face_dir: [f64; 3], normal: [f64; 3], uv_axis: usize, projection_axis: usize, radius: f64, side_length: f64) -> f64 {
	let tot_arc_length = 2.0 * PI * radius / 4.0;
	let center_length = js_max(side_length - 2.0 * radius, 0.0);
	let half_arc = PI / 4.0;
	let mut temp = normal;
	temp[projection_axis] = 0.0;
	let temp = normalize(temp);
	let arc_uv_ratio = 0.5 * tot_arc_length / (tot_arc_length + center_length);
	let arc_angle_ratio = 1.0 - (angle_to(temp, face_dir) / half_arc);
	if js_sign(temp[uv_axis]) == 1.0 {
		arc_angle_ratio * arc_uv_ratio
	} else {
		let len_uv = center_length / (tot_arc_length + center_length);
		len_uv + arc_uv_ratio + arc_uv_ratio * (1.0 - arc_angle_ratio)
	}
}

/// `new RoundedBoxGeometry(width, height, depth, segments, radius)`.
pub fn rounded_box_geometry(width: f64, height: f64, depth: f64, segments: usize, radius: f64) -> Geometry {
	let total_segments = segments * 2 + 1;
	let radius = js_min(js_min(js_min(width / 2.0, height / 2.0), depth / 2.0), radius);
	let mut g = box_geometry_segments(1.0, 1.0, 1.0, total_segments, total_segments, total_segments);
	if total_segments == 1 {
		return g;
	}
	let geometry2 = g.to_non_indexed();
	g.index = None;
	for name in ["position", "normal", "uv"] {
		let a = geometry2.attribute(name).unwrap().clone();
		g.set_attribute(name, a);
	}
	let bx = [width / 2.0 - radius, height / 2.0 - radius, depth / 2.0 - radius];
	let mut positions = g.attribute("position").unwrap().array.clone();
	let mut normals = g.attribute("normal").unwrap().array.clone();
	let mut uvs = g.attribute("uv").unwrap().array.clone();
	let face_tris = positions.len() / 6;
	let half_segment_size = 0.5 / total_segments as f64;
	let (mut i, mut j) = (0usize, 0usize);
	while i < positions.len() {
		let position = [positions[i] as f64, positions[i + 1] as f64, positions[i + 2] as f64];
		let mut normal = position;
		normal[0] -= js_sign(normal[0]) * half_segment_size;
		normal[1] -= js_sign(normal[1]) * half_segment_size;
		normal[2] -= js_sign(normal[2]) * half_segment_size;
		let normal = normalize(normal);
		positions[i] = (bx[0] * js_sign(position[0]) + normal[0] * radius) as f32;
		positions[i + 1] = (bx[1] * js_sign(position[1]) + normal[1] * radius) as f32;
		positions[i + 2] = (bx[2] * js_sign(position[2]) + normal[2] * radius) as f32;
		normals[i] = normal[0] as f32;
		normals[i + 1] = normal[1] as f32;
		normals[i + 2] = normal[2] as f32;
		let side = i / face_tris;
		let (u, v) = match side {
			0 => {
				let f = [1.0, 0.0, 0.0];
				(get_uv(f, normal, 2, 1, radius, depth), 1.0 - get_uv(f, normal, 1, 2, radius, height))
			}
			1 => {
				let f = [-1.0, 0.0, 0.0];
				(1.0 - get_uv(f, normal, 2, 1, radius, depth), 1.0 - get_uv(f, normal, 1, 2, radius, height))
			}
			2 => {
				let f = [0.0, 1.0, 0.0];
				(1.0 - get_uv(f, normal, 0, 2, radius, width), get_uv(f, normal, 2, 0, radius, depth))
			}
			3 => {
				let f = [0.0, -1.0, 0.0];
				(1.0 - get_uv(f, normal, 0, 2, radius, width), 1.0 - get_uv(f, normal, 2, 0, radius, depth))
			}
			4 => {
				let f = [0.0, 0.0, 1.0];
				(1.0 - get_uv(f, normal, 0, 1, radius, width), 1.0 - get_uv(f, normal, 1, 0, radius, height))
			}
			5 => {
				let f = [0.0, 0.0, -1.0];
				(get_uv(f, normal, 0, 1, radius, width), 1.0 - get_uv(f, normal, 1, 0, radius, height))
			}
			_ => (uvs[j] as f64, uvs[j + 1] as f64),
		};
		uvs[j] = u as f32;
		uvs[j + 1] = v as f32;
		i += 3;
		j += 2;
	}
	g.attribute_mut("position").unwrap().array = positions;
	g.attribute_mut("normal").unwrap().array = normals;
	g.attribute_mut("uv").unwrap().array = uvs;
	g
}
