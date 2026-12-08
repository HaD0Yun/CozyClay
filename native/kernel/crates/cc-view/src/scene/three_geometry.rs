//! The three.js r187 geometry classes the draw uses, with the same vertex order and counts: BoxGeometry,
//! PlaneGeometry, SphereGeometry, CylinderGeometry and ConeGeometry, CircleGeometry, RingGeometry, EdgesGeometry,
//! ShapeGeometry (Shape, Path, its line and arc curves) and the examples' ConvexGeometry over ConvexHull; plus the
//! BufferGeometry edits the page makes (translate, applyQuaternion, applyMatrix4, computeVertexNormals). Attributes
//! are Float32 as three.js stores them: every value is worked in f64 and stored as f32, as a Float32Array does.

use super::three_object::{self as t, M4, Q, V3};
use cc_doc::json::Value;
use cc_doc::math;

#[derive(Debug, Clone, Default)]
pub struct Geometry {
	/// three.js `geometry.type`.
	pub kind: &'static str,
	pub position: Vec<[f32; 3]>,
	pub normal: Vec<[f32; 3]>,
	pub uv: Vec<[f32; 2]>,
	pub color: Vec<[f32; 3]>,
	/// Other attributes the JS geometry carries (names only), for the summary.
	pub extra: Vec<&'static str>,
	pub index: Option<Vec<u32>>,
	pub groups: Vec<(u32, u32, u32)>,
	/// drawRange start and count (None: Infinity).
	pub draw_range: (u32, Option<u32>),
	/// Another group's mesh that is not built here (Some("shape"): a sculpt part): no vertices, summary null.
	pub pending: Option<&'static str>,
}

fn f32s(v: &[f64]) -> Vec<[f32; 3]> {
	v.chunks(3).map(|c| [c[0] as f32, c[1] as f32, c[2] as f32]).collect()
}
fn f32s2(v: &[f64]) -> Vec<[f32; 2]> {
	v.chunks(2).map(|c| [c[0] as f32, c[1] as f32]).collect()
}
fn v3(p: [f32; 3]) -> V3 {
	[p[0] as f64, p[1] as f64, p[2] as f64]
}

impl Geometry {
	/// A stand-in for another group's mesh (`group` names it): drawn as nothing, its summary null.
	pub fn pending(group: &'static str) -> Geometry {
		Geometry { pending: Some(group), ..Default::default() }
	}

	fn built(kind: &'static str, vertices: &[f64], normals: &[f64], uvs: &[f64], index: Option<Vec<u32>>, groups: Vec<(u32, u32, u32)>) -> Geometry {
		Geometry { kind, position: f32s(vertices), normal: f32s(normals), uv: f32s2(uvs), index, groups, ..Default::default() }
	}

	/// The attribute names, sorted (page.js `Object.keys(g.attributes).sort()`).
	pub fn attribute_names(&self) -> Vec<String> {
		let mut names: Vec<String> = Vec::new();
		if !self.position.is_empty() || self.kind != "" {
			names.push("position".into());
		}
		if !self.normal.is_empty() {
			names.push("normal".into());
		}
		if !self.uv.is_empty() {
			names.push("uv".into());
		}
		if !self.color.is_empty() {
			names.push("color".into());
		}
		names.extend(self.extra.iter().map(|s| s.to_string()));
		names.sort();
		names.dedup();
		names
	}

