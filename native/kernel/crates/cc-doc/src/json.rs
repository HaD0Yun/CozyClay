//! Loss-free JSON: a value keeps every field and the order its fields were written in, and a number is written
//! the way a JavaScript engine writes it, so a document that went through the kernel reads back as the same value
//! in the Studio. No hash maps: the same input gives the same bytes on every machine.

use crate::error::{ErrorCode, KernelError, KernelResult};
use std::collections::BTreeMap;

/// A JSON value. An object is a list of (key, value) in written order.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
	Null,
	Bool(bool),
	Num(f64),
	Str(String),
	Arr(Vec<Value>),
	Obj(Vec<(String, Value)>),
}

/// Nesting deeper than this is refused (a project document is under 20 levels deep).
const MAX_DEPTH: usize = 256;

impl Value {
	pub fn str(text: impl Into<String>) -> Value {
		Value::Str(text.into())
	}
	pub fn num(n: f64) -> Value {
		Value::Num(n)
	}
	/// An object from (key, value) pairs, in the order given.
	pub fn obj<K: Into<String>>(fields: Vec<(K, Value)>) -> Value {
		Value::Obj(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
	}
	pub fn is_null(&self) -> bool {
		matches!(self, Value::Null)
	}
	pub fn as_f64(&self) -> Option<f64> {
		match self {
			Value::Num(n) => Some(*n),
			_ => None,
		}
	}
	/// A number that is finite (what JS `Number.isFinite` accepts).
	pub fn as_finite(&self) -> Option<f64> {
		self.as_f64().filter(|n| n.is_finite())
	}
	pub fn as_str(&self) -> Option<&str> {
		match self {
			Value::Str(s) => Some(s),
			_ => None,
		}
	}
	pub fn as_bool(&self) -> Option<bool> {
		match self {
			Value::Bool(b) => Some(*b),
			_ => None,
		}
	}
	pub fn as_arr(&self) -> Option<&[Value]> {
		match self {
			Value::Arr(items) => Some(items),
			_ => None,
		}
	}
	pub fn as_arr_mut(&mut self) -> Option<&mut Vec<Value>> {
		match self {
			Value::Arr(items) => Some(items),
			_ => None,
		}
	}
	pub fn as_obj(&self) -> Option<&[(String, Value)]> {
		match self {
			Value::Obj(fields) => Some(fields),
			_ => None,
		}
	}
	/// A field of an object; `None` for a missing field or a value that is no object.
	pub fn get(&self, key: &str) -> Option<&Value> {
		self.as_obj()?.iter().find(|(k, _)| k == key).map(|(_, v)| v)
	}
	pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
		match self {
			Value::Obj(fields) => fields.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
			_ => None,
		}
	}
	/// Follow object fields: `v.path(&["scenes", "activeSceneId"])`.
	pub fn path(&self, keys: &[&str]) -> Option<&Value> {
		keys.iter().try_fold(self, |at, key| at.get(key))
	}
	/// Set a field: an existing one keeps its place, a new one goes last. No effect on a value that is no object.
	pub fn set(&mut self, key: &str, value: Value) {
		if let Value::Obj(fields) = self {
			match fields.iter_mut().find(|(k, _)| k == key) {
				Some(slot) => slot.1 = value,
				None => fields.push((key.to_string(), value)),
			}
		}
	}
	/// Remove a field and return it.
	pub fn remove(&mut self, key: &str) -> Option<Value> {
		match self {
			Value::Obj(fields) => {
				let at = fields.iter().position(|(k, _)| k == key)?;
				Some(fields.remove(at).1)
			}
			_ => None,
		}
	}
	/// Compact text, the bytes `JSON.stringify(value)` gives.
	pub fn to_json(&self) -> String {
		let mut out = String::new();
		write_value(&mut out, self, None, 0);
		out
	}
	/// Indented text, the bytes `JSON.stringify(value, null, indent)` gives (a project file uses 2).
	pub fn to_json_pretty(&self, indent: usize) -> String {
		let mut out = String::new();
		write_value(&mut out, self, Some(indent), 0);
		out
	}
}

/// Parse JSON text. A duplicate key keeps its first place and takes its last value, as a JS engine does.
/// Refused: text that is not JSON, nesting past 256 levels, and a `\u` escape that is half of a surrogate pair
/// (a Rust string cannot hold it; no Studio document has one).
pub fn parse(text: &str) -> KernelResult<Value> {
	let mut p = Parser { text, at: 0 };
	p.space();
	let value = p.value(0)?;
	p.space();
	if p.at != p.text.len() {
		return Err(p.fail("text after the end of the JSON value"));
	}
	Ok(value)
}

