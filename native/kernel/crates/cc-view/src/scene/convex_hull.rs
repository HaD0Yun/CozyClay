//! three.js r187 `examples/jsm/math/ConvexHull.js` (quickhull, MIT licence), ported step for step so the faces, their
//! order and each face's first edge come out the same: ConvexGeometry writes the triangles in that order, and the
//! draw's position sums depend on which diagonal splits each flat side. Objects are kept in arenas; a JS reference
//! is an index, `null` is `None`.

use super::three_object::{self as t, V3};
use cc_doc::math;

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
	midpoint: V3,
	constant: f64,
	outside: Option<usize>,
	mark: u8,
	edge: usize,
}

#[derive(Debug, Clone)]
struct Edge {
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

pub struct ConvexHull {
	tolerance: f64,
	faces: Vec<usize>,
	new_faces: Vec<usize>,
	assigned: List,
	unassigned: List,
	vertices: Vec<Vertex>,
	face_arena: Vec<Face>,
	edges: Vec<Edge>,
}

impl ConvexHull {
	/// `new ConvexHull().setFromPoints(points)`: fewer than four points give no faces.
	pub fn from_points(points: &[V3]) -> ConvexHull {
		let mut h = ConvexHull {
			tolerance: -1.0,
			faces: Vec::new(),
			new_faces: Vec::new(),
			assigned: List::default(),
			unassigned: List::default(),
			vertices: Vec::new(),
			face_arena: Vec::new(),
			edges: Vec::new(),
		};
		if points.len() >= 4 {
			h.vertices = points.iter().map(|&p| Vertex { point: p, prev: None, next: None, face: None }).collect();
			h.compute();
		}
		h
	}

	/// Per face (in `faces` order), the head points of its edges from `face.edge` on, and its normal.
	pub fn face_loops(&self) -> Vec<(Vec<V3>, V3)> {
		self.faces
			.iter()
			.map(|&f| {
				let face = &self.face_arena[f];
				let mut pts = Vec::new();
				let mut e = face.edge;
				loop {
					pts.push(self.vertices[self.edges[e].vertex].point);
					e = self.edges[e].next;
					if e == face.edge {
						break;
					}
				}
				(pts, face.normal)
			})
			.collect()
	}

	// --- VertexList -------------------------------------------------------------------------------------------

	fn list(&mut self, assigned: bool) -> &mut List {
		if assigned {
			&mut self.assigned
		} else {
			&mut self.unassigned
		}
	}
	fn list_append(&mut self, assigned: bool, v: usize) {
		let tail = self.list(assigned).tail;
		match self.list(assigned).head {
			None => self.list(assigned).head = Some(v),
			Some(_) => self.vertices[tail.unwrap()].next = Some(v),
		}
		self.vertices[v].prev = tail;
		self.vertices[v].next = None;
		self.list(assigned).tail = Some(v);
	}
	fn list_append_chain(&mut self, assigned: bool, mut v: usize) {
		let tail = self.list(assigned).tail;
		match self.list(assigned).head {
			None => self.list(assigned).head = Some(v),
			Some(_) => self.vertices[tail.unwrap()].next = Some(v),
		}
		self.vertices[v].prev = tail;
		while let Some(n) = self.vertices[v].next {
			v = n;
		}
		self.list(assigned).tail = Some(v);
	}
	fn list_insert_before(&mut self, assigned: bool, target: usize, v: usize) {
		self.vertices[v].prev = self.vertices[target].prev;
		self.vertices[v].next = Some(target);
		match self.vertices[v].prev {
			None => self.list(assigned).head = Some(v),
			Some(p) => self.vertices[p].next = Some(v),
		}
		self.vertices[target].prev = Some(v);
	}
	fn list_remove(&mut self, assigned: bool, v: usize) {
		let (prev, next) = (self.vertices[v].prev, self.vertices[v].next);
		match prev {
			None => self.list(assigned).head = next,
			Some(p) => self.vertices[p].next = next,
		}
		match next {
			None => self.list(assigned).tail = prev,
			Some(n) => self.vertices[n].prev = prev,
		}
	}
	fn list_remove_sub(&mut self, assigned: bool, a: usize, b: usize) {
		let (aprev, bnext) = (self.vertices[a].prev, self.vertices[b].next);
		match aprev {
			None => self.list(assigned).head = bnext,
			Some(p) => self.vertices[p].next = bnext,
		}
		match bnext {
			None => self.list(assigned).tail = aprev,
			Some(n) => self.vertices[n].prev = aprev,
		}
	}

