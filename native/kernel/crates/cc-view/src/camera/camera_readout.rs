//! Port of `src/camera-readout.js` (30 lines at 251d40bb), lane screen-camera: the shot camera's readout at a frame
//! (the inspector and the slate read it). The JS is the specification (PORT-screen.md).

use super::cuts::shot_at_frame;
use super::shot::{derive_shot, DerivedShot, SUBJECT_HEIGHT_M};
use super::shot_camera::{sample_camera_at, SharedCamera, ShotScene};
use cc_doc::math;

/// JS `sampleCameraReadout({ scene, shots, frame })`: the sampled camera with `rollDeg` (0 when none).
pub fn sample_camera_readout(scene: &ShotScene, frame: f64) -> Option<(SharedCamera, f64)> {
	let camera = sample_camera_at(scene, shot_at_frame(&scene.shots, frame), frame, false)?;
	let roll = camera.roll_deg.unwrap_or(0.0);
	Some((camera, roll))
}

/// What `cameraReadoutAt` answers: the derived shot (focal length to a tenth), the transform in degrees, the camera.
#[derive(Debug, Clone, PartialEq)]
pub struct Readout {
	pub shot: DerivedShot,
	/// x, y, z, pitch, yaw, roll (degrees).
	pub transform: [f64; 6],
	pub camera: SharedCamera,
}

/// JS `cameraReadoutAt({ scene, shots, frame, filmback, subjectAt, fallback })`; None is the caller's `fallback`.
/// `subject_at(frame)` is the shot subjects' middle (x, z, rot), `{ 0, 0, 0 }` when it answers none.
pub fn camera_readout_at(scene: &ShotScene, frame: f64, subject_at: &dyn Fn(f64) -> Option<(f64, f64, f64)>) -> Option<Readout> {
	let (camera, roll) = sample_camera_readout(scene, frame)?;
	let subject = subject_at(frame).unwrap_or((0.0, 0.0, 0.0));
	let mut shot = derive_shot(camera.pos.to_arr(), subject, (camera.fov_deg * math::PI) / 180.0, SUBJECT_HEIGHT_M, scene.filmback.sensor_id.as_deref(), scene.filmback.aspect_ratio);
	// readoutMm: the sampled camera's own focal length, to a tenth
	shot.focal_mm = if camera.focal_mm.is_finite() { math::round(camera.focal_mm * 10.0) / 10.0 } else { camera.focal_mm };
	let transform = [camera.pos.x, camera.pos.y, camera.pos.z, camera.pitch * 180.0 / math::PI, camera.yaw * 180.0 / math::PI, roll];
	Some(Readout { shot, transform, camera })
}
