//! Text objects: flat lettering on a card, or solid letters from the bundled typeface; and three.js's 2D shapes.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/text/text-object.jsx 106` (flat lettering: a canvas texture on a plane; solid letters: TextGeometry)
//! - `src/text/text-record.js 122` (normalizeText, textIsSolid, textLayout: the measured box)
//! - `src/auto-flat.js 10`
//! - three.js r187: `extras/core/{Curve,CurvePath,Path,Shape,ShapePath}.js` with the line, ellipse and Bezier curves,
//!   `extras/ShapeUtils.js` and its earcut (`extras/lib/earcut.js`, earcut 3.0.2, ISC), `geometries/ShapeGeometry.js`
//!   (the cube look's eyes), `geometries/ExtrudeGeometry.js` (no bevel), `examples/jsm/geometries/TextGeometry.js` and
//!   `examples/jsm/loaders/FontLoader.js` (glyph outlines of `src/text/fonts/helvetiker-bold.typeface.json`)
//!
//! Flat lettering is drawn by the browser's text engine with the system's fonts; no permitted crate reproduces it
//! (PORT-PICTURE.md "Not ported"). The port gives the card, its material and the texture's size, and draws the
//! lettering from the bundled typeface's outlines; every frame with flat lettering is reported as differing for that.
//!
//! Measured by: the text objects' nodes of the dumps (solid letters: geometry and vertices; flat lettering: the card,
//! its material, its texture size).
use crate::fragment::Fragment;
use crate::looks::{Geometry, V3};
use cc_doc::json::{self, Value};
use cc_doc::math as m;

pub type V2 = [f64; 2];

// ------------------------------------------------------------------------------------------------------------------
// Curves and paths

#[derive(Debug, Clone)]
pub enum Curve {
	Line(V2, V2),
	Quadratic(V2, V2, V2),
	Cubic(V2, V2, V2, V2),
	/// aX, aY, xRadius, yRadius, aStartAngle, aEndAngle, aClockwise, aRotation
	Ellipse { x: f64, y: f64, rx: f64, ry: f64, start: f64, end: f64, clockwise: bool, rotation: f64 },
}

fn quadratic(t: f64, p0: f64, p1: f64, p2: f64) -> f64 {
	let k = 1.0 - t;
	k * k * p0 + 2.0 * (1.0 - t) * t * p1 + t * t * p2
}
fn cubic(t: f64, p0: f64, p1: f64, p2: f64, p3: f64) -> f64 {
	let k = 1.0 - t;
	k * k * k * p0 + 3.0 * k * k * t * p1 + 3.0 * (1.0 - t) * t * t * p2 + t * t * t * p3
}

impl Curve {
	pub fn point(&self, t: f64) -> V2 {
		match *self {
			Curve::Line(v1, v2) => {
				if t == 1.0 {
					v2
				} else {
					[(v2[0] - v1[0]) * t + v1[0], (v2[1] - v1[1]) * t + v1[1]]
				}
			}
			Curve::Quadratic(a, b, c) => [quadratic(t, a[0], b[0], c[0]), quadratic(t, a[1], b[1], c[1])],
			Curve::Cubic(a, b, c, d) => [cubic(t, a[0], b[0], c[0], d[0]), cubic(t, a[1], b[1], c[1], d[1])],
			Curve::Ellipse { x, y, rx, ry, start, end, clockwise, rotation } => {
				let two_pi = m::PI * 2.0;
				let mut delta = end - start;
				let same = delta.abs() < f64::EPSILON;
				while delta < 0.0 {
					delta += two_pi;
				}
				while delta > two_pi {
					delta -= two_pi;
				}
				if delta < f64::EPSILON {
					delta = if same { 0.0 } else { two_pi };
				}
				if clockwise && !same {
					delta = if delta == two_pi { -two_pi } else { delta - two_pi };
				}
				let angle = start + t * delta;
				let mut px = x + rx * m::cos(angle);
				let mut py = y + ry * m::sin(angle);
				if rotation != 0.0 {
					let (c, s) = (m::cos(rotation), m::sin(rotation));
					let (tx, ty) = (px - x, py - y);
					px = tx * c - ty * s + x;
					py = tx * s + ty * c + y;
				}
				[px, py]
			}
		}
	}
	/// `getPoints(divisions)`
	pub fn points(&self, divisions: usize) -> Vec<V2> {
		(0..=divisions).map(|d| self.point(d as f64 / divisions as f64)).collect()
	}
}

/// A `Path` / `Shape` (with holes).
#[derive(Debug, Clone, Default)]
pub struct Shape {
	pub curves: Vec<Curve>,
	pub current: V2,
	pub holes: Vec<Shape>,
}

impl Shape {
	pub fn new() -> Shape {
		Shape::default()
	}
	pub fn move_to(&mut self, x: f64, y: f64) {
		self.current = [x, y];
	}
	pub fn line_to(&mut self, x: f64, y: f64) {
		self.curves.push(Curve::Line(self.current, [x, y]));
		self.current = [x, y];
	}
	pub fn quadratic_curve_to(&mut self, cx: f64, cy: f64, x: f64, y: f64) {
		self.curves.push(Curve::Quadratic(self.current, [cx, cy], [x, y]));
		self.current = [x, y];
	}
	pub fn bezier_curve_to(&mut self, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64) {
		self.curves.push(Curve::Cubic(self.current, [c1x, c1y], [c2x, c2y], [x, y]));
		self.current = [x, y];
	}
	pub fn absarc(&mut self, x: f64, y: f64, r: f64, start: f64, end: f64, clockwise: bool) {
		self.absellipse(x, y, r, r, start, end, clockwise, 0.0);
	}
	pub fn absellipse(&mut self, x: f64, y: f64, rx: f64, ry: f64, start: f64, end: f64, clockwise: bool, rotation: f64) {
		let curve = Curve::Ellipse { x, y, rx, ry, start, end, clockwise, rotation };
		if !self.curves.is_empty() {
			let first = curve.point(0.0);
			if first != self.current {
				self.line_to(first[0], first[1]);
			}
		}
		let last = curve.point(1.0);
		self.curves.push(curve);
		self.current = last;
	}
	/// `CurvePath.getPoints(divisions)` (autoClose false).
	pub fn points(&self, divisions: usize) -> Vec<V2> {
		let mut out: Vec<V2> = vec![];
		for c in &self.curves {
			let resolution = match c {
				Curve::Ellipse { .. } => divisions * 2,
				Curve::Line(..) => 1,
				_ => divisions,
			};
			for p in c.points(resolution) {
				if out.last() == Some(&p) {
					continue;
				}
				out.push(p);
			}
		}
		out
	}
	/// `extractPoints(divisions)`: (shape, holes).
	pub fn extract_points(&self, divisions: usize) -> (Vec<V2>, Vec<Vec<V2>>) {
		(self.points(divisions), self.holes.iter().map(|h| h.points(divisions)).collect())
	}
}

// ------------------------------------------------------------------------------------------------------------------
// ShapeUtils and earcut

pub fn area(contour: &[V2]) -> f64 {
	let n = contour.len();
	let mut a = 0.0;
	let mut p = n.wrapping_sub(1);
	for q in 0..n {
		a += contour[p][0] * contour[q][1] - contour[q][0] * contour[p][1];
		p = q;
	}
	a * 0.5
}
pub fn is_clock_wise(pts: &[V2]) -> bool {
	area(pts) < 0.0
}

fn remove_dup_end_pts(points: &mut Vec<V2>) {
	let l = points.len();
	if l > 2 && points[l - 1] == points[0] {
		points.pop();
	}
}

/// `ShapeUtils.triangulateShape(contour, holes)`: removes a repeated end point of each in place, as the JS does.
pub fn triangulate_shape(contour: &mut Vec<V2>, holes: &mut [Vec<V2>]) -> Vec<[usize; 3]> {
	let mut vertices = vec![];
	let mut hole_indices = vec![];
	remove_dup_end_pts(contour);
	for p in contour.iter() {
		vertices.push(p[0]);
		vertices.push(p[1]);
	}
	let mut hole_index = contour.len();
	for h in holes.iter_mut() {
		remove_dup_end_pts(h);
	}
	for h in holes.iter() {
		hole_indices.push(hole_index);
		hole_index += h.len();
		for p in h {
			vertices.push(p[0]);
			vertices.push(p[1]);
		}
	}
	let t = earcut(&vertices, &hole_indices);
	t.chunks(3).map(|c| [c[0], c[1], c[2]]).collect()
}

#[derive(Debug, Clone)]
struct ENode {
	i: usize,
	x: f64,
	y: f64,
	prev: usize,
	next: usize,
	z: i32,
	prev_z: Option<usize>,
	next_z: Option<usize>,
	steiner: bool,
}

struct Earcut {
	n: Vec<ENode>,
}

