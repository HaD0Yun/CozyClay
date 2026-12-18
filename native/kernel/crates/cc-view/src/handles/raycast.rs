//! three.js's Raycaster over meshes (Mesh.raycast: the world bounding sphere, then every triangle in local space; hits
//! sorted by distance), and the geometry generators of the surfaces the handles pick (CylinderGeometry, TorusGeometry,
//! PlaneGeometry, SphereGeometry). Vertex positions are Float32 as three.js stores them.
//!
//! The press handlers pick only surfaces this lane owns (the gizmo proxies, the key-light sun, the twin gizmo's
//! proxies); the scene's own surfaces (an object's body) come from the scene lane's draw, or from the recorded pick.
//!
//! JOIN NOTE: PORT-screen.md places the draw's geometry generators in screen-scene's `scene/three_geometry.rs`; the
//! four here are the pick proxies' own and can call that module at the join.

use super::three::*;
use cc_doc::math;

/// Indexed triangles, positions rounded to f32 as `Float32BufferAttribute` keeps them.
#[derive(Debug, Clone)]
pub struct Geometry {
	pub positions: Vec<V3>,
	pub index: Vec<usize>,
	/// `computeBoundingSphere()`: centre of the box, largest distance.
	pub sphere: (V3, f64),
}

fn f32r(v: f64) -> f64 {
	v as f32 as f64
}

impl Geometry {
	fn new(raw: Vec<f64>, index: Vec<usize>) -> Geometry {
		Geometry::new_exact(raw.chunks(3).map(|c| [f32r(c[0]), f32r(c[1]), f32r(c[2])]).collect(), index)
	}

	/// Positions as given (already the stored precision).
	pub fn new_exact(positions: Vec<V3>, index: Vec<usize>) -> Geometry {
		let mut min = [f64::INFINITY; 3];
		let mut max = [f64::NEG_INFINITY; 3];
		for p in &positions {
			for k in 0..3 {
				min[k] = min[k].min(p[k]);
				max[k] = max[k].max(p[k]);
			}
		}
		let center = scale(add(min, max), 0.5);
		let mut r2: f64 = 0.0;
		for p in &positions {
			r2 = r2.max(distance_sq(center, *p));
		}
		Geometry { positions, index, sphere: (center, math::sqrt(r2)) }
	}

	/// `new CylinderGeometry(radiusTop, radiusBottom, height, radialSegments)` (heightSegments 1, closed, full turn).
	pub fn cylinder(radius_top: f64, radius_bottom: f64, height: f64, radial: usize) -> Geometry {
		let height_segments = 1usize;
		let theta_length = math::PI * 2.0;
		let mut vertices = Vec::new();
		let mut indices = Vec::new();
		let mut index = 0usize;
		let mut index_array: Vec<Vec<usize>> = Vec::new();
		let half_height = height / 2.0;
		for y in 0..=height_segments {
			let mut row = Vec::new();
			let v = y as f64 / height_segments as f64;
			let radius = v * (radius_bottom - radius_top) + radius_top;
			for x in 0..=radial {
				let u = x as f64 / radial as f64;
				let theta = u * theta_length;
				vertices.extend([radius * math::sin(theta), -v * height + half_height, radius * math::cos(theta)]);
				row.push(index);
				index += 1;
			}
			index_array.push(row);
		}
		for x in 0..radial {
			for y in 0..height_segments {
				let a = index_array[y][x];
				let b = index_array[y + 1][x];
				let c = index_array[y + 1][x + 1];
				let d = index_array[y][x + 1];
				if radius_top > 0.0 || y != 0 {
					indices.extend([a, b, d]);
				}
				if radius_bottom > 0.0 || y != height_segments - 1 {
					indices.extend([b, c, d]);
				}
			}
		}
		for top in [true, false] {
			let radius = if top { radius_top } else { radius_bottom };
			if radius <= 0.0 {
				continue;
			}
			let sign = if top { 1.0 } else { -1.0 };
			let center_start = index;
			for _ in 1..=radial {
				vertices.extend([0.0, half_height * sign, 0.0]);
				index += 1;
			}
			let center_end = index;
			for x in 0..=radial {
				let u = x as f64 / radial as f64;
				let theta = u * theta_length;
				vertices.extend([radius * math::sin(theta), half_height * sign, radius * math::cos(theta)]);
				index += 1;
			}
			for x in 0..radial {
				let c = center_start + x;
				let i = center_end + x;
				if top {
					indices.extend([i, i + 1, c]);
				} else {
					indices.extend([i + 1, i, c]);
				}
			}
		}
		Geometry::new(vertices, indices)
	}

