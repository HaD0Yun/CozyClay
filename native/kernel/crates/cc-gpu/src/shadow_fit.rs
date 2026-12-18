//! The key light's shadow fitted to the set.
//!
//! Lane `picture-light` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-shadow-fit.js 137 (followSet, fitKeyShadow)`
//! - three r187 `LightShadow.updateMatrices` (the stock orientation from the light toward its target, the shadow
//!   matrix), `Object3D.lookAt` / `Matrix4.lookAt`, `Quaternion.setFromRotationMatrix`, `Matrix4.compose`,
//!   `OrthographicCamera.updateProjectionMatrix`, `Frustum.setFromProjectionMatrix`, `Plane.applyMatrix4`,
//!   `BufferGeometry.computeBoundingSphere`, `InstancedMesh.computeBoundingSphere`, `Sphere.applyMatrix4`
//!
//! Measured by: the key light's shadow camera and matrix after each dump's draw (`after.shadows`: projection, view,
//! matrix), fitted from the dump's camera and its shadow casters.
use crate::measure::{same_num, CaseResult};
use crate::order::{frustum, mul, M};
use crate::trace::{Capture, Dump, Node, Owner};

pub const SHADOW_MAP_SIZE: f64 = 2048.0;
const REFERENCE_TEXEL: f64 = 28.0 / SHADOW_MAP_SIZE;
const BIAS_METRES: f64 = 0.0006 * 59.5;
pub const SHADOW_REACH: f64 = 80.0;
const HALF_SIZES: [f64; 9] = [14.0, 16.0, 20.0, 24.0, 28.0, 32.0, 40.0, 48.0, 60.0];
const PAD: f64 = 0.5;
const BONE_PAD: f64 = 0.35;

// ---------------------------------------------------------------------------------------------------------------
// three's math, in f64 as JS

fn apply4(m: &M, p: [f64; 3]) -> [f64; 3] {
	let w = 1.0 / (m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15]);
	[(m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) * w, (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) * w, (m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]) * w]
}
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn normalize(a: [f64; 3]) -> [f64; 3] {
	let l = dot(a, a).sqrt();
	// three's normalize: divideScalar(length || 1), which multiplies by the reciprocal
	let d = 1.0 / if l == 0.0 { 1.0 } else { l };
	a.map(|x| x * d)
}

/// three r187's `Matrix4.invert` (the gl-matrix form; zero for a singular matrix).
pub fn invert(m: &M) -> M {
	let (n11, n21, n31, n41) = (m[0], m[1], m[2], m[3]);
	let (n12, n22, n32, n42) = (m[4], m[5], m[6], m[7]);
	let (n13, n23, n33, n43) = (m[8], m[9], m[10], m[11]);
	let (n14, n24, n34, n44) = (m[12], m[13], m[14], m[15]);
	let t1 = n11 * n22 - n21 * n12;
	let t2 = n11 * n32 - n31 * n12;
	let t3 = n11 * n42 - n41 * n12;
	let t4 = n21 * n32 - n31 * n22;
	let t5 = n21 * n42 - n41 * n22;
	let t6 = n31 * n42 - n41 * n32;
	let t7 = n13 * n24 - n23 * n14;
	let t8 = n13 * n34 - n33 * n14;
	let t9 = n13 * n44 - n43 * n14;
	let t10 = n23 * n34 - n33 * n24;
	let t11 = n23 * n44 - n43 * n24;
	let t12 = n33 * n44 - n43 * n34;
	let det = t1 * t12 - t2 * t11 + t3 * t10 + t4 * t9 - t5 * t8 + t6 * t7;
	if det == 0.0 {
		return [0.0; 16];
	}
	let d = 1.0 / det;
	[
		(n22 * t12 - n32 * t11 + n42 * t10) * d,
		(n31 * t11 - n21 * t12 - n41 * t10) * d,
		(n24 * t6 - n34 * t5 + n44 * t4) * d,
		(n33 * t5 - n23 * t6 - n43 * t4) * d,
		(n32 * t9 - n12 * t12 - n42 * t8) * d,
		(n11 * t12 - n31 * t9 + n41 * t8) * d,
		(n34 * t3 - n14 * t6 - n44 * t2) * d,
		(n13 * t6 - n33 * t3 + n43 * t2) * d,
		(n12 * t11 - n22 * t9 + n42 * t7) * d,
		(n21 * t9 - n11 * t11 - n41 * t7) * d,
		(n14 * t5 - n24 * t3 + n44 * t1) * d,
		(n23 * t3 - n13 * t5 - n43 * t1) * d,
		(n22 * t8 - n12 * t10 - n32 * t7) * d,
		(n11 * t10 - n21 * t8 + n31 * t7) * d,
		(n24 * t2 - n14 * t4 - n34 * t1) * d,
		(n13 * t4 - n23 * t2 + n33 * t1) * d,
	]
}