/// Keep the wire order in the vector. Most objects have very few keys, but
/// scanning every earlier key for each entry of a wide record is quadratic.
#[derive(Default)]
struct ObjectFields {
	fields: Vec<(String, Value)>,
	positions: BTreeMap<String, usize>,
}

impl ObjectFields {
	fn insert(&mut self, key: String, value: Value) {
		const LINEAR_LIMIT: usize = 32;
		let end = self.fields.len();
		let i = if end < LINEAR_LIMIT {
			self.fields.iter().position(|(k, _)| k == &key).unwrap_or(end)
		} else {
			if self.positions.is_empty() {
				self.positions.extend(self.fields.iter().enumerate().map(|(i, (k, _))| (k.clone(), i)));
			}
			*self.positions.entry(key.clone()).or_insert(end)
		};
		if i == end {
			self.fields.push((key, value));
		} else {
			self.fields[i].1 = value;
		}
	}
}

// Input and output have the same three boundaries: quote, backslash and
// control bytes. Copy the runs between them as UTF-8 slices, even when a
// motion's encoded track fills hundreds of kilobytes.
fn plain_len(bytes: &[u8]) -> usize {
	const QUOTES: u64 = u64::from_le_bytes([b'"'; 8]);
	const SLASHES: u64 = u64::from_le_bytes([b'\\'; 8]);
	const HIGH: u64 = u64::from_le_bytes([0x80; 8]);
	// Subtraction sets a high bit for a byte below the threshold. Ignore
	// lanes already high, and resolve the first hit (including any borrow
	// into a following lane) with the scalar scan below.
	let below = |word: u64, limit: u8| word.wrapping_sub(u64::from_le_bytes([limit; 8])) & !word & HIGH;
	let mut at = 0;
	while let Some(chunk) = bytes[at..].first_chunk::<8>() {
		let word = u64::from_le_bytes(*chunk);
		// XOR turns a matching quote or slash into a zero byte.
		let special = below(word, 0x20) | below(word ^ QUOTES, 1) | below(word ^ SLASHES, 1);
		if special != 0 {
			break;
		}
		at += 8;
	}
	while let Some(&b) = bytes.get(at) {
		if matches!(b, 0..=31 | b'"' | b'\\') {
			break;
		}
		at += 1;
	}
	at
}

struct Parser<'a> {
	text: &'a str,
	at: usize,
}

