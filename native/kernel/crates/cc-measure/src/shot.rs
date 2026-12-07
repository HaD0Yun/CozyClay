//! What each shot's camera shows, at the shot's sampled frames (CONTRACT.md 9, shot facts).
//!
//! Two families:
//! - `size`, `cut`, `behind`, `hidden`: the base's framing check (src/studio-agent-commands.js framingChecks,
//!   src/studio-geometry-facts.js occlusionOf, subjectView), on the same points, for the shot's subjects.
//! - `view`: for every visible box person and every named object, at each sampled frame: whether it is in the
//!   picture, the share of its box's outline inside the frame (exact polygon areas), its height as a share of the
//!   frame height, the frame edges that cut it, and the share of its camera-facing surface hidden behind other boxes
//!   (rays to a 6 x 6 grid of points on each face that looks at the camera). Neutral numbers, no threshold decides.

use cc_doc::json::fmt_number;
use cc_doc::math;
use cc_doc::model::{CharacterRecord, Document, ShotRecord};
use cc_doc::probe::Placement;
use cc_doc::Value;

use crate::camera::{self, Projector};
use crate::geom::{self, SolidBox, V3};
use crate::path;
use crate::set::Set;
use crate::{Camera, Fact, FactKind};

/// The base's lens for its framing check (three.js PerspectiveCamera(fov, aspect, 0.01, 10000)).
const CHECK_NEAR: f64 = 0.01;
const CHECK_FAR: f64 = 10000.0;
/// Two surfaces on one ray closer than this (m) are one surface: the thing's own counts.
const VIEW_TIE_M: f64 = 1e-6;
/// The near plane of the `view` facts and of the renderer.
pub const VIEW_NEAR: f64 = 0.05;
/// Rays along each side of the grid over a thing's outline in the frame, for the hidden share of `view`.
pub const VIEW_GRID: usize = 40;
/// Rays along each side of the grid over a thing of several boxes, for its share in frame.
pub const SHARE_GRID: usize = 64;
/// Share of the subject's points at which it counts as hidden (src/motion3/sightline.js HIDDEN_SHARE).
const HIDDEN_SHARE: f64 = 0.5;

fn r2(v: f64) -> f64 {
	math::round(v * 100.0) / 100.0
}

/// The frames a shot is sampled at: src/studio-contact-sheet.js sampleContactSheetFrames over the shot (every frame
/// of a shot of at most 6, else 6 spread evenly from first to last), plus the asked frames inside the shot.
pub fn sampled_frames(shot: &ShotRecord, extra: &[u32]) -> Vec<u32> {
	let start = shot.start_frame;
	let length = shot.end_frame + 1.0 - start;
	let mut out: Vec<u32> = if length <= 6.0 {
		(0..(length.max(0.0) as u32)).map(|i| (start + i as f64) as u32).collect()
	} else {
		(0..6).map(|i| (start + math::round((i as f64 * (length - 1.0)) / 5.0)) as u32).collect()
	};
	for f in extra {
		if (*f as f64) >= start && (*f as f64) <= shot.end_frame {
			out.push(*f);
		}
	}
	out.sort_unstable();
	out.dedup();
	out
}

/// The size word of a share of the frame height (src/studio-agent-commands.js projectSubject).
pub fn size_word(fraction: f64) -> &'static str {
	for (word, threshold) in [("extreme close-up", 2.8), ("close-up", 1.6), ("medium close-up", 1.15), ("medium shot", 0.8), ("medium-wide shot", 0.52), ("wide shot", 0.3)] {
		if fraction >= threshold {
			return word;
		}
	}
	"extreme wide shot"
}

/// One subject of a shot at one frame, measured as the base measures it.
#[derive(Clone, Debug, PartialEq)]
pub struct SubjectCheck {
	pub id: String,
	pub clipped: bool,
	pub behind: bool,
	/// Share of the outline points inside the picture (unrounded).
	pub in_frame: f64,
	/// Share of the core points hidden behind objects (unrounded), and by whom: (object id, share).
	pub hidden: f64,
	pub by: Vec<(String, f64)>,
}

/// The base's framing check of a shot at one frame, for its subjects together and one by one.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameCheck {
	pub frame: u32,
	pub screen_fraction: f64,
	pub size: &'static str,
	pub subjects: Vec<SubjectCheck>,
}

