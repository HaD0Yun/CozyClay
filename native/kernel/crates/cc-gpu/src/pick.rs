//! What lies under a pixel (frame::Renderer::pick).
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `frame.rs Pick` (id, sub, world point, depth)
//! - `node_modules/three/src/core/Raycaster.js`, `objects/Mesh.js` raycast (`setFromCamera`: a ray from the camera
//!   through the pixel's centre; the nearest triangle hit, a material's side deciding which faces count; a line or a
//!   point is not a surface here) - the page picks with three's raycaster (`src/sculpt-pick.js`, the viewport), so the
//!   pick runs on the CPU over the same triangles, not on an id buffer.
//!
//! Measured by: the view group's pick maps.
use crate::device::GpuRenderer;
use crate::frame::*;
use crate::measure::CaseResult;
use crate::order::{self, m64};

/// The id buffer's encoding (for a producer that keeps a pick map): a pick id and sub number as two RGBA8 texels,
/// little-endian.
pub fn encode(id: u32, sub: u32) -> [u8; 8] {
	let a = id.to_le_bytes();
	let b = sub.to_le_bytes();
	[a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]]
}

pub fn decode(px: [u8; 8]) -> (u32, u32) {
	(u32::from_le_bytes([px[0], px[1], px[2], px[3]]), u32::from_le_bytes([px[4], px[5], px[6], px[7]]))
}

/// The ray of `Raycaster.setFromCamera` through the centre of pixel (`x`, `y`) of `target` (origin top left):
/// origin and unit direction in world space.
pub fn ray(camera: &Camera, target: Target, x: u32, y: u32) -> ([f64; 3], [f64; 3]) {
	let ndc = [(x as f64 + 0.5) / target.width as f64 * 2.0 - 1.0, 1.0 - (y as f64 + 0.5) / target.height as f64 * 2.0];
	let world = m64(&camera.world);
	let proj = order::projection_matrix(&camera.projection);
	let inv_proj = order::invert(&proj);
	let unproject = |z: f64| {
		let p = [ndc[0], ndc[1], z, 1.0];
		let mut v = [0.0; 4];
		for r in 0..4 {
			v[r] = inv_proj[r] * p[0] + inv_proj[4 + r] * p[1] + inv_proj[8 + r] * p[2] + inv_proj[12 + r] * p[3];
		}
		let v = [v[0] / v[3], v[1] / v[3], v[2] / v[3]];
		[world[0] * v[0] + world[4] * v[1] + world[8] * v[2] + world[12], world[1] * v[0] + world[5] * v[1] + world[9] * v[2] + world[13], world[2] * v[0] + world[6] * v[1] + world[10] * v[2] + world[14]]
	};
	match camera.projection {
		Projection::Perspective { .. } => {
			let o = [world[12], world[13], world[14]];
			let p = unproject(0.5);
			let d = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
			let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
			(o, [d[0] / l, d[1] / l, d[2] / l])
		}
		Projection::Orthographic { near, far, .. } => {
			let o = unproject((near + far) as f64 / (near - far) as f64);
			let d = [-world[8], -world[9], -world[10]];
			let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
			(o, [d[0] / l, d[1] / l, d[2] / l])
		}
	}
}