impl Earcut {
	fn create(&mut self, i: usize, x: f64, y: f64) -> usize {
		let k = self.n.len();
		self.n.push(ENode { i, x, y, prev: k, next: k, z: 0, prev_z: None, next_z: None, steiner: false });
		k
	}
	fn insert(&mut self, i: usize, x: f64, y: f64, last: Option<usize>) -> usize {
		let p = self.create(i, x, y);
		if let Some(l) = last {
			let ln = self.n[l].next;
			self.n[p].next = ln;
			self.n[p].prev = l;
			self.n[ln].prev = p;
			self.n[l].next = p;
		}
		p
	}
	fn remove(&mut self, p: usize) {
		let (pp, pn) = (self.n[p].prev, self.n[p].next);
		self.n[pn].prev = pp;
		self.n[pp].next = pn;
		if let Some(pz) = self.n[p].prev_z {
			self.n[pz].next_z = self.n[p].next_z;
		}
		if let Some(nz) = self.n[p].next_z {
			self.n[nz].prev_z = self.n[p].prev_z;
		}
	}
	fn equals(&self, a: usize, b: usize) -> bool {
		self.n[a].x == self.n[b].x && self.n[a].y == self.n[b].y
	}
	fn area(&self, p: usize, q: usize, r: usize) -> f64 {
		let (p, q, r) = (&self.n[p], &self.n[q], &self.n[r]);
		(q.y - p.y) * (r.x - q.x) - (q.x - p.x) * (r.y - q.y)
	}
	fn linked_list(&mut self, data: &[f64], start: usize, end: usize, clockwise: bool) -> Option<usize> {
		let mut last = None;
		if clockwise == (signed_area(data, start, end) > 0.0) {
			let mut i = start;
			while i < end {
				last = Some(self.insert(i / 2, data[i], data[i + 1], last));
				i += 2;
			}
		} else {
			let mut i = end as i64 - 2;
			while i >= start as i64 {
				let u = i as usize;
				last = Some(self.insert(u / 2, data[u], data[u + 1], last));
				i -= 2;
			}
		}
		if let Some(l) = last {
			if self.equals(l, self.n[l].next) {
				self.remove(l);
				last = Some(self.n[l].next);
			}
		}
		last
	}
	fn filter_points(&mut self, start: Option<usize>, end: Option<usize>) -> Option<usize> {
		let start = start?;
		let mut end = end.unwrap_or(start);
		let mut p = start;
		loop {
			let mut again = false;
			let (pp, pn) = (self.n[p].prev, self.n[p].next);
			if !self.n[p].steiner && (self.equals(p, pn) || self.area(pp, p, pn) == 0.0) {
				self.remove(p);
				p = self.n[p].prev;
				end = p;
				if p == self.n[p].next {
					break;
				}
				again = true;
			} else {
				p = self.n[p].next;
			}
			if !(again || p != end) {
				break;
			}
		}
		Some(end)
	}
	fn earcut_linked(&mut self, ear: Option<usize>, tri: &mut Vec<usize>, min_x: f64, min_y: f64, inv_size: f64, pass: u8) {
		let Some(mut ear) = ear else { return };
		if pass == 0 && inv_size != 0.0 {
			self.index_curve(ear, min_x, min_y, inv_size);
		}
		let mut stop = ear;
		while self.n[ear].prev != self.n[ear].next {
			let prev = self.n[ear].prev;
			let next = self.n[ear].next;
			let is_ear = if inv_size != 0.0 { self.is_ear_hashed(ear, min_x, min_y, inv_size) } else { self.is_ear(ear) };
			if is_ear {
				tri.push(self.n[prev].i);
				tri.push(self.n[ear].i);
				tri.push(self.n[next].i);
				self.remove(ear);
				ear = self.n[next].next;
				stop = self.n[next].next;
				continue;
			}
			ear = next;
			if ear == stop {
				if pass == 0 {
					let f = self.filter_points(Some(ear), None);
					self.earcut_linked(f, tri, min_x, min_y, inv_size, 1);
				} else if pass == 1 {
					let f = self.filter_points(Some(ear), None);
					let e = self.cure_local_intersections(f.unwrap(), tri);
					self.earcut_linked(e, tri, min_x, min_y, inv_size, 2);
				} else if pass == 2 {
					self.split_earcut(ear, tri, min_x, min_y, inv_size);
				}
				break;
			}
		}
	}
	fn bbox(&self, a: usize, b: usize, c: usize) -> (f64, f64, f64, f64) {
		let (a, b, c) = (&self.n[a], &self.n[b], &self.n[c]);
		(a.x.min(b.x).min(c.x), a.y.min(b.y).min(c.y), a.x.max(b.x).max(c.x), a.y.max(b.y).max(c.y))
	}
	fn is_ear(&self, ear: usize) -> bool {
		let (a, b, c) = (self.n[ear].prev, ear, self.n[ear].next);
		if self.area(a, b, c) >= 0.0 {
			return false;
		}
		let (ax, bx, cx, ay, by, cy) = (self.n[a].x, self.n[b].x, self.n[c].x, self.n[a].y, self.n[b].y, self.n[c].y);
		let (x0, y0, x1, y1) = self.bbox(a, b, c);
		let mut p = self.n[c].next;
		while p != a {
			let (px, py) = (self.n[p].x, self.n[p].y);
			if px >= x0 && px <= x1 && py >= y0 && py <= y1 && point_in_triangle_except_first(ax, ay, bx, by, cx, cy, px, py) && self.area(self.n[p].prev, p, self.n[p].next) >= 0.0 {
				return false;
			}
			p = self.n[p].next;
		}
		true
	}
	fn is_ear_hashed(&self, ear: usize, min_x: f64, min_y: f64, inv_size: f64) -> bool {
		let (a, b, c) = (self.n[ear].prev, ear, self.n[ear].next);
		if self.area(a, b, c) >= 0.0 {
			return false;
		}
		let (ax, bx, cx, ay, by, cy) = (self.n[a].x, self.n[b].x, self.n[c].x, self.n[a].y, self.n[b].y, self.n[c].y);
		let (x0, y0, x1, y1) = self.bbox(a, b, c);
		let min_z = z_order(x0, y0, min_x, min_y, inv_size);
		let max_z = z_order(x1, y1, min_x, min_y, inv_size);
		let mut p = self.n[ear].prev_z;
		let mut n = self.n[ear].next_z;
		let blocks = |q: usize| -> bool {
			let (qx, qy) = (self.n[q].x, self.n[q].y);
			qx >= x0 && qx <= x1 && qy >= y0 && qy <= y1 && q != a && q != c && point_in_triangle_except_first(ax, ay, bx, by, cx, cy, qx, qy) && self.area(self.n[q].prev, q, self.n[q].next) >= 0.0
		};
		while let (Some(pp), Some(nn)) = (p, n) {
			if !(self.n[pp].z >= min_z && self.n[nn].z <= max_z) {
				break;
			}
			if blocks(pp) {
				return false;
			}
			p = self.n[pp].prev_z;
			if blocks(nn) {
				return false;
			}
			n = self.n[nn].next_z;
		}
		while let Some(pp) = p {
			if self.n[pp].z < min_z {
				break;
			}
			if blocks(pp) {
				return false;
			}
			p = self.n[pp].prev_z;
		}
		while let Some(nn) = n {
			if self.n[nn].z > max_z {
				break;
			}
			if blocks(nn) {
				return false;
			}
			n = self.n[nn].next_z;
		}
		true
	}
	fn cure_local_intersections(&mut self, start: usize, tri: &mut Vec<usize>) -> Option<usize> {
		let mut start = start;
		let mut p = start;
		loop {
			let a = self.n[p].prev;
			let b = self.n[self.n[p].next].next;
			let pn = self.n[p].next;
			if !self.equals(a, b) && self.intersects(a, p, pn, b) && self.locally_inside(a, b) && self.locally_inside(b, a) {
				tri.push(self.n[a].i);
				tri.push(self.n[p].i);
				tri.push(self.n[b].i);
				self.remove(p);
				let pn2 = self.n[p].next;
				self.remove(pn2);
				p = b;
				start = b;
			}
			p = self.n[p].next;
			if p == start {
				break;
			}
		}
		self.filter_points(Some(p), None)
	}
	fn split_earcut(&mut self, start: usize, tri: &mut Vec<usize>, min_x: f64, min_y: f64, inv_size: f64) {
		let mut a = start;
		loop {
			let mut b = self.n[self.n[a].next].next;
			while b != self.n[a].prev {
				if self.n[a].i != self.n[b].i && self.is_valid_diagonal(a, b) {
					let c = self.split_polygon(a, b);
					let an = self.n[a].next;
					let a2 = self.filter_points(Some(a), Some(an));
					let cn = self.n[c].next;
					let c2 = self.filter_points(Some(c), Some(cn));
					self.earcut_linked(a2, tri, min_x, min_y, inv_size, 0);
					self.earcut_linked(c2, tri, min_x, min_y, inv_size, 0);
					return;
				}
				b = self.n[b].next;
			}
			a = self.n[a].next;
			if a == start {
				break;
			}
		}
	}
	fn eliminate_holes(&mut self, data: &[f64], hole_indices: &[usize], outer: usize) -> usize {
		let mut queue = vec![];
		for (i, &h) in hole_indices.iter().enumerate() {
			let start = h * 2;
			let end = if i < hole_indices.len() - 1 { hole_indices[i + 1] * 2 } else { data.len() };
			let list = self.linked_list(data, start, end, false).unwrap();
			if list == self.n[list].next {
				self.n[list].steiner = true;
			}
			queue.push(self.get_leftmost(list));
		}
		// Array.prototype.sort with compareXYSlope (a stable sort in the engine)
		queue.sort_by(|&a, &b| {
			let r = self.compare_xy_slope(a, b);
			r.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
		});
		let mut outer = outer;
		for q in queue {
			outer = self.eliminate_hole(q, outer);
		}
		outer
	}
	fn compare_xy_slope(&self, a: usize, b: usize) -> f64 {
		let (na, nb) = (&self.n[a], &self.n[b]);
		let mut r = na.x - nb.x;
		if r == 0.0 {
			r = na.y - nb.y;
			if r == 0.0 {
				let (an, bn) = (&self.n[na.next], &self.n[nb.next]);
				let a_slope = (an.y - na.y) / (an.x - na.x);
				let b_slope = (bn.y - nb.y) / (bn.x - nb.x);
				r = a_slope - b_slope;
			}
		}
		r
	}
	fn eliminate_hole(&mut self, hole: usize, outer: usize) -> usize {
		let Some(bridge) = self.find_hole_bridge(hole, outer) else { return outer };
		let bridge_reverse = self.split_polygon(bridge, hole);
		let brn = self.n[bridge_reverse].next;
		self.filter_points(Some(bridge_reverse), Some(brn));
		let bn = self.n[bridge].next;
		self.filter_points(Some(bridge), Some(bn)).unwrap()
	}
	fn find_hole_bridge(&self, hole: usize, outer: usize) -> Option<usize> {
		let mut p = outer;
		let (hx, hy) = (self.n[hole].x, self.n[hole].y);
		let mut qx = f64::NEG_INFINITY;
		let mut mm: Option<usize> = None;
		if self.equals(hole, p) {
			return Some(p);
		}
		loop {
			let pn = self.n[p].next;
			if self.equals(hole, pn) {
				return Some(pn);
			} else if hy <= self.n[p].y && hy >= self.n[pn].y && self.n[pn].y != self.n[p].y {
				let x = self.n[p].x + (hy - self.n[p].y) * (self.n[pn].x - self.n[p].x) / (self.n[pn].y - self.n[p].y);
				if x <= hx && x > qx {
					qx = x;
					mm = Some(if self.n[p].x < self.n[pn].x { p } else { pn });
					if x == hx {
						return mm;
					}
				}
			}
			p = pn;
			if p == outer {
				break;
			}
		}
		let mut m_ = mm?;
		let stop = m_;
		let (mx, my) = (self.n[m_].x, self.n[m_].y);
		let mut tan_min = f64::INFINITY;
		p = m_;
		loop {
			let (px, py) = (self.n[p].x, self.n[p].y);
			if hx >= px && px >= mx && hx != px && point_in_triangle(if hy < my { hx } else { qx }, hy, mx, my, if hy < my { qx } else { hx }, hy, px, py) {
				let tan = (hy - py).abs() / (hx - px);
				if self.locally_inside(p, hole) && (tan < tan_min || (tan == tan_min && (px > self.n[m_].x || (px == self.n[m_].x && self.sector_contains_sector(m_, p))))) {
					m_ = p;
					tan_min = tan;
				}
			}
			p = self.n[p].next;
			if p == stop {
				break;
			}
		}
		Some(m_)
	}
	fn sector_contains_sector(&self, m_: usize, p: usize) -> bool {
		self.area(self.n[m_].prev, m_, self.n[p].prev) < 0.0 && self.area(self.n[p].next, m_, self.n[m_].next) < 0.0
	}
	fn index_curve(&mut self, start: usize, min_x: f64, min_y: f64, inv_size: f64) {
		let mut p = start;
		loop {
			if self.n[p].z == 0 {
				self.n[p].z = z_order(self.n[p].x, self.n[p].y, min_x, min_y, inv_size);
			}
			self.n[p].prev_z = Some(self.n[p].prev);
			self.n[p].next_z = Some(self.n[p].next);
			p = self.n[p].next;
			if p == start {
				break;
			}
		}
		let pz = self.n[p].prev_z.unwrap();
		self.n[pz].next_z = None;
		self.n[p].prev_z = None;
		self.sort_linked(p);
	}
	fn sort_linked(&mut self, list: usize) {
		let mut list = Some(list);
		let mut in_size = 1;
		loop {
			let mut p = list;
			list = None;
			let mut tail: Option<usize> = None;
			let mut num_merges = 0;
			while let Some(pp) = p {
				num_merges += 1;
				let mut q = Some(pp);
				let mut p_size = 0;
				for _ in 0..in_size {
					p_size += 1;
					q = self.n[q.unwrap()].next_z;
					if q.is_none() {
						break;
					}
				}
				let mut q_size = in_size;
				let mut p_cur = Some(pp);
				while p_size > 0 || (q_size > 0 && q.is_some()) {
					let e;
					if p_size != 0 && (q_size == 0 || q.is_none() || self.n[p_cur.unwrap()].z <= self.n[q.unwrap()].z) {
						e = p_cur.unwrap();
						p_cur = self.n[e].next_z;
						p_size -= 1;
					} else {
						e = q.unwrap();
						q = self.n[e].next_z;
						q_size -= 1;
					}
					match tail {
						Some(t) => self.n[t].next_z = Some(e),
						None => list = Some(e),
					}
					self.n[e].prev_z = tail;
					tail = Some(e);
				}
				p = q;
			}
			if let Some(t) = tail {
				self.n[t].next_z = None;
			}
			in_size *= 2;
			if num_merges <= 1 {
				break;
			}
		}
	}
	fn get_leftmost(&self, start: usize) -> usize {
		let mut p = start;
		let mut leftmost = start;
		loop {
			let (np, nl) = (&self.n[p], &self.n[leftmost]);
			if np.x < nl.x || (np.x == nl.x && np.y < nl.y) {
				leftmost = p;
			}
			p = self.n[p].next;
			if p == start {
				break;
			}
		}
		leftmost
	}
	fn is_valid_diagonal(&self, a: usize, b: usize) -> bool {
		let (na, nb) = (&self.n[a], &self.n[b]);
		self.n[na.next].i != nb.i
			&& self.n[na.prev].i != nb.i
			&& !self.intersects_polygon(a, b)
			&& ((self.locally_inside(a, b) && self.locally_inside(b, a) && self.middle_inside(a, b) && (self.area(na.prev, a, nb.prev) != 0.0 || self.area(a, nb.prev, b) != 0.0))
				|| (self.equals(a, b) && self.area(na.prev, a, na.next) > 0.0 && self.area(nb.prev, b, nb.next) > 0.0))
	}
	fn intersects(&self, p1: usize, q1: usize, p2: usize, q2: usize) -> bool {
		let o1 = sign(self.area(p1, q1, p2));
		let o2 = sign(self.area(p1, q1, q2));
		let o3 = sign(self.area(p2, q2, p1));
		let o4 = sign(self.area(p2, q2, q1));
		if o1 != o2 && o3 != o4 {
			return true;
		}
		if o1 == 0 && self.on_segment(p1, p2, q1) {
			return true;
		}
		if o2 == 0 && self.on_segment(p1, q2, q1) {
			return true;
		}
		if o3 == 0 && self.on_segment(p2, p1, q2) {
			return true;
		}
		if o4 == 0 && self.on_segment(p2, q1, q2) {
			return true;
		}
		false
	}
	fn on_segment(&self, p: usize, q: usize, r: usize) -> bool {
		let (p, q, r) = (&self.n[p], &self.n[q], &self.n[r]);
		q.x <= p.x.max(r.x) && q.x >= p.x.min(r.x) && q.y <= p.y.max(r.y) && q.y >= p.y.min(r.y)
	}
	fn intersects_polygon(&self, a: usize, b: usize) -> bool {
		let mut p = a;
		let (ai, bi) = (self.n[a].i, self.n[b].i);
		loop {
			let pn = self.n[p].next;
			if self.n[p].i != ai && self.n[pn].i != ai && self.n[p].i != bi && self.n[pn].i != bi && self.intersects(p, pn, a, b) {
				return true;
			}
			p = pn;
			if p == a {
				break;
			}
		}
		false
	}
	fn locally_inside(&self, a: usize, b: usize) -> bool {
		let (ap, an) = (self.n[a].prev, self.n[a].next);
		if self.area(ap, a, an) < 0.0 {
			self.area(a, b, an) >= 0.0 && self.area(a, ap, b) >= 0.0
		} else {
			self.area(a, b, ap) < 0.0 || self.area(a, an, b) < 0.0
		}
	}
	fn middle_inside(&self, a: usize, b: usize) -> bool {
		let mut p = a;
		let mut inside = false;
		let px = (self.n[a].x + self.n[b].x) / 2.0;
		let py = (self.n[a].y + self.n[b].y) / 2.0;
		loop {
			let (np, nn) = (&self.n[p], &self.n[self.n[p].next]);
			if ((np.y > py) != (nn.y > py)) && nn.y != np.y && (px < (nn.x - np.x) * (py - np.y) / (nn.y - np.y) + np.x) {
				inside = !inside;
			}
			p = np.next;
			if p == a {
				break;
			}
		}
		inside
	}
	fn split_polygon(&mut self, a: usize, b: usize) -> usize {
		let a2 = self.create(self.n[a].i, self.n[a].x, self.n[a].y);
		let b2 = self.create(self.n[b].i, self.n[b].x, self.n[b].y);
		let an = self.n[a].next;
		let bp = self.n[b].prev;
		self.n[a].next = b;
		self.n[b].prev = a;
		self.n[a2].next = an;
		self.n[an].prev = a2;
		self.n[b2].next = a2;
		self.n[a2].prev = b2;
		self.n[bp].next = b2;
		self.n[b2].prev = bp;
		b2
	}
}