fn outline_points(points: &[V3], radii: &[f64], cam: &Projector) -> Vec<V3> {
	let ahead = geom::normalize(cam.forward());
	let mut right = geom::cross(ahead, [0.0, 1.0, 0.0]);
	if geom::dot(right, right) < 1e-9 {
		right = [1.0, 0.0, 0.0];
	}
	let right = geom::normalize(right);
	let across = [right, geom::normalize(geom::cross(right, ahead))];
	let mut out = Vec::new();
	for (i, p) in points.iter().enumerate() {
		let r = radii.get(i).copied().unwrap_or(0.0);
		if r > 0.0 {
			for e in across {
				for s in [1.0, -1.0] {
					out.push(geom::add(*p, geom::scale(e, s * r)));
				}
			}
		} else {
			out.push(*p);
		}
	}
	out
}

fn round4(v: f64) -> f64 {
	math::round(v * 10000.0) / 10000.0
}

/// The core points thinned to one per 1/20 of the box's height (src/studio-geometry-facts.js bodyPoints).
fn body_points(place: &Placement, scale: f64) -> Vec<V3> {
	let bounds = path::bounds_at(place, scale);
	let gap = (round4(bounds.max[1]) - round4(bounds.min[1])) * (1.0 / 20.0);
	let (points, _) = path::core_points(place, scale);
	let mut kept: Vec<V3> = Vec::new();
	for p in points {
		if kept.iter().all(|q| geom::hypot3(p[0] - q[0], p[1] - q[1], p[2] - q[2]) >= gap) {
			kept.push(p);
		}
	}
	kept
}

/// A point this close (m) behind a surface still shows: a foot on a step (src/solid-shape.js SURFACE_M).
const SURFACE_M: f64 = 0.02;

/// Where the segment from `eye` to `p` first crosses a solid's surface, as a share of its length: the face it enters
/// by, or the face it leaves by when the eye is inside; none when it crosses no surface before the last 0.02 m
/// (src/solid-shape.js hits).
fn entry(solid: &SolidBox, eye: V3, p: V3) -> Option<f64> {
	let d = geom::sub(p, eye);
	let span = geom::length(d);
	if !(span > SURFACE_M) {
		return None;
	}
	let (t_in, t_out) = solid.line(eye, d)?;
	let t = if t_in >= 0.0 { t_in } else if t_out >= 0.0 { t_out } else { return None };
	if t < 1.0 - SURFACE_M / span {
		Some(t)
	} else {
		None
	}
}

/// Which object hides the point from the eye: the one entered nearest the camera, by object index in the set.
fn hider(set: &Set, eye: V3, p: V3) -> Option<usize> {
	let mut best: Option<(usize, f64)> = None;
	for b in &set.boxes {
		if let Some(t) = entry(&b.solid, eye, p) {
			if best.map(|(_, bt)| t < bt).unwrap_or(true) {
				best = Some((b.object, t));
			}
		}
	}
	best.map(|(o, _)| o)
}

/// The base's check of one subject through a camera.
fn subject_check(c: &CharacterRecord, frame: u32, cam: &Projector, set: &Set) -> SubjectCheck {
	let scale = path::scale_of(c);
	let place = path::root_path(c, frame as f64);
	let (core, radii) = path::core_points(&place, scale);
	let outline = outline_points(&core, &radii, cam);
	let dir = cam.forward();
	let behind = outline.iter().any(|p| geom::dot(geom::sub(*p, cam.eye), dir) <= 0.0);
	let ndc: Vec<V3> = outline.iter().map(|p| cam.ndc(*p, CHECK_NEAR, CHECK_FAR)).collect();
	let outside = |q: &V3| q[0].abs() > 1.0 || q[1].abs() > 1.0 || q[2] < -1.0 || q[2] > 1.0;
	let clipped = behind || ndc.iter().any(outside);
	let in_frame = ndc.iter().filter(|q| !outside(q)).count() as f64 / ndc.len().max(1) as f64;
	let points = body_points(&place, scale);
	let mut counts = vec![0usize; set.objects.len()];
	let mut hidden_points = 0;
	for p in &points {
		if let Some(o) = hider(set, cam.eye, *p) {
			counts[o] += 1;
			hidden_points += 1;
		}
	}
	let n = points.len().max(1) as f64;
	let by = set.objects.iter().zip(counts).filter(|(_, k)| *k > 0).map(|(o, k)| (o.id.clone(), k as f64 / n)).collect();
	SubjectCheck { id: c.id.clone(), clipped, behind, in_frame, hidden: hidden_points as f64 / n, by }
}

