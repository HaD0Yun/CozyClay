//! src/lowvis/studio/tops.js (130 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against generated traces (three.js
//! trees of sculpt recipes and primitives, tools of the told-answer lane's notes):
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_tops
//! Left to the host (not ported, PORT-told.md "Not ported"): drawn (the page's frame clock).
//!
//! The object's group comes as a plain value of its three.js tree (what cc-shape hands over):
//!   node { isMesh, isInstancedMesh, visible, beautyOnly, sceneObjectId, layers (mask), position, quaternion, scale,
//!          matrixAutoUpdate, matrix (16, used when matrixAutoUpdate is false), name, sculptPart, children,
//!          geometry? { position (flat), index | null, drawRange { start, count | null }, groups [{ start, count,
//!          materialIndex }], boundingBox { min, max } | null, boundingSphere { center, radius } | null },
//!          material? side | [side] | null }
//! and, on the root only, parentMatrixWorld (16; the identity when absent): updateWorldMatrix(true, true) of a group
//! inside a scene.
#![allow(clippy::all)]
use super::first_hit::{apply_m4, apply_quat, compose, decompose, euler_xyz, invert, mul, Box3, FirstHit, Material, Mesh, Ray, IDENTITY, M4, V3};
use super::scene::jsx::*;
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

const SOLID: [&str; 7] = ["cube", "sphere", "capsule", "cylinder", "cone", "sculpt", "mesh"];
const NAME: usize = 40;
fn round3(v: f64) -> f64 {
	round(v * 1000.0) / 1000.0
}
fn v3(v: &JsVal, fallback: V3) -> V3 {
	let x = fl(v);
	if x.len() >= 3 {
		[x[0], x[1], x[2]]
	} else {
		fallback
	}
}
fn m4(v: &JsVal) -> Option<M4> {
	let x = fl(v);
	if x.len() == 16 {
		let mut out = [0.0; 16];
		out.copy_from_slice(&x);
		Some(out)
	} else {
		None
	}
}
fn box_of(v: &JsVal) -> Option<Box3> {
	if v.is_nullish() {
		return None;
	}
	Some(Box3 { min: v3(v.get("min"), [0.0; 3]), max: v3(v.get("max"), [0.0; 3]) })
}
fn side_of(v: &JsVal) -> Option<i32> {
	v.num().map(|x| x as i32)
}

/// Object3D.updateWorldMatrix(true, true): the node's local matrix (composed when matrixAutoUpdate) times its parent's.
fn local_matrix(node: &JsVal) -> M4 {
	if matches!(node.get("matrixAutoUpdate"), JsVal::Bool(false)) {
		if let Some(mx) = m4(node.get("matrix")) {
			return mx;
		}
	}
	let q = fl(node.get("quaternion"));
	let q = if q.len() >= 4 { [q[0], q[1], q[2], q[3]] } else { [0.0, 0.0, 0.0, 1.0] };
	compose(v3(node.get("position"), [0.0; 3]), q, v3(node.get("scale"), [1.0; 3]))
}
fn world_of_root(root: &JsVal) -> M4 {
	let parent = m4(root.get("parentMatrixWorld")).unwrap_or(IDENTITY);
	mul(&parent, &local_matrix(root))
}
fn mesh_of(node: &JsVal, world: M4) -> Mesh {
	let g = node.get("geometry");
	let index = g.get("index");
	let range = g.get("drawRange");
	let groups = arr(g.get("groups")).iter().map(|x| (or_n(x.get("start"), 0.0), x.get("count").num().unwrap_or(f64::INFINITY), or_n(x.get("materialIndex"), 0.0) as usize)).collect();
	let material = match node.get("material") {
		JsVal::Arr(list) => Material::Many(list.iter().map(side_of).collect()),
		v if v.num().is_some() => Material::One(v.num().unwrap() as i32),
		_ => Material::None,
	};
	let sphere = g.get("boundingSphere");
	Mesh {
		position: fl(g.get("position")),
		index: if index.is_nullish() { None } else { Some(fl(index)) },
		draw_start: or_n(range.get("start"), 0.0),
		draw_count: range.get("count").num().unwrap_or(f64::INFINITY),
		groups,
		bounding_box: box_of(g.get("boundingBox")),
		bounding_sphere: if sphere.is_nullish() { None } else { Some((v3(sphere.get("center"), [0.0; 3]), or_n(sphere.get("radius"), 0.0))) },
		material,
		matrix_world: world,
		layers: or_n(node.get("layers"), 1.0) as u32,
		name: js_string(node.get("name")),
		sculpt_part: node.get("sculptPart").clone(),
	}
}

