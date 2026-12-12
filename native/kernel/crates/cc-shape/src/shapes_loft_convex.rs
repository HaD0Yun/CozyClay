//! `src/sculpt-shapes-loft-convex.js` (218 lines). Lane shapes-recipe.
//! loft and convex: their readers, mirrors and samples, and the convex hull's input points.

use crate::loft_rings::{loft_rings, signed_area};
use crate::noise::SeededRandom;
use crate::recipe_read::{hypot, is_finite_number, is_integer, js_keys, js_max, js_min, max_of, min_of, nums, num, points3, read_unit, size_of, stringify, tidy, RecipeError};
use crate::shapes::ShapeSpec;
use crate::Json;
use std::f64::consts::PI;

const LOFT_SECTIONS: (usize, usize) = (2, 12);
const OUTLINE_POINTS: (usize, usize) = (3, 24);
const CONVEX_POINTS: (usize, usize) = (4, 48);
const FACET_COUNTS: (f64, f64) = (6.0, 40.0);
const DEFAULT_FACETS: f64 = 16.0;
const SECTION_ROUNDNESS: f64 = 0.25;
/// A hull thinner than this (as a fraction of size) in any direction is flat.
const MIN_DEPTH: f64 = 0.02;
const MAX_SEED: f64 = 2147483647.0;

fn read_number(value: Option<&Json>, path: &str, min: f64, max: f64) -> Result<f64, RecipeError> {
	match value.and_then(Json::as_finite) {
		Some(x) if !(x < min || x > max) => Ok(tidy(x)),
		_ => Err(RecipeError::new(path, format!("must be a number from {} to {}, got {}", num(min), num(max), stringify(value)))),
	}
}

fn read_boolean(value: Option<&Json>, path: &str, fallback: bool) -> Result<bool, RecipeError> {
	match value {
		None => Ok(fallback),
		Some(Json::Bool(b)) => Ok(*b),
		Some(_) => Err(RecipeError::new(path, "must be true or false")),
	}
}

fn read_list<'a>(value: Option<&'a Json>, path: &str, (min, max): (usize, usize), what: &str) -> Result<&'a [Json], RecipeError> {
	let list = value.and_then(Json::as_arr);
	match list {
		Some(l) if l.len() >= min && l.len() <= max => Ok(l),
		_ => {
			let got = match list {
				Some(l) => l.len().to_string(),
				None => stringify(value),
			};
			Err(RecipeError::new(path, format!("must be {min}-{max} {what}, got {got}")))
		}
	}
}

fn read_point(value: &Json, path: &str, axes: &[&str]) -> Result<Vec<f64>, RecipeError> {
	let items = value.as_arr().filter(|a| a.len() == axes.len() && a.iter().all(is_finite_number));
	let Some(items) = items else {
		return Err(RecipeError::new(path, format!("must be [{}] fractions of size, got {}", axes.join(", "), stringify(Some(value)))));
	};
	items.iter().enumerate().map(|(k, c)| read_number(Some(c), &format!("{path}[{k}]"), -0.5, 0.5)).collect()
}

