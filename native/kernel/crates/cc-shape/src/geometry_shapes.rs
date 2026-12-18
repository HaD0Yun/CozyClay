//! `src/sculpt-geometry-shapes.js` (250 lines). Lane shapes-solids.
//! lathe, tube and extrude geometry (the `Pieces` builder: welded normals per piece, uv in metres).

use std::collections::HashMap;

use crate::buffer::{Attribute, Geometry};
use crate::three_sphere::f32_attribute;
use crate::Json;
use cc_doc::math::{atan2, cos, sin, PI};

const AROUND: usize = 48;
const TUBE_SIDES: usize = 20;
const CAP_ROWS: usize = 6;
const BEVEL_ROWS: usize = 4;
/// An outline corner that turns more than this keeps a hard edge on the side wall.
const CREASE: f64 = (35.0 * PI) / 180.0;

/// `Math.hypot` as the JS engine computes it (the largest term scaled out, the squares summed with compensation),
/// as `cc-motion`'s `math::hypot`.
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
	let mut sum = 0.0f64;
	let mut compensation = 0.0f64;
	for &x in v {
		let n = x.abs() / max;
		let summand = n * n - compensation;
		let preliminary = sum + summand;
		compensation = (preliminary - sum) - summand;
		sum = preliminary;
	}
	sum.sqrt() * max
}

fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}
fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

