//! The JS value reads the v3 ports share: a spec, a scene and a skill's answer are JSON values (cc_doc's `Value`, an
//! object a list of fields in written order), read the way the JS reads them (`?.`, `??`, `Number.isFinite`,
//! `JSON.stringify`, template strings).
use cc_doc::json::{fmt_number, Value};
use cc_pose::m::motion3_compiler_math::r3::{M3, V};

/// `x` as a template string writes it (`${x}`): NaN, Infinity and -Infinity by name, else as JSON writes it.
pub fn num_text(x: f64) -> String {
	if x.is_nan() {
		"NaN".to_string()
	} else if x.is_infinite() {
		if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string()
	} else {
		fmt_number(x)
	}
}

/// `String(v)` of a JSON value (`${v}` in a template string): an array joins its items with commas, an object is
/// "[object Object]", a missing value "undefined".
pub fn text(v: Option<&Value>) -> String {
	match v {
		None => "undefined".to_string(),
		Some(Value::Null) => "null".to_string(),
		Some(Value::Bool(b)) => b.to_string(),
		Some(Value::Num(n)) => num_text(*n),
		Some(Value::Str(s)) => s.clone(),
		Some(Value::Arr(a)) => a.iter().map(|x| if matches!(x, Value::Null) { String::new() } else { text(Some(x)) }).collect::<Vec<_>>().join(","),
		Some(Value::Obj(_)) => "[object Object]".to_string(),
	}
}

/// `JSON.stringify(v)`; a missing value is "undefined" (the JS writes it so in a template string).
pub fn stringify(v: Option<&Value>) -> String {
	match v {
		None => "undefined".to_string(),
		Some(v) => v.to_json(),
	}
}

/// A number field (`typeof v === "number"`), else None.
pub fn num(v: Option<&Value>) -> Option<f64> {
	v.and_then(Value::as_f64)
}

/// `Number.isFinite(v)`.
pub fn finite(v: Option<&Value>) -> bool {
	num(v).is_some_and(f64::is_finite)
}

/// `Number.isInteger(v)`.
pub fn integer(v: Option<&Value>) -> bool {
	num(v).is_some_and(|x| x.is_finite() && x == x.trunc())
}

/// JS truthiness of a value (a missing one is false).
pub fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

/// JS truthiness of a present value.
pub fn truthy_ref(v: &Value) -> bool {
	truthy(Some(v))
}

/// `v == null`: missing or null.
pub fn nullish(v: Option<&Value>) -> bool {
	matches!(v, None | Some(Value::Null))
}

/// `v ?? fallback` for an optional field: None for a missing or null value.
pub fn given(v: Option<&Value>) -> Option<&Value> {
	v.filter(|x| !x.is_null())
}

/// A plain object (`v && typeof v === "object" && !Array.isArray(v)`).
pub fn is_obj(v: Option<&Value>) -> bool {
	matches!(v, Some(Value::Obj(_)))
}

/// The first three items of an array as numbers (NaN where an item is no number), or None for no array.
pub fn vec3(v: Option<&Value>) -> Option<V> {
	let a = v?.as_arr()?;
	Some([0, 1, 2].map(|i| a.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN)))
}

/// The items of an array as numbers (NaN where an item is no number); empty for no array.
pub fn nums(v: Option<&Value>) -> Vec<f64> {
	v.and_then(Value::as_arr).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default()
}

/// A 3x3 matrix written as rows.
pub fn m3(v: Option<&Value>) -> Option<M3> {
	let a = v?.as_arr()?;
	let row = |i: usize| vec3(a.get(i)).unwrap_or([f64::NAN; 3]);
	Some([row(0), row(1), row(2)])
}

/// Numbers as a JSON array.
pub fn arr(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}

/// A 3x3 matrix as rows.
pub fn rows(m: &M3) -> Value {
	Value::Arr(m.iter().map(|r| arr(r)).collect())
}

/// Strings as a JSON array.
pub fn strs<S: AsRef<str>>(v: &[S]) -> Value {
	Value::Arr(v.iter().map(|s| Value::Str(s.as_ref().to_string())).collect())
}

