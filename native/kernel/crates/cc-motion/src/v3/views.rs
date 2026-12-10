//! Port of `src/motion3/views.js` (151 lines). C11 own views: the cameras of a verify_result contact_sheet with
//! `views`, the agent's own cameras around the subject, never the user's shot camera. A view stays at one place for
//! every frame of the sheet (or rides with the focus when it travels farther than its size) and frames what matters
//! over those frames (the focus refs, else the whole character, plus any trail).
//!   front          in front of the character, 10 degrees up
//!   side           from the side the focus is on (the right when centred), 10 degrees up
//!   three-quarter  between front and that side, 25 degrees up
//!   top            straight down, the character's forward up the image
//! depthViews adds a view when the asked ones would hide depth (APART).
use super::edit_lanes::{Body, CompiledOut, Lanes};
use super::refs::{frame_index, parse, ref_point};
use super::sightline::FocusPoint;
use crate::math::{acos, atan, cos, sin, tan, PI};
use cc_pose::m::motion3_compiler_math::r3::{add, apply, cross, dot, norm, quat_from_mat, scale, sub, M3, V};
use std::collections::BTreeMap;

const FOV: f64 = 35.0;
const MIN_FOV: f64 = 12.0;
const DEPTH_RATIO: f64 = 1.8;
const MARGIN: f64 = 1.12;
const PAD: f64 = 0.06;
const MIN_HALF: f64 = 0.15;
const MIN_DEPTH: f64 = 0.35;
const UP: V = [0.0, 1.0, 0.0];

fn elevation(name: &str) -> f64 {
	match name {
		"front" | "side" => 10.0,
		"three-quarter" => 25.0,
		_ => f64::NAN,
	}
}
fn rad(d: f64) -> f64 {
	(d * PI) / 180.0
}
fn mean(points: &[V]) -> V {
	scale(points.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / crate::math::max(1.0, points.len() as f64))
}
fn joints_at<O: CompiledOut + ?Sized>(out: &O, f: i64) -> Vec<V> {
	frame_index(out, f).and_then(|i| out.state(i)).map(|s| s.p.iter().flatten().copied().collect()).unwrap_or_default()
}
fn corners(b: &Body) -> Vec<V> {
	let mut out = Vec::with_capacity(8);
	for x in [-1.0, 1.0] {
		for y in [0.0, 2.0] {
			for z in [-1.0, 1.0] {
				out.push(add(b.pos, apply(&b.r, [x * b.half[0], y * b.half[1], z * b.half[2]])));
			}
		}
	}
	out
}
/// A bare `object:<id>` (no .center/.top/.base): its id.
fn bare_object(r: &str) -> Option<String> {
	parse(r).filter(|p| p.kind == "object" && p.point.as_deref() != Some("center") && p.point.as_deref() != Some("top") && p.point.as_deref() != Some("base")).and_then(|p| {
		// BARE_OBJECT = /^object:(.+?)(\.(?:center|top|base))?$/s: a .rim ref is the bare name "<id>.rim"
		match p.point.as_deref() {
			None => Some(p.name),
			Some("rim") => Some(format!("{}.rim", p.name)),
			_ => None,
		}
	})
}

/// World points of a ref at frame f: a bare object:<id> is its part boxes' corners, any other ref its point.
fn ref_points<L: Lanes>(l: &L, out: &L::Out, f: i64, r: &str) -> Vec<V> {
	if let Some(id) = bare_object(r) {
		return l.object_boxes_at(out, &id, f).unwrap_or_default().iter().flat_map(corners).collect();
	}
	ref_point(l, out, f, r).into_iter().collect()
}

/// The character's horizontal left and forward over the frames (the hip line, summed).
fn facing_of<L: Lanes>(l: &L, out: &L::Out, frames: &[i64]) -> (V, V) {
	let sk = out.sk();
	let idx = |n: &str| l.resolve_bone(sk, n).0.and_then(|b| sk.idx(&b));
	let (li, ri) = (idx("LeftUpLeg"), idx("RightUpLeg"));
	let mut v = [0.0; 3];
	for &f in frames {
		let s = frame_index(out, f).and_then(|i| out.state(i));
		if let (Some(s), Some(li), Some(ri)) = (s, li, ri) {
			if let (Some(Some(a)), Some(Some(b))) = (s.p.get(li), s.p.get(ri)) {
				let d = sub(*a, *b);
				v = add(v, [d[0], 0.0, d[2]]);
			}
		}
	}
	let left = if crate::math::hypot2(v[0], v[2]) > 1e-6 { norm(v) } else { [1.0, 0.0, 0.0] };
	(left, cross(left, UP))
}