fn sign(x: f64) -> i32 {
	if x > 0.0 {
		1
	} else if x < 0.0 {
		-1
	} else {
		0
	}
}
fn point_in_triangle(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64, px: f64, py: f64) -> bool {
	(cx - px) * (ay - py) >= (ax - px) * (cy - py) && (ax - px) * (by - py) >= (bx - px) * (ay - py) && (bx - px) * (cy - py) >= (cx - px) * (by - py)
}
fn point_in_triangle_except_first(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64, px: f64, py: f64) -> bool {
	!(ax == px && ay == py) && point_in_triangle(ax, ay, bx, by, cx, cy, px, py)
}
/// JS `x | 0` on a finite number in the 32-bit range.
fn to_i32(x: f64) -> i32 {
	if !x.is_finite() {
		return 0;
	}
	(x.trunc() as i64) as i32
}
fn z_order(x: f64, y: f64, min_x: f64, min_y: f64, inv_size: f64) -> i32 {
	let mut x = to_i32((x - min_x) * inv_size);
	let mut y = to_i32((y - min_y) * inv_size);
	x = (x | (x << 8)) & 0x00FF00FF;
	x = (x | (x << 4)) & 0x0F0F0F0F;
	x = (x | (x << 2)) & 0x33333333;
	x = (x | (x << 1)) & 0x55555555;
	y = (y | (y << 8)) & 0x00FF00FF;
	y = (y | (y << 4)) & 0x0F0F0F0F;
	y = (y | (y << 2)) & 0x33333333;
	y = (y | (y << 1)) & 0x55555555;
	x | (y << 1)
}
fn signed_area(data: &[f64], start: usize, end: usize) -> f64 {
	let mut sum = 0.0;
	let mut j = end - 2;
	let mut i = start;
	while i < end {
		sum += (data[j] - data[i]) * (data[i + 1] + data[j + 1]);
		j = i;
		i += 2;
	}
	sum
}

