//! The model-facing measures of the Studio page that read what the stage draws, measured on the scene the page's
//! viewport session draws (crate cc-view's scene graph of the document at the playhead, the sculpt parts' meshes from
//! crate cc-shape) instead of the three.js scene: the tops and parts of describe (`src/lowvis/studio/tops.js`, whose
//! arithmetic is cc-told's `studio::tops`), contact gaps (`src/lowvis/studio/gaps.js`, cc-told's `studio::gaps`) and
//! the drawn set of the box person probe (`src/box-person-probe.js` setView, ported here one to one).
//!
//! The JS is the specification: for the same drawn scene the same answer (numbers within 1e-5, text byte for byte).
//! What the JS reads of a three.js object is read from the graph node that ports it (cc-view `scene::three_object`):
//! `visible`, `layers`, `userData` marks (`sceneObjectId`, `beautyOnly`, `ghost`, `sculptPart`), the geometry's
//! position, index, groups and draw range, the material's side, and `matrixWorld` as updateMatrixWorld computes it.

use cc_doc::json::Value;
use cc_doc::math;
use cc_motion::js::JsVal;
use cc_shape::group::GroupMesh;
use cc_view::scene::three_geometry::Geometry;
use cc_view::scene::three_object::{self as t, Draws, Graph, M4, V3};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// three.js FrontSide, BackSide, DoubleSide.
const FRONT: i32 = 0;
const BACK: i32 = 1;
const DOUBLE: i32 = 2;
const DEG: f64 = math::PI / 180.0;

type Built = Rc<Option<Vec<GroupMesh>>>;

thread_local! {
	/// Sculpt groups already built, by recipe text (the page shares a sculpt's geometry the same way).
	static BUILT: RefCell<HashMap<String, Built>> = RefCell::new(HashMap::new());
}

/// `buildSculptGroup(recipe)` as the page's viewport builds it (crate cc-viewport list.rs), or None when it refuses.
fn sculpt_group(recipe: &Value) -> Built {
	let key = recipe.to_json();
	if let Some(b) = BUILT.with(|c| c.borrow().get(&key).cloned()) {
		return b;
	}
	let parts = cc_shape::recipe::expand_sculpt_parts(recipe);
	let steps = cc_shape::run::crate_steps();
	let mut warn = vec![];
	let built: Built = Rc::new(match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cc_shape::group::try_build_sculpt_group_with(&parts, &steps, &mut warn))) {
		Ok(Ok(meshes)) => Some(meshes),
		_ => None,
	});
	BUILT.with(|c| {
		let mut c = c.borrow_mut();
		if c.len() > 512 {
			c.clear();
		}
		c.insert(key, built.clone());
	});
	built
}

/// One drawn mesh's instances (an InstancedMesh: `count` and each `instanceMatrix`).
#[derive(Clone, Debug)]
pub struct Instances {
	pub count: usize,
	pub matrices: Vec<M4>,
}

/// The scene the page's viewport draws: cc-view's graph with the sculpt parts' geometry filled from cc-shape.
pub struct Drawn {
	pub graph: Graph,
	pub instances: HashMap<usize, Instances>,
}

fn user<'a>(graph: &'a Graph, id: usize, key: &str) -> Option<&'a Value> {
	graph.nodes[id].user.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}
/// A JS truthy test of a userData value.
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

