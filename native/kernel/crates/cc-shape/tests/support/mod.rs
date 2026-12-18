//! The trace harness every test of this crate uses (map): walks an oracle folder ($CC_SHAPE_ORACLE/<set>, the JS
//! original's output, outside the repository), and compares a module's answer with the JS's by the pass line of
//! PORT-shapes.md: numbers within 1e-5 relative (`|a - b| <= 1e-5 * max(1, |a|, |b|)`), NaN only with NaN, text
//! and booleans exactly, arrays item by item, geometries attribute by attribute.
#![allow(dead_code)]

use cc_shape::buffer::Geometry;
use cc_shape::oracle::{case_ids, oracle_dir, read_case, Tv};

pub const TOL: f64 = 1e-5;

pub fn near(a: f64, b: f64) -> bool {
	if a.is_nan() || b.is_nan() {
		return a.is_nan() && b.is_nan();
	}
	a == b || (a - b).abs() <= TOL * 1f64.max(a.abs()).max(b.abs())
}

/// Differences between two case values (path, js, rust), at most `max`.
pub fn diff(js: &Tv, rs: &Tv, path: &str, out: &mut Vec<String>, max: usize) {
	if out.len() >= max {
		return;
	}
	match (js, rs) {
		(Tv::Num(a), Tv::Num(b)) => {
			if !near(*a, *b) {
				out.push(format!("{path}: js {a} rust {b}"));
			}
		}
		(Tv::Obj(a), Tv::Obj(b)) => {
			let ka: Vec<&String> = a.iter().filter(|(_, v)| !matches!(v, Tv::Undef)).map(|(k, _)| k).collect();
			let kb: Vec<&String> = b.iter().filter(|(_, v)| !matches!(v, Tv::Undef)).map(|(k, _)| k).collect();
			if ka.len() != kb.len() || ka.iter().any(|k| !kb.contains(k)) {
				out.push(format!("{path}: keys js {ka:?} rust {kb:?}"));
			}
			for (k, v) in a {
				if let Some(w) = rs.get(k) {
					diff(v, w, &format!("{path}/{k}"), out, max);
				}
			}
		}
		(Tv::Arr(a), Tv::Arr(b)) => {
			if a.len() != b.len() {
				out.push(format!("{path}: length js {} rust {}", a.len(), b.len()));
			}
			for (i, (x, y)) in a.iter().zip(b).enumerate() {
				diff(x, y, &format!("{path}/{i}"), out, max);
			}
		}
		_ => match (js.nums(), rs.nums()) {
			(Some(a), Some(b)) if !matches!(js, Tv::Arr(_)) || !matches!(rs, Tv::Arr(_)) => {
				if a.len() != b.len() {
					out.push(format!("{path}: length js {} rust {}", a.len(), b.len()));
					return;
				}
				for (i, (x, y)) in a.iter().zip(&b).enumerate() {
					if !near(*x, *y) {
						out.push(format!("{path}/{i}: js {x} rust {y}"));
						if out.len() >= max {
							return;
						}
					}
				}
			}
			_ => {
				if js != rs {
					out.push(format!("{path}: js {js:?} rust {rs:?}"));
				}
			}
		},
	}
}

/// A geometry against the JS's (full arrays): the same attributes in the same order, item sizes, index, groups and
/// every value by `near`.
pub fn diff_geometry(js: &Geometry, rs: &Geometry, path: &str, out: &mut Vec<String>) {
	let names = |g: &Geometry| g.attributes.iter().map(|(n, a)| format!("{n}:{}", a.size)).collect::<Vec<_>>();
	if names(js) != names(rs) {
		out.push(format!("{path}: attributes js {:?} rust {:?}", names(js), names(rs)));
		return;
	}
	diff(&cc_shape::oracle::CaseWriter::geometry(js), &cc_shape::oracle::CaseWriter::geometry(rs), path, out, 8);
}