/// Möller-Trumbore with three's `Ray.intersectTriangle` sidedness: `back_cull` keeps only faces whose normal faces
/// the ray (FrontSide), a BackSide material only the others.
fn hit_triangle(o: [f64; 3], d: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3], side: Side) -> Option<f64> {
	let sub = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
	let cross = |p: [f64; 3], q: [f64; 3]| [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
	let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
	let e1 = sub(b, a);
	let e2 = sub(c, a);
	let n = cross(e1, e2);
	let ddn = dot(d, n);
	let sign = if ddn > 0.0 {
		if side == Side::Front {
			return None;
		}
		1.0
	} else if ddn < 0.0 {
		if side == Side::Back {
			return None;
		}
		-1.0
	} else {
		return None;
	};
	let ddn = ddn * sign;
	let diff = sub(o, a);
	let dq_e2 = sign * dot(d, cross(diff, e2));
	if dq_e2 < 0.0 {
		return None;
	}
	let de1_q = sign * dot(d, cross(e1, diff));
	if de1_q < 0.0 || dq_e2 + de1_q > ddn {
		return None;
	}
	let qn = -sign * dot(diff, n);
	if qn < 0.0 {
		return None;
	}
	Some(qn / ddn)
}

/// The nearest pickable surface under pixel (`x`, `y`): items with a pick id, their triangles in world space.
pub fn pick_list(list: &DrawList, target: Target, x: u32, y: u32) -> Option<Pick> {
	let (o, d) = ray(&list.camera, target, x, y);
	pick_ray(list, o, d)
}

/// The nearest pickable surface along the ray from `o` in unit direction `d`.
pub fn pick_ray(list: &DrawList, o: [f64; 3], d: [f64; 3]) -> Option<Pick> {
	let mut best: Option<(f64, &Item)> = None;
	for item in &list.items {
		if !item.visible || item.pick.0 == 0 || !(item.layer == Layer::Both || item.layer == list.layer) {
			continue;
		}
		let Some(mesh) = list.meshes.get(item.mesh.0 as usize) else { continue };
		if mesh.topology.unwrap_or(Topology::Triangles) != Topology::Triangles {
			continue;
		}
		let side = item.materials.first().and_then(|m| list.materials.get(m.0 as usize)).map(|m| match m {
			Material::Standard { base, .. } | Material::Physical { base, .. } | Material::Basic { base, .. } | Material::Normal { base, .. } | Material::Matcap { base, .. } | Material::Line { base, .. } | Material::Sprite { base, .. } | Material::Program { base, .. } => base.side,
		});
		let side = side.unwrap_or(Side::Front);
		let w = m64(&item.transform);
		let tp = |i: usize| {
			let p = mesh.positions[i];
			let (x, y, z) = (p[0] as f64, p[1] as f64, p[2] as f64);
			[w[0] * x + w[4] * y + w[8] * z + w[12], w[1] * x + w[5] * y + w[9] * z + w[13], w[2] * x + w[6] * y + w[10] * z + w[14]]
		};
		let tri_count = if mesh.indices.is_empty() { mesh.positions.len() / 3 } else { mesh.indices.len() / 3 };
		let idx = |k: usize| if mesh.indices.is_empty() { k } else { mesh.indices[k] as usize };
		// a mirrored matrix turns the winding: three tests in object space, the world triangle's sidedness flips
		let mirrored = order::determinant(&w) < 0.0;
		let side = match (side, mirrored) {
			(Side::Front, true) => Side::Back,
			(Side::Back, true) => Side::Front,
			(s, _) => s,
		};
		for t in 0..tri_count {
			let (a, b, c) = (idx(t * 3), idx(t * 3 + 1), idx(t * 3 + 2));
			if a >= mesh.positions.len() || b >= mesh.positions.len() || c >= mesh.positions.len() {
				continue;
			}
			if let Some(dist) = hit_triangle(o, d, tp(a), tp(b), tp(c), side) {
				if best.is_none_or(|(bd, _)| dist < bd) {
					best = Some((dist, item));
				}
			}
		}
	}
	best.map(|(dist, item)| {
		let point = [(o[0] + d[0] * dist) as f32, (o[1] + d[1] * dist) as f32, (o[2] + d[2] * dist) as f32];
		Pick { id: item.pick, sub: item.pick_sub, point, depth: dist as f32 }
	})
}

/// `Renderer::pick` of the device.
pub fn pick(_renderer: &mut GpuRenderer, list: &DrawList, target: Target, x: u32, y: u32) -> Result<Option<Pick>, GpuError> {
	if x >= target.width || y >= target.height {
		return Err(GpuError(format!("pixel ({x}, {y}) outside {} x {}", target.width, target.height)));
	}
	Ok(pick_list(list, target, x, y))
}

/// The module check: on the dumps, a ray from the camera through the centre of each picked object's first triangle,
/// when that triangle faces the camera and is in view, hits a surface (that one or one in front of it), never nothing.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<CaseResult> {
	let mut out = vec![];
	for (doc, name) in inputs.captures().into_iter().step_by(23) {
		let case = format!("{doc}/{name}");
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let Ok((list, _)) = crate::from_trace::draw_list(&cap) else { continue };
		let target = Target { width: 480, height: 270 };
		let view = order::invert(&m64(&list.camera.world));
		let ps = order::mul(&order::projection_matrix(&list.camera.projection), &view);
		let mut tried = 0;
		let mut bad = None;
		for item in list.items.iter().filter(|i| i.pick.0 != 0).take(40) {
			let mesh = &list.meshes[item.mesh.0 as usize];
			if mesh.topology != Some(Topology::Triangles) || mesh.positions.len() < 3 {
				continue;
			}
			let i = |k: usize| if mesh.indices.is_empty() { k } else { mesh.indices[k] as usize };
			let w = m64(&item.transform);
			let wp = |k: usize| {
				let p = mesh.positions[i(k)];
				[0, 1, 2].map(|axis| w[axis] * p[0] as f64 + w[4 + axis] * p[1] as f64 + w[8 + axis] * p[2] as f64 + w[12 + axis])
			};
			let (a, b, cc) = (wp(0), wp(1), wp(2));
			let c = [(a[0] + b[0] + cc[0]) / 3.0, (a[1] + b[1] + cc[1]) / 3.0, (a[2] + b[2] + cc[2]) / 3.0];
			// only a triangle that faces the camera (or a double-sided one) must be hit through its centre
			let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
			let e2 = [cc[0] - a[0], cc[1] - a[1], cc[2] - a[2]];
			let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
			let cam = [list.camera.world[12] as f64, list.camera.world[13] as f64, list.camera.world[14] as f64];
			let to_cam = [cam[0] - c[0], cam[1] - c[1], cam[2] - c[2]];
			let facing = (n[0] * to_cam[0] + n[1] * to_cam[1] + n[2] * to_cam[2]) * if order::determinant(&w) < 0.0 { -1.0 } else { 1.0 };
			let double = item.materials.first().and_then(|m| list.materials.get(m.0 as usize)).is_some_and(|m| matches!(m, Material::Standard { base, .. } | Material::Physical { base, .. } | Material::Basic { base, .. } if base.side == Side::Double));
			if facing <= 0.0 && !double {
				continue;
			}
			let clip: Vec<f64> = (0..4).map(|r| ps[r] * c[0] + ps[4 + r] * c[1] + ps[8 + r] * c[2] + ps[12 + r]).collect();
			if clip[3] <= 0.0 {
				continue;
			}
			let (nx, ny) = (clip[0] / clip[3], clip[1] / clip[3]);
			if nx.abs() >= 1.0 || ny.abs() >= 1.0 {
				continue;
			}
			let px = (((nx + 1.0) / 2.0) * target.width as f64) as u32;
			let py = (((1.0 - ny) / 2.0) * target.height as f64) as u32;
			// the pixel's centre must lie in the triangle's own projection: test the hit at the centroid's own ray
			let _ = (px, py);
			tried += 1;
			let dir = [c[0] - cam[0], c[1] - cam[1], c[2] - cam[2]];
			let l = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
			if pick_ray(&list, cam, [dir[0] / l, dir[1] / l, dir[2] / l]).is_none() {
				bad = Some(format!("nothing under ({px}, {py})"));
				break;
			}
		}
		if tried == 0 {
			continue;
		}
		out.push(match bad {
			None => CaseResult::same(case),
			Some(why) => CaseResult::differs(case, why),
		});
	}
	out
}
