//! The solid shape of a scene record for sight-line and contact tests, ported one to one from `src/solid-shape.js`
//! (which built it with three.js and three-mesh-bvh). A record's box (footprint x height) is mostly air for a stair, a
//! table, an arch or a bench: a sight line through the empty part of the box is not hidden. The shapes are what the
//! viewport draws: a sculpt's group (crate cc-shape, the flat display build, cutters applied), an imported model's
//! file as the page's loaders read it (cc-shape `model_import`) fitted the way `imported-mesh.jsx` fits it, and the round
//! primitives' geometries with `props.jsx`'s arguments (cc-view `three_geometry`). A cube is its box; so is a model
//! whose file is not registered here.
//!
//! A sight line passes what the viewport draws see-through (a glass part, a glass primitive, a model's transmissive or
//! mostly transparent mesh, while its tint and finish still show what is behind): it still counts for contact (depth,
//! top), never for hiding.
//!
//! The queries keep three-mesh-bvh's answers: `raycastFirst` (double sided, `Ray.intersectTriangle`, a hit counts when
//! its distance lies in [near, far]), `closestPointToPoint` (`Triangle.closestPointToPoint`, the nearest face; between
//! faces at the same distance the first one found), and `intersectsBox(box, boxToMesh)` (`OrientedBox` and its separating
//! axes against each triangle). The tree is built as `MeshBVH` builds it (the CENTER split) so the nearest of two faces
//! at the same distance is the one the JS finds first; its box tests are padded a little and only prune, so every
//! answer is the answer over all triangles, stored as Float32 as the JS stores them.
//!
//! Methods (crate cc-viewport routes them here through `page::call`; no viewport session is needed):
//! - `measure.solidModel` { id, type, bytes (base64) }: read a model file for `id`; `{ loaded, error? }`.
//!   { id, forget: true } forgets it (an evicted asset).
//! - `measure.solidOf` { record }: `{ solid }`, a handle, or `{ solid: null }` when the record's box is its shape.
//! - `measure.solidAsk` { solid, q, box, eye?, p?, region? } or { solid, asks: [...] }: `hits` (bool), `depth` (number or
//!   null), `top` (number or null); a list of answers for `asks`.

use cc_doc::json::Value;
use cc_doc::math;
use cc_shape::model_import::{self, Kind, Scene as ModelScene};
use cc_view::handles::three::Ray;
use cc_view::scene::three_geometry as tg;
use cc_view::scene::three_object::{apply_m4, color_style, compose, invert, linear_to_srgb, mul, M4, V3};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// The methods this module answers.
pub const METHODS: [&str; 3] = ["measure.solidModel", "measure.solidOf", "measure.solidAsk"];
/// The word every `solidOf` answer carries: the solid was made by the kernel.
pub const SIGN: &str = "kernel-solid-cc-measure";

