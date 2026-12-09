//! Port of `src/camera-performance.js` (68 lines), lane page-camera: a walked camera performance. The capture keeps
//! wall-clock samples; on Stop they become keys on absolute frames. The JS is the specification (PORT-BIND.md): same
//! inputs, same outputs; what looks wrong is ported as it is and listed in the lane's diff file.
//!
//! The requestAnimationFrame loop of `createCameraPerformance` stays the page's (a DOM clock): `Recorder` holds what
//! the closure holds, and the page calls `tick` on each animation frame with the clock and the camera's sample.

use cc_doc::json::Value;
use cc_doc::math;

/// JS truthiness of a value (an absent value is falsy).
pub fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(Value::Arr(_)) | Some(Value::Obj(_)) => true,
	}
}

fn finite(v: Option<&Value>) -> Option<f64> {
	v.and_then(Value::as_finite)
}

/// JS `framingFromCamera(camera, look)`: `{ pos, yaw, pitch, fovDeg }` from the camera's position and lens and the
/// app's look angles; null when either is missing or any number is not finite.
pub fn framing_from_camera(camera: Option<&Value>, look: Option<&Value>) -> Result<Value, String> {
	if !truthy(camera) || !truthy(look) {
		return Ok(Value::Null);
	}
	let (camera, look) = (camera.unwrap(), look.unwrap());
	let Some(position) = camera.get("position").filter(|p| !p.is_null()) else {
		return Err("Cannot destructure property 'x' of 'camera.position' as it is undefined.".into());
	};
	let nums = [position.get("x"), position.get("y"), position.get("z"), look.get("yaw"), look.get("pitch"), camera.get("fov")];
	let values: Vec<Option<f64>> = nums.iter().map(|v| finite(*v)).collect();
	if values.iter().any(Option::is_none) {
		return Ok(Value::Null);
	}
	let v: Vec<f64> = values.into_iter().map(Option::unwrap).collect();
	Ok(Value::obj(vec![
		("pos", Value::obj(vec![("x", Value::Num(v[0])), ("y", Value::Num(v[1])), ("z", Value::Num(v[2]))])),
		("yaw", Value::Num(v[3])),
		("pitch", Value::Num(v[4])),
		("fovDeg", Value::Num(v[5])),
	]))
}

/// JS `Number.isInteger`.
fn integer(v: Option<&Value>) -> Option<f64> {
	finite(v).filter(|n| n.fract() == 0.0)
}

/// The shot command takes at most this many keys (camera-performance.js).
pub const MAX_KEYS: usize = 600;

/// JS `cameraPerformanceKeys(samples, { startFrame, endFrame, fps = 24 })`: the newest sample of each addressed frame
/// as `[{ frame, framing }]`, the range's first and last frame held, at most 600 keys spread evenly.
pub fn camera_performance_keys(samples: Option<&Value>, range: Option<&Value>) -> Result<Value, String> {
	let range = range.filter(|r| !r.is_null() && !matches!(r, Value::Bool(false)));
	let get = |k: &str| range.and_then(|r| r.get(k));
	let (Some(start), Some(end)) = (integer(get("startFrame")), integer(get("endFrame"))) else {
		return Err("Invalid camera recording range".into());
	};
	if end < start {
		return Err("Invalid camera recording range".into());
	}
	// `fps = 24`: the default applies to an absent value only
	let fps = match get("fps") {
		None => 24.0,
		Some(v) => match v.as_finite() {
			Some(f) => f,
			None => return Err("Invalid recording fps".into()),
		},
	};
	if fps <= 0.0 {
		return Err("Invalid recording fps".into());
	}
	let list: &[Value] = samples.and_then(Value::as_arr).unwrap_or(&[]);
	// a Map: keys keep the place of their first insertion
	let mut by_frame: Vec<(f64, Value)> = Vec::new();
	let set = |by: &mut Vec<(f64, Value)>, frame: f64, framing: Value| match by.iter_mut().find(|(f, _)| *f == frame) {
		Some(entry) => entry.1 = framing,
		None => by.push((frame, framing)),
	};
	for sample in list {
		if !truthy(Some(sample)) {
			continue;
		}
		let Some(seconds) = finite(sample.get("seconds")) else { continue };
		if !truthy(sample.get("framing")) {
			continue;
		}
		let offset = 0f64.max((end - start).min(math::round(seconds * fps)));
		set(&mut by_frame, start + offset, sample.get("framing").unwrap().clone());
	}
	if by_frame.is_empty() {
		return Ok(Value::Arr(Vec::new()));
	}
	let framing_of = |s: &Value| s.get("framing").filter(|f| truthy(Some(f))).cloned();
	if !by_frame.iter().any(|(f, _)| *f == start) {
		// `samples.find(sample => sample?.framing)?.framing`
		let first = list.iter().find_map(framing_of).unwrap_or(Value::Null);
		set(&mut by_frame, start, first);
	}
	let last = by_frame.last().unwrap().0;
	if last < end {
		if let Some(framing) = list.last().and_then(framing_of) {
			set(&mut by_frame, end, framing);
		}
	}
	let mut ordered = by_frame;
	ordered.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
	let limited: Vec<(f64, Value)> = if ordered.len() <= MAX_KEYS {
		ordered
	} else {
		let n = ordered.len() as f64;
		(0..MAX_KEYS).map(|index| ordered[math::round((index as f64 * (n - 1.0)) / 599.0) as usize].clone()).collect()
	};
	Ok(Value::Arr(limited.into_iter().map(|(frame, framing)| Value::obj(vec![("frame", Value::Num(frame)), ("framing", framing)])).collect()))
}

