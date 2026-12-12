//! `src/sculpt-report.js` (231 lines). Lane shapes-recipe.
//! The build report and surface report the object tool answers with (text the model reads: byte for byte).

use crate::buffer::Mat4;
use crate::cutters::cuts_away;
use crate::matrix::{apply_matrix, invert_rigid, multiply};
use crate::noise::SCULPT_MIRROR_SUFFIX;
use crate::part_fields::SEE_THROUGH_PRESETS;
use crate::recipe::{drawn_part_box, expand_sculpt_parts, part_matrix};
use crate::recipe_read::{hypot, js_len, js_max, js_min, js_rem, js_round, js_slice, max_of, min_of, num, size_of};
use crate::repeat::repeat_copies;
use crate::shapes::shape_spec;
use crate::Json;

const GAP: f64 = 0.01;
const MAX_IDS: usize = 5;
const MAX_LENGTH: usize = 400;

fn shape(part: &Json) -> &str {
	part.get("shape").and_then(Json::as_str).unwrap_or("")
}

fn op(part: &Json) -> Option<&str> {
	part.get("op").and_then(Json::as_str)
}

fn id(part: &Json) -> String {
	crate::recipe_read::js_to_string(part.get("id"))
}

/// `solids(parts)`: drawn parts and union parts, a union part in its parent's look.
fn solids(parts: &[Json]) -> Vec<Json> {
	parts
		.iter()
		.filter(|p| !cuts_away(p))
		.map(|part| {
			if op(part) != Some("union") {
				return part.clone();
			}
			let parent = part.get("parent").and_then(Json::as_str).and_then(|pid| parts.iter().rev().find(|p| p.get("id").and_then(Json::as_str) == Some(pid)));
			let mut copy = part.clone();
			// { ...part, material: parent?.material, finish: parent?.finish }: undefined reads as no preset
			match parent.and_then(|p| p.get("material")) {
				Some(m) => copy.set("material", m.clone()),
				None => {
					copy.remove("material");
				}
			}
			match parent.and_then(|p| p.get("finish")) {
				Some(f) => copy.set("finish", f.clone()),
				None => {
					copy.remove("finish");
				}
			}
			copy
		})
		.collect()
}

/// Centimetres: `Math.round(value * 100) / 100 || 0`.
fn cm(value: f64) -> f64 {
	let v = js_round(value * 100.0) / 100.0;
	if v == 0.0 || v.is_nan() {
		0.0
	} else {
		v
	}
}

/// How much of a shape's box counts as solid inside.
fn solid_share(shape: &str) -> Option<f64> {
	match shape {
		"box" => Some(1.0),
		"extrude" => Some(0.9),
		"cylinder" | "blob" | "lathe" => Some(0.7),
		"loft" => Some(0.75),
		"convex" => Some(0.6),
		_ => None,
	}
}

fn corners(part: &Json) -> Vec<[f64; 3]> {
	let [sx, sy, sz] = size_of(part).map(|v| v / 2.0);
	let mut out = Vec::with_capacity(8);
	for x in [-sx, sx] {
		for y in [-sy, sy] {
			for z in [-sz, sz] {
				out.push([x, y, z]);
			}
		}
	}
	out
}

type Box3 = ([f64; 3], [f64; 3]);

fn near(a: &Box3, b: &Box3) -> bool {
	(0..3).all(|axis| a.0[axis] <= b.1[axis] + GAP && b.0[axis] <= a.1[axis] + GAP)
}

/// Whether every copy of `part` sits inside `other`'s solid box (other is one copy).
fn inside(part: &Json, other: &Json, same: bool) -> bool {
	let Some(solid) = solid_share(shape(other)) else { return false };
	if crate::recipe_read::truthy(other.get("repeat")) || same {
		return false;
	}
	let to_other = invert_rigid(&part_matrix(other));
	let limit = size_of(other).map(|v| (v / 2.0) * solid);
	let pm = part_matrix(part);
	let cs = corners(part);
	repeat_copies(part).iter().all(|copy| {
		let matrix = multiply(&to_other, &multiply(&pm, copy));
		cs.iter().all(|c| {
			let p = apply_matrix(&matrix, *c);
			(0..3).all(|axis| p[axis].abs() <= limit[axis])
		})
	})
}

fn shown(ids: &[String]) -> Vec<&String> {
	ids.iter().filter(|id| !(id.ends_with(SCULPT_MIRROR_SUFFIX) && ids.iter().any(|o| *o == id[..id.len() - SCULPT_MIRROR_SUFFIX.len()]))).collect()
}

