//! `src/sculpt-shapes-curved.js` (223 lines). Lane shapes-recipe.
//! lathe, tube and extrude: their readers and mirrors, and the drawn points the geometry (lane shapes-solids) and
//! the silhouette samples are made from.

use crate::curve::{ear_clip, inside_loop, loop_crossing, monotone_curve, signed_area};
use crate::recipe_read::{hypot, is_finite_number, js_max, min_of, num, points2, points3, read_unit, size_of, stringify, tidy, truthy, RecipeError};
use crate::shapes::ShapeSpec;
use crate::Json;
use std::f64::consts::PI;

/// The thinnest tube: the same floor as a part's extent (SCULPT_LIMITS.minExtent).
const MIN_THICKNESS: f64 = 0.001;
const RING: usize = 24;

fn half(part: &Json) -> [f64; 3] {
	size_of(part).map(|v| v / 2.0)
}

fn read_flag(value: Option<&Json>, path: &str, fallback: bool) -> Result<bool, RecipeError> {
	match value {
		None => Ok(fallback),
		Some(Json::Bool(b)) => Ok(*b),
		Some(_) => Err(RecipeError::new(path, format!("must be true or false, got {}", stringify(value)))),
	}
}

/// `readPoints`: a fresh list of points, each `label`-shaped with every component in [lo, hi].
fn read_points(value: Option<&Json>, path: &str, label: &str, (min, max): (usize, usize), (lo, hi): (f64, f64)) -> Result<Vec<Vec<f64>>, RecipeError> {
	let list = value.and_then(Json::as_arr);
	let Some(list) = list.filter(|l| l.len() >= min && l.len() <= max) else {
		let got = match list {
			Some(l) => format!("{} points", l.len()),
			None => stringify(value),
		};
		return Err(RecipeError::new(path, format!("must be a list of {min}-{max} points {label}, got {got}")));
	};
	let dims = label.split(',').count();
	let mut out = Vec::with_capacity(list.len());
	for (i, point) in list.iter().enumerate() {
		let items = point.as_arr().filter(|p| p.len() == dims && p.iter().all(is_finite_number));
		let Some(items) = items else {
			return Err(RecipeError::new(format!("{path}[{i}]"), format!("must be {dims} numbers {label}, got {}", stringify(Some(point)))));
		};
		let values: Vec<f64> = items.iter().map(|v| v.as_f64().unwrap()).collect();
		for (axis, &component) in values.iter().enumerate() {
			if component < lo || component > hi {
				return Err(RecipeError::new(format!("{path}[{i}][{axis}]"), format!("must be from {} to {}, got {}", num(lo), num(hi), num(component))));
			}
		}
		out.push(values.into_iter().map(tidy).collect());
	}
	Ok(out)
}

/// `readLoop`: an outline or hole, x and y as fractions of size, any winding, no repeated point.
fn read_loop(value: Option<&Json>, path: &str, counts: (usize, usize)) -> Result<Vec<[f64; 2]>, RecipeError> {
	let lp: Vec<[f64; 2]> = read_points(value, path, "[x, y]", counts, (-0.5, 0.5))?.into_iter().map(|p| [p[0], p[1]]).collect();
	let n = lp.len();
	for i in 0..n {
		let [x, y] = lp[i];
		let [px, py] = lp[(i + n - 1) % n];
		if x == px && y == py {
			return Err(RecipeError::new(format!("{path}[{i}]"), if i > 0 { "repeats the point before it" } else { "repeats the last point; the loop closes by itself" }));
		}
	}
	Ok(lp)
}

fn json_points(points: &[Vec<f64>]) -> Json {
	Json::Arr(points.iter().map(|p| crate::recipe_read::nums(p)).collect())
}

/* ------------------------------------------------------------- lathe ---- */

/// `latheRows(part, steps)`: the drawn profile, `[r fraction, y metres from the part's centre]`.
/// Shared boundary: lane shapes-solids (lathe geometry).
pub fn lathe_rows(part: &Json, steps: usize) -> Vec<[f64; 2]> {
	let profile: Vec<Vec<f64>> = points2(part.get("profile")).into_iter().map(|p| p.to_vec()).collect();
	let rows = if truthy(part.get("smooth")) { monotone_curve(&profile, steps, false) } else { profile };
	let sy = size_of(part)[1];
	rows.into_iter().map(|row| [row[0], (row[1] - 0.5) * sy]).collect()
}

