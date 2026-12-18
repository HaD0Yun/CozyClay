//! verify_result's lighting check on the kernel: the drawn scene its light facts read (lane r-light).
//!
//! The JS original reads the hidden three.js picture rig: `studio-lighting-check.js` draws the shot frame through App.jsx
//! `renderFrameBuffer` and, while the rig's stage scene still stands as that frame drew it, `stage-light-facts.js` walks
//! the scene (`traverseVisible`) for its lights and meshes and casts rays at the meshes (three's `Mesh.raycast`). On the
//! kernel the frame is capture.rs's still (`capture_draw`, the export's device) and this file answers, for the same
//! still request, what that module reads of the scene the still was drawn from:
//!
//! - the camera the still was drawn through (place, turn, lens, planes), the rig's shot camera after the frame;
//! - every point, spot and directional light the draw lights (cc-view's light entries, in three's traverse order), with
//!   its node marks, world place, aim, level, range, cone, whether it casts, whether its record's aim was found
//!   (scene-light-place.js `aimFound`), and for a casting light its shadow camera after the draw (cc-gpu
//!   `casting_lights`: the stage key fitted to the set, every other light's `updateMatrices`);
//! - the drawn triangle meshes on layer 0, grouped by owner marks and shadow switches, each group answering a ray as
//!   three's `Mesh.raycast` does (front-sided faces met from the front only, back-sided from the back only).
use crate::capture::{still_list, still_of, Still};
use crate::picture::{view_doc, Refused};
use cc_doc::json::Value;
use cc_gpu::frame::{Light, Material, MaterialBase, Side, Topology};
use cc_view::scene::{EditorShow, SceneDraw};
use cc_view::types::{Setup, ViewCams};

/// The word the light reader's scene carries (the page's QA hook `__cozyclayKernelLight`): only this file writes it.
pub const SIGN: &str = "kernel-light-cc-gpu";

type V3 = [f64; 3];

fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn apply(m: &[f64; 16], p: V3) -> V3 {
	[m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12], m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13], m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]]
}

fn base_of(m: &Material) -> &MaterialBase {
	match m {
		Material::Standard { base, .. } | Material::Physical { base, .. } | Material::Basic { base, .. } | Material::Normal { base, .. } | Material::Matcap { base, .. } | Material::Line { base, .. } | Material::Sprite { base, .. } | Material::Program { base, .. } => base,
	}
}

/// One drawn triangle mesh in world space: its triangles, its box, which faces a ray meets, and a box tree over its
/// triangles (built by `index`) that only skips triangles a ray cannot meet nearer than the nearest met so far.
struct Solid {
	tris: Vec<[V3; 3]>,
	min: V3,
	max: V3,
	side: Side,
	nodes: Vec<Node>,
}

/// A node of a solid's box tree: its box (widened by `PAD` so rounding never drops a triangle the ray meets), and
/// either two children or a run of triangles.
struct Node {
	min: V3,
	max: V3,
	kids: Option<(usize, usize)>,
	start: usize,
	end: usize,
}

const LEAF: usize = 8;
const PAD: f64 = 1e-7;

impl Solid {
	/// Orders the triangles into a box tree (split at the median of the longest side's centres).
	fn index(&mut self) {
		let n = self.tris.len();
		self.nodes.clear();
		if n > LEAF {
			self.build(0, n);
		}
	}