	/// `new TorusGeometry(radius, tube, radialSegments, tubularSegments, arc)`.
	pub fn torus(radius: f64, tube: f64, radial: usize, tubular: usize, arc: f64) -> Geometry {
		let theta_length = math::PI * 2.0;
		let mut vertices = Vec::new();
		let mut indices = Vec::new();
		for j in 0..=radial {
			let v = (j as f64 / radial as f64) * theta_length;
			for i in 0..=tubular {
				let u = i as f64 / tubular as f64 * arc;
				vertices.extend([(radius + tube * math::cos(v)) * math::cos(u), (radius + tube * math::cos(v)) * math::sin(u), tube * math::sin(v)]);
			}
		}
		for j in 1..=radial {
			for i in 1..=tubular {
				let a = (tubular + 1) * j + i - 1;
				let b = (tubular + 1) * (j - 1) + i - 1;
				let c = (tubular + 1) * (j - 1) + i;
				let d = (tubular + 1) * j + i;
				indices.extend([a, b, d, b, c, d]);
			}
		}
		Geometry::new(vertices, indices)
	}

	/// `new PlaneGeometry(width, height)` (one segment each way).
	pub fn plane(width: f64, height: f64) -> Geometry {
		let (wh, hh) = (width / 2.0, height / 2.0);
		let (grid_x, grid_y) = (1usize, 1usize);
		let (sw, sh) = (width / grid_x as f64, height / grid_y as f64);
		let mut vertices = Vec::new();
		for iy in 0..=grid_y {
			let y = iy as f64 * sh - hh;
			for ix in 0..=grid_x {
				let x = ix as f64 * sw - wh;
				vertices.extend([x, -y, 0.0]);
			}
		}
		let gx1 = grid_x + 1;
		let mut indices = Vec::new();
		for iy in 0..grid_y {
			for ix in 0..grid_x {
				let a = ix + gx1 * iy;
				let b = ix + gx1 * (iy + 1);
				let c = (ix + 1) + gx1 * (iy + 1);
				let d = (ix + 1) + gx1 * iy;
				indices.extend([a, b, d, b, c, d]);
			}
		}
		Geometry::new(vertices, indices)
	}

	/// `new SphereGeometry(radius, widthSegments, heightSegments)`.
	pub fn sphere(radius: f64, width_segments: usize, height_segments: usize) -> Geometry {
		let theta_length = math::PI;
		let theta_end = theta_length.min(math::PI);
		let mut grid: Vec<Vec<usize>> = Vec::new();
		let mut vertices = Vec::new();
		let mut index = 0;
		for iy in 0..=height_segments {
			let mut row = Vec::new();
			let v = iy as f64 / height_segments as f64;
			let theta = v * theta_length;
			let y = radius * math::cos(theta);
			let ring = math::sqrt(radius * radius - y * y);
			for ix in 0..=width_segments {
				let u = ix as f64 / width_segments as f64;
				let phi = u * math::PI * 2.0;
				vertices.extend([-ring * math::cos(phi), y, ring * math::sin(phi)]);
				row.push(index);
				index += 1;
			}
			grid.push(row);
		}
		let mut indices = Vec::new();
		for iy in 0..height_segments {
			for ix in 0..width_segments {
				let a = grid[iy][ix + 1];
				let b = grid[iy][ix];
				let c = grid[iy + 1][ix];
				let d = grid[iy + 1][ix + 1];
				if iy != 0 {
					indices.extend([a, b, d]);
				}
				if iy != height_segments - 1 || theta_end < math::PI {
					indices.extend([b, c, d]);
				}
			}
		}
		Geometry::new(vertices, indices)
	}
}

/// Which faces a material lets a ray hit (`material.side`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
	Front,
	Double,
}

/// One pickable mesh: its geometry, world matrix, layers mask, material side, and the key it answers with.
#[derive(Debug, Clone)]
pub struct Mesh {
	pub geometry: std::rc::Rc<Geometry>,
	pub world: M4,
	pub layers: u32,
	pub side: Side,
	pub key: String,
}

#[derive(Debug, Clone)]
pub struct Hit {
	pub distance: f64,
	pub point: V3,
	/// Index of the mesh in the list given.
	pub mesh: usize,
}

/// `Mesh.raycast` for one mesh (near 0, far infinity).
fn raycast_mesh(ray: &Ray, mesh: &Mesh, i: usize, out: &mut Vec<Hit>) {
	let g = &mesh.geometry;
	let center = apply_m4(g.sphere.0, &mesh.world);
	let e = &mesh.world;
	let sxs = e[0] * e[0] + e[1] * e[1] + e[2] * e[2];
	let sys = e[4] * e[4] + e[5] * e[5] + e[6] * e[6];
	let szs = e[8] * e[8] + e[9] * e[9] + e[10] * e[10];
	let radius = g.sphere.1 * math::sqrt(sxs.max(sys).max(szs));
	if distance_sq(ray.origin, center) > radius * radius && ray.intersect_sphere(center, radius).is_none() {
		return;
	}
	let inverse = invert(&mesh.world);
	let local = ray.apply_m4(&inverse);
	for tri in g.index.chunks(3) {
		let (a, b, c) = (g.positions[tri[0]], g.positions[tri[1]], g.positions[tri[2]]);
		let Some(point) = local.intersect_triangle(a, b, c, mesh.side == Side::Front) else { continue };
		let world = apply_m4(point, &mesh.world);
		let distance = distance(ray.origin, world);
		out.push(Hit { distance, point: world, mesh: i });
	}
}