impl Drawn {
	/// The document `doc` (`{ activeSceneId, scene }`) at `frame` as the viewport session draws it.
	pub fn of(doc: &Value, frame: u32, show: &cc_view::scene::EditorShow) -> Drawn {
		let mut graph = cc_view::scene::build::graph_at(doc, frame, show);
		let scene = doc.get("scene").unwrap_or(&Value::Null);
		let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
		let mut instances = HashMap::new();
		for id in 0..graph.nodes.len() {
			let Draws::Item { geometry, .. } = graph.nodes[id].draws else { continue };
			if graph.geometries[geometry].pending.is_none() {
				continue;
			}
			// a sculpt part's stand-in: the mesh of the same name in its object's group (cc-viewport fill_shapes)
			let owner = graph.owner(id, &["sceneObjectId"]);
			let Some(oid) = owner.get("sceneObjectId").and_then(Value::as_str) else { continue };
			let Some(recipe) = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(oid)).and_then(|o| o.get("recipe")) else { continue };
			let built = sculpt_group(recipe);
			let Some(meshes) = built.as_ref() else { continue };
			let Some(mesh) = meshes.iter().find(|m| m.name == graph.nodes[id].name) else { continue };
			graph.geometries[geometry] = geometry_of(mesh);
			if let (true, Some(inst)) = (mesh.instanced, &mesh.instances) {
				let matrices = (0..inst.count).map(|k| std::array::from_fn(|j| inst.matrix[k * 16 + j] as f64)).collect();
				instances.insert(id, Instances { count: inst.count, matrices });
			}
		}
		Drawn { graph, instances }
	}

	/// The node of an object's group: the first in traverse order marked with its id and not a ghost (tops.js and
	/// gaps.js `groups`).
	pub fn group(&self, object_id: &str) -> Option<usize> {
		self.graph.traverse().into_iter().find(|&id| user(&self.graph, id, "sceneObjectId").and_then(Value::as_str) == Some(object_id) && !truthy(user(&self.graph, id, "ghost")))
	}

	fn has_position(&self, id: usize) -> bool {
		match &self.graph.nodes[id].draws {
			Draws::Item { geometry, .. } => {
				let g = &self.graph.geometries[*geometry];
				g.pending.is_none() && (!g.position.is_empty() || !g.kind.is_empty())
			}
			_ => false,
		}
	}
	fn is_mesh(&self, id: usize) -> bool {
		matches!(self.graph.nodes[id].draws, Draws::Item { kind: "Mesh" | "InstancedMesh" | "SkinnedMesh", .. })
	}
	fn is_instanced(&self, id: usize) -> bool {
		matches!(self.graph.nodes[id].draws, Draws::Item { kind: "InstancedMesh", .. })
	}
	fn geometry(&self, id: usize) -> Option<&Geometry> {
		match &self.graph.nodes[id].draws {
			Draws::Item { geometry, .. } => Some(&self.graph.geometries[*geometry]),
			_ => None,
		}
	}
	/// The material's side, or one per material (three.js side numbers); None: no material.
	fn sides(&self, id: usize) -> Option<Vec<i32>> {
		let Draws::Item { materials, .. } = &self.graph.nodes[id].draws else { return None };
		if materials.is_empty() {
			return None;
		}
		Some(materials.iter().map(|m| match m.param("side") {
			Some(Value::Num(n)) => *n as i32,
			Some(Value::Str(s)) if s == "double" => DOUBLE,
			Some(Value::Str(s)) if s == "back" => BACK,
			_ => FRONT,
		}).collect())
	}

	// ---- tops.js: objectTops and objectParts over the group as cc-told's port reads a three.js tree ----

	/// One node as tops.rs reads a three.js object (its module header names the fields).
	fn tree(&self, id: usize) -> JsVal {
		let node = &self.graph.nodes[id];
		let nums = |v: &[f64]| JsVal::array(v.iter().map(|x| JsVal::Num(*x)).collect());
		let mut fields: Vec<(String, JsVal)> = vec![
			("isMesh".into(), JsVal::Bool(self.is_mesh(id))),
			("isInstancedMesh".into(), JsVal::Bool(self.is_instanced(id))),
			("visible".into(), JsVal::Bool(node.visible)),
			("beautyOnly".into(), JsVal::Bool(truthy(user(&self.graph, id, "beautyOnly")))),
			("sceneObjectId".into(), match user(&self.graph, id, "sceneObjectId") {
				Some(Value::Str(s)) => JsVal::Str(s.clone()),
				Some(v) if truthy(Some(v)) => JsVal::Bool(true),
				_ => JsVal::Undef,
			}),
			("layers".into(), JsVal::Num(node.layers as f64)),
			("position".into(), nums(&node.position)),
			("quaternion".into(), nums(&node.quaternion)),
			("scale".into(), nums(&node.scale)),
			("matrixAutoUpdate".into(), JsVal::Bool(node.matrix.is_none())),
			("matrix".into(), node.matrix.map_or(JsVal::Null, |m| nums(&m))),
			("name".into(), JsVal::Str(node.name.clone())),
			("sculptPart".into(), match user(&self.graph, id, "sculptPart") {
				Some(Value::Str(s)) => JsVal::Str(s.clone()),
				_ => JsVal::Undef,
			}),
			("children".into(), JsVal::array(node.children.iter().map(|&c| self.tree(c)).collect())),
		];
		if let (true, Some(g)) = (self.has_position(id), self.geometry(id)) {
			let flat: Vec<f64> = g.position.iter().flat_map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]).collect();
			let index = g.index.as_ref().map_or(JsVal::Null, |ix| nums(&ix.iter().map(|i| *i as f64).collect::<Vec<_>>()));
			let groups = JsVal::array(g.groups.iter().map(|(s, c, m)| JsVal::object(vec![("start".into(), JsVal::Num(*s as f64)), ("count".into(), JsVal::Num(*c as f64)), ("materialIndex".into(), JsVal::Num(*m as f64))])).collect());
			let range = JsVal::object(vec![("start".into(), JsVal::Num(g.draw_range.0 as f64)), ("count".into(), g.draw_range.1.map_or(JsVal::Null, |c| JsVal::Num(c as f64)))]);
			fields.push(("geometry".into(), JsVal::object(vec![("position".into(), nums(&flat)), ("index".into(), index), ("drawRange".into(), range), ("groups".into(), groups), ("boundingBox".into(), JsVal::Null), ("boundingSphere".into(), JsVal::Null)])));
		} else {
			fields.push(("geometry".into(), JsVal::object(vec![("position".into(), JsVal::Undef)])));
		}
		fields.push(("material".into(), match self.sides(id) {
			None => JsVal::Undef,
			Some(s) if s.len() == 1 && !self.many_materials(id) => JsVal::Num(s[0] as f64),
			Some(s) => JsVal::array(s.iter().map(|x| JsVal::Num(*x as f64)).collect()),
		}));
		JsVal::object(fields)
	}
	/// A mesh drawn with a list of materials (one per geometry group): a multi-material mesh in three.js.
	fn many_materials(&self, id: usize) -> bool {
		matches!(&self.graph.nodes[id].draws, Draws::Item { materials, .. } if materials.len() > 1)
	}
	/// The group's tree with its parent's world (tops.rs `parentMatrixWorld`).
	fn root_tree(&self, root: usize) -> JsVal {
		let JsVal::Obj(fields) = self.tree(root) else { unreachable!() };
		let mut fields: Vec<(String, JsVal)> = fields.to_vec();
		let parent = self.graph.nodes[root].parent.map_or(t::IDENTITY, |p| self.graph.world(p));
		fields.push(("parentMatrixWorld".into(), JsVal::array(parent.iter().map(|x| JsVal::Num(*x)).collect())));
		JsVal::object(fields)
	}
	/// tops.js `objectTops(group)` (default options); [] when the object is not drawn.
	pub fn tops(&self, object_id: &str) -> JsVal {
		match self.group(object_id) {
			None => JsVal::array(vec![]),
			Some(root) => cc_told::studio::tops::object_tops(&self.root_tree(root), &JsVal::Undef).unwrap_or_else(|_| JsVal::array(vec![])),
		}
	}
	/// tops.js `objectParts(group)`; [] when the object is not drawn.
	pub fn parts(&self, object_id: &str) -> JsVal {
		match self.group(object_id) {
			None => JsVal::array(vec![]),
			Some(root) => cc_told::studio::tops::object_parts(&self.root_tree(root), &JsVal::Undef).unwrap_or_else(|_| JsVal::array(vec![])),
		}
	}

	// ---- gaps.js: partsOf ----

	/// gaps.js `meshesOf(root)`: the meshes the group draws (visible, not beauty only, layer 0, with positions; a
	/// nested object's not), instanced ones too, in traverse order.
	fn gap_meshes(&self, root: usize) -> Vec<usize> {
		fn walk(d: &Drawn, id: usize, out: &mut Vec<usize>) {
			let node = &d.graph.nodes[id];
			if !node.visible || truthy(user(&d.graph, id, "beautyOnly")) {
				return;
			}
			if d.is_mesh(id) && node.layers & 1 != 0 && d.has_position(id) {
				out.push(id);
			}
			for &c in &node.children {
				if !truthy(user(&d.graph, c, "sceneObjectId")) {
					walk(d, c, out);
				}
			}
		}
		let mut out = Vec::new();
		for &c in &self.graph.nodes[root].children {
			walk(self, c, &mut out);
		}
		out
	}
	/// gaps.js `partsOf(root)` as triangle soups: each drawn mesh (each instance of an instanced one), its triangles
	/// in the object's own frame (its place and turn left out, its scale kept), stored as float32.
	pub fn soups(&self, root: usize) -> Vec<Vec<f64>> {
		let (place, turn, _) = t::decompose(&self.graph.world(root));
		let to_own = t::invert(&t::compose(place, turn, [1.0, 1.0, 1.0]));
		let mut out = Vec::new();
		for id in self.gap_meshes(root) {
			let Some(g) = self.geometry(id) else { continue };
			let base = t::mul(&to_own, &self.graph.world(id));
			let corners: Vec<[f32; 3]> = match &g.index {
				Some(ix) => ix.iter().map(|&i| g.position.get(i as usize).copied().unwrap_or([f32::NAN; 3])).collect(),
				None => g.position.clone(),
			};
			let soup = |m: &M4| -> Vec<f64> { corners.iter().flat_map(|p| { let q = t::apply_m4([p[0] as f64, p[1] as f64, p[2] as f64], m); [q[0] as f32 as f64, q[1] as f32 as f64, q[2] as f32 as f64] }).collect() };
			match (self.is_instanced(id), self.instances.get(&id)) {
				(true, Some(inst)) => {
					for k in 0..inst.count {
						out.push(soup(&t::mul(&base, &inst.matrices[k])));
					}
				}
				(true, None) => {}
				_ => out.push(soup(&base)),
			}
		}
		out
	}
	/// gaps.js `contactGaps` query over the drawn scene.
	pub fn gaps(&self, args: &JsVal) -> JsVal {
		cc_told::studio::gaps::contact_gaps_with(&|id| self.group(id).map(|root| self.soups(root)), args)
	}
}