/// The base's framing check of a shot at a frame: the subjects' boxes together for the size, each subject alone for
/// cut, behind and hidden. Subjects that are no box person are left out (they are named as not measured).
pub fn frame_check(doc: &Document, set: &Set, shot: &ShotRecord, frame: u32, cam: &Camera) -> FrameCheck {
	let cast = doc.characters();
	let subjects: Vec<&CharacterRecord> = shot.subject_ids.iter().filter_map(|id| cast.iter().find(|c| c.id == *id && c.is_box_person())).collect();
	let p = Projector::of(cam);
	let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
	for c in &subjects {
		let place = path::root_path(c, frame as f64);
		let b = path::bounds_at(&place, path::scale_of(c));
		for x in [b.min[0], b.max[0]] {
			for y in [b.min[1], b.max[1]] {
				for z in [b.min[2], b.max[2]] {
					let q = p.ndc([x, y, z], CHECK_NEAR, CHECK_FAR);
					lo = lo.min(q[1]);
					hi = hi.max(q[1]);
				}
			}
		}
	}
	let screen_fraction = if subjects.is_empty() { 0.0 } else { (hi - lo) / 2.0 };
	FrameCheck { frame, screen_fraction, size: size_word(screen_fraction), subjects: subjects.iter().map(|c| subject_check(c, frame, &p, set)).collect() }
}

/// A convex polygon's area (shoelace).
fn area(poly: &[(f64, f64)]) -> f64 {
	let n = poly.len();
	if n < 3 {
		return 0.0;
	}
	let mut s = 0.0;
	for i in 0..n {
		let (a, b) = (poly[i], poly[(i + 1) % n]);
		s += a.0 * b.1 - b.0 * a.1;
	}
	s.abs() / 2.0
}

/// The convex hull of points, counter-clockwise (monotone chain).
fn hull(mut pts: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
	pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)));
	pts.dedup();
	if pts.len() < 3 {
		return pts;
	}
	let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
	let mut lower: Vec<(f64, f64)> = Vec::new();
	for p in &pts {
		while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], *p) <= 0.0 {
			lower.pop();
		}
		lower.push(*p);
	}
	let mut upper: Vec<(f64, f64)> = Vec::new();
	for p in pts.iter().rev() {
		while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], *p) <= 0.0 {
			upper.pop();
		}
		upper.push(*p);
	}
	lower.pop();
	upper.pop();
	lower.extend(upper);
	lower
}

/// A convex polygon cut to the picture [-1, 1]^2 (Sutherland-Hodgman).
fn clip_to_frame(poly: &[(f64, f64)]) -> Vec<(f64, f64)> {
	let mut out = poly.to_vec();
	// (axis, sign): keep sign * coord <= 1
	for (axis, sign) in [(0usize, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)] {
		let input = std::mem::take(&mut out);
		if input.is_empty() {
			break;
		}
		let inside = |p: (f64, f64)| sign * if axis == 0 { p.0 } else { p.1 } <= 1.0;
		let cut = |a: (f64, f64), b: (f64, f64)| {
			let (ca, cb) = if axis == 0 { (a.0, b.0) } else { (a.1, b.1) };
			let t = (sign - ca) / (cb - ca);
			(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
		};
		for i in 0..input.len() {
			let (cur, prev) = (input[i], input[(i + input.len() - 1) % input.len()]);
			match (inside(prev), inside(cur)) {
				(true, true) => out.push(cur),
				(true, false) => out.push(cut(prev, cur)),
				(false, true) => {
					out.push(cut(prev, cur));
					out.push(cur);
				}
				(false, false) => {}
			}
		}
	}
	out
}

/// What the camera shows of one thing: a person's box, or an object's parts together.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
	/// Share of its outline inside the frame (0..1; for several parts, of their union); 0 when nothing of it is in
	/// front of the lens.
	pub share: f64,
	/// The outline's height over the frame's height (the part in front of the lens; may exceed 1).
	pub height: f64,
	/// Which frame edges cut the outline: "left", "right", "top", "bottom", and "camera" when part of the box is
	/// behind the lens plane.
	pub cut: Vec<&'static str>,
	/// Share of its camera-facing surface inside the frame that other boxes hide; none when no such surface.
	pub hidden: Option<f64>,
	/// (id, share) of what hides it, nearest the camera per point, most first.
	pub by: Vec<(String, f64)>,
}