/// The determinant of a column-major matrix's upper 3 x 3 (three's `Matrix4.determinant` of an affine matrix).
pub fn det3(m: &[f64; 16]) -> f64 {
	crate::order::determinant(m)
}

/// three's `Quaternion.setFromRotationMatrix` of a column-major 3 x 3 (`r[col * 3 + row]`).
pub fn quat_from_rotation(r: &[f64; 9]) -> [f64; 4] {
	let (m11, m12, m13) = (r[0], r[3], r[6]);
	let (m21, m22, m23) = (r[1], r[4], r[7]);
	let (m31, m32, m33) = (r[2], r[5], r[8]);
	let trace = m11 + m22 + m33;
	if trace > 0.0 {
		let s = 0.5 / (trace + 1.0).sqrt();
		[(m32 - m23) * s, (m13 - m31) * s, (m21 - m12) * s, 0.25 / s]
	} else if m11 > m22 && m11 > m33 {
		let s = 2.0 * (1.0 + m11 - m22 - m33).sqrt();
		[0.25 * s, (m12 + m21) / s, (m13 + m31) / s, (m32 - m23) / s]
	} else if m22 > m33 {
		let s = 2.0 * (1.0 + m22 - m11 - m33).sqrt();
		[(m12 + m21) / s, 0.25 * s, (m23 + m32) / s, (m13 - m31) / s]
	} else {
		let s = 2.0 * (1.0 + m33 - m11 - m22).sqrt();
		[(m13 + m31) / s, (m23 + m32) / s, 0.25 * s, (m21 - m12) / s]
	}
}

/// three's `Matrix4.compose(position, quaternion, scale 1)`.
fn compose(p: [f64; 3], q: [f64; 4]) -> M {
	let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
	let (x2, y2, z2) = (x + x, y + y, z + z);
	let (xx, xy, xz) = (x * x2, x * y2, x * z2);
	let (yy, yz, zz) = (y * y2, y * z2, z * z2);
	let (wx, wy, wz) = (w * x2, w * y2, w * z2);
	[1.0 - (yy + zz), xy + wz, xz - wy, 0.0, xy - wz, 1.0 - (xx + zz), yz + wx, 0.0, xz + wy, yz - wx, 1.0 - (xx + yy), 0.0, p[0], p[1], p[2], 1.0]
}

/// three's camera `lookAt(target)` from `eye` (up +y), then `updateMatrixWorld`: (matrixWorld, matrixWorldInverse).
pub fn look_at(eye: [f64; 3], target: [f64; 3]) -> (M, M) {
	let up = [0.0, 1.0, 0.0];
	let mut z = sub(eye, target);
	if dot(z, z) == 0.0 {
		z[2] = 1.0;
	}
	z = normalize(z);
	let mut x = cross(up, z);
	if dot(x, x) == 0.0 {
		if up[2].abs() == 1.0 {
			z[0] += 0.0001;
		} else {
			z[2] += 0.0001;
		}
		z = normalize(z);
		x = cross(up, z);
	}
	x = normalize(x);
	let y = cross(z, x);
	let q = quat_from_rotation(&[x[0], x[1], x[2], y[0], y[1], y[2], z[0], z[1], z[2]]);
	let world = compose(eye, q);
	(world, invert(&world))
}

/// three's `makeOrthographic` through `OrthographicCamera.updateProjectionMatrix` (zoom 1, no view).
pub fn ortho_projection(left: f64, right: f64, top: f64, bottom: f64, near: f64, far: f64) -> M {
	let dx = (right - left) / 2.0;
	let dy = (top - bottom) / 2.0;
	let cx = (right + left) / 2.0;
	let cy = (top + bottom) / 2.0;
	let (l, r, t, b) = (cx - dx, cx + dx, cy + dy, cy - dy);
	let w = 1.0 / (r - l);
	let h = 1.0 / (t - b);
	let p = 1.0 / (far - near);
	let x = (r + l) * w;
	let y = (t + b) * h;
	let z = (far + near) * p;
	[2.0 * w, 0.0, 0.0, 0.0, 0.0, 2.0 * h, 0.0, 0.0, 0.0, 0.0, -2.0 * p, 0.0, -x, -y, -z, 1.0]
}

