//! Port of the take of `src/use-rail-recording.jsx` (210 lines), lane page-camera (started as a stub by lane
//! screen-camera): one pointer-locked rail performance. The mouse moves the target angle (`move`); each drawn frame
//! (`tick`) filters the shown angle toward it on production time and keeps what was shown, a skipped production frame
//! filled on the straight line from the last shown angle; the take is saved when its last frame is shown and discarded
//! when the playhead leaves its range. The JS is the specification (PORT-BIND.md).
//!
//! The hook's DOM and React parts stay the page's: the pointer lock request and its events, Escape, blur, the play
//! state, `sampleAt` (the rail camera the take is shown from) and writing the take. `RailTake` holds what the hook's
//! `session.current` holds of the take's angles.

use super::rail_aim_feel::smooth_aim;
use super::three_math::{js_max, js_min};
use cc_doc::json::Value;
use cc_doc::math;

/// use-rail-recording.jsx `PITCH_LIMIT`.
pub const PITCH_LIMIT: f64 = (85.0 * math::PI) / 180.0;

/// What a tick did: still running, the take saved at its last frame, or discarded (the playhead left its range).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickEnd {
	Running,
	Saved,
	Discarded,
}

/// The take's angles (`session.current` of `useRailRecording`): the shown angle, the target the mouse moves, the
/// offset last filtered and the samples kept per offset from `start`.
#[derive(Debug, Clone, PartialEq)]
pub struct RailTake {
	pub yaw: f64,
	pub pitch: f64,
	pub target: (f64, f64),
	pub per_pixel: f64,
	pub smoothing: f64,
	pub start: f64,
	pub end: f64,
	pub filtered: Option<f64>,
	/// `take.samples` (a sparse JS array: None is a hole).
	pub samples: Vec<Option<(f64, f64)>>,
}

impl RailTake {
	/// `start()`: the take from the rail camera's angle at the schedule's first frame.
	pub fn new(initial: (f64, f64), per_pixel: f64, smoothing: f64, start: f64, end: f64) -> RailTake {
		RailTake { yaw: initial.0, pitch: initial.1, target: initial, per_pixel, smoothing, start, end, filtered: None, samples: Vec::new() }
	}

	/// The locked `mousemove` handler: the movement turns the target.
	pub fn move_by(&mut self, movement_x: f64, movement_y: f64) {
		self.target.0 -= movement_x * self.per_pixel;
		self.target.1 = js_max(-PITCH_LIMIT, js_min(PITCH_LIMIT, self.target.1 - movement_y * self.per_pixel));
	}

	/// `tick()` at the shot-local frame `local` (playhead less the shot's start), `fps` the timeline's.
	pub fn tick(&mut self, local: f64, fps: f64) -> TickEnd {
		if local < self.start || local > self.end {
			return TickEnd::Discarded;
		}
		let offset = local - self.start;
		let seconds = match self.filtered {
			Some(f) => (offset - f) / js_max(1.0, fps),
			None => 0.0,
		};
		let (yaw, pitch) = smooth_aim((self.yaw, self.pitch), self.target, seconds, self.smoothing);
		self.yaw = yaw;
		self.pitch = pitch;
		self.filtered = Some(offset);
		let now = (yaw, pitch);
		let from = self.samples.len() as f64 - 1.0;
		let last = if from >= 0.0 { self.samples[from as usize].unwrap_or(now) } else { now };
		let mut at = from + 1.0;
		while at < offset {
			let k = (at - from) / (offset - from);
			self.put(at, (last.0 + (now.0 - last.0) * k, last.1 + (now.1 - last.1) * k));
			at += 1.0;
		}
		self.put(offset, now);
		if local == self.end {
			TickEnd::Saved
		} else {
			TickEnd::Running
		}
	}

	fn put(&mut self, at: f64, value: (f64, f64)) {
		let i = at as usize;
		if self.samples.len() <= i {
			self.samples.resize(i + 1, None);
		}
		self.samples[i] = Some(value);
	}

	/// The samples as the take is written (`{ yaw, pitch }`, a hole as null).
	pub fn samples_value(&self) -> Value {
		Value::Arr(self.samples.iter().map(|s| s.map_or(Value::Null, |(y, p)| Value::obj(vec![("yaw", Value::Num(y)), ("pitch", Value::Num(p))]))).collect())
	}
}

/// A take driven by steps (`{ op: "move", dx, dy }`, `{ op: "tick", local }`): `{ shown: [[yaw, pitch]...], samples,
/// done }`, the measure's form (tools/oracle/bind/camera-page-record.mjs).
pub fn run_steps(take: &Value, steps: &[Value]) -> Value {
	let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
	let initial = take.get("initial").cloned().unwrap_or(Value::Null);
	let mut t = RailTake::new((n(&initial, "yaw"), n(&initial, "pitch")), n(take, "perPixel"), n(take, "smoothing"), n(take, "start"), n(take, "end"));
	let fps = take.get("fps").and_then(Value::as_f64).unwrap_or(24.0);
	let mut shown = Vec::new();
	let mut done = Value::Null;
	for step in steps {
		if step.get("op").and_then(Value::as_str) == Some("move") {
			t.move_by(n(step, "dx"), n(step, "dy"));
			continue;
		}
		match t.tick(n(step, "local"), fps) {
			TickEnd::Discarded => {
				done = Value::str("discarded");
				break;
			}
			end => {
				shown.push(Value::Arr(vec![Value::Num(t.yaw), Value::Num(t.pitch)]));
				if end == TickEnd::Saved {
					done = Value::str("saved");
					break;
				}
			}
		}
	}
	Value::obj(vec![("shown", Value::Arr(shown)), ("samples", t.samples_value()), ("done", done)])
}