	fn build(&mut self, start: usize, end: usize) -> usize {
		let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
		let (mut clo, mut chi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
		for t in &self.tris[start..end] {
			for p in t {
				for k in 0..3 {
					lo[k] = lo[k].min(p[k]);
					hi[k] = hi[k].max(p[k]);
				}
			}
			for k in 0..3 {
				let c = (t[0][k] + t[1][k] + t[2][k]) / 3.0;
				clo[k] = clo[k].min(c);
				chi[k] = chi[k].max(c);
			}
		}
		for k in 0..3 {
			let pad = PAD * (1.0 + lo[k].abs().max(hi[k].abs()));
			lo[k] -= pad;
			hi[k] += pad;
		}
		let id = self.nodes.len();
		self.nodes.push(Node { min: lo, max: hi, kids: None, start, end });
		if end - start > LEAF {
			let axis = (0..3).max_by(|a, b| (chi[*a] - clo[*a]).total_cmp(&(chi[*b] - clo[*b]))).unwrap_or(0);
			let mid = start + (end - start) / 2;
			let centre = |t: &[V3; 3]| t[0][axis] + t[1][axis] + t[2][axis];
			self.tris[start..end].select_nth_unstable_by(mid - start, |a, b| centre(a).total_cmp(&centre(b)));
			let left = self.build(start, mid);
			let right = self.build(mid, end);
			self.nodes[id].kids = Some((left, right));
		}
		id
	}
}

/// Where a ray from `o` along `d` enters the box (0 when it starts inside), or None when it misses it.
fn enters_box(o: V3, d: V3, min: V3, max: V3) -> Option<f64> {
	let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
	for k in 0..3 {
		let inv = 1.0 / d[k];
		let (mut a, mut b) = ((min[k] - o[k]) * inv, (max[k] - o[k]) * inv);
		if a > b {
			std::mem::swap(&mut a, &mut b);
		}
		if a.is_nan() || b.is_nan() {
			if o[k] < min[k] || o[k] > max[k] {
				return None;
			}
			continue;
		}
		lo = lo.max(a);
		hi = hi.min(b);
	}
	(hi >= lo.max(0.0)).then_some(lo.max(0.0))
}

/// three's `Ray.intersectBox` as a yes or no (the ray may start inside).
fn meets_box(o: V3, d: V3, min: V3, max: V3) -> bool {
	let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
	for k in 0..3 {
		let inv = 1.0 / d[k];
		let (mut a, mut b) = ((min[k] - o[k]) * inv, (max[k] - o[k]) * inv);
		if a > b {
			std::mem::swap(&mut a, &mut b);
		}
		if a.is_nan() || b.is_nan() {
			if o[k] < min[k] || o[k] > max[k] {
				return false;
			}
			continue;
		}
		lo = lo.max(a);
		hi = hi.min(b);
	}
	hi >= lo.max(0.0)
}

/// three's `Ray.intersectTriangle`: the distance along the (unit) ray, or None.
fn ray_triangle(o: V3, d: V3, [a, b, c]: [V3; 3], backface_culling: bool) -> Option<f64> {
	let edge1 = sub(b, a);
	let edge2 = sub(c, a);
	let normal = cross(edge1, edge2);
	let mut ddn = dot(d, normal);
	let sign;
	if ddn > 0.0 {
		if backface_culling {
			return None;
		}
		sign = 1.0;
	} else if ddn < 0.0 {
		sign = -1.0;
		ddn = -ddn;
	} else {
		return None;
	}
	let diff = sub(o, a);
	let ddqxe2 = sign * dot(d, cross(diff, edge2));
	if ddqxe2 < 0.0 {
		return None;
	}
	let dde1xq = sign * dot(d, cross(edge1, diff));
	if dde1xq < 0.0 || ddqxe2 + dde1xq > ddn {
		return None;
	}
	let qdn = -sign * dot(diff, normal);
	if qdn < 0.0 {
		return None;
	}
	Some(qdn / ddn)
}

/// The nearest distance at which the ray meets `solid` (three's `Mesh.raycast` per material side).
fn hit(o: V3, d: V3, solid: &Solid) -> Option<f64> {
	if !meets_box(o, d, solid.min, solid.max) {
		return None;
	}
	let mut best: Option<f64> = None;
	let test = |tris: &[[V3; 3]], best: &mut Option<f64>| {
		for t in tris {
			let met = match solid.side {
				Side::Front => ray_triangle(o, d, *t, true),
				Side::Back => ray_triangle(o, d, [t[0], t[2], t[1]], true),
				Side::Double => ray_triangle(o, d, *t, false),
			};
			if let Some(dist) = met {
				if best.is_none_or(|b| dist < b) {
					*best = Some(dist);
				}
			}
		}
	};
	if solid.nodes.is_empty() {
		test(&solid.tris, &mut best);
		return best;
	}
	let mut stack = vec![0usize];
	while let Some(i) = stack.pop() {
		let node = &solid.nodes[i];
		let Some(enter) = enters_box(o, d, node.min, node.max) else { continue };
		if best.is_some_and(|b| enter > b) {
			continue;
		}
		match node.kids {
			Some((l, r)) => {
				stack.push(r);
				stack.push(l);
			}
			None => test(&solid.tris[node.start..node.end], &mut best),
		}
	}
	best
}

/// The scene a lighting still was drawn from, as stage-light-facts.js reads it: `nodes` (JSON: `sign`, `camera`,
/// `lights`, `meshes`) and, per mesh group, its triangles in world space.
pub struct LightScene {
	pub nodes: Value,
	groups: Vec<Vec<Solid>>,
}

impl LightScene {
	/// The nearest distance at which a ray from `o` along the unit `d` meets the meshes of group `group`, or None.
	pub fn ray(&self, group: usize, o: V3, d: V3) -> Option<f64> {
		let mut best: Option<f64> = None;
		for s in self.groups.get(group)? {
			if let Some(t) = hit(o, d, s) {
				if best.is_none_or(|b| t < b) {
					best = Some(t);
				}
			}
		}
		best
	}