/// A trail point: { f, p }.
#[derive(Clone, Debug, PartialEq)]
pub struct TrailPoint {
	pub f: i64,
	pub p: V,
}

/// `trailPoints(out, ref, [lo, hi])`: the path of a ref over absolute frames lo..hi where it is known.
pub fn trail_points<L: Lanes>(l: &L, out: &L::Out, r: &str, lo: i64, hi: i64) -> Vec<TrailPoint> {
	(lo..=hi).filter_map(|f| ref_point(l, out, f, r).map(|p| TrailPoint { f, p })).collect()
}

/// A view camera.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewCamera {
	pub name: String,
	pub eye: V,
	pub target: V,
	/// [x, y, z, w]
	pub quaternion: [f64; 4],
	pub fov_deg: f64,
	pub aspect: f64,
	pub right: V,
	pub up: V,
	pub back: V,
	pub tan_v: f64,
	pub tan_h: f64,
	/// A riding view: frame -> the focus's travel there (rideOf).
	pub ride: Option<BTreeMap<i64, V>>,
}

fn cols(a: V, b: V, c: V) -> M3 {
	[[a[0], b[0], c[0]], [a[1], b[1], c[1]], [a[2], b[2], c[2]]]
}

/// A camera at `back` (unit, target to eye) whose frustum holds every point (with PAD) at MARGIN.
fn fit(name: &str, points: &[V], back: V, up_hint: V, aspect: f64) -> ViewCamera {
	use crate::math::{max_of, min_of};
	let right = norm(cross(up_hint, back));
	let up = cross(back, right);
	let c0 = mean(points);
	let rel: Vec<V> = points.iter().map(|p| sub(*p, c0)).collect();
	let xs: Vec<f64> = rel.iter().map(|q| dot(*q, right)).collect();
	let ys: Vec<f64> = rel.iter().map(|q| dot(*q, up)).collect();
	let zs: Vec<f64> = rel.iter().map(|q| dot(*q, back)).collect();
	let cx = (min_of(&xs) + max_of(&xs)) / 2.0;
	let cy = (min_of(&ys) + max_of(&ys)) / 2.0;
	let target = add(c0, add(scale(right, cx), scale(up, cy)));
	let half = |i: usize| crate::math::max(crate::math::max((xs[i] - cx).abs() + PAD, MIN_HALF) / aspect, crate::math::max((ys[i] - cy).abs() + PAD, MIN_HALF));
	let need = |d: f64| max_of(&(0..rel.len()).map(|i| MARGIN * half(i) / (d - zs[i])).collect::<Vec<_>>());
	let (near, far) = (max_of(&zs), min_of(&zs));
	let mut d = crate::math::max(near + MIN_DEPTH, near + (near - far) / (DEPTH_RATIO - 1.0));
	let mut tan_v = need(d);
	if tan_v > tan(rad(FOV / 2.0)) {
		// too close for the widest lens: back off at FOV until every point fits
		tan_v = tan(rad(FOV / 2.0));
		let mut all = vec![d];
		all.extend((0..rel.len()).map(|i| zs[i] + MARGIN * half(i) / tan_v));
		d = max_of(&all);
	} else {
		tan_v = crate::math::max(tan_v, tan(rad(MIN_FOV / 2.0)));
	}
	let eye = add(target, scale(back, d));
	let fov_deg = crate::math::round((2.0 * atan(tan_v) * 180.0 / PI) * 100.0) / 100.0;
	let tan_v = tan(rad(fov_deg / 2.0));
	let quaternion = quat_from_mat(&cols(right, up, back));
	ViewCamera { name: name.to_string(), eye, target, quaternion, fov_deg, aspect, right, up, back, tan_v, tan_h: tan_v * aspect, ride: None }
}

/// A trail handed to viewCameras: its points.
pub struct Trail<'a> {
	pub points: &'a [TrailPoint],
}