/// Flagged ids, a mirrored copy folded into its source when both are flagged.
fn list(ids: &[String]) -> String {
	let shown = shown(ids);
	let more = shown.len() as isize - MAX_IDS as isize;
	let head: Vec<&str> = shown.iter().take(MAX_IDS).map(|s| s.as_str()).collect();
	head.join(", ") + &if more > 0 { format!(" +{more} more") } else { String::new() }
}

/// `sculptBuildReport(recipe, limit = MAX_LENGTH)`.
pub fn sculpt_build_report(recipe: &Json, limit: Option<usize>) -> String {
	let limit = limit.unwrap_or(MAX_LENGTH);
	let drawn = solids(&expand_sculpt_parts(recipe));
	let boxes: Vec<Box3> = drawn.iter().map(drawn_part_box).collect();
	let min = [0, 1, 2].map(|axis| cm(min_of(boxes.iter().map(|b| b.0[axis]))));
	let max = [0, 1, 2].map(|axis| cm(max_of(boxes.iter().map(|b| b.1[axis]))));
	let span = ["x", "y", "z"].iter().enumerate().map(|(i, axis)| format!("{axis} {}..{}", num(min[i]), num(max[i]))).collect::<Vec<_>>().join(", ");
	let floating: Vec<String> = if drawn.len() < 2 {
		Vec::new()
	} else {
		(0..drawn.len()).filter(|&i| !boxes.iter().enumerate().any(|(j, b)| j != i && near(&boxes[i], b))).map(|i| id(&drawn[i])).collect()
	};
	let hidden: Vec<String> = (0..drawn.len()).filter(|&i| (0..drawn.len()).any(|j| inside(&drawn[i], &drawn[j], i == j))).map(|i| id(&drawn[i])).collect();
	let below: Vec<String> = (0..drawn.len()).filter(|&i| boxes[i].0[1] < -GAP).map(|i| id(&drawn[i])).collect();
	let mut listed: Vec<String> = [("floating (touch nothing)", &floating), ("hidden inside another part", &hidden), ("below the floor", &below)]
		.iter()
		.filter(|(_, ids)| !ids.is_empty())
		.map(|(label, ids)| format!("{label}: {}", list(ids)))
		.collect();
	if min[1] > GAP {
		listed.push(format!("lowest point is {} m above the base (y 0): lower the parts so it stands", num(min[1])));
	}
	let listed = listed.join("; ");
	let verdict = if listed.is_empty() { "no floating, hidden or below-floor parts".to_string() } else { listed };
	let flagged = format!("Box check: {verdict}.");
	let text = format!("{flagged} Spans {span} m.");
	if js_len(&text) <= limit {
		return text;
	}
	if js_len(&flagged) <= limit {
		flagged
	} else {
		format!("{}…", js_slice(&flagged, limit.saturating_sub(1)))
	}
}

const PLATE: f64 = 0.2;
const GRID: f64 = 48.0;
const MAX_SEE: usize = 3;
const MAX_PLATES: usize = 4;
const SURFACE_LENGTH: usize = 279;
const VIEWS: [(&str, usize); 3] = [("front-back", 2), ("left-right", 0), ("top", 1)];
const HEADINGS: [&str; 8] = ["front", "front-left", "left", "back-left", "back", "back-right", "right", "front-right"];
const DEG: f64 = 180.0 / std::f64::consts::PI;

fn see_through(part: &Json) -> bool {
	part.get("material").and_then(Json::as_str).is_some_and(|m| SEE_THROUGH_PRESETS.contains(&m))
}

fn linear(m: &Mat4, [x, y, z]: [f64; 3]) -> [f64; 3] {
	[0, 1, 2].map(|r| m[r] * x + m[4 + r] * y + m[8 + r] * z)
}

/// The inverse of an affine matrix (rotation and uniform scale).
fn invert_affine(m: &Mat4) -> Mat4 {
	let (a, b, c, d, e, f, g, h, i) = (m[0], m[4], m[8], m[1], m[5], m[9], m[2], m[6], m[10]);
	let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
	let r = [
		(e * i - f * h) / det,
		(c * h - b * i) / det,
		(b * f - c * e) / det,
		(f * g - d * i) / det,
		(a * i - c * g) / det,
		(c * d - a * f) / det,
		(d * h - e * g) / det,
		(b * g - a * h) / det,
		(a * e - b * d) / det,
	];
	let mut out = [r[0], r[3], r[6], 0.0, r[1], r[4], r[7], 0.0, r[2], r[5], r[8], 0.0, 0.0, 0.0, 0.0, 1.0];
	let t = linear(&out, [m[12], m[13], m[14]]);
	out[12] = -t[0];
	out[13] = -t[1];
	out[14] = -t[2];
	out
}