/// The outline of a solid seen through `p`: the projected hull of its part in front of the near plane.
fn silhouette(solid: &SolidBox, p: &Projector) -> (Vec<(f64, f64)>, bool) {
	let corners = solid.corners();
	let cam: Vec<V3> = corners.iter().map(|c| p.to_camera(*c)).collect();
	let mut pts: Vec<V3> = Vec::new();
	let mut behind = false;
	for c in &cam {
		if c[2] <= -VIEW_NEAR {
			pts.push(*c);
		} else {
			behind = true;
		}
	}
	// the twelve edges of the box: corners differ in one sign (index bits 4, 2, 1)
	for i in 0..8usize {
		for bit in [1usize, 2, 4] {
			let j = i ^ bit;
			if j < i {
				continue;
			}
			let (a, b) = (cam[i], cam[j]);
			let (fa, fb) = (a[2] + VIEW_NEAR, b[2] + VIEW_NEAR);
			if (fa <= 0.0) != (fb <= 0.0) {
				let t = fa / (fa - fb);
				pts.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, -VIEW_NEAR]);
			}
		}
	}
	let flat: Vec<(f64, f64)> = pts.iter().map(|c| (c[0] / (p.aspect * p.tan_v) / -c[2], c[1] / p.tan_v / -c[2])).collect();
	(hull(flat), behind)
}

/// Everything another thing could be hidden by at a frame: the set's boxes (by object id) and the visible people's
/// boxes (by character id).
struct Blockers {
	/// (record id, solid, its outline's bounds on the picture (x0, x1, y0, y1); none when it reaches behind the lens
	/// or holds the eye, so every ray is tried against it)
	entries: Vec<(String, SolidBox, Option<(f64, f64, f64, f64)>)>,
	/// The frame cut into BUCKETS x BUCKETS cells, each listing the entries whose bounds reach into it (entries
	/// without bounds in every cell), in entry order.
	cells: Vec<Vec<usize>>,
}

const BUCKETS: usize = 32;

fn bucket(v: f64) -> usize {
	(((v + 1.0) / 2.0 * BUCKETS as f64).max(0.0) as usize).min(BUCKETS - 1)
}

impl Blockers {
	fn new(set: &Set, people: &[(String, SolidBox)], p: &Projector) -> Blockers {
		let bounds = |solid: &SolidBox| {
			if solid.contains(p.eye) {
				return None;
			}
			let (hull, behind) = silhouette(solid, p);
			if behind || hull.is_empty() {
				return None;
			}
			let mut r = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
			for (x, y) in hull {
				r = (r.0.min(x), r.1.max(x), r.2.min(y), r.3.max(y));
			}
			Some(r)
		};
		let entries: Vec<(String, SolidBox, Option<(f64, f64, f64, f64)>)> = set.boxes.iter().map(|b| (b.id.clone(), b.solid.clone(), bounds(&b.solid))).chain(people.iter().map(|(id, s)| (id.clone(), s.clone(), bounds(s)))).collect();
		let mut cells = vec![Vec::new(); BUCKETS * BUCKETS];
		for (i, (_, _, rect)) in entries.iter().enumerate() {
			match rect {
				None => cells.iter_mut().for_each(|c| c.push(i)),
				Some((x0, x1, y0, y1)) => {
					if *x1 < -1.0 || *x0 > 1.0 || *y1 < -1.0 || *y0 > 1.0 {
						continue;
					}
					for cx in bucket(x0 - 1e-6)..=bucket(x1 + 1e-6) {
						for cy in bucket(y0 - 1e-6)..=bucket(y1 + 1e-6) {
							cells[cy * BUCKETS + cx].push(i);
						}
					}
				}
			}
		}
		Blockers { entries, cells }
	}
	/// The id of the box (not `own`) whose first surface on the ray through (nx, ny) comes before `before` metres,
	/// nearest first.
	fn first_on_ray(&self, nx: f64, ny: f64, first: &dyn Fn(&SolidBox) -> Option<f64>, own: &str, before: f64) -> Option<(String, f64)> {
		let mut best: Option<(&str, f64)> = None;
		for &i in &self.cells[bucket(ny) * BUCKETS + bucket(nx)] {
			let (id, solid, rect) = &self.entries[i];
			if id == own {
				continue;
			}
			// a little wider than the outline, so a ray on its edge is tried
			if let Some((x0, x1, y0, y1)) = rect {
				if nx < x0 - 1e-6 || nx > x1 + 1e-6 || ny < y0 - 1e-6 || ny > y1 + 1e-6 {
					continue;
				}
			}
			if let Some(d) = first(solid) {
				if d < before && best.map(|(_, bd)| d < bd).unwrap_or(true) {
					best = Some((id, d));
				}
			}
		}
		best.map(|(id, d)| (id.to_string(), d))
	}
}