/// `viewCameras(out, { views, frames, focus, trails, aspect })`: one camera per view name over `frames`, framed on
/// the focus refs' points at those frames (none, or none known there: every joint of the character) and every trail
/// point. Deterministic.
pub fn view_cameras<L: Lanes>(l: &L, out: &L::Out, views: &[String], frames: &[i64], focus: &[String], trails: &[Trail], aspect: f64) -> Vec<ViewCamera> {
	let ride = ride_of(l, out, frames, focus);
	let mut points: Vec<V> = frames
		.iter()
		.flat_map(|&f| {
			let ride = &ride;
			focus.iter().flat_map(move |r| ref_points(l, out, f, r)).map(move |p| match ride.as_ref().and_then(|m| m.get(&f)) {
				Some(d) => sub(p, *d),
				// JS: ride[f] of a frame where the focus was unknown is undefined, and sub(p, undefined) gives NaN
				None if ride.is_some() => [f64::NAN; 3],
				None => p,
			})
		})
		.collect();
	let body: Vec<V> = frames.iter().flat_map(|&f| joints_at(out, f)).collect();
	if points.is_empty() {
		points = body;
	}
	points.extend(trails.iter().flat_map(|t| t.points.iter().map(|q| q.p)));
	if points.is_empty() {
		return Vec::new();
	}
	let (left, forward) = facing_of(l, out, frames);
	let hips_i = out.sk().idx("Hips");
	let hip_points: Vec<V> = frames.iter().filter_map(|&f| frame_index(out, f).and_then(|i| out.state(i)).and_then(|s| hips_i.and_then(|h| s.p.get(h).copied().flatten()))).collect();
	let hips = mean(&hip_points);
	let side = if !focus.is_empty() && dot(sub(mean(&points), hips), left) > 0.02 { left } else { scale(left, -1.0) };
	views
		.iter()
		.map(|name| {
			let mut cam = if name == "top" {
				fit(name, &points, UP, forward, aspect)
			} else {
				let e = rad(elevation(name));
				let dir = if name == "front" {
					forward
				} else if name == "side" {
					side
				} else {
					norm(add(forward, side))
				};
				fit(name, &points, add(scale(dir, cos(e)), scale(UP, sin(e))), UP, aspect)
			};
			cam.ride = ride.clone();
			cam
		})
		.collect()
}

/// The focus's travel over the frames: { frame: its centre there less its mean centre } when it moves farther than
/// its own size, else None. A riding view keeps its place relative to the focus (cameraAt).
fn ride_of<L: Lanes>(l: &L, out: &L::Out, frames: &[i64], focus: &[String]) -> Option<BTreeMap<i64, V>> {
	if focus.is_empty() {
		return None;
	}
	let at: Vec<(i64, Vec<V>)> = frames.iter().map(|&f| (f, focus.iter().flat_map(|r| ref_points(l, out, f, r)).collect::<Vec<V>>())).filter(|(_, p)| !p.is_empty()).collect();
	if at.len() < 2 {
		return None;
	}
	let centres: Vec<V> = at.iter().map(|(_, p)| mean(p)).collect();
	let mid = mean(&centres);
	let mut sizes = vec![MIN_HALF];
	for (i, (_, pts)) in at.iter().enumerate() {
		sizes.push(crate::math::max_of(&pts.iter().map(|p| crate::math::hypot(&sub(*p, centres[i]))).collect::<Vec<_>>()));
	}
	let size = crate::math::max_of(&sizes);
	if crate::math::max_of(&centres.iter().map(|c| crate::math::hypot(&sub(*c, mid))).collect::<Vec<_>>()) <= size {
		return None;
	}
	Some(at.iter().enumerate().map(|(i, (f, _))| (*f, sub(centres[i], mid))).collect())
}

/// `cameraAt(cam, frame)`: a riding view moved by the focus's travel there, else cam itself.
pub fn camera_at(cam: &ViewCamera, frame: i64) -> ViewCamera {
	match cam.ride.as_ref().and_then(|r| r.get(&frame)) {
		Some(d) => ViewCamera { eye: add(cam.eye, *d), target: add(cam.target, *d), ..cam.clone() },
		None => cam.clone(),
	}
}

// A picture hides distance along its own line of sight, so a sheet holds two views at least APART degrees apart.
// LOOK is each view's nominal direction: azimuth from the character's forward, elevation.
const APART: f64 = 60.0;
fn look(name: &str) -> Option<[f64; 2]> {
	match name {
		"front" => Some([0.0, 10.0]),
		"side" => Some([90.0, 10.0]),
		"three-quarter" => Some([45.0, 25.0]),
		"top" => Some([0.0, 90.0]),
		_ => None,
	}
}
fn look_dir(name: &str) -> V {
	let [a, e] = look(name).map(|x| x.map(rad)).unwrap_or([f64::NAN; 2]);
	[cos(e) * sin(a), sin(e), cos(e) * cos(a)]
}
fn apart_deg(a: &str, b: &str) -> f64 {
	crate::math::round(acos(crate::math::min(1.0, dot(look_dir(a), look_dir(b)))) * 180.0 / PI)
}
fn spread(views: &[String]) -> bool {
	views.iter().enumerate().any(|(i, a)| views[i + 1..].iter().any(|b| apart_deg(a, b) >= APART))
}

