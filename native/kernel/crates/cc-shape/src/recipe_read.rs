//! `src/sculpt-recipe-read.js` (89 lines). Lane shapes-recipe.
//! The readers every recipe field goes through, and the refusal they throw.
//!
//! A JS value that may be `undefined` is an `Option<&Json>` here (`None` is undefined, `Some(Null)` is null). The
//! small JS semantics the recipe modules need (`Math.round`, `Math.hypot`, `toFixed`, `JSON.stringify`, the key
//! order of `Object.keys`, `String.prototype.trim`) are at the end of this file, shared by the lane's modules.

use crate::Json;

/// `RecipeError`: a refusal with the recipe path it names. `by_position`, `example` and `part_index` are the
/// fields the JS attaches with `Object.assign` (byPosition, the shape example, partIndex). `message` is the
/// error's whole message, `${path}: ${message}`.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeError {
	pub path: String,
	pub message: String,
	pub by_position: bool,
	pub example: Option<String>,
	pub part_index: Option<usize>,
}

impl RecipeError {
	/// `new RecipeError(path, message)`.
	pub fn new(path: impl Into<String>, message: impl AsRef<str>) -> RecipeError {
		let path = path.into();
		let message = format!("{path}: {}", message.as_ref());
		RecipeError { path, message, by_position: false, example: None, part_index: None }
	}
	/// `byPosition(path, message)`.
	pub fn by_position(path: impl Into<String>, message: impl AsRef<str>) -> RecipeError {
		RecipeError { by_position: true, ..RecipeError::new(path, message) }
	}
	pub fn with_example(mut self, example: &str) -> RecipeError {
		self.example = Some(example.to_string());
		self
	}
}

pub type Read<T> = Result<T, RecipeError>;

/// `tidy(value)`: a number rounded the way the recipe stores it.
pub fn tidy(value: f64) -> f64 {
	let rounded = js_round(value * 1e4) / 1e4;
	if rounded == 0.0 {
		0.0
	} else {
		rounded
	}
}

/// `isFiniteNumber(value)`.
pub fn is_finite_number(value: &Json) -> bool {
	value.as_finite().is_some()
}

/// `readVector(value, path, fallback, check)`.
pub fn read_vector(value: Option<&Json>, path: &str, fallback: Option<[f64; 3]>, check: &dyn Fn(f64, &str) -> Read<()>) -> Read<[f64; 3]> {
	if value.is_none() {
		if let Some(f) = fallback {
			return Ok(f);
		}
	}
	let items = value.and_then(Json::as_arr).filter(|a| a.len() == 3 && a.iter().all(is_finite_number));
	let Some(items) = items else {
		return Err(RecipeError::new(path, format!("must be three numbers [x, y, z], got {}", stringify(value))));
	};
	let v = [items[0].as_f64().unwrap(), items[1].as_f64().unwrap(), items[2].as_f64().unwrap()];
	for (axis, component) in v.iter().enumerate() {
		check(*component, &format!("{path}[{axis}]"))?;
	}
	Ok(v.map(tidy))
}

/// `readUnit(value, path, fallback, min, max)`.
pub fn read_unit(value: Option<&Json>, path: &str, fallback: f64, min: f64, max: f64) -> Read<f64> {
	let Some(v) = value else { return Ok(fallback) };
	match v.as_finite() {
		Some(x) if !(x < min || x > max) => Ok(tidy(x)),
		_ => Err(RecipeError::new(path, format!("must be a number from {} to {}, got {}", num(min), num(max), stringify(value)))),
	}
}

/// `Number.isInteger(value)`.
pub fn is_integer(value: Option<&Json>) -> Option<f64> {
	value.and_then(Json::as_finite).filter(|x| x.trunc() == *x)
}

/// `readInteger(value, path, fallback, min, max)`.
pub fn read_integer(value: Option<&Json>, path: &str, fallback: Option<f64>, min: f64, max: f64) -> Read<f64> {
	if value.is_none() {
		if let Some(f) = fallback {
			return Ok(f);
		}
	}
	match is_integer(value) {
		Some(x) if !(x < min || x > max) => Ok(x),
		_ => Err(RecipeError::new(path, format!("must be a whole number from {} to {}, got {}", num(min), num(max), stringify(value)))),
	}
}

const SEED_WORD_MAX: usize = 60;

