//! `src/sculpt-detail.js` (207 lines). Lane shapes-surface.
//! Surface detail: welded, subdivided, pushed out along the normals by seeded billowed fBm (noise.rs).

use crate::buffer::{Attribute, Geometry};
use crate::noise::{fbm3, is_mirror_copy, part_seed, SeededRandom};
use crate::scatter::{js_max, js_min, part_id, part_size, seed_of};
use crate::surface_fields::DETAIL_RELIEF;
use crate::Json;

/// A detailed part stops splitting edges past this many triangles.
const MAX_TRIANGLES: usize = 40000;
/// Edges are split until a bump spans about this many of them.
const EDGES_PER_BUMP: f64 = 5.0;

/// `Math.cos((65 * Math.PI) / 180)`.
fn crease_cos() -> f64 {
	cc_doc::math::cos((65.0 * std::f64::consts::PI) / 180.0)
}

/// `Math.hypot` as the JS engine computes it: NaN or infinity first, then the terms scaled by the largest and
/// summed with compensation.
pub(crate) fn js_hypot(v: &[f64]) -> f64 {
	let mut max = 0.0f64;
	let mut one_nan = false;
	for &x in v {
		let a = x.abs();
		if x.is_nan() {
			one_nan = true;
		} else if a > max {
			max = a;
		}
	}
	if max == f64::INFINITY {
		return f64::INFINITY;
	}
	if one_nan {
		return f64::NAN;
	}
	if max == 0.0 {
		return 0.0;
	}
	let (mut sum, mut compensation) = (0.0f64, 0.0f64);
	for &x in v {
		let n = x.abs() / max;
		let summand = n * n - compensation;
		let preliminary = sum + summand;
		compensation = (preliminary - sum) - summand;
		sum = preliminary;
	}
	sum.sqrt() * max
}

/// `Math.round`: the nearest integer, a half going up.
fn js_round(x: f64) -> f64 {
	if !x.is_finite() {
		return x;
	}
	let down = x.floor();
	if x - down >= 0.5 {
		down + 1.0
	} else {
		down
	}
}

/// JS `ToInt32`.
fn to_int32(x: f64) -> i32 {
	crate::noise::to_int32(x)
}

/// Vertex → id shared by every vertex at the same position (within `eps`), via an open-addressed table on the
/// quantized position.
fn weld(position: &[f64], eps: f64) -> (Vec<i32>, usize) {
	let count = position.len() / 3;
	let mut ids = vec![0i32; count];
	let mut size: usize = 1;
	while size < count * 2 {
		size <<= 1;
	}
	let mut table = vec![-1i32; size];
	let mut keys = vec![0i32; count * 3];
	let mut unique = 0usize;
	for i in 0..count {
		let (qx, qy, qz) = (js_round(position[3 * i] / eps), js_round(position[3 * i + 1] / eps), js_round(position[3 * i + 2] / eps));
		let h = to_int32(qx).wrapping_mul(73856093) ^ to_int32(qy).wrapping_mul(19349663) ^ to_int32(qz).wrapping_mul(83492791);
		let mut slot = (h & (size as i32 - 1)) as usize;
		loop {
			let id = table[slot];
			if id < 0 {
				table[slot] = unique as i32;
				keys[3 * unique] = to_int32(qx);
				keys[3 * unique + 1] = to_int32(qy);
				keys[3 * unique + 2] = to_int32(qz);
				ids[i] = unique as i32;
				unique += 1;
				break;
			}
			let id = id as usize;
			if keys[3 * id] as f64 == qx && keys[3 * id + 1] as f64 == qy && keys[3 * id + 2] as f64 == qz {
				ids[i] = id as i32;
				break;
			}
			slot = (slot + 1) & (size - 1);
		}
	}
	(ids, unique)
}

/// Local corners per split mask (bit 0 = edge ab, 1 = bc, 2 = ca); 3, 4, 5 are the midpoints of ab, bc, ca.
const PATTERNS: [&[usize]; 8] = [
	&[0, 1, 2],
	&[0, 3, 2, 3, 1, 2],
	&[1, 4, 0, 4, 2, 0],
	&[3, 1, 4, 0, 3, 4, 0, 4, 2],
	&[2, 5, 1, 5, 0, 1],
	&[5, 0, 3, 2, 5, 3, 2, 3, 1],
	&[4, 2, 5, 1, 4, 5, 1, 5, 0],
	&[0, 3, 5, 3, 1, 4, 5, 4, 2, 3, 4, 5],
];