/// A point this close (m) behind a surface still shows: a foot on a step, a hand on a table top.
const SURFACE_M: f64 = 0.02;
const SCULPT_CACHE: usize = 32;
const TOP_STEPS: usize = 20;
/// Handles kept (the oldest is dropped; the page asks again with the record).
const HANDLES: usize = 512;
const GREY_BOX: &str = "#c2c6c8";
const HALF: f64 = 0.5;
const AXES: [V3; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
const IDENTITY: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

// ------------------------------------------------------------------------------------------------ vectors

fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn add_scaled(a: V3, b: V3, s: f64) -> V3 {
	[a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
fn dist_sq(a: V3, b: V3) -> f64 {
	let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
	dx * dx + dy * dy + dz * dz
}
fn f32v(v: V3) -> V3 {
	[v[0] as f32 as f64, v[1] as f32 as f64, v[2] as f32 as f64]
}

/// `Triangle.getNormal(a, b, c)`.
fn tri_normal(a: V3, b: V3, c: V3) -> V3 {
	let t = cross(sub(c, b), sub(a, b));
	let l = dot(t, t);
	if l > 0.0 {
		let k = 1.0 / l.sqrt();
		[t[0] * k, t[1] * k, t[2] * k]
	} else {
		[0.0; 3]
	}
}

/// `Triangle.closestPointToPoint(p)` (three.js r187).
fn closest_on_triangle(p: V3, a: V3, b: V3, c: V3) -> V3 {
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
	if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 && d1 - d3 > 0.0 {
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

// ------------------------------------------------------------------------------------------------ separating axes

/// `SeparatingAxisBounds`: (min, max).
type Sab = (f64, f64);
fn sab_points(axis: V3, points: &[V3]) -> Sab {
	let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
	for p in points {
		let v = dot(axis, *p);
		min = if v < min { v } else { min };
		max = if v > max { v } else { max };
	}
	(min, max)
}
fn separated(a: Sab, b: Sab) -> bool {
	a.0 > b.1 || b.0 > a.1
}

/// three-mesh-bvh `OrientedBox` (min, max, matrix) after `update()`.
struct Obb {
	points: [V3; 8],
	axes: [V3; 3],
	bounds: [Sab; 3],
	aligned: [Sab; 3],
}

impl Obb {
	fn new(min: V3, max: V3, m: &M4) -> Obb {
		let mut points = [[0.0; 3]; 8];
		for x in 0..2 {
			for y in 0..2 {
				for z in 0..2 {
					let i = x | (y << 1) | (z << 2);
					let v = [if x == 1 { max[0] } else { min[0] }, if y == 1 { max[1] } else { min[1] }, if z == 1 { max[2] } else { min[2] }];
					points[i] = apply_m4(v, m);
				}
			}
		}
		let mut axes = [[0.0; 3]; 3];
		let mut bounds = [(0.0, 0.0); 3];
		for i in 0..3 {
			axes[i] = sub(points[0], points[1 << i]);
			bounds[i] = sab_points(axes[i], &points);
		}
		let field = |k: usize| {
			let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
			for p in &points {
				min = if p[k] < min { p[k] } else { min };
				max = if p[k] > max { p[k] } else { max };
			}
			(min, max)
		};
		let aligned = [field(0), field(1), field(2)];
		Obb { points, axes, bounds, aligned }
	}

	/// `OrientedBox.intersectsBox(box)` (an axis-aligned box): its world-aligned bounds, then its three edge axes.
	fn intersects_box(&self, lo: V3, hi: V3) -> bool {
		for k in 0..3 {
			if separated(self.aligned[k], (lo[k], hi[k])) {
				return false;
			}
		}
		for i in 0..3 {
			let axis = self.axes[i];
			let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
			for x in 0..2 {
				for y in 0..2 {
					for z in 0..2 {
						let (fx, fy, fz) = (x as f64, y as f64, z as f64);
						let p = [lo[0] * fx + hi[0] * (1.0 - fx), lo[1] * fy + hi[1] * (1.0 - fy), lo[2] * fz + hi[2] * (1.0 - fz)];
						let v = dot(axis, p);
						min = min.min(v);
						max = max.max(v);
					}
				}
			}
			if separated(self.bounds[i], (min, max)) {
				return false;
			}
		}
		true
	}

	/// `OrientedBox.intersectsTriangle(triangle)` (an `ExtendedTriangle` and its four axes).
	fn intersects_triangle(&self, t: &[V3; 3]) -> bool {
		let tri_axes = [tri_normal(t[0], t[1], t[2]), sub(t[0], t[1]), sub(t[1], t[2]), sub(t[2], t[0])];
		for i in 0..3 {
			if separated(self.bounds[i], sab_points(self.axes[i], t)) {
				return false;
			}
		}
		for axis in tri_axes.iter().take(3) {
			let own = sab_points(*axis, t);
			if separated(own, sab_points(*axis, &self.points)) {
				return false;
			}
		}
		for a in &self.axes {
			for b in &tri_axes {
				let axis = cross(*a, *b);
				if separated(sab_points(axis, t), sab_points(axis, &self.points)) {
					return false;
				}
			}
		}
		true
	}
}

// ------------------------------------------------------------------------------------------------ the triangle tree

/// three-mesh-bvh's `FLOAT32_EPSILON`.
const F32_EPS: f64 = 1.0 / 16_777_216.0;
/// `DEFAULT_OPTIONS`: the CENTER split, `targetLeafSize` 10, `maxDepth` 40.
const LEAF_SIZE: usize = 10;
const MAX_DEPTH: usize = 40;

/// A tree node: its bounds (min x y z, max x y z, Float32 as the packed buffer keeps them) and its range or children.
struct Node {
	bounds: [f64; 6],
	leaf: Option<(usize, usize)>,
	left: usize,
	right: usize,
}

/// The triangles of one shape (Float32 values) in three-mesh-bvh's order and its tree: built as `MeshBVH` builds it
/// (`buildTree`: the CENTER split of the centroids' longest axis, `partition` swapping triangles, Float32 bounds widened
/// by a float32 epsilon), one root per draw group, and walked as `shapecast` walks it, so a question meets the faces in
/// the JS's order (the nearest face between two at the same distance is the one the JS finds first).
pub struct Bvh {
	/// The triangles in their slots after the partitions.
	tris: Vec<[V3; 3]>,
	roots: Vec<Vec<Node>>,
}

fn f32r(x: f64) -> f64 {
	x as f32 as f64
}

impl Bvh {
	/// `new MeshBVH(geometry)` over the triangles in index order, with the geometry's draw groups as root ranges.
	fn new(tris: Vec<[V3; 3]>, groups: &[(usize, usize)]) -> Option<Bvh> {
		if tris.is_empty() {
			return None;
		}
		let n = tris.len();
		// computePrimitiveBounds: centre and widened half size per axis, in a Float32Array
		let mut prim: Vec<[f64; 6]> = tris
			.iter()
			.map(|t| {
				let mut out = [0.0; 6];
				for el in 0..3 {
					let (a, b, c) = (t[0][el], t[1][el], t[2][el]);
					let mut min = a;
					if b < min {
						min = b;
					}
					if c < min {
						min = c;
					}
					let mut max = a;
					if b > max {
						max = b;
					}
					if c > max {
						max = c;
					}
					let (l, r) = (f32r(min), f32r(max));
					let centre = (l + r) / 2.0;
					let half = (r - l) / 2.0;
					out[el * 2] = f32r(centre);
					out[el * 2 + 1] = f32r(half + (centre.abs() + half) * F32_EPS);
				}
				out
			})
			.collect();
		let mut slots: Vec<usize> = (0..n).collect();
		let mut roots = Vec::new();
		for (offset, count) in root_ranges(n, groups) {
			let mut nodes = Vec::new();
			build_node(&mut nodes, &mut prim, &mut slots, offset, count, 0);
			roots.push(nodes);
		}
		let tris = slots.iter().map(|&i| tris[i]).collect();
		Some(Bvh { tris, roots })
	}

	/// `raycastFirst(ray, DoubleSide, near, far) !== null`: a face crossed at a distance in [near, far].
	fn ray_hits(&self, ray: &Ray, near: f64, far: f64) -> bool {
		for nodes in &self.roots {
			let mut stack = vec![0usize];
			while let Some(i) = stack.pop() {
				let n = &nodes[i];
				if !ray_meets(&n.bounds, ray, near, far) {
					continue;
				}
				if let Some((offset, count)) = n.leaf {
					for t in &self.tris[offset..offset + count] {
						if let Some(point) = ray.intersect_triangle(t[0], t[1], t[2], false) {
							let distance = dist_sq(ray.origin, point).sqrt();
							if !(distance < near || distance > far) {
								return true;
							}
						}
					}
				} else {
					stack.push(n.left);
					stack.push(n.right);
				}
			}
		}
		false
	}

	/// `closestPointToPoint(q)`: the nearest point of any face and that face's slot.
	fn closest(&self, q: V3) -> Option<(V3, usize)> {
		let mut best = (f64::INFINITY, None);
		for nodes in &self.roots {
			if let Some((offset, count)) = nodes[0].leaf {
				self.closest_in(q, offset, count, &mut best);
			} else {
				self.closest_walk(nodes, 0, q, &mut best);
			}
		}
		best.1
	}

	fn closest_in(&self, q: V3, offset: usize, count: usize, best: &mut (f64, Option<(V3, usize)>)) {
		for (k, t) in self.tris[offset..offset + count].iter().enumerate() {
			let p = closest_on_triangle(q, t[0], t[1], t[2]);
			let d = dist_sq(q, p);
			if d < best.0 {
				*best = (d, Some((p, offset + k)));
			}
		}
	}

	/// `shapecastTraverse` with `boundsTraverseOrder` (the nearer child first) and `score < closest` as the bounds test.
	fn closest_walk(&self, nodes: &[Node], i: usize, q: V3, best: &mut (f64, Option<(V3, usize)>)) {
		let n = &nodes[i];
		let score = |b: &[f64; 6]| {
			let c = [b[0].max(q[0].min(b[3])), b[1].max(q[1].min(b[4])), b[2].max(q[2].min(b[5]))];
			dist_sq(c, q)
		};
		let (mut c1, mut c2) = (n.left, n.right);
		let (mut s1, mut s2) = (score(&nodes[c1].bounds), score(&nodes[c2].bounds));
		if s2 < s1 {
			std::mem::swap(&mut c1, &mut c2);
			std::mem::swap(&mut s1, &mut s2);
		}
		for (c, s) in [(c1, s1), (c2, s2)] {
			if !(s < best.0) {
				continue;
			}
			match nodes[c].leaf {
				Some((offset, count)) => self.closest_in(q, offset, count, best),
				None => self.closest_walk(nodes, c, q, best),
			}
		}
	}

	/// `intersectsBox(box, boxToMesh)`: the box's separating axes against the tree's boxes, then against each face.
	fn meets_box(&self, obb: &Obb) -> bool {
		for nodes in &self.roots {
			if let Some((offset, count)) = nodes[0].leaf {
				if self.tris[offset..offset + count].iter().any(|t| obb.intersects_triangle(t)) {
					return true;
				}
				continue;
			}
			let mut stack = vec![0usize];
			while let Some(i) = stack.pop() {
				let n = &nodes[i];
				for c in [n.right, n.left] {
					let child = &nodes[c];
					let b = &child.bounds;
					if !obb.intersects_box([b[0], b[1], b[2]], [b[3], b[4], b[5]]) {
						continue;
					}
					match child.leaf {
						Some((offset, count)) => {
							if self.tris[offset..offset + count].iter().any(|t| obb.intersects_triangle(t)) {
								return true;
							}
						}
						None => stack.push(c),
					}
				}
			}
		}
		false
	}
}

/// `getRootPrimitiveRanges(geometry)`: the whole when there are no groups, else the spans that some group covers.
fn root_ranges(n: usize, groups: &[(usize, usize)]) -> Vec<(usize, usize)> {
	if groups.is_empty() {
		return vec![(0, n)];
	}
	let mut events: Vec<(usize, bool)> = Vec::new();
	for &(offset, count) in groups {
		let end = (offset + count).min(n);
		if offset < n && end > offset {
			events.push((offset, true));
			events.push((end, false));
		}
	}
	events.sort_by_key(|e| e.0);
	let (mut active, mut last, mut out) = (0i64, None, Vec::new());
	for (pos, start) in events {
		if let Some(l) = last {
			if active != 0 && pos != l {
				out.push((l, pos - l));
			}
		}
		active += if start { 1 } else { -1 };
		last = Some(pos);
	}
	out
}

/// `getBounds`: the node's bounds and its centroids' bounds over a range, each stored as Float32.
fn bounds_of(prim: &[[f64; 6]], offset: usize, count: usize) -> ([f64; 6], [f64; 6]) {
	let (mut b, mut c) = ([f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY]);
	for p in &prim[offset..offset + count] {
		for k in 0..3 {
			let (centre, half) = (p[k * 2], p[k * 2 + 1]);
			let (l, r) = (centre - half, centre + half);
			if l < b[k] {
				b[k] = l;
			}
			if r > b[k + 3] {
				b[k + 3] = r;
			}
			if centre < c[k] {
				c[k] = centre;
			}
			if centre > c[k + 3] {
				c[k + 3] = centre;
			}
		}
	}
	(b.map(f32r), c.map(f32r))
}

/// `buildTree`'s `splitNode`.
fn build_node(nodes: &mut Vec<Node>, prim: &mut [[f64; 6]], slots: &mut [usize], offset: usize, count: usize, depth: usize) -> usize {
	let (bounds, centroid) = bounds_of(prim, offset, count);
	let at = nodes.len();
	nodes.push(Node { bounds, leaf: Some((offset, count)), left: 0, right: 0 });
	if count <= LEAF_SIZE || depth >= MAX_DEPTH {
		return at;
	}
	// getOptimalSplit, CENTER: the centroids' longest axis, at its middle
	let mut axis = None;
	let mut longest = f64::NEG_INFINITY;
	for i in 0..3 {
		let d = centroid[i + 3] - centroid[i];
		if d > longest {
			longest = d;
			axis = Some(i);
		}
	}
	let Some(axis) = axis else { return at };
	let pos = (centroid[axis] + centroid[axis + 3]) / 2.0;
	// partition
	let (mut left, mut right) = (offset as i64, (offset + count) as i64 - 1);
	let split = loop {
		while left <= right && prim[left as usize][axis * 2] < pos {
			left += 1;
		}
		while left <= right && prim[right as usize][axis * 2] >= pos {
			right -= 1;
		}
		if left < right {
			prim.swap(left as usize, right as usize);
			slots.swap(left as usize, right as usize);
			left += 1;
			right -= 1;
		} else {
			break left as usize;
		}
	};
	if split == offset || split == offset + count {
		return at;
	}
	let l = build_node(nodes, prim, slots, offset, split - offset, depth + 1);
	let r = build_node(nodes, prim, slots, split, count - (split - offset), depth + 1);
	nodes[at].leaf = None;
	nodes[at].left = l;
	nodes[at].right = r;
	at
}

/// The slab test of a box against the segment [near, far] of a ray, widened a little: it only prunes.
fn ray_meets(b: &[f64; 6], ray: &Ray, near: f64, far: f64) -> bool {
	let (mut t0, mut t1) = (near, far);
	for k in 0..3 {
		let pad = 1e-7 * (1.0 + b[k].abs().max(b[k + 3].abs()));
		let (lo, hi) = (b[k] - pad, b[k + 3] + pad);
		let (o, d) = (ray.origin[k], ray.direction[k]);
		if d == 0.0 {
			if !(o >= lo && o <= hi) {
				return false;
			}
			continue;
		}
		let (mut a, mut z) = ((lo - o) / d, (hi - o) / d);
		if a > z {
			std::mem::swap(&mut a, &mut z);
		}
		let slack = 1e-9 * (1.0 + a.abs().max(z.abs()));
		t0 = t0.max(a - slack);
		t1 = t1.min(z + slack);
		if t0 > t1 {
			return false;
		}
	}
	true
}

/// `{ full, opaque }`: every drawn face, and those that hide a sight line (None when every one is see-through).
pub struct Shape {
	full: Rc<Bvh>,
	opaque: Option<Rc<Bvh>>,
}

/// One drawn mesh's faces as `bvhOf` reads them: its positions, index, world matrix and instances.
struct Drawn<'a> {
	positions: &'a [V3],
	index: Option<&'a [u32]>,
	world: M4,
	/// An InstancedMesh's copies (`getMatrixAt(k)` for k < count); None for a plain mesh.
	instances: Option<Vec<M4>>,
	clear: bool,
}

/// `bvhOf(root, transform, opaque)`: every drawn triangle moved by `transform * matrixWorld (* instance)`, stored as Float32.
fn bvh_of(meshes: &[Drawn], transform: &M4, opaque: bool) -> Option<Bvh> {
	let mut out: Vec<V3> = Vec::new();
	for d in meshes {
		if opaque && d.clear {
			continue;
		}
		let n = d.index.map_or(d.positions.len(), <[u32]>::len);
		let copies: Vec<Option<&M4>> = match &d.instances {
			None => vec![None],
			Some(list) => list.iter().map(Some).collect(),
		};
		for inst in copies {
			let mut m = mul(transform, &d.world);
			if let Some(inst) = inst {
				m = mul(&m, inst);
			}
			for i in 0..n {
				let at = d.index.map_or(i, |x| x[i] as usize);
				let v = d.positions.get(at).copied().unwrap_or([f64::NAN; 3]);
				out.push(f32v(apply_m4(v, &m)));
			}
		}
	}
	let tris: Vec<[V3; 3]> = out.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
	Bvh::new(tris, &[])
}

fn shapes_of(meshes: &[Drawn], transform: &M4) -> Option<Rc<Shape>> {
	let full = Rc::new(bvh_of(meshes, transform, false)?);
	let clear = meshes.iter().any(|d| d.clear);
	let opaque = if clear { bvh_of(meshes, transform, true).map(Rc::new) } else { Some(full.clone()) };
	Some(Rc::new(Shape { full, opaque }))
}

// ------------------------------------------------------------------------------------------------ looks

/// JS `ToNumber` of a record field.
fn js_number(v: Option<&Value>) -> f64 {
	match v {
		Some(Value::Num(n)) => *n,
		Some(Value::Bool(b)) => {
			if *b {
				1.0
			} else {
				0.0
			}
		}
		Some(Value::Null) => 0.0,
		Some(Value::Str(s)) => {
			let t = s.trim();
			if t.is_empty() {
				0.0
			} else {
				t.parse::<f64>().unwrap_or(f64::NAN)
			}
		}
		_ => f64::NAN,
	}
}

/// `new Color(style)`: linear RGB; a style it cannot read leaves it white (the JS warns and keeps 1, 1, 1).
fn color_of(style: &str) -> [f64; 3] {
	color_style(style).unwrap_or([1.0, 1.0, 1.0])
}

/// The share of light a colour lets through as the picture shows it: its sRGB components weighted.
fn lightness(c: [f64; 3]) -> f64 {
	0.2126 * linear_to_srgb(c[0]) + 0.7152 * linear_to_srgb(c[1]) + 0.0722 * linear_to_srgb(c[2])
}
fn passes(transmission: f64, color: [f64; 3], roughness: f64) -> bool {
	transmission * lightness(color) >= HALF && roughness < HALF
}

/// `seeThroughLook({ material, finish, color }, over)`: only the glass preset lets light through (`MATERIAL_LOOKS`:
/// transmission 1, roughness 0.04, colour #f2f7f7). Err where the JS throws (a colour that is not text).
fn see_through_look(look: &Value, over: Option<&str>) -> Result<bool, String> {
	if look.get("material").and_then(Value::as_str) != Some("glass") {
		return Ok(false);
	}
	let color = look.get("color");
	let tint_style = match color {
		None | Some(Value::Null) => "#f2f7f7".to_string(),
		Some(Value::Str(s)) if s.is_empty() || s.to_lowercase() == GREY_BOX => "#f2f7f7".to_string(),
		Some(Value::Str(s)) => s.clone(),
		Some(Value::Bool(false)) => "#f2f7f7".to_string(),
		Some(Value::Num(n)) if *n == 0.0 || n.is_nan() => "#f2f7f7".to_string(),
		Some(_) => return Err("color.toLowerCase is not a function".into()),
	};
	let mut tint = color_of(&tint_style);
	if let Some(o) = over.filter(|o| !o.is_empty() && *o != GREY_BOX) {
		let m = color_of(o);
		tint = [tint[0] * m[0], tint[1] * m[1], tint[2] * m[2]];
	}
	let roughness = match look.get("finish").and_then(Value::as_str) {
		Some("matte") => 0.85,
		Some("satin") => 0.45,
		Some("gloss") => 0.12,
		_ => 0.04,
	};
	Ok(passes(1.0, tint, roughness))
}

/// `seeThroughMaterial(m)` of a loaded model's material.
fn see_through_material(m: &model_import::Material) -> bool {
	let transmission = m.transmission.unwrap_or(f64::NAN);
	(transmission > 0.0 && passes(transmission, m.color.unwrap_or([1.0, 1.0, 1.0]), m.roughness.unwrap_or(0.0))) || (m.transparent && m.opacity < HALF)
}

// ------------------------------------------------------------------------------------------------ sources

fn sculpt_shape(recipe: &Value, color: Option<&Value>) -> Option<Rc<Shape>> {
	let json = recipe.to_json();
	let over = match color {
		Some(Value::Str(s)) => Some(s.to_lowercase()),
		_ => None,
	};
	let key = format!("{}|{}", over.as_deref().filter(|o| *o != GREY_BOX).unwrap_or(""), json);
	if let Some(found) = STATE.with(|s| s.borrow().sculpts.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone())) {
		return found;
	}
	let built = build_sculpt(recipe, over.as_deref());
	STATE.with(|s| {
		let mut s = s.borrow_mut();
		s.sculpts.push((key, built.clone()));
		if s.sculpts.len() > SCULPT_CACHE {
			s.sculpts.remove(0);
		}
	});
	built
}

/// `buildSculptGroup(recipe, { materialFor })` (the flat build) and `shapes(group)`; None where the JS throws.
fn build_sculpt(recipe: &Value, over: Option<&str>) -> Option<Rc<Shape>> {
	let parts = cc_shape::recipe::expand_sculpt_parts(recipe);
	let steps = cc_shape::run::crate_steps();
	let mut warn = vec![];
	let meshes = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cc_shape::group::try_build_sculpt_group_flat_with(&parts, &steps, &mut warn))) {
		Ok(Ok(m)) => m,
		_ => return None,
	};
	// the first drawn part of each id, as buildSculptGroup reads them
	let part_of = |id: &str| {
		parts.iter().find(|p| {
			let op = p.get("op");
			let is_op = !matches!(op, None | Some(Value::Null) | Some(Value::Bool(false))) && !matches!(op, Some(Value::Str(s)) if s.is_empty()) && !matches!(op, Some(Value::Num(n)) if *n == 0.0 || n.is_nan());
			!is_op && p.get("id").and_then(Value::as_str).unwrap_or("") == id
		})
	};
	let mut positions: Vec<Option<Vec<V3>>> = Vec::new();
	let mut meta = Vec::new();
	for m in &meshes {
		let part = part_of(&m.name)?;
		let clear = see_through_look(part, over).ok()?;
		positions.push(m.geometry.attribute("position").map(|a| (0..a.count()).map(|i| [a.array[i * 3] as f64, a.array[i * 3 + 1] as f64, a.array[i * 3 + 2] as f64]).collect()));
		// the group sits at the origin: matrixWorld = I * compose(position, quaternion, scale)
		let world = mul(&IDENTITY, &compose(m.position, m.quaternion, m.scale));
		let instances = match (m.instanced, &m.instances) {
			(true, Some(i)) => Some(
				(0..i.count)
					.map(|k| {
						let mut e = [0.0; 16];
						for (j, x) in e.iter_mut().enumerate() {
							*x = i.matrix.get(k * 16 + j).copied().unwrap_or(0.0) as f64;
						}
						e
					})
					.collect(),
			),
			(true, None) => Some(Vec::new()),
			_ => None,
		};
		meta.push((world, instances, clear));
	}
	let drawn: Vec<Drawn> = meshes
		.iter()
		.zip(positions.iter())
		.zip(meta)
		.filter_map(|((m, pos), (world, instances, clear))| pos.as_ref().map(|pos| Drawn { positions: pos, index: m.geometry.index.as_deref(), world, instances, clear }))
		.collect();
	shapes_of(&drawn, &IDENTITY)
}

/// The round primitives (props.jsx Primitive): the same geometries and lifts.
fn primitive_shape(renderer: &str) -> Option<Rc<Shape>> {
	if let Some(found) = STATE.with(|s| s.borrow().primitives.get(renderer).cloned()) {
		return found;
	}
	let g = match renderer {
		"sphere" => tg::sphere_geometry(0.5, 28, 18).translate(0.0, 0.5, 0.0),
		"capsule" => tg::capsule_geometry(0.35, 0.7, 6, 18).translate(0.0, 0.7, 0.0),
		"cylinder" => tg::cylinder_geometry(0.5, 0.5, 1.0, 26, "CylinderGeometry").translate(0.0, 0.5, 0.0),
		"cone" => tg::cone_geometry(0.5, 1.0, 26).translate(0.0, 0.5, 0.0),
		_ => return None,
	};
	let p: Vec<V3> = g.position.iter().map(|v| [v[0] as f64, v[1] as f64, v[2] as f64]).collect();
	let n = g.index.as_ref().map_or(p.len(), Vec::len);
	let tris: Vec<[V3; 3]> = (0..n / 3)
		.map(|t| {
			let at = |k: usize| {
				let i = g.index.as_ref().map_or(t * 3 + k, |x| x[t * 3 + k] as usize);
				p.get(i).copied().unwrap_or([f64::NAN; 3])
			};
			[at(0), at(1), at(2)]
		})
		.collect();
	let groups: Vec<(usize, usize)> = g.groups.iter().map(|&(start, count, _)| (start as usize / 3, count as usize / 3)).collect();
	let shape = Bvh::new(tris, &groups).map(|b| {
		let full = Rc::new(b);
		Rc::new(Shape { opaque: Some(full.clone()), full })
	});
	STATE.with(|s| s.borrow_mut().primitives.insert(renderer.to_string(), shape.clone()));
	shape
}

/// `modelBvh(scene, height)`: scaled about the file root so the box is `height` tall, then stood on y = 0.
fn model_shape(model: &Model, height: f64) -> Option<Rc<Shape>> {
	let key = height.to_bits();
	if let Some(found) = model.by_height.borrow().get(&key) {
		return found.clone();
	}
	let scene = &model.scene;
	let (lo, hi) = scene.world_box();
	let size = sub(hi, lo);
	let root = scene.root_position;
	let k = if height.is_finite() && height > 0.0 && size[1] > 1e-8 { height / size[1] } else { 1.0 };
	let floor = root[1] + k * (lo[1] - root[1]);
	let t = |x: f64, y: f64, z: f64| [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0];
	let s = [k, 0.0, 0.0, 0.0, 0.0, k, 0.0, 0.0, 0.0, 0.0, k, 0.0, 0.0, 0.0, 0.0, 1.0];
	let fit = mul(&mul(&t(root[0], root[1] - floor, root[2]), &s), &t(-root[0], -root[1], -root[2]));
	let shape = if lo[1].is_finite() {
		let drawn: Vec<Drawn> = scene
			.objects
			.iter()
			.filter(|o| o.kind == Kind::Mesh && !o.positions.is_empty())
			.map(|o| Drawn { positions: &o.positions, index: o.index.as_deref(), world: o.world, instances: o.instances.clone(), clear: !o.materials.is_empty() && o.materials.iter().all(see_through_material) })
			.collect();
		shapes_of(&drawn, &fit)
	} else {
		None
	};
	model.by_height.borrow_mut().insert(key, shape.clone());
	shape
}

// ------------------------------------------------------------------------------------------------ the solid

/// What a record's shape is built from.
enum Source {
	Sculpt(Value, Option<Value>),
	Model(Rc<Model>, f64),
	Primitive(String),
}

/// A loaded model file and its fitted shapes by height.
pub struct Model {
	scene: ModelScene,
	generation: u64,
	by_height: RefCell<HashMap<u64, Option<Rc<Shape>>>>,
}

/// `solidOf(record)`'s answer: the shape is built on the first question.
pub struct Solid {
	size: V3,
	clear_look: bool,
	clay: bool,
	source: Option<Source>,
	shape: RefCell<Option<Option<Rc<Shape>>>>,
}

#[derive(Default)]
struct State {
	models: HashMap<String, Rc<Model>>,
	generation: u64,
	sculpts: Vec<(String, Option<Rc<Shape>>)>,
	primitives: HashMap<String, Option<Rc<Shape>>>,
	handles: Vec<(u32, String, Rc<Solid>)>,
	next: u32,
}

thread_local! {
	static STATE: RefCell<State> = RefCell::new(State::default());
}

/// The renderers that draw a look preset (material-presets.js `LOOK_RENDERERS`).
const LOOK_RENDERERS: [&str; 6] = ["cube", "sphere", "capsule", "cylinder", "cone", "plane"];

/// JS truthiness of `record.recipe?.parts`.
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

impl Solid {
	/// `solidOf(record)`: None when the record's box is its shape. Err where the JS throws.
	pub fn of(record: &Value) -> Result<Option<Solid>, String> {
		if !matches!(record, Value::Obj(_)) {
			return Ok(None);
		}
		let size = [js_number(record.path(&["footprint", "width"])), js_number(record.get("height")), js_number(record.path(&["footprint", "depth"]))];
		if !size.iter().all(|v| *v > 0.0) {
			return Ok(None);
		}
		let renderer = record.get("renderer").and_then(Value::as_str).unwrap_or("");
		let clear_look = LOOK_RENDERERS.contains(&renderer) && see_through_look(record, None)?;
		let clay = renderer == "mesh" && record.get("clay") == Some(&Value::Bool(true));
		let source = if renderer == "sculpt" && truthy(record.path(&["recipe", "parts"])) {
			Some(Source::Sculpt(record.get("recipe").cloned().unwrap_or(Value::Null), record.get("color").cloned()))
		} else if renderer == "mesh" {
			let id = record.get("assetId").and_then(Value::as_str).unwrap_or("");
			STATE.with(|s| s.borrow().models.get(id).cloned()).map(|m| Source::Model(m, js_number(record.get("height"))))
		} else if matches!(renderer, "sphere" | "capsule" | "cylinder" | "cone") {
			Some(Source::Primitive(renderer.to_string()))
		} else {
			None
		};
		if source.is_none() && !clear_look {
			return Ok(None);
		}
		Ok(Some(Solid { size, clear_look, clay, source, shape: RefCell::new(None) }))
	}

	fn built(&self) -> Option<Rc<Shape>> {
		if let Some(s) = self.shape.borrow().as_ref() {
			return s.clone();
		}
		let shape = match &self.source {
			None => None,
			Some(Source::Sculpt(recipe, color)) => sculpt_shape(recipe, color.as_ref()),
			Some(Source::Model(model, height)) => model_shape(model, *height),
			Some(Source::Primitive(r)) => primitive_shape(r),
		};
		*self.shape.borrow_mut() = Some(shape.clone());
		shape
	}

	fn scale_of(&self, b: &Placed) -> V3 {
		[(2.0 * b.half[0]) / self.size[0], (2.0 * b.half[1]) / self.size[1], (2.0 * b.half[2]) / self.size[2]]
	}

	/// `hits(box, eye, p)`: the segment eye -> p crosses the drawn surface (short of the last 0.02 m).
	pub fn hits(&self, b: &Placed, eye: V3, p: V3) -> bool {
		if self.source.is_none() {
			return false;
		}
		if self.clear_look {
			return false;
		}
		let Some(shape) = self.built() else { return true };
		let bvh = if self.clay { Some(shape.full.clone()) } else { shape.opaque.clone() };
		let scale = self.scale_of(b);
		let a = b.local(scale, eye);
		let q = b.local(scale, p);
		let along = sub(q, a);
		let length = dot(along, along).sqrt();
		let span = math::hypot3(p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]);
		let Some(bvh) = bvh else { return false };
		if !(length > 0.0) || span <= SURFACE_M {
			return false;
		}
		let k = 1.0 / length;
		let ray = Ray { origin: a, direction: [along[0] * k, along[1] * k, along[2] * k] };
		bvh.ray_hits(&ray, 0.0, length * (1.0 - SURFACE_M / span))
	}

	/// `depth(box, p)`: how far p lies inside the drawn solid (0 outside); None when the shape cannot be built.
	pub fn depth(&self, b: &Placed, p: V3) -> Option<f64> {
		if self.source.is_none() {
			return None;
		}
		let shape = self.built()?;
		let bvh = &shape.full;
		let scale = self.scale_of(b);
		let q = b.local(scale, p);
		let Some((point, face)) = bvh.closest(q) else { return Some(0.0) };
		let [x, y, z] = bvh.tris[face];
		if dot(sub(q, point), tri_normal(x, y, z)) >= 0.0 {
			return Some(0.0);
		}
		// behind the nearest face, and walled in on every side: under an open-bottomed lathe base is outside
		if AXES.iter().any(|axis| !bvh.ray_hits(&Ray { origin: q, direction: *axis }, 0.0, f64::INFINITY)) {
			return Some(0.0);
		}
		let c = b.world(scale, point);
		Some(math::hypot3(p[0] - c[0], p[1] - c[1], p[2] - c[2]))
	}

	/// `top(box, region)`: the highest world height at which the drawn surface reaches into region; None when it does
	/// not reach in or the shape cannot be built.
	pub fn top(&self, b: &Placed, min: V3, max: V3) -> Option<f64> {
		if self.source.is_none() {
			return None;
		}
		let shape = self.built()?;
		let bvh = &shape.full;
		let scale = self.scale_of(b);
		// Matrix4.set (rows) then invert
		let mut e = [0.0; 16];
		for i in 0..3 {
			e[i] = b.r[i][0] * scale[0];
			e[4 + i] = b.r[i][1] * scale[1];
			e[8 + i] = b.r[i][2] * scale[2];
			e[12 + i] = b.pos[i];
		}
		e[15] = 1.0;
		let m = invert(&e);
		let meets = |lo: f64| bvh.meets_box(&Obb::new([min[0], lo, min[2]], [max[0], max[1], max[2]], &m));
		if !meets(min[1]) {
			return None;
		}
		let (mut lo, mut hi) = (min[1], max[1]);
		for _ in 0..TOP_STEPS {
			let mid = (lo + hi) / 2.0;
			if meets(mid) {
				lo = mid;
			} else {
				hi = mid;
			}
		}
		Some(lo)
	}
}