/// `depthViews(views)`: the views a sheet renders and the one added, { view, reason }, or None.
pub fn depth_views(views: &[String]) -> (Vec<String>, Option<(Option<String>, String)>) {
	if spread(views) {
		return (views.to_vec(), None);
	}
	let view = ["side", "front", "top"].iter().find(|name| !views.iter().any(|v| v == *name) && spread(&[views.to_vec(), vec![name.to_string()]].concat())).map(|s| s.to_string());
	let line = if views.len() > 1 {
		format!("{} look along nearly one line ({} degrees apart)", views.join(" and "), crate::math::num_str(apart_deg(&views[0], &views[1])))
	} else {
		format!("{} alone looks along one line", views.first().map(String::as_str).unwrap_or("undefined"))
	};
	let v = view.clone().unwrap_or_else(|| "undefined".into());
	let mut all = views.to_vec();
	all.push(v.clone());
	(all, Some((view, format!("{line}, so a gap along it (toward or away from the camera) does not show; {v} looks across it"))))
}

/// `focusPoints(out, f, focus)`: the focus refs' middles at frame f, for sightlines; own the bodies of the object a
/// bare object:<id> ref is (a group's parts).
pub fn focus_points<L: Lanes>(l: &L, out: &L::Out, f: i64, focus: &[String]) -> Vec<FocusPoint> {
	focus
		.iter()
		.filter_map(|r| {
			let points = ref_points(l, out, f, r);
			if points.is_empty() {
				return None;
			}
			let own = bare_object(r).map(|id| l.parts_of(out.scene(), &id)).unwrap_or_default();
			Some(FocusPoint { p: mean(&points), own })
		})
		.collect()
}

/// `projectPoint(cam, p, width, height)`: pixel [x, y] of world point p, y counted from the bottom row; None behind it.
pub fn project_point(cam: &ViewCamera, p: V, width: f64, height: f64) -> Option<[f64; 2]> {
	let rel = sub(p, cam.eye);
	let depth = -dot(rel, cam.back);
	if depth < 0.05 {
		return None;
	}
	Some([((dot(rel, cam.right) / (depth * cam.tan_h) + 1.0) / 2.0) * width, ((dot(rel, cam.up) / (depth * cam.tan_v) + 1.0) / 2.0) * height])
}

#[cfg(test)]
mod tests {
	use super::*;

	fn names(v: &[&str]) -> Vec<String> {
		v.iter().map(|s| s.to_string()).collect()
	}

	#[test]
	fn depth_views_adds_a_crossing_view() {
		assert_eq!(depth_views(&names(&["front", "side"])), (names(&["front", "side"]), None));
		let (views, added) = depth_views(&names(&["front", "three-quarter"]));
		assert_eq!(views, names(&["front", "three-quarter", "side"]));
		let (view, reason) = added.unwrap();
		assert_eq!(view.as_deref(), Some("side"));
		assert_eq!(reason, "front and three-quarter look along nearly one line (45 degrees apart), so a gap along it (toward or away from the camera) does not show; side looks across it");
		let (views, added) = depth_views(&names(&["front"]));
		assert_eq!(views, names(&["front", "side"]));
		assert!(added.unwrap().1.starts_with("front alone looks along one line"));
	}

	#[test]
	fn fit_frames_the_points() {
		let pts = [[0.0, 0.0, 0.0], [0.0, 1.8, 0.0], [0.3, 1.0, 0.0], [-0.3, 1.0, 0.0]];
		let cam = fit("front", &pts, [0.0, 0.0, 1.0], UP, 1.0);
		assert_eq!(cam.fov_deg, 35.0);
		assert!(cam.eye[2] > 2.0);
		for p in pts {
			let px = project_point(&cam, p, 100.0, 100.0).unwrap();
			assert!(px[0] >= 0.0 && px[0] <= 100.0 && px[1] >= 0.0 && px[1] <= 100.0);
		}
		assert!(project_point(&cam, [0.0, 0.0, 10.0], 100.0, 100.0).is_none());
		assert_eq!(bare_object("object:cup"), Some("cup".into()));
		assert_eq!(bare_object("object:cup.top"), None);
		assert_eq!(bare_object("object:cup.rim"), Some("cup.rim".into()));
	}
}
