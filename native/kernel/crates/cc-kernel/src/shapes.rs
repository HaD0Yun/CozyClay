//! The kernel's own answer to a recipe need of `prepare` (CONTRACT-HUMAN.md 3.2 and 13): what the host made with the
//! Studio's recipe functions in `bin/agent/human-kernel-tools.mjs` (`prepareRecipes`) and
//! `bin/agent/human-kernel-shapes.mjs` (`prepareSculpt`, `readRecipeText`, `refusedText`), made here with crate
//! cc-shape, the port of those functions. The JS is the specification: the same answer object, key for key, and the
//! same text byte for byte, with one change (native/kernel/PORT-told.md, lane told): a half of a UTF-16 pair, which a JS
//! string can hold and a Rust text cannot (a `\u` escape of one in the recipe text, a text cut inside a pair, a JSON
//! error quoting one), is written U+FFFD. A text the JS engine does not read as JSON is answered with the engine's own
//! words (json_words.rs).
//!
//! A text the JS engine reads as JSON that the kernel's JSON reader does not (none measured) is answered with the
//! kernel reader's own words. No need is left to the host.

use cc_doc::Value;
use cc_shape::recipe::{expand_sculpt_parts, sculpt_standing_box};
use cc_shape::recipe_partial::{normalize_sculpt_recipe_keeping, patch_sculpt_recipe_keeping};
use cc_shape::recipe_read::{js_to_string, num};
use cc_shape::report::sculpt_build_report;
use cc_shape::shape_examples::sculpt_refusal_example;


/// One need of `prepare` (`{ name, line, recipe }`): a whole recipe (`recipe.sculpt` is a text) as prepareSculpt
/// makes it, else the parts the script wrote as prepareRecipes makes them.
pub fn make(need: &Value) -> Value {
	let recipe = need.get("recipe").unwrap_or(&Value::Null);
	if matches!(recipe.get("sculpt"), Some(Value::Str(_))) {
		return prepare_sculpt(recipe);
	}
	let r = normalize_sculpt_recipe_keeping(recipe);
	if !truthy(r.get("ok")) {
		let others = others_of(&r);
		let tail = if others.is_empty() { String::new() } else { format!("{}{}", if truthy(r.get("allRefused")) { " Every part was refused; the others: " } else { " Also refused: " }, others) };
		return Value::obj(vec![("error", Value::str(format!("Recipe refused at {}{}", js_to_string(r.get("error")), tail)))]);
	}
	let kept = r.get("recipe").cloned().unwrap_or(Value::Null);
	let mut fields = vec![("recipe", kept.clone())];
	push_size(&mut fields, &sculpt_standing_box(&kept));
	let skipped = list(r.get("skipped"));
	if !skipped.is_empty() {
		fields.push(("skipped", skipped_rows(&skipped)));
	}
	Value::obj(fields)
}