/// An empty object.
pub fn obj() -> Value {
	Value::Obj(Vec::new())
}

/// The fields of an object (empty for any other value).
pub fn fields(v: Option<&Value>) -> &[(String, Value)] {
	v.and_then(Value::as_obj).unwrap_or(&[])
}

/// `{ ...a, ...b }` of two objects (b's fields win and keep a's place).
pub fn spread(a: Option<&Value>, b: Option<&Value>) -> Value {
	let mut out = Value::Obj(fields(a).to_vec());
	for (k, v) in fields(b) {
		out.set(k, v.clone());
	}
	out
}

/// `Math.round(x * 1000) / 1000` of each item.
pub fn r3v(v: V) -> V {
	v.map(|x| cc_doc::math::round(x * 1000.0) / 1000.0)
}

/// `Math.round(x * 10^n) / 10^n` of a number.
pub fn round_to(x: f64, places: u32) -> f64 {
	let s = 10f64.powi(places as i32);
	cc_doc::math::round(x * s) / s
}

/// JS `Math.max(...list)`: -Infinity for an empty list, NaN when any is NaN.
pub fn max_of(list: impl IntoIterator<Item = f64>) -> f64 {
	let mut m = f64::NEG_INFINITY;
	for x in list {
		if x.is_nan() {
			return f64::NAN;
		}
		if x > m {
			m = x;
		}
	}
	m
}

/// JS `Math.min(...list)`: Infinity for an empty list, NaN when any is NaN.
pub fn min_of(list: impl IntoIterator<Item = f64>) -> f64 {
	let mut m = f64::INFINITY;
	for x in list {
		if x.is_nan() {
			return f64::NAN;
		}
		if x < m {
			m = x;
		}
	}
	m
}

/// `x.toFixed(digits)` for |x| < 1e21: the double's exact decimal value rounded at `digits`, a tie going to the larger
/// magnitude (Number.prototype.toFixed picks the larger n of two equally near).
pub fn to_fixed(x: f64, digits: usize) -> String {
	if !x.is_finite() || x.abs() >= 1e21 {
		return num_text(x);
	}
	// 60 places hold every tie exactly (a tie's expansion ends at digits + 1) and every non-tie's first nonzero past it
	let long = format!("{:.*}", digits + 60, x.abs());
	let (int, frac) = long.split_once('.').unwrap_or((&long, ""));
	let mut kept: Vec<u8> = int.bytes().chain(frac.bytes().take(digits)).map(|b| b - b'0').collect();
	let rest = &frac.as_bytes()[digits.min(frac.len())..];
	if rest.first().is_some_and(|d| *d >= b'5') {
		let mut i = kept.len();
		loop {
			if i == 0 {
				kept.insert(0, 1);
				break;
			}
			i -= 1;
			if kept[i] == 9 {
				kept[i] = 0;
			} else {
				kept[i] += 1;
				break;
			}
		}
	}
	let split = kept.len() - digits;
	let mut out = String::new();
	if x < 0.0 {
		out.push('-');
	}
	out.extend(kept[..split].iter().map(|d| (b'0' + d) as char));
	if digits > 0 {
		out.push('.');
		out.extend(kept[split..].iter().map(|d| (b'0' + d) as char));
	}
	out
}

/// `+x.toFixed(digits)`.
pub fn fixed(x: f64, digits: usize) -> f64 {
	to_fixed(x, digits).parse().unwrap_or(f64::NAN)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn reads_as_the_js_does() {
		assert_eq!(num_text(0.1 + 0.2), "0.30000000000000004");
		assert_eq!(num_text(f64::NAN), "NaN");
		assert_eq!(text(Some(&arr(&[1.0, 2.5]))), "1,2.5");
		assert_eq!(stringify(None), "undefined");
		assert_eq!(max_of([]), f64::NEG_INFINITY);
		assert!(truthy(Some(&Value::Num(2.0))) && !truthy(Some(&Value::Str(String::new()))));
		assert_eq!(to_fixed(0.125, 2), "0.13");
		assert_eq!(to_fixed(1.005, 2), "1.00");
	}
}
