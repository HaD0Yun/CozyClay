//! What the JS of src/motion3 does with a plain JSON value where the language decides: `String(v)`, `Number(v)`,
//! truthiness, `Array.prototype.join`, `JSON.stringify(v)?.slice(0, n)`, `Math.min` / `Math.max` (NaN wins), a
//! comparator's sort (stable, NaN as equal) and a Set's sameness (SameValueZero: two objects are never the same).
use cc_doc::json::fmt_number;
use cc_doc::Value;
use std::cmp::Ordering;

/// `String(n)` for a number.
pub fn num_string(n: f64) -> String {
	if n.is_nan() {
		"NaN".into()
	} else if n == f64::INFINITY {
		"Infinity".into()
	} else if n == f64::NEG_INFINITY {
		"-Infinity".into()
	} else {
		fmt_number(n)
	}
}

/// `String(v)`; `None` is `undefined`.
pub fn js_string(v: Option<&Value>) -> String {
	match v {
		None => "undefined".into(),
		Some(Value::Null) => "null".into(),
		Some(Value::Bool(b)) => b.to_string(),
		Some(Value::Num(n)) => num_string(*n),
		Some(Value::Str(s)) => s.clone(),
		Some(Value::Arr(items)) => join(items.iter().map(Some), ","),
		Some(Value::Obj(_)) => "[object Object]".into(),
	}
}

/// `[...].join(sep)`: null and undefined items are empty.
pub fn join<'a>(items: impl Iterator<Item = Option<&'a Value>>, sep: &str) -> String {
	items.map(|v| match v {
		None | Some(Value::Null) => String::new(),
		v => js_string(v),
	}).collect::<Vec<_>>().join(sep)
}

/// `Number(text)` (StringToNumber): blank is 0, decimal, hex/octal/binary, Infinity; anything else NaN.
pub fn str_number(text: &str) -> f64 {
	let t = text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
	if t.is_empty() {
		return 0.0;
	}
	for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
		if let Some(rest) = t.strip_prefix(prefix) {
			if rest.is_empty() {
				return f64::NAN;
			}
			let mut n = 0.0f64;
			for c in rest.chars() {
				match c.to_digit(radix) {
					Some(d) => n = n * radix as f64 + d as f64,
					None => return f64::NAN,
				}
			}
			return n;
		}
	}
	let (sign, body) = match t.as_bytes()[0] {
		b'-' => (-1.0, &t[1..]),
		b'+' => (1.0, &t[1..]),
		_ => (1.0, t),
	};
	if body == "Infinity" {
		return sign * f64::INFINITY;
	}
	// JS decimal literal: digits, optional fraction, optional exponent; at least one digit before the exponent
	let ok = !body.is_empty()
		&& body.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
		&& body.chars().next().map_or(false, |c| c.is_ascii_digit() || c == '.');
	if !ok {
		return f64::NAN;
	}
	body.parse::<f64>().map(|n| sign * n).unwrap_or(f64::NAN)
}

/// `Number(v)` (ToNumber) for a JSON value; `None` is `undefined` (NaN).
pub fn to_number(v: Option<&Value>) -> f64 {
	match v {
		None => f64::NAN,
		Some(Value::Null) => 0.0,
		Some(Value::Bool(b)) => *b as u8 as f64,
		Some(Value::Num(n)) => *n,
		Some(Value::Str(s)) => str_number(s),
		Some(v @ Value::Arr(_)) => str_number(&js_string(Some(v))),
		Some(Value::Obj(_)) => f64::NAN,
	}
}

/// JS truthiness; `None` is `undefined`.
pub fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

/// `typeof v === "number" && Number.isFinite(v)`.
pub fn finite(v: Option<&Value>) -> Option<f64> {
	v.and_then(Value::as_finite)
}

/// `Number.isInteger(v)`.
pub fn integer(v: Option<&Value>) -> Option<f64> {
	finite(v).filter(|n| n.fract() == 0.0)
}

/// `a ?? b` over a field: the field unless it is missing or null.
pub fn present(v: Option<&Value>) -> Option<&Value> {
	v.filter(|v| !v.is_null())
}

/// `JSON.stringify(v)`; `None` (undefined) has no text.
pub fn stringify(v: Option<&Value>) -> Option<String> {
	v.map(Value::to_json)
}

/// `same(a, b)` of the motion3 modules: `JSON.stringify(a) === JSON.stringify(b)`.
pub fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
	stringify(a) == stringify(b)
}

/// `text.slice(0, n)` in UTF-16 code units.
pub fn slice16(text: &str, n: usize) -> String {
	let units: Vec<u16> = text.encode_utf16().take(n).collect();
	String::from_utf16_lossy(&units)
}

