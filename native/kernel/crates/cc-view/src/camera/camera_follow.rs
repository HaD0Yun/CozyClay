//! Port of `src/camera-follow.js` (576 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! The follow and rail cameras derived offline from the subject's per-frame trajectory: the rail (a centripetal
//! cubic spline through simplified control points), the dolly grip (springs on a fixed step) and the operator's aim.
//! `followFramingFromCamera` (the shot panel's measure of a hand-placed camera) was added by lane page-math, whose
//! glue `src/kernel/page-math.js` the page calls. Not ported: `prepareRailBend` (no caller left in the page).

use super::camera_follow_bounds::{framed_aim, steer_budget, steer_lead};
use super::controls::aim_at;
use super::dolly_spring::{joined_step, pull_reach, substepped_spring_step};
use super::monotone_cubic::monotone_cubic_at;
use super::speed_envelope::{timing_progress, Timing};
use super::three_math::Vector3;
use cc_doc::math;

/// `Math.exp`, which `cc_doc::math` does not have: `pow(e, x)` of the same library (a few ulp from the C exp).
pub fn exp(x: f64) -> f64 {
	math::pow(core::f64::consts::E, x)
}

fn omega_for(response: f64) -> f64 {
	4.6 / response.max(0.05)
}

fn spring_step(pos: f64, vel: f64, target: f64, omega: f64, dt: f64) -> (f64, f64) {
	let acc = omega * omega * (target - pos) - 2.0 * omega * vel;
	let next_vel = vel + acc * dt;
	(pos + next_vel * dt, next_vel)
}

const PITCH_LIMIT: f64 = (85.0 * math::PI) / 180.0;

fn offset_pitch(pitch: f64, offset_deg: f64) -> f64 {
	let safe = (-170f64).max((if offset_deg.is_finite() { offset_deg } else { 0.0 }).min(170.0));
	(-PITCH_LIMIT).max((pitch + (safe * math::PI) / 180.0).min(PITCH_LIMIT))
}

/// JS `followFixedTimestep(fps)`.
pub fn follow_fixed_timestep(fps: f64) -> f64 {
	1.0 / (if fps.is_finite() { fps } else { 0.0 }).max(1.0)
}

/// A ground point (x, z) with an optional aim height (`y`, read by a rail aimed per frame).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
	pub x: f64,
	pub y: Option<f64>,
	pub z: f64,
}

/// The follow parameters (`FOLLOW_DEFAULTS` overlaid with a block's `followCam` and the shot's extras).
#[derive(Debug, Clone, PartialEq)]
pub struct FollowParams {
	pub distance: f64,
	pub height: f64,
	pub response: f64,
	pub aim_response: f64,
	pub lead: f64,
	pub aim_height: f64,
	pub pitch_offset_deg: f64,
	pub orbit_offset_deg: f64,
	/// "head" or "nearest".
	pub rail_start_mode: String,
	pub lens_half_tan: f64,
	pub dir_blend: f64,
	pub initial_dir: Option<(f64, f64)>,
	/// The crane marks `(t, height)` (`cranePoints`: the canonical points or the legacy start/end pair).
	pub crane: Option<Vec<(f64, f64)>>,
	pub dolly_timing: Option<Timing>,
	pub search_window: f64,
	pub distance_influence: f64,
	pub aim_per_frame: bool,
}

impl Default for FollowParams {
	/// JS `FOLLOW_DEFAULTS` (with buildRailFollowTrack's `searchWindow` 2.5 and `distanceInfluence` 0.35).
	fn default() -> Self {
		FollowParams {
			distance: 3.0,
			height: 1.6,
			response: 0.7,
			aim_response: 0.35,
			lead: 0.25,
			aim_height: 1.35,
			pitch_offset_deg: 0.0,
			orbit_offset_deg: 0.0,
			rail_start_mode: "head".into(),
			lens_half_tan: f64::INFINITY,
			dir_blend: 0.05,
			initial_dir: None,
			crane: None,
			dolly_timing: None,
			search_window: 2.5,
			distance_influence: 0.35,
			aim_per_frame: false,
		}
	}
}

/// One sample of a follow or rail track: position, look angles, and on a rail the arc position `s`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackSample {
	pub pos: Vector3,
	pub yaw: f64,
	pub pitch: f64,
	pub s: Option<f64>,
}

