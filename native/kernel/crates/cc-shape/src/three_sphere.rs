//! three.js r187 `src/geometries/SphereGeometry.js` (180 lines). Lane shapes-solids.

use crate::buffer::{normalize, Attribute, Geometry};
use cc_doc::math::{cos, sin, PI};

/// `new SphereGeometry(radius, widthSegments, heightSegments)` (full sphere: phiStart 0, phiLength 2π, thetaStart
/// 0, thetaLength π). Values are kept as doubles and rounded to float32 once, as `Float32BufferAttribute` does.
pub fn sphere_geometry(radius: f64, width_segments: usize, height_segments: usize) -> Geometry {
	let (phi_start, phi_length, theta_start, theta_length) = (0.0, PI * 2.0, 0.0, PI);
	let width_segments = width_segments.max(3);
	let height_segments = height_segments.max(2);
	let theta_end = (theta_start + theta_length).min(PI);
	let mut index = 0u32;
	let mut grid: Vec<Vec<u32>> = Vec::new();
	let mut indices: Vec<u32> = Vec::new();
	let mut vertices: Vec<f64> = Vec::new();
	let mut normals: Vec<f64> = Vec::new();
	let mut uvs: Vec<f64> = Vec::new();
	for iy in 0..=height_segments {
		let mut row = Vec::new();
		let v = iy as f64 / height_segments as f64;
		let theta = theta_start + v * theta_length;
		let y = radius * cos(theta);
		let ring_radius = (radius * radius - y * y).sqrt();
		let mut u_offset = 0.0;
		if iy == 0 && theta_start == 0.0 {
			u_offset = 0.5 / width_segments as f64;
		} else if iy == height_segments && theta_end == PI {
			u_offset = -0.5 / width_segments as f64;
		}
		for ix in 0..=width_segments {
			let u = ix as f64 / width_segments as f64;
			let phi = phi_start + u * phi_length;
			let vertex = [-ring_radius * cos(phi), y, ring_radius * sin(phi)];
			vertices.extend_from_slice(&vertex);
			let normal = normalize(vertex);
			normals.extend_from_slice(&normal);
			uvs.push(u + u_offset);
			uvs.push(1.0 - v);
			row.push(index);
			index += 1;
		}
		grid.push(row);
	}
	for iy in 0..height_segments {
		for ix in 0..width_segments {
			let a = grid[iy][ix + 1];
			let b = grid[iy][ix];
			let c = grid[iy + 1][ix];
			let d = grid[iy + 1][ix + 1];
			if iy != 0 || theta_start > 0.0 {
				indices.extend_from_slice(&[a, b, d]);
			}
			if iy != height_segments - 1 || theta_end < PI {
				indices.extend_from_slice(&[b, c, d]);
			}
		}
	}
	let mut g = Geometry::new();
	g.index = Some(indices);
	g.set_attribute("position", f32_attribute(&vertices, 3));
	g.set_attribute("normal", f32_attribute(&normals, 3));
	g.set_attribute("uv", f32_attribute(&uvs, 2));
	g
}

/// `new Float32BufferAttribute(array, size)`: each double rounded once to float32.
pub(crate) fn f32_attribute(values: &[f64], size: usize) -> Attribute {
	Attribute::new(size, values.iter().map(|&v| v as f32).collect())
}