/// A motion box (`{ pos: base centre, R: rows of the turn, half }`, motion3/scene.js).
pub struct Placed {
	pos: V3,
	r: [V3; 3],
	half: V3,
}

impl Placed {
	/// A motion box from its base centre, rows of the turn and half sizes (lane facts: page_facts.rs).
	pub fn new(pos: V3, r: [V3; 3], half: V3) -> Placed {
		Placed { pos, r, half }
	}
	pub fn of(v: Option<&Value>) -> Result<Placed, String> {
		let v = v.filter(|v| matches!(v, Value::Obj(_))).ok_or("Cannot read properties of undefined (reading 'half')")?;
		let row = |x: Option<&Value>| -> V3 {
			let a = x.and_then(Value::as_arr).unwrap_or(&[]);
			[js_number(a.first()), js_number(a.get(1)), js_number(a.get(2))]
		};
		let rr = v.get("R").and_then(Value::as_arr).unwrap_or(&[]);
		Ok(Placed { pos: row(v.get("pos")), r: [row(rr.first()), row(rr.get(1)), row(rr.get(2))], half: row(v.get("half")) })
	}
	fn local(&self, scale: V3, q: V3) -> V3 {
		let mut out = [0.0; 3];
		for (i, o) in out.iter_mut().enumerate() {
			*o = (self.r[0][i] * (q[0] - self.pos[0]) + self.r[1][i] * (q[1] - self.pos[1]) + self.r[2][i] * (q[2] - self.pos[2])) / scale[i];
		}
		out
	}
	fn world(&self, scale: V3, l: V3) -> V3 {
		let mut out = [0.0; 3];
		for (i, o) in out.iter_mut().enumerate() {
			*o = self.pos[i] + self.r[i][0] * l[0] * scale[0] + self.r[i][1] * l[1] * scale[1] + self.r[i][2] * l[2] * scale[2];
		}
		out
	}
}