/// `JSON.stringify(v)?.slice(0, n)` written into a template: "undefined" when there is no text.
pub fn stringify_head(v: Option<&Value>, n: usize) -> String {
	stringify(v).map(|t| slice16(&t, n)).unwrap_or_else(|| "undefined".into())
}

/// Length in UTF-16 code units (`text.length`).
pub fn len16(text: &str) -> usize {
	text.encode_utf16().count()
}

/// `Math.min(a, b)`: NaN if either is.
pub fn min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a < b || (a == b && a.is_sign_negative()) {
		a
	} else {
		b
	}
}

/// `Math.max(a, b)`: NaN if either is.
pub fn max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a > b || (a == b && b.is_sign_negative()) {
		a
	} else {
		b
	}
}

/// A comparator's number as `Array.prototype.sort` reads it: NaN and 0 are equal.
pub fn order(d: f64) -> Ordering {
	if d < 0.0 {
		Ordering::Less
	} else if d > 0.0 {
		Ordering::Greater
	} else {
		Ordering::Equal
	}
}

/// `Object.hasOwn(node, key)` for an object, or an array index key ("0", "1", ...) of an array.
pub fn own<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
	match node {
		Value::Obj(_) => node.get(key),
		Value::Arr(items) => canonical_index(key).and_then(|i| items.get(i)),
		_ => None,
	}
}

/// The index an array key names when it is a canonical numeric string ("0", "12"; not "01").
pub fn canonical_index(key: &str) -> Option<usize> {
	if key.is_empty() || !key.bytes().all(|b| b.is_ascii_digit()) || (key.len() > 1 && key.starts_with('0')) {
		return None;
	}
	key.parse().ok()
}

/// SameValueZero of two values as a Set holds them: numbers, texts, booleans and null by value, objects never.
pub fn same_value_zero(a: Option<&Value>, b: Option<&Value>) -> bool {
	match (a, b) {
		(None, None) => true,
		(Some(Value::Num(x)), Some(Value::Num(y))) => x == y || (x.is_nan() && y.is_nan()),
		(Some(Value::Str(x)), Some(Value::Str(y))) => x == y,
		(Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
		(Some(Value::Null), Some(Value::Null)) => true,
		_ => false,
	}
}

/// `[...new Set(items)]`.
pub fn unique<'a>(items: impl Iterator<Item = Option<&'a Value>>) -> Vec<Option<&'a Value>> {
	let mut out: Vec<Option<&Value>> = Vec::new();
	for v in items {
		if !out.iter().any(|w| same_value_zero(*w, v)) {
			out.push(v);
		}
	}
	out
}

/// The keys of an object (`Object.keys`), in written order; none for any other value.
pub fn keys(v: Option<&Value>) -> Vec<String> {
	v.and_then(Value::as_obj).map(|f| f.iter().map(|(k, _)| k.clone()).collect()).unwrap_or_default()
}

/// `{ ...a, ...b }` for two objects (a non-object spreads nothing).
pub fn spread(parts: &[&Value]) -> Value {
	let mut out = Value::Obj(Vec::new());
	for p in parts {
		if let Value::Obj(fields) = p {
			for (k, v) in fields {
				out.set(k, v.clone());
			}
		}
	}
	out
}

/// An array of numbers as [f64; N] (None when it is not one).
pub fn vec_n<const N: usize>(v: Option<&Value>) -> Option<[f64; N]> {
	let items = v?.as_arr()?;
	if items.len() != N {
		return None;
	}
	let mut out = [0.0; N];
	for (o, x) in out.iter_mut().zip(items) {
		*o = x.as_f64()?;
	}
	Some(out)
}

/// [f64; N] as a JSON array.
pub fn arr_n<const N: usize>(v: [f64; N]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}

/// `/\s/` of a JS regular expression (no u flag).
pub fn js_space(c: char) -> bool {
	matches!(c, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

/// `/\w/` of a JS regular expression (no u flag).
pub fn word(c: char) -> bool {
	c.is_ascii_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn strings_and_numbers_as_js() {
		assert_eq!(js_string(Some(&Value::Num(120.0))), "120");
		assert_eq!(js_string(Some(&Value::Num(0.1))), "0.1");
		assert_eq!(js_string(Some(&cc_doc::json::parse("[1,null,\"a\"]").unwrap())), "1,,a");
		assert_eq!(str_number(" 12 "), 12.0);
		assert_eq!(str_number(""), 0.0);
		assert!(str_number("abc").is_nan());
		assert!(str_number("inf").is_nan());
		assert_eq!(str_number("0x10"), 16.0);
		assert!(min(1.0, f64::NAN).is_nan());
		assert_eq!(slice16("abcdef", 3), "abc");
	}
}
