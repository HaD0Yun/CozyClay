//! A shot's camera at a frame (CONTRACT.md 10: src/camera-move.js cameraMoveAt, src/sample-at.js, anchored on the
//! shot's subjects by src/camera-direction.js shotSubjectTrack) and the projection through it.

use cc_doc::math;
use cc_doc::model::{CameraKey, CharacterRecord, Document, Filmback, Framing, ShotRecord};
use cc_doc::{ErrorCode, KernelError, KernelResult};

use crate::geom::{self, M3, V3};
use crate::path;
use crate::Camera;

/// The height a key's aim is sampled at when it is decomposed (src/shot.js FRAMING_PIVOT_Y).
const FRAMING_PIVOT_Y: f64 = 1.3;

pub fn fov_to_focal(filmback: &Filmback, fov_rad: f64) -> f64 {
	filmback.used_height_mm() / (2.0 * math::tan(fov_rad / 2.0))
}
pub fn focal_to_fov(filmback: &Filmback, mm: f64) -> f64 {
	2.0 * math::atan(filmback.used_height_mm() / (2.0 * mm))
}

fn forward(yaw: f64, pitch: f64) -> V3 {
	let cp = math::cos(pitch);
	[-math::sin(yaw) * cp, math::sin(pitch), -math::cos(yaw) * cp]
}

const TWO_PI: f64 = math::PI * 2.0;
fn shortest_arc(a: f64, b: f64) -> f64 {
	let mut delta = (b - a) % TWO_PI;
	if delta > math::PI {
		delta -= TWO_PI;
	}
	if delta <= -math::PI {
		delta += TWO_PI;
	}
	delta
}

fn ease(name: Option<&str>, t: f64) -> f64 {
	match name {
		Some("linear") => t,
		Some("easeIn") => t * t * t,
		Some("easeOut") => 1.0 - math::pow(1.0 - t, 3.0),
		_ => {
			if t < 0.5 {
				4.0 * t * t * t
			} else {
				1.0 - math::pow(-2.0 * t + 2.0, 3.0) / 2.0
			}
		}
	}
}

struct Decomposed {
	r: f64,
	azimuth: f64,
	height: f64,
	aim: V3,
	focal: f64,
}

fn decompose(f: &Framing, anchor: (f64, f64), filmback: &Filmback) -> Decomposed {
	let (dx, dz) = (f.pos[0] - anchor.0, f.pos[2] - anchor.1);
	let r = math::hypot(dx, dz).max(1e-6);
	let azimuth = math::atan2(dx, dz);
	let range = math::hypot(r, f.pos[1] - FRAMING_PIVOT_Y).max(1e-6);
	let dir = forward(f.yaw, f.pitch);
	let aim = [f.pos[0] + dir[0] * range, f.pos[1] + dir[1] * range, f.pos[2] + dir[2] * range];
	Decomposed { r, azimuth, height: f.pos[1], aim, focal: fov_to_focal(filmback, f.fov_deg * math::PI / 180.0) }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
	a + (b - a) * t
}

/// The yaw and pitch that look from `pos` at `target` (src/camera-follow.js aimAngles).
pub fn aim_angles(pos: V3, target: V3) -> (f64, f64) {
	let (dx, dy, dz) = (target[0] - pos[0], target[1] - pos[1], target[2] - pos[2]);
	(math::atan2(-dx, -dz), math::atan2(dy, math::hypot(dx, dz).max(1e-6)))
}

/// src/camera-move.js interpolateFraming.
fn interpolate(a: &Framing, b: &Framing, from: (f64, f64), to: (f64, f64), t: f64, ease_name: Option<&str>, filmback: &Filmback) -> Framing {
	let k = ease(ease_name, t.max(0.0).min(1.0));
	let (da, db) = (decompose(a, from, filmback), decompose(b, to, filmback));
	let r = lerp(da.r, db.r, k);
	let azimuth = da.azimuth + shortest_arc(da.azimuth, db.azimuth) * k;
	let height = lerp(da.height, db.height, k);
	let pos = [lerp(from.0, to.0, k) + r * math::sin(azimuth), height, lerp(from.1, to.1, k) + r * math::cos(azimuth)];
	let aim = [lerp(da.aim[0], db.aim[0], k), lerp(da.aim[1], db.aim[1], k), lerp(da.aim[2], db.aim[2], k)];
	let pole = math::cos(a.pitch).abs() < 1e-10 || math::cos(b.pitch).abs() < 1e-10;
	let (yaw, pitch) = if pole { (a.yaw + shortest_arc(a.yaw, b.yaw) * k, lerp(a.pitch, b.pitch, k)) } else { aim_angles(pos, aim) };
	let focal = lerp(da.focal, db.focal, k);
	let fov_deg = focal_to_fov(filmback, focal) * 180.0 / math::PI;
	Framing { pos, yaw, pitch, fov_deg, roll_deg: lerp(a.roll_deg, b.roll_deg, k) }
}