/// cc-shape's geometry as cc-view's (positions stored as float32, as both keep them).
fn geometry_of(mesh: &GroupMesh) -> Geometry {
	let g = &mesh.geometry;
	let position = g.attribute("position").map_or_else(Vec::new, |a| a.array.chunks_exact(a.size.max(1)).map(|c| [c[0], *c.get(1).unwrap_or(&0.0), *c.get(2).unwrap_or(&0.0)]).collect());
	Geometry {
		kind: "BufferGeometry",
		position,
		index: g.index.clone(),
		groups: g.groups.iter().map(|gr| (gr.start as u32, gr.count as u32, gr.material_index as u32)).collect(),
		draw_range: (g.draw_range.0 as u32, g.draw_range.1.map(|c| c as u32)),
		..Default::default()
	}
}

// ---- box-person-probe.js setView: the drawn set as box-person-path.js reads it ----

/// Box3 (three.js), f64.
#[derive(Clone, Copy, Debug)]
struct Box3 {
	min: V3,
	max: V3,
}
impl Box3 {
	fn empty() -> Box3 {
		Box3 { min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3] }
	}
	fn is_empty(&self) -> bool {
		self.max[0] < self.min[0] || self.max[1] < self.min[1] || self.max[2] < self.min[2]
	}
	fn expand(&mut self, p: V3) {
		for k in 0..3 {
			self.min[k] = self.min[k].min(p[k]);
			self.max[k] = self.max[k].max(p[k]);
		}
	}
	/// Box3.applyMatrix4: the eight corners transformed (an empty box stays as it is).
	fn apply_m4(&self, m: &M4) -> Box3 {
		if self.is_empty() {
			return *self;
		}
		let (a, b) = (self.min, self.max);
		let mut out = Box3::empty();
		for p in [[a[0], a[1], a[2]], [a[0], a[1], b[2]], [a[0], b[1], a[2]], [a[0], b[1], b[2]], [b[0], a[1], a[2]], [b[0], a[1], b[2]], [b[0], b[1], a[2]], [b[0], b[1], b[2]]] {
			out.expand(t::apply_m4(p, m));
		}
		out
	}
}
fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dist_sq(a: V3, b: V3) -> f64 {
	let d = sub(a, b);
	dot(d, d)
}
/// Vector3.normalize: divideScalar(length || 1).
fn normalize(a: V3) -> V3 {
	let l = math::sqrt(dot(a, a));
	let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
	let k = 1.0 / l;
	[a[0] * k, a[1] * k, a[2] * k]
}
/// Vector3.transformDirection (normalised).
fn transform_direction(v: V3, e: &M4) -> V3 {
	normalize([e[0] * v[0] + e[4] * v[1] + e[8] * v[2], e[1] * v[0] + e[5] * v[1] + e[9] * v[2], e[2] * v[0] + e[6] * v[1] + e[10] * v[2]])
}
/// Matrix4.getMaxScaleOnAxis.
fn max_scale_on_axis(e: &M4) -> f64 {
	let x = e[0] * e[0] + e[1] * e[1] + e[2] * e[2];
	let y = e[4] * e[4] + e[5] * e[5] + e[6] * e[6];
	let z = e[8] * e[8] + e[9] * e[9] + e[10] * e[10];
	math::sqrt(x.max(y).max(z))
}

