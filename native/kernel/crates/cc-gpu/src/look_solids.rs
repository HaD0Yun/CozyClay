//! Figure look: the convex solids of the looks.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - three.js r187 `examples/jsm/math/ConvexHull.js` (quickhull, step for step: the same faces in the same order) and
//!   `examples/jsm/geometries/ConvexGeometry.js`, which block.js and cube.js draw their hulls with
//! - `src/lowvis/looks/parts.js` solidsOf (a part's convex solid as { joint, v, t, n, e, c, h })
//! - `src/lowvis/looks/solids.js 41` (LOOK_SOLIDS: the same from the corners kept in drawn-solids.js)
//! - `src/lowvis/looks/block-shapes.js 50` (MAN, the block look's proportion table) is in `look_block.rs`
//!
//! Measured by: through looks (module cases looks.jsonl: every block and cube hull as drawn).
use crate::looks::{add, cross, dot, length, normalize, rig17, scale, sub, to_fixed, triangle_normal, Geometry, V3};

const VISIBLE: u8 = 0;
const DELETED: u8 = 1;

#[derive(Debug, Clone)]
struct Vertex {
	point: V3,
	prev: Option<usize>,
	next: Option<usize>,
	face: Option<usize>,
}

#[derive(Debug, Clone)]
struct Face {
	normal: V3,
	constant: f64,
	outside: Option<usize>,
	mark: u8,
	edge: usize,
}

#[derive(Debug, Clone)]
struct HalfEdge {
	vertex: usize,
	prev: usize,
	next: usize,
	twin: Option<usize>,
	face: usize,
}

#[derive(Debug, Clone, Default)]
struct List {
	head: Option<usize>,
	tail: Option<usize>,
}

/// `ConvexHull` (three r187).
#[derive(Debug, Clone, Default)]
pub struct ConvexHull {
	tolerance: f64,
	/// the hull's faces (indices into `all_faces`), after `setFromPoints`
	faces: Vec<usize>,
	new_faces: Vec<usize>,
	assigned: List,
	unassigned: List,
	vertices: Vec<Vertex>,
	all_faces: Vec<Face>,
	edges: Vec<HalfEdge>,
}

impl ConvexHull {
	pub fn set_from_points(points: &[V3]) -> ConvexHull {
		let mut h = ConvexHull { tolerance: -1.0, ..Default::default() };
		if points.len() >= 4 {
			h.vertices = points.iter().map(|&p| Vertex { point: p, prev: None, next: None, face: None }).collect();
			h.compute();
		}
		h
	}

	// ---- the vertex lists
	fn list_append(&mut self, which: bool, v: usize) {
		let tail = self.list(which).tail;
		match tail {
			None => self.list_mut(which).head = Some(v),
			Some(t) => self.vertices[t].next = Some(v),
		}
		self.vertices[v].prev = tail;
		self.vertices[v].next = None;
		self.list_mut(which).tail = Some(v);
	}
	fn list_append_chain(&mut self, which: bool, v: usize) {
		let tail = self.list(which).tail;
		match tail {
			None => self.list_mut(which).head = Some(v),
			Some(t) => self.vertices[t].next = Some(v),
		}
		self.vertices[v].prev = tail;
		let mut v = v;
		while let Some(n) = self.vertices[v].next {
			v = n;
		}
		self.list_mut(which).tail = Some(v);
	}
	fn list_insert_before(&mut self, which: bool, target: usize, v: usize) {
		self.vertices[v].prev = self.vertices[target].prev;
		self.vertices[v].next = Some(target);
		match self.vertices[v].prev {
			None => self.list_mut(which).head = Some(v),
			Some(p) => self.vertices[p].next = Some(v),
		}
		self.vertices[target].prev = Some(v);
	}
	fn list_remove(&mut self, which: bool, v: usize) {
		let (prev, next) = (self.vertices[v].prev, self.vertices[v].next);
		match prev {
			None => self.list_mut(which).head = next,
			Some(p) => self.vertices[p].next = next,
		}
		match next {
			None => self.list_mut(which).tail = prev,
			Some(n) => self.vertices[n].prev = prev,
		}
	}
	fn list_remove_sub(&mut self, which: bool, a: usize, b: usize) {
		let (ap, bn) = (self.vertices[a].prev, self.vertices[b].next);
		match ap {
			None => self.list_mut(which).head = bn,
			Some(p) => self.vertices[p].next = bn,
		}
		match bn {
			None => self.list_mut(which).tail = ap,
			Some(n) => self.vertices[n].prev = ap,
		}
	}
	fn list(&self, assigned: bool) -> &List {
		if assigned {
			&self.assigned
		} else {
			&self.unassigned
		}
	}
	fn list_mut(&mut self, assigned: bool) -> &mut List {
		if assigned {
			&mut self.assigned
		} else {
			&mut self.unassigned
		}
	}