/// The shot that owns a frame (src/cuts.js shotAtFrame over shots sorted by start).
pub fn shot_at_frame(shots: &[ShotRecord], frame: f64) -> Option<&ShotRecord> {
	let target = frame.max(0.0);
	shots.iter().find(|s| target >= s.start_frame && target <= s.end_frame)
}

/// Where a cast row stands at a frame: a box person on its root path, a rig figure of a human project with a take
/// where its Hips joint is (CONTRACT-HUMAN.md 5), anything else at its own spot.
fn ground_at(c: &CharacterRecord, frame: f64, bodies: &[cc_body::Body]) -> (f64, f64) {
	if c.is_box_person() {
		let p = path::root_path(c, frame);
		return (p.x, p.z);
	}
	if let Some(hips) = bodies.iter().find(|b| b.id == c.id).and_then(|b| cc_body::hips_at(b, math::round(frame.max(0.0)) as u32)) {
		return (hips[0], hips[2]);
	}
	(c.x, c.z)
}

/// The visible cast rows a shot is anchored on: its named subjects, else the first visible row (the Studio anchors
/// a shot without subjects on the row selected in the page, which no document holds).
pub fn anchor_subjects<'a>(shot: Option<&ShotRecord>, cast: &'a [CharacterRecord]) -> Vec<&'a CharacterRecord> {
	let visible: Vec<&CharacterRecord> = cast.iter().filter(|c| !c.hidden).collect();
	match shot {
		Some(s) if !s.subject_ids.is_empty() => {
			let mut seen: Vec<&str> = Vec::new();
			let mut out = Vec::new();
			for id in &s.subject_ids {
				if seen.contains(&id.as_str()) {
					continue;
				}
				seen.push(id);
				if let Some(c) = visible.iter().find(|c| c.id == *id) {
					out.push(*c);
				}
			}
			out
		}
		_ => visible.into_iter().take(1).collect(),
	}
}

/// The camera anchor at a whole frame (src/camera-direction.js shotSubjectTrack): the mean ground spot of the
/// subjects of the shot that owns the frame; (0, 0) when there is none.
fn anchor_at(shots: &[ShotRecord], cast: &[CharacterRecord], bodies: &[cc_body::Body], frame: f64) -> (f64, f64) {
	let subjects = anchor_subjects(shot_at_frame(shots, frame), cast);
	if subjects.is_empty() {
		return (0.0, 0.0);
	}
	let (mut x, mut z) = (0.0, 0.0);
	for c in &subjects {
		let (gx, gz) = ground_at(c, frame, bodies);
		x += gx;
		z += gz;
	}
	(x / subjects.len() as f64, z / subjects.len() as f64)
}

/// src/sample-at.js pointOnTrack over the per-frame anchor track of `frame_count` frames.
fn anchor_on_track(shots: &[ShotRecord], cast: &[CharacterRecord], bodies: &[cc_body::Body], frame_count: u32, at: f64) -> (f64, f64) {
	let last = (frame_count.max(1) - 1) as f64;
	let at = at.max(0.0).min(last);
	let lo = math::floor(at);
	let hi = (lo + 1.0).min(last);
	let weight = at - lo;
	let a = anchor_at(shots, cast, bodies, lo);
	if weight == 0.0 {
		return a;
	}
	let b = anchor_at(shots, cast, bodies, hi);
	(a.0 + (b.0 - a.0) * weight, a.1 + (b.1 - a.1) * weight)
}

fn keyed(keys: &[CameraKey], frame: f64, anchor: &dyn Fn(f64) -> (f64, f64), filmback: &Filmback) -> Option<Framing> {
	let first = keys.first()?;
	let last = keys.last()?;
	if frame <= first.frame {
		return Some(first.framing.clone());
	}
	if frame >= last.frame {
		return Some(last.framing.clone());
	}
	for pair in keys.windows(2) {
		let (a, b) = (&pair[0], &pair[1]);
		if frame <= b.frame {
			return Some(interpolate(&a.framing, &b.framing, anchor(a.frame), anchor(b.frame), (frame - a.frame) / (b.frame - a.frame), a.ease.as_deref(), filmback));
		}
	}
	Some(last.framing.clone())
}