fn sub(a: &[f64], b: &[f64]) -> Vec<f64> {
	a.iter().zip(b).map(|(x, y)| x - y).collect()
}
/// `a.reduce((sum, value, axis) => sum + value * b[axis], 0)`.
fn dot(a: &[f64], b: &[f64]) -> f64 {
	a.iter().zip(b).fold(0.0, |sum, (x, y)| sum + x * y)
}
fn cross(a: &[f64], b: &[f64]) -> [f64; 3] {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(v: &[f64]) -> Option<Vec<f64>> {
	let length = js_hypot(v);
	if length > 1e-12 { Some(v.iter().map(|x| x / length).collect()) } else { None }
}
fn clamp(value: f64, limit: f64) -> f64 {
	js_min(limit, js_max(-limit, value))
}

/// `signedArea(loop)` of `src/sculpt-curve.js` (lane shapes-recipe's `curve::signed_area`; repeated here so this
/// lane builds and measures alone).
fn signed_area(lp: &[[f64; 2]]) -> f64 {
	let mut sum = 0.0;
	if lp.is_empty() {
		return sum / 2.0;
	}
	let mut j = lp.len() - 1;
	for i in 0..lp.len() {
		sum += lp[j][0] * lp[i][1] - lp[i][0] * lp[j][1];
		j = i;
	}
	sum / 2.0
}

/// A JS number key part as `${x}` tells numbers apart: equal numbers (0 and -0 too) give the same text, every NaN
/// the same text, different numbers different text.
fn key_bits(x: f64) -> u64 {
	if x == 0.0 {
		0
	} else if x.is_nan() {
		f64::NAN.to_bits()
	} else {
		x.to_bits()
	}
}

#[derive(Default)]
struct Pieces {
	position: Vec<f64>,
	uv: Vec<f64>,
	index: Vec<u32>,
	weld: Vec<usize>,
}

type Keys = HashMap<[u64; 3], usize>;

impl Pieces {
	/// A rows × cols piece from `at(row, col)` → [x, y, z, u, v].
	fn grid(&mut self, rows: usize, cols: usize, mut at: impl FnMut(usize, usize) -> [f64; 5]) {
		let mut keys = Keys::new();
		let mut ids = Vec::with_capacity(rows * cols);
		for i in 0..rows {
			for j in 0..cols {
				let p = at(i, j);
				ids.push(self.vertex(&mut keys, p));
			}
		}
		for i in 0..rows.saturating_sub(1) {
			for j in 0..cols.saturating_sub(1) {
				let (a, b, c, d) = (ids[i * cols + j], ids[i * cols + j + 1], ids[(i + 1) * cols + j], ids[(i + 1) * cols + j + 1]);
				self.index.extend_from_slice(&[a, b, c, b, d, c]);
			}
		}
	}

	/// A flat piece: points [x, y, z, u, v] and triangles over them.
	fn fan(&mut self, points: &[[f64; 5]], triangles: &[[usize; 3]]) {
		let mut keys = Keys::new();
		let ids: Vec<u32> = points.iter().map(|&p| self.vertex(&mut keys, p)).collect();
		for t in triangles {
			for &k in t {
				self.index.push(ids[k]);
			}
		}
	}

	fn vertex(&mut self, keys: &mut Keys, [x, y, z, u, v]: [f64; 5]) -> u32 {
		let id = self.position.len() / 3;
		let key = [key_bits(x), key_bits(y), key_bits(z)];
		let w = *keys.entry(key).or_insert(id);
		self.weld.push(w);
		self.position.extend_from_slice(&[x, y, z]);
		self.uv.extend_from_slice(&[u, v]);
		id as u32
	}

	/// Area-weighted face normals, summed on each welded position.
	fn build(self) -> Geometry {
		let p = &self.position;
		let mut sum = vec![0.0f64; p.len()];
		let mut t = 0;
		while t < self.index.len() {
			let (a, b, c) = (self.index[t] as usize, self.index[t + 1] as usize, self.index[t + 2] as usize);
			let corner = |k: usize| [p[k * 3], p[k * 3 + 1], p[k * 3 + 2]];
			let normal = cross(&sub(&corner(b), &corner(a)), &sub(&corner(c), &corner(a)));
			for k in [a, b, c] {
				for axis in 0..3 {
					sum[self.weld[k] * 3 + axis] += normal[axis];
				}
			}
			t += 3;
		}
		let mut normals = vec![0.0f32; p.len()];
		for (i, &w) in self.weld.iter().enumerate() {
			let n = unit(&[sum[w * 3], sum[w * 3 + 1], sum[w * 3 + 2]]).unwrap_or_else(|| vec![0.0, 1.0, 0.0]);
			for axis in 0..3 {
				normals[i * 3 + axis] = n[axis] as f32;
			}
		}
		let mut g = Geometry::new();
		g.set_attribute("position", f32_attribute(p, 3));
		g.set_attribute("normal", Attribute::new(3, normals));
		g.set_attribute("uv", f32_attribute(&self.uv, 2));
		g.index = Some(self.index);
		g
	}
}

fn num(part: &Json, key: &str) -> f64 {
	part.get(key).and_then(Json::as_f64).unwrap_or(f64::NAN)
}
fn half_size(part: &Json) -> [f64; 3] {
	let s = part.get("size").and_then(Json::as_arr).unwrap_or(&[]);
	let at = |k: usize| s.get(k).and_then(Json::as_f64).unwrap_or(f64::NAN);
	[at(0) / 2.0, at(1) / 2.0, at(2) / 2.0]
}
fn size(part: &Json) -> [f64; 3] {
	let s = part.get("size").and_then(Json::as_arr).unwrap_or(&[]);
	let at = |k: usize| s.get(k).and_then(Json::as_f64).unwrap_or(f64::NAN);
	[at(0), at(1), at(2)]
}
/// The truth of a part field as JS reads it.
fn truthy(v: Option<&Json>) -> bool {
	match v {
		None | Some(Json::Null) => false,
		Some(Json::Bool(b)) => *b,
		Some(Json::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Json::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}
fn len_of(part: &Json, key: &str) -> f64 {
	part.get(key).and_then(Json::as_arr).map(|a| a.len() as f64).unwrap_or(f64::NAN)
}
fn loop2(v: &Json) -> Vec<[f64; 2]> {
	v.as_arr().unwrap_or(&[]).iter().map(|p| {
		let a = p.as_arr().unwrap_or(&[]);
		let at = |k: usize| a.get(k).and_then(Json::as_f64).unwrap_or(f64::NAN);
		[at(0), at(1)]
	}).collect()
}

/// `latheGeometry(part)` with the rows `latheRows(part, steps)` gives (`rows` takes the steps).
pub fn lathe_geometry_with(part: &Json, rows: &dyn Fn(usize) -> Vec<[f64; 2]>) -> Geometry {
	let [hx, _, hz] = half_size(part);
	let steps = js_min(12.0, libm::ceil(120.0 / (len_of(part, "profile") - 1.0)));
	let rows = rows(steps as usize);
	let mut arc = vec![0.0];
	for k in 1..rows.len() {
		arc.push(arc[k - 1] + js_hypot(&[((rows[k][0] - rows[k - 1][0]) * (hx + hz)) / 2.0, rows[k][1] - rows[k - 1][1]]));
	}
	let ring = |[r, y]: [f64; 2], j: usize| -> [f64; 3] {
		let angle = (((j % AROUND) as f64 / AROUND as f64) * 2.0) * PI;
		[r * hx * sin(angle), y, r * hz * cos(angle)]
	};
	let mut mesh = Pieces::default();
	let wall = |mesh: &mut Pieces, from: usize, to: usize| {
		mesh.grid(to - from + 1, AROUND + 1, |i, j| {
			let p = ring(rows[from + i], j);
			[p[0], p[1], p[2], (j as f64 / AROUND as f64) * PI * (hx + hz), arc[from + i]]
		});
	};
	if truthy(part.get("smooth")) {
		wall(&mut mesh, 0, rows.len() - 1);
	} else {
		let mut k = 0;
		while k + 1 < rows.len() {
			wall(&mut mesh, k, k + 1);
			k += 1;
		}
	}
	let cap = |mesh: &mut Pieces, rim: [f64; 2], top: bool| {
		let order = if top { [rim, [0.0, rim[1]]] } else { [[0.0, rim[1]], rim] };
		mesh.grid(2, AROUND + 1, |i, j| {
			let point = ring(order[i], j);
			[point[0], point[1], point[2], point[0], point[2]]
		});
	};
	if rows[0][0] > 0.0 {
		cap(&mut mesh, rows[0], false);
	}
	if rows[rows.len() - 1][0] > 0.0 {
		cap(&mut mesh, rows[rows.len() - 1], true);
	}
	mesh.build()
}

type Frame = (Vec<f64>, [f64; 3]);

/// Parallel-transport frames; on a loop the leftover twist is spread along it.
fn tube_frames(tangents: &[Vec<f64>], closed: bool) -> Vec<Frame> {
	let across = |t: &[f64]| unit(&cross(t, if t[0].abs() < 0.9 { &[1.0, 0.0, 0.0] } else { &[0.0, 1.0, 0.0] }));
	// The JS reads `.map` of a null `across` (a zero tangent) and throws; tangents here are unit vectors.
	let mut normal = across(&tangents[0]).expect("tube: a tangent across");
	let frames: Vec<Frame> = tangents
		.iter()
		.map(|t| {
			let d = dot(&normal, t);
			let along: Vec<f64> = t.iter().map(|value| value * d).collect();
			normal = unit(&sub(&normal, &along)).or_else(|| across(t)).expect("tube: a frame normal");
			(normal.clone(), cross(t, &normal))
		})
		.collect();
	if !closed {
		return frames;
	}
	let (n0, b0) = frames[0].clone();
	let t0 = &tangents[0];
	let last = &frames[frames.len() - 1].0;
	let d = dot(last, t0);
	let along: Vec<f64> = t0.iter().map(|value| value * d).collect();
	let end = unit(&sub(last, &along)).unwrap_or_else(|| n0.clone());
	let twist = atan2(dot(&end, &b0), dot(&end, &n0));
	let count = frames.len() as f64;
	frames
		.iter()
		.enumerate()
		.map(|(k, (n, b))| {
			let angle = (-twist * k as f64) / count;
			let turned: Vec<f64> = n.iter().enumerate().map(|(axis, value)| cos(angle) * value + sin(angle) * b[axis]).collect();
			let c = cross(&tangents[k], &turned);
			(turned, c)
		})
		.collect()
}

struct TubeRow {
	c: Vec<f64>,
	r: f64,
	frame: Frame,
	u: f64,
}

/// `tubeGeometry(part)` with `tubeCentre(part, steps)` and `tubeRadii(part, centre)` given.
pub fn tube_geometry_with(part: &Json, centre: &dyn Fn(usize) -> Vec<[f64; 3]>, radii: &dyn Fn(&[[f64; 3]]) -> Vec<f64>) -> Geometry {
	let closed = truthy(part.get("closed"));
	let segments = if closed { len_of(part, "path") } else { len_of(part, "path") - 1.0 };
	let steps = js_min(24.0, js_max(4.0, libm::ceil(128.0 / segments)));
	let centre3 = centre(steps as usize);
	let radii = radii(&centre3);
	let centre: Vec<Vec<f64>> = centre3.iter().map(|c| c.to_vec()).collect();
	let n = centre.len();
	let near = |k: isize| -> &Vec<f64> {
		let i = if closed { ((k + n as isize) % n as isize) as usize } else { (k.max(0) as usize).min(n - 1) };
		&centre[i]
	};
	let mut previous = vec![0.0, 1.0, 0.0];
	let tangents: Vec<Vec<f64>> = (0..n as isize)
		.map(|k| {
			if let Some(t) = unit(&sub(near(k + 1), near(k - 1))) {
				previous = t;
			}
			previous.clone()
		})
		.collect();
	let frames = tube_frames(&tangents, closed);
	let mut run = vec![0.0];
	for k in 1..n {
		run.push(run[k - 1] + js_hypot(&sub(&centre[k], &centre[k - 1])));
	}
	let mut rows: Vec<TubeRow> = (0..n).map(|k| TubeRow { c: centre[k].clone(), r: radii[k], frame: frames[k].clone(), u: run[k] }).collect();
	let thickness = num(part, "thickness");
	if closed {
		let first = TubeRow { c: rows[0].c.clone(), r: rows[0].r, frame: rows[0].frame.clone(), u: run[n - 1] + js_hypot(&sub(&centre[0], &centre[n - 1])) };
		rows.push(first);
	} else {
		let cap = |k: usize, sign: f64| -> Vec<TubeRow> {
			(0..CAP_ROWS)
				.map(|i| {
					let angle = ((((CAP_ROWS - i) as f64) / CAP_ROWS as f64) * PI) / 2.0;
					let reach = radii[k] * sin(angle);
					TubeRow {
						c: centre[k].iter().enumerate().map(|(axis, value)| value + sign * tangents[k][axis] * reach).collect(),
						r: if i != 0 { radii[k] * cos(angle) } else { 0.0 },
						frame: frames[k].clone(),
						u: run[k] + sign * reach,
					}
				})
				.collect()
		};
		let mut start = cap(0, -1.0);
		let mut end = cap(n - 1, 1.0);
		end.reverse();
		start.extend(rows);
		start.extend(end);
		rows = start;
	}
	let mut mesh = Pieces::default();
	mesh.grid(rows.len(), TUBE_SIDES + 1, |i, j| {
		let TubeRow { c, r, frame: (normal, binormal), u } = &rows[i];
		let angle = (((j % TUBE_SIDES) as f64 / TUBE_SIDES as f64) * 2.0) * PI;
		let (cs, sn) = (cos(angle), sin(angle));
		let p: Vec<f64> = c.iter().enumerate().map(|(axis, value)| value + r * (cs * normal[axis] + sn * binormal[axis])).collect();
		[p[0], p[1], p[2], *u, (j as f64 / TUBE_SIDES as f64) * PI * thickness]
	});
	mesh.build()
}

/// Each corner's inward offset per metre of inset (a mitre, capped at 2×).
fn mitres(lp: &[[f64; 2]]) -> Vec<[f64; 2]> {
	// The JS reads `[0]` of a null `left` (two equal neighbours) and throws.
	let left = |a: [f64; 2], b: [f64; 2]| unit(&[a[1] - b[1], b[0] - a[0]]).expect("extrude: an edge of some length");
	let len = lp.len();
	lp.iter()
		.enumerate()
		.map(|(i, &p)| {
			let n1 = left(lp[(i + len - 1) % len], p);
			let n2 = left(p, lp[(i + 1) % len]);
			let m = unit(&[n1[0] + n2[0], n1[1] + n2[1]]).unwrap_or_else(|| n1.clone());
			let scale = 1.0 / js_max(0.5, dot(&m, &n1));
			[m[0] * scale, m[1] * scale]
		})
		.collect()
}

/// The deepest inset before an edge of the loop turns round.
fn inset_limit(lp: &[[f64; 2]], offsets: &[[f64; 2]]) -> f64 {
	lp.iter().enumerate().fold(f64::INFINITY, |limit, (i, p)| {
		let k = (i + 1) % lp.len();
		let edge = sub(&lp[k], p);
		let shrink = dot(&sub(&offsets[k], &offsets[i]), &edge);
		if shrink < 0.0 { js_min(limit, -dot(&edge, &edge) / shrink) } else { limit }
	})
}

/// `extrudeGeometry(part)`.
pub fn extrude_geometry(part: &Json) -> Geometry {
	let [hx, hy, hz] = half_size(part);
	let size = size(part);
	let metres = |lp: &[[f64; 2]], ccw: bool| -> Vec<[f64; 2]> {
		let mut points: Vec<[f64; 2]> = lp.iter().map(|&[x, y]| [x * size[0], y * size[1]]).collect();
		if (signed_area(&points) > 0.0) != ccw {
			points.reverse();
		}
		points
	};
	let mut loops = vec![metres(&loop2(part.get("outline").unwrap_or(&Json::Null)), true)];
	if let Some(holes) = part.get("holes").and_then(Json::as_arr) {
		for hole in holes {
			loops.push(metres(&loop2(hole), false));
		}
	}
	let span = |axis: usize| {
		let mx = loops[0].iter().fold(f64::NEG_INFINITY, |m, p| js_max(m, p[axis]));
		let mn = loops[0].iter().fold(f64::INFINITY, |m, p| js_min(m, p[axis]));
		mx - mn
	};
	let roundness = num(part, "roundness");
	let bevel = (roundness * js_min(js_min(size[2], span(0)), span(1))) / 2.0;
	let offsets: Vec<Vec<[f64; 2]>> = loops.iter().map(|lp| mitres(lp)).collect();
	let limits = loops.iter().enumerate().fold(f64::INFINITY, |m, (l, lp)| js_min(m, inset_limit(lp, &offsets[l])));
	let inset = js_min(bevel, 0.5 * limits);
	let quarter: Vec<[f64; 2]> = (0..if bevel > 0.0 { BEVEL_ROWS + 1 } else { 1 })
		.map(|i| {
			let angle = (i as f64 / BEVEL_ROWS as f64) * (PI / 2.0);
			[inset * (1.0 - sin(angle)), hz - bevel * (1.0 - cos(angle))]
		})
		.collect();
	let back: Vec<[f64; 2]> = quarter.iter().map(|&[o, z]| [o, -z]).collect();
	let front: Vec<[f64; 2]> = quarter.iter().rev().cloned().collect();
	let mut section = back.clone();
	if back[back.len() - 1][1] == front[0][1] {
		section.extend_from_slice(&front[1..]);
	} else {
		section.extend_from_slice(&front);
	}
	let at = |l: usize, i: usize, depth: f64| -> [f64; 2] {
		[clamp(loops[l][i][0] + offsets[l][i][0] * depth, hx), clamp(loops[l][i][1] + offsets[l][i][1] * depth, hy)]
	};
	let mut mesh = Pieces::default();
	for (l, lp) in loops.iter().enumerate() {
		let n = lp.len();
		let mut along = vec![0.0];
		for i in 1..=n {
			along.push(along[i - 1] + js_hypot(&sub(&lp[i % n], &lp[i - 1])));
		}
		let corners: Vec<usize> = (0..n)
			.filter(|&i| {
				let p = lp[i];
				let a = unit(&sub(&p, &lp[(i + n - 1) % n])).expect("extrude: an edge of some length");
				let b = unit(&sub(&lp[(i + 1) % n], &p)).expect("extrude: an edge of some length");
				let turn = cc_doc::math::acos(js_max(-1.0, js_min(1.0, dot(&a, &b))));
				turn > CREASE
			})
			.collect();
		let runs: Vec<(usize, usize)> = if !corners.is_empty() {
			corners.iter().enumerate().map(|(k, &from)| (from, if k + 1 < corners.len() { corners[k + 1] } else { corners[0] + n })).collect()
		} else {
			vec![(0, n)]
		};
		for (from, to) in runs {
			mesh.grid(section.len(), to - from + 1, |i, j| {
				let k = from + j;
				let xy = at(l, k % n, section[i][0]);
				[xy[0], xy[1], section[i][1], along[k % n] + if k >= n { along[n] } else { 0.0 }, section[i][1]]
			});
		}
	}
	let flat: Vec<(usize, usize)> = loops.iter().enumerate().flat_map(|(l, lp)| (0..lp.len()).map(move |i| (l, i))).collect();
	// Every hole keeps at least three points (the recipe refuses fewer and this path merges none), so the ear
	// cutter's throw on an empty hole is not reached here.
	let faces: Vec<[usize; 3]> = crate::three_extrude::triangulate_shape(&loops[0], &loops[1..])
		.expect("extrude: a hole with points")
		.into_iter()
		.map(|face| {
			let [a, b, c] = face.map(|k| loops[flat[k].0][flat[k].1]);
			if signed_area(&[a, b, c]) >= 0.0 { face } else { [face[0], face[2], face[1]] }
		})
		.collect();
	for sign in [1.0f64, -1.0] {
		let points: Vec<[f64; 5]> = flat
			.iter()
			.map(|&(l, i)| {
				let [x, y] = at(l, i, inset);
				[x, y, sign * hz, x, y]
			})
			.collect();
		if sign > 0.0 {
			mesh.fan(&points, &faces);
		} else {
			let flipped: Vec<[usize; 3]> = faces.iter().map(|&[a, b, c]| [a, c, b]).collect();
			mesh.fan(&points, &flipped);
		}
	}
	mesh.build()
}
