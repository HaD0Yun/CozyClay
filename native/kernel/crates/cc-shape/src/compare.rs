//! `src/sculpt-compare.js` (348 lines). Lane shapes-recipe.
//! The silhouette of a recipe from a view, and its compare with a reference picture's mask.
//!
//! A JS function that throws answers `Err(message)` here.

use crate::cutters::cuts_away;
use crate::matrix::{apply_matrix, multiply};
use crate::recipe::{expand_sculpt_parts, part_matrix, patch_sculpt_recipe};
use crate::recipe_read::{js_max, js_min, js_round, round_fixed};
use crate::repeat::repeat_copies;
use crate::shapes::shape_spec;
use crate::Json;
use std::f64::consts::PI;

const COMPARE_SIZE: usize = 256;

/// A picture as `referenceMask` reads it: width, height, RGBA bytes.
pub struct Picture<'a> {
	pub width: usize,
	pub height: usize,
	pub data: &'a [u8],
}

/// An owned RGBA picture (`{ width, height, data }`).
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
	pub width: usize,
	pub height: usize,
	pub data: Vec<u8>,
}

impl Image {
	pub fn picture(&self) -> Picture<'_> {
		Picture { width: self.width, height: self.height, data: &self.data }
	}
	pub fn to_json(&self) -> Json {
		Json::obj(vec![("width", Json::Num(self.width as f64)), ("height", Json::Num(self.height as f64)), ("data", bytes(&self.data))])
	}
}

fn bytes(data: &[u8]) -> Json {
	Json::Arr(data.iter().map(|&b| Json::Num(b as f64)).collect())
}

fn shrink(image: &Picture, size: usize) -> Image {
	let scale = js_min(1.0, size as f64 / image.width.max(image.height) as f64);
	let width = js_max(1.0, js_round(image.width as f64 * scale)) as usize;
	let height = js_max(1.0, js_round(image.height as f64 * scale)) as usize;
	let mut data = vec![0u8; width * height * 4];
	for y in 0..height {
		let sy = js_min(image.height as f64 - 1.0, libm::floor(y as f64 / scale)) as usize;
		for x in 0..width {
			let sx = js_min(image.width as f64 - 1.0, libm::floor(x as f64 / scale)) as usize;
			let (s, d) = ((sy * image.width + sx) * 4, (y * width + x) * 4);
			data[d..d + 4].copy_from_slice(&image.data[s..s + 4]);
		}
	}
	Image { width, height, data }
}

fn neighbours(p: usize, width: usize, height: usize) -> [Option<usize>; 4] {
	let x = p % width;
	let y = (p - x) / width;
	[if x > 0 { Some(p - 1) } else { None }, if x < width - 1 { Some(p + 1) } else { None }, if y > 0 { Some(p - width) } else { None }, if y < height - 1 { Some(p + width) } else { None }]
}

fn largest_component_filled(mask: &[u8], width: usize, height: usize) -> (Vec<u8>, usize) {
	let mut label = vec![0i32; width * height];
	let (mut best, mut best_size, mut next) = (0i32, 0usize, 0i32);
	let mut stack: Vec<usize> = Vec::new();
	for i in 0..mask.len() {
		if mask[i] == 0 || label[i] != 0 {
			continue;
		}
		next += 1;
		let mut size = 0;
		stack.push(i);
		label[i] = next;
		while let Some(p) = stack.pop() {
			size += 1;
			for q in neighbours(p, width, height).into_iter().flatten() {
				if mask[q] != 0 && label[q] == 0 {
					label[q] = next;
					stack.push(q);
				}
			}
		}
		if size > best_size {
			best_size = size;
			best = next;
		}
	}
	let mut kept: Vec<u8> = label.iter().map(|&l| u8::from(l == best)).collect();
	let mut outside = vec![0u8; mask.len()];
	for i in 0..mask.len() {
		let x = i % width;
		let y = (i - x) / width;
		if (x == 0 || y == 0 || x == width - 1 || y == height - 1) && kept[i] == 0 && outside[i] == 0 {
			outside[i] = 1;
			stack.push(i);
		}
	}
	while let Some(p) = stack.pop() {
		for q in neighbours(p, width, height).into_iter().flatten() {
			if kept[q] == 0 && outside[q] == 0 {
				outside[q] = 1;
				stack.push(q);
			}
		}
	}
	for i in 0..mask.len() {
		if outside[i] == 0 {
			kept[i] = 1;
		}
	}
	(kept, best_size)
}

