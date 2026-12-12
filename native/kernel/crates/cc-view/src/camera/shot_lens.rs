//! Port of `src/shot-lens.js` (17 lines at 251d40bb), lane bind-camera: the lens a shot's camera plays with, set from
//! the Shot Camera card or the viewport bar. A shot's keys and its rail each carry a lens of their own, which win over
//! the stage's lens when a frame is sampled, so a lens change that only set the stage's lens left the picture as it was.
//! The JS is the specification: same inputs, same outputs, over the shot's own JSON value.

use super::camera_block::{truthy, update_camera_block_value};
use cc_doc::json::Value;

/// JS `shotWithLens(shot, frame, fovDeg, focalMm)`: a key on the playhead's frame takes the lens alone (a lens change
/// animated from key to key stays one); otherwise every key does. A rail takes `focalMm`.
pub fn shot_with_lens(shot: Option<&Value>, frame: Option<&Value>, fov_deg: Option<&Value>, focal_mm: Option<&Value>) -> Value {
	let Some(shot) = shot.filter(|s| truthy(Some(s))) else { return shot.cloned().unwrap_or(Value::Null) };
	let keys: &[Value] = match shot.get("cameraKeys") {
		Some(Value::Null) | None => &[],
		Some(v) => v.as_arr().unwrap_or(&[]),
	};
	let same = |k: &Value| match (k.get("frame"), frame) {
		(Some(Value::Num(a)), Some(Value::Num(b))) => a == b,
		(Some(Value::Str(a)), Some(Value::Str(b))) => a == b,
		(Some(Value::Bool(a)), Some(Value::Bool(b))) => a == b,
		(Some(Value::Null), Some(Value::Null)) | (None, None) => true,
		_ => false,
	};
	let on_frame = keys.iter().any(same);
	let camera_keys: Vec<Value> = keys
		.iter()
		.map(|key| {
			if on_frame && !same(key) {
				return key.clone();
			}
			let mut next = if matches!(key, Value::Obj(_)) { key.clone() } else { Value::obj::<&str>(vec![]) };
			let mut framing = match key.get("framing") {
				Some(f @ Value::Obj(_)) => f.clone(),
				_ => Value::obj::<&str>(vec![]),
			};
			match fov_deg {
				Some(v) => framing.set("fovDeg", v.clone()),
				None => {
					framing.remove("fovDeg");
				}
			}
			next.set("framing", framing);
			next
		})
		.collect();
	let camera = shot.get("camera");
	let camera = if truthy(camera.and_then(|c| c.get("cameraRail"))) {
		// `{ focalMm }` with focalMm undefined still replaces the block's lens (a rail lens then reads as none, as null does)
		let patch = Value::obj(vec![("focalMm", focal_mm.cloned().unwrap_or(Value::Null))]);
		Some(update_camera_block_value(camera, &patch))
	} else {
		camera.cloned()
	};
	let mut out = shot.clone();
	out.set("cameraKeys", Value::Arr(camera_keys));
	match camera {
		Some(c) => out.set("camera", c),
		None => {
			out.remove("camera");
		}
	}
	out
}