fn point(v: Option<&Value>) -> V3 {
	let a = v.and_then(Value::as_arr).unwrap_or(&[]);
	[js_number(a.first()), js_number(a.get(1)), js_number(a.get(2))]
}

fn num_value(x: Option<f64>) -> Value {
	match x {
		Some(n) if n.is_finite() => Value::Num(n),
		_ => Value::Null,
	}
}

/// One question to a solid.
pub fn ask(solid: &Solid, q: &Value) -> Result<Value, String> {
	let b = Placed::of(q.get("box"))?;
	match q.get("q").and_then(Value::as_str).unwrap_or("") {
		"hits" => Ok(Value::Bool(solid.hits(&b, point(q.get("eye")), point(q.get("p"))))),
		"depth" => Ok(num_value(solid.depth(&b, point(q.get("p"))))),
		"top" => Ok(num_value(solid.top(&b, point(q.path(&["region", "min"])), point(q.path(&["region", "max"]))))),
		other => Err(format!("\"{other}\" is not a solid question (hits, depth, top)")),
	}
}

/// Reads a model file for `id` (`loadMeshScene`'s parse); the solids made after it use it.
pub fn register_model(id: &str, kind: &str, bytes: &[u8]) -> Result<(), String> {
	let scene = model_import::load(kind, bytes);
	STATE.with(|s| {
		let mut s = s.borrow_mut();
		s.generation += 1;
		let generation = s.generation;
		match scene {
			Ok(scene) => {
				s.models.insert(id.to_string(), Rc::new(Model { scene, generation, by_height: RefCell::new(HashMap::new()) }));
				Ok(())
			}
			Err(e) => {
				s.models.remove(id);
				Err(e)
			}
		}
	})
}