/// `referenceMask`'s answer: `{ width, height, mask, source, image }`.
#[derive(Clone, Debug, PartialEq)]
pub struct RefMask {
	pub width: usize,
	pub height: usize,
	pub mask: Vec<u8>,
	pub source: &'static str,
	pub image: Image,
}

impl RefMask {
	pub fn to_json(&self) -> Json {
		Json::obj(vec![
			("width", Json::Num(self.width as f64)),
			("height", Json::Num(self.height as f64)),
			("mask", bytes(&self.mask)),
			("source", Json::str(self.source)),
			("image", self.image.to_json()),
		])
	}
}

/// `referenceMask(image, { tolerance, size })`.
pub fn reference_mask(image: &Picture, tolerance: f64, size: usize) -> Result<RefMask, String> {
	let small = shrink(image, size);
	let (width, height) = (small.width, small.height);
	let data = &small.data;
	let n = width * height;
	let transparent = (0..n).filter(|i| data[i * 4 + 3] < 128).count();
	let mut raw = vec![0u8; n];
	let source;
	if transparent as f64 > n as f64 * 0.05 {
		source = "alpha";
		for i in 0..n {
			raw[i] = u8::from(data[i * 4 + 3] >= 128);
		}
	} else {
		source = "border-colour";
		let mut border = Vec::new();
		for x in 0..width {
			border.push(x);
			border.push((height - 1) * width + x);
		}
		for y in 0..height {
			border.push(y * width);
			border.push(y * width + width - 1);
		}
		let channel = |k: usize| {
			let mut values: Vec<u8> = border.iter().map(|&i| data[i * 4 + k]).collect();
			values.sort();
			values[border.len() >> 1] as i32
		};
		let bg = [channel(0), channel(1), channel(2)];
		for i in 0..n {
			let d = (data[i * 4] as i32 - bg[0]).abs() + (data[i * 4 + 1] as i32 - bg[1]).abs() + (data[i * 4 + 2] as i32 - bg[2]).abs();
			raw[i] = u8::from(d as f64 > tolerance);
		}
	}
	let (mask, area) = largest_component_filled(&raw, width, height);
	if (area as f64) < n as f64 * 0.01 {
		return Err("No subject found in the reference: give it a flat background or transparency.".into());
	}
	if area as f64 > n as f64 * 0.97 {
		return Err("The reference has no background to separate the subject from.".into());
	}
	Ok(RefMask { width, height, mask, source, image: small })
}

const DEG: f64 = PI / 180.0;

/// Orthographic view from a camera at azimuth `yaw_deg` and `elevation_deg` above: [screen right, screen up].
fn view_project([x, y, z]: [f64; 3], yaw_deg: f64, elevation_deg: f64) -> [f64; 2] {
	let (a, e) = (yaw_deg * DEG, elevation_deg * DEG);
	let right = x * cc_doc::math::cos(a) - z * cc_doc::math::sin(a);
	let toward = x * cc_doc::math::sin(a) + z * cc_doc::math::cos(a);
	[right, y * cc_doc::math::cos(e) - toward * cc_doc::math::sin(e)]
}

fn cmp_points(a: &[f64; 2], b: &[f64; 2]) -> std::cmp::Ordering {
	let first = a[0] - b[0];
	let c = if first != 0.0 && !first.is_nan() { first } else { a[1] - b[1] };
	if c < 0.0 {
		std::cmp::Ordering::Less
	} else if c > 0.0 {
		std::cmp::Ordering::Greater
	} else {
		std::cmp::Ordering::Equal
	}
}

fn convex_hull(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
	let mut pts = points.to_vec();
	pts.sort_by(cmp_points);
	let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
	let (mut lower, mut upper): (Vec<[f64; 2]>, Vec<[f64; 2]>) = (Vec::new(), Vec::new());
	for &p in &pts {
		while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
			lower.pop();
		}
		lower.push(p);
	}
	for &p in pts.iter().rev() {
		while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
			upper.pop();
		}
		upper.push(p);
	}
	lower.pop();
	upper.pop();
	lower.extend(upper);
	lower
}

/// One silhouette polygon: `{ id, polygon, hole }`.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewPolygon {
	pub id: String,
	pub polygon: Vec<[f64; 2]>,
	pub hole: Option<Vec<[f64; 2]>>,
}