	// ---- faces and half edges
	fn face_create(&mut self, a: usize, b: usize, c: usize) -> usize {
		let f = self.all_faces.len();
		let e0 = self.edges.len();
		let (e1, e2) = (e0 + 1, e0 + 2);
		self.edges.push(HalfEdge { vertex: a, prev: e2, next: e1, twin: None, face: f });
		self.edges.push(HalfEdge { vertex: b, prev: e0, next: e2, twin: None, face: f });
		self.edges.push(HalfEdge { vertex: c, prev: e1, next: e0, twin: None, face: f });
		self.all_faces.push(Face { normal: [0.0; 3], constant: 0.0, outside: None, mark: VISIBLE, edge: e0 });
		self.face_compute(f);
		f
	}
	fn face_compute(&mut self, f: usize) {
		let e = self.all_faces[f].edge;
		let a = self.vertices[self.edge_tail(e).unwrap()].point;
		let b = self.vertices[self.edges[e].vertex].point;
		let c = self.vertices[self.edges[self.edges[e].next].vertex].point;
		let normal = triangle_normal(a, b, c);
		let midpoint = scale(add(add(a, b), c), 1.0 / 3.0);
		self.all_faces[f].normal = normal;
		self.all_faces[f].constant = dot(normal, midpoint);
	}
	fn face_edge(&self, f: usize, i: i32) -> usize {
		let mut e = self.all_faces[f].edge;
		let mut i = i;
		while i > 0 {
			e = self.edges[e].next;
			i -= 1;
		}
		while i < 0 {
			e = self.edges[e].prev;
			i += 1;
		}
		e
	}
	fn distance(&self, f: usize, p: V3) -> f64 {
		dot(self.all_faces[f].normal, p) - self.all_faces[f].constant
	}
	fn edge_tail(&self, e: usize) -> Option<usize> {
		Some(self.edges[self.edges[e].prev].vertex)
	}
	fn set_twin(&mut self, a: usize, b: usize) {
		self.edges[a].twin = Some(b);
		self.edges[b].twin = Some(a);
	}