/// A ray (three.js Ray).
#[derive(Clone, Copy, Debug)]
struct Ray {
	origin: V3,
	direction: V3,
}
impl Ray {
	fn at(&self, s: f64) -> V3 {
		[self.origin[0] + self.direction[0] * s, self.origin[1] + self.direction[1] * s, self.origin[2] + self.direction[2] * s]
	}
	/// Ray.intersectSphere.
	fn intersect_sphere(&self, center: V3, radius: f64) -> Option<V3> {
		let v = sub(center, self.origin);
		let tca = dot(v, self.direction);
		let d2 = dot(v, v) - tca * tca;
		let radius2 = radius * radius;
		if d2 > radius2 {
			return None;
		}
		let thc = math::sqrt(radius2 - d2);
		let (t0, t1) = (tca - thc, tca + thc);
		if t1 < 0.0 {
			return None;
		}
		if t0 < 0.0 {
			return Some(self.at(t1));
		}
		Some(self.at(t0))
	}
	/// Ray.intersectsBox (Ray.intersectBox(box) !== null).
	fn intersects_box(&self, b: &Box3) -> bool {
		let (inv, o) = ([1.0 / self.direction[0], 1.0 / self.direction[1], 1.0 / self.direction[2]], self.origin);
		let (mut tmin, mut tmax) = if inv[0] >= 0.0 { ((b.min[0] - o[0]) * inv[0], (b.max[0] - o[0]) * inv[0]) } else { ((b.max[0] - o[0]) * inv[0], (b.min[0] - o[0]) * inv[0]) };
		let (tymin, tymax) = if inv[1] >= 0.0 { ((b.min[1] - o[1]) * inv[1], (b.max[1] - o[1]) * inv[1]) } else { ((b.max[1] - o[1]) * inv[1], (b.min[1] - o[1]) * inv[1]) };
		if tmin > tymax || tymin > tmax {
			return false;
		}
		if tymin > tmin || tmin.is_nan() {
			tmin = tymin;
		}
		if tymax < tmax || tmax.is_nan() {
			tmax = tymax;
		}
		let (tzmin, tzmax) = if inv[2] >= 0.0 { ((b.min[2] - o[2]) * inv[2], (b.max[2] - o[2]) * inv[2]) } else { ((b.max[2] - o[2]) * inv[2], (b.min[2] - o[2]) * inv[2]) };
		if tmin > tzmax || tzmin > tmax {
			return false;
		}
		if tzmax < tmax || tmax.is_nan() {
			tmax = tzmax;
		}
		let _ = tzmin;
		!(tmax < 0.0)
	}
	/// Ray.intersectTriangle: three.js r187's watertight test, as cc-told ports it.
	fn intersect_triangle(&self, a: V3, b: V3, c: V3, backface_culling: bool) -> Option<V3> {
		cc_told::studio::first_hit::Ray { origin: self.origin, direction: self.direction }.intersect_triangle(a, b, c, backface_culling)
	}
}