/// earcut 3.0.2 (`dim` 2): triangle corner indices.
pub fn earcut(data: &[f64], hole_indices: &[usize]) -> Vec<usize> {
	let has_holes = !hole_indices.is_empty();
	let outer_len = if has_holes { hole_indices[0] * 2 } else { data.len() };
	let mut e = Earcut { n: vec![] };
	let mut tri = vec![];
	let Some(mut outer) = e.linked_list(data, 0, outer_len, true) else { return tri };
	if e.n[outer].next == e.n[outer].prev {
		return tri;
	}
	if has_holes {
		outer = e.eliminate_holes(data, hole_indices, outer);
	}
	let (mut min_x, mut min_y, mut inv_size) = (0.0, 0.0, 0.0);
	if data.len() > 80 * 2 {
		min_x = data[0];
		min_y = data[1];
		let (mut max_x, mut max_y) = (min_x, min_y);
		let mut i = 2;
		while i < outer_len {
			let (x, y) = (data[i], data[i + 1]);
			if x < min_x {
				min_x = x;
			}
			if y < min_y {
				min_y = y;
			}
			if x > max_x {
				max_x = x;
			}
			if y > max_y {
				max_y = y;
			}
			i += 2;
		}
		inv_size = (max_x - min_x).max(max_y - min_y);
		inv_size = if inv_size != 0.0 { 32767.0 / inv_size } else { 0.0 };
	}
	e.earcut_linked(Some(outer), &mut tri, min_x, min_y, inv_size, 0);
	tri
}

/// `new ShapeGeometry(shape, curveSegments)` for one shape.
pub fn shape_geometry(shape: &Shape, curve_segments: usize) -> Geometry {
	let (mut verts, mut holes) = shape.extract_points(curve_segments);
	if !is_clock_wise(&verts) {
		verts.reverse();
	}
	for h in holes.iter_mut() {
		if is_clock_wise(h) {
			h.reverse();
		}
	}
	let faces = triangulate_shape(&mut verts, &mut holes);
	for h in &holes {
		verts.extend_from_slice(h);
	}
	let (mut vertices, mut normals, mut uvs) = (vec![], vec![], vec![]);
	for v in &verts {
		vertices.extend_from_slice(&[v[0], v[1], 0.0]);
		normals.extend_from_slice(&[0.0, 0.0, 1.0]);
		uvs.extend_from_slice(&[v[0], v[1]]);
	}
	let mut g = Geometry::new("ShapeGeometry", &vertices, Some(&normals), Some(&uvs));
	g.index = Some(faces.iter().flat_map(|f| [f[0] as u32, f[1] as u32, f[2] as u32]).collect());
	g
}


// ------------------------------------------------------------------------------------------------------------------
// FontLoader.js (Font.generateShapes) and ShapePath.toShapes

const TYPEFACE: &str = include_str!("../../../../../src/text/fonts/helvetiker-bold.typeface.json");

/// The bundled typeface, parsed once.
pub fn typeface() -> &'static Value {
	static FONT: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
	FONT.get_or_init(|| json::parse(TYPEFACE).expect("typeface parses"))
}

/// A `ShapePath`: its sub paths (each a `Path` from a moveTo).
#[derive(Debug, Clone, Default)]
pub struct ShapePath {
	pub sub_paths: Vec<Shape>,
}

fn point_in_polygon(p: V2, polygon: &[V2]) -> bool {
	let mut inside = false;
	let n = polygon.len();
	let mut j = n.wrapping_sub(1);
	for i in 0..n {
		let (a, b) = (polygon[i], polygon[j]);
		if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
			inside = !inside;
		}
		j = i;
	}
	inside
}

fn interior_point(polygon: &[V2], min: V2, max: V2) -> V2 {
	let mut point = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5];
	if point_in_polygon(point, polygon) {
		return point;
	}
	let y = point[1];
	let mut intercepts = vec![];
	let n = polygon.len();
	for i in 0..n {
		let (a, b) = (polygon[i], polygon[(i + 1) % n]);
		if (a[1] > y) != (b[1] > y) {
			intercepts.push(a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]));
		}
	}
	if intercepts.len() > 1 {
		intercepts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
		point[0] = (intercepts[0] + intercepts[1]) / 2.0;
	}
	point
}

impl ShapePath {
	/// `toShapes()` (fill rule nonzero).
	pub fn to_shapes(&self) -> Vec<Shape> {
		struct Entry {
			sub: usize,
			points: Vec<V2>,
			min: V2,
			max: V2,
			interior: V2,
			abs_area: f64,
			winding: i64,
			container: Option<usize>,
			exclude: bool,
			outer: Option<bool>,
		}
		let inside = |w: i64| w != 0;
		let mut entries: Vec<Entry> = vec![];
		for (k, sp) in self.sub_paths.iter().enumerate() {
			let points = sp.points(12);
			if points.len() < 3 {
				continue;
			}
			let a = area(&points);
			if a == 0.0 {
				continue;
			}
			let mut min = [f64::INFINITY; 2];
			let mut max = [f64::NEG_INFINITY; 2];
			for p in &points {
				min = [min[0].min(p[0]), min[1].min(p[1])];
				max = [max[0].max(p[0]), max[1].max(p[1])];
			}
			let interior = interior_point(&points, min, max);
			entries.push(Entry { sub: k, points, min, max, interior, abs_area: a.abs(), winding: if a < 0.0 { -1 } else { 1 }, container: None, exclude: false, outer: None });
		}
		entries.sort_by(|a, b| b.abs_area.partial_cmp(&a.abs_area).unwrap_or(std::cmp::Ordering::Equal));
		for i in 0..entries.len() {
			let mut container_winding = 0;
			for j in (0..i).rev() {
				let c = &entries[j];
				let e = &entries[i];
				let contains = c.min[0] <= e.min[0] && e.max[0] <= c.max[0] && c.min[1] <= e.min[1] && e.max[1] <= c.max[1];
				if !contains || !point_in_polygon(e.interior, &c.points) {
					continue;
				}
				let container = if c.exclude { c.container } else { Some(j) };
				container_winding = c.winding;
				entries[i].container = container;
				entries[i].winding += container_winding;
				break;
			}
			if inside(entries[i].winding) == inside(container_winding) {
				entries[i].exclude = true;
			}
		}
		for i in 0..entries.len() {
			if entries[i].exclude {
				continue;
			}
			let outer = match entries[i].container {
				None => true,
				Some(c) => entries[c].outer == Some(false),
			};
			entries[i].outer = Some(outer);
		}
		let mut shapes: Vec<Shape> = vec![];
		let mut shape_of: Vec<Option<usize>> = vec![None; entries.len()];
		for (i, e) in entries.iter().enumerate() {
			if e.exclude || e.outer != Some(true) {
				continue;
			}
			shapes.push(Shape { curves: self.sub_paths[e.sub].curves.clone(), current: [0.0; 2], holes: vec![] });
			shape_of[i] = Some(shapes.len() - 1);
		}
		for e in entries.iter() {
			if e.exclude || e.outer != Some(false) {
				continue;
			}
			let Some(s) = e.container.and_then(|c| shape_of[c]) else { continue };
			shapes[s].holes.push(Shape { curves: self.sub_paths[e.sub].curves.clone(), current: [0.0; 2], holes: vec![] });
		}
		shapes
	}
}