	// ---- quickhull
	fn add_vertex_to_face(&mut self, v: usize, f: usize) {
		self.vertices[v].face = Some(f);
		match self.all_faces[f].outside {
			None => self.list_append(true, v),
			Some(o) => self.list_insert_before(true, o, v),
		}
		self.all_faces[f].outside = Some(v);
	}
	fn remove_vertex_from_face(&mut self, v: usize, f: usize) {
		if Some(v) == self.all_faces[f].outside {
			let next = self.vertices[v].next;
			self.all_faces[f].outside = match next {
				Some(n) if self.vertices[n].face == Some(f) => Some(n),
				_ => None,
			};
		}
		self.list_remove(true, v);
	}
	fn remove_all_vertices_from_face(&mut self, f: usize) -> Option<usize> {
		let start = self.all_faces[f].outside?;
		let mut end = start;
		while let Some(n) = self.vertices[end].next {
			if self.vertices[n].face != Some(f) {
				break;
			}
			end = n;
		}
		self.list_remove_sub(true, start, end);
		self.vertices[start].prev = None;
		self.vertices[end].next = None;
		self.all_faces[f].outside = None;
		Some(start)
	}
	fn delete_face_vertices(&mut self, f: usize, absorbing: Option<usize>) {
		let Some(first) = self.remove_all_vertices_from_face(f) else { return };
		match absorbing {
			None => self.list_append_chain(false, first),
			Some(af) => {
				let mut v = Some(first);
				while let Some(x) = v {
					let next = self.vertices[x].next;
					let d = self.distance(af, self.vertices[x].point);
					if d > self.tolerance {
						self.add_vertex_to_face(x, af);
					} else {
						self.list_append(false, x);
					}
					v = next;
				}
			}
		}
	}
	fn resolve_unassigned_points(&mut self) {
		let mut v = self.unassigned.head;
		while let Some(x) = v {
			let next = self.vertices[x].next;
			let mut max_distance = self.tolerance;
			let mut max_face = None;
			for i in 0..self.new_faces.len() {
				let f = self.new_faces[i];
				if self.all_faces[f].mark == VISIBLE {
					let d = self.distance(f, self.vertices[x].point);
					if d > max_distance {
						max_distance = d;
						max_face = Some(f);
					}
					if max_distance > 1000.0 * self.tolerance {
						break;
					}
				}
			}
			if let Some(f) = max_face {
				self.add_vertex_to_face(x, f);
			}
			v = next;
		}
	}
	fn compute_extremes(&mut self) -> ([usize; 3], [usize; 3]) {
		let mut min_v = [0usize; 3];
		let mut max_v = [0usize; 3];
		let mut min = self.vertices[0].point;
		let mut max = self.vertices[0].point;
		for i in 0..self.vertices.len() {
			let p = self.vertices[i].point;
			for j in 0..3 {
				if p[j] < min[j] {
					min[j] = p[j];
					min_v[j] = i;
				}
			}
			for j in 0..3 {
				if p[j] > max[j] {
					max[j] = p[j];
					max_v[j] = i;
				}
			}
		}
		self.tolerance = 3.0 * f64::EPSILON * (min[0].abs().max(max[0].abs()) + min[1].abs().max(max[1].abs()) + min[2].abs().max(max[2].abs()));
		(min_v, max_v)
	}
	fn compute_initial_hull(&mut self) {
		let (min, max) = self.compute_extremes();
		let mut max_distance = 0.0;
		let mut index = 0;
		for i in 0..3 {
			let d = self.vertices[max[i]].point[i] - self.vertices[min[i]].point[i];
			if d > max_distance {
				max_distance = d;
				index = i;
			}
		}
		let v0 = min[index];
		let v1 = max[index];
		let (p0, p1) = (self.vertices[v0].point, self.vertices[v1].point);
		let mut v2 = None;
		max_distance = 0.0;
		for i in 0..self.vertices.len() {
			if i != v0 && i != v1 {
				let p = self.vertices[i].point;
				let closest = line_closest_point(p0, p1, p);
				let d = sub(closest, p);
				let d = dot(d, d);
				if d > max_distance {
					max_distance = d;
					v2 = Some(i);
				}
			}
		}
		let v2 = v2.expect("ConvexHull: points on a line");
		// _plane.setFromCoplanarPoints(v0, v1, v2)
		let p2 = self.vertices[v2].point;
		let pn = normalize(cross(sub(p2, p1), sub(p0, p1)));
		let pc = -dot(p0, pn);
		let plane_distance = |p: V3| dot(pn, p) + pc;
		max_distance = -1.0;
		let mut v3 = None;
		for i in 0..self.vertices.len() {
			if i != v0 && i != v1 && i != v2 {
				let d = plane_distance(self.vertices[i].point).abs();
				if d > max_distance {
					max_distance = d;
					v3 = Some(i);
				}
			}
		}
		let v3 = v3.expect("ConvexHull: four points");
		let mut faces = vec![];
		if plane_distance(self.vertices[v3].point) < 0.0 {
			faces.push(self.face_create(v0, v1, v2));
			faces.push(self.face_create(v3, v1, v0));
			faces.push(self.face_create(v3, v2, v1));
			faces.push(self.face_create(v3, v0, v2));
			for i in 0..3 {
				let j = (i + 1) % 3;
				let a = self.face_edge(faces[i + 1], 2);
				let b = self.face_edge(faces[0], j as i32);
				self.set_twin(a, b);
				let a = self.face_edge(faces[i + 1], 1);
				let b = self.face_edge(faces[j + 1], 0);
				self.set_twin(a, b);
			}
		} else {
			faces.push(self.face_create(v0, v2, v1));
			faces.push(self.face_create(v3, v0, v1));
			faces.push(self.face_create(v3, v1, v2));
			faces.push(self.face_create(v3, v2, v0));
			for i in 0..3 {
				let j = (i + 1) % 3;
				let a = self.face_edge(faces[i + 1], 2);
				let b = self.face_edge(faces[0], ((3 - i) % 3) as i32);
				self.set_twin(a, b);
				let a = self.face_edge(faces[i + 1], 0);
				let b = self.face_edge(faces[j + 1], 1);
				self.set_twin(a, b);
			}
		}
		self.faces.extend_from_slice(&faces);
		for i in 0..self.vertices.len() {
			if i != v0 && i != v1 && i != v2 && i != v3 {
				let mut max_d = self.tolerance;
				let mut max_face = None;
				for j in 0..4 {
					let d = self.distance(self.faces[j], self.vertices[i].point);
					if d > max_d {
						max_d = d;
						max_face = Some(self.faces[j]);
					}
				}
				if let Some(f) = max_face {
					self.add_vertex_to_face(i, f);
				}
			}
		}
	}
	fn reindex_faces(&mut self) {
		self.faces = self.faces.iter().copied().filter(|&f| self.all_faces[f].mark == VISIBLE).collect();
	}
	fn next_vertex_to_add(&self) -> Option<usize> {
		let first = self.assigned.head?;
		let eye_face = self.vertices[first].face.unwrap();
		let mut eye = None;
		let mut max_distance = 0.0;
		let mut v = self.all_faces[eye_face].outside;
		while let Some(x) = v {
			let d = self.distance(eye_face, self.vertices[x].point);
			if d > max_distance {
				max_distance = d;
				eye = Some(x);
			}
			v = self.vertices[x].next;
			if let Some(n) = v {
				if self.vertices[n].face != Some(eye_face) {
					break;
				}
			}
		}
		eye
	}
	fn compute_horizon(&mut self, eye_point: V3, cross_edge: Option<usize>, face: usize, horizon: &mut Vec<usize>) {
		self.delete_face_vertices(face, None);
		self.all_faces[face].mark = DELETED;
		let (mut edge, cross_edge) = match cross_edge {
			None => {
				let e = self.face_edge(face, 0);
				(e, e)
			}
			Some(c) => (self.edges[c].next, c),
		};
		loop {
			let twin = self.edges[edge].twin.unwrap();
			let opposite = self.edges[twin].face;
			if self.all_faces[opposite].mark == VISIBLE {
				if self.distance(opposite, eye_point) > self.tolerance {
					self.compute_horizon(eye_point, Some(twin), opposite, horizon);
				} else {
					horizon.push(edge);
				}
			}
			edge = self.edges[edge].next;
			if edge == cross_edge {
				break;
			}
		}
	}
	fn add_adjoining_face(&mut self, eye: usize, horizon_edge: usize) -> usize {
		let tail = self.edge_tail(horizon_edge).unwrap();
		let head = self.edges[horizon_edge].vertex;
		let f = self.face_create(eye, tail, head);
		self.faces.push(f);
		let last = self.face_edge(f, -1);
		let twin = self.edges[horizon_edge].twin.unwrap();
		self.set_twin(last, twin);
		self.face_edge(f, 0)
	}
	fn add_new_faces(&mut self, eye: usize, horizon: &[usize]) {
		self.new_faces = vec![];
		let mut first_side: Option<usize> = None;
		let mut previous_side: Option<usize> = None;
		for &h in horizon {
			let side = self.add_adjoining_face(eye, h);
			match first_side {
				None => first_side = Some(side),
				Some(_) => {
					let n = self.edges[side].next;
					self.set_twin(n, previous_side.unwrap());
				}
			}
			self.new_faces.push(self.edges[side].face);
			previous_side = Some(side);
		}
		let n = self.edges[first_side.unwrap()].next;
		self.set_twin(n, previous_side.unwrap());
	}
	fn add_vertex_to_hull(&mut self, eye: usize) {
		let mut horizon = vec![];
		self.unassigned = List::default();
		let face = self.vertices[eye].face.unwrap();
		self.remove_vertex_from_face(eye, face);
		self.compute_horizon(self.vertices[eye].point, None, face, &mut horizon);
		self.add_new_faces(eye, &horizon);
		self.resolve_unassigned_points();
	}
	fn compute(&mut self) {
		self.compute_initial_hull();
		while let Some(v) = self.next_vertex_to_add() {
			self.add_vertex_to_hull(v);
		}
		self.reindex_faces();
		self.assigned = List::default();
		self.unassigned = List::default();
		self.new_faces = vec![];
	}