impl Parser<'_> {
	fn fail(&self, what: &str) -> KernelError {
		KernelError::new(ErrorCode::InvalidDocument, format!("not JSON at byte {}: {}", self.at, what))
	}
	fn peek(&self) -> Option<u8> {
		self.text.as_bytes().get(self.at).copied()
	}
	fn space(&mut self) {
		while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
			self.at += 1;
		}
	}
	fn word(&mut self, word: &str, value: Value) -> KernelResult<Value> {
		if self.text.as_bytes()[self.at..].starts_with(word.as_bytes()) {
			self.at += word.len();
			Ok(value)
		} else {
			Err(self.fail("unknown word"))
		}
	}
	fn value(&mut self, depth: usize) -> KernelResult<Value> {
		if depth > MAX_DEPTH {
			return Err(self.fail("nested too deep"));
		}
		match self.peek() {
			None => Err(self.fail("the text ends early")),
			Some(b'n') => self.word("null", Value::Null),
			Some(b't') => self.word("true", Value::Bool(true)),
			Some(b'f') => self.word("false", Value::Bool(false)),
			Some(b'"') => Ok(Value::Str(self.string()?)),
			Some(b'[') => {
				self.at += 1;
				let mut items = Vec::new();
				self.space();
				if self.peek() == Some(b']') {
					self.at += 1;
					return Ok(Value::Arr(items));
				}
				loop {
					self.space();
					items.push(self.value(depth + 1)?);
					self.space();
					match self.peek() {
						Some(b',') => self.at += 1,
						Some(b']') => {
							self.at += 1;
							return Ok(Value::Arr(items));
						}
						_ => return Err(self.fail("expected , or ]")),
					}
				}
			}
			Some(b'{') => {
				self.at += 1;
				let mut object = ObjectFields::default();
				self.space();
				if self.peek() == Some(b'}') {
					self.at += 1;
					return Ok(Value::Obj(object.fields));
				}
				loop {
					self.space();
					if self.peek() != Some(b'"') {
						return Err(self.fail("expected a key"));
					}
					let key = self.string()?;
					self.space();
					if self.peek() != Some(b':') {
						return Err(self.fail("expected :"));
					}
					self.at += 1;
					self.space();
					let value = self.value(depth + 1)?;
					object.insert(key, value);
					self.space();
					match self.peek() {
						Some(b',') => self.at += 1,
						Some(b'}') => {
							self.at += 1;
							return Ok(Value::Obj(object.fields));
						}
						_ => return Err(self.fail("expected , or }")),
					}
				}
			}
			Some(b'-' | b'0'..=b'9') => self.number(),
			Some(_) => Err(self.fail("unexpected character")),
		}
	}
	fn number(&mut self) -> KernelResult<Value> {
		let start = self.at;
		if self.peek() == Some(b'-') {
			self.at += 1;
		}
		match self.peek() {
			Some(b'0') => self.at += 1,
			Some(b'1'..=b'9') => {
				while matches!(self.peek(), Some(b'0'..=b'9')) {
					self.at += 1;
				}
			}
			_ => return Err(self.fail("a number needs a digit")),
		}
		if self.peek() == Some(b'.') {
			self.at += 1;
			if !matches!(self.peek(), Some(b'0'..=b'9')) {
				return Err(self.fail("a digit must follow the decimal point"));
			}
			while matches!(self.peek(), Some(b'0'..=b'9')) {
				self.at += 1;
			}
		}
		if matches!(self.peek(), Some(b'e' | b'E')) {
			self.at += 1;
			if matches!(self.peek(), Some(b'+' | b'-')) {
				self.at += 1;
			}
			if !matches!(self.peek(), Some(b'0'..=b'9')) {
				return Err(self.fail("a digit must follow the exponent"));
			}
			while matches!(self.peek(), Some(b'0'..=b'9')) {
				self.at += 1;
			}
		}
		// The slice is ASCII by construction; Rust's parser rounds to the nearest double, as a JS engine does.
		let text = &self.text[start..self.at];
		text.parse::<f64>().map(Value::Num).map_err(|_| self.fail("bad number"))
	}
	fn hex4(&mut self) -> KernelResult<u32> {
		let mut code = 0u32;
		for _ in 0..4 {
			let digit = match self.peek() {
				Some(c @ b'0'..=b'9') => (c - b'0') as u32,
				Some(c @ b'a'..=b'f') => (c - b'a') as u32 + 10,
				Some(c @ b'A'..=b'F') => (c - b'A') as u32 + 10,
				_ => return Err(self.fail("a \\u escape needs four hex digits")),
			};
			code = code * 16 + digit;
			self.at += 1;
		}
		Ok(code)
	}
	fn string(&mut self) -> KernelResult<String> {
		self.at += 1; // the opening quote
		let mut out = String::new();
		loop {
			let start = self.at;
			self.at += plain_len(&self.text.as_bytes()[start..]);
			out.push_str(&self.text[start..self.at]);
			let c = match self.peek() {
				None => return Err(self.fail("a string is not closed")),
				Some(c) => c,
			};
			self.at += 1;
			match c {
				b'"' => return Ok(out),
				b'\\' => {
					let e = self.peek().ok_or_else(|| self.fail("a string is not closed"))?;
					self.at += 1;
					let ch = match e {
						b'"' => '"',
						b'\\' => '\\',
						b'/' => '/',
						b'b' => '\u{08}',
						b'f' => '\u{0c}',
						b'n' => '\n',
						b'r' => '\r',
						b't' => '\t',
						b'u' => {
							let first = self.hex4()?;
							let code = if (0xD800..0xDC00).contains(&first) {
								if self.text.as_bytes()[self.at..].starts_with(b"\\u") {
									self.at += 2;
									let second = self.hex4()?;
									if !(0xDC00..0xE000).contains(&second) {
										return Err(self.fail("half of a surrogate pair"));
									}
									0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
								} else {
									return Err(self.fail("half of a surrogate pair"));
								}
							} else {
								first
							};
							char::from_u32(code).ok_or_else(|| self.fail("half of a surrogate pair"))?
						}
						_ => return Err(self.fail("unknown escape")),
					};
					out.push(ch);
				}
				_ => return Err(self.fail("a control character inside a string")),
			}
		}
	}
}