/// The world direction of the ray through a point of the picture (normalised device coordinates), and its length.
fn ray(p: &Projector, nx: f64, ny: f64) -> (V3, f64) {
	let dir = geom::mul_v(&p.rot, [nx * p.aspect * p.tan_v, ny * p.tan_v, -1.0]);
	(dir, geom::length(dir))
}

/// The distance along a ray at which it enters a solid beyond the near plane: the face that looks at the camera, as
/// the picture draws it (a box drawn from outside only: a box the eye is inside, or one whose entry lies before the
/// near plane, shows nothing on that ray); none when it misses.
fn first_surface(solid: &SolidBox, eye: V3, dir: V3, length: f64) -> Option<f64> {
	let (t_in, _) = solid.line(eye, dir)?;
	if t_in < VIEW_NEAR {
		return None;
	}
	Some(t_in * length)
}

/// What the camera shows of one thing made of `solids` (a person's box, or an object's parts).
fn seen(solids: &[SolidBox], own: &str, p: &Projector, blockers: &Blockers) -> Seen {
	let mut hulls = Vec::new();
	let mut behind = false;
	for solid in solids {
		let (hull, b) = silhouette(solid, p);
		behind |= b;
		hulls.push(hull);
	}
	let (mut lo_x, mut hi_x, mut lo_y, mut hi_y) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
	for (x, y) in hulls.iter().flatten() {
		lo_x = lo_x.min(*x);
		hi_x = hi_x.max(*x);
		lo_y = lo_y.min(*y);
		hi_y = hi_y.max(*y);
	}
	let any = lo_x.is_finite();
	let height = if any { (hi_y - lo_y) / 2.0 } else { 0.0 };
	let mut cut = Vec::new();
	if any {
		if lo_x < -1.0 {
			cut.push("left");
		}
		if hi_x > 1.0 {
			cut.push("right");
		}
		if hi_y > 1.0 {
			cut.push("top");
		}
		if lo_y < -1.0 {
			cut.push("bottom");
		}
	}
	if behind {
		cut.push("camera");
	}
	let hits_own = |nx: f64, ny: f64| -> Option<f64> {
		let (dir, length) = ray(p, nx, ny);
		solids.iter().filter_map(|s| first_surface(s, p.eye, dir, length)).fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.min(d))))
	};
	// share in frame: exact outline areas for one box; rays over the outline's bounds for several (their union)
	let share = if !any {
		0.0
	} else if hulls.len() == 1 {
		let total = area(&hulls[0]);
		if total > 0.0 { (area(&clip_to_frame(&hulls[0])) / total).min(1.0) } else { 0.0 }
	} else {
		let (mut total, mut inside) = (0u32, 0u32);
		for i in 0..SHARE_GRID {
			for j in 0..SHARE_GRID {
				let nx = lo_x + (hi_x - lo_x) * (i as f64 + 0.5) / SHARE_GRID as f64;
				let ny = lo_y + (hi_y - lo_y) * (j as f64 + 0.5) / SHARE_GRID as f64;
				if hits_own(nx, ny).is_some() {
					total += 1;
					if nx.abs() <= 1.0 && ny.abs() <= 1.0 {
						inside += 1;
					}
				}
			}
		}
		if total > 0 { inside as f64 / total as f64 } else { 0.0 }
	};
	// hidden: rays through a VIEW_GRID x VIEW_GRID grid over the part of the outline's bounds inside the frame; a ray
	// that meets the thing counts, and it is hidden when another box's surface comes before the thing's own first
	// surface on it, as the picture's depth test decides (each hidden ray counts for the nearest such box)
	let (mut seen_w, mut hidden_w) = (0.0, 0.0);
	let mut by: Vec<(String, f64)> = Vec::new();
	let (x0, x1, y0, y1) = (lo_x.max(-1.0), hi_x.min(1.0), lo_y.max(-1.0), hi_y.min(1.0));
	if any && share > 0.0 && x1 > x0 && y1 > y0 {
		for i in 0..VIEW_GRID {
			for j in 0..VIEW_GRID {
				let nx = x0 + (x1 - x0) * (i as f64 + 0.5) / VIEW_GRID as f64;
				let ny = y0 + (y1 - y0) * (j as f64 + 0.5) / VIEW_GRID as f64;
				let Some(own_d) = hits_own(nx, ny) else { continue };
				seen_w += 1.0;
				let (dir, length) = ray(p, nx, ny);
				let first = |solid: &SolidBox| first_surface(solid, p.eye, dir, length);
				if let Some((id, _)) = blockers.first_on_ray(nx, ny, &first, own, own_d - VIEW_TIE_M) {
					hidden_w += 1.0;
					match by.iter_mut().find(|(i, _)| *i == id) {
						Some(slot) => slot.1 += 1.0,
						None => by.push((id, 1.0)),
					}
				}
			}
		}
	}
	let hidden = if seen_w > 0.0 { Some(hidden_w / seen_w) } else { None };
	let mut by: Vec<(String, f64)> = by.into_iter().map(|(id, w)| (id, w / seen_w)).collect();
	by.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
	Seen { share, height, cut, hidden, by }
}