impl ViewPolygon {
	pub fn to_json(&self) -> Json {
		let pts = |p: &[[f64; 2]]| crate::recipe_read::points_json(p);
		Json::obj(vec![("id", Json::str(self.id.clone())), ("polygon", pts(&self.polygon)), ("hole", self.hole.as_deref().map_or(Json::Null, pts))])
	}
}

/// `sculptViewPolygons(recipe, { yaw, elevation })`: one hull polygon per sample group, in view coordinates.
pub fn sculpt_view_polygons(recipe: &Json, yaw: f64, elevation: f64) -> Vec<ViewPolygon> {
	let mut out = Vec::new();
	for part in expand_sculpt_parts(recipe).iter().filter(|p| !cuts_away(p)) {
		let pm = part_matrix(part);
		let spec = shape_spec(part.get("shape").and_then(Json::as_str).unwrap_or("")).expect("a drawn part has a shape");
		let id = crate::recipe_read::js_to_string(part.get("id"));
		for copy in repeat_copies(part) {
			let matrix = multiply(&pm, &copy);
			let project = |p: &[f64; 3]| view_project(apply_matrix(&matrix, *p), yaw, elevation);
			let opening = spec.hole.and_then(|h| h(part));
			let hole_hull = opening.map_or(Vec::new(), |o| convex_hull(&o.iter().map(project).collect::<Vec<_>>()));
			let hole = if hole_hull.len() >= 3 { Some(hole_hull) } else { None };
			for group in (spec.samples)(part) {
				out.push(ViewPolygon { id: id.clone(), polygon: convex_hull(&group.iter().map(project).collect::<Vec<_>>()), hole: hole.clone() });
			}
		}
	}
	out
}

fn inside_polygon(polygon: &[[f64; 2]], x: f64, y: f64) -> bool {
	crate::curve::inside_loop([x, y], polygon)
}

#[derive(Clone, Copy, Debug)]
struct Bounds {
	min_x: f64,
	max_x: f64,
	min_y: f64,
	max_y: f64,
}

fn bounds_of<'a>(polygons: impl IntoIterator<Item = &'a [[f64; 2]]>) -> Bounds {
	let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
	for polygon in polygons {
		for &[x, y] in polygon {
			min_x = js_min(min_x, x);
			max_x = js_max(max_x, x);
			min_y = js_min(min_y, y);
			max_y = js_max(max_y, y);
		}
	}
	Bounds { min_x, max_x, min_y, max_y }
}

fn mask_bounds(mask: &[u8], width: usize, height: usize) -> Bounds {
	let (mut min_x, mut max_x, mut min_y, mut max_y) = (width as f64, -1.0, height as f64, -1.0);
	for (i, &m) in mask.iter().enumerate() {
		if m == 0 {
			continue;
		}
		let x = (i % width) as f64;
		let y = ((i - i % width) / width) as f64;
		if x < min_x {
			min_x = x;
		}
		if x > max_x {
			max_x = x;
		}
		if y < min_y {
			min_y = y;
		}
		if y > max_y {
			max_y = y;
		}
	}
	Bounds { min_x, max_x: max_x + 1.0, min_y, max_y: max_y + 1.0 }
}

struct Silhouette {
	mask: Vec<u8>,
	owner: Vec<i32>,
	ids: Vec<String>,
	shift_x: f64,
}

/// Rasterize the sculpt so its bounding box sits on `box` (pixel space, height matched, centred).
fn rasterize_fitted(polygons: &[ViewPolygon], width: usize, height: usize, b: Bounds, shift_x: f64) -> Silhouette {
	let world = bounds_of(polygons.iter().map(|p| p.polygon.as_slice()));
	let scale = (b.max_y - b.min_y) / js_max(1e-6, world.max_y - world.min_y);
	let cx = (b.min_x + b.max_x) / 2.0 - ((world.min_x + world.max_x) / 2.0) * scale + shift_x;
	let top = b.min_y + world.max_y * scale;
	let mut mask = vec![0u8; width * height];
	let mut owner = vec![0i32; width * height];
	let map = |p: &[[f64; 2]]| -> Vec<[f64; 2]> { p.iter().map(|[x, y]| [cx + x * scale, top - y * scale]).collect() };
	for (index, vp) in polygons.iter().enumerate() {
		if vp.polygon.len() < 3 {
			continue;
		}
		let polygon = map(&vp.polygon);
		let hole = vp.hole.as_deref().map(map);
		let pb = bounds_of([polygon.as_slice()]);
		let y0 = js_max(0.0, libm::floor(pb.min_y));
		let y1 = js_min(height as f64, libm::ceil(pb.max_y));
		let x0 = js_max(0.0, libm::floor(pb.min_x));
		let x1 = js_min(width as f64, libm::ceil(pb.max_x));
		let mut y = y0;
		while y < y1 {
			let mut x = x0;
			while x < x1 {
				let inside = inside_polygon(&polygon, x + 0.5, y + 0.5) && !hole.as_ref().is_some_and(|h| inside_polygon(h, x + 0.5, y + 0.5));
				if inside {
					let k = y as usize * width + x as usize;
					mask[k] = 1;
					owner[k] = index as i32 + 1;
				}
				x += 1.0;
			}
			y += 1.0;
		}
	}
	Silhouette { mask, owner, ids: polygons.iter().map(|p| p.id.clone()).collect(), shift_x }
}

