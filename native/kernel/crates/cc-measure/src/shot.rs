//! What each shot's camera shows, at the shot's sampled frames (CONTRACT.md 9, shot facts).
//!
//! Two families:
//! - `size`, `cut`, `behind`, `hidden`: the base's framing check (src/studio-agent-commands.js framingChecks,
//!   src/studio-geometry-facts.js occlusionOf, subjectView), on the same points, for the shot's subjects.
//! - `view`: for every visible box person and every named object, over runs of sampled frames: the share of its
//!   outline inside the frame (exact polygon areas for one box, rays for several), its height as a share of the
//!   frame height, the frame edges that cut it, and the share of what faces the camera that other boxes hide (rays
//!   on a grid over its outline, decided as the picture's depth test decides). What is not in the frame is listed
//!   together, one fact per run. Neutral numbers, no threshold decides.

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
/// Rays along each side of the grid over a box's outline in the frame, for the hidden share of `view`; a thing of
/// several parts gets `VIEW_GRID / sqrt(parts)` a side over each part, at least `VIEW_GRID_LEAST`.
pub const VIEW_GRID: usize = 40;
pub const VIEW_GRID_LEAST: usize = 8;
/// Sample points along each side of the grid over each part's outline of a thing of several parts, for its share
/// in frame: `SHARE_GRID / sqrt(parts)`, at least `SHARE_GRID_LEAST`.
pub const SHARE_GRID: usize = 64;
pub const SHARE_GRID_LEAST: usize = 12;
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

/// The rig figures of a human project at one frame, as boxes: (character id, the boxes of its drawn parts).
pub type Figures = Vec<(String, Vec<SolidBox>)>;

fn figures_of(doc: &Document, frame: u32) -> Figures {
	crate::body::World::of(doc).map(|w| w.figures_at(frame)).unwrap_or_default()
}

/// The base's check of one rig figure through a camera: its outline points and the points it is hidden at are the
/// corners of its drawn parts' boxes (CONTRACT-HUMAN.md 5).
fn figure_check(id: &str, solids: &[SolidBox], cam: &Projector, set: &Set) -> SubjectCheck {
	let outline: Vec<V3> = solids.iter().flat_map(|s| s.corners()).collect();
	let dir = cam.forward();
	let behind = outline.iter().any(|p| geom::dot(geom::sub(*p, cam.eye), dir) <= 0.0);
	let ndc: Vec<V3> = outline.iter().map(|p| cam.ndc(*p, CHECK_NEAR, CHECK_FAR)).collect();
	let outside = |q: &V3| q[0].abs() > 1.0 || q[1].abs() > 1.0 || q[2] < -1.0 || q[2] > 1.0;
	let clipped = behind || ndc.iter().any(outside);
	let in_frame = ndc.iter().filter(|q| !outside(q)).count() as f64 / ndc.len().max(1) as f64;
	let mut counts = vec![0usize; set.objects.len()];
	let mut hidden_points = 0;
	for p in &outline {
		if let Some(o) = hider(set, cam.eye, *p) {
			counts[o] += 1;
			hidden_points += 1;
		}
	}
	let n = outline.len().max(1) as f64;
	let by = set.objects.iter().zip(counts).filter(|(_, k)| *k > 0).map(|(o, k)| (o.id.clone(), k as f64 / n)).collect();
	SubjectCheck { id: id.to_string(), clipped, behind, in_frame, hidden: hidden_points as f64 / n, by }
}

/// The base's framing check of a shot at a frame: the subjects' boxes together for the size, each subject alone for
/// cut, behind and hidden. A subject is a box person or, in a human project, a rig figure the kernel reads (the
/// corners of its drawn parts' boxes); any other subject is left out (it is named as not measured).
pub fn frame_check(doc: &Document, set: &Set, shot: &ShotRecord, frame: u32, cam: &Camera) -> FrameCheck {
	frame_check_with(doc, set, shot, frame, cam, &figures_of(doc, frame))
}

