//! Solid letters as three.js r187 builds them: the examples' `TextGeometry` over `FontLoader.js`'s Font (glyph
//! outlines of the bundled typeface `src/text/fonts/helvetiker-bold.typeface.json`, into a ShapePath), ShapePath's
//! `toShapes` (outer outlines and their holes), `ExtrudeGeometry` without a bevel and its earcut lids, and the
//! curves those read (line, quadratic and cubic Bezier, CurvePath.getPoints). Ported in three.js's order of
//! operations, so the triangles come out in the same order.

use super::earcut::earcut;
use super::three_geometry::Geometry;
use cc_doc::json::{self, Value};
use std::sync::OnceLock;

pub const FONT_JSON: &str = include_str!("../../../../../../src/text/fonts/helvetiker-bold.typeface.json");

fn font() -> &'static Value {
	static FONT: OnceLock<Value> = OnceLock::new();
	FONT.get_or_init(|| json::parse(FONT_JSON).expect("typeface json"))
}

type V2 = [f64; 2];

#[derive(Debug, Clone)]
enum Curve {
	Line(V2, V2),
	Quad(V2, V2, V2),
	Cubic(V2, V2, V2, V2),
}

fn quad(t: f64, p0: f64, p1: f64, p2: f64) -> f64 {
	let k = 1.0 - t;
	k * k * p0 + 2.0 * (1.0 - t) * t * p1 + t * t * p2
}
fn cubic(t: f64, p0: f64, p1: f64, p2: f64, p3: f64) -> f64 {
	let k = 1.0 - t;
	k * k * k * p0 + 3.0 * k * k * t * p1 + 3.0 * (1.0 - t) * t * t * p2 + t * t * t * p3
}

impl Curve {
	fn point(&self, t: f64) -> V2 {
		match *self {
			Curve::Line(a, b) => {
				if t == 1.0 {
					b
				} else {
					[(b[0] - a[0]) * t + a[0], (b[1] - a[1]) * t + a[1]]
				}
			}
			Curve::Quad(a, b, c) => [quad(t, a[0], b[0], c[0]), quad(t, a[1], b[1], c[1])],
			Curve::Cubic(a, b, c, d) => [cubic(t, a[0], b[0], c[0], d[0]), cubic(t, a[1], b[1], c[1], d[1])],
		}
	}
}

#[derive(Debug, Clone, Default)]
struct Path {
	curves: Vec<Curve>,
	current: V2,
}

impl Path {
	/// CurvePath.getPoints(divisions).
	fn points(&self, divisions: u32) -> Vec<V2> {
		let mut points: Vec<V2> = Vec::new();
		for curve in &self.curves {
			let resolution = if matches!(curve, Curve::Line(..)) { 1 } else { divisions };
			for d in 0..=resolution {
				let p = curve.point(d as f64 / resolution as f64);
				if points.last() == Some(&p) {
					continue;
				}
				points.push(p);
			}
		}
		points
	}
}

/// ShapeUtils.area.
fn area(contour: &[V2]) -> f64 {
	let n = contour.len();
	let mut a = 0.0;
	let mut p = n - 1;
	for q in 0..n {
		a += contour[p][0] * contour[q][1] - contour[q][0] * contour[p][1];
		p = q;
	}
	a * 0.5
}

fn point_in_polygon(p: V2, polygon: &[V2]) -> bool {
	let mut inside = false;
	let n = polygon.len();
	let mut j = n - 1;
	for i in 0..n {
		let (a, b) = (polygon[i], polygon[j]);
		if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
			inside = !inside;
		}
		j = i;
	}
	inside
}

/// A shape: its outline's curves and its holes' curves.
struct Shape {
	outer: Path,
	holes: Vec<Path>,
}

