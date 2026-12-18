//! A carried prop's drop conversion as the page's objects domain asks it (lane looks-assets), one synchronous JSON call
//! each over cc-view's port of `src/stage-attach-frames.js` (scene/stage_attach_frames.rs); the page's glue is
//! `src/kernel/attach-kernel.js`. Matrices are 16 numbers, column-major (Matrix4.elements).
//! - `attach.objectMatrix` { object }: sceneObjectMatrix of a record (place, XYZ turn in degrees, scale).
//! - `attach.placement` { world, frame }: attachPlacementPatch with the frame already read: `frame` null places in the
//!   world; answers { x, y, z, rotX, rot, rotZ, scaleX, scaleY, scaleZ } or null when the matrix is not a placement.
use cc_doc::json::Value;
use cc_view::scene::stage_attach_frames::{attach_placement_patch, scene_object_matrix, PLACEMENT_KEYS};

pub const METHODS: [&str; 2] = ["attach.objectMatrix", "attach.placement"];

fn matrix(value: Option<&Value>) -> Result<Option<[f64; 16]>, String> {
	match value {
		None | Some(Value::Null) => Ok(None),
		Some(Value::Arr(items)) if items.len() == 16 => {
			let mut m = [0.0; 16];
			for (i, item) in items.iter().enumerate() {
				m[i] = item.as_f64().ok_or("a matrix holds 16 numbers")?;
			}
			Ok(Some(m))
		}
		_ => Err("a matrix is 16 numbers".to_string()),
	}
}

pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"attach.objectMatrix" => {
			let object = params.get("object").cloned().unwrap_or(Value::Obj(Vec::new()));
			Ok(Value::Arr(scene_object_matrix(&object).iter().map(|v| Value::Num(*v)).collect()))
		}
		"attach.placement" => {
			let world = matrix(params.get("world"))?.ok_or("attach.placement needs the world matrix")?;
			let frame = matrix(params.get("frame"))?;
			Ok(attach_placement_patch(&world, frame.as_ref()).map_or(Value::Null, |p| Value::obj(PLACEMENT_KEYS.iter().zip(p).map(|(k, v)| (*k, Value::Num(v))).collect())))
		}
		other => Err(format!("\"{other}\" is not an attach method")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn object_matrix_and_back() {
		let params = cc_doc::json::parse(r#"{"object":{"x":1,"y":2,"z":3,"rot":45}}"#).unwrap();
		let m = call("attach.objectMatrix", &params).unwrap();
		let back = call("attach.placement", &Value::obj(vec![("world", m), ("frame", Value::Null)])).unwrap();
		assert_eq!(back.get("x").and_then(Value::as_f64), Some(1.0));
		assert_eq!(back.get("rot").and_then(Value::as_f64), Some(45.0));
		assert_eq!(back.get("scaleZ").and_then(Value::as_f64), Some(1.0));
	}

	#[test]
	fn refuses_a_short_matrix() {
		let params = cc_doc::json::parse(r#"{"world":[1,2,3]}"#).unwrap();
		assert!(call("attach.placement", &params).is_err());
	}
}