/// The shadow matrix (texture space) of a shadow camera: three's bias matrix times projection times view.
pub fn shadow_matrix(projection: &M, view: &M) -> M {
	let bias: M = [0.5, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.5, 0.5, 0.5, 1.0];
	mul(&bias, &mul(projection, view))
}

/// A plane (normal, constant) through `matrix` (three's `Plane.applyMatrix4`).
fn plane_apply(p: [f64; 4], m: &M) -> [f64; 4] {
	let n = [p[0], p[1], p[2]];
	let point = apply4(m, n.map(|x| x * -p[3]));
	let nm = crate::order::normal_matrix(m);
	let normal = normalize([nm[0] * n[0] + nm[3] * n[1] + nm[6] * n[2], nm[1] * n[0] + nm[4] * n[1] + nm[7] * n[2], nm[2] * n[0] + nm[5] * n[1] + nm[8] * n[2]]);
	[normal[0], normal[1], normal[2], -dot(point, normal)]
}

// ---------------------------------------------------------------------------------------------------------------
// stage-shadow-fit.js

/// The draw's camera as the fit reads it.
#[derive(Debug, Clone)]
pub struct FitCamera {
	pub perspective: bool,
	pub world: M,
	pub world_inverse: M,
	pub projection: M,
	pub far: f64,
	pub layers: u32,
}

/// One shadow caster as the fit reads it: a world sphere (a mesh's bounding sphere) or a bone's place (pad
/// BONE_PAD), and its layers.
#[derive(Debug, Clone)]
pub struct Caster {
	pub centre: [f64; 3],
	pub radius: f64,
	pub layers: u32,
}

/// The key's shadow camera: orthographic bounds and depth range, with the radius, normal bias and bias the fit set.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyShadow {
	pub left: f64,
	pub right: f64,
	pub top: f64,
	pub bottom: f64,
	pub near: f64,
	pub far: f64,
	pub radius: f64,
	pub normal_bias: f64,
	pub bias: f64,
	pub projection: M,
	pub view: M,
	pub matrix: M,
}

struct Seen {
	x0: f64,
	x1: f64,
	y0: f64,
	y1: f64,
	planes: Vec<[f64; 4]>,
}

fn view_volume(cam: &FitCamera, view: &M) -> Option<Seen> {
	if !cam.perspective {
		return None;
	}
	let inverse = invert(&cam.projection);
	let eye = [cam.world[12], cam.world[13], cam.world[14]];
	let scale = 1f64.min(SHADOW_REACH / cam.far);
	let mut s = Seen { x0: f64::INFINITY, x1: f64::NEG_INFINITY, y0: f64::INFINITY, y1: f64::NEG_INFINITY, planes: vec![] };
	for x in [-1.0, 1.0] {
		for y in [-1.0, 1.0] {
			for z in [-1.0, 1.0] {
				let mut c = apply4(&cam.world, apply4(&inverse, [x, y, z]));
				if z == 1.0 {
					c = [0, 1, 2].map(|i| (c[i] - eye[i]) * scale + eye[i]);
				}
				let c = apply4(view, c);
				s.x0 = s.x0.min(c[0]);
				s.x1 = s.x1.max(c[0]);
				s.y0 = s.y0.min(c[1]);
				s.y1 = s.y1.max(c[1]);
			}
		}
	}
	let planes = frustum(&mul(&cam.projection, &cam.world_inverse));
	let fwd = normalize([-cam.world[8], -cam.world[9], -cam.world[10]]);
	let normal = fwd.map(|x| -x);
	let reach = SHADOW_REACH.min(cam.far);
	let point = [0, 1, 2].map(|i| normal[i] * -reach + eye[i]);
	let reach_plane = [normal[0], normal[1], normal[2], -dot(point, normal)];
	for p in [planes[0], planes[1], planes[2], planes[3], reach_plane] {
		s.planes.push(plane_apply(p, view));
	}
	Some(s)
}