/// One attribute while the detail runs: name, item size, values in float64.
struct Work {
	name: String,
	size: usize,
	array: Vec<f64>,
}

/// Non-indexed attributes ([position, ...others]) with every edge longer than `max_edge` halved, pass by pass,
/// within MAX_TRIANGLES.
fn subdivide(mut attributes: Vec<Work>, max_edge: f64) -> Vec<Work> {
	let limit = max_edge * max_edge;
	for _pass in 0..10 {
		let position = &attributes[0].array;
		let triangles = position.len() / 9;
		let mut masks = vec![0u8; triangles];
		let mut next = 0;
		for t in 0..triangles {
			for e in 0..3 {
				let (a, b) = (9 * t + 3 * e, 9 * t + 3 * ((e + 1) % 3));
				let (dx, dy, dz) = (position[a] - position[b], position[a + 1] - position[b + 1], position[a + 2] - position[b + 2]);
				if dx * dx + dy * dy + dz * dz > limit {
					masks[t] |= 1 << e;
				}
			}
			next += PATTERNS[masks[t] as usize].len() / 3;
		}
		if next == triangles || next > MAX_TRIANGLES {
			break;
		}
		attributes = attributes
			.into_iter()
			.map(|Work { name, size, array }| {
				let mut out = vec![0f64; next * 3 * size];
				let mut o = 0;
				for t in 0..triangles {
					let base = 3 * t * size;
					for &corner in PATTERNS[masks[t] as usize] {
						let a = if corner < 3 { corner } else { corner - 3 };
						let b = if corner < 3 { corner } else { (corner - 2) % 3 };
						for k in 0..size {
							out[o] = (array[base + a * size + k] + array[base + b * size + k]) / 2.0;
							o += 1;
						}
					}
				}
				Work { name, size, array: out }
			})
			.collect();
	}
	attributes
}

/// Area-weighted (unnormalized) normal of every triangle.
fn face_normals(position: &[f64]) -> Vec<f64> {
	let mut normals = vec![0f64; position.len() / 3];
	let mut f = 0;
	while f + 8 < position.len() {
		let (ax, ay, az) = (position[f + 3] - position[f], position[f + 4] - position[f + 1], position[f + 5] - position[f + 2]);
		let (bx, by, bz) = (position[f + 6] - position[f], position[f + 7] - position[f + 1], position[f + 8] - position[f + 2]);
		normals[f / 3] = ay * bz - az * by;
		normals[f / 3 + 1] = az * bx - ax * bz;
		normals[f / 3 + 2] = ax * by - ay * bx;
		f += 9;
	}
	normals
}

/// Per-vertex normals: the faces around the welded vertex that meet the vertex's own face within the crease angle,
/// area-weighted.
fn creased_normals(position: &[f64], ids: &[i32], count: usize) -> Vec<f32> {
	let faces = face_normals(position);
	let unit: Vec<f64> = (0..faces.len())
		.map(|i| {
			let f = i - (i % 3);
			let h = js_hypot(&[faces[f], faces[f + 1], faces[f + 2]]);
			faces[i] / if h == 0.0 || h.is_nan() { 1.0 } else { h }
		})
		.collect();
	let mut start = vec![0i32; count + 1];
	for &id in ids {
		start[id as usize + 1] += 1;
	}
	for id in 0..count {
		start[id + 1] += start[id];
	}
	let mut fill: Vec<i32> = start[..count].to_vec();
	let mut around = vec![0i32; ids.len()];
	for (v, &id) in ids.iter().enumerate() {
		around[fill[id as usize] as usize] = (v / 3) as i32;
		fill[id as usize] += 1;
	}
	let crease = crease_cos();
	let mut normals = vec![0f32; position.len()];
	for v in 0..ids.len() {
		let own = 3 * (v / 3);
		let flat = unit[own] == 0.0 && unit[own + 1] == 0.0 && unit[own + 2] == 0.0;
		let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
		let id = ids[v] as usize;
		for k in start[id]..start[id + 1] {
			let g = 3 * around[k as usize] as usize;
			if !flat && unit[g] * unit[own] + unit[g + 1] * unit[own + 1] + unit[g + 2] * unit[own + 2] < crease {
				continue;
			}
			x += faces[g];
			y += faces[g + 1];
			z += faces[g + 2];
		}
		let length = js_hypot(&[x, y, z]);
		if length > 0.0 {
			normals[3 * v] = (x / length) as f32;
			normals[3 * v + 1] = (y / length) as f32;
			normals[3 * v + 2] = (z / length) as f32;
		} else {
			normals[3 * v + 1] = 1.0;
		}
	}
	normals
}