/// prepareSculpt(need): `{ key, recipe, footprint, height, said, skipped? }` or `{ key, error }`.
fn prepare_sculpt(need: &Value) -> Value {
	let key = need.get("key").cloned();
	let with_key = |fields: Vec<(&'static str, Value)>| -> Value {
		let mut out = Vec::new();
		if let Some(k) = &key {
			out.push(("key", k.clone()));
		}
		out.extend(fields);
		Value::obj(out)
	};
	let text = need.get("sculpt").and_then(Value::as_str).unwrap_or("");
	let read = match read_recipe_text(text) {
		Ok(v) => v,
		Err(Unread::Words(error)) => return with_key(vec![("error", Value::str(format!("sculpt's recipe: {error}")))]),
	};
	let input = if let Value::Arr(_) = read { Value::obj(vec![("version", Value::num(1.0)), ("parts", read)]) } else { read };
	let mut r = normalize_sculpt_recipe_keeping(&input);
	if !truthy(r.get("ok")) {
		return with_key(vec![("error", Value::str(refused_text(&r, "part")))]);
	}
	let mut skipped = list(r.get("skipped"));
	let mut reads: Vec<Value> = list(r.get("read"));
	let mut changed: Option<Vec<Value>> = None;
	for edit in need.get("edits").and_then(Value::as_arr).unwrap_or(&[]) {
		let text = js_to_string(Some(edit));
		let value = match read_recipe_text(&text) {
			Ok(v) => v,
			Err(Unread::Words(error)) => return with_key(vec![("error", Value::str(format!("edits: {error}")))]),
			};
		let items = match &value {
			Value::Arr(items) if !items.is_empty() => items.clone(),
			_ => return with_key(vec![("error", Value::str("edits is a list of 1 to 48 edits [{ set: partId, ...fields } | { add: part } | { remove: partId }]"))]),
		};
		let p = patch_sculpt_recipe_keeping(r.get("recipe").unwrap_or(&Value::Null), &Value::Arr(items));
		if !truthy(p.get("ok")) {
			return with_key(vec![("error", Value::str(refused_text(&p, "edit")))]);
		}
		skipped = list(p.get("skipped"));
		reads.extend(list(p.get("read")));
		changed = Some(list(p.get("changed")));
		r = p;
	}
	let recipe = r.get("recipe").cloned().unwrap_or(Value::Null);
	let size = sculpt_standing_box(&recipe);
	let parts = expand_sculpt_parts(&recipe).len();
	let left = if skipped.is_empty() {
		String::new()
	} else {
		let names: Vec<String> = skipped.iter().take(6).map(|item| match item.get("id") {
			None | Some(Value::Null) => format!("#{}", match item.get("index") { None | Some(Value::Null) => "?".to_string(), v => js_to_string(v) }),
			v => js_to_string(v),
		}).collect();
		format!(" Left out {} {}: {}.", skipped.len(), if changed.is_some() { "edits" } else { "parts" }, names.join(", "))
	};
	let footprint = size.get("footprint");
	let (width, depth, height) = (js_to_string(footprint.and_then(|f| f.get("width"))), js_to_string(footprint.and_then(|f| f.get("depth"))), js_to_string(size.get("height")));
	let lead = match &changed {
		Some(c) => {
			let first: Vec<String> = c.iter().take(4).map(join_item).collect();
			format!("Patched {}{}", first.join(", "), if c.len() > 4 { format!(" +{}", num((c.len() - 4) as f64)) } else { String::new() })
		}
		None => "Sculpted".to_string(),
	};
	let head = format!("{lead}: {} parts, {width} \u{d7} {depth} m, {height} m tall.{left}", num(parts as f64));
	// `report(recipe, 239 - head.length)`: a room below zero gives what a room of 0 gives ("…": no text fits)
	let room = (239 - head.encode_utf16().count() as i64).max(0);
	let report = sculpt_build_report(&recipe, Some(room as usize));
	let read_line = if reads.is_empty() { String::new() } else { format!(" Read: {}", reads.iter().map(join_item).collect::<Vec<_>>().join("; ")) };
	let said = format!("{head} {report}{read_line}");
	let mut fields = vec![("recipe", recipe)];
	push_size(&mut fields, &size);
	fields.push(("said", Value::str(said)));
	if !skipped.is_empty() {
		fields.push(("skipped", skipped_rows(&skipped)));
	}
	with_key(fields)
}

/// refusedText(r, what, example): the head names one refusal, the rest follow (object-sculpt.js).
fn refused_text(r: &Value, what: &str) -> String {
	let others = others_of(r);
	let more = if others.is_empty() {
		String::new()
	} else {
		let whole = if truthy(r.get("allRefused")) { format!(" Every {what} was refused; the others: {others}") } else { format!(" Also refused: {others}") };
		utf16_slice(&whole, 900)
	};
	let example = sculpt_refusal_example(match r.get("example") {
		Some(Value::Str(s)) => Some(s.as_str()),
		_ => None,
	});
	format!("Recipe refused at {}{}{}", js_to_string(r.get("error")), example, more)
}

/// `(r.skipped ?? []).filter(item => item.error !== r.error).slice(0, 6).map(item => item.error).join(" | ")`.
fn others_of(r: &Value) -> String {
	let error = r.get("error");
	list(r.get("skipped")).iter().filter(|item| item.get("error") != error).take(6).map(|item| join_item_opt(item.get("error"))).collect::<Vec<_>>().join(" | ")
}

/// `skipped.map(item => ({ id: item.id ?? null, error: item.error }))` (an absent error is no key in the JSON).
fn skipped_rows(skipped: &[Value]) -> Value {
	Value::Arr(
		skipped
			.iter()
			.map(|item| {
				let mut row = vec![("id", item.get("id").cloned().unwrap_or(Value::Null))];
				if let Some(e) = item.get("error") {
					row.push(("error", e.clone()));
				}
				Value::obj(row)
			})
			.collect(),
	)
}