/// The script name of a record, else its id: how a shot fact writes a subject.
fn word_of(doc: &Document, id: &str) -> String {
	doc.kernel_block().names.into_iter().find(|n| n.id == id).map(|n| n.name).unwrap_or_else(|| id.to_string())
}

fn pct(share: f64) -> String {
	format!("{}%", fmt_number(math::round(share * 100.0)))
}

fn view_text(name: &str, s: &Seen, set: &Set) -> String {
	if s.share <= 0.0 {
		return if s.cut.contains(&"camera") && s.height == 0.0 { format!("{name}: not in frame (behind the camera)") } else { format!("{name}: not in frame") };
	}
	let mut text = format!("{name}: {} of its box in frame, {} of the frame height", pct(r2(s.share)), fmt_number(r2(s.height)));
	if !s.cut.is_empty() {
		text.push_str(&format!("; cut by {}", s.cut.iter().map(|e| if *e == "camera" { "the camera's lens plane".to_string() } else { format!("the {e} edge") }).collect::<Vec<_>>().join(", ")));
	}
	if let Some(h) = s.hidden.filter(|h| r2(*h) > 0.0) {
		let by: Vec<String> = s.by.iter().filter(|(_, w)| r2(*w) > 0.0).map(|(id, w)| format!("{} by {}", pct(r2(*w)), if set.objects.iter().any(|o| o.id == *id) { set.label(Some(id)) } else { id.clone() })).collect();
		text.push_str(&format!("; {} of what faces the camera hidden ({})", pct(r2(h)), by.join(", ")));
	}
	text
}

fn seen_value(s: &Seen) -> Vec<(&'static str, Value)> {
	vec![
		("inFrame", Value::Bool(s.share > 0.0)),
		("share", Value::num(r2(s.share))),
		("heightShare", Value::num(r2(s.height))),
		("cut", Value::Arr(s.cut.iter().map(|e| Value::str(*e)).collect())),
		("hiddenShare", s.hidden.map(|h| Value::num(r2(h))).unwrap_or(Value::Null)),
		("by", Value::Arr(s.by.iter().map(|(id, w)| Value::obj(vec![("id", Value::str(id.clone())), ("share", Value::num(r2(*w)))])).collect())),
	]
}