/// `readSeed(value, path)`: a whole number or a word. The JS keeps the word in NFC; this port keeps it as given
/// (see PORT-shapes.md, "Ported as it is").
pub fn read_seed(value: Option<&Json>, path: &str) -> Read<Json> {
	let Some(Json::Str(text)) = value else {
		return read_integer(value, path, Some(0.0), 0.0, 999999.0).map(Json::Num);
	};
	let word = js_trim(text);
	if !word.is_empty() && word.chars().count() <= SEED_WORD_MAX {
		return Ok(Json::str(word));
	}
	Err(RecipeError::new(path, format!("must be a whole number from 0 to 999999 or a word of 1 to {SEED_WORD_MAX} characters, got {}", stringify(value))))
}

/// `readChoice(value, path, fallback, choices)`.
pub fn read_choice(value: Option<&Json>, path: &str, fallback: Option<&str>, choices: &[&str]) -> Read<String> {
	if value.is_none() {
		if let Some(f) = fallback {
			return Ok(f.to_string());
		}
	}
	match value.and_then(Json::as_str) {
		Some(s) if choices.contains(&s) => Ok(s.to_string()),
		_ => Err(RecipeError::new(path, format!("must be one of {}; got {}", choices.join(", "), stringify(value)))),
	}
}

/// `readHexColor(value, path)`: `#rgb` or `#rrggbb` (the `#` optional), as lower-case `#rrggbb`.
pub fn read_hex_color(value: Option<&Json>, path: &str) -> Read<String> {
	let text = match value {
		Some(Json::Str(s)) => js_trim(s),
		_ => "",
	};
	let digits = text.strip_prefix('#').unwrap_or(text);
	if digits.chars().all(|c| c.is_ascii_hexdigit()) {
		let lower = digits.to_ascii_lowercase();
		if digits.len() == 3 {
			return Ok(format!("#{}", lower.chars().flat_map(|c| [c, c]).collect::<String>()));
		}
		if digits.len() == 6 {
			return Ok(format!("#{lower}"));
		}
	}
	Err(RecipeError::new(path, format!("colour must be #rgb or #rrggbb, got {}", stringify(value))))
}

/// `SHAPE_ALIASES`: a slip with one obvious reading, read that way.
fn shape_alias(name: &str) -> Option<(&'static str, Option<(&'static str, f64)>)> {
	match name {
		"sphere" | "ball" | "ellipsoid" => Some(("blob", Some(("roundness", 0.0)))),
		"cone" => Some(("cylinder", Some(("taper", 1.0)))),
		"cube" | "cuboid" => Some(("box", None)),
		_ => None,
	}
}

/// `forgiveSculptPart(raw)`: the part with the spellings the reader forgives put right.
pub fn forgive_sculpt_part(raw: &Json) -> Json {
	let Json::Obj(fields) = raw else { return raw.clone() };
	// Object.hasOwn(SHAPE_ALIASES, raw.shape) reads the shape as a property key (String(value)).
	let alias = raw.get("shape").and_then(|shape| shape_alias(&js_to_string(Some(shape))));
	let mut part = match alias {
		Some((shape, preset)) => {
			let mut part = Json::Obj(Vec::new());
			if let Some((key, value)) = preset {
				part.set(key, Json::Num(value));
			}
			for (k, v) in fields {
				part.set(k, v.clone());
			}
			part.set("shape", Json::str(shape));
			part
		}
		None => raw.clone(),
	};
	let scale = part.get("detail").and_then(|d| d.get("scale")).and_then(Json::as_finite);
	if let Some(scale) = scale {
		if scale < 1.0 || scale > 12.0 {
			let mut detail = part.get("detail").cloned().unwrap();
			detail.set("scale", Json::Num(js_min(12.0, js_max(1.0, scale))));
			part.set("detail", detail);
		}
	}
	part
}

// ---------------------------------------------------------------------------------------------------------------
// JS semantics the lane's modules share.

/// A number in a template literal (`${x}`): ECMAScript Number::toString.
pub fn num(x: f64) -> String {
	if x.is_nan() {
		"NaN".into()
	} else if x == f64::INFINITY {
		"Infinity".into()
	} else if x == f64::NEG_INFINITY {
		"-Infinity".into()
	} else {
		cc_doc::json::fmt_number(x)
	}
}

/// The key order of a JS object: integer index keys first, ascending, then the others as written.
fn is_index_key(key: &str) -> bool {
	!key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()) && (key == "0" || !key.starts_with('0')) && key.parse::<u64>().is_ok_and(|n| n < 4294967295)
}

