//! three.js r187 `src/geometries/PolyhedronGeometry.js` (348 lines) and `IcosahedronGeometry.js` (75 lines), for
//! the pebble item. Lane shapes-surface.

use crate::buffer::{normalize, Attribute, Geometry};

const PI: f64 = std::f64::consts::PI;

/// `Vector3.lerp(v, alpha)`.
fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
	[a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn azimuth(v: [f64; 3]) -> f64 {
	cc_doc::math::atan2(v[2], -v[0])
}

fn inclination(v: [f64; 3]) -> f64 {
	cc_doc::math::atan2(-v[1], (v[0] * v[0] + v[2] * v[2]).sqrt())
}

fn js_max3(a: f64, b: f64, c: f64) -> f64 {
	if a.is_nan() || b.is_nan() || c.is_nan() {
		f64::NAN
	} else {
		a.max(b).max(c)
	}
}

fn js_min3(a: f64, b: f64, c: f64) -> f64 {
	if a.is_nan() || b.is_nan() || c.is_nan() {
		f64::NAN
	} else {
		a.min(b).min(c)
	}
}

/// `new PolyhedronGeometry(vertices, indices, radius, detail)`: non-indexed position, normal, uv.
pub fn polyhedron_geometry(vertices: &[f64], indices: &[usize], radius: f64, detail: usize) -> Geometry {
	let mut vb: Vec<f64> = Vec::new();
	let mut uvb: Vec<f64> = Vec::new();
	let vertex = |i: usize| [vertices[i * 3], vertices[i * 3 + 1], vertices[i * 3 + 2]];
	// subdivide
	for f in indices.chunks_exact(3) {
		let (a, b, c) = (vertex(f[0]), vertex(f[1]), vertex(f[2]));
		let cols = detail + 1;
		let mut v: Vec<Vec<[f64; 3]>> = Vec::with_capacity(cols + 1);
		for i in 0..=cols {
			let aj = lerp(a, c, i as f64 / cols as f64);
			let bj = lerp(b, c, i as f64 / cols as f64);
			let rows = cols - i;
			let mut row = Vec::with_capacity(rows + 1);
			for j in 0..=rows {
				if j == 0 && i == cols {
					row.push(aj);
				} else {
					row.push(lerp(aj, bj, j as f64 / rows as f64));
				}
			}
			v.push(row);
		}
		for i in 0..cols {
			for j in 0..(2 * (cols - i) - 1) {
				let k = j / 2;
				let tri = if j % 2 == 0 { [v[i][k + 1], v[i + 1][k], v[i][k]] } else { [v[i][k + 1], v[i + 1][k + 1], v[i + 1][k]] };
				for p in tri {
					vb.extend_from_slice(&p);
				}
			}
		}
	}
	// applyRadius
	for i in (0..vb.len()).step_by(3) {
		let n = normalize([vb[i], vb[i + 1], vb[i + 2]]);
		vb[i] = n[0] * radius;
		vb[i + 1] = n[1] * radius;
		vb[i + 2] = n[2] * radius;
	}
	// generateUVs
	for i in (0..vb.len()).step_by(3) {
		let p = [vb[i], vb[i + 1], vb[i + 2]];
		let u = azimuth(p) / 2.0 / PI + 0.5;
		let v = inclination(p) / PI + 0.5;
		uvb.push(u);
		uvb.push(1.0 - v);
	}
	// correctUVs
	let (mut i, mut j) = (0, 0);
	while i < vb.len() {
		let a = [vb[i], vb[i + 1], vb[i + 2]];
		let b = [vb[i + 3], vb[i + 4], vb[i + 5]];
		let c = [vb[i + 6], vb[i + 7], vb[i + 8]];
		let uv = [uvb[j], uvb[j + 2], uvb[j + 4]];
		let centroid = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0, (a[2] + b[2] + c[2]) / 3.0];
		let azi = azimuth(centroid);
		for (k, p) in [a, b, c].into_iter().enumerate() {
			let stride = j + 2 * k;
			if azi < 0.0 && uv[k] == 1.0 {
				uvb[stride] = uv[k] - 1.0;
			}
			if p[0] == 0.0 && p[2] == 0.0 {
				uvb[stride] = azi / 2.0 / PI + 0.5;
			}
		}
		i += 9;
		j += 6;
	}
	// correctSeam
	for i in (0..uvb.len()).step_by(6) {
		let (x0, x1, x2) = (uvb[i], uvb[i + 2], uvb[i + 4]);
		let max = js_max3(x0, x1, x2);
		let min = js_min3(x0, x1, x2);
		if max > 0.9 && min < 0.1 {
			if x0 < 0.2 {
				uvb[i] += 1.0;
			}
			if x1 < 0.2 {
				uvb[i + 2] += 1.0;
			}
			if x2 < 0.2 {
				uvb[i + 4] += 1.0;
			}
		}
	}
	let f32s = |a: &[f64]| a.iter().map(|&x| x as f32).collect::<Vec<f32>>();
	let mut g = Geometry::new();
	g.set_attribute("position", Attribute::new(3, f32s(&vb)));
	g.set_attribute("normal", Attribute::new(3, f32s(&vb)));
	g.set_attribute("uv", Attribute::new(2, f32s(&uvb)));
	if detail == 0 {
		g.compute_vertex_normals();
	} else {
		// normalizeNormals
		let normal = g.attribute_mut("normal").unwrap();
		for i in 0..normal.count() {
			let v = normalize(normal.xyz(i));
			normal.set_xyz(i, v);
		}
	}
	g
}

/// `new IcosahedronGeometry(radius, detail)`.
pub fn icosahedron_geometry(radius: f64, detail: usize) -> Geometry {
	let t = (1.0 + 5f64.sqrt()) / 2.0;
	#[rustfmt::skip]
	let vertices = [
		-1.0, t, 0.0, 1.0, t, 0.0, -1.0, -t, 0.0, 1.0, -t, 0.0,
		0.0, -1.0, t, 0.0, 1.0, t, 0.0, -1.0, -t, 0.0, 1.0, -t,
		t, 0.0, -1.0, t, 0.0, 1.0, -t, 0.0, -1.0, -t, 0.0, 1.0,
	];
	#[rustfmt::skip]
	let indices = [
		0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11,
		1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8,
		3, 9, 4, 3, 4, 2, 3, 2, 6, 3, 6, 8, 3, 8, 9,
		4, 9, 5, 2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1,
	];
	polyhedron_geometry(&vertices, &indices, radius, detail)
}
