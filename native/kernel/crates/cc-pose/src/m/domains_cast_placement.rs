//! Port of `src/domains/cast-placement.js` (29 lines at a72278a3), lane tr-cast: Pose-mode placement keys in the cast
//! owner. A move of a keyed character without a take becomes a placement key at the playhead (motion/placement-keys.js,
//! `motion_placement_keys.rs`), and only the patch's other fields stay a cast edit. The per-character rows and the
//! page's undo action stay with the cast owner in the page (domains/cast.js); the decision and the key's value are
//! here, asked through the viewport module (`cast.redirect`, cc-viewport cast.rs).
use super::motion_placement_keys::sample_placement;
use super::motion3_compiler_skeleton::tval_of_json;
use crate::trace::TVal;
use cc_doc::json::Value;

const SPOT: [&str; 3] = ["x", "z", "rot"];

/// What `redirect` makes of a patch.
#[derive(Debug, Clone, PartialEq)]
pub struct Redirect {
	/// The placement key to write at the frame: { x, z, rot }.
	pub key: Value,
	/// The patch left for the cast edit (x, z and rot taken out).
	pub patch: Value,
}

/// `redirect(appContext, characterId, frame, patch, hasTake)` for a character whose placement rows are `placed`:
/// None where the patch stays as it is (no rows, a take, or no x / z / rot in the patch); the motion owner's presence
/// is the page's check. A field of the patch that is null takes the sampled value (`patch.x ?? at.x`).
pub fn redirect(placed: &Value, frame: f64, patch: &Value, has_take: bool) -> Option<Redirect> {
	let rows = placed.as_arr().filter(|r| !r.is_empty())?;
	if has_take || !SPOT.iter().any(|k| patch.get(k).is_some()) {
		return None;
	}
	let at = sample_placement(&tval_of_json(&Value::Arr(rows.to_vec())), frame);
	let pick = |k: &str| match patch.get(k) {
		Some(v) if !v.is_null() => v.clone(),
		_ => match at.get(k) {
			TVal::Num(n) => Value::Num(*n),
			_ => Value::Null,
		},
	};
	let key = Value::obj(vec![("x", pick("x")), ("z", pick("z")), ("rot", pick("rot"))]);
	let rest = patch.as_obj().map(|f| f.iter().filter(|(k, _)| !SPOT.contains(&k.as_str())).cloned().collect()).unwrap_or_default();
	Some(Redirect { key, patch: Value::Obj(rest) })
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn a_keyed_move_becomes_a_key() {
		let rows = parse(r#"[{"frame":0,"x":0,"z":0,"rot":350},{"frame":10,"x":1,"z":2,"rot":10}]"#).unwrap();
		let r = redirect(&rows, 5.0, &parse(r#"{"x":3,"hidden":true}"#).unwrap(), false).unwrap();
		assert_eq!(r.key.to_json(), r#"{"x":3,"z":1,"rot":360}"#);
		assert_eq!(r.patch.to_json(), r#"{"hidden":true}"#);
	}

	#[test]
	fn other_patches_stay() {
		let rows = parse(r#"[{"frame":0,"x":0,"z":0,"rot":0}]"#).unwrap();
		assert!(redirect(&rows, 5.0, &parse(r#"{"hidden":true}"#).unwrap(), false).is_none());
		assert!(redirect(&rows, 5.0, &parse(r#"{"x":1}"#).unwrap(), true).is_none());
		assert!(redirect(&Value::Arr(vec![]), 5.0, &parse(r#"{"x":1}"#).unwrap(), false).is_none());
	}
}