	/// page.js `geo(g)`: type, counts, groups, drawRange, local box, position sum, attribute names.
	pub fn summary(&self) -> Value {
		if self.pending.is_some() {
			return Value::Null;
		}
		let (mut sx, mut sy, mut sz) = (0.0f64, 0.0f64, 0.0f64);
		let mut min = [f64::INFINITY; 3];
		let mut max = [f64::NEG_INFINITY; 3];
		for p in &self.position {
			let q = v3(*p);
			sx += q[0];
			sy += q[1];
			sz += q[2];
			for k in 0..3 {
				if q[k] < min[k] {
					min[k] = q[k];
				}
				if q[k] > max[k] {
					max[k] = q[k];
				}
			}
		}
		let n = |x: f64| Value::Num(x);
		let bx = if min[0].is_finite() { Value::Arr(vec![n(min[0]), n(min[1]), n(min[2]), n(max[0]), n(max[1]), n(max[2])]) } else { Value::Null };
		Value::obj(vec![
			("type", Value::str(self.kind)),
			("vertices", n(self.position.len() as f64)),
			("indices", n(self.index.as_ref().map_or(0, |i| i.len()) as f64)),
			("groups", n(self.groups.len() as f64)),
			("drawRange", Value::Arr(vec![n(self.draw_range.0 as f64), n(self.draw_range.1.map_or(-1.0, |c| c as f64))])),
			("box", bx),
			("sum", Value::Arr(vec![n(sx), n(sy), n(sz)])),
			("attributes", Value::Arr(self.attribute_names().into_iter().map(Value::Str).collect())),
		])
	}

	/// BufferGeometry.applyMatrix4: positions through the matrix, normals through its normal matrix.
	pub fn apply_matrix4(mut self, m: &M4) -> Geometry {
		for p in self.position.iter_mut() {
			let q = t::apply_m4(v3(*p), m);
			*p = [q[0] as f32, q[1] as f32, q[2] as f32];
		}
		if !self.normal.is_empty() {
			let nm = t::normal_matrix(m);
			for p in self.normal.iter_mut() {
				let q = t::apply_normal(v3(*p), &nm);
				*p = [q[0] as f32, q[1] as f32, q[2] as f32];
			}
		}
		self
	}
	/// BufferGeometry.translate.
	pub fn translate(self, x: f64, y: f64, z: f64) -> Geometry {
		let m = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0];
		self.apply_matrix4(&m)
	}
	/// BufferGeometry.applyQuaternion (makeRotationFromQuaternion, then applyMatrix4).
	pub fn apply_quaternion(self, q: Q) -> Geometry {
		let m = t::compose([0.0; 3], q, [1.0; 3]);
		self.apply_matrix4(&m)
	}

	/// BufferGeometry.computeVertexNormals of a geometry with no index: one flat normal per triangle.
	pub fn compute_vertex_normals(mut self) -> Geometry {
		let mut normals = vec![[0.0f32; 3]; self.position.len()];
		if let Some(index) = &self.index {
			let mut acc = vec![[0.0f64; 3]; self.position.len()];
			for tri in index.chunks(3) {
				let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
				let (pa, pb, pc) = (v3(self.position[a]), v3(self.position[b]), v3(self.position[c]));
				let cb = t::cross(t::sub(pc, pb), t::sub(pa, pb));
				for k in [a, b, c] {
					let s = [acc[k][0] as f32 as f64 + cb[0], acc[k][1] as f32 as f64 + cb[1], acc[k][2] as f32 as f64 + cb[2]];
					acc[k] = [s[0] as f32 as f64, s[1] as f32 as f64, s[2] as f32 as f64];
				}
			}
			for (n, a) in normals.iter_mut().zip(acc) {
				let q = t::normalize(a);
				*n = [q[0] as f32, q[1] as f32, q[2] as f32];
			}
		} else {
			for i in (0..self.position.len().saturating_sub(2)).step_by(3) {
				let (pa, pb, pc) = (v3(self.position[i]), v3(self.position[i + 1]), v3(self.position[i + 2]));
				let cb = t::cross(t::sub(pc, pb), t::sub(pa, pb));
				let q = t::normalize([cb[0] as f32 as f64, cb[1] as f32 as f64, cb[2] as f32 as f64]);
				for k in 0..3 {
					normals[i + k] = [q[0] as f32, q[1] as f32, q[2] as f32];
				}
			}
		}
		self.normal = normals;
		self
	}

	/// The geometry as the draw list's mesh.
	pub fn mesh(&self, topology: cc_gpu::frame::Topology) -> cc_gpu::frame::Mesh {
		cc_gpu::frame::Mesh {
			positions: self.position.clone(),
			normals: self.normal.clone(),
			uvs: self.uv.clone(),
			colors: self.color.clone(),
			indices: self.index.clone().unwrap_or_default(),
			topology: Some(topology),
			groups: self.groups.clone(),
		}
	}
}