/// Runs `check` on every case of the oracle set (traced cases only when `traced`), and fails listing the first
/// cases that differ. Without $CC_SHAPE_ORACLE it says so and checks nothing.
pub fn each_case(set: &str, traced: bool, mut check: impl FnMut(&str, &Tv, &mut Vec<String>)) {
	let Some(dir) = oracle_dir(set) else {
		eprintln!("CC_SHAPE_ORACLE is not set: no {set} cases checked");
		return;
	};
	let ids = case_ids(&dir).expect("oracle index");
	let (mut checked, mut failed) = (0, Vec::new());
	for id in ids {
		let case = read_case(&dir, &id).expect("oracle case");
		if traced && case.get("trace").is_none() {
			continue;
		}
		let mut out = Vec::new();
		check(&id, &case, &mut out);
		checked += 1;
		if !out.is_empty() {
			failed.push(format!("{id}: {}", out.join(" | ")));
		}
	}
	eprintln!("{set}: {checked} cases checked, {} differ", failed.len());
	assert!(failed.is_empty(), "{} of {checked} differ:\n{}", failed.len(), failed.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
}

/// Every traced part of a case (`trace.parts[]`).
pub fn traced_parts(case: &Tv) -> &[Tv] {
	case.at(&["trace", "parts"]).and_then(Tv::arr).unwrap_or(&[])
}

/// An expanded part of a case by id, as JSON.
pub fn expanded_part(case: &Tv, id: &str) -> Option<cc_shape::Json> {
	case.get("expand")?.arr()?.iter().find(|p| p.get("id").and_then(Tv::str) == Some(id)).map(Tv::to_value)
}

/// The expanded parts of a case, as JSON.
pub fn expanded_parts(case: &Tv) -> Vec<cc_shape::Json> {
	case.get("expand").and_then(Tv::arr).unwrap_or(&[]).iter().map(Tv::to_value).collect()
}

/// Solid measures of a triangle mesh (positions as float32, summed in float64), as tools/oracle/shapes/mesh.mjs
/// computes them: signed volume, area, bounds, closed (every edge between welded positions met once each way)
/// and the count of connected pieces. Surface distance is left to compare.mjs on the runner's output.
pub struct Solid {
	pub volume: f64,
	pub area: f64,
	pub min: [f64; 3],
	pub max: [f64; 3],
	pub closed: bool,
	pub parts: usize,
}

pub fn solid_measures(g: &Geometry) -> Solid {
	let p = g.attribute("position").map(|a| a.array.clone()).unwrap_or_default();
	let n = p.len() / 3;
	let tris: Vec<usize> = match &g.index {
		Some(i) => i.iter().map(|&x| x as usize).collect(),
		None => (0..n - n % 3).collect(),
	};
	let at = |v: usize| [p[3 * v] as f64, p[3 * v + 1] as f64, p[3 * v + 2] as f64];
	let (mut volume, mut area) = (0.0, 0.0);
	let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for v in 0..n {
		for k in 0..3 {
			min[k] = min[k].min(at(v)[k]);
			max[k] = max[k].max(at(v)[k]);
		}
	}
	for t in tris.chunks_exact(3) {
		let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
		let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
		let w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
		let nn = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
		area += (nn[0] * nn[0] + nn[1] * nn[1] + nn[2] * nn[2]).sqrt() / 2.0;
		volume += (a[0] * nn[0] + a[1] * nn[1] + a[2] * nn[2]) / 6.0;
	}
	let mut ids = std::collections::BTreeMap::new();
	let weld: Vec<usize> = (0..n)
		.map(|v| {
			let key = (p[3 * v].to_bits(), p[3 * v + 1].to_bits(), p[3 * v + 2].to_bits());
			let next = ids.len();
			*ids.entry(key).or_insert(next)
		})
		.collect();
	let mut edges = std::collections::BTreeMap::new();
	for t in tris.chunks_exact(3) {
		for k in 0..3 {
			*edges.entry((weld[t[k]], weld[t[(k + 1) % 3]])).or_insert(0usize) += 1;
		}
	}
	let closed = !tris.is_empty() && edges.iter().all(|(&(a, b), &c)| edges.get(&(b, a)) == Some(&c));
	let mut parent: Vec<usize> = (0..ids.len()).collect();
	fn find(parent: &mut Vec<usize>, mut x: usize) -> usize {
		while parent[x] != x {
			parent[x] = parent[parent[x]];
			x = parent[x];
		}
		x
	}
	let mut used = std::collections::BTreeSet::new();
	for t in tris.chunks_exact(3) {
		let a = find(&mut parent, weld[t[0]]);
		for k in 0..3 {
			used.insert(weld[t[k]]);
		}
		for k in 1..3 {
			let r = find(&mut parent, weld[t[k]]);
			parent[r] = a;
		}
	}
	let roots: std::collections::BTreeSet<usize> = used.iter().map(|&v| find(&mut parent, v)).collect();
	Solid { volume, area, min, max, closed, parts: roots.len() }
}

/// A solid step's answer against the JS's: closed state, piece count, volume and area within 1e-5 relative,
/// bounds within 1e-5 of the diagonal.
pub fn diff_solid(js: &Geometry, rs: &Geometry, path: &str, out: &mut Vec<String>) {
	let (a, b) = (solid_measures(js), solid_measures(rs));
	if a.closed != b.closed || a.parts != b.parts {
		out.push(format!("{path}: closed/parts js {}/{} rust {}/{}", a.closed, a.parts, b.closed, b.parts));
	}
	for (name, x, y) in [("volume", a.volume, b.volume), ("area", a.area, b.area)] {
		if (x - y).abs() > TOL * x.abs().max(y.abs()).max(1e-12) {
			out.push(format!("{path}/{name}: js {x} rust {y}"));
		}
	}
	let diagonal = ((a.max[0] - a.min[0]).powi(2) + (a.max[1] - a.min[1]).powi(2) + (a.max[2] - a.min[2]).powi(2)).sqrt();
	for k in 0..3 {
		if (a.min[k] - b.min[k]).abs() > TOL * diagonal || (a.max[k] - b.max[k]).abs() > TOL * diagonal {
			out.push(format!("{path}/bounds/{k}: js {:?}..{:?} rust {:?}..{:?}", a.min, a.max, b.min, b.max));
			break;
		}
	}
}