/// One mesh of the set: its world matrix, the correction to where its record says it is, the box it covers.
struct Entry {
	node: usize,
	id: String,
	to_world: M4,
	from_world: M4,
	bx: Box3,
	sphere: (V3, f64),
	local_box: Box3,
}

/// One crossing of a ray with a mesh, in world space: the point and the face's normal.
struct Crossing {
	point: V3,
	normal: V3,
}

/// The drawn set (box-person-probe.js `setView(scene, records)`): column, along and front over the drawn meshes.
pub struct SetView {
	entries: Vec<Entry>,
	/// Each drawn object's group and its correction.
	groups: Vec<(String, usize, M4)>,
	/// The records as authored now (null: none given).
	records: Option<Vec<Value>>,
	drawn: Drawn,
}

fn num_or(v: Option<&Value>, d: f64) -> f64 {
	match v {
		None | Some(Value::Null) => d,
		Some(Value::Num(n)) => *n,
		Some(Value::Bool(b)) => f64::from(u8::from(*b)),
		Some(_) => f64::NAN,
	}
}
fn record_id(o: &Value) -> Option<&str> {
	o.get("id").and_then(Value::as_str)
}
/// box-person-probe.js `recordMatrix(o)`.
fn record_matrix(o: &Value) -> M4 {
	let q = t::q_from_euler([num_or(o.get("rotX"), 0.0) * DEG, num_or(o.get("rot"), 0.0) * DEG, num_or(o.get("rotZ"), 0.0) * DEG], t::Order::Xyz);
	t::compose([num_or(o.get("x"), 0.0), num_or(o.get("y"), 0.0), num_or(o.get("z"), 0.0)], q, [num_or(o.get("scaleX"), 1.0), num_or(o.get("scaleY"), 1.0), num_or(o.get("scaleZ"), 1.0)])
}
/// box-person-probe.js `placedPerFrame(o, byId)`: a route, a carrier, or a routed parent.
fn placed_per_frame(o: Option<&Value>, records: &[Value], seen: &mut Vec<String>) -> bool {
	let Some(o) = o else { return false };
	let id = record_id(o).unwrap_or("").to_string();
	if seen.contains(&id) {
		return false;
	}
	let routed = o.get("path").and_then(|p| p.get("points")).and_then(Value::as_arr).is_some_and(|p| !p.is_empty());
	if routed || truthy(o.get("attach")) {
		return true;
	}
	seen.push(id);
	let parent = o.get("parent").and_then(Value::as_str);
	let parent_row = parent.and_then(|p| records.iter().find(|r| record_id(r) == Some(p)));
	placed_per_frame(parent_row, records, seen)
}