fn normalize(x: f64, z: f64) -> (f64, f64) {
	let len = math::hypot(x, z).max(1e-9);
	(x / len, z / len)
}

fn rotate_direction(d: (f64, f64), degrees: f64) -> (f64, f64) {
	let angle = ((if degrees.is_finite() { degrees } else { 0.0 }) * math::PI) / 180.0;
	let (cos, sin) = (math::cos(angle), math::sin(angle));
	(d.0 * cos - d.1 * sin, d.0 * sin + d.1 * cos)
}

/// JS `travelDirections(subject, fps, initialDir, blend)`.
pub fn travel_directions(subject: &[Ground], fps: f64, initial_dir: Option<(f64, f64)>, blend: f64) -> Vec<(f64, f64)> {
	let mut dirs = Vec::with_capacity(subject.len());
	let mut dir = initial_dir.filter(|d| math::hypot(d.0, d.1) > 1e-6).map(|d| normalize(d.0, d.1));
	let (mut vx, mut vz) = (0.0, 0.0);
	for f in 0..subject.len() {
		if f > 0 {
			vx += ((subject[f].x - subject[f - 1].x) * fps - vx) * blend;
			vz += ((subject[f].z - subject[f - 1].z) * fps - vz) * blend;
		}
		if math::hypot(vx, vz) > 0.15 {
			dir = Some(normalize(vx, vz));
		}
		if dir.is_none() {
			for probe in f + 1..subject.len() {
				let dx = subject[probe].x - subject[f].x;
				let dz = subject[probe].z - subject[f].z;
				if math::hypot(dx, dz) > 0.05 {
					dir = Some(normalize(dx, dz));
					break;
				}
			}
			if dir.is_none() {
				dir = Some((0.0, 1.0));
			}
		}
		dirs.push(dir.unwrap());
	}
	dirs
}

fn smoothed_velocities(subject: &[Ground], fps: f64) -> Vec<(f64, f64)> {
	let (mut vx, mut vz) = (0.0, 0.0);
	let blend = 0.25;
	(0..subject.len())
		.map(|f| {
			if f > 0 {
				vx += ((subject[f].x - subject[f - 1].x) * fps - vx) * blend;
				vz += ((subject[f].z - subject[f - 1].z) * fps - vz) * blend;
			}
			(vx, vz)
		})
		.collect()
}

/// JS `buildFollowTrack(subject, fps, params)`: the free follow, one sample per subject frame.
pub fn build_follow_track(subject: &[Ground], fps: f64, p: &FollowParams) -> Vec<TrackSample> {
	if subject.is_empty() {
		return Vec::new();
	}
	let ground: Vec<(f64, f64)> = subject.iter().map(|g| (g.x, g.z)).collect();
	let dt = follow_fixed_timestep(fps);
	let dirs = travel_directions(subject, fps, p.initial_dir, p.dir_blend);
	let offsets: Vec<(f64, f64)> = dirs.iter().map(|d| rotate_direction((-d.0, -d.1), p.orbit_offset_deg)).collect();
	let vels = smoothed_velocities(subject, fps);
	let omega = omega_for(p.response);
	let aim_omega = omega_for(p.aim_response);
	let mut px = subject[0].x + offsets[0].0 * p.distance;
	let mut pz = subject[0].z + offsets[0].1 * p.distance;
	let mut py = p.height;
	let (mut vx, mut vz, mut vy) = (0.0, 0.0, 0.0);
	let (mut ax, mut az) = (subject[0].x, subject[0].z);
	let (mut avx, mut avz) = (0.0, 0.0);
	let mut track = Vec::with_capacity(subject.len());
	for f in 0..subject.len() {
		if f > 0 {
			let (previous_x, previous_z) = (px, pz);
			let lag_comp = steer_lead(vels[f], omega, dt, p.distance);
			let tx = subject[f].x + offsets[f].0 * p.distance + vels[f].0 * lag_comp;
			let tz = subject[f].z + offsets[f].1 * p.distance + vels[f].1 * lag_comp;
			vx += (omega * omega * (tx - px) - 2.0 * omega * vx) * dt;
			vz += (omega * omega * (tz - pz) - 2.0 * omega * vz) * dt;
			let cap = steer_budget(&ground, vels[f], f, dt);
			let speed = math::hypot(vx, vz);
			if speed > cap {
				vx *= cap / speed;
				vz *= cap / speed;
			}
			px += vx * dt;
			pz += vz * dt;
			let mut offset_x = px - subject[f].x;
			let mut offset_z = pz - subject[f].z;
			let radius = math::hypot(offset_x, offset_z);
			if radius < 1e-6 {
				offset_x = offsets[f].0;
				offset_z = offsets[f].1;
			} else {
				offset_x /= radius;
				offset_z /= radius;
			}
			px = subject[f].x + offset_x * p.distance;
			pz = subject[f].z + offset_z * p.distance;
			vx = (px - previous_x) / dt;
			vz = (pz - previous_z) / dt;
			(py, vy) = spring_step(py, vy, p.height, omega, dt);
			let aim_tx = subject[f].x + vels[f].0 * p.lead;
			let aim_tz = subject[f].z + vels[f].1 * p.lead;
			(ax, avx) = spring_step(ax, avx, aim_tx, aim_omega, dt);
			(az, avz) = spring_step(az, avz, aim_tz, aim_omega, dt);
		}
		let pos = Vector3::new(px, py, pz);
		let aim = framed_aim((ax, p.aim_height, az), (subject[f].x, subject[f].z), (px, pz), p.lead, p.lens_half_tan);
		let (yaw, pitch) = aim_at(pos, Vector3::new(aim.0, aim.1, aim.2));
		track.push(TrackSample { pos, yaw, pitch: offset_pitch(pitch, p.pitch_offset_deg), s: None });
	}
	track
}

