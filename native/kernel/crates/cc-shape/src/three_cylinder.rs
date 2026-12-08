//! three.js r187 `src/geometries/CylinderGeometry.js` (333 lines). Lane shapes-solids.

use crate::buffer::{normalize, Geometry, Group};
use crate::three_sphere::f32_attribute;
use cc_doc::math::{cos, sin, PI};

/// `new CylinderGeometry(radiusTop, radiusBottom, height, radialSegments, heightSegments)` (closed, full turn).
pub fn cylinder_geometry(top: f64, bottom: f64, height: f64, radial: usize, height_segments: usize) -> Geometry {
	let mut c = Cyl {
		radius_top: top,
		radius_bottom: bottom,
		height,
		radial_segments: radial,
		height_segments,
		theta_start: 0.0,
		theta_length: PI * 2.0,
		half_height: height / 2.0,
		indices: Vec::new(),
		vertices: Vec::new(),
		normals: Vec::new(),
		uvs: Vec::new(),
		index: 0,
		group_start: 0,
		groups: Vec::new(),
	};
	c.generate_torso();
	// openEnded is false
	if top > 0.0 {
		c.generate_cap(true);
	}
	if bottom > 0.0 {
		c.generate_cap(false);
	}
	let mut g = Geometry::new();
	g.index = Some(c.indices);
	g.set_attribute("position", f32_attribute(&c.vertices, 3));
	g.set_attribute("normal", f32_attribute(&c.normals, 3));
	g.set_attribute("uv", f32_attribute(&c.uvs, 2));
	g.groups = c.groups;
	g
}

struct Cyl {
	radius_top: f64,
	radius_bottom: f64,
	height: f64,
	radial_segments: usize,
	height_segments: usize,
	theta_start: f64,
	theta_length: f64,
	half_height: f64,
	indices: Vec<u32>,
	vertices: Vec<f64>,
	normals: Vec<f64>,
	uvs: Vec<f64>,
	index: u32,
	group_start: usize,
	groups: Vec<Group>,
}

impl Cyl {
	fn generate_torso(&mut self) {
		let mut index_array: Vec<Vec<u32>> = Vec::new();
		let mut group_count = 0usize;
		let slope = (self.radius_bottom - self.radius_top) / self.height;
		for y in 0..=self.height_segments {
			let mut index_row = Vec::new();
			let v = y as f64 / self.height_segments as f64;
			let radius = v * (self.radius_bottom - self.radius_top) + self.radius_top;
			for x in 0..=self.radial_segments {
				let u = x as f64 / self.radial_segments as f64;
				let theta = u * self.theta_length + self.theta_start;
				let sin_theta = sin(theta);
				let cos_theta = cos(theta);
				self.vertices.extend_from_slice(&[radius * sin_theta, -v * self.height + self.half_height, radius * cos_theta]);
				let normal = normalize([sin_theta, slope, cos_theta]);
				self.normals.extend_from_slice(&normal);
				self.uvs.push(u);
				self.uvs.push(1.0 - v);
				index_row.push(self.index);
				self.index += 1;
			}
			index_array.push(index_row);
		}
		for x in 0..self.radial_segments {
			for y in 0..self.height_segments {
				let a = index_array[y][x];
				let b = index_array[y + 1][x];
				let c = index_array[y + 1][x + 1];
				let d = index_array[y][x + 1];
				if self.radius_top > 0.0 || y != 0 {
					self.indices.extend_from_slice(&[a, b, d]);
					group_count += 3;
				}
				if self.radius_bottom > 0.0 || y != self.height_segments - 1 {
					self.indices.extend_from_slice(&[b, c, d]);
					group_count += 3;
				}
			}
		}
		self.groups.push(Group { start: self.group_start, count: group_count, material_index: 0 });
		self.group_start += group_count;
	}

	fn generate_cap(&mut self, top: bool) {
		let center_index_start = self.index;
		let mut group_count = 0usize;
		let radius = if top { self.radius_top } else { self.radius_bottom };
		let sign = if top { 1.0 } else { -1.0 };
		for _ in 1..=self.radial_segments {
			self.vertices.extend_from_slice(&[0.0, self.half_height * sign, 0.0]);
			self.normals.extend_from_slice(&[0.0, sign, 0.0]);
			self.uvs.extend_from_slice(&[0.5, 0.5]);
			self.index += 1;
		}
		let center_index_end = self.index;
		for x in 0..=self.radial_segments {
			let u = x as f64 / self.radial_segments as f64;
			let theta = u * self.theta_length + self.theta_start;
			let cos_theta = cos(theta);
			let sin_theta = sin(theta);
			self.vertices.extend_from_slice(&[radius * sin_theta, self.half_height * sign, radius * cos_theta]);
			self.normals.extend_from_slice(&[0.0, sign, 0.0]);
			self.uvs.push((cos_theta * 0.5) + 0.5);
			self.uvs.push((sin_theta * 0.5 * sign) + 0.5);
			self.index += 1;
		}
		for x in 0..self.radial_segments as u32 {
			let c = center_index_start + x;
			let i = center_index_end + x;
			if top {
				self.indices.extend_from_slice(&[i, i + 1, c]);
			} else {
				self.indices.extend_from_slice(&[i + 1, i, c]);
			}
			group_count += 3;
		}
		self.groups.push(Group { start: self.group_start, count: group_count, material_index: if top { 1 } else { 2 } });
		self.group_start += group_count;
	}
}
