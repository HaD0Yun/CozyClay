//! src/lowvis/studio/gaps.js (137 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_gaps
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, clippy::all)]
use super::scene::jsx::*;
use cc_motion::math::sqrt;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use std::cell::Cell;

const COLUMN: f64 = 0.05;
const SPACING: f64 = 0.01;
const POINTS: f64 = 12000.0;
type V3 = [f64; 3];
fn r3(v: f64) -> f64 {
	round(v * 1000.0) / 1000.0
}
fn sub(x: V3, y: V3) -> V3 {
	[x[0] - y[0], x[1] - y[1], x[2] - y[2]]
}
fn dot(x: V3, y: V3) -> f64 {
	x[0] * y[0] + x[1] * y[1] + x[2] * y[2]
}
fn cross(x: V3, y: V3) -> V3 {
	[x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]]
}
fn add_scaled(x: V3, v: V3, k: f64) -> V3 {
	[x[0] + v[0] * k, x[1] + v[1] * k, x[2] + v[2] * k]
}
fn dist(x: V3, y: V3) -> f64 {
	let d = sub(x, y);
	sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
}

thread_local! {
	/// Nearest-face ties whose faces disagree on the inside test (the JS's BVH picks one by its own order).
	static TIES: Cell<usize> = const { Cell::new(0) };
}
/// The count of nearest-face ties met so far that decided an inside test (counted, not resolved: see PORT-told.md).
pub fn ties_seen() -> usize {
	TIES.with(|t| t.get())
}