	/// The number of mesh groups and of triangles in them.
	pub fn size(&self) -> (usize, usize) {
		(self.groups.len(), self.groups.iter().flatten().map(|s| s.tris.len()).sum())
	}
}

fn nums(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}

fn num_or(v: &Value, key: &str, or: f64) -> f64 {
	v.get(key).and_then(Value::as_f64).unwrap_or(or)
}

/// cc-view's draw of a still (what capture.rs's still draws): its items with their owners, kinds, layers and f64 world
/// matrices, and its light entries with their owners.
fn scene_draw(doc: &Value, still: &Still) -> Result<SceneDraw, Refused> {
	let vdoc = view_doc(doc);
	let scene = vdoc.get("scene").filter(|s| !s.is_null()).ok_or_else(|| Refused::Invalid("the document has no scene".into()))?;
	let (w, h) = (still.picture.width as f64, still.picture.height as f64);
	let setup = Setup { window: [w, h], dpr: 1.0, canvas: [0.0, 0.0, w, h], buffer: [w, h], main_pane: [0.0, 0.0, w, h], inset_pane: [0.0; 4], look_through_shot: true, frame_count: scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0) as u32 };
	let cams = ViewCams { editor: still.cam.clone(), shot: still.cam.clone(), look_through_shot: true };
	Ok(cc_view::scene::draw_at(&vdoc, still.picture.frame, &cams, &setup, &EditorShow::default()))
}