fn casts_into(seen: &Seen, at: [f64; 3], radius: f64) -> bool {
	let (mut far, mut near) = (f64::NEG_INFINITY, f64::INFINITY);
	for p in &seen.planes {
		let rest = p[0] * at[0] + p[1] * at[1] + p[3] + radius * p[0].hypot(p[1]);
		if p[2].abs() < 1e-6 {
			if rest < 0.0 {
				return false;
			}
		} else if p[2] > 0.0 {
			far = far.max(-rest / p[2]);
		} else {
			near = near.min(-rest / p[2]);
		}
	}
	far <= near && at[2] + radius >= far
}

/// `fitKeyShadow(light, camera)`: the key's shadow box for a draw through `camera`. `light_position` and `target` are
/// world points; `user_radius` / `user_normal_bias` the light's userData (stage-lighting.js shadowRadius /
/// shadowNormalBias at the reference density); `previous` the box the shadow camera held before (kept when no caster
/// can cast into the view, as the JS returns early); `previous_shadow` its radius, normal bias and bias then.
pub fn fit_key_shadow(light_position: [f64; 3], target: [f64; 3], camera: &FitCamera, casters: &[Caster], user_radius: Option<f64>, user_normal_bias: Option<f64>, previous: [f64; 6], previous_shadow: [f64; 3]) -> KeyShadow {
	let (_, view) = look_at(light_position, target);
	let seen = view_volume(camera, &view);
	let mut bx: Option<[f64; 6]> = None;
	for c in casters {
		if camera.layers & c.layers == 0 {
			continue;
		}
		let p = apply4(&view, c.centre);
		if let Some(s) = &seen {
			if !casts_into(s, p, c.radius) {
				continue;
			}
		}
		let b = bx.get_or_insert([f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY]);
		let r = c.radius;
		b[0] = b[0].min(p[0] - r);
		b[1] = b[1].max(p[0] + r);
		b[2] = b[2].min(p[1] - r);
		b[3] = b[3].max(p[1] + r);
		b[4] = b[4].min(p[2] - r);
		b[5] = b[5].max(p[2] + r);
	}
	let Some(c) = bx else {
		let [left, right, top, bottom, near, far] = previous;
		let projection = ortho_projection(left, right, top, bottom, near, far);
		return KeyShadow { left, right, top, bottom, near, far, radius: previous_shadow[0], normal_bias: previous_shadow[1], bias: previous_shadow[2], projection, view, matrix: shadow_matrix(&projection, &view) };
	};
	let x0 = c[0].max(seen.as_ref().map(|s| s.x0).unwrap_or(f64::NEG_INFINITY));
	let x1 = c[1].min(seen.as_ref().map(|s| s.x1).unwrap_or(f64::INFINITY));
	let y0 = c[2].max(seen.as_ref().map(|s| s.y0).unwrap_or(f64::NEG_INFINITY));
	let y1 = c[3].min(seen.as_ref().map(|s| s.y1).unwrap_or(f64::INFINITY));
	let need = (x1 - x0).max(y1 - y0) / 2.0 + PAD;
	let half = HALF_SIZES.iter().copied().find(|&s| s >= need).unwrap_or(60.0);
	let texel = (2.0 * half) / SHADOW_MAP_SIZE;
	let snap = |v: f64, step: f64| (v / step).floor() * step;
	let left = snap((x0 + x1) / 2.0 - half, texel);
	let bottom = snap((y0 + y1) / 2.0 - half, texel);
	let (right, top) = (left + 2.0 * half, bottom + 2.0 * half);
	let near = (-(c[5] + PAD)).floor();
	let far = (SHADOW_REACH - c[4]).ceil();
	let scale = texel / REFERENCE_TEXEL;
	let radius = user_radius.unwrap_or(1.0) / scale;
	let normal_bias = user_normal_bias.unwrap_or(0.02) * 1f64.max(scale);
	let bias = -(BIAS_METRES * 1f64.max(scale)) / (far - near);
	let projection = ortho_projection(left, right, top, bottom, near, far);
	KeyShadow { left, right, top, bottom, near, far, radius, normal_bias, bias, projection, view, matrix: shadow_matrix(&projection, &view) }
}