/// JS `cranePoints(value)` over a document value: the `{ points }` crane (two or more) or the legacy pair.
pub fn crane_points(value: &cc_doc::json::Value) -> Option<Vec<(f64, f64)>> {
	use cc_doc::json::Value;
	if !matches!(value, Value::Obj(_)) {
		return None;
	}
	if let Some(points) = value.get("points").and_then(Value::as_arr).filter(|p| p.len() >= 2) {
		let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
		return Some(points.iter().map(|p| (n(p, "t"), n(p, "height"))).collect());
	}
	let (s, e) = (value.get("start").and_then(Value::as_f64), value.get("end").and_then(Value::as_f64));
	match (s, e) {
		(Some(s), Some(e)) if s.is_finite() && e.is_finite() => Some(vec![(0.0, s), (1.0, e)]),
		_ => None,
	}
}

/// JS `craneHeightAt(craneHeight, progress)` (NaN without a crane).
pub fn crane_height_at(crane: Option<&[(f64, f64)]>, progress: f64) -> f64 {
	use super::three_math::{js_max, js_min};
	match crane {
		Some(points) => monotone_cubic_at(points, js_max(0.0, js_min(1.0, progress))),
		None => f64::NAN,
	}
}

/// JS `simplifyStroke(points, epsilon)` (the farthest-point line simplification over ground points).
pub fn simplify_stroke(points: &[(f64, f64)], epsilon: f64) -> Vec<(f64, f64)> {
	simplify_stroke_keep(points, epsilon).into_iter().map(|i| points[i]).collect()
}

/// The indices `simplifyStroke` keeps, ascending (the JS answers those very point objects).
pub fn simplify_stroke_keep(points: &[(f64, f64)], epsilon: f64) -> Vec<usize> {
	if points.len() <= 2 {
		return (0..points.len()).collect();
	}
	let mut keep = vec![false; points.len()];
	keep[0] = true;
	let last = points.len() - 1;
	keep[last] = true;
	let mut stack = vec![(0usize, last)];
	while let Some((a, b)) = stack.pop() {
		let (pa, pb) = (points[a], points[b]);
		let (abx, abz) = (pb.0 - pa.0, pb.1 - pa.1);
		let ab_len = math::hypot(abx, abz).max(1e-9);
		let (mut worst, mut worst_idx) = (0.0, -1i64);
		for i in a + 1..b {
			let d = ((points[i].0 - pa.0) * abz - (points[i].1 - pa.1) * abx).abs() / ab_len;
			if d > worst {
				worst = d;
				worst_idx = i as i64;
			}
		}
		if worst > epsilon && worst_idx > 0 {
			keep[worst_idx as usize] = true;
			stack.push((a, worst_idx as usize));
			stack.push((worst_idx as usize, b));
		}
	}
	keep.iter().enumerate().filter(|(_, k)| **k).map(|(i, _)| i).collect()
}