	// --- Face and HalfEdge ------------------------------------------------------------------------------------

	fn face_create(&mut self, a: usize, b: usize, c: usize) -> usize {
		let f = self.face_arena.len();
		let e0 = self.edges.len();
		let (e1, e2) = (e0 + 1, e0 + 2);
		// e0.next = e2.prev = e1; e1.next = e0.prev = e2; e2.next = e1.prev = e0
		self.edges.push(Edge { vertex: a, prev: e2, next: e1, twin: None, face: f });
		self.edges.push(Edge { vertex: b, prev: e0, next: e2, twin: None, face: f });
		self.edges.push(Edge { vertex: c, prev: e1, next: e0, twin: None, face: f });
		self.face_arena.push(Face { normal: [0.0; 3], midpoint: [0.0; 3], constant: 0.0, outside: None, mark: VISIBLE, edge: e0 });
		self.face_compute(f);
		f
	}
	fn tail(&self, e: usize) -> usize {
		self.edges[self.edges[e].prev].vertex
	}
	fn head(&self, e: usize) -> usize {
		self.edges[e].vertex
	}
	fn face_compute(&mut self, f: usize) {
		let e = self.face_arena[f].edge;
		let a = self.vertices[self.tail(e)].point;
		let b = self.vertices[self.head(e)].point;
		let c = self.vertices[self.head(self.edges[e].next)].point;
		// Triangle.getNormal
		let n = t::cross(t::sub(c, b), t::sub(a, b));
		let l = t::length_sq(n);
		let normal = if l > 0.0 { t::scale(n, 1.0 / math::sqrt(l)) } else { [0.0; 3] };
		// Triangle.getMidpoint: (a + b + c) * (1 / 3)
		let midpoint = t::scale(t::add(t::add(a, b), c), 1.0 / 3.0);
		let face = &mut self.face_arena[f];
		face.normal = normal;
		face.midpoint = midpoint;
		face.constant = t::dot(normal, midpoint);
	}
	fn get_edge(&self, f: usize, mut i: i32) -> usize {
		let mut e = self.face_arena[f].edge;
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
	fn set_twin(&mut self, a: usize, b: usize) {
		self.edges[a].twin = Some(b);
		self.edges[b].twin = Some(a);
	}
	fn distance(&self, f: usize, p: V3) -> f64 {
		t::dot(self.face_arena[f].normal, p) - self.face_arena[f].constant
	}

	// --- the hull ---------------------------------------------------------------------------------------------

	fn add_vertex_to_face(&mut self, v: usize, f: usize) {
		self.vertices[v].face = Some(f);
		match self.face_arena[f].outside {
			None => self.list_append(true, v),
			Some(o) => self.list_insert_before(true, o, v),
		}
		self.face_arena[f].outside = Some(v);
	}
	fn remove_vertex_from_face(&mut self, v: usize, f: usize) {
		if Some(v) == self.face_arena[f].outside {
			let next = self.vertices[v].next;
			self.face_arena[f].outside = match next {
				Some(n) if self.vertices[n].face == Some(f) => Some(n),
				_ => None,
			};
		}
		self.list_remove(true, v);
	}
	fn remove_all_vertices_from_face(&mut self, f: usize) -> Option<usize> {
		let start = self.face_arena[f].outside?;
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
		self.face_arena[f].outside = None;
		Some(start)
	}
	fn delete_face_vertices(&mut self, f: usize, absorbing: Option<usize>) {
		let Some(first) = self.remove_all_vertices_from_face(f) else { return };
		match absorbing {
			None => self.list_append_chain(false, first),
			Some(af) => {
				let mut v = Some(first);
				while let Some(vi) = v {
					let next = self.vertices[vi].next;
					let d = self.distance(af, self.vertices[vi].point);
					if d > self.tolerance {
						self.add_vertex_to_face(vi, af);
					} else {
						self.list_append(false, vi);
					}
					v = next;
				}
			}
		}
	}
	fn resolve_unassigned_points(&mut self) {
		let Some(first) = self.unassigned.head else { return };
		let mut v = Some(first);
		while let Some(vi) = v {
			let next = self.vertices[vi].next;
			let mut max_distance = self.tolerance;
			let mut max_face = None;
			for i in 0..self.new_faces.len() {
				let f = self.new_faces[i];
				if self.face_arena[f].mark == VISIBLE {
					let d = self.distance(f, self.vertices[vi].point);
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
				self.add_vertex_to_face(vi, f);
			}
			v = next;
		}
	}
	fn compute_extremes(&mut self) -> ([usize; 3], [usize; 3]) {
		let mut minv = [0usize; 3];
		let mut maxv = [0usize; 3];
		let mut min = self.vertices[0].point;
		let mut max = self.vertices[0].point;
		for i in 0..self.vertices.len() {
			let p = self.vertices[i].point;
			for j in 0..3 {
				if p[j] < min[j] {
					min[j] = p[j];
					minv[j] = i;
				}
			}
			for j in 0..3 {
				if p[j] > max[j] {
					max[j] = p[j];
					maxv[j] = i;
				}
			}
		}
		self.tolerance = 3.0 * f64::EPSILON * (min[0].abs().max(max[0].abs()) + min[1].abs().max(max[1].abs()) + min[2].abs().max(max[2].abs()));
		(minv, maxv)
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
				// Line3.closestPointToPoint(p, true)
				let start_p = t::sub(p, p0);
				let start_end = t::sub(p1, p0);
				let se2 = t::dot(start_end, start_end);
				let tt = if se2 == 0.0 { 0.0 } else { (t::dot(start_end, start_p) / se2).clamp(0.0, 1.0) };
				let closest = t::add(t::scale(t::sub(p1, p0), tt), p0);
				let d = t::distance_sq(closest, p);
				if d > max_distance {
					max_distance = d;
					v2 = Some(i);
				}
			}
		}
		let v2 = v2.expect("ConvexHull: points on a line");
		// Plane.setFromCoplanarPoints(v0, v1, v2)
		let p2 = self.vertices[v2].point;
		let normal = t::normalize(t::cross(t::sub(p2, p1), t::sub(p0, p1)));
		let constant = -t::dot(p0, normal);
		let plane = |p: V3| t::dot(normal, p) + constant;
		max_distance = -1.0;
		let mut v3 = 0;
		for i in 0..self.vertices.len() {
			if i != v0 && i != v1 && i != v2 {
				let d = plane(self.vertices[i].point).abs();
				if d > max_distance {
					max_distance = d;
					v3 = i;
				}
			}
		}
		let mut faces = Vec::new();
		if plane(self.vertices[v3].point) < 0.0 {
			faces.push(self.face_create(v0, v1, v2));
			faces.push(self.face_create(v3, v1, v0));
			faces.push(self.face_create(v3, v2, v1));
			faces.push(self.face_create(v3, v0, v2));
			for i in 0..3 {
				let j = (i + 1) % 3;
				let a = self.get_edge(faces[i + 1], 2);
				let b = self.get_edge(faces[0], j as i32);
				self.set_twin(a, b);
				let a = self.get_edge(faces[i + 1], 1);
				let b = self.get_edge(faces[j + 1], 0);
				self.set_twin(a, b);
			}
		} else {
			faces.push(self.face_create(v0, v2, v1));
			faces.push(self.face_create(v3, v0, v1));
			faces.push(self.face_create(v3, v1, v2));
			faces.push(self.face_create(v3, v2, v0));
			for i in 0..3 {
				let j = (i + 1) % 3;
				let a = self.get_edge(faces[i + 1], 2);
				let b = self.get_edge(faces[0], ((3 - i) % 3) as i32);
				self.set_twin(a, b);
				let a = self.get_edge(faces[i + 1], 0);
				let b = self.get_edge(faces[j + 1], 1);
				self.set_twin(a, b);
			}
		}
		self.faces.extend_from_slice(&faces);
		for i in 0..self.vertices.len() {
			if i != v0 && i != v1 && i != v2 && i != v3 {
				let mut max_distance = self.tolerance;
				let mut max_face = None;
				for j in 0..4 {
					let d = self.distance(self.faces[j], self.vertices[i].point);
					if d > max_distance {
						max_distance = d;
						max_face = Some(self.faces[j]);
					}
				}
				if let Some(f) = max_face {
					self.add_vertex_to_face(i, f);
				}
			}
		}
	}
	fn next_vertex_to_add(&self) -> Option<usize> {
		let first = self.assigned.head?;
		let eye_face = self.vertices[first].face.unwrap();
		let mut eye_vertex = None;
		let mut max_distance = 0.0;
		let mut v = self.face_arena[eye_face].outside;
		while let Some(vi) = v {
			let d = self.distance(eye_face, self.vertices[vi].point);
			if d > max_distance {
				max_distance = d;
				eye_vertex = Some(vi);
			}
			v = self.vertices[vi].next;
			if let Some(n) = v {
				if self.vertices[n].face != Some(eye_face) {
					break;
				}
			}
		}
		// JS answers undefined when no outside point is farther than 0 (then the loop ends)
		eye_vertex
	}
	fn compute_horizon(&mut self, eye: V3, cross_edge: Option<usize>, f: usize, horizon: &mut Vec<usize>) {
		self.delete_face_vertices(f, None);
		self.face_arena[f].mark = DELETED;
		let (mut edge, cross) = match cross_edge {
			None => {
				let e = self.get_edge(f, 0);
				(e, e)
			}
			Some(c) => (self.edges[c].next, c),
		};
		loop {
			let twin = self.edges[edge].twin.unwrap();
			let opposite = self.edges[twin].face;
			if self.face_arena[opposite].mark == VISIBLE {
				if self.distance(opposite, eye) > self.tolerance {
					self.compute_horizon(eye, Some(twin), opposite, horizon);
				} else {
					horizon.push(edge);
				}
			}
			edge = self.edges[edge].next;
			if edge == cross {
				break;
			}
		}
	}
	fn add_adjoining_face(&mut self, eye: usize, horizon_edge: usize) -> usize {
		let (tail, head) = (self.tail(horizon_edge), self.head(horizon_edge));
		let f = self.face_create(eye, tail, head);
		self.faces.push(f);
		let e = self.get_edge(f, -1);
		let twin = self.edges[horizon_edge].twin.unwrap();
		self.set_twin(e, twin);
		self.get_edge(f, 0)
	}
	fn add_new_faces(&mut self, eye: usize, horizon: &[usize]) {
		self.new_faces.clear();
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
		let mut horizon = Vec::new();
		self.unassigned = List::default();
		let f = self.vertices[eye].face.unwrap();
		self.remove_vertex_from_face(eye, f);
		let p = self.vertices[eye].point;
		self.compute_horizon(p, None, f, &mut horizon);
		self.add_new_faces(eye, &horizon);
		self.resolve_unassigned_points();
	}
	fn compute(&mut self) {
		self.compute_initial_hull();
		while let Some(v) = self.next_vertex_to_add() {
			self.add_vertex_to_hull(v);
		}
		self.faces.retain(|&f| self.face_arena[f].mark == VISIBLE);
		self.assigned = List::default();
		self.unassigned = List::default();
		self.new_faces.clear();
	}
}