/// three's `computeBoundingSphere` of a position array (x, y, z triples, f32 values in f64).
pub fn sphere_of(positions: &[f64]) -> Option<([f64; 3], f64)> {
	if positions.len() < 3 {
		return None;
	}
	let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for p in positions.chunks_exact(3) {
		for k in 0..3 {
			min[k] = min[k].min(p[k]);
			max[k] = max[k].max(p[k]);
		}
	}
	let c = [0, 1, 2].map(|k| (min[k] + max[k]) * 0.5);
	let mut r2 = 0f64;
	for p in positions.chunks_exact(3) {
		let d = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
		r2 = r2.max(dot(d, d));
	}
	Some((c, r2.sqrt()))
}

/// `Sphere.applyMatrix4`.
pub fn sphere_apply(s: ([f64; 3], f64), m: &M) -> ([f64; 3], f64) {
	let sx = m[0] * m[0] + m[1] * m[1] + m[2] * m[2];
	let sy = m[4] * m[4] + m[5] * m[5] + m[6] * m[6];
	let sz = m[8] * m[8] + m[9] * m[9] + m[10] * m[10];
	(apply4(m, s.0), s.1 * sx.max(sy).max(sz).sqrt())
}

/// `Sphere.union` (three's `expandByPoint` on both ends).
pub fn sphere_union(a: Option<([f64; 3], f64)>, b: ([f64; 3], f64)) -> ([f64; 3], f64) {
	let Some(mut a) = a else { return b };
	if a.1 < 0.0 {
		return b;
	}
	if a.0 == b.0 {
		a.1 = a.1.max(b.1);
		return a;
	}
	let dir = normalize(sub(b.0, a.0));
	for p in [[b.0[0] + dir[0] * b.1, b.0[1] + dir[1] * b.1, b.0[2] + dir[2] * b.1], [b.0[0] - dir[0] * b.1, b.0[1] - dir[1] * b.1, b.0[2] - dir[2] * b.1]] {
		let d = sub(p, a.0);
		let l2 = dot(d, d);
		if l2 > a.1 * a.1 {
			let l = l2.sqrt();
			let delta = (l - a.1) * 0.5;
			a.0 = [0, 1, 2].map(|i| a.0[i] + d[i] * (delta / l));
			a.1 += delta;
		}
	}
	a
}

/// The shadow casters of a dump as the fit sees them (`traverseVisible`: shown meshes with castShadow).
pub fn dump_casters(cap: &Capture, dump: &Dump) -> Vec<Caster> {
	let mut out = vec![];
	for node in &dump.nodes {
		if !node.shown || !node.cast_shadow || !matches!(node.kind.as_str(), "Mesh" | "SkinnedMesh" | "InstancedMesh" | "BatchedMesh") {
			continue;
		}
		if let Some(skin) = &node.skin {
			let bones = crate::trace::nums(skin.get("bones"));
			for b in bones {
				if let Some(bone) = dump.nodes.iter().find(|n| n.id == b as u32) {
					let m = bone.matrix_world;
					out.push(Caster { centre: [m[12], m[13], m[14]], radius: BONE_PAD, layers: node.layers });
				}
			}
			continue;
		}
		let Some(g) = node.geometry.as_deref().and_then(|u| cap.geometry(u)) else { continue };
		let Some(pos) = g.attribute("position").and_then(|a| a.data.values(&cap.run).ok()) else { continue };
		let item = g.attribute("position").map(|a| a.item_size as usize).unwrap_or(3);
		let triples: Vec<f64> = if item == 3 { pos } else { pos.chunks(item).flat_map(|c| [c[0], *c.get(1).unwrap_or(&0.0), *c.get(2).unwrap_or(&0.0)]).collect() };
		let Some(local) = sphere_of(&triples) else { continue };
		let sphere = if node.kind == "InstancedMesh" {
			let count = node.rec.num("count").unwrap_or(0.0) as usize;
			let mats = node.rec.get("instanceMatrix").and_then(crate::trace::Blob::from).and_then(|b| b.values(&cap.run).ok()).unwrap_or_default();
			let mut s: Option<([f64; 3], f64)> = None;
			for i in 0..count.min(mats.len() / 16) {
				let mut m = [0.0; 16];
				m.copy_from_slice(&mats[i * 16..i * 16 + 16]);
				s = Some(sphere_union(s, sphere_apply(local, &m)));
			}
			match s {
				Some(s) => sphere_apply(s, &node.matrix_world),
				None => continue,
			}
		} else {
			sphere_apply(local, &node.matrix_world)
		};
		if sphere.1.is_finite() {
			out.push(Caster { centre: sphere.0, radius: sphere.1, layers: node.layers });
		}
	}
	out
}