/// BoxGeometry(width, height, depth, 1, 1, 1).
pub fn box_geometry(width: f64, height: f64, depth: f64) -> Geometry {
	let (mut vertices, mut normals, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
	let mut groups = Vec::new();
	let (mut number_of_vertices, mut group_start) = (0u32, 0u32);
	let mut plane = |u: usize, v: usize, w: usize, udir: f64, vdir: f64, width: f64, height: f64, depth: f64, material: u32| {
		let (grid_x, grid_y) = (1.0f64, 1.0f64);
		let segment_width = width / grid_x;
		let segment_height = height / grid_y;
		let (width_half, height_half, depth_half) = (width / 2.0, height / 2.0, depth / 2.0);
		let mut vertex_counter = 0;
		for iy in 0..2 {
			let y = iy as f64 * segment_height - height_half;
			for ix in 0..2 {
				let x = ix as f64 * segment_width - width_half;
				let mut vector = [0.0; 3];
				vector[u] = x * udir;
				vector[v] = y * vdir;
				vector[w] = depth_half;
				vertices.extend_from_slice(&vector);
				let mut nv = [0.0; 3];
				nv[w] = if depth > 0.0 { 1.0 } else { -1.0 };
				normals.extend_from_slice(&nv);
				uvs.push(ix as f64 / grid_x);
				uvs.push(1.0 - iy as f64 / grid_y);
				vertex_counter += 1;
			}
		}
		let (a, b, c, d) = (number_of_vertices, number_of_vertices + 2, number_of_vertices + 3, number_of_vertices + 1);
		indices.extend_from_slice(&[a, b, d, b, c, d]);
		groups.push((group_start, 6, material));
		group_start += 6;
		number_of_vertices += vertex_counter;
	};
	plane(2, 1, 0, -1.0, -1.0, depth, height, width, 0);
	plane(2, 1, 0, 1.0, -1.0, depth, height, -width, 1);
	plane(0, 2, 1, 1.0, 1.0, width, depth, height, 2);
	plane(0, 2, 1, 1.0, -1.0, width, depth, -height, 3);
	plane(0, 1, 2, 1.0, -1.0, width, height, depth, 4);
	plane(0, 1, 2, -1.0, -1.0, width, height, -depth, 5);
	Geometry::built("BoxGeometry", &vertices, &normals, &uvs, Some(indices), groups)
}

/// PlaneGeometry(width, height, 1, 1).
pub fn plane_geometry(width: f64, height: f64) -> Geometry {
	let (width_half, height_half) = (width / 2.0, height / 2.0);
	let (segment_width, segment_height) = (width / 1.0, height / 1.0);
	let (mut vertices, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
	for iy in 0..2 {
		let y = iy as f64 * segment_height - height_half;
		for ix in 0..2 {
			let x = ix as f64 * segment_width - width_half;
			vertices.extend_from_slice(&[x, -y, 0.0]);
			normals.extend_from_slice(&[0.0, 0.0, 1.0]);
			uvs.push(ix as f64);
			uvs.push(1.0 - iy as f64);
		}
	}
	Geometry::built("PlaneGeometry", &vertices, &normals, &uvs, Some(vec![0, 2, 1, 2, 3, 1]), Vec::new())
}

/// SphereGeometry(radius, widthSegments, heightSegments) over the whole sphere.
pub fn sphere_geometry(radius: f64, width_segments: u32, height_segments: u32) -> Geometry {
	let ws = width_segments.max(3);
	let hs = height_segments.max(2);
	let (phi_start, phi_length, theta_start, theta_length) = (0.0, math::PI * 2.0, 0.0, math::PI);
	let theta_end = (theta_start + theta_length).min(math::PI);
	let (mut vertices, mut normals, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
	let mut grid: Vec<Vec<u32>> = Vec::new();
	let mut index = 0u32;
	for iy in 0..=hs {
		let mut row = Vec::new();
		let v = iy as f64 / hs as f64;
		let theta = theta_start + v * theta_length;
		let y = radius * math::cos(theta);
		let ring_radius = math::sqrt(radius * radius - y * y);
		let u_offset = if iy == 0 && theta_start == 0.0 {
			0.5 / ws as f64
		} else if iy == hs && theta_end == math::PI {
			-0.5 / ws as f64
		} else {
			0.0
		};
		for ix in 0..=ws {
			let u = ix as f64 / ws as f64;
			let phi = phi_start + u * phi_length;
			let vertex = [-ring_radius * math::cos(phi), y, ring_radius * math::sin(phi)];
			vertices.extend_from_slice(&vertex);
			let n = t::normalize(vertex);
			normals.extend_from_slice(&n);
			uvs.push(u + u_offset);
			uvs.push(1.0 - v);
			row.push(index);
			index += 1;
		}
		grid.push(row);
	}
	for iy in 0..hs as usize {
		for ix in 0..ws as usize {
			let a = grid[iy][ix + 1];
			let b = grid[iy][ix];
			let c = grid[iy + 1][ix];
			let d = grid[iy + 1][ix + 1];
			if iy != 0 || theta_start > 0.0 {
				indices.extend_from_slice(&[a, b, d]);
			}
			if iy != hs as usize - 1 || theta_end < math::PI {
				indices.extend_from_slice(&[b, c, d]);
			}
		}
	}
	Geometry::built("SphereGeometry", &vertices, &normals, &uvs, Some(indices), Vec::new())
}

/// CylinderGeometry(radiusTop, radiusBottom, height, radialSegments, 1, false); `kind` "ConeGeometry" for a cone.
pub fn cylinder_geometry(radius_top: f64, radius_bottom: f64, height: f64, radial_segments: u32, kind: &'static str) -> Geometry {
	let (height_segments, theta_start, theta_length) = (1u32, 0.0, math::PI * 2.0);
	let (mut vertices, mut normals, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
	let mut groups = Vec::new();
	let mut index = 0u32;
	let mut index_array: Vec<Vec<u32>> = Vec::new();
	let half_height = height / 2.0;
	let mut group_start = 0u32;
	// torso
	{
		let mut group_count = 0;
		let slope = (radius_bottom - radius_top) / height;
		for y in 0..=height_segments {
			let mut row = Vec::new();
			let v = y as f64 / height_segments as f64;
			let radius = v * (radius_bottom - radius_top) + radius_top;
			for x in 0..=radial_segments {
				let u = x as f64 / radial_segments as f64;
				let theta = u * theta_length + theta_start;
				let (sin_theta, cos_theta) = (math::sin(theta), math::cos(theta));
				vertices.extend_from_slice(&[radius * sin_theta, -v * height + half_height, radius * cos_theta]);
				let n = t::normalize([sin_theta, slope, cos_theta]);
				normals.extend_from_slice(&n);
				uvs.push(u);
				uvs.push(1.0 - v);
				row.push(index);
				index += 1;
			}
			index_array.push(row);
		}
		for x in 0..radial_segments as usize {
			for y in 0..height_segments as usize {
				let a = index_array[y][x];
				let b = index_array[y + 1][x];
				let c = index_array[y + 1][x + 1];
				let d = index_array[y][x + 1];
				if radius_top > 0.0 || y != 0 {
					indices.extend_from_slice(&[a, b, d]);
					group_count += 3;
				}
				if radius_bottom > 0.0 || y != height_segments as usize - 1 {
					indices.extend_from_slice(&[b, c, d]);
					group_count += 3;
				}
			}
		}
		groups.push((group_start, group_count, 0));
		group_start += group_count;
	}
	let mut cap = |top: bool, index: &mut u32, vertices: &mut Vec<f64>, normals: &mut Vec<f64>, uvs: &mut Vec<f64>, indices: &mut Vec<u32>| {
		let center_index_start = *index;
		let mut group_count = 0;
		let radius = if top { radius_top } else { radius_bottom };
		let sign = if top { 1.0 } else { -1.0 };
		for _ in 1..=radial_segments {
			vertices.extend_from_slice(&[0.0, half_height * sign, 0.0]);
			normals.extend_from_slice(&[0.0, sign, 0.0]);
			uvs.push(0.5);
			uvs.push(0.5);
			*index += 1;
		}
		let center_index_end = *index;
		for x in 0..=radial_segments {
			let u = x as f64 / radial_segments as f64;
			let theta = u * theta_length + theta_start;
			let (cos_theta, sin_theta) = (math::cos(theta), math::sin(theta));
			vertices.extend_from_slice(&[radius * sin_theta, half_height * sign, radius * cos_theta]);
			normals.extend_from_slice(&[0.0, sign, 0.0]);
			uvs.push(cos_theta * 0.5 + 0.5);
			uvs.push(sin_theta * 0.5 * sign + 0.5);
			*index += 1;
		}
		for x in 0..radial_segments {
			let c = center_index_start + x;
			let i = center_index_end + x;
			if top {
				indices.extend_from_slice(&[i, i + 1, c]);
			} else {
				indices.extend_from_slice(&[i + 1, i, c]);
			}
			group_count += 3;
		}
		groups.push((group_start, group_count, if top { 1 } else { 2 }));
		group_start += group_count;
	};
	if radius_top > 0.0 {
		cap(true, &mut index, &mut vertices, &mut normals, &mut uvs, &mut indices);
	}
	if radius_bottom > 0.0 {
		cap(false, &mut index, &mut vertices, &mut normals, &mut uvs, &mut indices);
	}
	Geometry::built(kind, &vertices, &normals, &uvs, Some(indices), groups)
}

/// ConeGeometry(radius, height, radialSegments).
pub fn cone_geometry(radius: f64, height: f64, radial_segments: u32) -> Geometry {
	cylinder_geometry(0.0, radius, height, radial_segments, "ConeGeometry")
}

/// CircleGeometry(radius, segments).
pub fn circle_geometry(radius: f64, segments: u32) -> Geometry {
	let segments = segments.max(3);
	let (theta_start, theta_length) = (0.0, math::PI * 2.0);
	let (mut vertices, mut normals, mut uvs, mut indices) = (vec![0.0, 0.0, 0.0], vec![0.0, 0.0, 1.0], vec![0.5, 0.5], Vec::new());
	for s in 0..=segments {
		let segment = theta_start + s as f64 / segments as f64 * theta_length;
		let (x, y) = (radius * math::cos(segment), radius * math::sin(segment));
		vertices.extend_from_slice(&[x, y, 0.0]);
		normals.extend_from_slice(&[0.0, 0.0, 1.0]);
		uvs.push((x / radius + 1.0) / 2.0);
		uvs.push((y / radius + 1.0) / 2.0);
	}
	for i in 1..=segments {
		indices.extend_from_slice(&[i, i + 1, 0]);
	}
	Geometry::built("CircleGeometry", &vertices, &normals, &uvs, Some(indices), Vec::new())
}

/// RingGeometry(innerRadius, outerRadius, thetaSegments, phiSegments).
pub fn ring_geometry(inner: f64, outer: f64, theta_segments: u32, phi_segments: u32) -> Geometry {
	let ts = theta_segments.max(3);
	let ps = phi_segments.max(1);
	let (theta_start, theta_length) = (0.0, math::PI * 2.0);
	let (mut vertices, mut normals, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
	let mut radius = inner;
	let radius_step = (outer - inner) / ps as f64;
	for _ in 0..=ps {
		for i in 0..=ts {
			let segment = theta_start + i as f64 / ts as f64 * theta_length;
			let (x, y) = (radius * math::cos(segment), radius * math::sin(segment));
			vertices.extend_from_slice(&[x, y, 0.0]);
			normals.extend_from_slice(&[0.0, 0.0, 1.0]);
			uvs.push((x / outer + 1.0) / 2.0);
			uvs.push((y / outer + 1.0) / 2.0);
		}
		radius += radius_step;
	}
	for j in 0..ps {
		let level = j * (ts + 1);
		for i in 0..ts {
			let segment = i + level;
			let (a, b, c, d) = (segment, segment + ts + 1, segment + ts + 2, segment + 1);
			indices.extend_from_slice(&[a, b, d, b, c, d]);
		}
	}
	Geometry::built("RingGeometry", &vertices, &normals, &uvs, Some(indices), Vec::new())
}

/// A BufferGeometry of the given float positions (and normals), no index.
pub fn buffer_geometry(positions: &[f64], normals: Option<&[f64]>) -> Geometry {
	Geometry { kind: "BufferGeometry", position: f32s(positions), normal: normals.map(f32s).unwrap_or_default(), ..Default::default() }
}

/// `Math.round` as a JS number printed into a hash key (`${n}`: -0 prints as 0).
fn round_key(x: f64) -> i64 {
	math::round(x) as i64
}

/// Triangle.getNormal.
fn triangle_normal(a: V3, b: V3, c: V3) -> V3 {
	let n = t::cross(t::sub(c, b), t::sub(a, b));
	let l = t::length_sq(n);
	if l > 0.0 {
		t::scale(n, 1.0 / math::sqrt(l))
	} else {
		[0.0; 3]
	}
}

/// EdgesGeometry(geometry, thresholdAngle).
pub fn edges_geometry(g: &Geometry, threshold_angle: f64) -> Geometry {
	let precision = math::pow(10.0, 4.0);
	let threshold_dot = math::cos(math::PI / 180.0 * threshold_angle);
	let index_count = g.index.as_ref().map_or(g.position.len(), |i| i.len());
	// an insertion-ordered map of edge hash -> Some((index0, index1, normal)) or None (paired)
	let mut keys: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
	let mut slots: Vec<Option<(usize, usize, V3)>> = Vec::new();
	let mut vertices: Vec<f64> = Vec::new();
	let mut i = 0;
	while i < index_count {
		let idx = match &g.index {
			Some(ix) => [ix[i] as usize, ix[i + 1] as usize, ix[i + 2] as usize],
			None => [i, i + 1, i + 2],
		};
		let tri = [v3(g.position[idx[0]]), v3(g.position[idx[1]]), v3(g.position[idx[2]])];
		let normal = triangle_normal(tri[0], tri[1], tri[2]);
		let hashes: Vec<String> = tri.iter().map(|p| format!("{},{},{}", round_key(p[0] * precision), round_key(p[1] * precision), round_key(p[2] * precision))).collect();
		i += 3;
		if hashes[0] == hashes[1] || hashes[1] == hashes[2] || hashes[2] == hashes[0] {
			continue;
		}
		for j in 0..3 {
			let jn = (j + 1) % 3;
			let hash = format!("{}_{}", hashes[j], hashes[jn]);
			let reverse = format!("{}_{}", hashes[jn], hashes[j]);
			let sibling = keys.get(&reverse).and_then(|&k| slots[k]);
			if let Some((_, _, sn)) = sibling {
				if t::dot(normal, sn) <= threshold_dot {
					vertices.extend_from_slice(&tri[j]);
					vertices.extend_from_slice(&tri[jn]);
				}
				let k = keys[&reverse];
				slots[k] = None;
			} else if !keys.contains_key(&hash) {
				keys.insert(hash, slots.len());
				slots.push(Some((idx[j], idx[jn], normal)));
			}
		}
	}
	for (i0, i1, _) in slots.into_iter().flatten() {
		vertices.extend_from_slice(&v3(g.position[i0]));
		vertices.extend_from_slice(&v3(g.position[i1]));
	}
	Geometry { kind: "EdgesGeometry", position: f32s(&vertices), ..Default::default() }
}

// ---------------------------------------------------------------------------------------------------------------
// Shape, Path and ShapeGeometry

#[derive(Debug, Clone)]
enum Curve {
	Line([f64; 2], [f64; 2]),
	Ellipse { x: f64, y: f64, rx: f64, ry: f64, start: f64, end: f64, clockwise: bool },
}

fn ellipse_point(x: f64, y: f64, rx: f64, ry: f64, start: f64, end: f64, clockwise: bool, t: f64) -> [f64; 2] {
	let two_pi = math::PI * 2.0;
	let mut delta = end - start;
	let same = delta.abs() < f64::EPSILON;
	while delta < 0.0 {
		delta += two_pi;
	}
	while delta > two_pi {
		delta -= two_pi;
	}
	if delta < f64::EPSILON {
		delta = if same { 0.0 } else { two_pi };
	}
	if clockwise && !same {
		delta = if delta == two_pi { -two_pi } else { delta - two_pi };
	}
	let angle = start + t * delta;
	[x + rx * math::cos(angle), y + ry * math::sin(angle)]
}

impl Curve {
	fn point(&self, t: f64) -> [f64; 2] {
		match *self {
			Curve::Line(a, b) => {
				if t == 1.0 {
					b
				} else {
					[(b[0] - a[0]) * t + a[0], (b[1] - a[1]) * t + a[1]]
				}
			}
			Curve::Ellipse { x, y, rx, ry, start, end, clockwise } => ellipse_point(x, y, rx, ry, start, end, clockwise, t),
		}
	}
}

/// A three.js Shape built with moveTo, lineTo and absarc.
#[derive(Debug, Clone, Default)]
pub struct Shape {
	curves: Vec<Curve>,
	current: [f64; 2],
}

impl Shape {
	pub fn new() -> Shape {
		Shape::default()
	}
	pub fn move_to(mut self, x: f64, y: f64) -> Shape {
		self.current = [x, y];
		self
	}
	pub fn line_to(mut self, x: f64, y: f64) -> Shape {
		self.curves.push(Curve::Line(self.current, [x, y]));
		self.current = [x, y];
		self
	}
	pub fn absarc(mut self, x: f64, y: f64, r: f64, start: f64, end: f64, clockwise: bool) -> Shape {
		let curve = Curve::Ellipse { x, y, rx: r, ry: r, start, end, clockwise };
		if !self.curves.is_empty() {
			let first = curve.point(0.0);
			if first != self.current {
				self = self.line_to(first[0], first[1]);
			}
		}
		self.current = curve.point(1.0);
		self.curves.push(curve);
		self
	}
	/// CurvePath.getPoints(divisions).
	pub fn points(&self, divisions: u32) -> Vec<[f64; 2]> {
		let mut points: Vec<[f64; 2]> = Vec::new();
		for curve in &self.curves {
			let resolution = match curve {
				Curve::Ellipse { .. } => divisions * 2,
				Curve::Line(..) => 1,
			};
			for d in 0..=resolution {
				let p = curve.point(d as f64 / resolution as f64);
				if points.last() == Some(&p) {
					continue;
				}
				points.push(p);
			}
		}
		points
	}
}

/// ShapeUtils.area.
fn area(contour: &[[f64; 2]]) -> f64 {
	let n = contour.len();
	let mut a = 0.0;
	let mut p = n - 1;
	for q in 0..n {
		a += contour[p][0] * contour[q][1] - contour[q][0] * contour[p][1];
		p = q;
	}
	a * 0.5
}

/// ShapeGeometry(shape, curveSegments): the outline (clockwise), its duplicate end point dropped
/// (ShapeUtils.triangulateShape), triangulated by earcut.
pub fn shape_geometry(shape: &Shape, curve_segments: u32) -> Geometry {
	let mut contour = shape.points(curve_segments);
	if !(area(&contour) < 0.0) {
		contour.reverse();
	}
	if contour.len() > 2 && contour[contour.len() - 1] == contour[0] {
		contour.pop();
	}
	let flat: Vec<f64> = contour.iter().flat_map(|p| [p[0], p[1]]).collect();
	let indices = super::earcut::earcut(&flat, &[]);
	let mut vertices = Vec::new();
	let mut normals = Vec::new();
	let mut uvs = Vec::new();
	for p in &contour {
		vertices.extend_from_slice(&[p[0], p[1], 0.0]);
		normals.extend_from_slice(&[0.0, 0.0, 1.0]);
		uvs.extend_from_slice(&[p[0], p[1]]);
	}
	Geometry::built("ShapeGeometry", &vertices, &normals, &uvs, Some(indices), Vec::new())
}

/// ConvexGeometry(points): the faces of three.js's ConvexHull, each face's half-edge loop from its first edge.
pub fn convex_geometry(points: &[V3]) -> Geometry {
	let hull = super::convex_hull::ConvexHull::from_points(points);
	let mut vertices = Vec::new();
	let mut normals = Vec::new();
	for (loop_points, normal) in hull.face_loops() {
		for p in loop_points {
			vertices.extend_from_slice(&p);
			normals.extend_from_slice(&normal);
		}
	}
	Geometry { kind: "BufferGeometry", position: f32s(&vertices), normal: f32s(&normals), ..Default::default() }
}

/// CapsuleGeometry(radius, height, capSegments, radialSegments, 1).
pub fn capsule_geometry(radius: f64, height: f64, cap_segments: u32, radial_segments: u32) -> Geometry {
	let height = height.max(0.0);
	let cap = cap_segments.max(1);
	let radial = radial_segments.max(3);
	let hs = 1u32;
	let (mut indices, mut vertices, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
	let half_height = height / 2.0;
	let cap_arc_length = (math::PI / 2.0) * radius;
	let cylinder_part_length = height;
	let total_arc_length = 2.0 * cap_arc_length + cylinder_part_length;
	let num_vertical = cap * 2 + hs;
	let per_row = radial + 1;
	for iy in 0..=num_vertical {
		let (profile_y, profile_radius, normal_y, arc);
		if iy <= cap {
			let sp = iy as f64 / cap as f64;
			let angle = (sp * math::PI) / 2.0;
			profile_y = -half_height - radius * math::cos(angle);
			profile_radius = radius * math::sin(angle);
			normal_y = -radius * math::cos(angle);
			arc = sp * cap_arc_length;
		} else if iy <= cap + hs {
			let sp = (iy - cap) as f64 / hs as f64;
			profile_y = -half_height + sp * height;
			profile_radius = radius;
			normal_y = 0.0;
			arc = cap_arc_length + sp * cylinder_part_length;
		} else {
			let sp = (iy - cap - hs) as f64 / cap as f64;
			let angle = (sp * math::PI) / 2.0;
			profile_y = half_height + radius * math::sin(angle);
			profile_radius = radius * math::cos(angle);
			normal_y = radius * math::sin(angle);
			arc = cap_arc_length + cylinder_part_length + sp * cap_arc_length;
		}
		let v = (arc / total_arc_length).min(1.0).max(0.0);
		let u_offset = if iy == 0 { 0.5 / radial as f64 } else if iy == num_vertical { -0.5 / radial as f64 } else { 0.0 };
		for ix in 0..=radial {
			let u = ix as f64 / radial as f64;
			let theta = u * math::PI * 2.0;
			let (s, c) = (math::sin(theta), math::cos(theta));
			vertices.extend_from_slice(&[-profile_radius * c, profile_y, profile_radius * s]);
			let n = t::normalize([-profile_radius * c, normal_y, profile_radius * s]);
			normals.extend_from_slice(&n);
			uvs.push(u + u_offset);
			uvs.push(v);
		}
		if iy > 0 {
			let prev = (iy - 1) * per_row;
			for ix in 0..radial {
				let (i1, i2, i3, i4) = (prev + ix, prev + ix + 1, iy * per_row + ix, iy * per_row + ix + 1);
				indices.extend_from_slice(&[i1, i2, i3, i2, i4, i3]);
			}
		}
	}
	Geometry::built("CapsuleGeometry", &vertices, &normals, &uvs, Some(indices), Vec::new())
}
