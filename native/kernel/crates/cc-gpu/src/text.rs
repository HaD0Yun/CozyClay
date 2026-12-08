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
// text-record.js and text-object.jsx (filled in below)

#[allow(dead_code)]
fn _unused(_: V3, _: &Value) -> Option<Value> {
	json::parse("null").ok()
}

/// `textLayout(text)`: the measured box (width, height) and lines.
pub fn text_layout(text: &Value) -> Value {
	let _ = text;
	Value::Null
}

/// A text record as drawn: the card with its lettering, or the solid letters.
pub fn text_object(object: &Value) -> Fragment {
	let _ = object;
	Fragment::default()
}

/// The module against the JS original's records.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("text ({} captures)", inputs.captures().len()), "not ported")]
}