fn write_value(out: &mut String, value: &Value, indent: Option<usize>, level: usize) {
	match value {
		Value::Null => out.push_str("null"),
		Value::Bool(true) => out.push_str("true"),
		Value::Bool(false) => out.push_str("false"),
		Value::Num(n) => out.push_str(&fmt_number(*n)),
		Value::Str(s) => write_string(out, s),
		Value::Arr(items) => {
			if items.is_empty() {
				out.push_str("[]");
				return;
			}
			out.push('[');
			for (i, item) in items.iter().enumerate() {
				if i > 0 {
					out.push(',');
				}
				line(out, indent, level + 1);
				write_value(out, item, indent, level + 1);
			}
			line(out, indent, level);
			out.push(']');
		}
		Value::Obj(fields) => {
			if fields.is_empty() {
				out.push_str("{}");
				return;
			}
			out.push('{');
			for (i, (key, item)) in fields.iter().enumerate() {
				if i > 0 {
					out.push(',');
				}
				line(out, indent, level + 1);
				write_string(out, key);
				out.push(':');
				if indent.is_some() {
					out.push(' ');
				}
				write_value(out, item, indent, level + 1);
			}
			line(out, indent, level);
			out.push('}');
		}
	}
}

fn line(out: &mut String, indent: Option<usize>, level: usize) {
	if let Some(width) = indent {
		out.push('\n');
		for _ in 0..width * level {
			out.push(' ');
		}
	}
}

fn write_string(out: &mut String, mut text: &str) {
	out.push('"');
	while !text.is_empty() {
		let (plain, rest) = text.split_at(plain_len(text.as_bytes()));
		out.push_str(plain);
		let Some(&c) = rest.as_bytes().first() else { break };
		match c {
			b'"' => out.push_str("\\\""),
			b'\\' => out.push_str("\\\\"),
			b'\n' => out.push_str("\\n"),
			b'\r' => out.push_str("\\r"),
			b'\t' => out.push_str("\\t"),
			8 => out.push_str("\\b"),
			12 => out.push_str("\\f"),
			c => out.push_str(&format!("\\u{c:04x}")),
		}
		text = &rest[1..];
	}
	out.push('"');
}