	/// Per face of the hull: its normal and its corners as three walks them (`edge.head()` from the face's edge on).
	pub fn faces(&self) -> Vec<(V3, Vec<V3>)> {
		self.faces
			.iter()
			.map(|&f| {
				let start = self.all_faces[f].edge;
				let mut e = start;
				let mut pts = vec![];
				loop {
					pts.push(self.vertices[self.edges[e].vertex].point);
					e = self.edges[e].next;
					if e == start {
						break;
					}
				}
				(self.all_faces[f].normal, pts)
			})
			.collect()
	}

	/// Per face: (normal, [(tail, head, normal of the twin's face)] per edge from the face's edge on).
	fn face_edges(&self) -> Vec<(V3, Vec<(V3, V3, V3)>)> {
		self.faces
			.iter()
			.map(|&f| {
				let start = self.all_faces[f].edge;
				let mut e = start;
				let mut out = vec![];
				loop {
					let tail = self.vertices[self.edge_tail(e).unwrap()].point;
					let head = self.vertices[self.edges[e].vertex].point;
					let twin_face = self.edges[self.edges[e].twin.unwrap()].face;
					out.push((tail, head, self.all_faces[twin_face].normal));
					e = self.edges[e].next;
					if e == start {
						break;
					}
				}
				(self.all_faces[f].normal, out)
			})
			.collect()
	}
}