/// The `view` measurements of one frame: (record id, the words a fact writes, the fields).
pub fn views_at(doc: &Document, set: &Set, frame: u32, cam: &Camera) -> Vec<(String, String, Vec<(&'static str, Value)>)> {
	let p = Projector::of(cam);
	let people: Vec<(String, SolidBox)> = doc
		.characters()
		.iter()
		.filter(|c| c.is_box_person() && !c.hidden)
		.filter_map(|c| path::person_solid(&path::root_path(c, frame as f64), path::scale_of(c)).map(|s| (c.id.clone(), s)))
		.collect();
	let blockers = Blockers::new(set, &people, &p);
	let mut out = Vec::new();
	for (id, solid) in &people {
		let s = seen(std::slice::from_ref(solid), id, &p, &blockers);
		out.push((id.clone(), view_text(&word_of(doc, id), &s, set), seen_value(&s)));
	}
	for (index, o) in set.objects.iter().enumerate() {
		if o.name.is_empty() || o.name == o.id {
			continue;
		}
		let solids: Vec<SolidBox> = set.boxes.iter().filter(|b| b.object == index).map(|b| b.solid.clone()).collect();
		if solids.is_empty() {
			continue;
		}
		let s = seen(&solids, &o.id, &p, &blockers);
		out.push((o.id.clone(), view_text(&set.label(Some(&o.id)), &s, set), seen_value(&s)));
	}
	out
}

/// Joins equal facts of consecutive sampled frames: (kind order key, subject-of-fact key, text, fields) per frame.
struct Runs {
	open: Vec<(String, usize, u32)>,
	facts: Vec<Fact>,
}

impl Runs {
	fn new() -> Runs {
		Runs { open: Vec::new(), facts: Vec::new() }
	}
	/// `slot` names the series (one per subject and kind); `prev` is the sampled frame before this one.
	fn add(&mut self, slot: String, frame: u32, prev: Option<u32>, fact: Fact, merge: impl Fn(&mut Value, &Value)) {
		if let Some(at) = self.open.iter().position(|(s, _, last)| *s == slot && Some(*last) == prev) {
			let index = self.open[at].1;
			if self.facts[index].text == fact.text {
				self.facts[index].frames.1 = frame;
				let incoming = fact.data;
				merge(&mut self.facts[index].data, &incoming);
				self.open[at].2 = frame;
				return;
			}
			self.open.remove(at);
		}
		self.open.retain(|(s, _, _)| *s != slot);
		self.facts.push(fact);
		self.open.push((slot, self.facts.len() - 1, frame));
	}
}

fn widen(data: &mut Value, incoming: &Value, key: &str) {
	let (Some(a), Some(b)) = (data.get(key).and_then(Value::as_arr).map(|l| l.to_vec()), incoming.get(key).and_then(Value::as_arr)) else { return };
	if a.len() == 2 && b.len() == 2 {
		let lo = a[0].as_f64().unwrap_or(0.0).min(b[0].as_f64().unwrap_or(0.0));
		let hi = a[1].as_f64().unwrap_or(0.0).max(b[1].as_f64().unwrap_or(0.0));
		data.set(key, Value::Arr(vec![Value::num(lo), Value::num(hi)]));
	}
}

/// Every fact of one shot over its sampled frames: size, then per subject cut, behind, hidden, then view, each
/// series in frame order.
pub fn shot_facts(doc: &Document, set: &Set, shot: &ShotRecord, extra: &[u32]) -> Vec<Fact> {
	let frames = sampled_frames(shot, extra);
	let mut size = Runs::new();
	let mut subject = Runs::new();
	let mut view = Runs::new();
	let mut prev: Option<u32> = None;
	for frame in frames {
		let cam = match camera::camera_of_shot(doc, shot, frame as f64) {
			Ok(cam) => cam,
			Err(error) => {
				return vec![Fact { kind: FactKind::NotMeasured, subject: shot.id.clone(), frames: (shot.start_frame as u32, shot.end_frame as u32), text: error.message, data: Value::obj(Vec::<(&str, Value)>::new()) }];
			}
		};
		let check = frame_check(doc, set, shot, frame, &cam);
		if !check.subjects.is_empty() {
			let f = r2(check.screen_fraction);
			size.add("size".into(), frame, prev, Fact { kind: FactKind::Size, subject: shot.id.clone(), frames: (frame, frame), text: format!("reads as {}", check.size), data: Value::obj(vec![("derivedSize", Value::str(check.size)), ("screenFraction", Value::Arr(vec![Value::num(f), Value::num(f)]))]) }, |d, i| widen(d, i, "screenFraction"));
		}
		for s in &check.subjects {
			let name = word_of(doc, &s.id);
			if s.clipped {
				let share = r2(s.in_frame);
				subject.add(format!("cut|{}", s.id), frame, prev, Fact { kind: FactKind::Cut, subject: shot.id.clone(), frames: (frame, frame), text: format!("{name} clipped"), data: Value::obj(vec![("subjectId", Value::str(s.id.clone())), ("inFrame", Value::Arr(vec![Value::num(share), Value::num(share)]))]) }, |d, i| widen(d, i, "inFrame"));
			}
			if s.behind {
				subject.add(format!("behind|{}", s.id), frame, prev, Fact { kind: FactKind::Behind, subject: shot.id.clone(), frames: (frame, frame), text: format!("{name} behind camera"), data: Value::obj(vec![("subjectId", Value::str(s.id.clone()))]) }, |_, _| {});
			}
			if s.hidden >= HIDDEN_SHARE {
				let names: Vec<String> = s.by.iter().map(|(id, _)| set.label(Some(id))).collect();
				let share = r2(s.hidden);
				let by = Value::Arr(s.by.iter().map(|(id, w)| Value::obj(vec![("id", Value::str(id.clone())), ("share", Value::num(r2(*w)))])).collect());
				subject.add(format!("hidden|{}", s.id), frame, prev, Fact { kind: FactKind::Hidden, subject: shot.id.clone(), frames: (frame, frame), text: format!("{name} occluded by {}", names.join(", ")), data: Value::obj(vec![("subjectId", Value::str(s.id.clone())), ("share", Value::Arr(vec![Value::num(share), Value::num(share)])), ("by", by)]) }, |d, i| widen(d, i, "share"));
			}
		}
		for (id, text, fields) in views_at(doc, set, frame, &cam) {
			let mut data = vec![("of", Value::str(id.clone()))];
			data.extend(fields);
			view.add(format!("view|{id}"), frame, prev, Fact { kind: FactKind::View, subject: shot.id.clone(), frames: (frame, frame), text, data: Value::obj(data) }, |_, _| {});
		}
		prev = Some(frame);
	}
	// per subject: cut, behind, hidden in that order, each series in frame order
	let mut by_subject: Vec<Fact> = Vec::new();
	for id in &shot.subject_ids {
		for kind in [FactKind::Cut, FactKind::Behind, FactKind::Hidden] {
			by_subject.extend(subject.facts.iter().filter(|f| f.kind == kind && f.data.get("subjectId").and_then(Value::as_str) == Some(id)).cloned());
		}
	}
	// views: each thing's series together, things in the order they were first measured, each series in frame order
	let mut order: Vec<String> = Vec::new();
	for f in &view.facts {
		let of = f.data.get("of").and_then(Value::as_str).unwrap_or("").to_string();
		if !order.contains(&of) {
			order.push(of);
		}
	}
	let mut views = view.facts;
	views.sort_by_key(|f| (order.iter().position(|o| Some(o.as_str()) == f.data.get("of").and_then(Value::as_str)), f.frames.0));
	let mut out = size.facts;
	out.extend(by_subject);
	out.extend(views);
	out
}

/// Whether a placement's person is drawn at all: used by the renderer and the views (hidden rows are not).
pub fn visible_people(doc: &Document) -> Vec<CharacterRecord> {
	doc.characters().into_iter().filter(|c| c.is_box_person() && !c.hidden).collect()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_long_shot_is_sampled_at_six_frames() {
		let shot = ShotRecord { id: "s".into(), name: "s".into(), start_frame: 0.0, end_frame: 119.0, subject_ids: vec![], camera_keys: vec![], camera_mode: "keys".into() };
		assert_eq!(sampled_frames(&shot, &[]), vec![0, 24, 48, 71, 95, 119]);
		assert_eq!(sampled_frames(&shot, &[50, 500]), vec![0, 24, 48, 50, 71, 95, 119]);
	}

	#[test]
	fn a_square_cut_by_the_frame() {
		let poly = hull(vec![(0.5, 0.5), (1.5, 0.5), (1.5, 1.5), (0.5, 1.5)]);
		assert!((area(&poly) - 1.0).abs() < 1e-12);
		assert!((area(&clip_to_frame(&poly)) - 0.25).abs() < 1e-12);
	}
}