fn cross2(o: &[f64], a: &[f64], b: &[f64]) -> f64 {
	(a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// An outline that crosses itself has no inside to skin.
fn crossing_edges(points: &[Vec<f64>]) -> Option<(usize, usize)> {
	let n = points.len();
	for i in 0..n {
		for j in i + 2..n {
			if i == 0 && j == n - 1 {
				continue;
			}
			let (a, b, c, d) = (&points[i], &points[(i + 1) % n], &points[j], &points[(j + 1) % n]);
			if cross2(a, b, c) * cross2(a, b, d) < 0.0 && cross2(c, d, a) * cross2(c, d, b) < 0.0 {
				return Some((i, j));
			}
		}
	}
	None
}

fn read_section(raw: &Json, path: &str) -> Result<Json, RecipeError> {
	if !matches!(raw, Json::Obj(_)) {
		return Err(RecipeError::new(path, "must be { y, points } or { y, w, d }"));
	}
	let outline = raw.get("points").is_some();
	let allowed: &[&str] = if outline { &["y", "points"] } else { &["y", "w", "d", "x", "z", "roundness"] };
	for key in js_keys(raw) {
		if !allowed.contains(&key) {
			return Err(RecipeError::new(format!("{path}.{key}"), "unknown key (a section is { y, points } or { y, w, d, x, z, roundness })"));
		}
	}
	let y = read_number(raw.get("y"), &format!("{path}.y"), 0.0, 1.0)?;
	if outline {
		let list = read_list(raw.get("points"), &format!("{path}.points"), OUTLINE_POINTS, "[x, z] points")?;
		let mut points = Vec::new();
		for (i, point) in list.iter().enumerate() {
			points.push(read_point(point, &format!("{path}.points[{i}]"), &["x", "z"])?);
		}
		if let Some((a, b)) = crossing_edges(&points) {
			return Err(RecipeError::new(format!("{path}.points"), format!("edges {a} and {b} cross; list the outline in order around the section")));
		}
		let ring: Vec<[f64; 2]> = points.iter().map(|p| [p[0], p[1]]).collect();
		if signed_area(&ring).abs() < 1e-6 {
			return Err(RecipeError::new(format!("{path}.points"), "the outline encloses no area"));
		}
		return Ok(Json::obj(vec![("y", Json::Num(y)), ("points", Json::Arr(points.iter().map(|p| nums(p)).collect()))]));
	}
	let w = read_number(raw.get("w"), &format!("{path}.w"), 0.01, 1.0)?;
	let d = read_number(raw.get("d"), &format!("{path}.d"), 0.01, 1.0)?;
	let mut section = Json::obj(vec![("y", Json::Num(y)), ("w", Json::Num(w)), ("d", Json::Num(d))]);
	for (key, span, span_value) in [("x", "w", w), ("z", "d", d)] {
		let value = read_unit(raw.get(key), &format!("{path}.{key}"), 0.0, -0.5, 0.5)?;
		section.set(key, Json::Num(value));
		if value.abs() + span_value / 2.0 > 0.5 + 1e-9 {
			return Err(RecipeError::new(format!("{path}.{key}"), format!("the section reaches past the part's side: |{key}| + {span}/2 must be at most 0.5")));
		}
	}
	section.set("roundness", Json::Num(read_unit(raw.get("roundness"), &format!("{path}.roundness"), SECTION_ROUNDNESS, 0.0, 1.0)?));
	Ok(section)
}

fn read_sections(value: Option<&Json>, at: &str) -> Result<Vec<Json>, RecipeError> {
	let path = format!("{at}.sections");
	let list = read_list(value, &path, LOFT_SECTIONS, "sections")?;
	let mut sections = Vec::new();
	for (k, s) in list.iter().enumerate() {
		sections.push(read_section(s, &format!("{path}[{k}]"))?);
	}
	let y = |s: &Json| crate::recipe_read::f(s, "y");
	for k in 1..sections.len() {
		if y(&sections[k]) <= y(&sections[k - 1]) {
			return Err(RecipeError::new(format!("{path}[{k}].y"), "must be above the section before it (sections run bottom to top)"));
		}
	}
	if y(&sections[0]) != 0.0 || y(&sections[sections.len() - 1]) != 1.0 {
		return Err(RecipeError::new(path, "the first section must sit at y 0 and the last at y 1 (size[1] is the loft's full height)"));
	}
	Ok(sections)
}

type V3 = [f64; 3];

/// Points [x, y, z] that span no volume would hull into a flat, broken mesh.
fn hull_depth(points: &[V3]) -> f64 {
	let sub = |a: V3, b: V3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
	let cross = |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
	let length = |a: V3| hypot(&a);
	let spread = |k: usize| max_of(points.iter().map(|p| p[k])) - min_of(points.iter().map(|p| p[k]));
	let axis = [1, 2].iter().fold(0, |best, &k| if spread(k) > spread(best) { k } else { best });
	let a = points[1..].iter().fold(points[0], |best, &p| if p[axis] < best[axis] { p } else { best });
	let b = points[1..].iter().fold(points[0], |best, &p| if p[axis] > best[axis] { p } else { best });
	let line = sub(b, a);
	let or_one = |x: f64| if x == 0.0 || x.is_nan() { 1.0 } else { x };
	let off = |p: V3| length(cross(line, sub(p, a))) / or_one(length(line));
	let c = points[1..].iter().fold(points[0], |best, &p| if off(p) > off(best) { p } else { best });
	let normal = cross(line, sub(c, a));
	let plane = |p: V3| {
		let s = sub(p, a);
		(0.0 + s[0] * normal[0] + s[1] * normal[1] + s[2] * normal[2]).abs() / or_one(length(normal))
	};
	min_of([length(line), off(c), max_of(points.iter().map(|&p| plane(p)))])
}

/// A rock of about `facetCount` triangles (mulberry32 stream of the seed).
fn rock_points(seed: f64, facet_count: f64) -> Vec<V3> {
	let mut random = SeededRandom::new(seed);
	let count = libm::floor(facet_count / 2.0) as usize + 2;
	let tilt = cc_doc::math::acos(1.0 - 2.0 * random.next());
	let spin = 2.0 * PI * random.next();
	let golden = PI * (3.0 - libm::sqrt(5.0));
	let mut raw = Vec::with_capacity(count);
	let countf = count as f64;
	for i in 0..count {
		let fi = i as f64;
		let y = js_max(-1.0, js_min(1.0, 1.0 - (2.0 * (fi + 0.5)) / countf + (random.next() - 0.5) / countf));
		let angle = fi * golden + (random.next() - 0.5) * golden * 0.5;
		let ring = libm::sqrt(1.0 - y * y);
		let radius = 0.88 + 0.12 * random.next();
		let (x0, y0, z0) = (cc_doc::math::cos(angle) * ring, y, cc_doc::math::sin(angle) * ring);
		let (y1, z1) = (y0 * cc_doc::math::cos(tilt) - z0 * cc_doc::math::sin(tilt), y0 * cc_doc::math::sin(tilt) + z0 * cc_doc::math::cos(tilt));
		raw.push([(x0 * cc_doc::math::cos(spin) + z1 * cc_doc::math::sin(spin)) * radius, y1 * radius, (z1 * cc_doc::math::cos(spin) - x0 * cc_doc::math::sin(spin)) * radius]);
	}
	let ranges: Vec<(f64, f64)> = (0..3).map(|k| (min_of(raw.iter().map(|p| p[k])), max_of(raw.iter().map(|p| p[k])))).collect();
	raw.iter().map(|p| [0, 1, 2].map(|k| tidy((p[k] - (ranges[k].0 + ranges[k].1) / 2.0) / (ranges[k].1 - ranges[k].0)))).collect()
}

fn convex_fractions(part: &Json) -> Vec<V3> {
	match part.get("points") {
		Some(p) if !p.is_null() => points3(Some(p)),
		_ => rock_points(crate::recipe_read::f(part, "seed"), crate::recipe_read::f(part, "facetCount")),
	}
}

/// `convexPoints(part)`: the points the convex shape hulls, in metres. Shared boundary: lane shapes-cut (convex
/// geometry).
pub fn convex_points(part: &Json) -> Vec<[f64; 3]> {
	let size = size_of(part);
	convex_fractions(part).into_iter().map(|p| [p[0] * size[0], p[1] * size[1], p[2] * size[2]]).collect()
}

fn loft_read(raw: &Json, part: &mut Json, at: &str, _notes: &mut Vec<String>) -> Result<(), RecipeError> {
	let sections = read_sections(raw.get("sections"), at)?;
	part.set("sections", Json::Arr(sections));
	let smooth = read_boolean(raw.get("smooth"), &format!("{at}.smooth"), true)?;
	part.set("smooth", Json::Bool(smooth));
	Ok(())
}

fn loft_mirror(copy: &mut Json) {
	let sections: Vec<Json> = copy
		.get("sections")
		.and_then(Json::as_arr)
		.unwrap_or(&[])
		.iter()
		.map(|section| match section.get("points") {
			Some(p) if crate::recipe_read::truthy(Some(p)) => {
				let mut points: Vec<Json> = crate::recipe_read::points2(Some(p)).into_iter().map(|[x, z]| nums(&[tidy(-x), z])).collect();
				points.reverse();
				Json::obj(vec![("y", section.get("y").cloned().unwrap_or(Json::Null)), ("points", Json::Arr(points))])
			}
			_ => {
				let mut s = section.clone();
				s.set("x", Json::Num(tidy(-crate::recipe_read::f(section, "x"))));
				s
			}
		})
		.collect();
	copy.set("sections", Json::Arr(sections));
}

/// One hull per span, so a waist between two wide sections stays a waist.
fn loft_samples(part: &Json) -> Vec<Vec<[f64; 3]>> {
	let rings = loft_rings(part);
	let at = &rings.at;
	at.iter().skip(1).enumerate().map(|(k, &end)| rings.rings[at[k]..end + 1].iter().flatten().copied().collect()).collect()
}

pub const LOFT: ShapeSpec = ShapeSpec { keys: &["sections", "smooth"], read: loft_read, mirror: Some(loft_mirror), samples: loft_samples, hole: None };

fn convex_read(raw: &Json, part: &mut Json, at: &str, _notes: &mut Vec<String>) -> Result<(), RecipeError> {
	let has = |key: &str| raw.get(key).is_some_and(|v| !v.is_null());
	if has("points") == has("seed") {
		return Err(RecipeError::new(format!("{at}.points"), "give either points: [[x, y, z]...] or seed (a random rock), not both"));
	}
	if has("points") {
		if has("facetCount") && !raw.get("seed").is_some_and(Json::is_null) {
			return Err(RecipeError::new(format!("{at}.facetCount"), "applies to a seeded rock; points already set the facets"));
		}
		let list = read_list(raw.get("points"), &format!("{at}.points"), CONVEX_POINTS, "[x, y, z] points")?;
		let mut points = Vec::new();
		for (i, point) in list.iter().enumerate() {
			points.push(read_point(point, &format!("{at}.points[{i}]"), &["x", "y", "z"])?);
		}
		part.set("points", Json::Arr(points.iter().map(|p| nums(p)).collect()));
		let v3: Vec<V3> = points.iter().map(|p| [p[0], p[1], p[2]]).collect();
		if hull_depth(&v3) < MIN_DEPTH {
			return Err(RecipeError::new(format!("{at}.points"), "the points lie (nearly) on one line or plane; a hull needs depth in all three directions"));
		}
	} else {
		let seed = is_integer(raw.get("seed")).filter(|s| !(*s < 0.0 || *s > MAX_SEED));
		let Some(seed) = seed else {
			return Err(RecipeError::new(format!("{at}.seed"), format!("must be a whole number from 0 to {}, got {}", num(MAX_SEED), stringify(raw.get("seed")))));
		};
		part.set("seed", Json::Num(seed));
		let facet_value = if has("facetCount") { raw.get("facetCount").cloned() } else { Some(Json::Num(DEFAULT_FACETS)) };
		let facet = is_integer(facet_value.as_ref()).filter(|f| !(*f < FACET_COUNTS.0 || *f > FACET_COUNTS.1));
		let Some(facet) = facet else {
			return Err(RecipeError::new(
				format!("{at}.facetCount"),
				format!("must be a whole number from {} to {}, got {}", num(FACET_COUNTS.0), num(FACET_COUNTS.1), stringify(raw.get("facetCount"))),
			));
		};
		part.set("facetCount", Json::Num(facet));
	}
	let facets = read_boolean(raw.get("facets"), &format!("{at}.facets"), true)?;
	part.set("facets", Json::Bool(facets));
	Ok(())
}

fn convex_mirror(copy: &mut Json) {
	let points: Vec<Json> = convex_fractions(copy).into_iter().map(|[x, y, z]| nums(&[tidy(-x), y, z])).collect();
	copy.set("points", Json::Arr(points));
	copy.remove("seed");
	copy.remove("facetCount");
}

fn convex_samples(part: &Json) -> Vec<Vec<[f64; 3]>> {
	vec![convex_points(part)]
}

pub const CONVEX: ShapeSpec = ShapeSpec { keys: &["points", "seed", "facetCount", "facets"], read: convex_read, mirror: Some(convex_mirror), samples: convex_samples, hole: None };