/// `Line3.closestPointToPoint(point, true)`
fn line_closest_point(start: V3, end: V3, point: V3) -> V3 {
	let start_p = sub(point, start);
	let start_end = sub(end, start);
	let se2 = dot(start_end, start_end);
	let t = if se2 == 0.0 { 0.0 } else { (dot(start_end, start_p) / se2).clamp(0.0, 1.0) };
	// delta(target).multiplyScalar(t).add(start)
	add(scale(start_end, t), start)
}

/// `new ConvexGeometry(points)`: per hull face, its corners and the face normal at each.
pub fn convex_geometry(points: &[V3]) -> Geometry {
	let hull = ConvexHull::set_from_points(points);
	let (mut vertices, mut normals) = (vec![], vec![]);
	for (n, pts) in hull.faces() {
		for p in pts {
			vertices.extend_from_slice(&p);
			normals.extend_from_slice(&n);
		}
	}
	Geometry::new("BufferGeometry", &vertices, Some(&normals), None)
}

/// One solid as solidsOf gives it.
#[derive(Debug, Clone)]
pub struct Solid {
	pub joint: usize,
	pub v: Vec<V3>,
	pub t: Vec<Vec<usize>>,
	pub n: Vec<V3>,
	pub e: Vec<(usize, usize, V3, V3)>,
	pub c: V3,
	pub h: V3,
}

fn key(a: &V3) -> String {
	a.iter().map(|x| to_fixed(*x, 6)).collect::<Vec<_>>().join(",")
}

/// An insertion-ordered map with JS Map's `set` (a key set again keeps its place).
struct OrderedMap<T> {
	keys: Vec<String>,
	values: Vec<T>,
	at: std::collections::HashMap<String, usize>,
}

impl<T> OrderedMap<T> {
	fn new() -> Self {
		OrderedMap { keys: vec![], values: vec![], at: std::collections::HashMap::new() }
	}
	fn set(&mut self, k: String, v: T) {
		match self.at.get(&k) {
			Some(&i) => self.values[i] = v,
			None => {
				self.at.insert(k.clone(), self.keys.len());
				self.keys.push(k);
				self.values.push(v);
			}
		}
	}
	fn get(&self, k: &str) -> Option<&T> {
		self.at.get(k).map(|&i| &self.values[i])
	}
}

fn bounds(v: &[V3]) -> (V3, V3) {
	let mut lo = [f64::INFINITY; 3];
	let mut hi = [f64::NEG_INFINITY; 3];
	for p in v {
		for k in 0..3 {
			lo[k] = lo[k].min(p[k]);
			hi[k] = hi[k].max(p[k]);
		}
	}
	([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0], [(hi[0] - lo[0]) / 2.0, (hi[1] - lo[1]) / 2.0, (hi[2] - lo[2]) / 2.0])
}