/// ShapePath.toShapes() with the nonzero fill rule.
fn to_shapes(sub_paths: &[Path]) -> Vec<Shape> {
	struct Entry {
		sub: usize,
		points: Vec<V2>,
		bbox: (V2, V2),
		interior: V2,
		abs_area: f64,
		winding: i64,
		container: Option<usize>,
		exclude: bool,
		role: Option<&'static str>,
	}
	let mut entries: Vec<Entry> = Vec::new();
	for (k, sub) in sub_paths.iter().enumerate() {
		let points = sub.points(12);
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
			for c in 0..2 {
				min[c] = min[c].min(p[c]);
				max[c] = max[c].max(p[c]);
			}
		}
		// getInteriorPoint
		let mut point = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5];
		if !point_in_polygon(point, &points) {
			let y = point[1];
			let mut intercepts = Vec::new();
			let n = points.len();
			for i in 0..n {
				let (a, b) = (points[i], points[(i + 1) % n]);
				if (a[1] > y) != (b[1] > y) {
					intercepts.push(a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]));
				}
			}
			if intercepts.len() > 1 {
				intercepts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
				point[0] = (intercepts[0] + intercepts[1]) / 2.0;
			}
		}
		entries.push(Entry { sub: k, points, bbox: (min, max), interior: point, abs_area: a.abs(), winding: if a < 0.0 { -1 } else { 1 }, container: None, exclude: false, role: None });
	}
	entries.sort_by(|a, b| b.abs_area.partial_cmp(&a.abs_area).unwrap_or(std::cmp::Ordering::Equal));
	let inside = |w: i64| w != 0;
	for i in 0..entries.len() {
		let mut container_winding = 0;
		for j in (0..i).rev() {
			let (cmin, cmax) = entries[j].bbox;
			let (emin, emax) = entries[i].bbox;
			if !(cmin[0] <= emin[0] && emax[0] <= cmax[0] && cmin[1] <= emin[1] && emax[1] <= cmax[1]) {
				continue;
			}
			if !point_in_polygon(entries[i].interior, &entries[j].points) {
				continue;
			}
			entries[i].container = if entries[j].exclude { entries[j].container } else { Some(j) };
			container_winding = entries[j].winding;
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
		entries[i].role = Some(match entries[i].container {
			None => "outer",
			Some(c) if entries[c].role == Some("hole") => "outer",
			Some(_) => "hole",
		});
	}
	let mut shapes: Vec<Shape> = Vec::new();
	let mut shape_of: Vec<Option<usize>> = vec![None; entries.len()];
	for (i, e) in entries.iter().enumerate() {
		if e.exclude || e.role != Some("outer") {
			continue;
		}
		shapes.push(Shape { outer: sub_paths[e.sub].clone(), holes: Vec::new() });
		shape_of[i] = Some(shapes.len() - 1);
	}
	for e in &entries {
		if e.exclude || e.role != Some("hole") {
			continue;
		}
		let Some(s) = e.container.and_then(|c| shape_of[c]) else { continue };
		shapes[s].holes.push(sub_paths[e.sub].clone());
	}
	shapes
}