type Span = [f64; 2];

/// The line o + t d inside |local[axis]| <= half[axis] for the given axes, as [t0, t1], or None.
fn slab(o: [f64; 3], d: [f64; 3], half: &[f64], axes: &[usize]) -> Option<Span> {
	let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
	for &axis in axes {
		if d[axis].abs() < 1e-12 {
			if o[axis].abs() > half[axis] {
				return None;
			}
			continue;
		}
		let a = (-half[axis] - o[axis]) / d[axis];
		let b = (half[axis] - o[axis]) / d[axis];
		lo = js_max(lo, js_min(a, b));
		hi = js_min(hi, js_max(a, b));
	}
	if hi > lo {
		Some([lo, hi])
	} else {
		None
	}
}

fn minus(spans: Vec<Span>, cut: Option<Span>) -> Vec<Span> {
	let Some(cut) = cut else { return spans };
	spans.into_iter().flat_map(|[a, b]| [[a, js_min(b, cut[0])], [js_max(a, cut[1]), b]]).filter(|[x, y]| *y > *x + 1e-9).collect()
}

fn within(spans: &[Span], keep: Option<Span>) -> Vec<Span> {
	let Some(keep) = keep else { return Vec::new() };
	spans.iter().map(|[a, b]| [js_max(*a, keep[0]), js_min(*b, keep[1])]).filter(|[x, y]| *y > *x + 1e-9).collect()
}

/// A box (and its hole) the sight lines meet: one per drawn copy, in the object frame.
struct Solid {
	inverse: Mat4,
	half: [f64; 3],
	hole: Option<([f64; 2], [f64; 2])>,
}

impl Solid {
	fn new(part: &Json, matrix: &Mat4) -> Solid {
		let inverse = invert_affine(matrix);
		let corners = shape_spec(shape(part)).and_then(|s| s.hole).and_then(|h| h(part));
		let hole = corners.map(|c| {
			let range = |axis: usize| (min_of(c.iter().map(|p| p[axis])), max_of(c.iter().map(|p| p[axis])));
			let (x, y) = (range(0), range(1));
			([(x.1 - x.0) / 2.0, (y.1 - y.0) / 2.0], [(x.0 + x.1) / 2.0, (y.0 + y.1) / 2.0])
		});
		Solid { inverse, half: size_of(part).map(|v| v / 2.0), hole }
	}
	fn span(&self, o: [f64; 3], d: [f64; 3]) -> Vec<Span> {
		let lo = apply_matrix(&self.inverse, o);
		let ld = linear(&self.inverse, d);
		match slab(lo, ld, &self.half, &[0, 1, 2]) {
			Some(b) => {
				let cut = self.hole.and_then(|(half, mid)| slab([lo[0] - mid[0], lo[1] - mid[1], lo[2]], ld, &half, &[0, 1]));
				minus(vec![b], cut)
			}
			None => Vec::new(),
		}
	}
}

struct Body {
	id: String,
	clear: bool,
	b: Box3,
	copies: Vec<Solid>,
	cuts: Vec<(bool, Solid)>,
}

impl Body {
	fn spans(&self, o: [f64; 3], d: [f64; 3]) -> bool {
		self.copies.iter().any(|copy| {
			let mut left = copy.span(o, d);
			for (intersect, span) in &self.cuts {
				let pieces = span.span(o, d);
				left = if *intersect { pieces.iter().flat_map(|piece| within(&left, Some(*piece))).collect() } else { pieces.into_iter().fold(left, |l, piece| minus(l, Some(piece))) };
			}
			!left.is_empty()
		})
	}
}

fn at_of(part: &Json) -> f64 {
	crate::recipe_read::f(part, "at")
}