impl SetView {
	/// setView over the drawn scene; `records` (the objects as authored now) correct what the stage has not drawn yet.
	pub fn of(drawn: Drawn, records: Option<Vec<Value>>) -> SetView {
		let graph = &drawn.graph;
		let mut corrections: Vec<(usize, Option<M4>)> = Vec::new();
		let mut entries = Vec::new();
		let mut groups: Vec<(String, usize, M4)> = Vec::new();
		// traverseVisible: a hidden node and everything under it is skipped
		let mut stack = vec![Graph::ROOT];
		let mut order = Vec::new();
		while let Some(id) = stack.pop() {
			if !graph.nodes[id].visible {
				continue;
			}
			order.push(id);
			for &c in graph.nodes[id].children.iter().rev() {
				stack.push(c);
			}
		}
		for id in order {
			if !drawn.is_mesh(id) || drawn.is_instanced(id) || graph.nodes[id].layers & 1 == 0 || !drawn.has_position(id) {
				continue;
			}
			let mut group = None;
			let mut ghost = false;
			let mut at = Some(id);
			while let Some(i) = at {
				if truthy(user(graph, i, "ghost")) {
					ghost = true;
					break;
				}
				if group.is_none() && truthy(user(graph, i, "sceneObjectId")) {
					group = Some(i);
				}
				at = graph.nodes[i].parent;
			}
			if ghost {
				continue;
			}
			let Some(group) = group else { continue };
			let object_id = match user(graph, group, "sceneObjectId") {
				Some(Value::Str(s)) => s.clone(),
				_ => String::new(),
			};
			let to_world = match corrections.iter().find(|(g, _)| *g == group) {
				Some((_, v)) => *v,
				None => {
					let value = match &records {
						None => Some(t::IDENTITY),
						Some(list) => {
							let record = list.iter().find(|r| record_id(r) == Some(object_id.as_str()));
							match record {
								None => None,
								Some(r) if truthy(r.get("hidden")) => None,
								Some(r) if !placed_per_frame(Some(r), list, &mut Vec::new()) => {
									let parent = graph.nodes[group].parent.map_or(t::IDENTITY, |p| graph.world(p));
									Some(t::mul(&t::mul(&parent, &record_matrix(r)), &t::invert(&graph.world(group))))
								}
								Some(_) => Some(t::IDENTITY),
							}
						}
					};
					corrections.push((group, value));
					value
				}
			};
			let Some(to_world) = to_world else { continue };
			let g = drawn.geometry(id).unwrap();
			let mut local_box = Box3::empty();
			for p in &g.position {
				local_box.expand([p[0] as f64, p[1] as f64, p[2] as f64]);
			}
			// computeBoundingSphere: the box's centre, the farthest corner from it
			let center = if local_box.is_empty() { [0.0; 3] } else { [(local_box.min[0] + local_box.max[0]) * 0.5, (local_box.min[1] + local_box.max[1]) * 0.5, (local_box.min[2] + local_box.max[2]) * 0.5] };
			let mut r2: f64 = 0.0;
			for p in &g.position {
				r2 = r2.max(dist_sq(center, [p[0] as f64, p[1] as f64, p[2] as f64]));
			}
			let world = graph.world(id);
			let bx = local_box.apply_m4(&world).apply_m4(&to_world);
			entries.push(Entry { node: id, id: object_id.clone(), to_world, from_world: t::invert(&to_world), bx, sphere: (center, math::sqrt(r2)), local_box });
			match groups.iter_mut().find(|(k, _, _)| *k == object_id) {
				Some(slot) => *slot = (object_id, group, to_world),
				None => groups.push((object_id, group, to_world)),
			}
		}
		SetView { entries, groups, records, drawn }
	}