/// `createPath(char, scale, offsetX, offsetY, data)`: the glyph's outline and its advance.
fn create_path(ch: &str, scale_: f64, offset_x: f64, offset_y: f64, data: &Value) -> Option<(f64, ShapePath)> {
	let glyph = data.path(&["glyphs", ch]).or_else(|| data.path(&["glyphs", "?"]))?;
	let mut path = ShapePath::default();
	if let Some(o) = glyph.get("o").and_then(Value::as_str).filter(|o| !o.is_empty()) {
		let outline: Vec<&str> = o.split(' ').collect();
		let num = |s: &str| -> f64 { s.trim().parse::<f64>().unwrap_or(if s.trim().is_empty() { 0.0 } else { f64::NAN }) };
		let mut i = 0;
		while i < outline.len() {
			let action = outline[i];
			i += 1;
			let mut take = || {
				let v = outline.get(i).map(|s| num(s)).unwrap_or(f64::NAN);
				i += 1;
				v
			};
			match action {
				"m" => {
					let x = take() * scale_ + offset_x;
					let y = take() * scale_ + offset_y;
					let mut p = Shape::new();
					p.move_to(x, y);
					path.sub_paths.push(p);
				}
				"l" => {
					let x = take() * scale_ + offset_x;
					let y = take() * scale_ + offset_y;
					if let Some(p) = path.sub_paths.last_mut() {
						p.line_to(x, y);
					}
				}
				"q" => {
					let cpx = take() * scale_ + offset_x;
					let cpy = take() * scale_ + offset_y;
					let cpx1 = take() * scale_ + offset_x;
					let cpy1 = take() * scale_ + offset_y;
					if let Some(p) = path.sub_paths.last_mut() {
						p.quadratic_curve_to(cpx1, cpy1, cpx, cpy);
					}
				}
				"b" => {
					let cpx = take() * scale_ + offset_x;
					let cpy = take() * scale_ + offset_y;
					let cpx1 = take() * scale_ + offset_x;
					let cpy1 = take() * scale_ + offset_y;
					let cpx2 = take() * scale_ + offset_x;
					let cpy2 = take() * scale_ + offset_y;
					if let Some(p) = path.sub_paths.last_mut() {
						p.bezier_curve_to(cpx1, cpy1, cpx2, cpy2, cpx, cpy);
					}
				}
				_ => {}
			}
		}
	}
	Some((glyph.get("ha").and_then(Value::as_f64).unwrap_or(0.0) * scale_, path))
}

/// `Font.generateShapes(text, size)` (left to right) of the bundled typeface.
pub fn generate_shapes(text: &str, size: f64) -> Vec<Shape> {
	let data = typeface();
	let resolution = data.get("resolution").and_then(Value::as_f64).unwrap_or(1000.0);
	let scale_ = size / resolution;
	let bb = |k: &str| data.path(&["boundingBox", k]).and_then(Value::as_f64).unwrap_or(0.0);
	let line_height = (bb("yMax") - bb("yMin") + data.get("underlineThickness").and_then(Value::as_f64).unwrap_or(0.0)) * scale_;
	let (mut offset_x, mut offset_y) = (0.0, 0.0);
	let mut shapes = vec![];
	for ch in text.chars() {
		if ch == '\n' {
			offset_x = 0.0;
			offset_y -= line_height;
			continue;
		}
		let mut buf = [0u8; 4];
		if let Some((advance, path)) = create_path(ch.encode_utf8(&mut buf), scale_, offset_x, offset_y, data) {
			offset_x += advance;
			shapes.extend(path.to_shapes());
		}
	}
	shapes
}

// ------------------------------------------------------------------------------------------------------------------
// ExtrudeGeometry (no bevel, no path) and TextGeometry

fn merge_overlapping_points(points: &mut Vec<V2>) {
	let threshold_sq = 1e-10 * 1e-10;
	if points.is_empty() {
		return;
	}
	let mut prev = points[0];
	let mut i = 1usize;
	while i <= points.len() {
		let current_index = i % points.len();
		let current = points[current_index];
		let (dx, dy) = (current[0] - prev[0], current[1] - prev[1]);
		let dist_sq = dx * dx + dy * dy;
		let s = current[0].abs().max(current[1].abs()).max(prev[0].abs()).max(prev[1].abs());
		if dist_sq <= threshold_sq * s * s {
			points.remove(current_index);
			// i-- then the loop's i++
			continue;
		}
		prev = current;
		i += 1;
	}
}

/// `new ExtrudeGeometry(shapes, { depth, curveSegments, bevelEnabled: false })` (one step).
pub fn extrude_geometry(shapes: &[Shape], depth: f64, curve_segments: usize) -> Geometry {
	let steps = 1usize;
	let mut vertices_array: Vec<f64> = vec![];
	let mut uv_array: Vec<f64> = vec![];
	let mut groups = vec![];
	for shape in shapes {
		let mut placeholder: Vec<f64> = vec![];
		let (mut verts, mut holes) = shape.extract_points(curve_segments);
		if !is_clock_wise(&verts) {
			verts.reverse();
			for h in holes.iter_mut() {
				if is_clock_wise(h) {
					h.reverse();
				}
			}
		}
		merge_overlapping_points(&mut verts);
		for h in holes.iter_mut() {
			merge_overlapping_points(h);
		}
		let mut contour = verts;
		let mut vertices: Vec<V2> = contour.clone();
		for h in &holes {
			vertices.extend_from_slice(h);
		}
		let vlen = vertices.len();
		let faces = triangulate_shape(&mut contour, &mut holes);
		if holes.is_empty() {
			// `vertices` is `contour` itself in the JS when there is no hole
			vertices = contour.clone();
		}
		let flen = faces.len();
		let mut v = |x: f64, y: f64, z: f64| placeholder.extend_from_slice(&[x, y, z]);
		for i in 0..vlen {
			let p = vertices.get(i).copied().unwrap_or([f64::NAN; 2]);
			v(p[0], p[1], 0.0);
		}
		for s in 1..=steps {
			for i in 0..vlen {
				let p = vertices.get(i).copied().unwrap_or([f64::NAN; 2]);
				v(p[0], p[1], depth / steps as f64 * s as f64);
			}
		}
		let add_vertex = |va: &mut Vec<f64>, index: usize| va.extend_from_slice(&placeholder[index * 3..index * 3 + 3]);
		// lids
		let start = vertices_array.len() / 3;
		let f3 = |va: &mut Vec<f64>, uva: &mut Vec<f64>, a: usize, b: usize, c: usize| {
			add_vertex(va, a);
			add_vertex(va, b);
			add_vertex(va, c);
			let n = va.len() / 3;
			for k in [n - 3, n - 2, n - 1] {
				uva.push(va[k * 3]);
				uva.push(va[k * 3 + 1]);
			}
		};
		for f in &faces {
			f3(&mut vertices_array, &mut uv_array, f[2], f[1], f[0]);
		}
		for f in &faces {
			f3(&mut vertices_array, &mut uv_array, f[0] + vlen * steps, f[1] + vlen * steps, f[2] + vlen * steps);
		}
		let _ = flen;
		groups.push((start as u32, (vertices_array.len() / 3 - start) as u32, 0u32));
		// side walls
		let start = vertices_array.len() / 3;
		let f4 = |va: &mut Vec<f64>, uva: &mut Vec<f64>, a: usize, b: usize, c: usize, d: usize| {
			add_vertex(va, a);
			add_vertex(va, b);
			add_vertex(va, d);
			add_vertex(va, b);
			add_vertex(va, c);
			add_vertex(va, d);
			let n = va.len() / 3;
			let p = |k: usize| [va[k * 3], va[k * 3 + 1], va[k * 3 + 2]];
			let (pa, pb, pc, pd) = (p(n - 6), p(n - 3), p(n - 2), p(n - 1));
			let uvs = if (pa[1] - pb[1]).abs() < (pa[0] - pb[0]).abs() {
				[[pa[0], 1.0 - pa[2]], [pb[0], 1.0 - pb[2]], [pc[0], 1.0 - pc[2]], [pd[0], 1.0 - pd[2]]]
			} else {
				[[pa[1], 1.0 - pa[2]], [pb[1], 1.0 - pb[2]], [pc[1], 1.0 - pc[2]], [pd[1], 1.0 - pd[2]]]
			};
			for k in [0, 1, 3, 1, 2, 3] {
				uva.push(uvs[k][0]);
				uva.push(uvs[k][1]);
			}
		};
		let mut sidewalls = |c: &Vec<V2>, layer_offset: usize| {
			let mut i = c.len() as i64;
			loop {
				i -= 1;
				if i < 0 {
					break;
				}
				let j = i as usize;
				let k = if i - 1 < 0 { c.len() - 1 } else { (i - 1) as usize };
				for s in 0..steps {
					let (slen1, slen2) = (vlen * s, vlen * (s + 1));
					f4(&mut vertices_array, &mut uv_array, layer_offset + j + slen1, layer_offset + k + slen1, layer_offset + k + slen2, layer_offset + j + slen2);
				}
			}
		};
		let mut layer_offset = 0;
		sidewalls(&contour, layer_offset);
		layer_offset += contour.len();
		for h in &holes {
			sidewalls(h, layer_offset);
			layer_offset += h.len();
		}
		groups.push((start as u32, (vertices_array.len() / 3 - start) as u32, 1u32));
	}
	let mut g = Geometry::new("ExtrudeGeometry", &vertices_array, None, Some(&uv_array));
	g.groups = groups;
	g.compute_vertex_normals();
	g
}