/// Rings on the drawn profile, one hull per band, so a vase keeps its neck.
fn lathe_samples(part: &Json) -> Vec<Vec<[f64; 3]>> {
	let [hx, _, hz] = half(part);
	let count = part.get("profile").and_then(Json::as_arr).map_or(0, |p| p.len());
	let steps = libm::ceil(24.0 / (count as f64 - 1.0)) as usize;
	let rings: Vec<Vec<[f64; 3]>> = lathe_rows(part, steps)
		.into_iter()
		.map(|[r, y]| {
			(0..RING)
				.map(|j| {
					let angle = (j as f64 / RING as f64) * 2.0 * PI;
					[r * hx * cc_doc::math::sin(angle), y, r * hz * cc_doc::math::cos(angle)]
				})
				.collect()
		})
		.collect();
	rings.iter().skip(1).enumerate().map(|(k, ring)| rings[k].iter().chain(ring.iter()).copied().collect()).collect()
}

fn lathe_read(raw: &Json, part: &mut Json, at: &str, notes: &mut Vec<String>) -> Result<(), RecipeError> {
	let path = format!("{at}.profile");
	let two = raw.get("profile").and_then(Json::as_arr).is_some_and(|p| p.len() == 2);
	let mut profile = read_points(raw.get("profile"), &path, "[r, y]", (if two { 2 } else { 3 }, 32), (0.0, 1.0))?;
	if profile.len() > 1 && profile.iter().enumerate().all(|(i, p)| i == 0 || p[1] <= profile[i - 1][1]) && profile[profile.len() - 1][1] < profile[0][1] {
		profile.reverse();
		notes.push(format!("{path}: listed top to bottom: read bottom to top"));
	}
	if profile.len() == 2 {
		let (r0, y0, r1, y1) = (profile[0][0], profile[0][1], profile[1][0], profile[1][1]);
		let mid = vec![tidy((r0 + r1) / 2.0), tidy((y0 + y1) / 2.0)];
		profile = vec![profile[0].clone(), mid, profile[1].clone()];
		notes.push(format!("{path}: 2 points: a straight side, drawn with the halfway point [{}] added", profile[1].iter().map(|&v| num(v)).collect::<Vec<_>>().join(", ")));
	}
	for i in 1..profile.len() {
		let y = profile[i][1];
		if y < profile[i - 1][1] {
			return Err(RecipeError::new(
				format!("{at}.profile[{i}][1]"),
				format!("y must not go down the profile ({} after {}); list it from bottom (0) to top (1)", num(y), num(profile[i - 1][1])),
			));
		}
	}
	if profile[profile.len() - 1][1] == profile[0][1] {
		return Err(RecipeError::new(path, "must climb: the last y must be above the first"));
	}
	if profile.iter().all(|p| p[0] == 0.0) {
		return Err(RecipeError::new(path, "has every r at 0, so nothing would be drawn"));
	}
	part.set("profile", json_points(&profile));
	let smooth = read_flag(raw.get("smooth"), &format!("{at}.smooth"), true)?;
	part.set("smooth", Json::Bool(smooth));
	Ok(())
}

pub const LATHE: ShapeSpec = ShapeSpec { keys: &["profile", "smooth"], read: lathe_read, mirror: None, samples: lathe_samples, hole: None };

/* -------------------------------------------------------------- tube ---- */

/// The path's points in metres: the box shrunk by the thickness, so the round wall fits.
fn tube_knots(part: &Json) -> Vec<Vec<f64>> {
	let size = size_of(part);
	let thickness = crate::recipe_read::f(part, "thickness");
	points3(part.get("path")).into_iter().map(|p| (0..3).map(|axis| p[axis] * (size[axis] - thickness)).collect()).collect()
}

/// `tubeCentre(part, steps)`: the centreline samples in metres. Shared boundary: lane shapes-solids.
pub fn tube_centre(part: &Json, steps: usize) -> Vec<[f64; 3]> {
	let closed = truthy(part.get("closed"));
	monotone_curve(&tube_knots(part), steps, closed).into_iter().map(|p| [p[0], p[1], p[2]]).collect()
}

/// `tubeRadii(part, centre)`: the radius at each centreline sample. Shared boundary: lane shapes-solids.
pub fn tube_radii(part: &Json, centre: &[[f64; 3]]) -> Vec<f64> {
	let radius = crate::recipe_read::f(part, "thickness") / 2.0;
	let taper = part.get("taper");
	if !truthy(taper) {
		return centre.iter().map(|_| radius).collect();
	}
	let taper = taper.and_then(Json::as_f64).unwrap_or(f64::NAN);
	let mut run = vec![0.0];
	for k in 1..centre.len() {
		let d: Vec<f64> = (0..3).map(|axis| centre[k][axis] - centre[k - 1][axis]).collect();
		run.push(run[k - 1] + hypot(&d));
	}
	let last = run[run.len() - 1];
	run.iter()
		.map(|&length| {
			let s = length / last;
			radius * (1.0 - js_max(0.0, taper) * s - js_max(0.0, -taper) * (1.0 - s))
		})
		.collect()
}