/// Font.generateShapes(text, size): one ShapePath per glyph, its shapes.
fn generate_shapes(text: &str, size: f64) -> Vec<Shape> {
	let data = font();
	let resolution = data.get("resolution").and_then(Value::as_f64).unwrap_or(1000.0);
	let scale = size / resolution;
	let mut offset_x = 0.0;
	let offset_y = 0.0;
	let mut shapes = Vec::new();
	let glyphs = data.get("glyphs").unwrap();
	for ch in text.chars() {
		if ch == '\n' {
			continue;
		}
		let key = ch.to_string();
		let Some(glyph) = glyphs.get(&key).or_else(|| glyphs.get("?")) else { continue };
		let mut sub_paths: Vec<Path> = Vec::new();
		if let Some(o) = glyph.get("o").and_then(Value::as_str) {
			let outline: Vec<&str> = o.split(' ').collect();
			let num = |s: &str| s.parse::<f64>().unwrap_or(f64::NAN);
			let mut i = 0;
			while i < outline.len() {
				let action = outline[i];
				i += 1;
				let mut take = || {
					let v = num(outline[i]);
					i += 1;
					v
				};
				match action {
					"m" => {
						let x = take() * scale + offset_x;
						let y = take() * scale + offset_y;
						sub_paths.push(Path { curves: Vec::new(), current: [x, y] });
					}
					"l" => {
						let x = take() * scale + offset_x;
						let y = take() * scale + offset_y;
						let p = sub_paths.last_mut().unwrap();
						p.curves.push(Curve::Line(p.current, [x, y]));
						p.current = [x, y];
					}
					"q" => {
						let cpx = take() * scale + offset_x;
						let cpy = take() * scale + offset_y;
						let cpx1 = take() * scale + offset_x;
						let cpy1 = take() * scale + offset_y;
						let p = sub_paths.last_mut().unwrap();
						p.curves.push(Curve::Quad(p.current, [cpx1, cpy1], [cpx, cpy]));
						p.current = [cpx, cpy];
					}
					"b" => {
						let cpx = take() * scale + offset_x;
						let cpy = take() * scale + offset_y;
						let cpx1 = take() * scale + offset_x;
						let cpy1 = take() * scale + offset_y;
						let cpx2 = take() * scale + offset_x;
						let cpy2 = take() * scale + offset_y;
						let p = sub_paths.last_mut().unwrap();
						p.curves.push(Curve::Cubic(p.current, [cpx1, cpy1], [cpx2, cpy2], [cpx, cpy]));
						p.current = [cpx, cpy];
					}
					_ => {}
				}
			}
		}
		offset_x += glyph.get("ha").and_then(Value::as_f64).unwrap_or(0.0) * scale;
		shapes.extend(to_shapes(&sub_paths));
	}
	shapes
}

/// ExtrudeGeometry.addShape's mergeOverlappingPoints (in place, with splice).
fn merge_overlapping_points(points: &mut Vec<V2>) {
	let threshold_sq = 1e-10 * 1e-10;
	let mut prev = points[0];
	let mut i = 1;
	while i <= points.len() {
		let ci = i % points.len();
		let cur = points[ci];
		let (dx, dy) = (cur[0] - prev[0], cur[1] - prev[1]);
		let dist_sq = dx * dx + dy * dy;
		let s = cur[0].abs().max(cur[1].abs()).max(prev[0].abs()).max(prev[1].abs());
		if dist_sq <= threshold_sq * s * s {
			points.remove(ci);
			continue;
		}
		prev = cur;
		i += 1;
	}
}