/// `new TextGeometry(text, { font, size, depth, curveSegments, bevelEnabled: false })`
pub fn text_geometry(text: &str, size: f64, depth: f64, curve_segments: usize) -> Geometry {
	let mut g = extrude_geometry(&generate_shapes(text, size), depth, curve_segments);
	g.kind = "TextGeometry";
	g
}

/// `PlaneGeometry(width, height)` (one segment).
pub fn plane_geometry(width: f64, height: f64) -> Geometry {
	let (wh, hh) = (width / 2.0, height / 2.0);
	let (mut vertices, mut normals, mut uvs) = (vec![], vec![], vec![]);
	for iy in 0..2 {
		let y = iy as f64 * height - hh;
		for ix in 0..2 {
			let x = ix as f64 * width - wh;
			vertices.extend_from_slice(&[x, -y, 0.0]);
			normals.extend_from_slice(&[0.0, 0.0, 1.0]);
			uvs.push(ix as f64);
			uvs.push(1.0 - iy as f64);
		}
	}
	let mut g = Geometry::new("PlaneGeometry", &vertices, Some(&normals), Some(&uvs));
	g.index = Some(vec![0, 2, 1, 2, 3, 1]);
	g
}

// ------------------------------------------------------------------------------------------------------------------
// text-record.js

const ASCII_ADVANCE: [f64; 95] = [
	375.0, 307.0, 454.0, 1117.0, 800.0, 1213.0, 1007.0, 289.0, 486.0, 486.0, 828.0, 828.0, 303.0, 525.0, 303.0, 828.0, 828.0, 828.0, 828.0, 828.0, 828.0, 828.0, 828.0, 828.0, 828.0, 828.0, 304.0, 306.0, 828.0, 828.0, 828.0, 785.0, 1374.0, 1069.0, 938.0, 1043.0, 968.0, 824.0, 778.0, 1057.0, 953.0, 365.0, 760.0, 996.0, 763.0, 1135.0, 949.0, 1094.0, 838.0, 1096.0, 947.0, 915.0, 894.0, 926.0, 997.0, 1399.0, 999.0, 931.0, 906.0, 444.0, 532.0, 446.0, 828.0, 828.0, 288.0, 786.0, 822.0, 828.0, 836.0, 808.0, 525.0, 839.0, 782.0, 326.0, 361.0, 771.0, 363.0, 1174.0, 782.0, 871.0, 824.0, 833.0, 513.0, 775.0, 511.0, 782.0, 828.0, 1150.0, 826.0, 828.0, 753.0, 599.0, 240.0, 597.0, 949.0,
];
const RESOLUTION: f64 = 1000.0;
const ASCENT: f64 = 1090.0;
const DESCENT: f64 = 333.0;
const LINE_PITCH: f64 = 1.5;
const WIDE_ADVANCE: f64 = 1.25;
const OTHER_ADVANCE: f64 = 0.8;
pub const TEXT_FLAT_DEPTH: f64 = 0.005;

/// The stored text: value, size (capital height, m), depth, align.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
	pub value: String,
	pub size: f64,
	pub depth: f64,
	pub align: String,
}