/// 26 unit directions (a cube's faces, edges and corners): a ball the hull can trace.
fn ball() -> Vec<[f64; 3]> {
	let mut out = Vec::new();
	for x in [-1.0, 0.0, 1.0] {
		for y in [-1.0, 0.0, 1.0] {
			for z in [-1.0, 0.0, 1.0] {
				let length = hypot(&[x, y, z]);
				if length != 0.0 {
					out.push([x / length, y / length, z / length]);
				}
			}
		}
	}
	out
}

/// One hull per segment between path points, so a U-shaped rope stays open inside.
fn tube_samples(part: &Json) -> Vec<Vec<[f64; 3]>> {
	let steps = 4;
	let centre = tube_centre(part, steps);
	let radii = tube_radii(part, &centre);
	let n = part.get("path").and_then(Json::as_arr).map_or(0, |p| p.len());
	let segments = if truthy(part.get("closed")) { n } else { n - 1 };
	let ball = ball();
	(0..segments)
		.map(|segment| {
			let mut points = Vec::new();
			for i in segment * steps..=(segment + 1) * steps {
				let k = i % centre.len();
				for d in &ball {
					points.push([centre[k][0] + d[0] * radii[k], centre[k][1] + d[1] * radii[k], centre[k][2] + d[2] * radii[k]]);
				}
			}
			points
		})
		.collect()
}

fn tube_read(raw: &Json, part: &mut Json, at: &str, _notes: &mut Vec<String>) -> Result<(), RecipeError> {
	let path = read_points(raw.get("path"), &format!("{at}.path"), "[x, y, z]", (2, 32), (-0.5, 0.5))?;
	part.set("path", json_points(&path));
	let smallest = min_of(size_of(part));
	let thickness = raw.get("thickness").and_then(Json::as_finite);
	let Some(thickness) = thickness.filter(|t| !(*t < MIN_THICKNESS || *t > smallest)) else {
		return Err(RecipeError::new(
			format!("{at}.thickness"),
			format!("must be the tube's diameter in metres, from {} to the part's smallest size ({} m), got {}", num(MIN_THICKNESS), num(tidy(smallest)), stringify(raw.get("thickness"))),
		));
	};
	part.set("thickness", Json::Num(tidy(thickness)));
	let taper = read_unit(raw.get("taper"), &format!("{at}.taper"), 0.0, -1.0, 1.0)?;
	part.set("taper", Json::Num(taper));
	let closed = read_flag(raw.get("closed"), &format!("{at}.closed"), false)?;
	part.set("closed", Json::Bool(closed));
	if closed && taper != 0.0 {
		return Err(RecipeError::new(format!("{at}.taper"), "a closed tube cannot taper: its two ends meet"));
	}
	if closed && path.len() < 3 {
		return Err(RecipeError::new(format!("{at}.path"), "a closed tube needs at least 3 points"));
	}
	let knots = tube_knots(part);
	let n = knots.len();
	for (i, point) in knots.iter().enumerate() {
		if i == 0 && !closed {
			continue;
		}
		let before = &knots[(i + n - 1) % n];
		let d: Vec<f64> = (0..3).map(|axis| point[axis] - before[axis]).collect();
		if hypot(&d) < 1e-6 {
			return Err(RecipeError::new(
				format!("{at}.path[{i}]"),
				if i > 0 { "sits on the point before it once fitted to the size" } else { "repeats the last point; a closed path joins its ends by itself" },
			));
		}
	}
	Ok(())
}

fn tube_mirror(copy: &mut Json) {
	let path: Vec<Vec<f64>> = points3(copy.get("path")).into_iter().map(|[x, y, z]| vec![tidy(-x), y, z]).collect();
	copy.set("path", json_points(&path));
}

pub const TUBE: ShapeSpec = ShapeSpec { keys: &["path", "thickness", "taper", "closed"], read: tube_read, mirror: Some(tube_mirror), samples: tube_samples, hole: None };

/* ----------------------------------------------------------- extrude ---- */