/// The camera of a shot at a frame. The frame is clamped into the timeline, as the Studio's sampler does; a
/// frame outside the shot gets the held first or last key.
pub fn camera_of_shot(doc: &Document, shot: &ShotRecord, frame: f64) -> KernelResult<Camera> {
	if shot.camera_mode != "keys" {
		return Err(KernelError::new(ErrorCode::Unsupported, format!("shot {} has camera mode {}: only keyed cameras are sampled in this round", shot.id, shot.camera_mode)));
	}
	if shot.camera_keys.is_empty() {
		return Err(KernelError::new(ErrorCode::NotFound, format!("shot {} has no camera key", shot.id)));
	}
	let filmback = doc.filmback();
	let frame_count = doc.frame_count();
	let frame = frame.max(0.0).min((frame_count.max(1) - 1) as f64);
	let shots = doc.shots();
	let cast = doc.characters();
	// a human project's rig figures stand where their takes put their Hips; a box project's rig rows are carried
	// (read only when a frame lies between two keys: a held key asks for no anchor, and decoding the takes is the cost)
	let bodies: std::cell::OnceCell<Vec<cc_body::Body>> = std::cell::OnceCell::new();
	let anchor = |at: f64| {
		let bodies = bodies.get_or_init(|| if doc.form() == cc_doc::model::Form::Human { cc_body::bodies(doc).unwrap_or_default() } else { Vec::new() });
		anchor_on_track(&shots, &cast, bodies, frame_count, at)
	};
	let f = keyed(&shot.camera_keys, frame, &anchor, &filmback).expect("keys are not empty");
	Ok(Camera { position: f.pos, yaw: f.yaw, pitch: f.pitch, fov_deg: f.fov_deg, roll_deg: f.roll_deg, aspect: filmback.aspect })
}

pub fn camera_at(doc: &Document, shot_id: &str, frame: f64) -> KernelResult<Camera> {
	let shots = doc.shots();
	let shot = shots.iter().find(|s| s.id == shot_id).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no shot {shot_id}")))?;
	camera_of_shot(doc, shot, frame)
}

/// A camera's view: world to camera and camera to the picture.
#[derive(Clone, Debug)]
pub struct Projector {
	pub eye: V3,
	/// Camera to world: columns are the camera's right, up and back (it looks along minus the third).
	pub rot: M3,
	/// tan of half the vertical field of view.
	pub tan_v: f64,
	pub aspect: f64,
}

impl Projector {
	pub fn of(camera: &Camera) -> Projector {
		Projector { eye: camera.position, rot: geom::euler_yxz(camera.pitch, camera.yaw, camera.roll_deg * math::PI / 180.0), tan_v: math::tan(camera.fov_deg * math::PI / 360.0), aspect: camera.aspect }
	}
	pub fn forward(&self) -> V3 {
		geom::scale(geom::column(&self.rot, 2), -1.0)
	}
	/// Camera coordinates: x right, y up, z back (a point in front has z < 0).
	pub fn to_camera(&self, p: V3) -> V3 {
		let d = geom::sub(p, self.eye);
		[geom::dot(geom::column(&self.rot, 0), d), geom::dot(geom::column(&self.rot, 1), d), geom::dot(geom::column(&self.rot, 2), d)]
	}
	/// Normalised device coordinates of a camera point, the picture being [-1, 1] across and up, with the depth
	/// of a projection from `near` to `far` (three.js PerspectiveCamera project).
	pub fn ndc_of_camera(&self, c: V3, near: f64, far: f64) -> V3 {
		let w = -c[2];
		let x = c[0] / (self.aspect * self.tan_v) / w;
		let y = c[1] / self.tan_v / w;
		let z = (-(far + near) / (far - near) * c[2] - 2.0 * far * near / (far - near)) / w;
		[x, y, z]
	}
	pub fn ndc(&self, p: V3, near: f64, far: f64) -> V3 {
		self.ndc_of_camera(self.to_camera(p), near, far)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn eases_end_where_they_start_and_stop() {
		for name in [None, Some("linear"), Some("easeIn"), Some("easeOut")] {
			assert_eq!(ease(name, 0.0), 0.0);
			assert_eq!(ease(name, 1.0), 1.0);
		}
		assert_eq!(ease(None, 0.5), 0.5);
	}

	#[test]
	fn the_projection_puts_the_aim_in_the_middle() {
		let cam = Camera { position: [0.0, 1.5, 5.0], yaw: 0.0, pitch: 0.0, fov_deg: 45.0, roll_deg: 0.0, aspect: 16.0 / 9.0 };
		let p = Projector::of(&cam);
		let n = p.ndc([0.0, 1.5, 0.0], 0.01, 10000.0);
		assert!(n[0].abs() < 1e-12 && n[1].abs() < 1e-12 && n[2] > -1.0 && n[2] < 1.0);
		// a point at the top edge of a 45 degree lens
		let top = p.ndc([0.0, 1.5 + 5.0 * math::tan(math::rad(22.5)), 0.0], 0.01, 10000.0);
		assert!((top[1] - 1.0).abs() < 1e-12);
	}
}