fn push_size(fields: &mut Vec<(&'static str, Value)>, size: &Value) {
	if let Value::Obj(items) = size {
		for (k, v) in items {
			match k.as_str() {
				"footprint" => fields.push(("footprint", v.clone())),
				"height" => fields.push(("height", v.clone())),
				_ => {}
			}
		}
	}
}

fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

fn list(v: Option<&Value>) -> Vec<Value> {
	v.and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default()
}

/// An item as `Array.prototype.join` writes it: null and undefined as nothing.
fn join_item(v: &Value) -> String {
	join_item_opt(Some(v))
}
fn join_item_opt(v: Option<&Value>) -> String {
	match v {
		None | Some(Value::Null) => String::new(),
		v => js_to_string(v),
	}
}

/// `text.slice(0, n)` in UTF-16 units; a cut inside a pair leaves half a character in the JS, U+FFFD here.
fn utf16_slice(text: &str, n: usize) -> String {
	let mut units = 0;
	for (at, c) in text.char_indices() {
		let w = c.len_utf16();
		if units + w > n {
			return if units == n { text[..at].to_string() } else { format!("{}\u{FFFD}", &text[..at]) };
		}
		units += w;
	}
	text.to_string()
}

/// JavaScript's `\s`.
fn js_space(c: char) -> bool {
	matches!(c, '\u{9}' | '\u{a}' | '\u{b}' | '\u{c}' | '\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}
fn word_start(c: char) -> bool {
	c.is_ascii_alphabetic() || c == '_' || c == '$'
}
fn word_char(c: char) -> bool {
	c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// Why a recipe text was not read: the words the answer quotes.
enum Unread {
	Words(String),
}

/// JSON.parse(text) as the JS engine reads it: its verdict and words (json_words.rs), the value from the kernel's
/// reader (a lone half of a UTF-16 pair read as U+FFFD; a key given twice holds its last value at its first place).
fn js_parse(text: &str) -> Result<Value, String> {
	crate::json_words::js_json_check(text)?;
	cc_doc::json::parse(&crate::json_words::lone_halves_replaced(text)).map(last_key_wins).map_err(|e| format!("the kernel does not read it as JSON: {}", e.message))
}
fn last_key_wins(v: Value) -> Value {
	match v {
		Value::Arr(items) => Value::Arr(items.into_iter().map(last_key_wins).collect()),
		Value::Obj(fields) => {
			let mut out: Vec<(String, Value)> = Vec::with_capacity(fields.len());
			for (k, x) in fields {
				let x = last_key_wins(x);
				match out.iter_mut().find(|(o, _)| *o == k) {
					Some(e) => e.1 = x,
					None => out.push((k, x)),
				}
			}
			Value::Obj(out)
		}
		v => v,
	}
}

/// readRecipeText(text): JSON, or the same written as a JavaScript object literal (names without quotes, a comma
/// before a closing bracket). A text that is still not JSON is answered with the JS engine's words on the text as given.
fn read_recipe_text(text: &str) -> Result<Value, Unread> {
	let first = match js_parse(text) {
		Ok(v) => return Ok(v),
		Err(words) => words,
	};
	let t: Vec<char> = text.chars().collect();
	let mut out = String::new();
	let mut i = 0;
	while i < t.len() {
		let c = t[i];
		if c == '"' || c == '\'' {
			let mut j = i + 1;
			let mut body = String::new();
			while j < t.len() && t[j] != c {
				if t[j] == '\\' {
					body.push('\\');
					if let Some(n) = t.get(j + 1) {
						body.push(*n);
					}
					j += 2;
					continue;
				}
				body.push(t[j]);
				j += 1;
			}
			if j >= t.len() {
				return Err(Unread::Words(format!("a text in it is not closed ({first})")));
			}
			if c == '"' {
				out.push('"');
				out.push_str(&body);
				out.push('"');
			} else {
				out.push_str(&Value::Str(body.replace("\\'", "'")).to_json());
			}
			i = j + 1;
			continue;
		}
		if word_start(c) {
			let mut e = i + 1;
			while e < t.len() && word_char(t[e]) {
				e += 1;
			}
			let name: String = t[i..e].iter().collect();
			let mut k = e;
			while k < t.len() && js_space(t[k]) {
				k += 1;
			}
			if !["true", "false", "null"].contains(&name.as_str()) && t.get(k) == Some(&':') {
				out.push_str(&Value::Str(name).to_json());
				i = e;
				continue;
			}
		}
		if c == ',' {
			let mut k = i + 1;
			while k < t.len() && js_space(t[k]) {
				k += 1;
			}
			if matches!(t.get(k), Some('}') | Some(']')) {
				i = k;
				continue;
			}
		}
		out.push(c);
		i += 1;
	}
	js_parse(&out).map_err(|_| Unread::Words(format!("it is not JSON ({first})")))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn literal_text_reads_as_json() {
		let v = read_recipe_text("{parts: [{id: 'a', shape: \"box\",},],}").ok().unwrap();
		assert_eq!(v.to_json(), r#"{"parts":[{"id":"a","shape":"box"}]}"#);
		assert!(matches!(read_recipe_text("{parts: ["), Err(Unread::Words(w)) if w == "it is not JSON (Expected property name or '}' in JSON at position 1 (line 1 column 2))"));
		assert!(matches!(read_recipe_text("{a: 'open"), Err(Unread::Words(w)) if w.starts_with("a text in it is not closed (")));
	}

	#[test]
	fn utf16_cut() {
		assert_eq!(utf16_slice("ab", 1), "a");
		assert_eq!(utf16_slice("a\u{1F600}", 2), "a\u{FFFD}");
		assert_eq!(utf16_slice("a\u{1F600}", 3), "a\u{1F600}");
	}
}