/// `applySculptDetail(geometry, part)`: the geometry untouched without detail, else the detailed non-indexed
/// geometry with creased normals. Shared boundary: `part_geometry::sculpt_part_geometry` (lane shapes-solids).
pub fn apply_sculpt_detail(mut geometry: Geometry, part: &Json) -> Geometry {
	let amount = part.path(&["detail", "amount"]).and_then(Json::as_f64).unwrap_or(0.0);
	if !(amount > 0.0) {
		return geometry;
	}
	let detail_scale = part.path(&["detail", "scale"]).and_then(Json::as_f64).unwrap_or(f64::NAN);
	let size = part_size(part);
	let half = size.map(|v| v / 2.0);
	let longest = js_max(&size);
	let relief = amount * DETAIL_RELIEF * js_min(&half);
	let s = half.map(|h| (h - relief) / h);
	geometry.scale(s[0], s[1], s[2]);
	let source = if geometry.index.is_some() { geometry.to_non_indexed() } else { geometry };
	let mut attributes: Vec<Work> = Vec::new();
	if let Some(p) = source.attribute("position") {
		attributes.push(Work { name: "position".into(), size: p.size, array: p.array.iter().map(|&x| x as f64).collect() });
	}
	for (name, a) in &source.attributes {
		if name != "position" && name != "normal" {
			attributes.push(Work { name: name.clone(), size: a.size, array: a.array.iter().map(|&x| x as f64).collect() });
		}
	}
	// Snap every vertex onto its welded twin so split decisions and midpoints match bit for bit.
	let eps = longest * 1e-5;
	let (ids, count) = weld(&attributes[0].array, eps);
	let mut first = vec![-1i64; count];
	for (v, &id) in ids.iter().enumerate() {
		let id = id as usize;
		if first[id] < 0 {
			first[id] = v as i64;
		} else {
			let f = first[id] as usize;
			for k in 0..3 {
				attributes[0].array[3 * v + k] = attributes[0].array[3 * f + k];
			}
		}
	}
	let mut attributes = subdivide(attributes, longest / detail_scale / EDGES_PER_BUMP);
	let (ids, count) = weld(&attributes[0].array, eps);
	let position = &mut attributes[0].array;
	let faces = face_normals(position);
	let mut normal = vec![0f64; count * 3];
	for (v, &id) in ids.iter().enumerate() {
		let f = 3 * (v / 3);
		for k in 0..3 {
			normal[3 * id as usize + k] += faces[f + k];
		}
	}
	// Noise per welded vertex. A mirrored copy reads it at −x, so it lumps as its source's reflection.
	let seed = part_seed(part_id(part), &seed_of(part.path(&["detail", "seed"])), 0.0) as f64;
	let mut random = SeededRandom::new(seed);
	let offset = [random.next() * 64.0, random.next() * 64.0, random.next() * 64.0];
	let frequency = detail_scale / longest;
	let flip = if is_mirror_copy(part_id(part)) { -1.0 } else { 1.0 };
	let mut lift = vec![f64::NAN; count];
	for (v, &id) in ids.iter().enumerate() {
		let id = id as usize;
		if lift[id].is_nan() {
			lift[id] = fbm3(flip * position[3 * v] * frequency + offset[0], position[3 * v + 1] * frequency + offset[1], position[3 * v + 2] * frequency + offset[2], seed).abs();
		}
	}
	let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
	for &value in &lift {
		low = js_min(&[low, value]);
		high = js_max(&[high, value]);
	}
	// Rescaled to 0..1, so the highest lump reaches the declared size and the deepest stays on the shrunk base.
	let span = {
		let s = high - low;
		if s == 0.0 || s.is_nan() {
			1.0
		} else {
			s
		}
	};
	for (v, &id) in ids.iter().enumerate() {
		let n = 3 * id as usize;
		let length = js_hypot(&[normal[n], normal[n + 1], normal[n + 2]]);
		if !(length > 0.0) {
			continue;
		}
		let push = (relief * (lift[id as usize] - low)) / span / length;
		for k in 0..3 {
			position[3 * v + k] += normal[n + k] * push;
		}
	}
	let normals = creased_normals(position, &ids, count);
	let mut detailed = Geometry::new();
	for Work { name, size, array } in &attributes {
		detailed.set_attribute(name, Attribute::new(*size, array.iter().map(|&x| x as f32).collect()));
	}
	detailed.set_attribute("normal", Attribute::new(3, normals));
	detailed
}