/// JS `Number(v)` for the values a record holds (an array through its string: one element is that element, none is 0).
pub fn js_number(v: Option<&Value>) -> f64 {
	match v {
		None => f64::NAN,
		Some(Value::Null) => 0.0,
		Some(Value::Num(n)) => *n,
		Some(Value::Bool(b)) => f64::from(*b as u8),
		Some(Value::Str(s)) => string_to_number(s),
		Some(Value::Arr(a)) => match a.as_slice() {
			[] => 0.0,
			[Value::Bool(_)] | [Value::Obj(_)] => f64::NAN,
			[x] => js_number(Some(x)),
			_ => f64::NAN,
		},
		Some(_) => f64::NAN,
	}
}
/// JS StringToNumber: white space trimmed; empty is 0; `0x`, `0o`, `0b` integers; a decimal literal with an optional
/// sign, or `Infinity`; anything else NaN.
fn string_to_number(s: &str) -> f64 {
	let t = js_trim(s);
	if t.is_empty() {
		return 0.0;
	}
	for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
		if let Some(d) = t.strip_prefix(prefix) {
			if d.is_empty() || !d.chars().all(|c| c.is_digit(radix)) {
				return f64::NAN;
			}
			return d.chars().fold(0.0, |a, c| a * radix as f64 + c.to_digit(radix).unwrap() as f64);
		}
	}
	let body = t.strip_prefix(['+', '-']).unwrap_or(t);
	if body == "Infinity" {
		return if t.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY };
	}
	// digits, at most one point, at least one digit, then an optional exponent with digits
	let (mant, exp) = match body.find(['e', 'E']) {
		Some(i) => (&body[..i], Some(&body[i + 1..])),
		None => (body, None),
	};
	let mant_ok = mant.chars().filter(|&c| c == '.').count() <= 1 && mant.chars().all(|c| c.is_ascii_digit() || c == '.') && mant.chars().any(|c| c.is_ascii_digit());
	let exp_ok = exp.is_none_or(|e| {
		let e = e.strip_prefix(['+', '-']).unwrap_or(e);
		!e.is_empty() && e.chars().all(|c| c.is_ascii_digit())
	});
	if !mant_ok || !exp_ok {
		return f64::NAN;
	}
	t.parse().unwrap_or(f64::NAN)
}
/// JS `String.prototype.trim`: WhiteSpace (with U+FEFF) and LineTerminator; U+0085 is not one.
fn js_trim(s: &str) -> &str {
	s.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// `normalizeText(value)`
pub fn normalize_text(value: &Value) -> Text {
	let given = if matches!(value, Value::Obj(_)) { Some(value) } else { None };
	let lines: Vec<String> = match given.and_then(|g| g.get("value")).and_then(Value::as_str) {
		Some(v) => v.replace("\r\n", "\n").replace('\r', "\n").split('\n').take(8).map(String::from).collect(),
		None => vec![],
	};
	let words: String = lines.join("\n").chars().take(200).collect();
	let clamp = |min: f64, max: f64, v: Option<&Value>, fallback: f64| {
		let n = js_number(v);
		if n.is_finite() {
			max.min(min.max(n))
		} else {
			fallback
		}
	};
	let align = given.and_then(|g| g.get("align")).and_then(Value::as_str).filter(|a| ["left", "center", "right"].contains(a)).unwrap_or("center");
	Text {
		value: if js_trim(&words).is_empty() { "Text".into() } else { words },
		size: clamp(0.02, 10.0, given.and_then(|g| g.get("size")), 0.3),
		depth: clamp(0.0, 2.0, given.and_then(|g| g.get("depth")), 0.0),
		align: align.into(),
	}
}

fn is_wide(code: u32) -> bool {
	(0x1100..=0x11ff).contains(&code) || (0x2e80..=0xa4cf).contains(&code) || (0xac00..=0xd7af).contains(&code) || (0xf900..=0xfaff).contains(&code) || (0xff00..=0xffef).contains(&code)
}
fn advance(c: char) -> f64 {
	let code = c as u32;
	if (32..=126).contains(&code) {
		return ASCII_ADVANCE[(code - 32) as usize] / RESOLUTION;
	}
	if is_wide(code) {
		WIDE_ADVANCE
	} else {
		OTHER_ADVANCE
	}
}

/// `textIsSolid(text)`
pub fn text_is_solid(t: &Text) -> bool {
	t.depth > 0.0 && t.value.chars().all(|c| c == '\n' || (32..=126).contains(&(c as u32)))
}

/// One row of textLayout.
#[derive(Debug, Clone)]
pub struct Row {
	pub text: String,
	pub width: f64,
	pub x: f64,
	pub baseline: f64,
}

/// `textLayout(text)`: (width, height, rows).
pub fn layout(t: &Text) -> (f64, f64, Vec<Row>) {
	let lines: Vec<&str> = t.value.split('\n').collect();
	let widths: Vec<f64> = lines.iter().map(|l| l.chars().fold(0.0, |s, c| s + advance(c)) * t.size).collect();
	let width = widths.iter().copied().fold(t.size * 0.2, f64::max);
	let descent = (DESCENT / RESOLUTION) * t.size;
	let n = lines.len();
	let height = (n - 1) as f64 * LINE_PITCH * t.size + ((ASCENT + DESCENT) / RESOLUTION) * t.size;
	let rows = lines
		.iter()
		.enumerate()
		.map(|(i, l)| Row {
			text: l.to_string(),
			width: widths[i],
			x: match t.align.as_str() {
				"left" => -width / 2.0,
				"right" => width / 2.0 - widths[i],
				_ => -widths[i] / 2.0,
			},
			baseline: descent + (n - 1 - i) as f64 * LINE_PITCH * t.size,
		})
		.collect();
	(width, height, rows)
}

/// `textLayout(text)`: the measured box (width, height) and lines, as the JS answers it.
pub fn text_layout(text: &Value) -> Value {
	let t = Text {
		value: text.get("value").and_then(Value::as_str).unwrap_or("").into(),
		size: text.get("size").and_then(Value::as_f64).unwrap_or(f64::NAN),
		depth: text.get("depth").and_then(Value::as_f64).unwrap_or(0.0),
		align: text.get("align").and_then(Value::as_str).unwrap_or("").into(),
	};
	let (width, height, rows) = layout(&t);
	Value::obj(vec![
		("width", Value::num(width)),
		("height", Value::num(height)),
		("rows", Value::Arr(rows.into_iter().map(|r| Value::obj(vec![("text", Value::str(r.text)), ("width", Value::num(r.width)), ("x", Value::num(r.x)), ("baseline", Value::num(r.baseline))])).collect())),
	])
}

// ------------------------------------------------------------------------------------------------------------------
// text-object.jsx

const CAP_PER_EM: f64 = 0.72;
const CAP_PIXELS: f64 = 160.0;
const MAX_SIDE: f64 = 2048.0;

/// The record's text as TextObject reads it (`object.text`, stored normalized).
pub fn stored_text(object: &Value) -> Text {
	normalize_text(object.get("text").unwrap_or(&Value::Null))
}

/// `materialProps(object)` with `autoFlat` (src/auto-flat.js).
pub fn material(object: &Value) -> crate::looks::Mat {
	use crate::looks::{color_style, Mat};
	match object.get("autoColor").and_then(Value::as_str).filter(|s| !s.is_empty()) {
		Some(hex) => {
			let c = color_style(hex).unwrap_or([1.0; 3]);
			Mat { emissive: c, emissive_intensity: 0.4, ..Mat::standard(c, 1.0, 0.0) }
		}
		None => {
			let c = object.get("color").and_then(Value::as_str).and_then(color_style).unwrap_or([1.0; 3]);
			Mat::standard(c, 0.82, 0.0)
		}
	}
}

/// flatTexture's canvas size: (width, height, pixels per metre).
pub fn flat_texture_size(t: &Text, width: f64, height: f64) -> (u32, u32, f64) {
	let ppm = (CAP_PIXELS / t.size).min(MAX_SIDE / width.max(height));
	(2f64.max(m::ceil(width * ppm)) as u32, 2f64.max(m::ceil(height * ppm)) as u32, ppm)
}

/// Flat lettering drawn from the bundled typeface's outlines (the page draws it with the browser's text engine and the
/// system's fonts: not ported, see the head of the file): white on clear, RGBA8, rows top down. Each pixel's alpha is
/// the share of it the letters cover (`coverage`), as a canvas's antialiased fill gives it; its colour is white
/// wherever any of it is covered (the canvas's unpremultiplied read-back) and clear elsewhere.
pub fn flat_lettering(t: &Text, rows: &[Row], w: u32, h: u32, ppm: f64) -> Vec<u8> {
	let mut px = (t.size * ppm) / CAP_PER_EM;
	let em_width = |s: &str| s.chars().fold(0.0, |a, c| a + advance(c)) * 1.0;
	let widest = rows.iter().map(|r| em_width(&r.text) * px).fold(1.0, f64::max);
	px *= 1f64.min(w as f64 / widest);
	let x0 = match t.align.as_str() {
		"left" => 0.0,
		"right" => w as f64,
		_ => w as f64 / 2.0,
	};
	// polygons in canvas pixels
	let mut edges: Vec<(V2, V2)> = vec![];
	for r in rows {
		let rw = em_width(&r.text) * px;
		let start = match t.align.as_str() {
			"left" => x0,
			"right" => x0 - rw,
			_ => x0 - rw / 2.0,
		};
		let base = h as f64 - r.baseline * ppm;
		glyph_edges(&r.text, px, start, base, &mut edges);
	}
	alpha_rgba(&coverage(&edges, w, h), [255, 255, 255])
}

/// The outline edges of `text` set in the bundled typeface at `px` pixels to the em, its pen starting at `x` on the
/// baseline `baseline` (canvas pixels, y down), appended to `edges`; answers the advance.
pub fn glyph_edges(text: &str, px: f64, x: f64, baseline: f64, edges: &mut Vec<(V2, V2)>) -> f64 {
	let mut pen = 0.0;
	for c in text.chars() {
		let mut buf = [0u8; 4];
		if let Some((adv, path)) = create_path(c.encode_utf8(&mut buf), px / RESOLUTION, 0.0, 0.0, typeface()) {
			for sp in &path.sub_paths {
				let pts = sp.points(6);
				for i in 0..pts.len() {
					let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
					let map = |p: V2| [x + pen + p[0], baseline - p[1]];
					edges.push((map(a), map(b)));
				}
			}
			pen += adv;
		}
	}
	pen
}

/// The ascent and descent of the bundled typeface, per em.
pub fn em_box() -> (f64, f64) {
	(ASCENT / RESOLUTION, DESCENT / RESOLUTION)
}

/// Sub-rows per pixel row of `coverage`.
const COVER_ROWS: usize = 5;

/// The share of each pixel of a `w` x `h` raster (rows top down) the closed polygons of `edges` cover by the non-zero
/// rule: `COVER_ROWS` sample rows per pixel row, each span's cover exact along the row.
pub fn coverage(edges: &[(V2, V2)], w: u32, h: u32) -> Vec<f32> {
	let mut cover = vec![0f32; (w * h) as usize];
	let step = 1.0 / COVER_ROWS as f64;
	let mut xs: Vec<(f64, i32)> = Vec::new();
	for y in 0..h {
		let row = &mut cover[(y * w) as usize..((y + 1) * w) as usize];
		for k in 0..COVER_ROWS {
			let sy = y as f64 + (k as f64 + 0.5) * step;
			xs.clear();
			xs.extend(edges.iter().filter(|(a, b)| (a[1] > sy) != (b[1] > sy)).map(|(a, b)| (a[0] + (sy - a[1]) * (b[0] - a[0]) / (b[1] - a[1]), if b[1] > a[1] { 1 } else { -1 })));
			xs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
			let mut wind = 0;
			for i in 0..xs.len() {
				wind += xs[i].1;
				if wind == 0 || i + 1 >= xs.len() {
					continue;
				}
				let (l, r) = (xs[i].0.max(0.0), xs[i + 1].0.min(w as f64));
				if r <= l {
					continue;
				}
				let (first, last) = (l.floor() as usize, (r.ceil() as usize).min(w as usize));
				for (x, c) in row.iter_mut().enumerate().take(last).skip(first) {
					let part = (r.min(x as f64 + 1.0) - l.max(x as f64)).clamp(0.0, 1.0);
					*c += (part * step) as f32;
				}
			}
		}
	}
	cover
}

/// A coverage raster as RGBA8 in `rgb`: alpha the cover, colour wherever any is covered, clear elsewhere.
pub fn alpha_rgba(cover: &[f32], rgb: [u8; 3]) -> Vec<u8> {
	let mut rgba = vec![0u8; cover.len() * 4];
	for (i, c) in cover.iter().enumerate() {
		let a = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
		if a > 0 {
			rgba[i * 4..i * 4 + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], a]);
		}
	}
	rgba
}

/// Two lettering textures by their glyphs: each pixel inked where its alpha passes the card's alpha test (0.15, what
/// the drawn card shows), and the F1 of ours against the page's inked pixels (1 when both are blank).
pub fn glyph_f1(page: &[u8], ours: &[u8]) -> f64 {
	let inked = |b: &[u8], i: usize| b[i * 4 + 3] as f64 / 255.0 >= 0.15;
	let n = page.len().min(ours.len()) / 4;
	let (mut tp, mut fp, mut fneg) = (0usize, 0usize, 0usize);
	for i in 0..n {
		match (inked(page, i), inked(ours, i)) {
			(true, true) => tp += 1,
			(false, true) => fp += 1,
			(true, false) => fneg += 1,
			_ => {}
		}
	}
	if tp + fp + fneg == 0 {
		1.0
	} else {
		2.0 * tp as f64 / (2 * tp + fp + fneg) as f64
	}
}

/// The meshes of a text record, local to the object: (geometry, local position) per mesh, the material, and for flat
/// lettering its texture (width, height, RGBA).
pub struct TextMeshes {
	pub meshes: Vec<(Geometry, V3)>,
	pub material: crate::looks::Mat,
	pub flat: Option<(u32, u32, Vec<u8>)>,
}

/// `TextObject`: solid letters (one extruded line per row with words) or flat lettering on a card.
pub fn text_meshes(object: &Value, draw_lettering: bool) -> TextMeshes {
	let t = stored_text(object);
	let (width, height, rows) = layout(&t);
	let material = material(object);
	if text_is_solid(&t) {
		let meshes = rows
			.iter()
			.filter(|r| !js_trim(&r.text).is_empty())
			.map(|r| {
				let mut g = text_geometry(&r.text, t.size, t.depth, 6);
				g.translate(r.x, r.baseline, -t.depth / 2.0);
				(g, [0.0; 3])
			})
			.collect();
		return TextMeshes { meshes, material, flat: None };
	}
	let (w, h, ppm) = flat_texture_size(&t, width, height);
	let pixels = if draw_lettering { flat_lettering(&t, &rows, w, h, ppm) } else { vec![] };
	TextMeshes { meshes: vec![(plane_geometry(width, height), [0.0, height / 2.0, 0.0])], material: crate::looks::Mat { side: 2, ..material }, flat: Some((w, h, pixels)) }
}