/// What `followFramingFromCamera` answers: the follow settings a hand-placed camera shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framing {
	pub distance: f64,
	pub height: f64,
	pub pitch_offset_deg: f64,
	pub orbit_offset_deg: f64,
}

/// JS `followFramingFromCamera(position, pitch, subject, aimHeight, travelDir)`: distance and height from the camera
/// position, the pitch as an offset from the automatic chest aim, and the orbit offset from behind the travel
/// direction (degrees; `travel` None or too short is +z), each rounded as `Number(x.toFixed(places))`.
pub fn follow_framing_from_camera(position: Vector3, pitch: f64, subject: (f64, f64), aim_height: f64, travel: Option<(f64, f64)>) -> Framing {
	use super::three_math::{js_max, js_min};
	use crate::handles::object_patch::to_fixed;
	let clamp = |v: f64, lo: f64, hi: f64| js_max(lo, js_min(v, hi));
	let planar = math::hypot(position.x - subject.0, position.z - subject.1);
	let (_, automatic) = aim_at(position, Vector3::new(subject.0, aim_height, subject.1));
	let offset = normalize(position.x - subject.0, position.z - subject.1);
	let direction = match travel {
		Some((x, z)) if math::hypot(x, z) > 1e-6 => normalize(x, z),
		_ => (0.0, 1.0),
	};
	let behind = (-direction.0, -direction.1);
	let orbit = (math::atan2(behind.0 * offset.1 - behind.1 * offset.0, behind.0 * offset.0 + behind.1 * offset.1) * 180.0) / math::PI;
	Framing {
		distance: to_fixed(clamp(planar, 0.5, 15.0), 2),
		height: to_fixed(js_max(position.y, 0.2), 2),
		pitch_offset_deg: to_fixed(clamp(((pitch - automatic) * 180.0) / math::PI, -170.0, 170.0), 1),
		orbit_offset_deg: to_fixed(clamp(orbit, -180.0, 180.0), 1),
	}
}

#[cfg(test)]
mod page_tests {
	use super::*;

	#[test]
	fn framing_behind_a_walk() {
		// two metres behind a subject walking +z, at 1.6 m, level: offset 0 behind
		let f = follow_framing_from_camera(Vector3::new(0.0, 1.6, -2.0), 0.0, (0.0, 0.0), 1.35, Some((0.0, 1.0)));
		assert_eq!(f.distance, 2.0);
		assert_eq!(f.height, 1.6);
		assert_eq!(f.orbit_offset_deg, 0.0);
		// the automatic aim looks down at the chest: a level camera is that much above it
		let expected = to_fixed_1(-(math::atan2(1.35 - 1.6, 2.0)) * 180.0 / math::PI);
		assert_eq!(f.pitch_offset_deg, expected);
		// beside it: a quarter turn
		let side = follow_framing_from_camera(Vector3::new(2.0, 0.1, 0.0), 0.0, (0.0, 0.0), 1.35, None);
		assert_eq!(side.orbit_offset_deg.abs(), 90.0);
		assert_eq!(side.height, 0.2);
	}

	fn to_fixed_1(x: f64) -> f64 {
		crate::handles::object_patch::to_fixed(x, 1)
	}

	#[test]
	fn simplify_keeps_the_corner() {
		let pts = [(0.0, 0.0), (0.5, 0.01), (1.0, 0.0), (1.0, 1.0)];
		assert_eq!(simplify_stroke_keep(&pts, 0.12), vec![0, 2, 3]);
		assert_eq!(simplify_stroke_keep(&pts[..2], 0.12), vec![0, 1]);
		assert!(crane_height_at(Some(&[(0.0, 1.0), (1.0, 2.0)]), f64::NAN).is_nan());
	}
}

/// A dense rail: points, cumulative arc length, length.
#[derive(Debug, Clone, PartialEq)]
pub struct Rail {
	pub points: Vec<(f64, f64)>,
	pub cum_len: Vec<f64>,
	pub length: f64,
}

/// `x ** alpha` with JS's `**` (Math.pow).
fn pw(x: f64, a: f64) -> f64 {
	math::pow(x, a)
}

