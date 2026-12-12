//! Where a module check finds the JS original's records (map file, read only for lanes).
//!
//! `CC_PICTURE_CORPUS`: the corpus folder (`docs/<id>.json`, `plan.json`, `module-cases/<module>.jsonl`).
//! `CC_PICTURE_JS`: one JS run of `run-js.mjs` (`<doc>/<name>.scene.json`, `.png`, `blobs/`).
use crate::trace::{captures, Capture};
use cc_doc::json::{self, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Inputs {
	pub corpus: PathBuf,
	pub js: PathBuf,
}

/// One call of a JS module function and what it answered (`module-cases.mjs`).
#[derive(Debug, Clone)]
pub struct ModuleCase {
	pub fn_name: String,
	pub args: Value,
	/// None when the JS threw
	pub out: Option<Value>,
	pub threw: Option<String>,
}

impl Inputs {
	/// From the environment; None (the check is skipped) when either is unset.
	pub fn from_env() -> Option<Inputs> {
		Some(Inputs { corpus: std::env::var_os("CC_PICTURE_CORPUS")?.into(), js: std::env::var_os("CC_PICTURE_JS")?.into() })
	}
	/// `(doc, name)` of every capture of the JS run.
	pub fn captures(&self) -> Vec<(String, String)> {
		captures(&self.js)
	}
	pub fn capture(&self, doc: &str, name: &str) -> Result<Capture, String> {
		Capture::load(&self.js, doc, name)
	}
	pub fn module_cases(&self, module: &str) -> Result<Vec<ModuleCase>, String> {
		let p = self.corpus.join("module-cases").join(format!("{module}.jsonl"));
		let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
		text.lines()
			.filter(|l| !l.is_empty())
			.map(|l| {
				let v = json::parse(l).map_err(|e| e.message)?;
				Ok(ModuleCase {
					fn_name: v.get("fn").and_then(Value::as_str).unwrap_or("").into(),
					args: v.get("args").cloned().unwrap_or(Value::Null),
					out: v.get("out").cloned(),
					threw: v.get("threw").and_then(Value::as_str).map(String::from),
				})
			})
			.collect()
	}
	pub fn corpus(&self) -> &Path {
		&self.corpus
	}
}

/// A typed array as module-cases.mjs writes it (`{ array, b64 }`): its little-endian bytes.
pub fn typed_bytes(v: &Value) -> Option<(String, Vec<u8>)> {
	let kind = v.get("array")?.as_str()?.to_string();
	Some((kind, b64_decode(v.get("b64")?.as_str()?)?))
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
	let val = |c: u8| -> Option<u32> {
		Some(match c {
			b'A'..=b'Z' => (c - b'A') as u32,
			b'a'..=b'z' => (c - b'a' + 26) as u32,
			b'0'..=b'9' => (c - b'0' + 52) as u32,
			b'+' => 62,
			b'/' => 63,
			_ => return None,
		})
	};
	let bytes: Vec<u8> = s.bytes().filter(|&c| c != b'=' && !c.is_ascii_whitespace()).collect();
	let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
	for chunk in bytes.chunks(4) {
		let mut n = 0u32;
		for (i, &c) in chunk.iter().enumerate() {
			n |= val(c)? << (18 - 6 * i);
		}
		out.push((n >> 16) as u8);
		if chunk.len() > 2 {
			out.push((n >> 8) as u8);
		}
		if chunk.len() > 3 {
			out.push(n as u8);
		}
	}
	Some(out)
}