/// TextGeometry(text, { font, size, depth, curveSegments, bevelEnabled: false }).
pub fn text_geometry(text: &str, size: f64, depth: f64, curve_segments: u32) -> Geometry {
	let shapes = generate_shapes(text, size);
	let mut vertices_array: Vec<f64> = Vec::new();
	let mut uv_array: Vec<f64> = Vec::new();
	let mut groups = Vec::new();
	let steps = 1usize;
	for shape in &shapes {
		let mut vertices = shape.outer.points(curve_segments);
		let mut holes: Vec<Vec<V2>> = shape.holes.iter().map(|h| h.points(curve_segments)).collect();
		if !(area(&vertices) < 0.0) {
			vertices.reverse();
			for h in holes.iter_mut() {
				if area(h) < 0.0 {
					h.reverse();
				}
			}
		}
		merge_overlapping_points(&mut vertices);
		for h in holes.iter_mut() {
			merge_overlapping_points(h);
		}
		let mut contour = vertices.clone();
		let mut all = vertices.clone();
		for h in &holes {
			all.extend_from_slice(h);
		}
		let vlen = all.len();
		// ShapeUtils.triangulateShape: removeDupEndPts on the contour and the holes (in place), then earcut
		let drop_dup = |p: &mut Vec<V2>| {
			let l = p.len();
			if l > 2 && p[l - 1] == p[0] {
				p.pop();
			}
		};
		drop_dup(&mut contour);
		for h in holes.iter_mut() {
			drop_dup(h);
		}
		let mut flat: Vec<f64> = contour.iter().flat_map(|p| [p[0], p[1]]).collect();
		let mut hole_indices = Vec::new();
		let mut hole_index = contour.len();
		for h in &holes {
			hole_indices.push(hole_index);
			hole_index += h.len();
			flat.extend(h.iter().flat_map(|p| [p[0], p[1]]));
		}
		let faces: Vec<[u32; 3]> = earcut(&flat, &hole_indices).chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
		let mut placeholder: Vec<f64> = Vec::new();
		for p in &all {
			placeholder.extend_from_slice(&[p[0], p[1], 0.0]);
		}
		for s in 1..=steps {
			for p in &all {
				placeholder.extend_from_slice(&[p[0], p[1], depth / steps as f64 * s as f64]);
			}
		}
		let add_vertex = |out: &mut Vec<f64>, index: usize| out.extend_from_slice(&placeholder[index * 3..index * 3 + 3]);
		// lids
		let start = vertices_array.len() / 3;
		let mut f3 = |va: &mut Vec<f64>, uv: &mut Vec<f64>, a: usize, b: usize, c: usize| {
			for k in [a, b, c] {
				add_vertex(va, k);
			}
			let n = va.len() / 3;
			for k in [n - 3, n - 2, n - 1] {
				uv.extend_from_slice(&[va[k * 3], va[k * 3 + 1]]);
			}
		};
		for face in &faces {
			f3(&mut vertices_array, &mut uv_array, face[2] as usize, face[1] as usize, face[0] as usize);
		}
		for face in &faces {
			f3(&mut vertices_array, &mut uv_array, face[0] as usize + vlen * steps, face[1] as usize + vlen * steps, face[2] as usize + vlen * steps);
		}
		let count = vertices_array.len() / 3 - start;
		groups.push((start as u32, count as u32, 0));
		// side walls
		let start = vertices_array.len() / 3;
		let mut sidewalls = |va: &mut Vec<f64>, uv: &mut Vec<f64>, ring_len: usize, layeroffset: usize| {
			let mut i = ring_len as i64;
			loop {
				i -= 1;
				if i < 0 {
					break;
				}
				let j = i as usize;
				let k = if i - 1 < 0 { ring_len - 1 } else { (i - 1) as usize };
				for s in 0..steps {
					let (slen1, slen2) = (vlen * s, vlen * (s + 1));
					let (a, b, c, d) = (layeroffset + j + slen1, layeroffset + k + slen1, layeroffset + k + slen2, layeroffset + j + slen2);
					for idx in [a, b, d, b, c, d] {
						add_vertex(va, idx);
					}
					let n = va.len() / 3;
					let (ia, ib, ic, id) = (n - 6, n - 3, n - 2, n - 1);
					let p = |k: usize| [va[k * 3], va[k * 3 + 1], va[k * 3 + 2]];
					let (pa, pb, pc, pd) = (p(ia), p(ib), p(ic), p(id));
					let uvs = if (pa[1] - pb[1]).abs() < (pa[0] - pb[0]).abs() {
						[[pa[0], 1.0 - pa[2]], [pb[0], 1.0 - pb[2]], [pc[0], 1.0 - pc[2]], [pd[0], 1.0 - pd[2]]]
					} else {
						[[pa[1], 1.0 - pa[2]], [pb[1], 1.0 - pb[2]], [pc[1], 1.0 - pc[2]], [pd[1], 1.0 - pd[2]]]
					};
					for u in [uvs[0], uvs[1], uvs[3], uvs[1], uvs[2], uvs[3]] {
						uv.extend_from_slice(&u);
					}
				}
			}
		};
		let mut layeroffset = 0;
		sidewalls(&mut vertices_array, &mut uv_array, contour.len(), layeroffset);
		layeroffset += contour.len();
		for h in &holes {
			sidewalls(&mut vertices_array, &mut uv_array, h.len(), layeroffset);
			layeroffset += h.len();
		}
		let count = vertices_array.len() / 3 - start;
		groups.push((start as u32, count as u32, 1));
	}
	let mut g = super::three_geometry::buffer_geometry(&vertices_array, None);
	g.uv = uv_array.chunks(2).map(|c| [c[0] as f32, c[1] as f32]).collect();
	g.groups = groups;
	let mut g = g.compute_vertex_normals();
	g.kind = "TextGeometry";
	g
}