/// JS `||` on a number: the left side unless it is 0 or NaN.
fn or(a: f64, b: f64) -> f64 {
	if a == 0.0 || a.is_nan() {
		b
	} else {
		a
	}
}

fn centripetal_point(p: [(f64, f64); 4], t: [f64; 4], at: f64) -> (f64, f64) {
	let lerp2 = |a: (f64, f64), b: (f64, f64), ta: f64, tb: f64| {
		let w = if tb - ta < 1e-9 { 0.0 } else { (at - ta) / (tb - ta) };
		(a.0 + (b.0 - a.0) * w, a.1 + (b.1 - a.1) * w)
	};
	let a1 = lerp2(p[0], p[1], t[0], t[1]);
	let a2 = lerp2(p[1], p[2], t[1], t[2]);
	let a3 = lerp2(p[2], p[3], t[2], t[3]);
	let b1 = lerp2(a1, a2, t[0], t[2]);
	let b2 = lerp2(a2, a3, t[1], t[3]);
	lerp2(b1, b2, t[1], t[2])
}

/// JS `buildRail(controlPoints, { spacing })`: None for fewer than two distinct points.
pub fn build_rail(control: &[(f64, f64)], spacing: f64) -> Option<Rail> {
	let cps: Vec<(f64, f64)> = control.iter().enumerate().filter(|(i, p)| *i == 0 || math::hypot(p.0 - control[i - 1].0, p.1 - control[i - 1].1) > 1e-6).map(|(_, p)| *p).collect();
	if cps.len() < 2 {
		return None;
	}
	let mut pts = vec![cps[0]];
	let alpha = 0.5;
	for i in 0..cps.len() - 1 {
		let p0 = cps[i.saturating_sub(1)];
		let p1 = cps[i];
		let p2 = cps[i + 1];
		let p3 = cps[(i + 2).min(cps.len() - 1)];
		let seg_len = math::hypot(p2.0 - p1.0, p2.1 - p1.1);
		let steps = 2f64.max(math::ceil(seg_len / spacing));
		let t0 = 0.0;
		let t1 = or(t0 + pw(math::hypot(p1.0 - p0.0, p1.1 - p0.1), alpha), t0 + 1e-6);
		let t2 = t1 + pw(seg_len, alpha);
		let t3 = or(t2 + pw(math::hypot(p3.0 - p2.0, p3.1 - p2.1), alpha), t2 + 1e-6);
		let mut s = 1.0;
		while s <= steps {
			let t = t1 + ((t2 - t1) * s) / steps;
			pts.push(centripetal_point([p0, p1, p2, p3], [t0, t1, t2, t3], t));
			s += 1.0;
		}
	}
	let mut cum_len = vec![0.0];
	for i in 1..pts.len() {
		cum_len.push(cum_len[i - 1] + math::hypot(pts[i].0 - pts[i - 1].0, pts[i].1 - pts[i - 1].1));
	}
	let length = *cum_len.last().unwrap();
	Some(Rail { points: pts, cum_len, length })
}

/// JS `railPoint(rail, s)`.
pub fn rail_point(rail: &Rail, s: f64) -> (f64, f64) {
	let target = 0f64.max(s.min(rail.length));
	let (mut lo, mut hi) = (0usize, rail.cum_len.len() - 1);
	while hi - lo > 1 {
		let mid = (lo + hi) >> 1;
		if rail.cum_len[mid] <= target {
			lo = mid;
		} else {
			hi = mid;
		}
	}
	let span = rail.cum_len[hi] - rail.cum_len[lo];
	let w = if span < 1e-9 { 0.0 } else { (target - rail.cum_len[lo]) / span };
	let (a, b) = (rail.points[lo], rail.points[hi]);
	(a.0 + (b.0 - a.0) * w, a.1 + (b.1 - a.1) * w)
}

fn nearest_s(rail: &Rail, point: (f64, f64)) -> f64 {
	let (mut best, mut best_d) = (0.0, f64::INFINITY);
	for (i, p) in rail.points.iter().enumerate() {
		let d = math::hypot(p.0 - point.0, p.1 - point.1);
		if d < best_d {
			best_d = d;
			best = rail.cum_len[i];
		}
	}
	best
}