/// `raycaster.intersectObjects(meshes)` with `raycaster.layers` = `layers`: every hit, nearest first (a stable sort,
/// as Array.prototype.sort is).
pub fn intersect(ray: &Ray, meshes: &[Mesh], layers: u32) -> Vec<Hit> {
	let mut out = Vec::new();
	for (i, m) in meshes.iter().enumerate() {
		if m.layers & layers != 0 {
			raycast_mesh(ray, m, i, &mut out);
		}
	}
	out.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap_or(std::cmp::Ordering::Equal));
	out
}

// ---------------------------------------------------------------- object-gizmo.jsx pickObject over the scene's draw

use crate::scene::SceneDraw;
use cc_doc::json::Value;
use cc_gpu::frame::{Material, Side as GpuSide, Topology};

fn material_side(m: &Material) -> GpuSide {
	match m {
		Material::Standard { base, .. }
		| Material::Physical { base, .. }
		| Material::Basic { base, .. }
		| Material::Normal { base, .. }
		| Material::Matcap { base, .. }
		| Material::Line { base, .. }
		| Material::Sprite { base, .. }
		| Material::Program { base, .. } => base.side,
	}
}

/// One mesh item of the draw under a ray (the first material's side; a three.js Mesh with one material).
fn raycast_item(ray: &Ray, draw: &SceneDraw, i: usize, out: &mut Vec<Hit>) {
	let item = &draw.list.items[i];
	let Some(mesh) = draw.list.meshes.get(item.mesh.0 as usize) else { return };
	if !matches!(mesh.topology, None | Some(Topology::Triangles)) {
		return;
	}
	// three.js casts through matrixWorld in doubles: the item's world before the draw list's f32 cast
	let world: M4 = draw.info[i].world;
	let positions: Vec<V3> = mesh.positions.iter().map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]).collect();
	let index: Vec<usize> = if mesh.indices.is_empty() { (0..positions.len()).collect() } else { mesh.indices.iter().map(|i| *i as usize).collect() };
	let side = item.materials.first().and_then(|m| draw.list.materials.get(m.0 as usize)).map_or(GpuSide::Front, material_side);
	let geometry = Geometry::new_exact(positions, index);
	let m = Mesh { geometry: std::rc::Rc::new(geometry), world, layers: u32::MAX, side: if side == GpuSide::Double { Side::Double } else { Side::Front }, key: String::new() };
	let before = out.len();
	if side == GpuSide::Back {
		// BackSide: the triangle wound the other way, culled
		let mut flipped = (*m.geometry).clone();
		for t in flipped.index.chunks_mut(3) {
			t.swap(0, 2);
		}
		let m = Mesh { geometry: std::rc::Rc::new(flipped), ..m };
		raycast_mesh(ray, &m, i, out);
	} else {
		raycast_mesh(ray, &m, i, out);
	}
	let _ = before;
}

fn is_mesh(kind: &str) -> bool {
	matches!(kind, "Mesh" | "SkinnedMesh" | "InstancedMesh")
}

/// `pickObject()`: the nearest mesh on layer 0 and the gizmo layer's ghosts (an Empty's marker, the camera ghost, the
/// sun), as the id the selection takes (`<object id>`, `char:<pick>`, `__shotcam__`, `__keylight__`) or None.
pub fn pick_object(ray: &Ray, draw: &SceneDraw) -> Option<String> {
	let mut hits = Vec::new();
	for (i, info) in draw.info.iter().enumerate() {
		if info.layers & 1 != 0 && is_mesh(&info.kind) {
			raycast_item(ray, draw, i, &mut hits);
		}
	}
	hits.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap_or(std::cmp::Ordering::Equal));
	let hit = hits.first().cloned();
	let mut ghosts = Vec::new();
	for (i, info) in draw.info.iter().enumerate() {
		if info.layers & (1 << 5) != 0 && is_mesh(&info.kind) {
			raycast_item(ray, draw, i, &mut ghosts);
		}
	}
	ghosts.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap_or(std::cmp::Ordering::Equal));
	let mut ghost: Option<(String, bool, f64)> = None;
	for g in &ghosts {
		let owner = &draw.info[g.mesh].owner;
		if owner.get("emptyPick").is_some() {
			if let Some(id) = owner.get("sceneObjectId").and_then(Value::as_str) {
				ghost = Some((id.to_string(), true, g.distance));
				break;
			}
		}
		if owner.get("shotCameraPick").is_some() {
			ghost = Some(("__shotcam__".into(), false, g.distance));
			break;
		}
		if owner.get("keyLightPick").is_some() {
			ghost = Some(("__keylight__".into(), false, g.distance));
			break;
		}
	}
	if let Some((id, empty, distance)) = ghost {
		if empty || hit.as_ref().map_or(true, |h| distance < h.distance) {
			return Some(id);
		}
	}
	let hit = hit?;
	let owner = &draw.info[hit.mesh].owner;
	if let Some(id) = owner.get("sceneObjectId").and_then(Value::as_str) {
		return Some(id.to_string());
	}
	owner.get("characterPick").and_then(Value::as_str).map(|c| format!("char:{c}"))
}