/// parts.js `solidsOf(parts)`: per part ({ joint name, geometry in rest world space }) not on a hand, its convex solid.
pub fn solids_of(parts: &[(String, Geometry)]) -> Vec<Solid> {
	let rig = rig17();
	parts
		.iter()
		.filter(|(joint, _)| !joint.ends_with("Hand"))
		.map(|(joint, geometry)| {
			let j = rig.index(joint);
			let r = rig.rest[j];
			let pts: Vec<V3> = (0..geometry.count()).map(|i| { let a = geometry.point(i); [a[0] - r[0], a[1] - r[1], a[2] - r[2]] }).collect();
			let hull = ConvexHull::set_from_points(&pts);
			let mut at: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
			let mut v: Vec<V3> = vec![];
			let mut t = vec![];
			let mut n = OrderedMap::new();
			let mut e = OrderedMap::new();
			let mut corner = |p: V3, v: &mut Vec<V3>| -> usize {
				let k = key(&p);
				*at.entry(k).or_insert_with(|| {
					v.push(p);
					v.len() - 1
				})
			};
			for (normal, edges) in hull.face_edges() {
				n.set(key(&normal), normal);
				let mut tri = vec![];
				for (tail, head, twin_normal) in edges {
					let (a, b) = (corner(tail, &mut v), corner(head, &mut v));
					let (p, q) = (a.min(b), a.max(b));
					tri.push(corner(head, &mut v));
					e.set(format!("{p},{q}"), (p, q, normal, twin_normal));
				}
				t.push(tri);
			}
			let (c, h) = bounds(&v);
			Solid { joint: j, v, t, n: n.values, e: e.values, c, h }
		})
		.collect()
}

/// solids.js `normalOf(v, [ib, ic, ia])`
fn normal_of(v: &[V3], tri: &[usize]) -> V3 {
	let (a, b, c) = (v[tri[2]], v[tri[0]], v[tri[1]]);
	let (tx, ty, tz, ux, uy, uz) = (c[0] - b[0], c[1] - b[1], c[2] - b[2], a[0] - b[0], a[1] - b[1], a[2] - b[2]);
	let (x, y, z) = (ty * uz - tz * uy, tz * ux - tx * uz, tx * uy - ty * ux);
	let l = x * x + y * y + z * z;
	if !(l > 0.0) {
		return [0.0; 3];
	}
	let s = 1.0 / cc_doc::math::sqrt(l);
	[x * s, y * s, z * s]
}

/// solids.js `solidOf({ joint, v, t })`
pub fn solid_of(joint: usize, v: Vec<V3>, t: Vec<Vec<usize>>) -> Solid {
	let normals: Vec<V3> = t.iter().map(|tri| normal_of(&v, tri)).collect();
	let edges = |tri: &Vec<usize>| -> Vec<(usize, usize)> { (0..tri.len()).map(|i| (tri[(i + 2) % 3], tri[i])).collect() };
	let mut owner: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
	for (f, tri) in t.iter().enumerate() {
		for (p, q) in edges(tri) {
			owner.insert(format!("{p},{q}"), f);
		}
	}
	let mut n = OrderedMap::new();
	let mut e = OrderedMap::new();
	for (f, tri) in t.iter().enumerate() {
		n.set(key(&normals[f]), normals[f]);
		for (tail, head) in edges(tri) {
			let (p, q) = (tail.min(head), tail.max(head));
			let other = owner.get(&format!("{head},{tail}")).map(|&o| normals[o]).unwrap_or([f64::NAN; 3]);
			e.set(format!("{p},{q}"), (p, q, normals[f], other));
		}
	}
	let _ = n.get("");
	let (c, h) = bounds(&v);
	Solid { joint, v, t, n: n.values, e: e.values, c, h }
}

/// `length` kept for the hull's callers.
pub fn _len(a: V3) -> f64 {
	length(a)
}

/// The module against the JS original's records: the hulls are measured through looks (looks.jsonl, the block and
/// cube cases, whose hull geometries are compared vertex by vertex in order).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	crate::looks::check(inputs).into_iter().filter(|r| r.case.contains(" block ") || r.case.contains(" cube ")).collect()
}