/// A closed drawn part: the triangles of one mesh's soup and the bounding volume tree three-mesh-bvh 0.9 (MIT) builds
/// over them (MeshBVH with its defaults: the CENTER split, 10 triangles a leaf, depth 40), whose order the JS's answers
/// depend on: the nearest face among equally near ones is the first its traversal meets, and gaps.js reads that face's
/// normal at the face's place in the tree's triangle order from the soup's own order (`slots`, ported as it is).
pub struct Part {
	pub tris: Vec<[V3; 3]>,
	/// slot -> the soup's triangle there after the build's partitions.
	slots: Vec<usize>,
	root: Node,
}
struct Node {
	bounds: [f64; 6],
	kind: Kind,
}
enum Kind {
	Leaf(usize, usize),
	Inner(Box<Node>, Box<Node>),
}
const F32_EPS: f64 = 5.9604644775390625e-8; // 2^-24
fn f(x: f64) -> f64 {
	x as f32 as f64
}
/// getBounds over the slots [offset, offset + count): (node box, centroid box), each kept as Float32.
fn get_bounds(prim: &[[f64; 6]], offset: usize, count: usize) -> ([f64; 6], [f64; 6]) {
	let (mut mn, mut mx, mut cmn, mut cmx) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3], [f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for p in &prim[offset..offset + count] {
		for k in 0..3 {
			let (c, h) = (p[k * 2], p[k * 2 + 1]);
			let (l, r) = (c - h, c + h);
			if l < mn[k] {
				mn[k] = l;
			}
			if r > mx[k] {
				mx[k] = r;
			}
			if c < cmn[k] {
				cmn[k] = c;
			}
			if c > cmx[k] {
				cmx[k] = c;
			}
		}
	}
	([f(mn[0]), f(mn[1]), f(mn[2]), f(mx[0]), f(mx[1]), f(mx[2])], [f(cmn[0]), f(cmn[1]), f(cmn[2]), f(cmx[0]), f(cmx[1]), f(cmx[2])])
}
fn longest(b: &[f64; 6]) -> i32 {
	let (mut idx, mut d) = (-1, f64::NEG_INFINITY);
	for i in 0..3 {
		let dist = b[i + 3] - b[i];
		if dist > d {
			d = dist;
			idx = i as i32;
		}
	}
	idx
}
fn split_node(prim: &mut [[f64; 6]], slots: &mut [usize], offset: usize, count: usize, bounds: [f64; 6], centroid: [f64; 6], depth: usize) -> Node {
	if count <= 10 || depth >= 40 {
		return Node { bounds, kind: Kind::Leaf(offset, count) };
	}
	let axis = longest(&centroid);
	if axis < 0 {
		return Node { bounds, kind: Kind::Leaf(offset, count) };
	}
	let ax = axis as usize;
	let pos = (centroid[ax] + centroid[ax + 3]) / 2.0;
	// hoare partitioning (sortUtils partition)
	let (mut left, mut right) = (offset as i64, (offset + count) as i64 - 1);
	let split = loop {
		while left <= right && prim[left as usize][ax * 2] < pos {
			left += 1;
		}
		while left <= right && prim[right as usize][ax * 2] >= pos {
			right -= 1;
		}
		if left < right {
			slots.swap(left as usize, right as usize);
			prim.swap(left as usize, right as usize);
			left += 1;
			right -= 1;
		} else {
			break left as usize;
		}
	};
	if split == offset || split == offset + count {
		return Node { bounds, kind: Kind::Leaf(offset, count) };
	}
	let lcount = split - offset;
	let (lb, lc) = get_bounds(prim, offset, lcount);
	let l = split_node(prim, slots, offset, lcount, lb, lc, depth + 1);
	let (rb, rc) = get_bounds(prim, split, count - lcount);
	let r = split_node(prim, slots, split, count - lcount, rb, rc, depth + 1);
	Node { bounds, kind: Kind::Inner(Box::new(l), Box::new(r)) }
}
impl Part {
	/// From a soup of corners (9 numbers a triangle), as Float32 positions.
	pub fn of(soup: &[f64]) -> Part {
		let tris: Vec<[V3; 3]> = soup.chunks_exact(9).map(|c| [[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]]).collect();
		let mut prim: Vec<[f64; 6]> = tris
			.iter()
			.map(|t| {
				let mut b = [0.0; 6];
				for el in 0..3 {
					let (x, y, z) = (t[0][el], t[1][el], t[2][el]);
					let mut mn = x;
					if y < mn {
						mn = y;
					}
					if z < mn {
						mn = z;
					}
					let mut mx = x;
					if y > mx {
						mx = y;
					}
					if z > mx {
						mx = z;
					}
					let half = (mx - mn) / 2.0;
					b[el * 2] = f(mn + half);
					b[el * 2 + 1] = f(half + (mn.abs() + half) * F32_EPS);
				}
				b
			})
			.collect();
		let mut slots: Vec<usize> = (0..tris.len()).collect();
		let n = tris.len();
		let (bounds, centroid) = get_bounds(&prim, 0, n);
		let root = split_node(&mut prim, &mut slots, 0, n, bounds, centroid, 0);
		Part { tris, slots, root }
	}
	pub fn positions(&self) -> Vec<f64> {
		self.tris.iter().flat_map(|t| t.iter().flat_map(|p| p.iter().copied())).collect()
	}
}
/// three.js Triangle.closestPointToPoint.
fn closest_on(t: &[V3; 3], p: V3) -> V3 {
	let (a, b, c) = (t[0], t[1], t[2]);
	let vab = sub(b, a);
	let vac = sub(c, a);
	let vap = sub(p, a);
	let d1 = dot(vab, vap);
	let d2 = dot(vac, vap);
	if d1 <= 0.0 && d2 <= 0.0 {
		return a;
	}
	let vbp = sub(p, b);
	let d3 = dot(vab, vbp);
	let d4 = dot(vac, vbp);
	if d3 >= 0.0 && d4 <= d3 {
		return b;
	}
	let vc = d1 * d4 - d3 * d2;
	if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
		let v = d1 / (d1 - d3);
		return add_scaled(a, vab, v);
	}
	let vcp = sub(p, c);
	let d5 = dot(vab, vcp);
	let d6 = dot(vac, vcp);
	if d6 >= 0.0 && d5 <= d6 {
		return c;
	}
	let vb = d5 * d2 - d1 * d6;
	if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
		let w = d2 / (d2 - d6);
		return add_scaled(a, vac, w);
	}
	let va = d3 * d6 - d5 * d4;
	if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
		let vbc = sub(c, b);
		let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
		return add_scaled(b, vbc, w);
	}
	let denom = 1.0 / (va + vb + vc);
	let v = vb * denom;
	let w = vc * denom;
	add_scaled(add_scaled(a, vab, v), vac, w)
}
/// three.js Triangle.getNormal.
fn normal_of(t: &[V3; 3]) -> V3 {
	let n = cross(sub(t[2], t[1]), sub(t[0], t[1]));
	let l = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
	if l > 0.0 {
		let s = 1.0 / sqrt(l);
		[n[0] * s, n[1] * s, n[2] * s]
	} else {
		[0.0, 0.0, 0.0]
	}
}
/// three.js Ray.intersectTriangle (no back-face culling): the distance along the ray, or None.
fn ray_tri(origin: V3, dir: V3, t: &[V3; 3]) -> Option<f64> {
	let (a, b, c) = (t[0], t[1], t[2]);
	let edge1 = sub(b, a);
	let edge2 = sub(c, a);
	let normal = cross(edge1, edge2);
	let mut ddn = dot(dir, normal);
	let sign;
	if ddn > 0.0 {
		sign = 1.0;
	} else if ddn < 0.0 {
		sign = -1.0;
		ddn = -ddn;
	} else {
		return None;
	}
	let diff = sub(origin, a);
	let ddqxe2 = sign * dot(dir, cross(diff, edge2));
	if ddqxe2 < 0.0 {
		return None;
	}
	let dde1xq = sign * dot(dir, cross(edge1, diff));
	if dde1xq < 0.0 {
		return None;
	}
	if ddqxe2 + dde1xq > ddn {
		return None;
	}
	let qdn = -sign * dot(diff, normal);
	if qdn < 0.0 {
		return None;
	}
	let at = add_scaled(origin, dir, qdn / ddn);
	Some(dist(origin, at))
}
/// raycastFirst(ray, DoubleSide): the distance of the nearest hit.
fn raycast_first(part: &Part, origin: V3, dir: V3) -> Option<f64> {
	let mut best: Option<f64> = None;
	for t in &part.tris {
		if let Some(d) = ray_tri(origin, dir, t) {
			if best.is_none_or(|x| d < x) {
				best = Some(d);
			}
		}
	}
	best
}
const AXES: [V3; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
fn dist_sq(q: V3, p: V3) -> f64 {
	let (dx, dy, dz) = (q[0] - p[0], q[1] - p[1], q[2] - p[2]);
	dx * dx + dy * dy + dz * dz
}
fn box_score(b: &[f64; 6], q: V3) -> f64 {
	let c: V3 = std::array::from_fn(|k| max2(b[k], min2(b[k + 3], q[k])));
	let (dx, dy, dz) = (c[0] - q[0], c[1] - q[1], c[2] - q[2]);
	dx * dx + dy * dy + dz * dz
}
/// MeshBVH.closestPointToPoint (its shapecast: the nearer child first, the left on a tie; a face replaces the nearest
/// only when nearer): (point, distance, the slot of the face, the slots met as near).
fn closest(part: &Part, q: V3) -> Option<(V3, f64, Vec<usize>)> {
	if part.tris.is_empty() {
		return None;
	}
	struct Best {
		sq: f64,
		point: V3,
		slots: Vec<usize>,
	}
	fn visit(part: &Part, node: &Node, q: V3, best: &mut Best) {
		match &node.kind {
			Kind::Leaf(offset, count) => {
				for i in *offset..offset + count {
					let p = closest_on(&part.tris[part.slots[i]], q);
					let d = dist_sq(q, p);
					if d < best.sq {
						*best = Best { sq: d, point: p, slots: vec![i] };
					} else if d == best.sq {
						best.slots.push(i);
					}
				}
			}
			Kind::Inner(l, r) => {
				let (s1, s2) = (box_score(&l.bounds, q), box_score(&r.bounds, q));
				let (c1, c2, s1, s2) = if s2 < s1 { (r, l, s2, s1) } else { (l, r, s1, s2) };
				if s1 < best.sq && s1 < f64::INFINITY {
					visit(part, c1, q, best);
				}
				if s2 < best.sq && s2 < f64::INFINITY {
					visit(part, c2, q, best);
				}
			}
		}
	}
	let mut best = Best { sq: f64::INFINITY, point: [0.0; 3], slots: vec![] };
	visit(part, &part.root, q, &mut best);
	if best.slots.is_empty() {
		return None;
	}
	Some((best.point, sqrt(best.sq), best.slots))
}
/// gaps.js inside's first test: q behind the face it reads at the slot's place in the soup's own order.
fn behind(part: &Part, slot: usize, q: V3, point: V3) -> bool {
	dot(normal_of(&part.tris[slot]), sub(q, point)) < 0.0
}
/// inside(bvh, hit): behind its nearest face and walled in on every axis.
fn inside(part: &Part, q: V3, hit: &(V3, f64, Vec<usize>)) -> bool {
	let first = behind(part, hit.2[0], q, hit.0);
	if hit.2.len() > 1 && hit.2.iter().any(|f| behind(part, *f, q, hit.0) != first) {
		TIES.with(|t| t.set(t.get() + 1));
	}
	if !first {
		return false;
	}
	AXES.iter().all(|ax| raycast_first(part, q, *ax).is_some())
}
/// signed(parts, p): to the nearest surface outside, minus the depth inside the deepest part.
fn signed(parts: &[Part], p: V3) -> f64 {
	let (mut near, mut deep) = (f64::INFINITY, 0.0f64);
	for part in parts {
		let Some(hit) = closest(part, p) else { continue };
		if inside(part, p, &hit) {
			deep = max2(deep, hit.1);
		} else {
			near = min2(near, hit.1);
		}
	}
	if deep > 0.0 { -deep } else { near }
}
/// under(parts, [x, z, y]).
fn under(parts: &[Part], c: V3) -> Option<f64> {
	let [x, z, y] = c;
	let mut top = f64::NEG_INFINITY;
	for part in parts {
		let q = [x, y, z];
		let Some(near) = closest(part, q) else { continue };
		if !inside(part, q, &near) {
			continue;
		}
		if let Some(d) = raycast_first(part, [x, y, z], [0.0, 1.0, 0.0]) {
			top = max2(top, y + d);
		}
	}
	if top.is_finite() {
		return Some(r3(top));
	}
	for (dx, dz) in [(0.0, 0.0), (COLUMN, 0.0), (-COLUMN, 0.0), (0.0, COLUMN), (0.0, -COLUMN)] {
		for part in parts {
			if let Some(d) = raycast_first(part, [x + dx, y, z + dz], [0.0, -1.0, 0.0]) {
				top = max2(top, y - d);
			}
		}
	}
	if top.is_finite() { Some(r3(top)) } else { None }
}
/// spreadOver(soup): points on its triangles.
fn spread_over(soup: &[f64]) -> Vec<V3> {
	let n = soup.len() / 9;
	let step = max2(1.0, ((n as f64 * 3.0) / POINTS).ceil()) as usize;
	let mut tris: Vec<([V3; 3], f64)> = Vec::new();
	let mut t = 0;
	while t < n {
		let c: [V3; 3] = std::array::from_fn(|i| [soup[t * 9 + i * 3], soup[t * 9 + i * 3 + 1], soup[t * 9 + i * 3 + 2]]);
		let edge = max_of(&[(0, 1), (1, 2), (2, 0)].map(|(i, j)| hypot(&[c[i][0] - c[j][0], c[i][1] - c[j][1], c[i][2] - c[j][2]])));
		tris.push((c, edge));
		t += step;
	}
	let rows = |edge: f64, apart: f64| max2(1.0, (edge / apart).ceil());
	let count = |apart: f64| tris.iter().fold(0.0, |sum, (_, edge)| sum + ((rows(*edge, apart) + 1.0) * (rows(*edge, apart) + 2.0)) / 2.0);
	let mut apart = SPACING;
	while count(apart) > POINTS && apart < 1e3 {
		apart *= 1.25;
	}
	let mut out = Vec::new();
	for ([pa, pb, pd], edge) in &tris {
		let k = rows(*edge, apart);
		let ku = k as usize;
		for i in 0..=ku {
			for j in 0..=(ku - i) {
				let (fi, fj) = (i as f64, j as f64);
				out.push(std::array::from_fn(|x| (fi / k) * pa[x] + (fj / k) * pb[x] + (1.0 - (fi + fj) / k) * pd[x]));
			}
		}
	}
	out
}
/// solidGap(parts, list of { v, t }).
fn solid_gap(parts: &[Part], list: &[(Vec<V3>, Vec<[usize; 3]>)]) -> f64 {
	let soups: Vec<Vec<f64>> = list.iter().map(|(v, t)| t.iter().flat_map(|tri| tri.iter().flat_map(|i| v.get(*i).copied().unwrap_or([f64::NAN; 3]))).collect()).collect();
	let solids: Vec<Part> = soups.iter().map(|soup| Part::of(&soup.iter().map(|x| *x as f32 as f64).collect::<Vec<_>>())).collect();
	let (mut near, mut sunk, mut about) = (f64::INFINITY, 0.0f64, false);
	let all_parts: Vec<f64> = parts.iter().flat_map(|p| p.positions()).collect();
	for p in spread_over(&all_parts) {
		let d = signed(&solids, p);
		if d < 0.0 {
			sunk = max2(sunk, -d);
		} else {
			near = min2(near, d);
		}
	}
	let flat: Vec<f64> = soups.concat();
	for p in spread_over(&flat) {
		let d = signed(parts, p);
		if d < 0.0 {
			about = true;
		} else {
			near = min2(near, d);
		}
	}
	r3(if sunk > 0.0 { -sunk } else if about { 0.0 } else { near })
}
fn num_or_null(x: f64) -> JsVal {
	if x.is_finite() { n(x) } else { NULL }
}
/// The query contact_gaps over the drawn parts of each object: `soups(id)` the triangle soups the stage draws of an
/// object (none: it draws nothing of it now).
pub fn contact_gaps_with(soups: &dyn Fn(&str) -> Option<Vec<Vec<f64>>>, args: &JsVal) -> JsVal {
	let objects: Vec<JsVal> = arr(args.get("objects"))
		.iter()
		.map(|entry| {
			let id = entry.get("id");
			let list = id.str().and_then(|i| soups(i)).unwrap_or_default();
			let parts: Vec<Part> = list.iter().map(|x| Part::of(x)).collect();
			if parts.is_empty() {
				return o(vec![("id", id.clone()), ("drawn", b(false))]);
			}
			let v3 = |p: &JsVal| -> V3 { let x = fl(p); std::array::from_fn(|k| x.get(k).copied().unwrap_or(f64::NAN)) };
			let points = a(arr(entry.get("points")).iter().map(|l| a(arr(l).iter().map(|p| num_or_null(r3(signed(&parts, v3(p))))).collect())).collect());
			let columns = a(arr(entry.get("columns")).iter().map(|c| under(&parts, v3(c)).map(n).unwrap_or(NULL)).collect());
			let mut ob = Ob::new().with("id", id.clone()).with("drawn", b(true)).with("points", points).with("columns", columns);
			if truthy(entry.get("solids")) {
				let mut known: Vec<(String, f64)> = Vec::new();
				let gs: Vec<JsVal> = arr(entry.get("solids"))
					.iter()
					.map(|l| {
						let key = stringify(&a(arr(l).iter().map(|solid| a(arr(solid.get("v")).iter().map(|p| nums(&fl(p).iter().map(|x| r3(*x)).collect::<Vec<_>>())).collect())).collect()));
						if let Some((_, g)) = known.iter().find(|(k, _)| *k == key) {
							return num_or_null(*g);
						}
						let list: Vec<(Vec<V3>, Vec<[usize; 3]>)> = arr(l).iter().map(|solid| (arr(solid.get("v")).iter().map(v3).collect(), arr(solid.get("t")).iter().map(|t| { let x = fl(t); [x[0] as usize, x[1] as usize, x[2] as usize] }).collect())).collect();
						let g = solid_gap(&parts, &list);
						known.push((key, g));
						num_or_null(g)
					})
					.collect();
				ob.set("solids", a(gs));
			}
			ob.done()
		})
		.collect();
	o(vec![("objects", a(objects))])
}
/// `contactGaps(sceneOf)` (sceneOf: the page's scene; the query runs on soups: contact_gaps_with).
pub fn contact_gaps(scene_of: &JsVal) -> Res<JsVal> {
	Err(thrown("contactGaps reads the drawn meshes: call contact_gaps_with over their soups"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![]
}