/// `frame_check` with the rig figures of that frame given.
pub fn frame_check_with(doc: &Document, set: &Set, shot: &ShotRecord, frame: u32, cam: &Camera, figures: &Figures) -> FrameCheck {
	let cast = doc.characters();
	enum Subject<'c> {
		Person(&'c CharacterRecord),
		Figure(&'c (String, Vec<SolidBox>)),
	}
	let subjects: Vec<Subject> = shot
		.subject_ids
		.iter()
		.filter_map(|id| match cast.iter().find(|c| c.id == *id && c.is_box_person()) {
			Some(c) => Some(Subject::Person(c)),
			None => figures.iter().find(|(f, solids)| f == id && !solids.is_empty()).map(Subject::Figure),
		})
		.collect();
	let p = Projector::of(cam);
	let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
	for subject in &subjects {
		let (min, max) = match subject {
			Subject::Person(c) => {
				let b = path::bounds_at(&path::root_path(c, frame as f64), path::scale_of(c));
				(b.min, b.max)
			}
			Subject::Figure((_, solids)) => {
				let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
				for s in solids {
					let (a, b) = s.aabb();
					for k in 0..3 {
						min[k] = min[k].min(a[k]);
						max[k] = max[k].max(b[k]);
					}
				}
				(min, max)
			}
		};
		for x in [min[0], max[0]] {
			for y in [min[1], max[1]] {
				for z in [min[2], max[2]] {
					let q = p.ndc([x, y, z], CHECK_NEAR, CHECK_FAR);
					lo = lo.min(q[1]);
					hi = hi.max(q[1]);
				}
			}
		}
	}
	let screen_fraction = if subjects.is_empty() { 0.0 } else { (hi - lo) / 2.0 };
	let checks = subjects
		.iter()
		.map(|s| match s {
			Subject::Person(c) => subject_check(c, frame, &p, set),
			Subject::Figure((id, solids)) => figure_check(id, solids, &p, set),
		})
		.collect();
	FrameCheck { frame, screen_fraction, size: size_word(screen_fraction), subjects: checks }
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
	/// The camera is inside one of its boxes: the picture shows nothing of that box (a box is drawn from outside).
	pub around: bool,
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

/// Whether a point of the picture is inside a convex outline (counter-clockwise, as `hull` gives it).
fn in_hull(hull: &[(f64, f64)], x: f64, y: f64) -> bool {
	let n = hull.len();
	n >= 3
		&& (0..n).all(|i| {
			let (a, b) = (hull[i], hull[(i + 1) % n]);
			(b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0) >= 0.0
		})
}

/// The bounds of an outline on the picture: (x0, x1, y0, y1).
fn bounds_of(hull: &[(f64, f64)]) -> (f64, f64, f64, f64) {
	let mut r = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
	for (x, y) in hull {
		r = (r.0.min(*x), r.1.max(*x), r.2.min(*y), r.3.max(*y));
	}
	r
}

/// The side of the sample grid over each of `parts` outlines, so a thing of several parts gets about as many
/// samples in all as one box gets: `most / sqrt(parts)`, at least `least`.
fn grid_side(most: usize, least: usize, parts: usize) -> usize {
	(math::ceil(most as f64 / math::sqrt(parts.max(1) as f64)) as usize).max(least).min(most)
}

/// What the camera shows of one thing made of `solids` (a person's box, or an object's parts).
fn seen(solids: &[SolidBox], own: &str, p: &Projector, blockers: &Blockers) -> Seen {
	let mut hulls = Vec::new();
	let mut behind = false;
	let mut around = false;
	for solid in solids {
		let (hull, b) = silhouette(solid, p);
		behind |= b;
		// a box the camera is inside is not drawn (a box is drawn from outside): it has no outline on the picture
		if solid.contains(p.eye) {
			around = true;
			hulls.push(Vec::new());
		} else {
			hulls.push(hull);
		}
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
	// the parts with an outline on the picture
	let drawn: Vec<usize> = (0..hulls.len()).filter(|i| hulls[*i].len() >= 3).collect();
	// share in frame: exact outline areas for one box. For several, sample points on a grid over EACH part's outline
	// (so a thin part far from the others is sampled as closely as a wide one), a point counted for the first part
	// whose outline holds it and weighed by its grid's cell: the area of the outlines' union.
	let share = if drawn.is_empty() {
		0.0
	} else if drawn.len() == 1 {
		let hull = &hulls[drawn[0]];
		let total = area(hull);
		if total > 0.0 { (area(&clip_to_frame(hull)) / total).min(1.0) } else { 0.0 }
	} else {
		let g = grid_side(SHARE_GRID, SHARE_GRID_LEAST, drawn.len());
		let (mut total, mut inside) = (0.0, 0.0);
		for (k, &i) in drawn.iter().enumerate() {
			let (x0, x1, y0, y1) = bounds_of(&hulls[i]);
			let (mut n_total, mut n_inside) = (0u32, 0u32);
			for a in 0..g {
				for b in 0..g {
					let nx = x0 + (x1 - x0) * (a as f64 + 0.5) / g as f64;
					let ny = y0 + (y1 - y0) * (b as f64 + 0.5) / g as f64;
					if !in_hull(&hulls[i], nx, ny) || drawn[..k].iter().any(|&j| in_hull(&hulls[j], nx, ny)) {
						continue;
					}
					n_total += 1;
					if nx.abs() <= 1.0 && ny.abs() <= 1.0 {
						n_inside += 1;
					}
				}
			}
			let cell = (x1 - x0) * (y1 - y0) / (g * g) as f64;
			total += cell * n_total as f64;
			inside += cell * n_inside as f64;
		}
		// Whether any of it is in the frame is exact (each outline cut to the frame). Where no sample point fell on
		// the part inside the frame, or on the thing at all, the exact areas of the parts stand in for the samples
		// (parts that overlap on the picture count twice there: a sliver's share, never 0 for a thing in the frame).
		let clipped: f64 = drawn.iter().map(|&i| area(&clip_to_frame(&hulls[i]))).sum();
		let whole: f64 = if total > 0.0 { total } else { drawn.iter().map(|&i| area(&hulls[i])).sum() };
		if !(whole > 0.0) || !(clipped > 0.0) {
			0.0
		} else if inside > 0.0 && total > 0.0 {
			(inside / total).min(1.0)
		} else {
			(clipped / whole).min(1.0)
		}
	};
	// hidden: rays through a grid over the part of EACH part's outline inside the frame. A ray counts for a part when
	// that part's front face is the thing's nearest surface on it, and it is hidden when another thing's surface comes
	// before it, as the picture's depth test decides (each hidden ray counts for the nearest such box). A ray weighs
	// its grid's cell, so the shares are shares of the picture's area; one box alone counts its rays.
	let (mut seen_w, mut hidden_w) = (0.0, 0.0);
	let mut by: Vec<(String, f64)> = Vec::new();
	if share > 0.0 {
		let g = grid_side(VIEW_GRID, VIEW_GRID_LEAST, drawn.len());
		for &i in &drawn {
			let (bx0, bx1, by0, by1) = bounds_of(&hulls[i]);
			let (x0, x1, y0, y1) = (bx0.max(-1.0), bx1.min(1.0), by0.max(-1.0), by1.min(1.0));
			if !(x1 > x0 && y1 > y0) {
				continue;
			}
			let weight = if drawn.len() == 1 { 1.0 } else { (x1 - x0) * (y1 - y0) / (g * g) as f64 };
			for a in 0..g {
				for b in 0..g {
					let nx = x0 + (x1 - x0) * (a as f64 + 0.5) / g as f64;
					let ny = y0 + (y1 - y0) * (b as f64 + 0.5) / g as f64;
					let (dir, length) = ray(p, nx, ny);
					let first = |solid: &SolidBox| first_surface(solid, p.eye, dir, length);
					let Some(own_d) = first(&solids[i]) else { continue };
					// another of its own parts is nearer on this ray (a tie goes to the earlier part): that part counts it
					if solids.iter().enumerate().any(|(j, s)| j != i && first(s).map_or(false, |d| d < own_d || (d == own_d && j < i))) {
						continue;
					}
					seen_w += weight;
					if let Some((id, _)) = blockers.first_on_ray(nx, ny, &first, own, own_d - VIEW_TIE_M) {
						hidden_w += weight;
						match by.iter_mut().find(|(i, _)| *i == id) {
							Some(slot) => slot.1 += weight,
							None => by.push((id, weight)),
						}
					}
				}
			}
		}
	}
	let hidden = if seen_w > 0.0 { Some(hidden_w / seen_w) } else { None };
	let mut by: Vec<(String, f64)> = by.into_iter().map(|(id, w)| (id, w / seen_w)).collect();
	by.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
	Seen { share, height, cut, hidden, by, around }
}

/// How a shot fact writes a record: by its script name when the kernel block binds one.
struct Words<'a> {
	/// (record id, script name)
	names: Vec<(String, String)>,
	set: &'a Set,
}

impl<'a> Words<'a> {
	fn new(doc: &Document, set: &'a Set) -> Words<'a> {
		Words { names: doc.kernel_block().names.into_iter().map(|n| (n.id, n.name)).collect(), set }
	}
	fn script_name(&self, id: &str) -> Option<&str> {
		self.names.iter().find(|(i, _)| i == id).map(|(_, n)| n.as_str())
	}
	/// A subject of the base's framing check: its script name, else its id.
	fn subject(&self, id: &str) -> String {
		self.script_name(id).unwrap_or(id).to_string()
	}
	/// A person or object of a `view` fact: its script name, else an object's id with its record name
	/// (`sculpt-k2 "bench"`), else the id.
	fn thing(&self, id: &str) -> String {
		self.script_name(id).map(|n| format!("{n}{}", self.set.bounded_note(id))).unwrap_or_else(|| self.set.label(Some(id)))
	}
}

fn pct(share: f64) -> String {
	format!("{}%", fmt_number(math::round(share * 100.0)))
}

/// Where a thing is for the camera at one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Where {
	/// Some of its outline is inside the frame.
	InFrame,
	/// In front of the lens plane, all of it outside the frame.
	Outside,
	/// Nothing of it is in front of the lens plane.
	Behind,
	/// The camera is inside it and the picture shows nothing of it.
	Around,
}

impl Where {
	fn of(s: &Seen) -> Where {
		if s.share > 0.0 {
			Where::InFrame
		} else if s.around {
			Where::Around
		} else if s.cut.contains(&"camera") && s.height == 0.0 {
			Where::Behind
		} else {
			Where::Outside
		}
	}
	fn as_str(self) -> &'static str {
		match self {
			Where::InFrame => "frame",
			Where::Outside => "outside",
			Where::Behind => "behind",
			Where::Around => "around",
		}
	}
}

/// What the camera shows of one thing over a run of neighbouring sampled frames: in frame all along and cut by the
/// same edges, or out of the frame all along in one way. Every number is rounded as it is told (shares and
/// heights to 0.01), then kept as (least, most) over the run.
#[derive(Clone, Debug, PartialEq)]
struct ViewRun {
	id: String,
	first: u32,
	last: u32,
	place: Where,
	cut: Vec<&'static str>,
	share: (f64, f64),
	height: (f64, f64),
	/// None while no frame of the run has in-frame surface that faces the camera.
	hidden: Option<(f64, f64)>,
	/// (id, least, most) of what hides it; least is 0 when a frame of the run lacks it.
	by: Vec<(String, f64, f64)>,
}

impl ViewRun {
	fn start(id: &str, frame: u32, s: &Seen) -> ViewRun {
		let (share, height) = (r2(s.share), r2(s.height));
		ViewRun {
			id: id.to_string(),
			first: frame,
			last: frame,
			place: Where::of(s),
			cut: s.cut.clone(),
			share: (share, share),
			height: (height, height),
			hidden: s.hidden.map(|h| (r2(h), r2(h))),
			by: s.by.iter().map(|(id, w)| (id.clone(), r2(*w), r2(*w))).collect(),
		}
	}
	/// Whether the next sampled frame continues this run.
	fn continues(&self, s: &Seen) -> bool {
		let place = Where::of(s);
		self.place == place && (place != Where::InFrame || self.cut == s.cut)
	}
	fn extend(&mut self, frame: u32, s: &Seen) {
		self.last = frame;
		let (share, height) = (r2(s.share), r2(s.height));
		self.share = (self.share.0.min(share), self.share.1.max(share));
		self.height = (self.height.0.min(height), self.height.1.max(height));
		if let Some(h) = s.hidden.map(r2) {
			self.hidden = Some(self.hidden.map_or((h, h), |(lo, hi)| (lo.min(h), hi.max(h))));
		}
		for slot in self.by.iter_mut() {
			match s.by.iter().find(|(id, _)| *id == slot.0) {
				Some((_, w)) => {
					slot.1 = slot.1.min(r2(*w));
					slot.2 = slot.2.max(r2(*w));
				}
				None => slot.1 = 0.0,
			}
		}
		for (id, w) in &s.by {
			if !self.by.iter().any(|slot| slot.0 == *id) {
				self.by.push((id.clone(), 0.0, r2(*w)));
			}
		}
	}
	/// What hides it, the largest share first (a stable order: equal shares keep the order they were met in).
	fn blockers(&self) -> Vec<&(String, f64, f64)> {
		let mut by: Vec<&(String, f64, f64)> = self.by.iter().filter(|b| b.2 > 0.0).collect();
		by.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
		by
	}
	/// `ana: 100% in frame, 0.62 of the frame height; cut by the left edge; 40% of what faces the camera hidden (30%
	/// by wall, 10% by bob)`; a number that changes over the run is written `31% to 100%`, a blocker's `up to 30%`;
	/// a share in the frame that rounds to 0 is written `under 1%`.
	fn text(&self, words: &Words) -> String {
		let name = words.thing(&self.id);
		match self.place {
			Where::InFrame => {}
			Where::Outside => return format!("{name}: not in frame"),
			Where::Behind => return format!("{name}: behind the camera"),
			Where::Around => return format!("{name}: the camera is inside it"),
		}
		let span = |lo: f64, hi: f64, write: &dyn Fn(f64) -> String| if lo == hi { write(lo) } else { format!("{} to {}", write(lo), write(hi)) };
		// a run is in the frame at every frame, so a share that rounds to 0 is a sliver, not nothing
		let in_frame = |share: f64| if share == 0.0 { "under 1%".to_string() } else { pct(share) };
		let mut text = format!("{name}: {} in frame, {} of the frame height", span(self.share.0, self.share.1, &in_frame), span(self.height.0, self.height.1, &fmt_number));
		if !self.cut.is_empty() {
			text.push_str(&format!("; cut by {}", self.cut.iter().map(|e| if *e == "camera" { "the camera's lens plane".to_string() } else { format!("the {e} edge") }).collect::<Vec<_>>().join(", ")));
		}
		if let Some((lo, hi)) = self.hidden.filter(|h| h.1 > 0.0) {
			text.push_str(&format!("; {} of what faces the camera hidden", span(lo, hi, &pct)));
			let by: Vec<String> = self.blockers().iter().map(|(id, least, most)| format!("{}{} by {}", if least == most { "" } else { "up to " }, pct(*most), words.thing(id))).collect();
			if !by.is_empty() {
				text.push_str(&format!(" ({})", by.join(", ")));
			}
		}
		text
	}
	/// The fields of an in-frame run.
	fn fields(&self) -> Value {
		let pair = |(lo, hi): (f64, f64)| Value::Arr(vec![Value::num(lo), Value::num(hi)]);
		Value::obj(vec![
			("of", Value::str(self.id.clone())),
			("inFrame", Value::Bool(true)),
			("share", pair(self.share)),
			("heightShare", pair(self.height)),
			("cut", Value::Arr(self.cut.iter().map(|e| Value::str(*e)).collect())),
			("hiddenShare", self.hidden.map(pair).unwrap_or(Value::Null)),
			("by", Value::Arr(self.blockers().iter().map(|(id, least, most)| Value::obj(vec![("id", Value::str(id.clone())), ("share", pair((*least, *most)))])).collect())),
		])
	}
}

/// What the camera shows of every visible box person and, in a human project, every rig figure the kernel reads
/// (cast order), then of every interpreted object whose name is not its id (document order), at one frame: (record
/// id, what is seen).
pub fn seen_at(doc: &Document, set: &Set, frame: u32, cam: &Camera) -> Vec<(String, Seen)> {
	seen_at_with(doc, set, frame, cam, &figures_of(doc, frame))
}

/// `seen_at` with the rig figures of that frame given.
pub fn seen_at_with(doc: &Document, set: &Set, frame: u32, cam: &Camera, figures: &Figures) -> Vec<(String, Seen)> {
	let p = Projector::of(cam);
	// (id, its boxes) of every shown person and figure, in cast order
	let mut cast: Vec<(String, Vec<SolidBox>)> = Vec::new();
	for c in doc.characters().iter().filter(|c| !c.hidden) {
		if c.is_box_person() {
			if let Some(s) = path::person_solid(&path::root_path(c, frame as f64), path::scale_of(c)) {
				cast.push((c.id.clone(), vec![s]));
			}
		} else if let Some((id, solids)) = figures.iter().find(|(id, solids)| *id == c.id && !solids.is_empty()) {
			cast.push((id.clone(), solids.clone()));
		}
	}
	let people: Vec<(String, SolidBox)> = cast.iter().flat_map(|(id, solids)| solids.iter().map(move |s| (id.clone(), s.clone()))).collect();
	let blockers = Blockers::new(set, &people, &p);
	let mut out = Vec::new();
	for (id, solids) in &cast {
		out.push((id.clone(), seen(solids, id, &p, &blockers)));
	}
	for (index, o) in set.objects.iter().enumerate() {
		if o.name.is_empty() || o.name == o.id {
			continue;
		}
		let solids: Vec<SolidBox> = set.boxes.iter().filter(|b| b.object == index).map(|b| b.solid.clone()).collect();
		if solids.is_empty() {
			continue;
		}
		out.push((o.id.clone(), seen(&solids, &o.id, &p, &blockers)));
	}
	out
}

/// The `view` measurements of one frame, each thing alone: (record id, the words of a one-frame run, the numbers as
/// they are told: `inFrame`, `share`, `heightShare`, `cut`, `hiddenShare`, `by`). For checks against pictures.
pub fn views_at(doc: &Document, set: &Set, frame: u32, cam: &Camera) -> Vec<(String, String, Vec<(&'static str, Value)>)> {
	let words = Words::new(doc, set);
	seen_at(doc, set, frame, cam)
		.into_iter()
		.map(|(id, s)| {
			let text = ViewRun::start(&id, frame, &s).text(&words);
			let fields = vec![
				("inFrame", Value::Bool(s.share > 0.0)),
				("share", Value::num(r2(s.share))),
				("heightShare", Value::num(r2(s.height))),
				("cut", Value::Arr(s.cut.iter().map(|e| Value::str(*e)).collect())),
				("hiddenShare", s.hidden.map(|h| Value::num(r2(h))).unwrap_or(Value::Null)),
				("by", Value::Arr(s.by.iter().map(|(id, w)| Value::obj(vec![("id", Value::str(id.clone())), ("share", Value::num(r2(*w)))])).collect())),
			];
			(id, text, fields)
		})
		.collect()
}

/// The `view` facts of a shot from its runs: each thing's in-frame runs (things in the order they were measured,
/// runs in frame order), then what is not in the frame, the things of one run and one way listed together.
fn view_facts(shot_id: &str, order: &[String], runs: &[ViewRun], words: &Words) -> Vec<Fact> {
	let mut out = Vec::new();
	for id in order {
		for run in runs.iter().filter(|r| r.id == *id && r.place == Where::InFrame) {
			out.push(Fact { kind: FactKind::View, subject: shot_id.to_string(), frames: (run.first, run.last), text: run.text(words), data: run.fields() });
		}
	}
	let mut groups: Vec<((u32, u32, Where), Vec<&str>)> = Vec::new();
	for id in order {
		for run in runs.iter().filter(|r| r.id == *id && r.place != Where::InFrame) {
			let key = (run.first, run.last, run.place);
			match groups.iter_mut().find(|(k, _)| *k == key) {
				Some((_, ids)) => ids.push(&run.id),
				None => groups.push((key, vec![&run.id])),
			}
		}
	}
	groups.sort_by_key(|(key, _)| *key);
	for ((first, last, place), ids) in groups {
		let names: Vec<String> = ids.iter().map(|id| words.thing(id)).collect();
		let lead = match place {
			Where::Behind => "behind the camera",
			Where::Around => "the camera is inside",
			_ => "not in frame",
		};
		let data = Value::obj(vec![("inFrame", Value::Bool(false)), ("where", Value::str(place.as_str())), ("things", Value::Arr(ids.iter().map(|id| Value::str(*id)).collect()))]);
		out.push(Fact { kind: FactKind::View, subject: shot_id.to_string(), frames: (first, last), text: format!("{lead}: {}", names.join(", ")), data });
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
	let words = Words::new(doc, set);
	let mut size = Runs::new();
	let mut subject = Runs::new();
	// view runs in the order they began; `open`: the run of each thing that holds the sampled frame before this one
	let mut runs: Vec<ViewRun> = Vec::new();
	let mut open: Vec<(String, usize)> = Vec::new();
	let mut order: Vec<String> = Vec::new();
	let mut prev: Option<u32> = None;
	// a human project: the rig figures and the objects a take moves, per frame (the world read once)
	let world = if doc.form() == cc_doc::model::Form::Human { crate::body::World::of(doc).ok() } else { None };
	for frame in frames {
		let (moved, figures) = match &world {
			Some(w) => (Some(w.set_at(frame)), w.figures_at(frame)),
			None => (None, Vec::new()),
		};
		let set = moved.as_ref().unwrap_or(set);
		let cam = match camera::camera_of_shot(doc, shot, frame as f64) {
			Ok(cam) => cam,
			Err(error) => {
				return vec![Fact { kind: FactKind::NotMeasured, subject: shot.id.clone(), frames: (shot.start_frame as u32, shot.end_frame as u32), text: error.message, data: Value::obj(Vec::<(&str, Value)>::new()) }];
			}
		};
		let check = frame_check_with(doc, set, shot, frame, &cam, &figures);
		if !check.subjects.is_empty() {
			let f = r2(check.screen_fraction);
			size.add("size".into(), frame, prev, Fact { kind: FactKind::Size, subject: shot.id.clone(), frames: (frame, frame), text: format!("reads as {}", check.size), data: Value::obj(vec![("derivedSize", Value::str(check.size)), ("screenFraction", Value::Arr(vec![Value::num(f), Value::num(f)]))]) }, |d, i| widen(d, i, "screenFraction"));
		}
		for s in &check.subjects {
			let name = words.subject(&s.id);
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
		let mut still: Vec<(String, usize)> = Vec::new();
		for (id, s) in seen_at_with(doc, set, frame, &cam, &figures) {
			if !order.contains(&id) {
				order.push(id.clone());
			}
			let at = match open.iter().find(|(i, _)| *i == id).map(|(_, at)| *at).filter(|at| runs[*at].continues(&s)) {
				Some(at) => {
					runs[at].extend(frame, &s);
					at
				}
				None => {
					runs.push(ViewRun::start(&id, frame, &s));
					runs.len() - 1
				}
			};
			still.push((id, at));
		}
		open = still;
		prev = Some(frame);
	}
	// per subject: cut, behind, hidden in that order, each series in frame order
	let mut by_subject: Vec<Fact> = Vec::new();
	for id in &shot.subject_ids {
		for kind in [FactKind::Cut, FactKind::Behind, FactKind::Hidden] {
			by_subject.extend(subject.facts.iter().filter(|f| f.kind == kind && f.data.get("subjectId").and_then(Value::as_str) == Some(id)).cloned());
		}
	}
	let mut out = size.facts;
	out.extend(by_subject);
	out.extend(view_facts(&shot.id, &order, &runs, &words));
	out
}

/// Whether a placement's person is drawn at all: used by the renderer and the views (hidden rows are not).
pub fn visible_people(doc: &Document) -> Vec<CharacterRecord> {
	doc.characters().into_iter().filter(|c| c.is_box_person() && !c.hidden).collect()
}

// ---- Which things a shot's camera is in or looks through (the eval answer's choice of `view` facts, CONTRACT.md 8)

/// The lowest and highest corner of boxes, none for no box.
fn bounds_of_solids<'s>(solids: impl Iterator<Item = &'s SolidBox>) -> Option<(V3, V3)> {
	let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for s in solids {
		let (a, b) = s.aabb();
		for k in 0..3 {
			lo[k] = lo[k].min(a[k]);
			hi[k] = hi[k].max(b[k]);
		}
	}
	lo[0].is_finite().then_some((lo, hi))
}

/// Whether the segment from `a` to `b` meets the axis-aligned box [lo, hi] (its ends included).
fn segment_meets(a: V3, b: V3, lo: V3, hi: V3) -> bool {
	let (mut t0, mut t1) = (0.0f64, 1.0f64);
	for k in 0..3 {
		let d = b[k] - a[k];
		if d.abs() < 1e-12 {
			if a[k] < lo[k] || a[k] > hi[k] {
				return false;
			}
			continue;
		}
		let (mut u, mut v) = ((lo[k] - a[k]) / d, (hi[k] - a[k]) / d);
		if u > v {
			std::mem::swap(&mut u, &mut v);
		}
		t0 = t0.max(u);
		t1 = t1.min(v);
		if t0 > t1 {
			return false;
		}
	}
	true
}

/// The things of `view` (every named object, as `seen_at` takes them) whose bounds hold the camera, or meet the
/// sight line from the camera to the middle of a shown person or of a subject of the shot, at any of the shot's
/// sampled frames: what the camera is inside (a room around it) or looks through (a doorway, the gap between two
/// shelves, a car's window). Record ids in document order. Bounds are the world box of all the thing's parts at that
/// frame, so a gap between its parts counts as part of it. A shot whose camera cannot be sampled has none.
pub fn sight_things(doc: &Document, set: &Set, shot: &ShotRecord, extra: &[u32]) -> Vec<String> {
	let world = if doc.form() == cc_doc::model::Form::Human { crate::body::World::of(doc).ok() } else { None };
	let mut hit = vec![false; set.objects.len()];
	for frame in sampled_frames(shot, extra) {
		let (moved, figures) = match &world {
			Some(w) => (Some(w.set_at(frame)), w.figures_at(frame)),
			None => (None, Vec::new()),
		};
		let set = moved.as_ref().unwrap_or(set);
		let Ok(cam) = camera::camera_of_shot(doc, shot, frame as f64) else { return Vec::new() };
		let eye: V3 = cam.position;
		// the middle of each shown person and rig figure, and of each subject that is an object
		let mut targets: Vec<V3> = Vec::new();
		let middle = |(lo, hi): (V3, V3)| [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
		for c in doc.characters().iter().filter(|c| !c.hidden) {
			if c.is_box_person() {
				if let Some(s) = path::person_solid(&path::root_path(c, frame as f64), path::scale_of(c)) {
					targets.extend(bounds_of_solids(std::iter::once(&s)).map(middle));
				}
			} else if let Some((_, solids)) = figures.iter().find(|(id, _)| *id == c.id) {
				targets.extend(bounds_of_solids(solids.iter()).map(middle));
			}
		}
		for id in &shot.subject_ids {
			if let Some(index) = set.objects.iter().position(|o| o.id == *id) {
				targets.extend(bounds_of_solids(set.boxes.iter().filter(|b| b.object == index).map(|b| &b.solid)).map(middle));
			}
		}
		for (index, o) in set.objects.iter().enumerate() {
			if hit[index] || o.name.is_empty() || o.name == o.id {
				continue;
			}
			let Some((lo, hi)) = bounds_of_solids(set.boxes.iter().filter(|b| b.object == index).map(|b| &b.solid)) else { continue };
			let holds = (0..3).all(|k| eye[k] >= lo[k] && eye[k] <= hi[k]);
			hit[index] = holds || targets.iter().any(|t| segment_meets(eye, *t, lo, hi));
		}
	}
	set.objects.iter().zip(hit).filter(|(_, h)| *h).map(|(o, _)| o.id.clone()).collect()
}

/// A `view` fact listing out-of-frame things of a shot (as `shot_facts` writes it) for the things `ids` alone, in
/// the order given: `not in frame: door, lamp` with the fields `inFrame: false`, `where`, `things`.
pub fn out_of_frame_fact(doc: &Document, shot_id: &str, frames: (u32, u32), place: &str, ids: &[String]) -> Fact {
	let set = Set::of(doc);
	let words = Words::new(doc, &set);
	let lead = match place {
		"behind" => "behind the camera",
		"around" => "the camera is inside",
		_ => "not in frame",
	};
	let names: Vec<String> = ids.iter().map(|id| words.thing(id)).collect();
	let data = Value::obj(vec![("inFrame", Value::Bool(false)), ("where", Value::str(place)), ("things", Value::Arr(ids.iter().map(|id| Value::str(id.clone())).collect()))]);
	Fact { kind: FactKind::View, subject: shot_id.to_string(), frames, text: format!("{lead}: {}", names.join(", ")), data }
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