/// Forgets a model (`evictMeshScene`): the record's box stands in again.
pub fn forget_model(id: &str) {
	STATE.with(|s| {
		let mut s = s.borrow_mut();
		s.models.remove(id);
		s.generation += 1;
	});
}

/// The key a record's solid is shared by: the fields the shape reads, and the model's load when it has one.
fn record_key(record: &Value) -> String {
	let pick = |k: &str| record.get(k).cloned().unwrap_or(Value::Null);
	let generation = match (record.get("renderer").and_then(Value::as_str), record.get("assetId").and_then(Value::as_str)) {
		(Some("mesh"), Some(id)) => STATE.with(|s| s.borrow().models.get(id).map_or(0, |m| m.generation)),
		_ => 0,
	};
	Value::Arr(vec![pick("renderer"), pick("recipe"), pick("color"), pick("footprint"), pick("height"), pick("material"), pick("finish"), pick("clay"), pick("assetId"), Value::Num(generation as f64)]).to_json()
}

/// The solid of a record by handle (made once per record content); None when its box is its shape.
fn solid_handle(record: &Value) -> Result<Option<u32>, String> {
	let key = record_key(record);
	if let Some(h) = STATE.with(|s| s.borrow().handles.iter().find(|(_, k, _)| *k == key).map(|(h, _, _)| *h)) {
		return Ok(Some(h));
	}
	let Some(solid) = Solid::of(record)? else { return Ok(None) };
	Ok(Some(STATE.with(|s| {
		let mut s = s.borrow_mut();
		s.next = s.next.wrapping_add(1).max(1);
		let h = s.next;
		s.handles.push((h, key, Rc::new(solid)));
		if s.handles.len() > HANDLES {
			s.handles.remove(0);
		}
		h
	})))
}

