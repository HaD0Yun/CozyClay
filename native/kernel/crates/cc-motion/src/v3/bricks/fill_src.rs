//! src/motion3/bricks/fill-src.js: how a MotionBricks fill key is marked: src "fill#<key>.<gap>", two short content
//! hashes. <key> hashes the key's own set (an edited fill key no longer hashes to it), <gap> the authored keys at both
//! ends of its gap. A bare "fill" (older specs) counts as a fill key with no hashes.
use cc_doc::Value;

/// `typeof k?.src === "string" && /^fill(#|$)/.test(k.src)`.
pub fn is_fill_key(k: &Value) -> bool {
	match k.get("src").and_then(Value::as_str) {
		Some(src) => src == "fill" || src.starts_with("fill#"),
		None => false,
	}
}

/// FNV-1a over the UTF-16 code units of the text (a value: its JSON), 8 hex digits.
pub fn short_hash(value: &Value) -> String {
	let text = match value {
		Value::Str(s) => s.clone(),
		v => v.to_json(),
	};
	let mut h: u32 = 0x811c9dc5;
	for unit in text.encode_utf16() {
		h = (h ^ unit as u32).wrapping_mul(0x01000193);
	}
	format!("{h:08x}")
}

pub fn fill_src(set: &Value, gap: &str) -> String {
	format!("fill#{}.{gap}", short_hash(set))
}

/// /^fill#([0-9a-f]{8})\.([0-9a-f]{8})$/ on k.src.
fn parts(k: &Value) -> Option<(String, String)> {
	let src = k.get("src").and_then(Value::as_str)?;
	let rest = src.strip_prefix("fill#")?;
	let hex8 = |s: &str| s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
	let (key, gap) = rest.split_once('.')?;
	(hex8(key) && hex8(gap)).then(|| (key.to_string(), gap.to_string()))
}

/// A fill key whose set is no longer the one the fill wrote.
pub fn edited_fill(k: &Value) -> bool {
	match parts(k) {
		// short_hash(undefined): JSON.stringify(undefined) is undefined, whose loop reads no length: the JS throws there;
		// a key with a hashed src always has a set
		Some((key, _)) => short_hash(k.get("set").unwrap_or(&Value::Null)) != key,
		None => false,
	}
}

pub fn fill_gap_of(k: &Value) -> Option<String> {
	parts(k).map(|(_, gap)| gap)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn marks_as_the_js() {
		// node: shortHash("abc") === "1a47e90b"; shortHash({a:1}) === hash of '{"a":1}'
		assert_eq!(short_hash(&Value::str("abc")), "1a47e90b");
		let k = parse(r#"{"f":3,"src":"fill#00000000.12345678","set":{"a":1}}"#).unwrap();
		assert!(is_fill_key(&k));
		assert!(edited_fill(&k));
		assert_eq!(fill_gap_of(&k).as_deref(), Some("12345678"));
		assert!(!is_fill_key(&parse(r#"{"src":"filler"}"#).unwrap()));
		assert!(is_fill_key(&parse(r#"{"src":"fill"}"#).unwrap()));
	}
}