/// The dump's camera as the fit reads it.
pub fn dump_camera(dump: &Dump) -> FitCamera {
	let c = &dump.camera;
	FitCamera {
		perspective: c.str("type") == Some("PerspectiveCamera"),
		world: crate::trace::m4(c.get("matrixWorld")),
		world_inverse: crate::trace::m4(c.get("matrixWorldInverse")),
		projection: crate::trace::m4(c.get("projectionMatrix")),
		far: c.num("far").unwrap_or(2000.0),
		layers: c.num("layers").unwrap_or(1.0) as u32,
	}
}

/// The stage key of a dump (the shadow-casting directional light that is no record's).
pub fn key_light_node(dump: &Dump) -> Option<&Node> {
	dump.nodes.iter().find(|n| n.kind == "DirectionalLight" && n.cast_shadow && n.owner == Owner::None)
}

/// The fit for a dump's key light, from the dump alone.
pub fn fit_dump(cap: &Capture, dump: &Dump) -> Option<KeyShadow> {
	let key = key_light_node(dump)?;
	let l = key.light.as_ref()?;
	let m = key.matrix_world;
	let t = crate::trace::nums(l.get("target"));
	let cam = l.raw.path(&["shadow", "camera"]);
	let g = |k: &str| cam.and_then(|c| c.get(k)).and_then(cc_doc::json::Value::as_f64).unwrap_or(0.0);
	let sh = |k: &str| l.raw.path(&["shadow", k]).and_then(cc_doc::json::Value::as_f64).unwrap_or(0.0);
	let ud = |k: &str| key.rec.raw.path(&["userData", k]).and_then(cc_doc::json::Value::as_f64);
	Some(fit_key_shadow([m[12], m[13], m[14]], [t[0], t[1], t[2]], &dump_camera(dump), &dump_casters(cap, dump), ud("shadowRadius"), ud("shadowNormalBias"), [g("left"), g("right"), g("top"), g("bottom"), g("near"), g("far")], [sh("radius"), sh("normalBias"), sh("bias")]))
}

/// A light's shadow (matrix, projection, view, mapSize) after the capture's first draw that recorded it.
pub fn after_shadows(cap: &Capture, light: u32) -> Option<cc_doc::json::Value> {
	let key = light.to_string();
	let first = cap.dump.as_ref().and_then(|d| d.after.as_ref()).and_then(|a| a.raw.path(&["shadows", &key]).cloned());
	first.or_else(|| cap.passes.iter().find_map(|p| p.rec.raw.path(&["after", "shadows", &key]).cloned()))
}

/// The module against the JS original's records (tests/traces.rs runs it): the key's shadow after each dump's draw.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<CaseResult> {
	let mut out = vec![];
	for (doc, name) in inputs.captures() {
		let cap = match inputs.capture(&doc, &name) {
			Ok(c) => c,
			Err(e) => {
				out.push(CaseResult::differs(format!("{doc}/{name}"), e));
				continue;
			}
		};
		let Some(dump) = &cap.dump else { continue };
		let case = format!("{doc}/{name} key shadow");
		let Some(key) = key_light_node(dump) else {
			out.push(CaseResult::differs(case, "no key light in the dump"));
			continue;
		};
		// a draw that nests a draw of its own (the occlusion pass's prepass inside the scene's onBeforeRender) records the
		// whole scene at the inner draw and the shadows after the outer one: the first record that has them
		let after = after_shadows(&cap, key.id);
		let Some(after) = after else {
			out.push(CaseResult::differs(case, "no shadow after the draw"));
			continue;
		};
		let fit = fit_dump(&cap, dump).unwrap();
		let mut why = None;
		for (k, mine) in [("projection", fit.projection), ("view", fit.view), ("matrix", fit.matrix)] {
			let js = crate::trace::nums(after.get(k));
			if let Some(d) = crate::measure::first_num_diff(&mine, &js) {
				why = Some(format!("{k} {d}"));
				break;
			}
		}
		let ms = crate::trace::nums(after.get("mapSize"));
		if why.is_none() && !(ms.len() == 2 && same_num(ms[0], SHADOW_MAP_SIZE)) {
			why = Some(format!("mapSize {ms:?}"));
		}
		out.push(CaseResult { case, differs: why });
	}
	out
}