	/// Mesh.raycast of one entry's mesh with a ray of world space moved by the entry's inverse correction (near 0,
	/// far Infinity): every crossing, nearest first, as points and normals in world space.
	fn cast(&self, entry: &Entry, origin: V3, direction: V3) -> Vec<Crossing> {
		let graph = &self.drawn.graph;
		let ray = Ray { origin: t::apply_m4(origin, &entry.from_world), direction: transform_direction(direction, &entry.from_world) };
		let Some(sides) = self.drawn.sides(entry.node) else { return vec![] };
		let many = self.drawn.many_materials(entry.node);
		let world = graph.world(entry.node);
		let g = self.drawn.geometry(entry.node).unwrap();
		// the bounding sphere in the world
		let (center, radius) = (t::apply_m4(entry.sphere.0, &world), entry.sphere.1 * max_scale_on_axis(&world));
		if !(dist_sq(ray.origin, center) <= radius * radius) && ray.intersect_sphere(center, radius).is_none() {
			return vec![];
		}
		let inverse = t::invert(&world);
		let local = Ray { origin: t::apply_m4(ray.origin, &inverse), direction: transform_direction(ray.direction, &inverse) };
		if !local.intersects_box(&entry.local_box) {
			return vec![];
		}
		let vertex = |i: f64| -> V3 {
			if !(i >= 0.0) || (i as usize) >= g.position.len() {
				return [f64::NAN; 3];
			}
			let p = g.position[i as usize];
			[p[0] as f64, p[1] as f64, p[2] as f64]
		};
		let index_x = |i: usize| -> f64 {
			match &g.index {
				Some(ix) => ix.get(i).map_or(f64::NAN, |x| *x as f64),
				None => i as f64,
			}
		};
		let total = match &g.index {
			Some(ix) => ix.len() as f64,
			None => g.position.len() as f64,
		};
		let draw_start = g.draw_range.0 as f64;
		let draw_count = g.draw_range.1.map_or(f64::INFINITY, |c| c as f64);
		let mut hits: Vec<(f64, Crossing)> = Vec::new();
		let check = |side: i32, i: usize, hits: &mut Vec<(f64, Crossing)>| {
			let (a, b, c) = (vertex(index_x(i)), vertex(index_x(i + 1)), vertex(index_x(i + 2)));
			let hit = if side == BACK { local.intersect_triangle(c, b, a, true) } else { local.intersect_triangle(a, b, c, side == FRONT) };
			let Some(point) = hit else { return };
			let at = t::apply_m4(point, &world);
			let distance = math::sqrt(dist_sq(ray.origin, at));
			if distance < 0.0 || distance > f64::INFINITY {
				return;
			}
			// Triangle.getNormal(a, b, c)
			let n = cross(sub(c, b), sub(a, b));
			let len_sq = dot(n, n);
			let normal = if len_sq > 0.0 { let k = 1.0 / math::sqrt(len_sq); [n[0] * k, n[1] * k, n[2] * k] } else { [0.0; 3] };
			// box-person-probe.js: the hit's point and its face's normal back where the record says the object is
			let point = t::apply_m4(at, &entry.to_world);
			let normal = transform_direction(transform_direction(normal, &world), &entry.to_world);
			hits.push((distance, Crossing { point, normal }));
		};
		let range = |g_start: f64, g_count: f64| -> (usize, usize) {
			let start = g_start.max(draw_start);
			let end = total.min((g_start + g_count).min(draw_start + draw_count));
			(start.max(0.0) as usize, if end > 0.0 { end as usize } else { 0 })
		};
		if many {
			for &(gs, gc, mi) in &g.groups {
				let side = sides.get(mi as usize).copied().unwrap_or(FRONT);
				let (start, end) = range(gs as f64, gc as f64);
				let mut j = start;
				while j < end {
					check(side, j, &mut hits);
					j += 3;
				}
			}
		} else {
			let (start, end) = range(0.0, f64::INFINITY);
			let mut i = start;
			while i < end {
				check(sides[0], i, &mut hits);
				i += 3;
			}
		}
		hits.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap_or(std::cmp::Ordering::Equal));
		hits.into_iter().map(|(_, c)| c).collect()
	}

	/// `column(x, z)`: the solids over (x, z), each { id, bottom, top }.
	pub fn column(&self, x: f64, z: f64) -> Vec<(String, f64, f64)> {
		let mut out = Vec::new();
		for entry in &self.entries {
			let (min, max) = (entry.bx.min, entry.bx.max);
			if x < min[0] - 1e-4 || x > max[0] + 1e-4 || z < min[2] - 1e-4 || z > max[2] + 1e-4 {
				continue;
			}
			let mut faces: Vec<(f64, bool)> = self.cast(entry, [x, max[1] + 1.0, z], [0.0, -1.0, 0.0]).into_iter().chain(self.cast(entry, [x, min[1] - 1.0, z], [0.0, 1.0, 0.0]))
				.filter(|hit| hit.normal[1].abs() > 1e-3)
				.map(|hit| (hit.point[1], hit.normal[1] > 0.0))
				.collect();
			faces.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
			let faces: Vec<(f64, bool)> = faces.iter().enumerate().filter(|(i, f)| *i == 0 || f.1 != faces[i - 1].1 || (f.0 - faces[i - 1].0).abs() > 1e-5).map(|(_, f)| *f).collect();
			let mut enter: Option<f64> = None;
			for (y, up) in faces {
				if !up {
					enter.get_or_insert(y);
					continue;
				}
				out.push((entry.id.clone(), enter.unwrap_or(y), y));
				enter = None;
			}
		}
		out
	}

	/// `along(origin, direction, far)`: what a level ray from origin meets within far, nearest first.
	pub fn along(&self, origin: V3, direction: (f64, f64), far: f64) -> Vec<(String, f64)> {
		let from = origin;
		let dir = normalize([direction.0, 0.0, direction.1]);
		let to = [from[0] + dir[0] * far, from[1] + dir[1] * far, from[2] + dir[2] * far];
		let lo = [from[0].min(to[0]), from[1].min(to[1]), from[2].min(to[2])];
		let hi = [from[0].max(to[0]), from[1].max(to[1]), from[2].max(to[2])];
		let mut hits = Vec::new();
		for entry in &self.entries {
			let (min, max) = (entry.bx.min, entry.bx.max);
			if hi[0] < min[0] || lo[0] > max[0] || hi[2] < min[2] || lo[2] > max[2] || origin[1] < min[1] || origin[1] > max[1] {
				continue;
			}
			for hit in self.cast(entry, from, dir) {
				let distance = math::sqrt(dist_sq(hit.point, from));
				if distance <= far {
					hits.push((entry.id.clone(), distance));
				}
			}
		}
		hits.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
		hits
	}

	/// `front(id)`: the heading (degrees) of an object's local +z where it is drawn now; None when it has none.
	pub fn front(&self, id: &str) -> Option<f64> {
		let world = match self.groups.iter().find(|(k, _, _)| k == id) {
			Some((_, group, to_world)) => t::mul(to_world, &self.drawn.graph.world(*group)),
			None => record_matrix(self.records.as_ref()?.iter().find(|r| record_id(r) == Some(id))?),
		};
		if math::hypot(world[8], world[10]) < 1e-6 {
			return None;
		}
		Some(math::atan2(world[8], world[10]) / DEG)
	}
}
