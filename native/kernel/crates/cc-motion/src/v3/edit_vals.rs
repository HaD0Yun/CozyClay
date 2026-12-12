//! Small readers and writers of JSON values (`cc_doc::Value`) that the lane tr-m3edit modules share: a spec, a scene,
//! a QA answer and a timeline are the JS's plain objects, so they stay JSON values here. A field the JS reads as
//! `undefined` reads as `Value::Null` (`get`); `has` tells the two apart where the JS does.
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{M3, V};

pub static NULL: Value = Value::Null;

/// `v?.[key]` (Null when v is no object or has no such field).
pub fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
	v.get(key).unwrap_or(&NULL)
}
/// `v?.[i]` of an array.
pub fn at(v: &Value, i: usize) -> &Value {
	v.as_arr().and_then(|a| a.get(i)).unwrap_or(&NULL)
}
/// `key in v` / `v[key] !== undefined` (a field written as null counts).
pub fn has(v: &Value, key: &str) -> bool {
	v.get(key).is_some()
}
/// The array's items, [] for anything else.
pub fn arr(v: &Value) -> &[Value] {
	v.as_arr().unwrap_or(&[])
}
/// The object's fields in written order, [] for anything else (`Object.entries(v ?? {})`).
pub fn entries(v: &Value) -> &[(String, Value)] {
	v.as_obj().unwrap_or(&[])
}
/// `Number.isFinite(v)`.
pub fn finite(v: &Value) -> Option<f64> {
	v.as_f64().filter(|x| x.is_finite())
}
/// `Number.isInteger(v)`.
pub fn integer(v: &Value) -> Option<f64> {
	finite(v).filter(|x| x.fract() == 0.0)
}
/// A plain object (`v && typeof v === "object" && !Array.isArray(v)`).
pub fn plain(v: &Value) -> bool {
	matches!(v, Value::Obj(_))
}
/// JS truthiness of a JSON value.
pub fn truthy(v: &Value) -> bool {
	match v {
		Value::Null => false,
		Value::Bool(b) => *b,
		Value::Num(n) => *n != 0.0 && !n.is_nan(),
		Value::Str(s) => !s.is_empty(),
		_ => true,
	}
}
/// `JSON.stringify(v)`.
pub fn json(v: &Value) -> String {
	v.to_json()
}
/// The UTF-8 byte length of `JSON.stringify(v)` (report.js size).
pub fn size(v: &Value) -> usize {
	v.to_json().len()
}
pub fn num(x: f64) -> Value {
	Value::Num(x)
}
pub fn s(x: impl Into<String>) -> Value {
	Value::Str(x.into())
}
pub fn obj(fields: Vec<(&str, Value)>) -> Value {
	Value::obj(fields)
}
pub fn list(items: Vec<Value>) -> Value {
	Value::Arr(items)
}
pub fn nums(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}
pub fn v3_value(v: V) -> Value {
	nums(&v)
}
pub fn m3_value(r: &M3) -> Value {
	Value::Arr(r.iter().map(|row| nums(row)).collect())
}
/// An [x, y, z] array, or None.
pub fn v3_of(v: &Value) -> Option<V> {
	let a = v.as_arr()?;
	if a.len() < 3 {
		return None;
	}
	Some([0, 1, 2].map(|i| a[i].as_f64().unwrap_or(f64::NAN)))
}
/// A row-major 3x3 [[..], [..], [..]], or None.
pub fn m3_of(v: &Value) -> Option<M3> {
	let a = v.as_arr()?;
	if a.len() < 3 {
		return None;
	}
	let mut m = [[0.0; 3]; 3];
	for (i, row) in a.iter().take(3).enumerate() {
		m[i] = v3_of(row)?;
	}
	Some(m)
}
/// `{ ...a, ...b }` of two objects (b's fields over a's, new ones last).
pub fn spread(a: &Value, b: &Value) -> Value {
	let mut out = if plain(a) { a.clone() } else { Value::Obj(Vec::new()) };
	for (k, v) in entries(b) {
		out.set(k, v.clone());
	}
	out
}
/// The object with `key` set (an existing field keeps its place).
pub fn with(v: &Value, key: &str, value: Value) -> Value {
	let mut out = if plain(v) { v.clone() } else { Value::Obj(Vec::new()) };
	out.set(key, value);
	out
}
/// The object without `key`.
pub fn without(v: &Value, key: &str) -> Value {
	let mut out = v.clone();
	out.remove(key);
	out
}
/// `Math.round`.
pub fn round(x: f64) -> f64 {
	cc_doc::math::round(x)
}
/// JS `String(x)` of a number (template literals).
pub fn num_text(x: f64) -> String {
	crate::math::num_str(x)
}
/// JS `String(v)` of a JSON value as a template literal writes it.
pub fn text(v: &Value) -> String {
	match v {
		Value::Null => "null".into(),
		Value::Bool(b) => b.to_string(),
		Value::Num(n) => num_text(*n),
		Value::Str(s) => s.clone(),
		Value::Arr(a) => a.iter().map(|x| if x.is_null() { String::new() } else { text(x) }).collect::<Vec<_>>().join(","),
		Value::Obj(_) => "[object Object]".into(),
	}
}
/// `Math.min(...v)` (Infinity for none; NaN when any is NaN).
pub fn min_of(v: &[f64]) -> f64 {
	crate::math::min_of(v)
}
/// `Math.max(...v)` (-Infinity for none; NaN when any is NaN).
pub fn max_of(v: &[f64]) -> f64 {
	crate::math::max_of(v)
}
/// `Math.hypot(...v)`.
pub fn hypot(v: &[f64]) -> f64 {
	cc_doc::math::hypot_of(v)
}