/// `Object.keys(value)` in the JS's order.
pub fn js_keys(value: &Json) -> Vec<&str> {
	let Some(fields) = value.as_obj() else { return Vec::new() };
	let mut index: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).filter(|k| is_index_key(k)).collect();
	index.sort_by_key(|k| k.parse::<u64>().unwrap());
	index.extend(fields.iter().map(|(k, _)| k.as_str()).filter(|k| !is_index_key(k)));
	index
}

/// The value with every object's keys in the JS's order.
pub fn js_order(value: &Json) -> Json {
	match value {
		Json::Arr(items) => Json::Arr(items.iter().map(js_order).collect()),
		Json::Obj(_) => Json::Obj(js_keys(value).into_iter().map(|k| (k.to_string(), js_order(value.get(k).unwrap()))).collect()),
		other => other.clone(),
	}
}

/// `JSON.stringify(value)` as it reads in a template literal ("undefined" for undefined).
pub fn stringify(value: Option<&Json>) -> String {
	match value {
		None => "undefined".into(),
		Some(v) => js_order(v).to_json(),
	}
}

/// `String(value)`.
pub fn js_to_string(value: Option<&Json>) -> String {
	match value {
		None => "undefined".into(),
		Some(Json::Null) => "null".into(),
		Some(Json::Bool(b)) => b.to_string(),
		Some(Json::Num(n)) => num(*n),
		Some(Json::Str(s)) => s.clone(),
		Some(Json::Arr(items)) => items.iter().map(|v| if v.is_null() { String::new() } else { js_to_string(Some(v)) }).collect::<Vec<_>>().join(","),
		Some(Json::Obj(_)) => "[object Object]".into(),
	}
}

fn js_space(c: char) -> bool {
	matches!(c, '\u{9}' | '\u{a}' | '\u{b}' | '\u{c}' | '\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

/// `String.prototype.trim`.
pub fn js_trim(text: &str) -> &str {
	text.trim_matches(js_space)
}

/// `text.length` (UTF-16 code units).
pub fn js_len(text: &str) -> usize {
	text.encode_utf16().count()
}

/// `text.slice(0, n)` by UTF-16 code units.
pub fn js_slice(text: &str, n: usize) -> String {
	let units: Vec<u16> = text.encode_utf16().take(n).collect();
	String::from_utf16_lossy(&units)
}

/// `Math.round`: the nearest integer, a half going up; -0 for -0.5 <= x < 0.
pub fn js_round(x: f64) -> f64 {
	if !x.is_finite() || x == 0.0 {
		return x;
	}
	let down = libm::floor(x);
	let r = if x - down >= 0.5 { down + 1.0 } else { down };
	if r == 0.0 && x < 0.0 {
		-0.0
	} else {
		r
	}
}

/// `Math.sign`.
pub fn js_sign(x: f64) -> f64 {
	if x.is_nan() || x == 0.0 {
		x
	} else if x > 0.0 {
		1.0
	} else {
		-1.0
	}
}

/// `Math.min(a, b)`.
pub fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a == b {
		if a.is_sign_negative() {
			a
		} else {
			b
		}
	} else if a < b {
		a
	} else {
		b
	}
}

/// `Math.max(a, b)`.
pub fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a == b {
		if a.is_sign_negative() {
			b
		} else {
			a
		}
	} else if a > b {
		a
	} else {
		b
	}
}

/// `Math.min(...values)` (Infinity for none).
pub fn min_of(values: impl IntoIterator<Item = f64>) -> f64 {
	values.into_iter().fold(f64::INFINITY, js_min)
}

/// `Math.max(...values)` (-Infinity for none).
pub fn max_of(values: impl IntoIterator<Item = f64>) -> f64 {
	values.into_iter().fold(f64::NEG_INFINITY, js_max)
}

/// `Math.hypot(...v)` as the JS engine computes it: the terms scaled by the largest and summed with compensation.
pub fn hypot(v: &[f64]) -> f64 {
	let mut max = 0.0f64;
	let mut one_nan = false;
	for &x in v {
		let a = x.abs();
		if x.is_nan() {
			one_nan = true;
		} else if a > max {
			max = a;
		}
	}
	if max == f64::INFINITY {
		return f64::INFINITY;
	}
	if one_nan {
		return f64::NAN;
	}
	if max == 0.0 {
		return 0.0;
	}
	let (mut sum, mut compensation) = (0.0f64, 0.0f64);
	for &x in v {
		let n = x.abs() / max;
		let summand = n * n - compensation;
		let preliminary = sum + summand;
		compensation = (preliminary - sum) - summand;
		sum = preliminary;
	}
	libm::sqrt(sum) * max
}

