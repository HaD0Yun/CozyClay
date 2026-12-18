//! three.js r187 `examples/jsm/geometries/ConvexGeometry.js` (72 lines) and `examples/jsm/math/ConvexHull.js`
//! (1,695 lines). Lane shapes-cut.
//!
//! The hull's objects (vertex nodes, faces, half edges) live in arenas and point at each other by index, where the
//! JS points by reference; the order of every list and every floating operation is the JS's, so the faces come out
//! in the JS's order. Only what `setFromPoints` reaches is ported (not `setFromObject`, `containsPoint`,
//! `intersectRay`).

use crate::buffer::{Attribute, Geometry};

type V3 = [f64; 3];

fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
	[a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn scale(a: V3, s: f64) -> V3 {
	[a[0] * s, a[1] * s, a[2] * s]
}
fn length(a: V3) -> f64 {
	(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
/// `normalize()`: `divideScalar(length() || 1)`.
fn normalize(a: V3) -> V3 {
	let l = length(a);
	scale(a, 1.0 / if l == 0.0 || l.is_nan() { 1.0 } else { l })
}

const VISIBLE: u8 = 0;
const DELETED: u8 = 1;

/// `VertexNode`.
struct Vertex {
	point: V3,
	prev: Option<usize>,
	next: Option<usize>,
	face: Option<usize>,
}

/// `Face`.
struct Face {
	normal: V3,
	midpoint: V3,
	area: f64,
	constant: f64,
	outside: Option<usize>,
	mark: u8,
	edge: usize,
}

/// `HalfEdge`.
struct HalfEdge {
	vertex: usize,
	prev: usize,
	next: usize,
	twin: Option<usize>,
	face: usize,
}

/// `VertexList`.
#[derive(Clone, Copy, Default)]
struct List {
	head: Option<usize>,
	tail: Option<usize>,
}

/// `ConvexHull`.
pub struct ConvexHull {
	tolerance: f64,
	faces: Vec<usize>,
	new_faces: Vec<usize>,
	assigned: List,
	unassigned: List,
	vertices: Vec<usize>,
	vertex: Vec<Vertex>,
	face: Vec<Face>,
	edge: Vec<HalfEdge>,
}

impl ConvexHull {
	fn new() -> ConvexHull {
		ConvexHull { tolerance: -1.0, faces: Vec::new(), new_faces: Vec::new(), assigned: List::default(), unassigned: List::default(), vertices: Vec::new(), vertex: Vec::new(), face: Vec::new(), edge: Vec::new() }
	}

	/// `new ConvexHull().setFromPoints(points)`.
	pub fn from_points(points: &[V3]) -> ConvexHull {
		let mut hull = ConvexHull::new();
		if points.len() >= 4 {
			for &point in points {
				hull.vertex.push(Vertex { point, prev: None, next: None, face: None });
				hull.vertices.push(hull.vertex.len() - 1);
			}
			hull.compute();
		}
		hull
	}

	/// The faces as the JS's `faces` lists them: per face the points around it (from `face.edge`, following
	/// `next`, each edge's head) and its normal.
	pub fn face_points(&self) -> Vec<(Vec<V3>, V3)> {
		self.faces
			.iter()
			.map(|&f| {
				let start = self.face[f].edge;
				let mut edge = start;
				let mut points = Vec::new();
				loop {
					points.push(self.vertex[self.edge[edge].vertex].point);
					edge = self.edge[edge].next;
					if edge == start {
						break;
					}
				}
				(points, self.face[f].normal)
			})
			.collect()
	}

	// ---- VertexList operations on `assigned` / `unassigned`

	fn list_insert_before(&mut self, assigned: bool, target: usize, v: usize) {
		let prev = self.vertex[target].prev;
		self.vertex[v].prev = prev;
		self.vertex[v].next = Some(target);
		match prev {
			None => self.list(assigned).head = Some(v),
			Some(p) => self.vertex[p].next = Some(v),
		}
		self.vertex[target].prev = Some(v);
	}
	fn list(&mut self, assigned: bool) -> &mut List {
		if assigned { &mut self.assigned } else { &mut self.unassigned }
	}
	fn list_append(&mut self, assigned: bool, v: usize) {
		let l = *self.list(assigned);
		match l.head {
			None => self.list(assigned).head = Some(v),
			Some(_) => {
				let t = l.tail.unwrap();
				self.vertex[t].next = Some(v);
			}
		}
		self.vertex[v].prev = l.tail;
		self.vertex[v].next = None;
		self.list(assigned).tail = Some(v);
	}
	fn list_append_chain(&mut self, assigned: bool, mut v: usize) {
		let l = *self.list(assigned);
		match l.head {
			None => self.list(assigned).head = Some(v),
			Some(_) => {
				let t = l.tail.unwrap();
				self.vertex[t].next = Some(v);
			}
		}
		self.vertex[v].prev = l.tail;
		while let Some(n) = self.vertex[v].next {
			v = n;
		}
		self.list(assigned).tail = Some(v);
	}
	fn list_remove(&mut self, assigned: bool, v: usize) {
		let (prev, next) = (self.vertex[v].prev, self.vertex[v].next);
		match prev {
			None => self.list(assigned).head = next,
			Some(p) => self.vertex[p].next = next,
		}
		match next {
			None => self.list(assigned).tail = prev,
			Some(n) => self.vertex[n].prev = prev,
		}
	}
	fn list_remove_sub_list(&mut self, assigned: bool, a: usize, b: usize) {
		let (prev, next) = (self.vertex[a].prev, self.vertex[b].next);
		match prev {
			None => self.list(assigned).head = next,
			Some(p) => self.vertex[p].next = next,
		}
		match next {
			None => self.list(assigned).tail = prev,
			Some(n) => self.vertex[n].prev = prev,
		}
	}

	// ---- Face and HalfEdge

	/// `Face.create(a, b, c)`.
	fn face_create(&mut self, a: usize, b: usize, c: usize) -> usize {
		let f = self.face.len();
		let e0 = self.edge.len();
		let (e1, e2) = (e0 + 1, e0 + 2);
		self.edge.push(HalfEdge { vertex: a, prev: e2, next: e1, twin: None, face: f });
		self.edge.push(HalfEdge { vertex: b, prev: e0, next: e2, twin: None, face: f });
		self.edge.push(HalfEdge { vertex: c, prev: e1, next: e0, twin: None, face: f });
		self.face.push(Face { normal: [0.0; 3], midpoint: [0.0; 3], area: 0.0, constant: 0.0, outside: None, mark: VISIBLE, edge: e0 });
		self.face_compute(f);
		f
	}
	/// `face.getEdge(i)`.
	fn get_edge(&self, f: usize, mut i: i32) -> usize {
		let mut edge = self.face[f].edge;
		while i > 0 {
			edge = self.edge[edge].next;
			i -= 1;
		}
		while i < 0 {
			edge = self.edge[edge].prev;
			i += 1;
		}
		edge
	}
	/// `edge.head()` and `edge.tail()` (every edge of a face has a `prev`).
	fn head(&self, e: usize) -> usize {
		self.edge[e].vertex
	}
	fn tail(&self, e: usize) -> usize {
		self.edge[self.edge[e].prev].vertex
	}
	fn set_twin(&mut self, a: usize, b: usize) {
		self.edge[a].twin = Some(b);
		self.edge[b].twin = Some(a);
	}
	/// `face.compute()`: Triangle.getNormal, getMidpoint, getArea.
	fn face_compute(&mut self, f: usize) {
		let e = self.face[f].edge;
		let a = self.vertex[self.tail(e)].point;
		let b = self.vertex[self.head(e)].point;
		let c = self.vertex[self.head(self.edge[e].next)].point;
		let n = cross(sub(c, b), sub(a, b));
		let lsq = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
		let normal = if lsq > 0.0 { scale(n, 1.0 / lsq.sqrt()) } else { [0.0; 3] };
		let midpoint = scale(add(add(a, b), c), 1.0 / 3.0);
		let area = length(cross(sub(c, b), sub(a, b))) * 0.5;
		let face = &mut self.face[f];
		face.normal = normal;
		face.midpoint = midpoint;
		face.area = area;
		face.constant = dot(normal, midpoint);
	}
	/// `face.distanceToPoint(point)`.
	fn distance(&self, f: usize, point: V3) -> f64 {
		dot(self.face[f].normal, point) - self.face[f].constant
	}

	// ---- ConvexHull

	fn add_vertex_to_face(&mut self, v: usize, f: usize) {
		self.vertex[v].face = Some(f);
		match self.face[f].outside {
			None => self.list_append(true, v),
			Some(o) => self.list_insert_before(true, o, v),
		}
		self.face[f].outside = Some(v);
	}
	fn remove_vertex_from_face(&mut self, v: usize, f: usize) {
		if Some(v) == self.face[f].outside {
			match self.vertex[v].next {
				Some(n) if self.vertex[n].face == Some(f) => self.face[f].outside = Some(n),
				_ => self.face[f].outside = None,
			}
		}
		self.list_remove(true, v);
	}
	fn remove_all_vertices_from_face(&mut self, f: usize) -> Option<usize> {
		let start = self.face[f].outside?;
		let mut end = start;
		while let Some(n) = self.vertex[end].next {
			if self.vertex[n].face != Some(f) {
				break;
			}
			end = n;
		}
		self.list_remove_sub_list(true, start, end);
		self.vertex[start].prev = None;
		self.vertex[end].next = None;
		self.face[f].outside = None;
		Some(start)
	}
	fn delete_face_vertices(&mut self, f: usize, absorbing: Option<usize>) {
		let Some(face_vertices) = self.remove_all_vertices_from_face(f) else { return };
		match absorbing {
			None => self.list_append_chain(false, face_vertices),
			Some(absorbing) => {
				let mut vertex = Some(face_vertices);
				while let Some(v) = vertex {
					let next = self.vertex[v].next;
					if self.distance(absorbing, self.vertex[v].point) > self.tolerance {
						self.add_vertex_to_face(v, absorbing);
					} else {
						self.list_append(false, v);
					}
					vertex = next;
				}
			}
		}
	}
	fn resolve_unassigned_points(&mut self) {
		let mut vertex = self.unassigned.head;
		while let Some(v) = vertex {
			let next = self.vertex[v].next;
			let mut max_distance = self.tolerance;
			let mut max_face = None;
			for i in 0..self.new_faces.len() {
				let f = self.new_faces[i];
				if self.face[f].mark == VISIBLE {
					let d = self.distance(f, self.vertex[v].point);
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
				self.add_vertex_to_face(v, f);
			}
			vertex = next;
		}
	}
	fn compute_extremes(&mut self) -> ([usize; 3], [usize; 3]) {
		let first = self.vertices[0];
		let (mut min_v, mut max_v) = ([first; 3], [first; 3]);
		let (mut min, mut max) = (self.vertex[first].point, self.vertex[first].point);
		for &v in &self.vertices {
			let point = self.vertex[v].point;
			for j in 0..3 {
				if point[j] < min[j] {
					min[j] = point[j];
					min_v[j] = v;
				}
			}
			for j in 0..3 {
				if point[j] > max[j] {
					max[j] = point[j];
					max_v[j] = v;
				}
			}
		}
		self.tolerance = 3.0 * f64::EPSILON * (min[0].abs().max(max[0].abs()) + min[1].abs().max(max[1].abs()) + min[2].abs().max(max[2].abs()));
		(min_v, max_v)
	}
	fn compute_initial_hull(&mut self) {
		let (min, max) = self.compute_extremes();
		let p = |s: &ConvexHull, v: usize| s.vertex[v].point;
		let mut max_distance = 0.0;
		let mut index = 0;
		for i in 0..3 {
			let d = p(self, max[i])[i] - p(self, min[i])[i];
			if d > max_distance {
				max_distance = d;
				index = i;
			}
		}
		let v0 = min[index];
		let v1 = max[index];
		// the point farthest from the line v0 v1 (Line3.closestPointToPoint, clamped)
		let mut v2: Option<usize> = None;
		max_distance = 0.0;
		let (start, end) = (p(self, v0), p(self, v1));
		for &v in &self.vertices {
			if v != v0 && v != v1 {
				let point = p(self, v);
				let start_p = sub(point, start);
				let start_end = sub(end, start);
				let start_end2 = dot(start_end, start_end);
				let t = if start_end2 == 0.0 { 0.0 } else { (dot(start_end, start_p) / start_end2).min(1.0).max(0.0) };
				let closest = add(scale(sub(end, start), t), start);
				let d = sub(closest, point);
				let distance = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
				if distance > max_distance {
					max_distance = distance;
					v2 = Some(v);
				}
			}
		}
		// the JS reads v2.point of an undefined v2 and throws when every point lies on that line
		let v2 = v2.expect("ConvexHull: every point on one line");
		// the point farthest from the plane v0 v1 v2 (Plane.setFromCoplanarPoints)
		let mut v3: Option<usize> = None;
		max_distance = -1.0;
		let (a, b, c) = (p(self, v0), p(self, v1), p(self, v2));
		let normal = normalize(cross(sub(c, b), sub(a, b)));
		let constant = -dot(a, normal);
		for &v in &self.vertices {
			if v != v0 && v != v1 && v != v2 {
				let d = (dot(normal, p(self, v)) + constant).abs();
				if d > max_distance {
					max_distance = d;
					v3 = Some(v);
				}
			}
		}
		let v3 = v3.unwrap();
		let mut faces = Vec::with_capacity(4);
		if dot(normal, p(self, v3)) + constant < 0.0 {
			faces.push(self.face_create(v0, v1, v2));
			faces.push(self.face_create(v3, v1, v0));
			faces.push(self.face_create(v3, v2, v1));
			faces.push(self.face_create(v3, v0, v2));
			for i in 0..3 {
				let j = (i + 1) % 3;
				let (x, y) = (self.get_edge(faces[i + 1], 2), self.get_edge(faces[0], j as i32));
				self.set_twin(x, y);
				let (x, y) = (self.get_edge(faces[i + 1], 1), self.get_edge(faces[j + 1], 0));
				self.set_twin(x, y);
			}
		} else {
			faces.push(self.face_create(v0, v2, v1));
			faces.push(self.face_create(v3, v0, v1));
			faces.push(self.face_create(v3, v1, v2));
			faces.push(self.face_create(v3, v2, v0));
			for i in 0..3 {
				let j = (i + 1) % 3;
				let (x, y) = (self.get_edge(faces[i + 1], 2), self.get_edge(faces[0], ((3 - i) % 3) as i32));
				self.set_twin(x, y);
				let (x, y) = (self.get_edge(faces[i + 1], 0), self.get_edge(faces[j + 1], 1));
				self.set_twin(x, y);
			}
		}
		self.faces.extend_from_slice(&faces);
		for k in 0..self.vertices.len() {
			let v = self.vertices[k];
			if v != v0 && v != v1 && v != v2 && v != v3 {
				let mut max_distance = self.tolerance;
				let mut max_face = None;
				for j in 0..4 {
					let d = self.distance(self.faces[j], p(self, v));
					if d > max_distance {
						max_distance = d;
						max_face = Some(self.faces[j]);
					}
				}
				if let Some(f) = max_face {
					self.add_vertex_to_face(v, f);
				}
			}
		}
	}
	fn reindex_faces(&mut self) {
		let active: Vec<usize> = self.faces.iter().copied().filter(|&f| self.face[f].mark == VISIBLE).collect();
		self.faces = active;
	}
	fn next_vertex_to_add(&self) -> Option<usize> {
		let first = self.assigned.head?;
		let mut eye_vertex = None;
		let mut max_distance = 0.0;
		let eye_face = self.vertex[first].face.unwrap();
		let mut vertex = self.face[eye_face].outside;
		while let Some(v) = vertex {
			let d = self.distance(eye_face, self.vertex[v].point);
			if d > max_distance {
				max_distance = d;
				eye_vertex = Some(v);
			}
			vertex = self.vertex[v].next;
			if let Some(n) = vertex {
				if self.vertex[n].face != Some(eye_face) {
					break;
				}
			}
		}
		eye_vertex
	}
	fn compute_horizon(&mut self, eye_point: V3, cross_edge: Option<usize>, f: usize, horizon: &mut Vec<usize>) {
		self.delete_face_vertices(f, None);
		self.face[f].mark = DELETED;
		let (mut edge, cross_edge) = match cross_edge {
			None => {
				let e = self.get_edge(f, 0);
				(e, e)
			}
			Some(c) => (self.edge[c].next, c),
		};
		loop {
			let twin = self.edge[edge].twin.unwrap();
			let opposite = self.edge[twin].face;
			if self.face[opposite].mark == VISIBLE {
				if self.distance(opposite, eye_point) > self.tolerance {
					self.compute_horizon(eye_point, Some(twin), opposite, horizon);
				} else {
					horizon.push(edge);
				}
			}
			edge = self.edge[edge].next;
			if edge == cross_edge {
				break;
			}
		}
	}
	fn add_adjoining_face(&mut self, eye_vertex: usize, horizon_edge: usize) -> usize {
		let f = self.face_create(eye_vertex, self.tail(horizon_edge), self.head(horizon_edge));
		self.faces.push(f);
		let last = self.get_edge(f, -1);
		let twin = self.edge[horizon_edge].twin.unwrap();
		self.set_twin(last, twin);
		self.get_edge(f, 0)
	}
	fn add_new_faces(&mut self, eye_vertex: usize, horizon: &[usize]) {
		self.new_faces.clear();
		let mut first_side_edge: Option<usize> = None;
		let mut previous_side_edge: Option<usize> = None;
		for &horizon_edge in horizon {
			let side_edge = self.add_adjoining_face(eye_vertex, horizon_edge);
			match first_side_edge {
				None => first_side_edge = Some(side_edge),
				Some(_) => {
					let n = self.edge[side_edge].next;
					self.set_twin(n, previous_side_edge.unwrap());
				}
			}
			self.new_faces.push(self.edge[side_edge].face);
			previous_side_edge = Some(side_edge);
		}
		let n = self.edge[first_side_edge.unwrap()].next;
		self.set_twin(n, previous_side_edge.unwrap());
	}
	fn add_vertex_to_hull(&mut self, eye_vertex: usize) {
		let mut horizon = Vec::new();
		self.unassigned = List::default();
		let face = self.vertex[eye_vertex].face.unwrap();
		self.remove_vertex_from_face(eye_vertex, face);
		self.compute_horizon(self.vertex[eye_vertex].point, None, face, &mut horizon);
		self.add_new_faces(eye_vertex, &horizon);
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
		self.new_faces.clear();
	}
}

/// `new ConvexGeometry(points)`: non-indexed, flat facet normals.
pub fn convex_geometry(points: &[[f64; 3]]) -> Geometry {
	let hull = ConvexHull::from_points(points);
	let (mut vertices, mut normals) = (Vec::new(), Vec::new());
	for (face_points, normal) in hull.face_points() {
		for point in face_points {
			vertices.extend(point.iter().map(|&x| x as f32));
			normals.extend(normal.iter().map(|&x| x as f32));
		}
	}
	let mut geometry = Geometry::new();
	geometry.set_attribute("position", Attribute::new(3, vertices));
	geometry.set_attribute("normal", Attribute::new(3, normals));
	geometry
}