/// The scene of the still `request` names (capture.rs `still_of`), as stage-light-facts.js reads the rig's.
///
/// `nodes.camera`: `{ position, quaternion, fov, near, far }` of the still. `nodes.lights`: every point, spot and
/// directional light entry of the draw, in draw order, as `{ type, owner, position, target, intensity, distance, angle,
/// castShadow, aimFound, shadow }` (`type` three's `light.type`; `owner` the node's marks; `position`, `target` world
/// places; `castShadow` whether the drawn list gives it a shadow; `aimFound` false when its record aims at an id the
/// draw holds no node for; `shadow` `{ matrix, near, far }` of its shadow camera after the draw, when it casts).
/// `nodes.meshes`: the drawn triangle meshes on layer 0 grouped by `{ owner, castShadow, receiveShadow }`, a group's
/// index the one `ray` takes; a mesh whose marks say `beautyOnly` is left out, as the JS leaves it out.
pub fn light_scene(doc: &Value, request: &Value) -> Result<LightScene, Refused> {
	let still = still_of(doc, request)?;
	let (list, _, _, _) = still_list(doc, &still)?;
	let draw = scene_draw(doc, &still)?;
	let casting = cc_gpu::shadow::casting_lights(&list);
	let vdoc = view_doc(doc);
	let objects: Vec<Value> = vdoc.path(&["scene", "objects"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let held = |id: &str| draw.info.iter().any(|i| i.owner.get("sceneObjectId").and_then(Value::as_str) == Some(id) || i.owner.get("characterPick").and_then(Value::as_str) == Some(id));
	let mut lights = Vec::new();
	for (i, entry) in draw.lights.iter().enumerate() {
		let kind = entry.get("type").and_then(Value::as_str).unwrap_or("");
		if !matches!(kind, "DirectionalLight" | "PointLight" | "SpotLight") {
			continue;
		}
		let owner = draw.light_owners.get(i).cloned().unwrap_or(Value::Null);
		let world: Vec<f64> = entry.get("world").and_then(Value::as_arr).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect()).unwrap_or_default();
		if world.len() != 16 {
			continue;
		}
		let casts = list.lights.get(i).is_some_and(|l| matches!(l, Light::Directional { shadow: Some(_), .. } | Light::Point { shadow: Some(_), .. } | Light::Spot { shadow: Some(_), .. }));
		let record = owner.get("sceneObjectId").and_then(Value::as_str).and_then(|id| objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id)));
		let aim_id = record.and_then(|o| o.path(&["light", "aim", "id"])).and_then(Value::as_str);
		let aim_found = aim_id.is_none_or(held);
		let shadow = match casting.iter().find(|c| c.light == i) {
			Some(c) if casts => Value::obj(vec![("matrix", nums(&c.cam.matrix)), ("near", Value::Num(c.rec.near)), ("far", Value::Num(c.rec.far))]),
			_ => Value::Null,
		};
		let target = entry.get("target").and_then(Value::as_arr).filter(|a| a.len() >= 3).map_or(Value::Null, |a| nums(&[a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0)]));
		lights.push(Value::obj(vec![
			("type", Value::str(kind)),
			("owner", owner),
			("position", nums(&world[12..15])),
			("target", target),
			("intensity", Value::Num(num_or(entry, "intensity", 1.0))),
			("distance", Value::Num(num_or(entry, "distance", 0.0))),
			("angle", Value::Num(num_or(entry, "angle", std::f64::consts::PI / 3.0))),
			("castShadow", Value::Bool(casts)),
			("aimFound", Value::Bool(aim_found)),
			("shadow", shadow),
		]));
	}
	let mut keys: Vec<(String, bool, bool)> = Vec::new();
	let mut owners: Vec<Value> = Vec::new();
	let mut groups: Vec<Vec<Solid>> = Vec::new();
	let mul = |a: &[f32; 16], b: &[f32; 16]| -> [f32; 16] { std::array::from_fn(|i| (0..4).map(|k| a[(k * 4) + (i % 4)] * b[(i / 4) * 4 + k]).sum()) };
	for (index, item) in list.items.iter().enumerate() {
		if !item.visible {
			continue;
		}
		let Some(info) = (item.pick.0 as usize).checked_sub(1).and_then(|k| draw.info.get(k)) else { continue };
		if info.layers & 1 == 0 || !matches!(info.kind.as_str(), "Mesh" | "SkinnedMesh" | "InstancedMesh") || info.owner.get("beautyOnly").and_then(Value::as_bool) == Some(true) {
			continue;
		}
		let Some(mesh) = list.meshes.get(item.mesh.0 as usize) else { continue };
		if !matches!(mesh.topology, None | Some(Topology::Triangles)) || mesh.positions.is_empty() {
			continue;
		}
		let first = item.materials.first().and_then(|m| list.materials.get(m.0 as usize));
		if first.is_some_and(|m| matches!(m, Material::Sprite { .. })) {
			continue;
		}
		let side = first.map_or(Side::Front, |m| base_of(m).side);
		let key = (info.owner.to_json(), item.cast_shadow, item.receive_shadow);
		let g = match keys.iter().position(|k| *k == key) {
			Some(g) => g,
			None => {
				keys.push(key);
				owners.push(info.owner.clone());
				groups.push(Vec::new());
				keys.len() - 1
			}
		};
		let instanced: Vec<[f32; 16]> = list.ext.instances.iter().filter(|i| i.item == index && !i.matrices.is_empty()).flat_map(|i| i.matrices.iter().map(|m| mul(&item.transform, m))).collect();
		let worlds = if instanced.is_empty() { vec![item.transform] } else { instanced };
		let count = if mesh.indices.is_empty() { mesh.positions.len() } else { mesh.indices.len() };
		for w in &worlds {
			let w = w.map(|v| v as f64);
			let at = |i: usize| -> Option<V3> {
				let k = if mesh.indices.is_empty() { i } else { *mesh.indices.get(i)? as usize };
				let p = mesh.positions.get(k)?;
				Some(apply(&w, [p[0] as f64, p[1] as f64, p[2] as f64]))
			};
			let mut solid = Solid { tris: Vec::with_capacity(count / 3), min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3], side, nodes: Vec::new() };
			for t in 0..count / 3 {
				let (Some(a), Some(b), Some(c)) = (at(t * 3), at(t * 3 + 1), at(t * 3 + 2)) else { continue };
				for p in [a, b, c] {
					for k in 0..3 {
						solid.min[k] = solid.min[k].min(p[k]);
						solid.max[k] = solid.max[k].max(p[k]);
					}
				}
				solid.tris.push([a, b, c]);
			}
			if !solid.tris.is_empty() {
				solid.index();
				groups[g].push(solid);
			}
		}
	}
	let meshes = keys.iter().zip(owners).map(|((_, cast, receive), owner)| Value::obj(vec![("owner", owner), ("castShadow", Value::Bool(*cast)), ("receiveShadow", Value::Bool(*receive))])).collect();
	let cam = &still.cam;
	let camera = Value::obj(vec![("position", nums(&cam.position)), ("quaternion", nums(&cam.quaternion)), ("fov", Value::Num(cam.fov.unwrap_or(50.0))), ("near", Value::Num(cam.near)), ("far", Value::Num(cam.far))]);
	let size = Value::obj(vec![("frame", Value::Num(still.picture.frame as f64)), ("width", Value::Num(still.picture.width as f64)), ("height", Value::Num(still.picture.height as f64))]);
	Ok(LightScene { nodes: Value::obj(vec![("sign", Value::str(SIGN)), ("still", size), ("camera", camera), ("lights", Value::Arr(lights)), ("meshes", Value::Arr(meshes))]), groups })
}

