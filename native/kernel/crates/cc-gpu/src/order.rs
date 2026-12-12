//! Which items are drawn and in what order (three's render lists).
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/webgl/WebGLRenderLists.js 257` (painterSortStable, reversePainterSortStable;
//!   opaque / transmissive / transparent by the object's own material)
//! - `node_modules/three/src/renderers/WebGLRenderer.js` (projectObject: visible, frustum culling by the geometry's
//!   bounding sphere, the z of that sphere's centre in clip space (no divide), a material array drawn per geometry
//!   group, a material that is not visible skipped)
//! - `node_modules/three/src/math/Frustum.js`, `Sphere.js`, `Box3.js` (setFromProjectionMatrix, intersectsSphere,
//!   computeBoundingSphere)
//!
//! Measured by: pictures (draw order shows in the transparent and coplanar cases), and `check`: the projection the
//! draw list's camera gives against the dump's own `projectionMatrix`.
use crate::frame::{DrawList, Layer, Material, Mesh, Projection};

/// One entry of a render list: the item, the material group it draws (index into the mesh's groups; None: the whole
/// mesh with `Item::materials[0]`), the material it was listed by, and the sort keys three uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
	pub item: usize,
	pub group: Option<usize>,
	pub material: usize,
	pub render_order: i32,
	/// three's `material.id`: the draw list numbers materials in three's id order (from_trace), so the index serves
	pub material_id: u32,
	pub z: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Lists {
	pub opaque: Vec<Entry>,
	pub transmissive: Vec<Entry>,
	pub transparent: Vec<Entry>,
}

pub type M = [f64; 16];

pub fn m64(m: &[f32; 16]) -> M {
	let mut o = [0.0; 16];
	for i in 0..16 {
		o[i] = m[i] as f64;
	}
	o
}

/// `a * b`, column-major (three's `multiplyMatrices`).
pub fn mul(a: &M, b: &M) -> M {
	let mut o = [0.0; 16];
	for c in 0..4 {
		for r in 0..4 {
			o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
		}
	}
	o
}

/// three's `Matrix4.invert` (zero for a singular matrix).
pub fn invert(m: &M) -> M {
	let (n11, n21, n31, n41) = (m[0], m[1], m[2], m[3]);
	let (n12, n22, n32, n42) = (m[4], m[5], m[6], m[7]);
	let (n13, n23, n33, n43) = (m[8], m[9], m[10], m[11]);
	let (n14, n24, n34, n44) = (m[12], m[13], m[14], m[15]);
	let t11 = n23 * n34 * n42 - n24 * n33 * n42 + n24 * n32 * n43 - n22 * n34 * n43 - n23 * n32 * n44 + n22 * n33 * n44;
	let t12 = n14 * n33 * n42 - n13 * n34 * n42 - n14 * n32 * n43 + n12 * n34 * n43 + n13 * n32 * n44 - n12 * n33 * n44;
	let t13 = n13 * n24 * n42 - n14 * n23 * n42 + n14 * n22 * n43 - n12 * n24 * n43 - n13 * n22 * n44 + n12 * n23 * n44;
	let t14 = n14 * n23 * n32 - n13 * n24 * n32 - n14 * n22 * n33 + n12 * n24 * n33 + n13 * n22 * n34 - n12 * n23 * n34;
	let det = n11 * t11 + n21 * t12 + n31 * t13 + n41 * t14;
	if det == 0.0 {
		return [0.0; 16];
	}
	let d = 1.0 / det;
	let mut o = [0.0; 16];
	o[0] = t11 * d;
	o[1] = (n24 * n33 * n41 - n23 * n34 * n41 - n24 * n31 * n43 + n21 * n34 * n43 + n23 * n31 * n44 - n21 * n33 * n44) * d;
	o[2] = (n22 * n34 * n41 - n24 * n32 * n41 + n24 * n31 * n42 - n21 * n34 * n42 - n22 * n31 * n44 + n21 * n32 * n44) * d;
	o[3] = (n23 * n32 * n41 - n22 * n33 * n41 - n23 * n31 * n42 + n21 * n33 * n42 + n22 * n31 * n43 - n21 * n32 * n43) * d;
	o[4] = t12 * d;
	o[5] = (n13 * n34 * n41 - n14 * n33 * n41 + n14 * n31 * n43 - n11 * n34 * n43 - n13 * n31 * n44 + n11 * n33 * n44) * d;
	o[6] = (n14 * n32 * n41 - n12 * n34 * n41 - n14 * n31 * n42 + n11 * n34 * n42 + n12 * n31 * n44 - n11 * n32 * n44) * d;
	o[7] = (n12 * n33 * n41 - n13 * n32 * n41 + n13 * n31 * n42 - n11 * n33 * n42 - n12 * n31 * n43 + n11 * n32 * n43) * d;
	o[8] = t13 * d;
	o[9] = (n14 * n23 * n41 - n13 * n24 * n41 - n14 * n21 * n43 + n11 * n24 * n43 + n13 * n21 * n44 - n11 * n23 * n44) * d;
	o[10] = (n12 * n24 * n41 - n14 * n22 * n41 + n14 * n21 * n42 - n11 * n24 * n42 - n12 * n21 * n44 + n11 * n22 * n44) * d;
	o[11] = (n13 * n22 * n41 - n12 * n23 * n41 - n13 * n21 * n42 + n11 * n23 * n42 + n12 * n21 * n43 - n11 * n22 * n43) * d;
	o[12] = t14 * d;
	o[13] = (n13 * n24 * n31 - n14 * n23 * n31 + n14 * n21 * n33 - n11 * n24 * n33 - n13 * n21 * n34 + n11 * n23 * n34) * d;
	o[14] = (n14 * n22 * n31 - n12 * n24 * n31 - n14 * n21 * n32 + n11 * n24 * n32 + n12 * n21 * n34 - n11 * n22 * n34) * d;
	o[15] = (n12 * n23 * n31 - n13 * n22 * n31 + n13 * n21 * n32 - n11 * n23 * n32 - n12 * n21 * n33 + n11 * n22 * n33) * d;
	o
}

pub fn determinant(m: &M) -> f64 {
	let (n11, n12, n13, n14) = (m[0], m[4], m[8], m[12]);
	let (n21, n22, n23, n24) = (m[1], m[5], m[9], m[13]);
	let (n31, n32, n33, n34) = (m[2], m[6], m[10], m[14]);
	let (n41, n42, n43, n44) = (m[3], m[7], m[11], m[15]);
	n41 * (n14 * n23 * n32 - n13 * n24 * n32 - n14 * n22 * n33 + n12 * n24 * n33 + n13 * n22 * n34 - n12 * n23 * n34)
		+ n42 * (n11 * n23 * n34 - n11 * n24 * n33 + n14 * n21 * n33 - n13 * n21 * n34 + n13 * n24 * n31 - n14 * n23 * n31)
		+ n43 * (n11 * n24 * n32 - n11 * n22 * n34 - n14 * n21 * n32 + n12 * n21 * n34 + n14 * n22 * n31 - n12 * n24 * n31)
		+ n44 * (-n13 * n22 * n31 - n11 * n23 * n32 + n11 * n22 * n33 + n13 * n21 * n32 - n12 * n21 * n33 + n12 * n23 * n31)
}

/// three's `Matrix3.getNormalMatrix(m4)`: the inverse transpose of the upper 3 x 3 (column-major 9).
pub fn normal_matrix(m: &M) -> [f64; 9] {
	let (n11, n21, n31) = (m[0], m[1], m[2]);
	let (n12, n22, n32) = (m[4], m[5], m[6]);
	let (n13, n23, n33) = (m[8], m[9], m[10]);
	let t11 = n33 * n22 - n32 * n23;
	let t12 = n32 * n13 - n33 * n12;
	let t13 = n23 * n12 - n22 * n13;
	let det = n11 * t11 + n21 * t12 + n31 * t13;
	if det == 0.0 {
		return [0.0; 9];
	}
	let d = 1.0 / det;
	let inv = [
		t11 * d,
		(n31 * n23 - n33 * n21) * d,
		(n32 * n21 - n31 * n22) * d,
		t12 * d,
		(n33 * n11 - n31 * n13) * d,
		(n31 * n12 - n32 * n11) * d,
		t13 * d,
		(n21 * n13 - n23 * n11) * d,
		(n22 * n11 - n21 * n12) * d,
	];
	// transpose
	[inv[0], inv[3], inv[6], inv[1], inv[4], inv[7], inv[2], inv[5], inv[8]]
}

/// The camera's projection as three's `updateProjectionMatrix` makes it (no view offset, film offset 0).
pub fn projection_matrix(p: &Projection) -> M {
	match *p {
		Projection::Perspective { fov_y_deg, aspect, near, far, zoom } => {
			let (near, far) = (near as f64, far as f64);
			let top = near * (std::f64::consts::PI / 180.0 * 0.5 * fov_y_deg as f64).tan() / zoom as f64;
			let height = 2.0 * top;
			let width = aspect as f64 * height;
			let left = -0.5 * width;
			make_perspective(left, left + width, top, top - height, near, far)
		}
		Projection::Orthographic { left, right, top, bottom, near, far, zoom } => {
			let (l, r, t, b) = (left as f64, right as f64, top as f64, bottom as f64);
			let dx = (r - l) / (2.0 * zoom as f64);
			let dy = (t - b) / (2.0 * zoom as f64);
			let cx = (r + l) / 2.0;
			let cy = (t + b) / 2.0;
			make_orthographic(cx - dx, cx + dx, cy + dy, cy - dy, near as f64, far as f64)
		}
	}
}

fn make_perspective(left: f64, right: f64, top: f64, bottom: f64, near: f64, far: f64) -> M {
	let x = 2.0 * near / (right - left);
	let y = 2.0 * near / (top - bottom);
	let a = (right + left) / (right - left);
	let b = (top + bottom) / (top - bottom);
	let c = -(far + near) / (far - near);
	let d = (-2.0 * far * near) / (far - near);
	[x, 0.0, 0.0, 0.0, 0.0, y, 0.0, 0.0, a, b, c, -1.0, 0.0, 0.0, d, 0.0]
}

fn make_orthographic(left: f64, right: f64, top: f64, bottom: f64, near: f64, far: f64) -> M {
	let w = 1.0 / (right - left);
	let h = 1.0 / (top - bottom);
	let p = 1.0 / (far - near);
	let x = (right + left) * w;
	let y = (top + bottom) * h;
	let z = (far + near) * p;
	[2.0 * w, 0.0, 0.0, 0.0, 0.0, 2.0 * h, 0.0, 0.0, 0.0, 0.0, -2.0 * p, 0.0, -x, -y, -z, 1.0]
}

/// `BufferGeometry.computeBoundingSphere` (centre of the box, radius the farthest point), positions in object space.
pub fn bounding_sphere(mesh: &Mesh) -> ([f64; 3], f64) {
	if mesh.positions.is_empty() {
		return ([0.0; 3], -1.0);
	}
	let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for p in &mesh.positions {
		for k in 0..3 {
			min[k] = min[k].min(p[k] as f64);
			max[k] = max[k].max(p[k] as f64);
		}
	}
	let c = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5, (min[2] + max[2]) * 0.5];
	let mut r2 = 0f64;
	for p in &mesh.positions {
		let d = [p[0] as f64 - c[0], p[1] as f64 - c[1], p[2] as f64 - c[2]];
		r2 = r2.max(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
	}
	(c, r2.sqrt())
}

/// `Frustum.setFromProjectionMatrix(m, WebGLCoordinateSystem)`: six planes (normal, constant), normalised.
pub fn frustum(m: &M) -> [[f64; 4]; 6] {
	let (me0, me1, me2, me3) = (m[0], m[1], m[2], m[3]);
	let (me4, me5, me6, me7) = (m[4], m[5], m[6], m[7]);
	let (me8, me9, me10, me11) = (m[8], m[9], m[10], m[11]);
	let (me12, me13, me14, me15) = (m[12], m[13], m[14], m[15]);
	let raw = [
		[me3 - me0, me7 - me4, me11 - me8, me15 - me12],
		[me3 + me0, me7 + me4, me11 + me8, me15 + me12],
		[me3 + me1, me7 + me5, me11 + me9, me15 + me13],
		[me3 - me1, me7 - me5, me11 - me9, me15 - me13],
		[me3 - me2, me7 - me6, me11 - me10, me15 - me14],
		[me3 + me2, me7 + me6, me11 + me10, me15 + me14],
	];
	raw.map(|p| {
		let l = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
		let inv = 1.0 / l;
		[p[0] * inv, p[1] * inv, p[2] * inv, p[3] * inv]
	})
}

fn transform_point(m: &M, p: [f64; 3]) -> [f64; 3] {
	let w = 1.0 / (m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15]);
	[(m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) * w, (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) * w, (m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]) * w]
}

/// `Frustum.intersectsObject`: the geometry's bounding sphere in world space (`Sphere.applyMatrix4`: radius by the
/// largest axis scale) against the planes.
pub fn intersects(planes: &[[f64; 4]; 6], sphere: ([f64; 3], f64), world: &M) -> bool {
	let c = transform_point(world, sphere.0);
	let sx = world[0] * world[0] + world[1] * world[1] + world[2] * world[2];
	let sy = world[4] * world[4] + world[5] * world[5] + world[6] * world[6];
	let sz = world[8] * world[8] + world[9] * world[9] + world[10] * world[10];
	let r = sphere.1 * sx.max(sy).max(sz).sqrt();
	let neg = -r;
	for p in planes {
		if p[0] * c[0] + p[1] * c[1] + p[2] * c[2] + p[3] < neg {
			return false;
		}
	}
	true
}

/// The material's `transmission` (three's list choice) and `transparent`.
fn kind_of(m: &Material) -> (f32, bool) {
	match m {
		Material::Physical { base, transmission, .. } => (*transmission, base.transparent),
		Material::Standard { base, .. } | Material::Basic { base, .. } | Material::Normal { base, .. } | Material::Matcap { base, .. } | Material::Line { base, .. } | Material::Sprite { base, .. } | Material::Program { base, .. } => (0.0, base.transparent),
	}
}

/// Whether a material is drawn at all (three's `material.visible`). frame.rs has no such field; the draw list carries
/// a material that is not visible as the program `three:hidden` (from_trace).
pub fn material_visible(m: &Material) -> bool {
	!matches!(m, Material::Program { program, .. } if program == crate::from_trace::HIDDEN)
}

/// The lists three builds for `list` drawn for `layer` (frustum culled, sorted as three sorts them).
pub fn lists(list: &DrawList, layer: Layer) -> Lists {
	let view = invert(&m64(&list.camera.world));
	let proj_screen = mul(&projection_matrix(&list.camera.projection), &view);
	let planes = frustum(&proj_screen);
	let mut spheres: Vec<Option<([f64; 3], f64)>> = vec![None; list.meshes.len()];
	let mut out = Lists::default();
	for (i, item) in list.items.iter().enumerate() {
		if !item.visible {
			continue;
		}
		if !(item.layer == Layer::Both || item.layer == layer) {
			continue;
		}
		let Some(mesh) = list.meshes.get(item.mesh.0 as usize) else { continue };
		// three's geometry.boundingSphere: measured once per content while frames are drawn (kept.rs)
		let sphere = *spheres[item.mesh.0 as usize].get_or_insert_with(|| crate::kept::sphere(list, item.mesh.0 as usize, bounding_sphere));
		let world = m64(&item.transform);
		if !intersects(&planes, sphere, &world) {
			continue;
		}
		let c = mul(&proj_screen, &world);
		let p = sphere.0;
		// Vector4(center, 1).applyMatrix4(...).z: clip z, no divide
		let z = (c[2] * p[0] + c[6] * p[1] + c[10] * p[2] + c[14]) as f32;
		let mut push = |group: Option<usize>, mi: usize| {
			let Some(id) = item.materials.get(mi) else { return };
			let Some(m) = list.materials.get(id.0 as usize) else { return };
			if !material_visible(m) {
				return;
			}
			let e = Entry { item: i, group, material: id.0 as usize, render_order: item.render_order, material_id: id.0, z };
			let (transmission, transparent) = kind_of(m);
			if transmission > 0.0 {
				out.transmissive.push(e);
			} else if transparent {
				out.transparent.push(e);
			} else {
				out.opaque.push(e);
			}
		};
		if item.materials.len() > 1 {
			for (g, grp) in mesh.groups.iter().enumerate() {
				push(Some(g), grp.2 as usize);
			}
		} else {
			push(None, 0);
		}
	}
	// painterSortStable / reversePainterSortStable (groupOrder is 0 for every item: frame.rs has no group order)
	out.opaque.sort_by(|a, b| a.render_order.cmp(&b.render_order).then(a.material_id.cmp(&b.material_id)).then(a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal)).then(a.item.cmp(&b.item)));
	let rev = |a: &Entry, b: &Entry| a.render_order.cmp(&b.render_order).then(b.z.partial_cmp(&a.z).unwrap_or(std::cmp::Ordering::Equal)).then(a.item.cmp(&b.item));
	out.transmissive.sort_by(rev);
	out.transparent.sort_by(rev);
	out
}

/// The module check: for every capture, the projection the draw list's camera makes (three's
/// `updateProjectionMatrix`) against the projection matrix the JS drew with.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::{first_num_diff, CaseResult};
	let mut out = Vec::new();
	for (doc, name) in inputs.captures() {
		let case = format!("{doc}/{name}");
		let cap = match inputs.capture(&doc, &name) {
			Ok(c) => c,
			Err(e) => {
				out.push(CaseResult::differs(case, e));
				continue;
			}
		};
		let Some(dump) = cap.dump.as_ref() else {
			out.push(CaseResult::differs(case, "no dump"));
			continue;
		};
		let list = match crate::from_trace::draw_list(&cap) {
			Ok((l, _)) => l,
			Err(e) => {
				out.push(CaseResult::differs(case, e));
				continue;
			}
		};
		let got: Vec<f64> = projection_matrix(&list.camera.projection).to_vec();
		let want = crate::trace::nums(dump.camera.get("projectionMatrix"));
		// the list holds f32 numbers: within f32's own step
		let close = got.len() == want.len() && got.iter().zip(&want).all(|(a, b)| (a - b).abs() <= 1e-6 * 1f64.max(a.abs()).max(b.abs()));
		out.push(if close { CaseResult::same(case) } else { CaseResult::differs(case, first_num_diff(&got, &want).unwrap_or_default()) });
	}
	out
}
