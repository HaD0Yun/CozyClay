//! What the page sends the native stage, read from its JSON text (README.md "Native stage").
//!
//! `stage.calls` carries, in the page's order, every request the page made of its viewport module and every stored
//! file it handed to it; the twin session here takes the same items in the same order, so it holds the same state.
use cc_doc::json::{self, Value};

/// One item of `stage.calls`.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
	/// A request text as the page gave it to the module's `call` (`{ id, method, params }`).
	Call(String),
	/// A stored model file's bytes for asset `id` (`kind`: its MIME type), as `asset_model`.
	Model { id: String, kind: String, bytes: Vec<u8> },
	/// Decoded RGBA rows (top first) of picture `image` inside model `id`, or of picture asset `id` when `image` is
	/// negative, as `asset_texels`.
	Texels { id: String, image: i32, width: u32, height: u32, rgba: Vec<u8> },
	/// Asset `id` deleted, as `asset_forget`.
	Forget { id: String },
}

/// A page request `{ method, params }` of the stage: its method and params.
pub fn request(text: &str) -> Result<(String, Value), String> {
	let v = json::parse(text).map_err(|e| format!("the request is not JSON: {e:?}"))?;
	let method = v.get("method").and_then(Value::as_str).ok_or("the request names no method")?.to_string();
	Ok((method, v.get("params").cloned().unwrap_or(Value::Null)))
}

/// The items of `stage.calls` params `{ items: [...] }`; each item `{ call }` or `{ asset: { op, ... } }`.
pub fn items(params: &Value) -> Result<Vec<Item>, String> {
	let list = params.get("items").and_then(Value::as_arr).ok_or("stage.calls needs \"items\"")?;
	list.iter().enumerate().map(|(i, it)| item(it).map_err(|e| format!("item {i}: {e}"))).collect()
}

fn item(v: &Value) -> Result<Item, String> {
	if let Some(text) = v.get("call").and_then(Value::as_str) {
		return Ok(Item::Call(text.to_string()));
	}
	let a = v.get("asset").ok_or("an item is { call } or { asset }")?;
	let s = |k: &str| a.get(k).and_then(Value::as_str).map(str::to_string).ok_or(format!("the asset has no \"{k}\""));
	let n = |k: &str| a.get(k).and_then(Value::as_f64).filter(|n| n.is_finite()).ok_or(format!("the asset has no \"{k}\""));
	match s("op")?.as_str() {
		"model" => Ok(Item::Model { id: s("id")?, kind: s("kind")?, bytes: base64(&s("bytes")?)? }),
		"texels" => Ok(Item::Texels { id: s("id")?, image: n("image")? as i32, width: n("width")? as u32, height: n("height")? as u32, rgba: base64(&s("bytes")?)? }),
		"forget" => Ok(Item::Forget { id: s("id")? }),
		other => Err(format!("no asset op \"{other}\"")),
	}
}

/// A rectangle `[x, y, width, height]` in window pixels; `None` for null or a rectangle without area.
pub fn rect(v: Option<&Value>) -> Option<[f64; 4]> {
	let a = v?.as_arr()?;
	if a.len() != 4 {
		return None;
	}
	let mut r = [0.0; 4];
	for (k, x) in a.iter().enumerate() {
		r[k] = x.as_f64().filter(|n| n.is_finite())?;
	}
	(r[2] > 0.0 && r[3] > 0.0).then_some(r)
}

/// Standard base64 (RFC 4648, with or without padding) to bytes.
pub fn base64(text: &str) -> Result<Vec<u8>, String> {
	let mut out = Vec::with_capacity(text.len() / 4 * 3);
	let (mut acc, mut bits) = (0u32, 0u32);
	for c in text.bytes() {
		let v = match c {
			b'A'..=b'Z' => c - b'A',
			b'a'..=b'z' => c - b'a' + 26,
			b'0'..=b'9' => c - b'0' + 52,
			b'+' => 62,
			b'/' => 63,
			b'=' => break,
			_ => return Err(format!("not base64: byte {c}")),
		};
		acc = (acc << 6) | v as u32;
		bits += 6;
		if bits >= 8 {
			bits -= 8;
			out.push((acc >> bits) as u8);
			acc &= (1 << bits) - 1;
		}
	}
	Ok(out)
}

/// An answer value as the shell sends it back (JSON text).
pub fn answer(v: Value) -> String {
	v.to_json()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn base64_reads_padded_and_bare() {
		assert_eq!(base64("aGVsbG8=").unwrap(), b"hello");
		assert_eq!(base64("aGVsbG8").unwrap(), b"hello");
		assert_eq!(base64("").unwrap(), b"");
		assert_eq!(base64("AAEC/w==").unwrap(), vec![0, 1, 2, 255]);
		assert!(base64("a b").is_err());
	}

	#[test]
	fn items_keep_the_page_order() {
		let params = json::parse(r#"{"items":[{"call":"{\"id\":1,\"method\":\"view.state\"}"},{"asset":{"op":"forget","id":"a"}},{"asset":{"op":"texels","id":"p","image":-1,"width":1,"height":1,"bytes":"AQIDBA=="}}]}"#).unwrap();
		let got = items(&params).unwrap();
		assert_eq!(got[0], Item::Call("{\"id\":1,\"method\":\"view.state\"}".into()));
		assert_eq!(got[1], Item::Forget { id: "a".into() });
		assert_eq!(got[2], Item::Texels { id: "p".into(), image: -1, width: 1, height: 1, rgba: vec![1, 2, 3, 4] });
		assert!(items(&json::parse(r#"{"items":[{"asset":{"op":"paint"}}]}"#).unwrap()).is_err());
	}

	#[test]
	fn rect_needs_four_numbers_and_an_area() {
		assert_eq!(rect(Some(&json::parse("[1,2,3,4]").unwrap())), Some([1.0, 2.0, 3.0, 4.0]));
		assert_eq!(rect(Some(&json::parse("[1,2,0,4]").unwrap())), None);
		assert_eq!(rect(Some(&json::parse("[1,2,3]").unwrap())), None);
		assert_eq!(rect(Some(&Value::Null)), None);
		assert_eq!(rect(None), None);
	}

	#[test]
	fn request_reads_method_and_params() {
		let (m, p) = request(r#"{"id":3,"method":"stage.show","params":{"view":"main-1"}}"#).unwrap();
		assert_eq!(m, "stage.show");
		assert_eq!(p.get("view").and_then(Value::as_str), Some("main-1"));
		assert!(request("{}").is_err());
	}
}
