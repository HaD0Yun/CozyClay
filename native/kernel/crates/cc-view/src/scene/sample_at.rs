//! Port of `src/sample-at.js` (158 lines at 251d40bb), lane screen-scene: the playback state at a timeline frame.
//! The subject's ground point (a subject track, a clip's root channel, or a fixed subject) and the clip frame are
//! ported here; the shot camera's part (createCameraBlock, cameraMoveAt, the rail schedule, sharedCamera with the
//! sensor formats of shot.js) is screen-camera's code, so the caller hands it in as `camera`.

use cc_doc::json::Value;
use cc_doc::math;

fn clamp(v: f64, min: f64, max: f64) -> f64 {
	v.min(max).max(min)
}
fn clean_zero(v: f64) -> f64 {
	if v.abs() < 1e-12 {
		0.0
	} else {
		v
	}
}
fn finite(v: Option<&Value>) -> Option<f64> {
	super::js::finite(v)
}

/// What `sampleAt` answers.
#[derive(Debug, Clone)]
pub struct Sampled {
	pub frame: f64,
	pub motion_frame: f64,
	/// { x, z } or None.
	pub subject: Option<(f64, f64)>,
	pub camera: Option<Value>,
}

fn point(p: &Value) -> Option<(f64, f64)> {
	if p.is_null() {
		return None;
	}
	Some((super::js::num_or(p.get("x"), f64::NAN), super::js::num_or(p.get("z"), f64::NAN)))
}

/// JS `pointOnTrack(track, frame)`.
pub fn point_on_track(track: Option<&Value>, frame: f64) -> Option<(f64, f64)> {
	let track = track.and_then(Value::as_arr).filter(|t| !t.is_empty())?;
	let last = track.len() - 1;
	let at = clamp(frame, 0.0, last as f64);
	let lo = math::floor(at) as usize;
	let hi = (lo + 1).min(last);
	let weight = at - lo as f64;
	let a = point(&track[lo])?;
	if weight == 0.0 {
		return Some(a);
	}
	let b = point(&track[hi])?;
	Some((a.0 + (b.0 - a.0) * weight, a.1 + (b.1 - a.1) * weight))
}

fn root_at(motion: Option<&Value>, frame: f64) -> Option<(f64, f64)> {
	let motion = motion.filter(|m| !m.is_null())?;
	let root = motion.get("rootPos").and_then(Value::as_arr)?;
	let frames = finite(motion.get("frames")).filter(|f| *f >= 1.0)?;
	let last = frames - 1.0;
	let r = |i: usize| root.get(i).map_or(f64::NAN, super::js::to_number);
	let channel = |at: f64, offset: usize| {
		let lo = math::floor(at);
		let hi = (lo + 1.0).min(last);
		r(lo as usize * 3 + offset) + (r(hi as usize * 3 + offset) - r(lo as usize * 3 + offset)) * (at - lo)
	};
	let at = clamp(frame, 0.0, last);
	let anchor = clamp(finite(motion.get("anchorFrame")).unwrap_or(0.0), 0.0, last);
	let dx = channel(at, 0) - channel(anchor, 0);
	let dz = channel(at, 2) - channel(anchor, 2);
	let rad = super::js::num_or(motion.get("rotationDeg"), 0.0) * math::PI / 180.0;
	let (c, s) = (math::cos(rad), math::sin(rad));
	Some((clean_zero(dx * c + dz * s) + super::js::num_or(motion.get("anchorX"), 0.0), clean_zero(-dx * s + dz * c) + super::js::num_or(motion.get("anchorZ"), 0.0)))
}

/// JS `sampleAt(scene, shot, frame)`. `camera(shot, sampledFrame, source, maxFrame)` answers the shot camera (the
/// keys, rail or track branch of the JS); it is called only when a shot is given.
pub fn sample_at(scene: &Value, shot: Option<&Value>, frame: f64, camera: &dyn Fn(&Value, f64, &Value, f64) -> Option<Value>) -> Sampled {
	let source = if matches!(scene, Value::Obj(_)) { scene } else { &Value::Null };
	let track_len = source.get("subjectTrack").and_then(Value::as_arr).map(|a| a.len()).or_else(|| source.get("cameraTrack").and_then(Value::as_arr).map(|a| a.len())).unwrap_or(1) as f64;
	let max_frame = match finite(source.get("frameCount")) {
		Some(fc) => (math::round(fc) - 1.0).max(0.0),
		None => (track_len - 1.0).max(0.0),
	};
	let sampled = clamp(if frame.is_finite() { frame } else { 0.0 }, 0.0, max_frame);
	let subject = point_on_track(source.get("subjectTrack"), sampled).or_else(|| root_at(source.get("motion"), sampled)).or_else(|| source.get("subject").and_then(point));
	let cam = shot.and_then(|s| camera(s, sampled, source, max_frame));
	let motion_frames = source.get("motion").and_then(|m| finite(m.get("frames")));
	let rounded = math::round(sampled);
	let motion_frame = match motion_frames {
		Some(n) if n > 0.0 => clamp(rounded, 0.0, n - 1.0),
		_ => rounded,
	};
	Sampled { frame: sampled, motion_frame, subject, camera: cam }
}
