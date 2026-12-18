//! Port of `src/range-pin-object-transform.js` (19 lines at 7ce50923), lane pose-drag: the local matrix SetProps
//! composes for a scene object at a frame, the matrix an object-space range pin rides. A route's sample
//! (object-path.js objectTransformAt) is cc-view's `scene::object_path::object_transform_at`.
use crate::m::motion_range_pin::to_value;
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use cc_view::scene::object_path::object_transform_at;
use cc_view::scene::three_object::{compose, q_from_euler, Order};

const DEG2RAD: f64 = std::f64::consts::PI / 180.0;

/// `rangePinObjectMatrixAt(object, frame, take = {}, out)`: travel-path samples replace x/y/z/rot for the frame,
/// the authored pitch/roll and per-axis scale stay. Writes `out` and answers it.
///
/// Ported as it is (PORT-pose.md): `{ ...object, ...at }` takes the route's `rot` even when it is null (a route
/// that does not face its travel), and `null ?? 0` then gives a heading of 0, not the object's authored `rot`.
pub fn range_pin_object_matrix_at(object: &TVal, frame: f64, take: &TVal, out: &mut M4) -> M4 {
	// cc-view's objectTransformAt reads the take's frame count; its timeline runs at 24 fps, the Studio's only rate
	let frame_count = take.get("frameCount").num();
	// objectTransformAt reads only the record's route
	let route = cc_doc::json::Value::Obj(vec![("path".to_string(), to_value(object.get("path")))]);
	let at = object_transform_at(&route, frame, frame_count);
	let field = |key: &str| -> TVal {
		if let Some(at) = &at {
			match key {
				"x" => return TVal::Num(at.x),
				"y" => return TVal::Num(at.y),
				"z" => return TVal::Num(at.z),
				"rot" => return at.rot.map(TVal::Num).unwrap_or(TVal::Null),
				_ => {}
			}
		}
		object.get(key).clone()
	};
	let or = |key: &str, d: f64| -> f64 {
		match field(key) {
			TVal::Undef | TVal::Null => d,
			TVal::Num(n) => n,
			TVal::Bool(b) => b as u8 as f64,
			TVal::Str(s) => s.trim().parse().unwrap_or(f64::NAN),
			_ => f64::NAN,
		}
	};
	let position = [or("x", 0.0), or("y", 0.0), or("z", 0.0)];
	let q = q_from_euler([or("rotX", 0.0) * DEG2RAD, or("rot", 0.0) * DEG2RAD, or("rotZ", 0.0) * DEG2RAD], Order::Xyz);
	let scale = [or("scaleX", 1.0), or("scaleY", 1.0), or("scaleZ", 1.0)];
	*out = compose(position, q, scale);
	*out
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[("rangePinObjectMatrixAt", |c: &mut Call| -> Res<TVal> {
	let mut out = if c.arg(3).is_nullish() { IDENTITY } else { trace::m4(c.arg(3)) };
	let take = if c.arg(2).is_nullish() { TVal::Obj(Vec::new()) } else { c.arg(2).clone() };
	let m = range_pin_object_matrix_at(&c.args[0].clone(), trace::num(c.arg(1)), &take, &mut out);
	if c.args.len() > 3 {
		c.args[3] = TVal::M4(out);
	}
	Ok(TVal::M4(m))
})];