/// The page's entry points (wasm-bindgen, in the viewport module beside capture.rs), on the export's open documents
/// (`export_open`).
#[cfg(target_arch = "wasm32")]
pub mod page {
	use super::*;
	use crate::export::page::DOCS;
	use cc_doc::json;
	use std::cell::RefCell;
	use wasm_bindgen::prelude::*;

	thread_local! {
		static SCENES: RefCell<Vec<Option<LightScene>>> = const { RefCell::new(Vec::new()) };
	}

	/// The drawn scene of the still `request` names (`light_scene`) of the document `handle`, held until
	/// `light_scene_close`: answers its handle.
	#[wasm_bindgen]
	pub fn light_scene_open(handle: u32, request: String) -> Result<u32, JsValue> {
		let request = json::parse(&request).map_err(|e| JsValue::from_str(&format!("the light reader's request is not JSON: {e:?}")))?;
		let scene = DOCS
			.with(|d| {
				let d = d.borrow();
				let doc = d.get(handle as usize).and_then(Option::as_ref).ok_or_else(|| format!("no document open for export under {handle}"))?;
				light_scene(doc.project(), &request).map_err(|e| e.message().to_string())
			})
			.map_err(|e| JsValue::from_str(&e))?;
		Ok(SCENES.with(|s| {
			let mut s = s.borrow_mut();
			match s.iter().position(Option::is_none) {
				Some(i) => {
					s[i] = Some(scene);
					i as u32
				}
				None => {
					s.push(Some(scene));
					(s.len() - 1) as u32
				}
			}
		}))
	}

	/// The camera, lights and mesh groups of a held scene (JSON text).
	#[wasm_bindgen]
	pub fn light_scene_nodes(scene: u32) -> Result<String, JsValue> {
		SCENES.with(|s| s.borrow().get(scene as usize).and_then(Option::as_ref).map(|r| r.nodes.to_json())).ok_or_else(|| JsValue::from_str(&format!("no light scene under {scene}")))
	}

	/// The nearest distance at which a ray meets a mesh group of a held scene, or -1.
	#[wasm_bindgen]
	#[allow(clippy::too_many_arguments)]
	pub fn light_scene_ray(scene: u32, group: u32, ox: f64, oy: f64, oz: f64, dx: f64, dy: f64, dz: f64) -> f64 {
		SCENES.with(|s| s.borrow().get(scene as usize).and_then(Option::as_ref).and_then(|r| r.ray(group as usize, [ox, oy, oz], [dx, dy, dz]))).unwrap_or(-1.0)
	}

	/// The light facts of a held scene against its still's pixels (light_facts.rs `scene_facts`; lane facts): JSON.
	#[wasm_bindgen]
	pub fn light_scene_facts(scene: u32, rgba: &[u8], width: u32, height: u32, request: String) -> Result<String, JsValue> {
		let request = json::parse(&request).map_err(|e| JsValue::from_str(&format!("the light facts' request is not JSON: {e:?}")))?;
		if rgba.len() < width as usize * height as usize * 4 {
			return Err(JsValue::from_str("the frame is shorter than its size"));
		}
		SCENES.with(|s| s.borrow().get(scene as usize).and_then(Option::as_ref).map(|r| crate::light_facts::scene_facts(r, rgba, width as usize, height as usize, &request).to_json())).ok_or_else(|| JsValue::from_str(&format!("no light scene under {scene}")))
	}

