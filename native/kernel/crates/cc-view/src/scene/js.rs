//! JS value helpers of the lane: the coercions the ported modules lean on (`??`, `Number(...)`, unary `+`), and
//! `objectSize` of `src/object-size.js` (scene-objects.js re-exports it), which the other lanes call through
//! `scene::object_size`.

use cc_doc::json::Value;

/// JS `ToNumber` of a value (`Number(v)`, unary `+`, the operand of `*`): null 0, booleans 0 and 1, a string by its
/// numeric text (blank 0, else NaN), arrays and objects NaN except a one-item array of a number-like item.
pub fn to_number(v: &Value) -> f64 {
	match v {
		Value::Null => 0.0,
		Value::Bool(b) => f64::from(u8::from(*b)),
		Value::Num(n) => *n,
		Value::Str(s) => str_to_number(s),
		Value::Arr(items) => match items.as_slice() {
			[] => 0.0,
			[one] if !matches!(one, Value::Arr(_) | Value::Obj(_)) => match one {
				Value::Null => 0.0,
				Value::Str(s) => str_to_number(s),
				Value::Bool(_) => f64::NAN,
				other => to_number(other),
			},
			_ => f64::NAN,
		},
		Value::Obj(_) => f64::NAN,
	}
}

fn str_to_number(s: &str) -> f64 {
	let t = s.trim();
	if t.is_empty() {
		return 0.0;
	}
	match t {
		"Infinity" | "+Infinity" => return f64::INFINITY,
		"-Infinity" => return f64::NEG_INFINITY,
		_ => {}
	}
	if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
		return u64::from_str_radix(hex, 16).map(|n| n as f64).unwrap_or(f64::NAN);
	}
	if t.chars().any(|c| c.is_ascii_alphabetic() && c != 'e' && c != 'E') {
		return f64::NAN;
	}
	t.parse::<f64>().unwrap_or(f64::NAN)
}

/// `a ?? b` for a field that may be missing: the field when present and not null.
pub fn nullish<'a>(v: Option<&'a Value>) -> Option<&'a Value> {
	v.filter(|x| !x.is_null())
}

/// `(v ?? fallback)` used as a number.
pub fn num_or(v: Option<&Value>, fallback: f64) -> f64 {
	nullish(v).map_or(fallback, to_number)
}

/// `Number.isFinite(v)`: only a finite number value (no coercion).
pub fn finite(v: Option<&Value>) -> Option<f64> {
	match v {
		Some(Value::Num(n)) if n.is_finite() => Some(*n),
		_ => None,
	}
}

/// `objectSize(object)` (src/object-size.js): width, height, depth.
pub fn object_size(object: &Value) -> [f64; 3] {
	let footprint = nullish(object.get("footprint"));
	let fp = |k: &str| footprint.map_or(1.0, |f| num_or(f.get(k), 1.0));
	[
		fp("width") * num_or(object.get("scaleX"), 1.0),
		num_or(object.get("height"), 1.0) * num_or(object.get("scaleY"), 1.0),
		fp("depth") * num_or(object.get("scaleZ"), 1.0),
	]
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn object_size_as_the_js() {
		let r = parse(r#"{"footprint":{"width":2,"depth":0.5},"height":3,"scaleX":2,"scaleY":null}"#).unwrap();
		assert_eq!(object_size(&r), [4.0, 3.0, 0.5]);
		assert_eq!(object_size(&parse("{}").unwrap()), [1.0, 1.0, 1.0]);
		assert_eq!(object_size(&parse(r#"{"footprint":null,"height":"2"}"#).unwrap()), [1.0, 2.0, 1.0]);
	}
}