const MISSING: [u8; 3] = [220, 40, 40];
const EXTRA: [u8; 3] = [40, 90, 220];
const BOTH: [u8; 3] = [190, 190, 190];

/// `compareSculptToReference`'s answer: `{ report, sheet }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
	pub report: Json,
	pub sheet: Image,
}

impl Comparison {
	pub fn to_json(&self) -> Json {
		Json::obj(vec![("report", self.report.clone()), ("sheet", self.sheet.to_json())])
	}
	pub fn iou(&self) -> f64 {
		self.report.get("iou").and_then(Json::as_f64).unwrap_or(f64::NAN)
	}
}

fn round3(v: f64) -> f64 {
	round_fixed(v, 3)
}

/// `compareSculptToReference(recipe, image, { yaw, elevation })`.
pub fn compare_sculpt_to_reference(recipe: &Json, image: &Picture, yaw: f64, elevation: f64) -> Result<Comparison, String> {
	let reference = reference_mask(image, 40.0, COMPARE_SIZE)?;
	let (width, height) = (reference.width, reference.height);
	let b = mask_bounds(&reference.mask, width, height);
	let polygons = sculpt_view_polygons(recipe, yaw, elevation);
	let overlap = |sil: &Silhouette| {
		let (mut both, mut union) = (0u32, 0u32);
		for i in 0..sil.mask.len() {
			both += (reference.mask[i] & sil.mask[i]) as u32;
			union += (reference.mask[i] | sil.mask[i]) as u32;
		}
		both as f64 / js_max(1.0, union as f64)
	};
	let mut sil = rasterize_fitted(&polygons, width, height, b, 0.0);
	let mut best_score = overlap(&sil);
	let reach = js_round((b.max_x - b.min_x) / 2.0);
	let mut step = 8i32;
	while step >= 1 {
		for direction in [-1.0, 1.0] {
			let mut shift = sil.shift_x + direction * step as f64;
			while shift.abs() <= reach {
				let candidate = rasterize_fitted(&polygons, width, height, b, shift);
				let score = overlap(&candidate);
				if score <= best_score {
					break;
				}
				sil = candidate;
				best_score = score;
				shift += direction * step as f64;
			}
		}
		step >>= 1;
	}
	let (mut both, mut missing, mut extra) = (0usize, 0usize, 0usize);
	let mut extra_by_part: Vec<(String, usize)> = Vec::new();
	for i in 0..reference.mask.len() {
		let (r, s) = (reference.mask[i] != 0, sil.mask[i] != 0);
		if r && s {
			both += 1;
		} else if r {
			missing += 1;
		} else if s {
			extra += 1;
			let id = &sil.ids[(sil.owner[i] - 1) as usize];
			match extra_by_part.iter_mut().find(|(k, _)| k == id) {
				Some(row) => row.1 += 1,
				None => extra_by_part.push((id.clone(), 1)),
			}
		}
	}
	let area = (both + missing) as f64;
	let mut band_missing = [0usize; 3];
	let band_height = (b.max_y - b.min_y) / 3.0;
	for i in 0..reference.mask.len() {
		if reference.mask[i] != 0 && sil.mask[i] == 0 {
			let y = ((i - i % width) / width) as f64;
			let band = js_min(2.0, js_max(0.0, libm::floor((y - b.min_y) / band_height)));
			band_missing[band as usize] += 1;
		}
	}
	let sil_box = mask_bounds(&sil.mask, width, height);
	let ref_aspect = (b.max_x - b.min_x) / (b.max_y - b.min_y);
	let sil_aspect = (sil_box.max_x - sil_box.min_x) / js_max(1.0, sil_box.max_y - sil_box.min_y);
	let per = |count: usize| round3(count as f64 / js_max(1.0, area));
	let mut rows: Vec<(String, f64)> = extra_by_part.iter().map(|(id, px)| (id.clone(), per(*px))).filter(|(_, f)| *f >= 0.005).collect();
	rows.sort_by(|a, b| (b.1 - a.1).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	rows.truncate(6);
	let report = Json::obj(vec![
		("iou", Json::Num(round3(both as f64 / js_max(1.0, (both + missing + extra) as f64)))),
		("missingFraction", Json::Num(per(missing))),
		("extraFraction", Json::Num(per(extra))),
		("widthToHeight", Json::obj(vec![("reference", Json::Num(round3(ref_aspect))), ("sculpt", Json::Num(round3(sil_aspect))), ("delta", Json::Num(round3(sil_aspect - ref_aspect)))])),
		("missingByBand", Json::obj(vec![("top", Json::Num(per(band_missing[0]))), ("middle", Json::Num(per(band_missing[1]))), ("bottom", Json::Num(per(band_missing[2])))])),
		("extraByPart", Json::Arr(rows.into_iter().map(|(id, f)| Json::obj(vec![("id", Json::Str(id)), ("fraction", Json::Num(f))])).collect())),
		("mask", Json::str(reference.source)),
		("view", Json::obj(vec![("yaw", Json::Num(yaw)), ("elevation", Json::Num(elevation))])),
	]);
	let mut sheet = vec![0u8; width * 2 * height * 4];
	for y in 0..height {
		for x in 0..width {
			let (s, i) = ((y * width + x) * 4, y * width + x);
			let left = (y * width * 2 + x) * 4;
			let right = left + width * 4;
			let alpha = reference.image.data[s + 3] as f64 / 255.0;
			for k in 0..3 {
				sheet[left + k] = js_round(reference.image.data[s + k] as f64 * alpha + 255.0 * (1.0 - alpha)) as u8;
			}
			sheet[left + 3] = 255;
			let (r, m) = (reference.mask[i] != 0, sil.mask[i] != 0);
			let colour = if r && m {
				BOTH
			} else if r {
				MISSING
			} else if m {
				EXTRA
			} else {
				[255, 255, 255]
			};
			sheet[right..right + 3].copy_from_slice(&colour);
			sheet[right + 3] = 255;
		}
	}
	Ok(Comparison { report, sheet: Image { width: width * 2, height, data: sheet } })
}

/// `bestViewForReference(recipe, image, { yaws, elevation })`.
pub fn best_view_for_reference(recipe: &Json, image: &Picture, yaws: &[f64], elevation: f64) -> Result<Option<Comparison>, String> {
	let mut best: Option<Comparison> = None;
	for &yaw in yaws {
		let result = compare_sculpt_to_reference(recipe, image, yaw, elevation)?;
		if best.as_ref().is_none_or(|b| result.iou() > b.iou()) {
			best = Some(result);
		}
	}
	Ok(best)
}

/// The default yaws of `bestViewForReference`.
pub const DEFAULT_YAWS: [f64; 7] = [-45.0, -30.0, -15.0, 0.0, 15.0, 30.0, 45.0];

/// A candidate of `scoreSculptAgainstReference`: a label and its edits.
pub struct Candidate {
	pub label: Json,
	pub edits: Json,
}

/// `scoreSculptAgainstReference(recipe, image, { yaw, elevation, candidates })`: `{ result, ranked?, refused? }`.
pub fn score_sculpt_against_reference(recipe: &Json, image: &Picture, yaw: Option<f64>, elevation: f64, candidates: Option<&[Candidate]>) -> Result<Json, String> {
	let score = |next: &Json, view: Option<f64>| -> Result<Option<Comparison>, String> {
		match view {
			None => best_view_for_reference(next, image, &DEFAULT_YAWS, elevation),
			Some(v) => compare_sculpt_to_reference(next, image, v, elevation).map(Some),
		}
	};
	let result = score(recipe, yaw)?;
	let json = |c: &Option<Comparison>| c.as_ref().map_or(Json::Null, Comparison::to_json);
	let Some(candidates) = candidates else { return Ok(Json::obj(vec![("result", json(&result))])) };
	let view = result.as_ref().and_then(|r| r.report.path(&["view", "yaw"])).and_then(Json::as_f64);
	let mut ranked: Vec<(Json, Option<Comparison>)> = vec![(Json::str("current"), result.clone())];
	let mut refused = Vec::new();
	for candidate in candidates {
		let patched = patch_sculpt_recipe(recipe, &candidate.edits);
		if patched.get("ok") != Some(&Json::Bool(true)) {
			refused.push(Json::obj(vec![("label", candidate.label.clone()), ("error", patched.get("error").cloned().unwrap_or(Json::Null))]));
		} else {
			ranked.push((candidate.label.clone(), score(patched.get("recipe").unwrap(), view)?));
		}
	}
	let iou = |c: &Option<Comparison>| c.as_ref().map_or(f64::NAN, Comparison::iou);
	ranked.sort_by(|a, b| (iou(&b.1) - iou(&a.1)).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	Ok(Json::obj(vec![
		("result", json(&result)),
		("ranked", Json::Arr(ranked.iter().map(|(label, r)| Json::obj(vec![("label", label.clone()), ("result", json(r))])).collect())),
		("refused", Json::Arr(refused)),
	]))
}

/// `rankingRow({ label, result }, current)`.
pub fn ranking_row(label: &Json, report: &Json, current: &Json) -> Json {
	let iou = report.get("iou").and_then(Json::as_f64).unwrap_or(f64::NAN);
	let current_iou = current.get("iou").and_then(Json::as_f64).unwrap_or(f64::NAN);
	let extra: Vec<Json> = report.get("extraByPart").and_then(Json::as_arr).unwrap_or(&[]).iter().take(3).cloned().collect();
	Json::obj(vec![
		("label", label.clone()),
		("iou", Json::Num(iou)),
		("delta", Json::Num(round3(iou - current_iou))),
		("missingByBand", report.get("missingByBand").cloned().unwrap_or(Json::Null)),
		("extraByPart", Json::Arr(extra)),
	])
}

/// `measureReferenceOutline(image, { rows })`.
pub fn measure_reference_outline(image: &Picture, rows: usize) -> Result<Json, String> {
	let RefMask { width, height, mask, .. } = reference_mask(image, 40.0, COMPARE_SIZE)?;
	let (mut top, mut bottom, mut left, mut right) = (height as f64, -1.0, width as f64, -1.0);
	for y in 0..height {
		for x in 0..width {
			if mask[y * width + x] == 0 {
				continue;
			}
			let (xf, yf) = (x as f64, y as f64);
			if yf < top {
				top = yf;
			}
			if yf > bottom {
				bottom = yf;
			}
			if xf < left {
				left = xf;
			}
			if xf > right {
				right = xf;
			}
		}
	}
	if bottom < 0.0 {
		return Err("no subject found in the reference image".into());
	}
	let h = bottom - top + 1.0;
	let centre = (left + right + 1.0) / 2.0;
	let round = |v: f64| js_round(v * 100.0) / 100.0;
	let mut slices = Vec::new();
	for i in 0..rows {
		let y = js_min(bottom, js_round(top + ((i as f64 + 0.5) / rows as f64) * h));
		let yi = y as usize;
		let mut spans = Vec::new();
		let mut start: isize = -1;
		for x in 0..=width {
			let on = x < width && mask[yi * width + x] != 0;
			if on && start < 0 {
				start = x as isize;
			}
			if !on && start >= 0 {
				if x as isize - start >= 2 {
					spans.push(crate::recipe_read::nums(&[round((start as f64 - centre) / h), round((x as f64 - centre) / h)]));
				}
				start = -1;
			}
		}
		slices.push(Json::obj(vec![("y", Json::Num(round((y - top) / h))), ("spans", Json::Arr(spans))]));
	}
	let b = Json::obj(vec![
		("left", Json::Num(left / width as f64)),
		("top", Json::Num(top / height as f64)),
		("width", Json::Num((right - left + 1.0) / width as f64)),
		("height", Json::Num(h / height as f64)),
		("aspect", Json::Num(height as f64 / width as f64)),
	]);
	Ok(Json::obj(vec![("widthToHeight", Json::Num(round((right - left + 1.0) / h))), ("rows", Json::Arr(slices)), ("box", b)]))
}