/// One request: `method` and its `params`, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"measure.solidModel" => {
			let id = params.get("id").and_then(Value::as_str).ok_or("needs \"id\"")?;
			if params.get("forget") == Some(&Value::Bool(true)) {
				forget_model(id);
				return Ok(Value::obj(vec![("loaded", Value::Bool(false))]));
			}
			let kind = params.get("type").and_then(Value::as_str).unwrap_or("");
			let bytes = model_import::base64(params.get("bytes").and_then(Value::as_str).unwrap_or("")).ok_or("the bytes are not base64")?;
			Ok(match register_model(id, kind, &bytes) {
				Ok(()) => Value::obj(vec![("loaded", Value::Bool(true))]),
				Err(e) => Value::obj(vec![("loaded", Value::Bool(false)), ("error", Value::Str(e))]),
			})
		}
		"measure.solidOf" => {
			let record = params.get("record").cloned().unwrap_or(Value::Null);
			let handle = solid_handle(&record)?;
			Ok(Value::obj(vec![("solid", handle.map_or(Value::Null, |h| Value::Num(h as f64))), ("sign", Value::str(SIGN))]))
		}
		"measure.solidAsk" => {
			let h = params.get("solid").and_then(Value::as_f64).ok_or("needs \"solid\" (measure.solidOf)")? as u32;
			let solid = STATE.with(|s| s.borrow().handles.iter().find(|(k, _, _)| *k == h).map(|(_, _, v)| v.clone())).ok_or_else(|| format!("no solid {h} is kept"))?;
			if let Some(asks) = params.get("asks").and_then(Value::as_arr) {
				return asks.iter().map(|q| ask(&solid, q)).collect::<Result<Vec<_>, _>>().map(Value::Arr);
			}
			ask(&solid, params)
		}
		other => Err(format!("\"{other}\" is not a solid method")),
	}
}