/// A number as a JS engine writes it (ECMAScript Number::toString, radix 10): the shortest digits that read back
/// as the same double, plain notation from 1e-6 up to 1e21, exponent notation outside, `-0` as `0`. A value that
/// is not finite is written `null`, as `JSON.stringify` does; the kernel never stores one.
pub fn fmt_number(x: f64) -> String {
	if !x.is_finite() {
		return "null".to_string();
	}
	if x == 0.0 {
		return "0".to_string();
	}
	// Rust's `{:e}` gives the shortest round-trip digits: "d.ddde-7" or "de21".
	let text = format!("{:e}", x.abs());
	let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
	let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
	let n: i32 = exponent.parse::<i32>().unwrap_or(0) + 1; // the value is 0.digits x 10^n
	let k = digits.len() as i32;
	let mut out = String::new();
	if x < 0.0 {
		out.push('-');
	}
	if k <= n && n <= 21 {
		out.push_str(&digits);
		for _ in 0..(n - k) {
			out.push('0');
		}
	} else if 0 < n && n <= 21 {
		out.push_str(&digits[..n as usize]);
		out.push('.');
		out.push_str(&digits[n as usize..]);
	} else if -6 < n && n <= 0 {
		out.push_str("0.");
		for _ in 0..(-n) {
			out.push('0');
		}
		out.push_str(&digits);
	} else {
		out.push_str(&digits[..1]);
		if k > 1 {
			out.push('.');
			out.push_str(&digits[1..]);
		}
		out.push('e');
		out.push(if n - 1 < 0 { '-' } else { '+' });
		out.push_str(&(n - 1).abs().to_string());
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn numbers_are_written_as_javascript_writes_them() {
		// The right column is `String(x)` in a JS engine.
		for (x, text) in [
			(0.0, "0"),
			(-0.0, "0"),
			(1.0, "1"),
			(-2.5, "-2.5"),
			(0.1, "0.1"),
			(0.1 + 0.2, "0.30000000000000004"),
			(100.0, "100"),
			(1e21, "1e+21"),
			(123456789012345680000.0, "123456789012345680000"),
			(1e-6, "0.000001"),
			(1e-7, "1e-7"),
			(1.5e-7, "1.5e-7"),
			(1.2345e25, "1.2345e+25"),
			(5e-324, "5e-324"),
			(1.7976931348623157e308, "1.7976931348623157e+308"),
			(0.022500000000000003, "0.022500000000000003"),
			(1757000000000.0, "1757000000000"),
		] {
			assert_eq!(fmt_number(x), text);
		}
		assert_eq!(fmt_number(f64::NAN), "null");
	}

	#[test]
	fn a_value_keeps_its_fields_and_their_order() {
		let text = r#"{"b":1,"a":[true,null,"x\n\"y\"\u00e9\ud83d\ude00"],"c":{"z":-0.5,"y":{}},"d":[]}"#;
		let value = parse(text).unwrap();
		assert_eq!(value.to_json(), "{\"b\":1,\"a\":[true,null,\"x\\n\\\"y\\\"\u{e9}\u{1f600}\"],\"c\":{\"z\":-0.5,\"y\":{}},\"d\":[]}");
		assert_eq!(parse(&value.to_json()).unwrap(), value);
		assert_eq!(value.to_json_pretty(2), "{\n  \"b\": 1,\n  \"a\": [\n    true,\n    null,\n    \"x\\n\\\"y\\\"\u{e9}\u{1f600}\"\n  ],\n  \"c\": {\n    \"z\": -0.5,\n    \"y\": {}\n  },\n  \"d\": []\n}");
	}

	#[test]
	fn a_duplicate_key_keeps_its_first_place_and_last_value() {
		assert_eq!(parse(r#"{"a":1,"b":2,"a":3}"#).unwrap().to_json(), r#"{"a":3,"b":2}"#);
	}

	#[test]
	fn a_wide_object_keeps_order_and_replaces_early_and_late_keys() {
		let body = (0..1024).map(|i| format!(r#""k{i}":{i}"#)).collect::<Vec<_>>().join(",");
		let text = format!(r#"{{"k0":-1,{body},"\u006b0":2,"k1023":{{"a":0,"a":1}}}}"#);
		let expected = body.replacen(r#""k0":0"#, r#""k0":2"#, 1).replace(r#""k1023":1023"#, r#""k1023":{"a":1}"#);
		assert_eq!(parse(&text).unwrap().to_json(), format!("{{{expected}}}"));
	}

	#[test]
	fn string_runs_stop_at_each_escape_in_every_word_position() {
		for offset in 0..24 {
			for byte in 0..=255 {
				let mut input = [b'a'; 32];
				input[offset] = byte;
				input[25] = b'"';
				let expected = input.iter().position(|&b| b < 32 || b == b'"' || b == b'\\').unwrap();
				assert_eq!(plain_len(&input), expected, "{offset} {byte}");
			}
		}
	}

	#[test]
	fn long_utf8_runs_keep_their_bytes_through_escapes() {
		let plain = "영상/é𠀀+ABCD".repeat(20_000);
		let value = Value::str(format!("{plain}\"\\\n\r\t\u{08}\u{0c}\0\u{1f}{plain}"));
		let wire = format!("\"{plain}\\\"\\\\\\n\\r\\t\\b\\f\\u0000\\u001f{plain}\"");
		assert_eq!(value.to_json(), wire);
		assert_eq!(parse(&wire).unwrap(), value);
		assert_eq!(parse(&format!("\"{plain}\\ud840\\udc00{plain}\"")).unwrap(), Value::str(format!("{plain}𠀀{plain}")));
		for tail in ["", "\\", "\u{1f}\"", "\\ud840\"", "\\u001x", "\\é"] {
			assert_eq!(parse(&format!("\"{plain}{tail}")).unwrap_err().code, ErrorCode::InvalidDocument);
		}
	}

	#[test]
	fn bad_text_is_an_error_value() {
		for text in ["", "{", "[1,]", "{\"a\":}", "01", "1.", "\"\\ud800\"", "nul", "1 2", "\"a\nb\""] {
			assert_eq!(parse(text).unwrap_err().code, ErrorCode::InvalidDocument, "{text:?}");
		}
	}

	#[test]
	fn set_and_remove_keep_order() {
		let mut value = parse(r#"{"a":1,"b":2}"#).unwrap();
		value.set("a", Value::num(5.0));
		value.set("c", Value::str("x"));
		assert_eq!(value.to_json(), r#"{"a":5,"b":2,"c":"x"}"#);
		assert_eq!(value.remove("b"), Some(Value::num(2.0)));
		assert_eq!(value.to_json(), r#"{"a":5,"c":"x"}"#);
	}
}