/// A text record as drawn, in the object's own frame: the card with its lettering, or the solid letters.
pub fn text_object(object: &Value) -> Fragment {
	use crate::frame::{Filter, Item, Layer, MaterialId, MeshId, PickId, Texture, TextureId, Topology, Wrap};
	let tm = text_meshes(object, true);
	let mut f = Fragment::default();
	let mut mat = tm.material.to_frame();
	if let (Some((w, h, rgba)), crate::frame::Material::Standard { base, map, .. }) = (&tm.flat, &mut mat) {
		f.textures.push(Texture { width: *w, height: *h, rgba: rgba.clone(), srgb: true, wrap: [Wrap::Clamp, Wrap::Clamp], filter: Filter::Linear, repeat: [1.0, 1.0], offset: [0.0, 0.0], rotation: 0.0 });
		*map = Some(TextureId(0));
		base.alpha_test = 0.15;
	}
	f.materials.push(mat);
	for (g, p) in tm.meshes {
		let tri = |v: &Vec<f32>| v.chunks(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>();
		f.meshes.push(crate::frame::Mesh {
			positions: tri(&g.position),
			normals: g.normal.as_ref().map(tri).unwrap_or_default(),
			uvs: g.uv.as_ref().map(|v| v.chunks(2).map(|c| [c[0], c[1]]).collect()).unwrap_or_default(),
			colors: vec![],
			indices: g.index.clone().unwrap_or_default(),
			topology: Some(Topology::Triangles),
			groups: g.groups.clone(),
		});
		let mut transform = [1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
		transform[12] = p[0] as f32;
		transform[13] = p[1] as f32;
		transform[14] = p[2] as f32;
		f.items.push(Item { mesh: MeshId(f.meshes.len() as u32 - 1), transform, materials: vec![MaterialId(0)], pick: PickId(0), pick_sub: 0, visible: true, cast_shadow: true, receive_shadow: true, outline: false, render_order: 0, layer: Layer::Both });
	}
	f
}

fn same_attr(cap: &crate::trace::Capture, geo: &crate::trace::GeometryRec, name: &str, ours: Option<&Vec<f32>>) -> Option<String> {
	match (geo.attribute(name), ours) {
		(None, None) => None,
		(Some(a), Some(o)) => {
			let js = a.data.values(&cap.run).ok()?;
			let mine: Vec<f64> = o.iter().map(|&x| x as f64).collect();
			crate::measure::first_num_diff(&js, &mine).map(|d| format!("{name} {d}"))
		}
		(a, o) => Some(format!("{name}: {} vs {}", a.is_some(), o.is_some())),
	}
}

/// The module against the JS original's records: every text object of every dump. Solid letters: each row's mesh
/// (positions, normals, uvs, groups, its place under the object) and its material. Flat lettering: the card (plane,
/// place, material, texture size); the lettering itself is the browser's (not ported), so such a case is reported as
/// differing with that cause even when the card is the same.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::looks::{decompose, m_invert, m_mul};
	use crate::measure::{same_num, CaseResult};
	crate::rig::each_capture(inputs, &|cap| {
		let Some(dump) = &cap.dump else { return vec![] };
		let Ok(doc) = cap.document(inputs.corpus()) else { return vec![] };
		let Some(scene) = crate::trace::active_scene(&doc) else { return vec![] };
		let ids = crate::rig::by_id(dump);
		let mut res = vec![];
		for o in scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]) {
			if o.get("renderer").and_then(Value::as_str) != Some("text") || o.get("hidden").and_then(Value::as_bool) == Some(true) {
				continue;
			}
			let id = o.get("id").and_then(Value::as_str).unwrap_or("");
			let label = format!("{}/{} {id}", cap.doc, cap.name);
			let nodes: Vec<&crate::trace::Node> = dump.nodes.iter().filter(|n| n.kind == "Mesh" && n.owner == crate::trace::Owner::Object(id.to_string())).collect();
			let tm = text_meshes(o, false);
			let mut why = None;
			if nodes.len() != tm.meshes.len() {
				why = Some(format!("{} meshes vs {}", nodes.len(), tm.meshes.len()));
			}
			for (n, (g, p)) in nodes.iter().zip(&tm.meshes) {
				if why.is_some() {
					break;
				}
				let parent = n.parent.and_then(|q| ids.get(&q)).map(|&q| dump.nodes[q].matrix_world).unwrap_or(crate::looks::IDENTITY);
				let (lp, lq, ls) = decompose(&m_mul(&m_invert(&parent), &n.matrix_world));
				if !((0..3).all(|k| (lp[k] - p[k]).abs() <= 1e-5 * 1f64.max(p[k].abs())) && (0..3).all(|k| lq[k].abs() < 1e-6) && ls.iter().all(|s| same_num(*s, 1.0))) {
					why = Some(format!("place under the object {lp:?} vs {p:?}"));
					break;
				}
				let Some(geo) = n.geometry.as_ref().and_then(|u| cap.geometry(u)) else {
					why = Some("no geometry".into());
					break;
				};
				why = same_attr(cap, geo, "position", Some(&g.position)).or_else(|| same_attr(cap, geo, "normal", g.normal.as_ref())).or_else(|| same_attr(cap, geo, "uv", g.uv.as_ref()));
				if why.is_none() {
					let js_groups: Vec<(u32, u32, u32)> = geo.groups.clone();
					if js_groups != g.groups {
						why = Some(format!("groups {} vs {}", js_groups.len(), g.groups.len()));
					}
				}
				if why.is_none() {
					let js_index: Option<Vec<f64>> = geo.index.as_ref().and_then(|b| b.values(&cap.run).ok());
					let my_index: Option<Vec<f64>> = g.index.as_ref().map(|i| i.iter().map(|&x| x as f64).collect());
					if js_index != my_index {
						why = Some("index".into());
					}
				}
				if why.is_none() {
					let mat = n.materials.first().and_then(|u| cap.material(u));
					let mm = &tm.material;
					why = match mat {
						None => Some("no material".into()),
						Some(mr) => {
							let col = mr.color("color").unwrap_or([f64::NAN; 3]);
							let em = mr.color("emissive").unwrap_or([f64::NAN; 3]);
							// a glowing object's emissive is object-glow.js's (picture-surface lane), set over the text's own
							let glowing = o.get("glow").is_some_and(|g| !g.is_null());
							let mut nums = vec![("roughness", mm.roughness), ("metalness", mm.metalness), ("side", mm.side as f64)];
							if !glowing {
								nums.push(("emissiveIntensity", mm.emissive_intensity));
							}
							if mr.kind != "MeshStandardMaterial" {
								Some(format!("material {}", mr.kind))
							} else if !(0..3).all(|k| same_num(col[k], mm.color[k])) {
								Some(format!("colour {col:?} vs {:?}", mm.color))
							} else if !glowing && !(0..3).all(|k| same_num(em[k], mm.emissive[k])) {
								Some(format!("emissive {em:?} vs {:?}", mm.emissive))
							} else if let Some((k, v)) = nums.iter().find(|(k, v)| !same_num(mr.num(k).unwrap_or(f64::NAN), *v)) {
								Some(format!("{k} {:?} vs {v}", mr.num(k)))
							} else if let Some((w, h, _)) = &tm.flat {
								let tex = mr.texture("map");
								let size = tex.as_ref().and_then(|t| Some((t.rec.raw.path(&["image", "width"])?.as_f64()?, t.rec.raw.path(&["image", "height"])?.as_f64()?)));
								if size != Some((*w as f64, *h as f64)) {
									Some(format!("texture size {size:?} vs {w} x {h}"))
								} else if mr.num("alphaTest").is_some_and(|a| !same_num(a, 0.15)) || mr.bool("alphaToCoverage") != Some(true) {
									// alphaTest is a getter the recorder does not write; it is compared where present
									Some("alphaTest / alphaToCoverage".into())
								} else {
									// the lettering against the page's canvas, by the picture measure, for the record
									let t = stored_text(o);
									let (_, _, rows) = layout(&t);
									let (_, _, ppm) = flat_texture_size(&t, layout(&t).0, layout(&t).1);
									let ours = flat_lettering(&t, &rows, *w, *h, ppm);
									let js = tex.as_ref().and_then(|t| t.texels()).and_then(|(_, _, b)| b.bytes(&cap.run).ok());
									let pm = js.as_ref().and_then(|j| crate::measure::picture(j, &ours));
									let f1 = js.as_ref().map(|j| glyph_f1(j, &ours));
									// CC_LETTERING_DUMP=<dir>: both textures as PNG, for the sheets
									if let (Some(dir), Some(j)) = (std::env::var_os("CC_LETTERING_DUMP"), js.as_ref()) {
										let stem = std::path::Path::new(&dir).join(label.replace(['/', ' '], "_"));
										let _ = std::fs::write(stem.with_extension("page.png"), crate::png::encode_rgba(*w, *h, j));
										let _ = std::fs::write(stem.with_extension("ours.png"), crate::png::encode_rgba(*w, *h, &ours));
									}
									let measured = pm.map(|p| format!(" (lettering from the typeface against the page's canvas: {:.1} % of pixels within 8, mean {:.2}, pass {}, glyph F1 {:.3})", p.le8 * 100.0, p.mean, p.pass(), f1.unwrap_or(f64::NAN))).unwrap_or_default();
									Some(format!("card, material and texture size the same; the lettering is the browser's text engine with the system's fonts (PORT-PICTURE.md Not ported), drawn here from the bundled typeface{measured}"))
								}
							} else {
								None
							}
						}
					};
				}
			}
			res.push(match why {
				None => CaseResult::same(label),
				Some(w) => CaseResult::differs(label, w),
			});
		}
		res
	})
}
