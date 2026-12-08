//! three.js r187 `src/geometries/TorusGeometry.js` (161 lines). Lane shapes-solids.

use crate::buffer::{normalize, Geometry};
use crate::three_sphere::f32_attribute;
use cc_doc::math::{cos, sin, PI};

/// `new TorusGeometry(radius, tube, radialSegments, tubularSegments)` (full arc: arc 2π, thetaStart 0,
/// thetaLength 2π).
pub fn torus_geometry(radius: f64, tube: f64, radial: usize, tubular: usize) -> Geometry {
	let (arc, theta_start, theta_length) = (PI * 2.0, 0.0, PI * 2.0);
	let mut indices: Vec<u32> = Vec::new();
	let mut vertices: Vec<f64> = Vec::new();
	let mut normals: Vec<f64> = Vec::new();
	let mut uvs: Vec<f64> = Vec::new();
	for j in 0..=radial {
		let v = theta_start + (j as f64 / radial as f64) * theta_length;
		for i in 0..=tubular {
			let u = i as f64 / tubular as f64 * arc;
			let vertex = [(radius + tube * cos(v)) * cos(u), (radius + tube * cos(v)) * sin(u), tube * sin(v)];
			vertices.extend_from_slice(&vertex);
			let center = [radius * cos(u), radius * sin(u), 0.0];
			let normal = normalize([vertex[0] - center[0], vertex[1] - center[1], vertex[2] - center[2]]);
			normals.extend_from_slice(&normal);
			uvs.push(i as f64 / tubular as f64);
			uvs.push(j as f64 / radial as f64);
		}
	}
	let t1 = tubular as u32 + 1;
	for j in 1..=radial as u32 {
		for i in 1..=tubular as u32 {
			let a = t1 * j + i - 1;
			let b = t1 * (j - 1) + i - 1;
			let c = t1 * (j - 1) + i;
			let d = t1 * j + i;
			indices.extend_from_slice(&[a, b, d]);
			indices.extend_from_slice(&[b, c, d]);
		}
	}
	let mut g = Geometry::new();
	g.index = Some(indices);
	g.set_attribute("position", f32_attribute(&vertices, 3));
	g.set_attribute("normal", f32_attribute(&normals, 3));
	g.set_attribute("uv", f32_attribute(&uvs, 2));
	g
}
