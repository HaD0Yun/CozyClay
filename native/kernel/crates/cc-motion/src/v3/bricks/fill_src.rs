//! Port of src/motion3/bricks/fill-src.js: how a MotionBricks fill key is marked: src "fill#<key>.<gap>", two short
//! content hashes. <key> is the hash of the key's own set, so a fill key someone edited is the author's from then on;
//! <gap> is the hash of the authored keys at both ends of its gap, so a gap whose ends did not change keeps its fill.
//! A bare "fill" (older specs) counts as a fill key with no hashes.
use cc_doc::Value;

/// `isFillKey(k)`.
pub fn is_fill_key(k: &Value) -> bool {
	matches!(k.get("src").and_then(Value::as_str), Some(s) if s == "fill" || s.starts_with("fill#"))
}

/// `shortHash(value)`: FNV-1a over the UTF-16 units of the text (a string as it is, anything else as JSON), 8 hex
/// digits.
pub fn short_hash(value: &Value) -> String {
	let text = match value {
		Value::Str(s) => s.clone(),
		v => v.to_json(),
	};
	short_hash_text(&text)
}
pub fn short_hash_text(text: &str) -> String {
	let mut h: u32 = 0x811c9dc5;
	for unit in text.encode_utf16() {
		h = (h ^ unit as u32).wrapping_mul(0x01000193);
	}
	format!("{h:08x}")
}

/// `fillSrc(set, gap)`.
pub fn fill_src(set: &Value, gap: &str) -> String {
	format!("fill#{}.{}", short_hash(set), gap)
}

/// The two hashes of a fill key's src, when it has them.
fn parts(k: &Value) -> Option<(String, String)> {
	let s = k.get("src").and_then(Value::as_str)?;
	let rest = s.strip_prefix("fill#")?;
	let (a, b) = rest.split_once('.')?;
	let hex = |x: &str| x.len() == 8 && x.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c));
	(hex(a) && hex(b)).then(|| (a.to_string(), b.to_string()))
}

/// `editedFill(k)`: a fill key whose set is no longer the one the fill wrote.
pub fn edited_fill(k: &Value) -> bool {
	match parts(k) {
		Some((key, _)) => short_hash(k.get("set").unwrap_or(&Value::Null)) != key,
		None => false,
	}
}

/// `fillGapOf(k)`.
pub fn fill_gap_of(k: &Value) -> Option<String> {
	parts(k).map(|(_, g)| g)
}

/// A key without its src (a promoted fill key: `Object.fromEntries(Object.entries(k).filter(([f]) => f !== "src"))`).
pub fn without_src(k: &Value) -> Value {
	let mut k = k.clone();
	k.remove("src");
	k
}

/// The spec's keys with every edited fill key promoted to the author's: (keys, how many).
pub fn promote(keys: &[Value]) -> (Vec<Value>, usize) {
	let promoted = keys.iter().filter(|k| edited_fill(k)).count();
	(keys.iter().map(|k| if edited_fill(k) { without_src(k) } else { k.clone() }).collect(), promoted)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn hashes_and_marks_as_the_js_does() {
		// FNV-1a of "" is the offset basis; of "a" the published test vector
		assert_eq!(short_hash_text(""), "811c9dc5");
		assert_eq!(short_hash_text("a"), "e40c292c");
		let set = parse(r#"{"yaw":1.5,"root":[0,1,0]}"#).unwrap();
		let src = fill_src(&set, "0000abcd");
		let key = parse(&format!(r#"{{"f":3,"set":{},"src":"{src}"}}"#, set.to_json())).unwrap();
		assert!(is_fill_key(&key) && !edited_fill(&key));
		assert_eq!(fill_gap_of(&key).as_deref(), Some("0000abcd"));
		let edited = parse(&format!(r#"{{"f":3,"set":{{"yaw":2}},"src":"{src}"}}"#)).unwrap();
		assert!(edited_fill(&edited));
		assert_eq!(without_src(&edited).get("src"), None);
		assert!(is_fill_key(&parse(r#"{"src":"fill"}"#).unwrap()));
		assert!(!is_fill_key(&parse(r#"{"src":"filler"}"#).unwrap()));
		assert!(!edited_fill(&parse(r#"{"src":"fill#abc.pop"}"#).unwrap()));
	}
}