/// `{ share per view, the see-through ids seen alone ranked by cells }`.
fn sight_lines(drawn: &[Json], cutters: &[&Json]) -> (Vec<(&'static str, f64)>, Vec<String>) {
	let bodies: Vec<Body> = drawn
		.iter()
		.filter(|p| shape(p) != "scatter")
		.map(|part| {
			let cuts = cutters
				.iter()
				.filter(|cutter| {
					let cparent = cutter.get("parent").and_then(Json::as_str);
					if op(part) == Some("union") {
						cparent.is_some() && cparent == part.get("parent").and_then(Json::as_str) && at_of(cutter) > at_of(part)
					} else {
						cparent.is_some() && cparent == part.get("id").and_then(Json::as_str)
					}
				})
				.map(|cutter| (op(cutter) == Some("intersect"), Solid::new(cutter, &part_matrix(cutter))))
				.collect();
			let pm = part_matrix(part);
			let copies = repeat_copies(part).iter().map(|copy| Solid::new(part, &multiply(&pm, copy))).collect();
			Body { id: id(part), clear: see_through(part), b: drawn_part_box(part), copies, cuts }
		})
		.collect();
	let min = [0, 1, 2].map(|axis| min_of(bodies.iter().map(|b| b.b.0[axis])));
	let max = [0, 1, 2].map(|axis| max_of(bodies.iter().map(|b| b.b.1[axis])));
	let mut via: Vec<(String, usize)> = Vec::new();
	let shares = VIEWS
		.iter()
		.map(|&(name, along)| {
			let uv: Vec<usize> = (0..3).filter(|&a| a != along).collect();
			let (u, v) = (uv[0], uv[1]);
			let cell = if bodies.is_empty() { 0.0 } else { js_max(max[u] - min[u], max[v] - min[v]) / GRID };
			let mut d = [0.0; 3];
			d[along] = 1.0;
			let (mut outline, mut alone) = (0usize, 0usize);
			let mut i = 0.0;
			while cell > 0.0 && i < libm::ceil((max[u] - min[u]) / cell - 1e-9) {
				let mut j = 0.0;
				while j < libm::ceil((max[v] - min[v]) / cell - 1e-9) {
					let mut o = [0.0; 3];
					o[u] = min[u] + (i + 0.5) * cell;
					o[v] = min[v] + (j + 0.5) * cell;
					j += 1.0;
					let met: Vec<&Body> = bodies.iter().filter(|b| b.b.0[u] <= o[u] && o[u] <= b.b.1[u] && b.b.0[v] <= o[v] && o[v] <= b.b.1[v] && b.spans(o, d)).collect();
					if met.is_empty() {
						continue;
					}
					outline += 1;
					if met.iter().any(|b| !b.clear) {
						continue;
					}
					alone += 1;
					for body in met {
						match via.iter_mut().find(|(id, _)| *id == body.id) {
							Some(row) => row.1 += 1,
							None => via.push((body.id.clone(), 1)),
						}
					}
				}
				i += 1.0;
			}
			(name, if outline > 0 { alone as f64 / outline as f64 } else { 0.0 })
		})
		.collect();
	via.sort_by(|a, b| b.1.cmp(&a.1));
	(shares, via.into_iter().map(|(id, _)| id).collect())
}

fn percent(share: f64) -> String {
	if share > 0.0 && share < 0.005 {
		"<1%".into()
	} else {
		format!("{}%", num(js_round(share * 100.0)))
	}
}

struct Plate {
	id: String,
	area: f64,
	text: String,
}

/// A plate's tilt from level and where its upper face looks, per drawn copy; None for a part that is not thin.
fn plate_of(part: &Json) -> Option<Plate> {
	let size = size_of(part);
	let mut order = [0usize, 1, 2];
	order.sort_by(|&a, &b| (size[a] - size[b]).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	let thin = order[0];
	if shape(part) == "scatter" || size[thin] > PLATE * size[order[1]] {
		return None;
	}
	let mut said: Vec<String> = Vec::new();
	let mut tilts = Vec::new();
	let pm = part_matrix(part);
	for copy in repeat_copies(part) {
		let m = multiply(&pm, &copy);
		let n = [m[thin * 4], m[thin * 4 + 1], m[thin * 4 + 2]];
		let length = {
			let l = hypot(&n);
			if l == 0.0 || l.is_nan() {
				1.0
			} else {
				l
			}
		};
		let sign = if n[1] < 0.0 { -1.0 } else { 1.0 };
		let up = n.map(|value| (value / length) * sign);
		let tilt = js_round(cc_doc::math::acos(js_min(1.0, up[1])) * DEG);
		let k = js_rem(js_rem(js_round((cc_doc::math::atan2(up[0], up[2]) * DEG) / 45.0), 8.0) + 8.0, 8.0);
		// HEADINGS[k] of the JS: a NaN index (a NaN normal) reads `undefined`
		let heading = |i: f64| if i.is_nan() { "undefined" } else { HEADINGS[i as usize] };
		let text = if tilt == 0.0 {
			"0° up".to_string()
		} else if tilt == 90.0 {
			format!("90° {}/{}", heading(js_rem(k, 4.0)), heading(js_rem(k, 4.0) + 4.0))
		} else {
			format!("{}° {}", num(tilt), heading(k))
		};
		if !said.contains(&text) {
			said.push(text);
		}
		tilts.push(tilt);
	}
	let (low, high) = (min_of(tilts.iter().copied()), max_of(tilts.iter().copied()));
	let text = if said.len() == 1 {
		said[0].clone()
	} else if low == high {
		format!("{}° toward {} headings", num(low), said.len())
	} else {
		format!("{}-{}° varies", num(low), num(high))
	};
	Some(Plate { id: id(part), area: size[order[1]] * size[order[2]], text })
}

/// The ids, a mirrored copy folded into its source when both are named, at most `count`, the rest counted.
fn named(ids: &[String], count: usize) -> String {
	let shown = shown(ids);
	if count == 0 {
		return format!("{} {}", shown.len(), if shown.len() == 1 { "part" } else { "parts" });
	}
	let more = shown.len() as isize - count as isize;
	let head: Vec<&str> = shown.iter().take(count).map(|s| s.as_str()).collect();
	head.join(", ") + &if more > 0 { format!(" +{more} more") } else { String::new() }
}

const FITS: [(usize, usize, usize); 8] = [(MAX_SEE, 2, MAX_PLATES), (MAX_SEE, 2, 3), (2, 2, 3), (2, 1, 2), (1, 1, 2), (1, 1, 1), (1, 0, 1), (1, 0, 0)];

/// `sculptSurfaceReport(recipe, limit = SURFACE_LENGTH)`.
pub fn sculpt_surface_report(recipe: &Json, limit: Option<usize>) -> String {
	let limit = limit.unwrap_or(SURFACE_LENGTH);
	let parts: Vec<Json> = expand_sculpt_parts(recipe)
		.into_iter()
		.enumerate()
		.map(|(at, mut p)| {
			p.set("at", Json::Num(at as f64));
			p
		})
		.collect();
	let drawn = solids(&parts);
	let clear: Vec<String> = drawn.iter().filter(|p| see_through(p)).map(id).collect();
	let thin: Vec<Plate> = drawn.iter().filter_map(plate_of).collect();
	let sources: Vec<&String> = thin.iter().map(|r| &r.id).collect();
	let mut plates: Vec<&Plate> = thin.iter().filter(|r| !(r.id.ends_with(SCULPT_MIRROR_SUFFIX) && sources.iter().any(|s| **s == r.id[..r.id.len() - SCULPT_MIRROR_SUFFIX.len()]))).collect();
	plates.sort_by(|a, b| (b.area - a.area).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	if clear.is_empty() && plates.is_empty() {
		return String::new();
	}
	let sight = if clear.is_empty() {
		None
	} else {
		let cutters: Vec<&Json> = parts.iter().filter(|p| cuts_away(p)).collect();
		Some(sight_lines(&drawn, &cutters))
	};
	let see = |count: usize, via: usize| -> String {
		let Some((shares, via_ids)) = &sight else { return String::new() };
		let views = shares.iter().map(|(name, share)| format!("{name} {}", percent(*share))).collect::<Vec<_>>().join(", ");
		let via_text = if via_ids.is_empty() { String::new() } else { format!(", via {}", named(via_ids, via)) };
		format!("see-through parts {}; outline seen through them only (boxes): {views}{via_text}.", named(&clear, count))
	};
	let plate = |count: usize| -> String {
		if plates.is_empty() {
			return String::new();
		}
		let rows: Vec<String> = plates.iter().take(count).map(|r| format!("{} {}", r.id, r.text)).collect();
		let more = plates.len() as isize - rows.len() as isize;
		let body = if count > 0 {
			format!("{}{}", rows.join(", "), if more > 0 { format!(" +{more} more") } else { String::new() })
		} else {
			format!("{} {}", plates.len(), if plates.len() == 1 { "part" } else { "parts" })
		};
		format!("Plates (tilt from level, upper face toward): {body}.")
	};
	let mut text = String::new();
	for (s, v, p) in FITS {
		let pieces: Vec<String> = [see(s, v), plate(p)].into_iter().filter(|t| !t.is_empty()).collect();
		text = format!("Surface check: {}", pieces.join(" "));
		if js_len(&text) <= limit {
			return text;
		}
	}
	format!("{}…", js_slice(&text, limit.saturating_sub(1)))
}