	/// Lets go of a held scene.
	#[wasm_bindgen]
	pub fn light_scene_close(scene: u32) {
		SCENES.with(|s| {
			if let Some(slot) = s.borrow_mut().get_mut(scene as usize) {
				*slot = None;
			}
		});
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// A ray down onto a front-facing triangle meets it at its distance; from below it does not.
	#[test]
	fn a_front_sided_triangle_is_met_from_the_front_only() {
		let tri = [[-1.0, 0.0, -1.0], [-1.0, 0.0, 1.0], [1.0, 0.0, 0.0]];
		let solid = Solid { tris: vec![tri], min: [-1.0, 0.0, -1.0], max: [1.0, 0.0, 1.0], side: Side::Front, nodes: Vec::new() };
		let down = hit([0.0, 2.0, 0.0], [0.0, -1.0, 0.0], &solid);
		let up = hit([0.0, -2.0, 0.0], [0.0, 1.0, 0.0], &solid);
		// the triangle's normal (edge1 x edge2) points up: met from above only
		assert_eq!(down, Some(2.0));
		assert_eq!(up, None);
		let double = Solid { side: Side::Double, ..solid };
		assert_eq!(hit([0.0, -2.0, 0.0], [0.0, 1.0, 0.0], &double), Some(2.0));
	}

	/// The box tree finds the same nearest distance as testing every triangle, for rays from everywhere at a mesh of
	/// many small triangles, each face kind.
	#[test]
	fn the_box_tree_meets_what_every_triangle_meets() {
		let mut seed = 7u64;
		let mut rnd = move || {
			seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
			((seed >> 11) as f64) / ((1u64 << 53) as f64) * 2.0 - 1.0
		};
		let mut tris = Vec::new();
		for _ in 0..2000 {
			let c = [rnd() * 3.0, rnd() * 3.0, rnd() * 3.0];
			tris.push([c, [c[0] + rnd() * 0.3, c[1] + rnd() * 0.3, c[2]], [c[0], c[1] + rnd() * 0.3, c[2] + rnd() * 0.3]]);
		}
		for side in [Side::Front, Side::Back, Side::Double] {
			let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
			for t in &tris {
				for p in t {
					for k in 0..3 {
						min[k] = min[k].min(p[k]);
						max[k] = max[k].max(p[k]);
					}
				}
			}
			let flat = Solid { tris: tris.clone(), min, max, side, nodes: Vec::new() };
			let mut tree = Solid { tris: tris.clone(), min, max, side, nodes: Vec::new() };
			tree.index();
			assert!(!tree.nodes.is_empty());
			let mut met = 0;
			for _ in 0..3000 {
				let o = [rnd() * 6.0, rnd() * 6.0, rnd() * 6.0];
				let d = [rnd(), rnd(), rnd()];
				let l = dot(d, d).sqrt();
				let d = [d[0] / l, d[1] / l, d[2] / l];
				let (a, b) = (hit(o, d, &flat), hit(o, d, &tree));
				assert_eq!(a, b);
				met += a.is_some() as usize;
			}
			assert!(met > 100, "{met}");
		}
	}

	/// The light scene of saved projects at frame 0 through the export camera, timed: CC_LIGHT_DOCS=<dir of
	/// .cclayproject>. Prints the lights (kind, owner id, casts) and the mesh groups.
	#[test]
	#[ignore]
	fn light_scene_on_projects() {
		let Some(dir) = std::env::var_os("CC_LIGHT_DOCS") else { return };
		for e in std::fs::read_dir(dir).unwrap() {
			let p = e.unwrap().path();
			let doc = cc_doc::json::parse(&std::fs::read_to_string(&p).unwrap()).unwrap();
			let request = cc_doc::json::parse(r#"{"frame":0,"width":1920,"height":1080,"view":"timeline"}"#).unwrap();
			let t = std::time::Instant::now();
			let scene = light_scene(&doc, &request);
			let ms = t.elapsed().as_secs_f64() * 1000.0;
			match scene {
				Ok(s) => {
					let lights: Vec<String> = s.nodes.get("lights").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|l| format!("{}:{}:{}", l.get("type").and_then(Value::as_str).unwrap_or(""), l.path(&["owner", "sceneObjectId"]).and_then(Value::as_str).unwrap_or("-"), l.get("castShadow").and_then(Value::as_bool).unwrap_or(false))).collect();
					eprintln!("{} {ms:.0} ms lights {lights:?} groups/triangles {:?}", p.file_name().unwrap().to_string_lossy(), s.size());
				}
				Err(e) => eprintln!("{} refused: {}", p.file_name().unwrap().to_string_lossy(), e.message()),
			}
		}
	}
}