/// `x % y` on numbers.
pub fn js_rem(x: f64, y: f64) -> f64 {
	libm::fmod(x, y)
}

/// `Number.prototype.toFixed(digits)` for |x| < 1e21: the exact decimal value rounded, a tie to the larger n.
pub fn to_fixed(x: f64, digits: usize) -> String {
	if x.is_nan() {
		return "NaN".into();
	}
	if x.abs() >= 1e21 || x.is_infinite() {
		return num(x);
	}
	let neg = x < 0.0;
	let exact = format!("{:.1100}", x.abs());
	let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
	let mut all: Vec<u8> = int.bytes().chain(frac.bytes().take(digits)).map(|b| b - b'0').collect();
	let rest = &frac[digits.min(frac.len())..];
	if rest.as_bytes().first().is_some_and(|d| *d >= b'5') {
		let mut i = all.len();
		loop {
			if i == 0 {
				all.insert(0, 1);
				break;
			}
			i -= 1;
			if all[i] == 9 {
				all[i] = 0;
			} else {
				all[i] += 1;
				break;
			}
		}
	}
	let n_int = all.len() - digits;
	let mut s = String::new();
	if neg {
		s.push('-');
	}
	for d in &all[..n_int] {
		s.push((b'0' + d) as char);
	}
	if digits > 0 {
		s.push('.');
		for d in &all[n_int..] {
			s.push((b'0' + d) as char);
		}
	}
	s
}

/// `Number(x.toFixed(digits))`.
pub fn round_fixed(x: f64, digits: usize) -> f64 {
	to_fixed(x, digits).parse::<f64>().unwrap_or(f64::NAN)
}

/// A JSON array of numbers.
pub fn nums(values: &[f64]) -> Json {
	Json::Arr(values.iter().map(|&x| Json::Num(x)).collect())
}

/// A JSON array of points.
pub fn points_json<const N: usize>(points: &[[f64; N]]) -> Json {
	Json::Arr(points.iter().map(|p| nums(p)).collect())
}

/// Numbers of a JSON array (NaN for anything else).
pub fn json_nums(value: Option<&Json>) -> Vec<f64> {
	value.and_then(Json::as_arr).unwrap_or(&[]).iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect()
}

/// A `[x, y, z]` field of a part.
pub fn vec3(value: Option<&Json>) -> [f64; 3] {
	let v = json_nums(value);
	[v.first().copied().unwrap_or(f64::NAN), v.get(1).copied().unwrap_or(f64::NAN), v.get(2).copied().unwrap_or(f64::NAN)]
}

/// A list of `[a, b]` points of a part.
pub fn points2(value: Option<&Json>) -> Vec<[f64; 2]> {
	value.and_then(Json::as_arr).unwrap_or(&[]).iter().map(|p| {
		let v = json_nums(Some(p));
		[v.first().copied().unwrap_or(f64::NAN), v.get(1).copied().unwrap_or(f64::NAN)]
	}).collect()
}

/// A list of `[x, y, z]` points of a part.
pub fn points3(value: Option<&Json>) -> Vec<[f64; 3]> {
	value.and_then(Json::as_arr).unwrap_or(&[]).iter().map(|p| vec3(Some(p))).collect()
}

/// `part.size`.
pub fn size_of(part: &Json) -> [f64; 3] {
	vec3(part.get("size"))
}

/// A number field (NaN when missing).
pub fn f(part: &Json, key: &str) -> f64 {
	part.get(key).and_then(Json::as_f64).unwrap_or(f64::NAN)
}

/// A truthy check of a field the way `if (part.key)` reads it.
pub fn truthy(value: Option<&Json>) -> bool {
	match value {
		None | Some(Json::Null) => false,
		Some(Json::Bool(b)) => *b,
		Some(Json::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Json::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn js_rules() {
		assert_eq!(tidy(0.00004), 0.0);
		assert_eq!(tidy(1.23456), 1.2346);
		assert_eq!(to_fixed(0.0625, 3), "0.063");
		assert_eq!(to_fixed(1.005, 2), "1.00");
		assert_eq!(js_round(-2.5), -2.0);
		assert_eq!(js_keys(&cc_doc::json::parse(r#"{"b":1,"2":0,"a":1,"1":0,"01":0}"#).unwrap()), vec!["1", "2", "b", "a", "01"]);
		assert_eq!(read_hex_color(Some(&Json::str(" #AbC")), "x").unwrap(), "#aabbcc");
	}
}
