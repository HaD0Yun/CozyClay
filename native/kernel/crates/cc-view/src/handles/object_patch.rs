//! Port of the gizmo patches of `src/scene-objects.js` (251d40bb, lines 45-62 and 1124-1200): the clamp and snap
//! helpers, `translatePatch`, `rotatePatch`, `scalePatch`, `screenRotatePatch`. The JS is the specification.

use super::three::*;
use cc_doc::json::Value;
use cc_doc::math;

/// A patch as the JS builds it: keys in insertion order.
pub type Patch = Vec<(String, f64)>;

pub fn patch_get(p: &Patch, k: &str) -> Option<f64> {
	p.iter().find(|(key, _)| key == k).map(|(_, v)| *v)
}

/// `object.rotation` limits (studio-elements.js): -180..180 on every axis.
const ROT_MIN: f64 = -180.0;
const ROT_MAX: f64 = 180.0;
/// `object.position` limits: WORLD.position (world-scale.js, the room scale) = 240; y from 0.
pub const POS_LIMIT: f64 = 240.0;
/// `object.scale` limits: 0.01 .. WORLD.scale (world-scale.js, the room scale) = 100.
pub const SCALE_MIN: f64 = 0.01;
pub const SCALE_MAX: f64 = 100.0;

pub fn clamp(v: f64, min: f64, max: f64) -> f64 {
	// Math.min(max, Math.max(min, v)): NaN stays NaN
	if v.is_nan() {
		return f64::NAN;
	}
	max.min(min.max(v))
}

/// `wrapAngle(deg)`: degrees folded into [-180, 180).
pub fn wrap_angle(deg: f64) -> f64 {
	let span = ROT_MAX - ROT_MIN;
	(((deg - ROT_MIN) % span) + span) % span + ROT_MIN
}

/// `Number(x.toFixed(digits))`: JS rounds the exact decimal value of the double, a tie going away from zero.
pub fn to_fixed(x: f64, digits: usize) -> f64 {
	if !x.is_finite() || x.abs() >= 1e21 {
		return x;
	}
	let v: f64 = to_fixed_text(x.abs(), digits).parse().unwrap();
	if x < 0.0 {
		-v
	} else {
		v
	}
}

/// `x.toFixed(digits)` as the string JS gives, for a finite `x` below 1e21 in size (a negative `x` keeps its sign,
/// "-0.00" included).
pub fn to_fixed_text(x: f64, digits: usize) -> String {
	let sign = if x < 0.0 { "-" } else { "" };
	// the exact decimal expansion of a double ends within 1074 places
	let exact = format!("{:.1100}", x.abs());
	let dot = exact.find('.').unwrap();
	let (int_part, frac) = (&exact[..dot], &exact[dot + 1..]);
	let mut kept: Vec<u8> = int_part.bytes().chain(frac.bytes().take(digits)).collect();
	let rest = &frac.as_bytes()[digits..];
	let round_up = rest[0] >= b'5';
	if round_up {
		let mut i = kept.len();
		loop {
			if i == 0 {
				kept.insert(0, b'1');
				break;
			}
			i -= 1;
			if kept[i] == b'9' {
				kept[i] = b'0';
			} else {
				kept[i] += 1;
				break;
			}
		}
	}
	let split = kept.len() - digits;
	let int_text = std::str::from_utf8(&kept[..split]).unwrap();
	if digits == 0 {
		return format!("{sign}{int_text}");
	}
	format!("{sign}{int_text}.{}", std::str::from_utf8(&kept[split..]).unwrap())
}

/// `snapTo(value, step)`: `Number((step > 0 ? Math.round(value / step) * step : value).toFixed(4))`.
pub fn snap_to(value: f64, step: f64) -> f64 {
	let v = if step > 0.0 { math::round(value / step) * step } else { value };
	to_fixed(v, 4)
}

pub const TRANSLATE_SNAP: f64 = 0.05;
pub const ROTATE_SNAP: f64 = 5.0;
pub const SCALE_SNAP: f64 = 0.05;

/// `TRANSFORM_LIMITS[key](value)`.
pub fn transform_limit(key: &str, value: f64) -> Option<f64> {
	Some(match key {
		"x" | "z" => clamp(value, -POS_LIMIT, POS_LIMIT),
		"y" => clamp(value, 0.0, POS_LIMIT),
		"rot" | "rotX" | "rotZ" => wrap_angle(value),
		"scaleX" | "scaleY" | "scaleZ" => clamp(value, SCALE_MIN, SCALE_MAX),
		_ => return None,
	})
}
pub const TRANSFORM_KEYS: [&str; 9] = ["x", "y", "z", "rot", "rotX", "rotZ", "scaleX", "scaleY", "scaleZ"];