/// What `createCameraPerformance`'s closure holds while a performance runs: the range (as given, spread), the start
/// time and the samples.
#[derive(Debug, Clone, Default)]
pub struct Recorder {
	active: Option<(Value, f64, Vec<Value>)>,
}

impl Recorder {
	/// `start(range)` with the clock `now` and the camera's `sample()`: false while one runs or without a sample.
	pub fn start(&mut self, range: Option<&Value>, now: f64, first: Option<&Value>) -> bool {
		if self.active.is_some() || !truthy(first) {
			return false;
		}
		let range = range.cloned().unwrap_or(Value::Obj(Vec::new()));
		let sample = Value::obj(vec![("seconds", Value::Num(0.0)), ("framing", first.unwrap().clone())]);
		self.active = Some((range, now, vec![sample]));
		true
	}

	/// One animation frame: the camera's sample at `now`, kept while a performance runs; the point kept (what
	/// `onFrame` is handed), None when none.
	pub fn tick(&mut self, now: f64, framing: Option<&Value>) -> Option<Value> {
		let (_, started, samples) = self.active.as_mut()?;
		if !truthy(framing) {
			return None;
		}
		let point = Value::obj(vec![("seconds", Value::Num(0f64.max(now - *started))), ("framing", framing.unwrap().clone())]);
		samples.push(point.clone());
		Some(point)
	}

	/// `stop()`: the keys of the performance (`[]` when none runs), the last sample taken at `now`.
	pub fn stop(&mut self, now: f64, last: Option<&Value>) -> Result<Value, String> {
		let Some((range, started, mut samples)) = self.active.take() else { return Ok(Value::Arr(Vec::new())) };
		if truthy(last) {
			samples.push(Value::obj(vec![("seconds", Value::Num(0f64.max(now - started))), ("framing", last.unwrap().clone())]));
		}
		// `cameraPerformanceKeys(finished.samples, finished)`: the range's fields are read off the spread object
		let mut finished = match range {
			Value::Obj(fields) => fields,
			_ => Vec::new(),
		};
		finished.retain(|(k, _)| k != "startedAt" && k != "samples");
		camera_performance_keys(Some(&Value::Arr(samples)), Some(&Value::Obj(finished)))
	}

	/// `cancel()`.
	pub fn cancel(&mut self) {
		self.active = None;
	}

	/// `active`.
	pub fn active(&self) -> bool {
		self.active.is_some()
	}
}

/// The recorder driven by steps (`{ op: start | tick | stop | cancel | active, now, framing?, range? }`), each step's
/// answer in order: the measure's form of `createCameraPerformance` (tools/oracle/bind/camera-page-record.mjs).
pub fn run_steps(steps: &[Value]) -> Result<Value, String> {
	let mut rec = Recorder::default();
	let mut out = Vec::with_capacity(steps.len());
	for step in steps {
		let now = step.get("now").and_then(Value::as_f64).unwrap_or(f64::NAN);
		let framing = step.get("framing");
		out.push(match step.get("op").and_then(Value::as_str).unwrap_or("") {
			"start" => Value::Bool(rec.start(step.get("range"), now, framing)),
			"tick" => {
				rec.tick(now, framing);
				Value::Bool(rec.active())
			}
			"stop" => rec.stop(now, framing)?,
			"cancel" => {
				rec.cancel();
				Value::Null
			}
			_ => Value::Bool(rec.active()),
		});
	}
	Ok(Value::Arr(out))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn keys_keep_the_newest_sample_per_frame_and_hold_the_ends() {
		let samples = parse(r#"[{"seconds":0,"framing":"a"},{"seconds":0.01,"framing":"b"},{"seconds":0.5,"framing":"c"}]"#).unwrap();
		let range = parse(r#"{"startFrame":10,"endFrame":30}"#).unwrap();
		let keys = camera_performance_keys(Some(&samples), Some(&range)).unwrap();
		assert_eq!(keys.to_json(), r#"[{"frame":10,"framing":"b"},{"frame":22,"framing":"c"},{"frame":30,"framing":"c"}]"#);
		let bad = parse(r#"{"startFrame":3,"endFrame":2}"#).unwrap();
		assert_eq!(camera_performance_keys(Some(&samples), Some(&bad)).unwrap_err(), "Invalid camera recording range");
	}
}