/// meshesOf(root): the meshes an object's group draws (visible, layer 0, not a nested object), with their world
/// matrices.
fn meshes_of(root: &JsVal, root_world: &M4) -> Vec<Mesh> {
	fn walk(node: &JsVal, parent: &M4, out: &mut Vec<Mesh>) {
		if !truthy(node.get("visible")) || truthy(node.get("beautyOnly")) {
			return;
		}
		let world = mul(parent, &local_matrix(node));
		let layers = or_n(node.get("layers"), 1.0) as u32;
		if truthy(node.get("isMesh")) && !truthy(node.get("isInstancedMesh")) && layers & 1 != 0 && !node.get("geometry").get("position").is_nullish() {
			out.push(mesh_of(node, world));
		}
		for child in arr(node.get("children")) {
			if !truthy(child.get("sceneObjectId")) {
				walk(child, &world, out);
			}
		}
	}
	let mut out = Vec::new();
	for child in arr(root.get("children")) {
		walk(child, root_world, &mut out);
	}
	out
}

/// `objectTops(root, { grid = 9, band = 0.03, minArea = 0.02, max = 6 } = {})`.
pub fn object_tops(root: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	if !truthy(root) {
		return Ok(a(vec![]));
	}
	let opt = |k: &str, d: f64| match arg1.get(k) {
		JsVal::Undef => d,
		v => to_number(v),
	};
	let (grid, band, min_area, max) = (opt("grid", 9.0), opt("band", 0.03), opt("minArea", 0.02), opt("max", 6.0));
	let world = world_of_root(root);
	let mut meshes = meshes_of(root, &world);
	if meshes.is_empty() {
		return Ok(a(vec![]));
	}
	let (place, turn, _) = decompose(&world);
	let own = compose(place, turn, [1.0, 1.0, 1.0]);
	let to_own = invert(&own);
	let mut bx = Box3::empty();
	for mesh in meshes.iter_mut() {
		let b = mesh.ensure_box();
		bx.union(&b.apply_m4(&mul(&to_own, &mesh.matrix_world)));
	}
	if bx.is_empty() {
		return Ok(a(vec![]));
	}
	let cw = (bx.max[0] - bx.min[0]) / grid;
	let cd = (bx.max[2] - bx.min[2]) / grid;
	let down = apply_quat([0.0, -1.0, 0.0], turn);
	let mut hit_of = FirstHit::new(meshes);
	let mut hits: Vec<(f64, f64, f64)> = Vec::new();
	let mut i = 0.0;
	while i < grid {
		let mut k = 0.0;
		while k < grid {
			let x = bx.min[0] + (i + 0.5) * cw;
			let z = bx.min[2] + (k + 0.5) * cd;
			let ray = Ray { origin: apply_m4([x, bx.max[1] + 1.0, z], &own), direction: down };
			if let Some((_, point)) = hit_of.hit(&ray) {
				hits.push((apply_m4(point, &to_own)[1], i, k));
			}
			k += 1.0;
		}
		i += 1.0;
	}
	hits.sort_by(|p, q| {
		let d = p.0 - q.0;
		if d < 0.0 {
			std::cmp::Ordering::Less
		} else if d > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	});
	let mut bands: Vec<(f64, Vec<(f64, f64, f64)>)> = Vec::new();
	for h in hits {
		match bands.last_mut() {
			Some(last) if h.0 - last.0 <= band => last.1.push(h),
			_ => bands.push((h.0, vec![h])),
		}
	}
	struct B {
		y: f64,
		area: f64,
		x0: f64,
		x1: f64,
		z0: f64,
		z1: f64,
	}
	let mut list: Vec<B> = bands
		.iter()
		.map(|(_, cells)| {
			let is: Vec<f64> = cells.iter().map(|c| c.1).collect();
			let ks: Vec<f64> = cells.iter().map(|c| c.2).collect();
			let sum = cells.iter().fold(0.0, |s, c| s + c.0);
			B {
				y: sum / cells.len() as f64,
				area: cells.len() as f64 * cw * cd,
				x0: bx.min[0] + min_of(&is) * cw,
				x1: bx.min[0] + (max_of(&is) + 1.0) * cw,
				z0: bx.min[2] + min_of(&ks) * cd,
				z1: bx.min[2] + (max_of(&ks) + 1.0) * cd,
			}
		})
		.filter(|b| b.area >= min_area)
		.collect();
	list.sort_by(|p, q| {
		let d = q.area - p.area;
		if d < 0.0 {
			std::cmp::Ordering::Less
		} else if d > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	});
	// slice(0, max)
	let end = if max.is_nan() { 0 } else if max < 0.0 { (list.len() as f64 + max.ceil()).max(0.0) as usize } else { max.trunc().min(list.len() as f64) as usize };
	Ok(a(list
		.iter()
		.take(end)
		.map(|b| o(vec![("y", n(round3(b.y))), ("x0", n(round3(b.x0))), ("z0", n(round3(b.z0))), ("x1", n(round3(b.x1))), ("z1", n(round3(b.z1)))]))
		.collect()))
}