/// One prism per ear-clipped triangle of the outline. The bevel is ignored.
fn extrude_samples(part: &Json) -> Vec<Vec<[f64; 3]>> {
	let [w, h, d] = size_of(part);
	let outline = points2(part.get("outline"));
	ear_clip(&outline)
		.into_iter()
		.map(|triangle| {
			triangle
				.into_iter()
				.flat_map(|k| {
					let [x, y] = outline[k];
					[[x * w, y * h, d / 2.0], [x * w, y * h, -d / 2.0]]
				})
				.collect()
		})
		.collect()
}

/// The compare cuts one opening: the largest hole, as its convex hull.
fn extrude_hole(part: &Json) -> Option<Vec<[f64; 3]>> {
	let holes = part.get("holes")?.as_arr()?;
	let holes: Vec<Vec<[f64; 2]>> = holes.iter().map(|h| points2(Some(h))).collect();
	let mut largest = &holes[0];
	for hole in &holes[1..] {
		if signed_area(hole).abs() > signed_area(largest).abs() {
			largest = hole;
		}
	}
	let size = size_of(part);
	Some(largest.iter().map(|[x, y]| [x * size[0], y * size[1], 0.0]).collect())
}

fn flip_x(lp: &[[f64; 2]]) -> Json {
	Json::Arr(lp.iter().map(|[x, y]| crate::recipe_read::nums(&[tidy(-x), *y])).collect())
}

fn extrude_read(raw: &Json, part: &mut Json, at: &str, _notes: &mut Vec<String>) -> Result<(), RecipeError> {
	let outline = read_loop(raw.get("outline"), &format!("{at}.outline"), (3, 64))?;
	part.set("outline", crate::recipe_read::points_json(&outline));
	let raw_holes = raw.get("holes");
	if let Some(h) = raw_holes {
		if h.as_arr().is_none_or(|a| a.len() > 4) {
			return Err(RecipeError::new(format!("{at}.holes"), format!("must be a list of at most 4 hole outlines, got {}", crate::recipe_read::js_slice(&stringify(Some(h)), 60))));
		}
	}
	let mut holes = Vec::new();
	for (i, hole) in raw_holes.and_then(Json::as_arr).unwrap_or(&[]).iter().enumerate() {
		holes.push(read_loop(Some(hole), &format!("{at}.holes[{i}]"), (3, 32))?);
	}
	let mut names = vec![format!("{at}.outline")];
	names.extend((0..holes.len()).map(|i| format!("{at}.holes[{i}]")));
	let mut loops = vec![outline.clone()];
	loops.extend(holes.iter().cloned());
	if let Some((a, b)) = loop_crossing(&loops) {
		let other = if a.lp == b.lp { "another of its edges".to_string() } else { format!("{} (edge {})", names[b.lp], b.edge) };
		return Err(RecipeError::new(
			names[a.lp].clone(),
			format!("edge {} (point {} to the next) touches or crosses {other}; an outline must not cross itself or its holes", a.edge, a.edge),
		));
	}
	for (i, lp) in loops.iter().enumerate() {
		if signed_area(lp).abs() < 1e-5 {
			return Err(RecipeError::new(names[i].clone(), "encloses no area"));
		}
	}
	for (i, hole) in holes.iter().enumerate() {
		if !inside_loop(hole[0], &outline) {
			return Err(RecipeError::new(names[i + 1].clone(), "must lie inside the outline"));
		}
		if holes.iter().enumerate().any(|(j, other)| j != i && inside_loop(hole[0], other)) {
			return Err(RecipeError::new(names[i + 1].clone(), "must not lie inside another hole"));
		}
	}
	if !holes.is_empty() {
		part.set("holes", Json::Arr(holes.iter().map(|h| crate::recipe_read::points_json(h)).collect()));
	}
	part.set("roundness", Json::Num(read_unit(raw.get("roundness"), &format!("{at}.roundness"), 0.1, 0.0, 1.0)?));
	Ok(())
}

fn extrude_mirror(copy: &mut Json) {
	let outline = points2(copy.get("outline"));
	copy.set("outline", flip_x(&outline));
	if truthy(copy.get("holes")) {
		let holes: Vec<Json> = copy.get("holes").and_then(Json::as_arr).unwrap_or(&[]).iter().map(|h| flip_x(&points2(Some(h)))).collect();
		copy.set("holes", Json::Arr(holes));
	}
}

pub const EXTRUDE: ShapeSpec = ShapeSpec { keys: &["outline", "holes", "roundness"], read: extrude_read, mirror: Some(extrude_mirror), samples: extrude_samples, hole: Some(extrude_hole) };