fn rotation_key(axis: &str) -> Option<&'static str> {
	match axis {
		"x" => Some("rotX"),
		"y" => Some("rot"),
		"z" => Some("rotZ"),
		_ => None,
	}
}
fn scale_key(axis: &str) -> &'static str {
	match axis {
		"x" => "scaleX",
		"y" => "scaleY",
		_ => "scaleZ",
	}
}
fn start_num(start: &Value, key: &str, fallback: f64) -> f64 {
	// `start[key] ?? fallback`: null and absent fall back; any other value goes through JS `+`
	match start.get(key) {
		None | Some(Value::Null) => fallback,
		Some(Value::Num(n)) => *n,
		Some(Value::Bool(b)) => f64::from(u8::from(*b)),
		Some(_) => f64::NAN,
	}
}

/// `translatePatch(start, axis, distance, snap)`.
pub fn translate_patch(start: &Value, axis: &str, distance: f64, snap: f64) -> Option<Patch> {
	if !["x", "y", "z"].contains(&axis) || !distance.is_finite() {
		return None;
	}
	Some(vec![(axis.to_string(), snap_to(start_num(start, axis, 0.0) + distance, snap))])
}

/// `rotatePatch(start, axis, deltaDeg, snap)`.
pub fn rotate_patch(start: &Value, axis: &str, delta_deg: f64, snap: f64) -> Option<Patch> {
	let key = rotation_key(axis)?;
	if !delta_deg.is_finite() {
		return None;
	}
	Some(vec![(key.to_string(), wrap_angle(snap_to(start_num(start, key, 0.0) + delta_deg, snap)))])
}

/// `scalePatch(start, axis, factor, snap)`; `axis` None scales all three.
pub fn scale_patch(start: &Value, axis: Option<&str>, factor: f64, snap: f64) -> Option<Patch> {
	if !factor.is_finite() || factor <= 0.0 {
		return None;
	}
	let axes: Vec<&str> = match axis {
		None => vec!["x", "y", "z"],
		Some(a) if ["x", "y", "z"].contains(&a) => vec![a],
		Some(_) => vec![],
	};
	if axes.is_empty() {
		return None;
	}
	Some(axes.iter().map(|a| {
		let key = scale_key(a);
		(key.to_string(), transform_limit(key, snap_to(start_num(start, key, 1.0) * factor, snap)).unwrap())
	}).collect())
}

/// `screenRotatePatch(start, viewAxis, deltaDeg, snap)`.
pub fn screen_rotate_patch(start: &Value, view_axis: V3, delta_deg: f64, snap: f64) -> Option<Patch> {
	if !delta_deg.is_finite() {
		return None;
	}
	let deg = math::PI / 180.0;
	let turned = snap_to(delta_deg, snap);
	let orientation = quat_from_euler([start_num(start, "rotX", 0.0) * deg, start_num(start, "rot", 0.0) * deg, start_num(start, "rotZ", 0.0) * deg], "XYZ");
	let orientation = quat_mul(quat_from_axis_angle(view_axis, turned * deg), orientation);
	let back = euler_xyz_from_quat(orientation);
	Some(vec![
		("rotX".into(), wrap_angle(snap_to(back[0] / deg, 0.0))),
		("rot".into(), wrap_angle(snap_to(back[1] / deg, 0.0))),
		("rotZ".into(), wrap_angle(snap_to(back[2] / deg, 0.0))),
	])
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Values node 24 gives for `Number(x.toFixed(4))` (ties go away from zero; a tie needs an exact binary value).
	#[test]
	fn to_fixed_is_javascript_to_fixed() {
		assert_eq!(to_fixed(0.03125, 4), 0.0313);
		assert_eq!(to_fixed(-0.03125, 4), -0.0313);
		assert_eq!(to_fixed(1.00005, 4), 1.0001);
		assert_eq!(to_fixed(2.5e-5, 4), 0.0);
		assert_eq!(to_fixed(0.15 + 0.15, 4), 0.3);
		assert_eq!(snap_to(1.234567, 0.05), 1.25);
	}

	#[test]
	fn wrap_angle_folds_into_the_envelope() {
		assert_eq!(wrap_angle(180.0), -180.0);
		assert_eq!(wrap_angle(-190.0), 170.0);
		assert_eq!(wrap_angle(540.0), -180.0);
	}
}
