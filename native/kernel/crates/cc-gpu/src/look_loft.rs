//! Figure look: loft.js (the parts of the mannequin looks).
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/looks/loft.js 201`: a part as a stack of cross-sections along an axis, rounded between the table's rows
//!   (monotone cubic) and round each section (centripetal Catmull-Rom), cut ends behind a bevel, brushed corner normals,
//!   one grey vertex colour per facet; `ribbon`, a thin strip along a surface line.
//!
//! Measured by: through looks (module cases looks.jsonl, the man and woman cases).
use crate::looks::{js_hypot, Geometry, V3};
use cc_doc::math as m;
use std::collections::HashMap;

pub const POINTS: usize = 12;
const DRAWN: usize = POINTS * 2;
const LEDGE: f64 = 0.026;
const STEP_EDGE: f64 = 0.013;
const STEP: f64 = 0.03;
const BEVEL: f64 = 0.003;

fn crease() -> f64 {
	m::cos((60.0 * m::PI) / 180.0)
}

fn add(a: V3, b: V3, k: f64) -> V3 {
	[a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// loft.js `unit`: divided by `Math.hypot(...) || 1`.
fn unit(a: V3) -> V3 {
	let l = js_hypot(&a);
	let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
	[a[0] / l, a[1] / l, a[2] / l]
}

/// A row's section: POINTS radii, or POINTS points [front, side].
#[derive(Debug, Clone)]
pub enum Section {
	Radii(Vec<f64>),
	Points(Vec<[f64; 2]>),
}

/// A table row [t, offsetSide, offsetFront, shape].
#[derive(Debug, Clone)]
pub struct Row {
	pub t: f64,
	pub os: f64,
	pub of: f64,
	pub shape: Section,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum End {
	Cut,
	Flat,
}

/// What `loft()` takes.
#[derive(Debug, Clone)]
pub struct Spec {
	pub origin: V3,
	pub axis: V3,
	pub side: V3,
	pub front: V3,
	pub rows: Vec<Row>,
	pub hard: Vec<f64>,
	pub start: End,
	pub end: End,
	pub end_tone: f64,
}

/// A row with its section as points.
#[derive(Debug, Clone)]
struct PRow {
	t: f64,
	os: f64,
	of: f64,
	pts: Vec<[f64; 2]>,
}

fn monotone(xs: &[f64], ys: &[f64]) -> impl Fn(usize, f64) -> f64 {
	let n = xs.len();
	let mut h = vec![0.0; n - 1];
	let mut d = vec![0.0; n - 1];
	for i in 0..n - 1 {
		h[i] = xs[i + 1] - xs[i];
		d[i] = (ys[i + 1] - ys[i]) / h[i];
	}
	let mut mm = vec![0.0; n];
	mm[0] = d[0];
	mm[n - 1] = d[n - 2];
	for i in 1..n - 1 {
		mm[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (3.0 * (h[i - 1] + h[i])) / ((2.0 * h[i] + h[i - 1]) / d[i - 1] + (h[i] + 2.0 * h[i - 1]) / d[i]) };
	}
	let (xs, ys) = (xs.to_vec(), ys.to_vec());
	move |i: usize, x: f64| {
		let u = (x - xs[i]) / h[i];
		let u2 = u * u;
		let u3 = u2 * u;
		ys[i] * (2.0 * u3 - 3.0 * u2 + 1.0) + h[i] * mm[i] * (u3 - 2.0 * u2 + u) + ys[i + 1] * (3.0 * u2 - 2.0 * u3) + h[i] * mm[i + 1] * (u3 - u2)
	}
}

fn pointed(r: &Row) -> PRow {
	let pts = match &r.shape {
		Section::Points(p) => p.clone(),
		Section::Radii(rad) => rad.iter().enumerate().map(|(k, &v)| [v * m::cos((2.0 * m::PI * k as f64) / POINTS as f64), v * m::sin((2.0 * m::PI * k as f64) / POINTS as f64)]).collect(),
	};
	PRow { t: r.t, os: r.os, of: r.of, pts }
}

fn smooth(rows: &[PRow]) -> Vec<PRow> {
	if rows.len() < 3 {
		return rows.to_vec();
	}
	let ts: Vec<f64> = rows.iter().map(|r| r.t).collect();
	let curve = |get: &dyn Fn(&PRow) -> f64| monotone(&ts, &rows.iter().map(get).collect::<Vec<_>>());
	let os = curve(&|r| r.os);
	let of = curve(&|r| r.of);
	let pts: Vec<(Box<dyn Fn(usize, f64) -> f64>, Box<dyn Fn(usize, f64) -> f64>)> = (0..POINTS).map(|k| (Box::new(curve(&move |r: &PRow| r.pts[k][0])) as Box<dyn Fn(usize, f64) -> f64>, Box::new(curve(&move |r: &PRow| r.pts[k][1])) as Box<dyn Fn(usize, f64) -> f64>)).collect();
	let mut out = vec![];
	for i in 0..rows.len() - 1 {
		out.push(rows[i].clone());
		let gap = ts[i + 1] - ts[i];
		let n = if gap <= LEDGE { 1 } else { 2i64.max(m::round(gap / STEP) as i64) };
		for j in 1..n {
			let t = ts[i] + (gap * j as f64) / n as f64;
			out.push(PRow { t, os: os(i, t), of: of(i, t), pts: pts.iter().map(|(u, v)| [u(i, t), v(i, t)]).collect() });
		}
	}
	out.push(rows[rows.len() - 1].clone());
	out
}

fn dense(rows: &[PRow], hard: &[f64]) -> Vec<PRow> {
	let mut out = vec![];
	let (mut from, mut shared) = (0usize, false);
	for i in 1..=rows.len() {
		let last = i == rows.len();
		let step = !last && rows[i].t - rows[i - 1].t <= STEP_EDGE;
		let crease = !last && !step && i - 1 > from && hard.iter().any(|h| (h - rows[i - 1].t).abs() < 1e-9);
		if !last && !step && !crease {
			continue;
		}
		let run = smooth(&rows[from..i]);
		out.extend(if shared { run[1..].to_vec() } else { run });
		from = if crease { i - 1 } else { i };
		shared = crease;
	}
	out
}

fn outline(p: &[[f64; 2]]) -> Vec<[f64; 2]> {
	let gap = |a: [f64; 2], b: [f64; 2]| 1e-6f64.max(m::sqrt(js_hypot(&[b[0] - a[0], b[1] - a[1]])));
	let mix = |a: [f64; 2], b: [f64; 2], ta: f64, tb: f64, t: f64| [(a[0] * (tb - t) + b[0] * (t - ta)) / (tb - ta), (a[1] * (tb - t) + b[1] * (t - ta)) / (tb - ta)];
	let mut out = vec![];
	for k in 0..POINTS {
		let (a, b, c, d) = (p[(k + POINTS - 1) % POINTS], p[k], p[(k + 1) % POINTS], p[(k + 2) % POINTS]);
		let t1 = gap(a, b);
		let t2 = t1 + gap(b, c);
		let t3 = t2 + gap(c, d);
		let t = (t1 + t2) / 2.0;
		let (a1, a2, a3) = (mix(a, b, 0.0, t1, t), mix(b, c, t1, t2, t), mix(c, d, t2, t3, t));
		out.push(b);
		out.push(mix(mix(a1, a2, 0.0, t2, t), mix(a2, a3, t1, t3, t), t1, t2, t));
	}
	out
}

/// `brushed(position, normal, group)`: area-weighted corner normals within the crease angle, per group and point.
fn brushed(position: &[f64], normal: &[f64], group: &[i64]) -> Vec<f64> {
	let key = |v: usize| (group[v], m::round(position[v * 3] * 1e5) as i64, m::round(position[v * 3 + 1] * 1e5) as i64, m::round(position[v * 3 + 2] * 1e5) as i64);
	let mut at: HashMap<(i64, i64, i64, i64), Vec<[f64; 4]>> = HashMap::new();
	let mut v = 0;
	while v < group.len() {
		let p = |k: usize| [position[(v + k) * 3], position[(v + k) * 3 + 1], position[(v + k) * 3 + 2]];
		let area = js_hypot(&cross(sub(p(1), p(0)), sub(p(2), p(0)))) / 2.0;
		for k in 0..3 {
			at.entry(key(v + k)).or_default().push([normal[v * 3], normal[v * 3 + 1], normal[v * 3 + 2], area]);
		}
		v += 3;
	}
	let c = crease();
	let mut out = vec![0.0; normal.len()];
	for v in 0..group.len() {
		let i = v * 3;
		let mut mm = [0.0; 3];
		for &[x, y, z, area] in &at[&key(v)] {
			if x * normal[i] + y * normal[i + 1] + z * normal[i + 2] >= c {
				mm = add(mm, [x, y, z], area);
			}
		}
		let mm = unit(mm);
		out[i] = mm[0];
		out[i + 1] = mm[1];
		out[i + 2] = mm[2];
	}
	out
}

fn geometry_of(position: &[f64], normal: &[f64], color: &[f64]) -> Geometry {
	let mut g = Geometry::new("BufferGeometry", position, Some(normal), None);
	g.color = Some(color.iter().map(|&x| x as f32).collect());
	g
}

/// One point of `userData.front`.
#[derive(Debug, Clone, Copy)]
pub struct FrontPoint {
	pub p: V3,
	pub n: V3,
	pub t: f64,
}

#[derive(Debug, Clone)]
struct Sec {
	t: f64,
	os: f64,
	of: f64,
	pts: Vec<[f64; 2]>,
}

/// `loft(spec)`: the geometry and its userData.front.
pub fn loft(spec: &Spec) -> (Geometry, Vec<FrontPoint>) {
	let a = unit(spec.axis);
	let side = spec.side;
	let s = unit(sub(side, a.map(|v| v * dot(side, a))));
	let mut f = sub(spec.front, a.map(|v| v * dot(spec.front, a)));
	f = unit(sub(f, s.map(|v| v * dot(f, s))));
	let rows: Vec<PRow> = spec.rows.iter().map(pointed).collect();
	let mut sections: Vec<Sec> = dense(&rows, &spec.hard).into_iter().map(|r| Sec { t: r.t, os: r.os, of: r.of, pts: outline(&r.pts) }).collect();
	let smaller = |sec: &Sec, b: f64| Sec { pts: sec.pts.iter().map(|&[u, v]| { let k = 1.0 - b / js_hypot(&[u, v]); [u * k, v * k] }).collect(), ..sec.clone() };
	let bevel = |sec: &Sec| BEVEL.min(sec.pts.iter().map(|&[u, v]| js_hypot(&[u, v])).fold(f64::INFINITY, f64::min) / 4.0);
	if spec.start == End::Cut {
		let e = sections[0].clone();
		let b = bevel(&e);
		let moved = Sec { t: e.t + b, ..e.clone() };
		sections.splice(0..1, [smaller(&e, b), moved]);
	}
	if spec.end == End::Cut {
		let last = sections.len() - 1;
		let e = sections[last].clone();
		let b = bevel(&e);
		let moved = Sec { t: e.t - b, ..e.clone() };
		sections.splice(last..last + 1, [moved, smaller(&e, b)]);
	}
	let centres: Vec<V3> = sections.iter().map(|sec| add(add(add(spec.origin, a, sec.t), s, sec.os), f, sec.of)).collect();
	let rings: Vec<Vec<V3>> = sections.iter().enumerate().map(|(i, sec)| sec.pts.iter().map(|&[u, v]| add(add(centres[i], f, u), s, v)).collect()).collect();
	let turned = dot(cross(s, f), a) > 0.0;
	let (mut position, mut normal, mut color, mut group) = (vec![], vec![], vec![], vec![]);
	let mut facet = |points: Vec<V3>, tone: f64, g: i64| {
		let order: Vec<V3> = if turned { points.into_iter().rev().collect() } else { points };
		let mut n = [0.0; 3];
		for i in 0..order.len() {
			let (p, q) = (order[i], order[(i + 1) % order.len()]);
			n = add(n, [(p[1] - q[1]) * (p[2] + q[2]), (p[2] - q[2]) * (p[0] + q[0]), (p[0] - q[0]) * (p[1] + q[1])], 1.0);
		}
		if js_hypot(&n) < 1e-12 {
			return;
		}
		let n = unit(n);
		for i in 1..order.len() - 1 {
			for p in [order[0], order[i], order[i + 1]] {
				position.extend_from_slice(&p);
				normal.extend_from_slice(&n);
				color.extend_from_slice(&[tone, tone, tone]);
				group.push(g);
			}
		}
	};
	let last_wall = rings.len() - 2;
	let wall = |i: usize| 10 + spec.hard.iter().filter(|&&h| sections[i].t >= h - 1e-9).count() as i64;
	for i in 0..=last_wall {
		for k in 0..DRAWN {
			let k1 = (k + 1) % DRAWN;
			let g = if i == 0 && spec.start == End::Cut {
				1
			} else if i == last_wall && spec.end == End::Cut {
				2
			} else {
				wall(i)
			};
			facet(vec![rings[i][k], rings[i][k1], rings[i + 1][k1], rings[i + 1][k]], 1.0, g);
		}
	}
	let mut cap = |ring: &Vec<V3>, centre: V3, is_cut: bool, g: i64, flip: bool| {
		for k in 0..DRAWN {
			let pts = if flip { vec![centre, ring[(k + 1) % DRAWN], ring[k]] } else { vec![centre, ring[k], ring[(k + 1) % DRAWN]] };
			facet(pts, if is_cut { spec.end_tone } else { 1.0 }, g);
		}
	};
	let start_cut = spec.start == End::Cut;
	let end_cut = spec.end == End::Cut;
	cap(&rings[0], centres[0], start_cut, if start_cut { 3 } else { wall(0) }, true);
	cap(&rings[rings.len() - 1], centres[centres.len() - 1], end_cut, if end_cut { 4 } else { wall(last_wall) }, false);
	let brushed_n = brushed(&position, &normal, &group);
	let geometry = geometry_of(&position, &brushed_n, &color);
	let line: Vec<V3> = rings.iter().map(|r| r[0]).collect();
	let front = (0..line.len())
		.map(|i| {
			let n = unit(cross(sub(line[(i + 1).min(line.len() - 1)], line[i.saturating_sub(1)]), s));
			FrontPoint { p: line[i], n: if dot(n, f) < 0.0 { n.map(|v| -v) } else { n }, t: sections[i].t }
		})
		.collect();
	(geometry, front)
}

/// `ribbon(line, width, lift, tone)`: a thin strip on a surface along `line`.
pub fn ribbon(line: &[FrontPoint], width: f64, lift: f64, tone: f64) -> Geometry {
	let (mut position, mut normal, mut color) = (vec![], vec![], vec![]);
	let l = line.len();
	let edge: Vec<[V3; 2]> = (0..l)
		.map(|i| {
			let FrontPoint { p, n, .. } = line[i];
			let across = unit(cross(n, sub(line[(i + 1).min(l - 1)].p, line[i.saturating_sub(1)].p)));
			[add(add(p, n, lift), across, (-1.0 * width) / 2.0), add(add(p, n, lift), across, (1.0 * width) / 2.0)]
		})
		.collect();
	for i in 0..l.saturating_sub(1) {
		for (j, k) in [(i, 0), (i, 1), (i + 1, 1), (i, 0), (i + 1, 1), (i + 1, 0)] {
			position.extend_from_slice(&edge[j][k]);
			normal.extend_from_slice(&line[j].n);
			color.extend_from_slice(&[tone, tone, tone]);
		}
	}
	geometry_of(&position, &normal, &color)
}

/// The module against the JS original's records: measured through looks (looks.jsonl, the man and woman cases).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	crate::looks::check(inputs).into_iter().filter(|r| r.case.contains(" man ") || r.case.contains(" woman ")).collect()
}
