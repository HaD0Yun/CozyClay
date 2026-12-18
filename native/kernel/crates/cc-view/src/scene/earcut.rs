//! three.js r187 `src/extras/lib/earcut.js` (the ISC-licensed earcut, as three.js ships it), ported step for step:
//! the triangles come out in the same order, which ShapeGeometry and ExtrudeGeometry write as they are. Nodes live
//! in an arena; a JS reference is an index, `null` is `None`.

#[derive(Debug, Clone)]
struct N {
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

struct E {
	n: Vec<N>,
}

impl E {
	fn create(&mut self, i: usize, x: f64, y: f64) -> usize {
		let id = self.n.len();
		self.n.push(N { i, x, y, prev: id, next: id, z: 0, prev_z: None, next_z: None, steiner: false });
		id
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
		let (prev, next, pz, nz) = (self.n[p].prev, self.n[p].next, self.n[p].prev_z, self.n[p].next_z);
		self.n[next].prev = prev;
		self.n[prev].next = next;
		if let Some(a) = pz {
			self.n[a].next_z = nz;
		}
		if let Some(b) = nz {
			self.n[b].prev_z = pz;
		}
	}
	fn eq(&self, a: usize, b: usize) -> bool {
		self.n[a].x == self.n[b].x && self.n[a].y == self.n[b].y
	}
	fn area(&self, p: usize, q: usize, r: usize) -> f64 {
		let (p, q, r) = (&self.n[p], &self.n[q], &self.n[r]);
		(q.y - p.y) * (r.x - q.x) - (q.x - p.x) * (r.y - q.y)
	}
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

fn linked_list(e: &mut E, data: &[f64], start: usize, end: usize, clockwise: bool) -> Option<usize> {
	let mut last: Option<usize> = None;
	if clockwise == (signed_area(data, start, end) > 0.0) {
		let mut i = start;
		while i < end {
			last = Some(e.insert(i / 2, data[i], data[i + 1], last));
			i += 2;
		}
	} else {
		let mut i = end as i64 - 2;
		while i >= start as i64 {
			let k = i as usize;
			last = Some(e.insert(k / 2, data[k], data[k + 1], last));
			i -= 2;
		}
	}
	if let Some(l) = last {
		if e.eq(l, e.n[l].next) {
			e.remove(l);
			last = Some(e.n[l].next);
		}
	}
	last
}

fn filter_points(e: &mut E, start: Option<usize>, end: Option<usize>) -> Option<usize> {
	let start = start?;
	let mut end = end.unwrap_or(start);
	let mut p = start;
	loop {
		let mut again = false;
		let (pp, pn) = (e.n[p].prev, e.n[p].next);
		if !e.n[p].steiner && (e.eq(p, pn) || e.area(pp, p, pn) == 0.0) {
			e.remove(p);
			p = e.n[p].prev;
			end = p;
			if p == e.n[p].next {
				break;
			}
			again = true;
		} else {
			p = e.n[p].next;
		}
		if !(again || p != end) {
			break;
		}
	}
	Some(end)
}

fn z_order(x: f64, y: f64, min_x: f64, min_y: f64, inv_size: f64) -> i32 {
	let mut x = ((x - min_x) * inv_size) as i64 as i32;
	let mut y = ((y - min_y) * inv_size) as i64 as i32;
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

fn point_in_triangle(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64, px: f64, py: f64) -> bool {
	(cx - px) * (ay - py) >= (ax - px) * (cy - py) && (ax - px) * (by - py) >= (bx - px) * (ay - py) && (bx - px) * (cy - py) >= (cx - px) * (by - py)
}
fn point_in_triangle_except_first(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64, px: f64, py: f64) -> bool {
	!(ax == px && ay == py) && point_in_triangle(ax, ay, bx, by, cx, cy, px, py)
}

fn is_ear(e: &E, ear: usize) -> bool {
	let (a, b, c) = (e.n[ear].prev, ear, e.n[ear].next);
	if e.area(a, b, c) >= 0.0 {
		return false;
	}
	let (ax, bx, cx, ay, by, cy) = (e.n[a].x, e.n[b].x, e.n[c].x, e.n[a].y, e.n[b].y, e.n[c].y);
	let (x0, y0, x1, y1) = (ax.min(bx).min(cx), ay.min(by).min(cy), ax.max(bx).max(cx), ay.max(by).max(cy));
	let mut p = e.n[c].next;
	while p != a {
		let (px, py) = (e.n[p].x, e.n[p].y);
		if px >= x0 && px <= x1 && py >= y0 && py <= y1 && point_in_triangle_except_first(ax, ay, bx, by, cx, cy, px, py) && e.area(e.n[p].prev, p, e.n[p].next) >= 0.0 {
			return false;
		}
		p = e.n[p].next;
	}
	true
}

fn is_ear_hashed(e: &E, ear: usize, min_x: f64, min_y: f64, inv_size: f64) -> bool {
	let (a, b, c) = (e.n[ear].prev, ear, e.n[ear].next);
	if e.area(a, b, c) >= 0.0 {
		return false;
	}
	let (ax, bx, cx, ay, by, cy) = (e.n[a].x, e.n[b].x, e.n[c].x, e.n[a].y, e.n[b].y, e.n[c].y);
	let (x0, y0, x1, y1) = (ax.min(bx).min(cx), ay.min(by).min(cy), ax.max(bx).max(cx), ay.max(by).max(cy));
	let min_z = z_order(x0, y0, min_x, min_y, inv_size);
	let max_z = z_order(x1, y1, min_x, min_y, inv_size);
	let blocks = |q: usize| {
		let (qx, qy) = (e.n[q].x, e.n[q].y);
		qx >= x0 && qx <= x1 && qy >= y0 && qy <= y1 && q != a && q != c && point_in_triangle_except_first(ax, ay, bx, by, cx, cy, qx, qy) && e.area(e.n[q].prev, q, e.n[q].next) >= 0.0
	};
	let mut p = e.n[ear].prev_z;
	let mut n = e.n[ear].next_z;
	while let (Some(pp), Some(nn)) = (p, n) {
		if !(e.n[pp].z >= min_z && e.n[nn].z <= max_z) {
			break;
		}
		if blocks(pp) {
			return false;
		}
		p = e.n[pp].prev_z;
		if blocks(nn) {
			return false;
		}
		n = e.n[nn].next_z;
	}
	while let Some(pp) = p {
		if e.n[pp].z < min_z {
			break;
		}
		if blocks(pp) {
			return false;
		}
		p = e.n[pp].prev_z;
	}
	while let Some(nn) = n {
		if e.n[nn].z > max_z {
			break;
		}
		if blocks(nn) {
			return false;
		}
		n = e.n[nn].next_z;
	}
	true
}

fn sign(v: f64) -> i32 {
	if v > 0.0 {
		1
	} else if v < 0.0 {
		-1
	} else {
		0
	}
}
fn on_segment(e: &E, p: usize, q: usize, r: usize) -> bool {
	let (p, q, r) = (&e.n[p], &e.n[q], &e.n[r]);
	q.x <= p.x.max(r.x) && q.x >= p.x.min(r.x) && q.y <= p.y.max(r.y) && q.y >= p.y.min(r.y)
}
fn intersects(e: &E, p1: usize, q1: usize, p2: usize, q2: usize) -> bool {
	let o1 = sign(e.area(p1, q1, p2));
	let o2 = sign(e.area(p1, q1, q2));
	let o3 = sign(e.area(p2, q2, p1));
	let o4 = sign(e.area(p2, q2, q1));
	if o1 != o2 && o3 != o4 {
		return true;
	}
	(o1 == 0 && on_segment(e, p1, p2, q1)) || (o2 == 0 && on_segment(e, p1, q2, q1)) || (o3 == 0 && on_segment(e, p2, p1, q2)) || (o4 == 0 && on_segment(e, p2, q1, q2))
}
fn locally_inside(e: &E, a: usize, b: usize) -> bool {
	let (ap, an) = (e.n[a].prev, e.n[a].next);
	if e.area(ap, a, an) < 0.0 {
		e.area(a, b, an) >= 0.0 && e.area(a, ap, b) >= 0.0
	} else {
		e.area(a, b, ap) < 0.0 || e.area(a, an, b) < 0.0
	}
}
fn middle_inside(e: &E, a: usize, b: usize) -> bool {
	let mut p = a;
	let mut inside = false;
	let px = (e.n[a].x + e.n[b].x) / 2.0;
	let py = (e.n[a].y + e.n[b].y) / 2.0;
	loop {
		let (q, nx) = (&e.n[p], &e.n[e.n[p].next]);
		if ((q.y > py) != (nx.y > py)) && nx.y != q.y && (px < (nx.x - q.x) * (py - q.y) / (nx.y - q.y) + q.x) {
			inside = !inside;
		}
		p = e.n[p].next;
		if p == a {
			break;
		}
	}
	inside
}
fn intersects_polygon(e: &E, a: usize, b: usize) -> bool {
	let mut p = a;
	loop {
		let pn = e.n[p].next;
		if e.n[p].i != e.n[a].i && e.n[pn].i != e.n[a].i && e.n[p].i != e.n[b].i && e.n[pn].i != e.n[b].i && intersects(e, p, pn, a, b) {
			return true;
		}
		p = pn;
		if p == a {
			break;
		}
	}
	false
}
fn is_valid_diagonal(e: &E, a: usize, b: usize) -> bool {
	e.n[e.n[a].next].i != e.n[b].i
		&& e.n[e.n[a].prev].i != e.n[b].i
		&& !intersects_polygon(e, a, b)
		&& ((locally_inside(e, a, b) && locally_inside(e, b, a) && middle_inside(e, a, b) && (e.area(e.n[a].prev, a, e.n[b].prev) != 0.0 || e.area(a, e.n[b].prev, b) != 0.0))
			|| (e.eq(a, b) && e.area(e.n[a].prev, a, e.n[a].next) > 0.0 && e.area(e.n[b].prev, b, e.n[b].next) > 0.0))
}

fn split_polygon(e: &mut E, a: usize, b: usize) -> usize {
	let (ai, ax, ay) = (e.n[a].i, e.n[a].x, e.n[a].y);
	let (bi, bx, by) = (e.n[b].i, e.n[b].x, e.n[b].y);
	let a2 = e.create(ai, ax, ay);
	let b2 = e.create(bi, bx, by);
	let an = e.n[a].next;
	let bp = e.n[b].prev;
	e.n[a].next = b;
	e.n[b].prev = a;
	e.n[a2].next = an;
	e.n[an].prev = a2;
	e.n[b2].next = a2;
	e.n[a2].prev = b2;
	e.n[bp].next = b2;
	e.n[b2].prev = bp;
	b2
}

fn cure_local_intersections(e: &mut E, start: usize, triangles: &mut Vec<u32>) -> Option<usize> {
	let mut start = start;
	let mut p = start;
	loop {
		let a = e.n[p].prev;
		let b = e.n[e.n[p].next].next;
		if !e.eq(a, b) && intersects(e, a, p, e.n[p].next, b) && locally_inside(e, a, b) && locally_inside(e, b, a) {
			triangles.extend_from_slice(&[e.n[a].i as u32, e.n[p].i as u32, e.n[b].i as u32]);
			let pn = e.n[p].next;
			e.remove(p);
			e.remove(pn);
			p = b;
			start = b;
		}
		p = e.n[p].next;
		if p == start {
			break;
		}
	}
	filter_points(e, Some(p), None)
}

fn split_earcut(e: &mut E, start: usize, triangles: &mut Vec<u32>, min_x: f64, min_y: f64, inv_size: f64) {
	let mut a = start;
	loop {
		let mut b = e.n[e.n[a].next].next;
		while b != e.n[a].prev {
			if e.n[a].i != e.n[b].i && is_valid_diagonal(e, a, b) {
				let mut c = split_polygon(e, a, b);
				let an = e.n[a].next;
				let a2 = filter_points(e, Some(a), Some(an));
				let cn = e.n[c].next;
				c = filter_points(e, Some(c), Some(cn)).unwrap();
				earcut_linked(e, a2, triangles, min_x, min_y, inv_size, 0);
				earcut_linked(e, Some(c), triangles, min_x, min_y, inv_size, 0);
				return;
			}
			b = e.n[b].next;
		}
		a = e.n[a].next;
		if a == start {
			break;
		}
	}
}

fn index_curve(e: &mut E, start: usize, min_x: f64, min_y: f64, inv_size: f64) {
	let mut p = start;
	loop {
		if e.n[p].z == 0 {
			e.n[p].z = z_order(e.n[p].x, e.n[p].y, min_x, min_y, inv_size);
		}
		e.n[p].prev_z = Some(e.n[p].prev);
		e.n[p].next_z = Some(e.n[p].next);
		p = e.n[p].next;
		if p == start {
			break;
		}
	}
	let pz = e.n[p].prev_z.unwrap();
	e.n[pz].next_z = None;
	e.n[p].prev_z = None;
	sort_linked(e, p);
}

fn sort_linked(e: &mut E, list: usize) {
	let mut list = Some(list);
	let mut in_size = 1;
	loop {
		let mut p = list;
		list = None;
		let mut tail: Option<usize> = None;
		let mut num_merges = 0;
		while let Some(_) = p {
			num_merges += 1;
			let mut q = p;
			let mut p_size = 0;
			for _ in 0..in_size {
				p_size += 1;
				q = e.n[q.unwrap()].next_z;
				if q.is_none() {
					break;
				}
			}
			let mut q_size = in_size;
			while p_size > 0 || (q_size > 0 && q.is_some()) {
				let el;
				if p_size != 0 && (q_size == 0 || q.is_none() || e.n[p.unwrap()].z <= e.n[q.unwrap()].z) {
					el = p.unwrap();
					p = e.n[el].next_z;
					p_size -= 1;
				} else {
					el = q.unwrap();
					q = e.n[el].next_z;
					q_size -= 1;
				}
				match tail {
					Some(t) => e.n[t].next_z = Some(el),
					None => list = Some(el),
				}
				e.n[el].prev_z = tail;
				tail = Some(el);
			}
			p = q;
		}
		e.n[tail.unwrap()].next_z = None;
		in_size *= 2;
		if num_merges <= 1 {
			break;
		}
	}
}

fn earcut_linked(e: &mut E, ear: Option<usize>, triangles: &mut Vec<u32>, min_x: f64, min_y: f64, inv_size: f64, pass: u8) {
	let Some(mut ear) = ear else { return };
	if pass == 0 && inv_size != 0.0 {
		index_curve(e, ear, min_x, min_y, inv_size);
	}
	let mut stop = ear;
	while e.n[ear].prev != e.n[ear].next {
		let prev = e.n[ear].prev;
		let next = e.n[ear].next;
		let is = if inv_size != 0.0 { is_ear_hashed(e, ear, min_x, min_y, inv_size) } else { is_ear(e, ear) };
		if is {
			triangles.extend_from_slice(&[e.n[prev].i as u32, e.n[ear].i as u32, e.n[next].i as u32]);
			e.remove(ear);
			ear = e.n[next].next;
			stop = e.n[next].next;
			continue;
		}
		ear = next;
		if ear == stop {
			if pass == 0 {
				let f = filter_points(e, Some(ear), None);
				earcut_linked(e, f, triangles, min_x, min_y, inv_size, 1);
			} else if pass == 1 {
				let f = filter_points(e, Some(ear), None).unwrap();
				let c = cure_local_intersections(e, f, triangles);
				earcut_linked(e, c, triangles, min_x, min_y, inv_size, 2);
			} else if pass == 2 {
				split_earcut(e, ear, triangles, min_x, min_y, inv_size);
			}
			break;
		}
	}
}

fn get_leftmost(e: &E, start: usize) -> usize {
	let mut p = start;
	let mut leftmost = start;
	loop {
		if e.n[p].x < e.n[leftmost].x || (e.n[p].x == e.n[leftmost].x && e.n[p].y < e.n[leftmost].y) {
			leftmost = p;
		}
		p = e.n[p].next;
		if p == start {
			break;
		}
	}
	leftmost
}

fn sector_contains_sector(e: &E, m: usize, p: usize) -> bool {
	e.area(e.n[m].prev, m, e.n[p].prev) < 0.0 && e.area(e.n[p].next, m, e.n[m].next) < 0.0
}

fn find_hole_bridge(e: &E, hole: usize, outer: usize) -> Option<usize> {
	let mut p = outer;
	let (hx, hy) = (e.n[hole].x, e.n[hole].y);
	let mut qx = f64::NEG_INFINITY;
	let mut m: Option<usize> = None;
	if e.eq(hole, p) {
		return Some(p);
	}
	loop {
		let pn = e.n[p].next;
		if e.eq(hole, pn) {
			return Some(pn);
		} else if hy <= e.n[p].y && hy >= e.n[pn].y && e.n[pn].y != e.n[p].y {
			let x = e.n[p].x + (hy - e.n[p].y) * (e.n[pn].x - e.n[p].x) / (e.n[pn].y - e.n[p].y);
			if x <= hx && x > qx {
				qx = x;
				m = Some(if e.n[p].x < e.n[pn].x { p } else { pn });
				if x == hx {
					return m;
				}
			}
		}
		p = pn;
		if p == outer {
			break;
		}
	}
	let mut m = m?;
	let stop = m;
	let (mx, my) = (e.n[m].x, e.n[m].y);
	let mut tan_min = f64::INFINITY;
	p = m;
	loop {
		let (px, py) = (e.n[p].x, e.n[p].y);
		if hx >= px && px >= mx && hx != px && point_in_triangle(if hy < my { hx } else { qx }, hy, mx, my, if hy < my { qx } else { hx }, hy, px, py) {
			let tan = (hy - py).abs() / (hx - px);
			if locally_inside(e, p, hole) && (tan < tan_min || (tan == tan_min && (px > e.n[m].x || (px == e.n[m].x && sector_contains_sector(e, m, p))))) {
				m = p;
				tan_min = tan;
			}
		}
		p = e.n[p].next;
		if p == stop {
			break;
		}
	}
	Some(m)
}

fn eliminate_hole(e: &mut E, hole: usize, outer: usize) -> usize {
	let Some(bridge) = find_hole_bridge(e, hole, outer) else { return outer };
	let bridge_reverse = split_polygon(e, bridge, hole);
	let brn = e.n[bridge_reverse].next;
	filter_points(e, Some(bridge_reverse), Some(brn));
	let bn = e.n[bridge].next;
	filter_points(e, Some(bridge), Some(bn)).unwrap()
}

fn eliminate_holes(e: &mut E, data: &[f64], hole_indices: &[usize], mut outer: usize) -> usize {
	let mut queue = Vec::new();
	for (i, &h) in hole_indices.iter().enumerate() {
		let start = h * 2;
		let end = if i < hole_indices.len() - 1 { hole_indices[i + 1] * 2 } else { data.len() };
		let Some(list) = linked_list(e, data, start, end, false) else { continue };
		if list == e.n[list].next {
			e.n[list].steiner = true;
		}
		queue.push(get_leftmost(e, list));
	}
	let cmp = |a: &usize, b: &usize| -> std::cmp::Ordering {
		let (na, nb) = (&e.n[*a], &e.n[*b]);
		let mut r = na.x - nb.x;
		if r == 0.0 {
			r = na.y - nb.y;
			if r == 0.0 {
				let a_slope = (e.n[na.next].y - na.y) / (e.n[na.next].x - na.x);
				let b_slope = (e.n[nb.next].y - nb.y) / (e.n[nb.next].x - nb.x);
				r = a_slope - b_slope;
			}
		}
		r.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
	};
	queue.sort_by(cmp);
	for h in queue {
		outer = eliminate_hole(e, h, outer);
	}
	outer
}

/// earcut(data, holeIndices, 2): triangles as vertex indices.
pub fn earcut(data: &[f64], hole_indices: &[usize]) -> Vec<u32> {
	let mut e = E { n: Vec::new() };
	let has_holes = !hole_indices.is_empty();
	let outer_len = if has_holes { hole_indices[0] * 2 } else { data.len() };
	let mut triangles = Vec::new();
	let Some(mut outer) = linked_list(&mut e, data, 0, outer_len, true) else { return triangles };
	if e.n[outer].next == e.n[outer].prev {
		return triangles;
	}
	let (mut min_x, mut min_y, mut inv_size) = (0.0, 0.0, 0.0);
	if has_holes {
		outer = eliminate_holes(&mut e, data, hole_indices, outer);
	}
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
	earcut_linked(&mut e, Some(outer), &mut triangles, min_x, min_y, inv_size, 0);
	triangles
}