/// `objectParts(root, max = MAX_PARTS)`.
pub fn object_parts(root: &JsVal, max: &JsVal) -> Res<JsVal> {
	if !truthy(root) {
		return Ok(a(vec![]));
	}
	let world = world_of_root(root);
	let (place, turn, _) = decompose(&world);
	let to_own = invert(&compose(place, turn, [1.0, 1.0, 1.0]));
	let mut used: Vec<String> = Vec::new();
	let mut parts = Vec::new();
	for mut mesh in meshes_of(root, &world) {
		let bx = mesh.ensure_box();
		if bx.is_empty() {
			continue;
		}
		let mm = mul(&to_own, &mesh.matrix_world);
		let (_, q, scale) = decompose(&mm);
		let at = apply_m4(bx.center(), &mm);
		let size = bx.size();
		let size = [(size[0] * scale[0]).abs(), (size[1] * scale[1]).abs(), (size[2] * scale[2]).abs()];
		let e = euler_xyz(q);
		let label = if truthy(&mesh.sculpt_part) { js_string(&mesh.sculpt_part) } else if !mesh.name.is_empty() { mesh.name.clone() } else { "part".to_string() };
		let base = crate::agent::motion_left::slice16(&label, 0, NAME);
		let turned = [e[0] * 180.0 / std::f64::consts::PI, e[1] * 180.0 / std::f64::consts::PI, e[2] * 180.0 / std::f64::consts::PI];
		let mut name = base.clone();
		let mut k = 2;
		while used.contains(&name) {
			name = format!("{base}_{k}");
			k += 1;
		}
		used.push(name.clone());
		let mut row = vec![("name", s(name)), ("at", nums(&at)), ("size", nums(&size))];
		if turned.iter().any(|v| v.abs() > 0.05) {
			row.push(("turn", nums(&turned)));
		}
		parts.push(o(row));
	}
	if parts.is_empty() {
		return Ok(a(vec![]));
	}
	let parts = a(parts);
	let max = match max {
		JsVal::Undef => super::scene::local::MAX_PARTS as f64,
		v => to_number(v),
	};
	let maxv = n(max);
	other_lane("studio/parts.mergeParts", || super::parts::merge_parts(&parts, &maxv), || Ok(super::scene::local::merge_parts(&parts, max as usize)))
}

/// `withTops(describe, sceneOf)`: answers a function (the page's describe query); a host gives each row's tops and
/// parts with object_tops and object_parts of the row's group.
pub fn with_tops(_describe: &JsVal, _scene_of: &JsVal) -> Res<JsVal> {
	Err(cc_motion::types::Thrown::Other("studio/tops.withTops answers a function: use object_tops and object_parts per row".into()))
}

/// The row kinds withTops measures (SOLID).
pub fn solid(renderer: &str) -> bool {
	SOLID.contains(&renderer)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("objectTops", |call: &mut Call| {
			let root: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = object_tops(&root, &arg1);
			call.done(result_)
		}),
		("objectParts", |call: &mut Call| {
			let root: JsVal = call.arg(0);
			let max: JsVal = call.arg(1);
			let result_ = object_parts(&root, &max);
			call.done(result_)
		}),
		("withTops", |call: &mut Call| {
			let describe: JsVal = call.arg(0);
			let scene_of: JsVal = call.arg(1);
			let result_ = with_tops(&describe, &scene_of);
			call.done(result_)
		}),
	]
}