/// JS `buildRailFollowTrack(subject, fps, rail, params)`: the dolly on the drawn rail at its schedule.
pub fn build_rail_follow_track(subject: &[Ground], fps: f64, rail: &Rail, p: &FollowParams) -> Vec<TrackSample> {
	if subject.is_empty() || rail.length < 1e-6 {
		return Vec::new();
	}
	let dt = follow_fixed_timestep(fps);
	let vels = smoothed_velocities(subject, fps);
	let omega = omega_for(p.response);
	let aim_omega = omega_for(p.aim_response);
	let step = (rail.length / ((rail.points.len() as f64 - 1.0).max(1.0))).max(1e-3);
	let crane = p.crane.as_deref();
	let crane_target_at = |arc: f64| match crane {
		None => p.height,
		Some(_) => crane_height_at(crane, arc / rail.length),
	};
	let distance_error_at = |s: f64, subj: &Ground| {
		let rp = rail_point(rail, s);
		(math::hypot(rp.0 - subj.x, rp.1 - subj.z) - p.distance).abs()
	};
	let best_s_near = |s0: f64, subj: &Ground, window: f64, penalty: f64| {
		let mut best = s0;
		let mut best_err = distance_error_at(s0, subj);
		let mut ds = step;
		while ds <= window {
			for cand in [s0 + ds, s0 - ds] {
				if cand < 0.0 || cand > rail.length {
					continue;
				}
				let err = distance_error_at(cand, subj) + penalty * 0f64.max(s0 - cand);
				if err < best_err - 1e-9 {
					best_err = err;
					best = cand;
				}
			}
			ds += step;
		}
		best
	};
	let mut s = if p.rail_start_mode == "nearest" { best_s_near(nearest_s(rail, (subject[0].x, subject[0].z)), &subject[0], rail.length, 0.0) } else { 0.0 };
	let (mut c, mut c_vel, mut ahead) = (0.0, 0.0, s);
	let mut py = crane_target_at(s);
	let mut vy = 0.0;
	let (mut ax, mut az) = (subject[0].x, subject[0].z);
	let (mut avx, mut avz) = (0.0, 0.0);
	let n1 = ((subject.len() as f64) - 1.0).max(1.0);
	let timing = p.dolly_timing.as_ref();
	let mut track = Vec::with_capacity(subject.len());
	for f in 0..subject.len() {
		if f > 0 {
			let progress = f as f64 / n1;
			let authored_s = rail.length * timing_progress(timing, progress);
			let distance_s = best_s_near(authored_s, &subject[f], p.search_window, 0.0);
			let reach = pull_reach((authored_s - rail.length * timing_progress(timing, (f as f64 - 1.0) / n1)) / dt, omega, (subject.len() as f64 - 1.0) * dt);
			let influence = 0f64.max(1f64.min(p.distance_influence));
			let pulled = ((distance_s - authored_s) * influence).min(reach).max(-reach);
			(c, c_vel) = substepped_spring_step(c, c_vel, pulled, omega, dt);
			let correction_envelope = math::pow(math::sin(math::PI * progress), 2.0);
			(s, ahead) = joined_step(s, ahead, rail.length.min(0f64.max(authored_s + c * correction_envelope)), rail.length, omega, dt);
			(py, vy) = spring_step(py, vy, crane_target_at(s), omega, dt);
			let aim_tx = subject[f].x + vels[f].0 * p.lead;
			let aim_tz = subject[f].z + vels[f].1 * p.lead;
			(ax, avx) = spring_step(ax, avx, aim_tx, aim_omega, dt);
			(az, avz) = spring_step(az, avz, aim_tz, aim_omega, dt);
		}
		let rp = rail_point(rail, s);
		let pos = Vector3::new(rp.0, py, rp.1);
		let aim_y = if p.aim_per_frame { subject[f].y.unwrap_or(p.aim_height) } else { p.aim_height };
		let aim = framed_aim((ax, aim_y, az), (subject[f].x, subject[f].z), (rp.0, rp.1), p.lead, p.lens_half_tan);
		let (yaw, pitch) = aim_at(pos, Vector3::new(aim.0, aim.1, aim.2));
		track.push(TrackSample { pos, yaw, pitch: offset_pitch(pitch, p.pitch_offset_deg), s: Some(s) });
	}
	track
}
