//! Port of `src/motion3/spec-store.js` (59 lines). C7. Spec ids and the editor's spec store. specIdOf is final (W0).
//! The store is an LRU of SPEC_STORE_SIZE entries: put, get, keep_parts and parts all count as a use, and the least
//! recently used entry goes first. frames: "auto" is an intent the stored spec cannot carry: the spec a specId names
//! holds the resolved number; the pipeline marks such a spec and the store remembers the mark beside the entry, so get()
//! answers frames: "auto" again.
//!
//! The JS marks the spec object itself (a WeakSet); a JSON value has no identity, so the mark travels as a flag:
//! pipeline.rs answers `frames_auto` beside the spec and `put` takes it.
use super::edit_vals::with;
use cc_doc::json::Value;

pub const SPEC_STORE_SIZE: usize = 64;

/// Canonical JSON: object keys sorted at every level (arrays keep their order).
pub fn canonical(v: &Value) -> String {
	match v {
		Value::Arr(a) => format!("[{}]", a.iter().map(canonical).collect::<Vec<_>>().join(",")),
		Value::Obj(fields) => {
			let mut keys: Vec<&(String, Value)> = fields.iter().collect();
			// Array.prototype.sort: by UTF-16 code units
			keys.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
			format!("{{{}}}", keys.iter().map(|(k, x)| format!("{}:{}", Value::Str(k.clone()).to_json(), canonical(x))).collect::<Vec<_>>().join(","))
		}
		x => x.to_json(),
	}
}

/// `specIdOf(spec)`: "spec-" + the first 12 hex digits of the FNV-1a 64-bit hash of the spec's canonical JSON.
pub fn spec_id_of(spec: &Value) -> String {
	let mut h: u64 = 0xcbf29ce484222325;
	for byte in canonical(spec).bytes() {
		h = (h ^ byte as u64).wrapping_mul(0x100000001b3);
	}
	format!("spec-{}", &format!("{h:016x}")[..12])
}

#[derive(Clone, Debug, Default)]
struct Entry {
	spec: Option<Value>,
	frames_auto: bool,
	parts: Option<Value>,
}

/// `createSpecStore(max)`: the editor's store of compiled specs and their full output parts (C7).
pub struct SpecStore {
	entries: Vec<(String, Entry)>,
	size: usize,
}

impl SpecStore {
	pub fn new(max: usize) -> SpecStore {
		SpecStore { entries: Vec::new(), size: max.max(1) }
	}
	/// A re-inserted entry moves to the end; the first is the oldest.
	fn touch(&mut self, id: &str, entry: Entry) {
		self.entries.retain(|(k, _)| k != id);
		self.entries.push((id.to_string(), entry));
		while self.entries.len() > self.size {
			self.entries.remove(0);
		}
	}
	fn seen(&mut self, id: &str) -> Option<Entry> {
		let e = self.entries.iter().find(|(k, _)| k == id).map(|(_, e)| e.clone())?;
		self.touch(id, e.clone());
		Some(e)
	}
	/// `put(spec)` -> specId: remember a compiled spec (the most recent SPEC_STORE_SIZE); `frames_auto` is the
	/// pipeline's mark (markFramesAuto).
	pub fn put(&mut self, spec: &Value, frames_auto: bool) -> String {
		let id = spec_id_of(spec);
		let was = self.entries.iter().find(|(k, _)| *k == id).map(|(_, e)| e.clone()).unwrap_or_default();
		let auto = frames_auto || was.frames_auto;
		self.touch(&id, Entry { spec: Some(spec.clone()), frames_auto: auto, parts: was.parts });
		id
	}
	/// `get(specId)`: a copy of a remembered spec; frames: "auto" when it was resolved from "auto".
	pub fn get(&mut self, id: &str) -> Option<Value> {
		let e = self.seen(id)?;
		let spec = e.spec?;
		Some(if e.frames_auto { with(&spec, "frames", Value::str("auto")) } else { spec })
	}
	/// `keepParts(specId, parts)`: { groups, timeline, probes } in full, before fitOutput cuts them.
	pub fn keep_parts(&mut self, id: &str, parts: Value) {
		let was = self.entries.iter().find(|(k, _)| k == id).map(|(_, e)| e.clone()).unwrap_or_default();
		self.touch(id, Entry { parts: Some(parts), ..was });
	}
	/// `parts(specId)`: what motion.report pages and delta compares against.
	pub fn parts(&mut self, id: &str) -> Option<Value> {
		self.seen(id)?.parts
	}
	/// How many entries it holds.
	pub fn len(&self) -> usize {
		self.entries.len()
	}
	pub fn is_empty(&self) -> bool {
		self.entries.is_empty()
	}
}

impl Default for SpecStore {
	fn default() -> Self {
		SpecStore::new(SPEC_STORE_SIZE)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn ids_ignore_key_order() {
		let a = parse(r#"{"b":1,"a":[1,{"y":2,"x":"é"}]}"#).unwrap();
		let b = parse(r#"{"a":[1,{"x":"é","y":2}],"b":1}"#).unwrap();
		assert_eq!(canonical(&a), r#"{"a":[1,{"x":"é","y":2}],"b":1}"#);
		assert_eq!(spec_id_of(&a), spec_id_of(&b));
		assert!(spec_id_of(&a).starts_with("spec-") && spec_id_of(&a).len() == 17);
		// FNV-1a of "null": the empty-hash basis run over 4 bytes
		assert_eq!(spec_id_of(&Value::Null), "spec-5b9bc4ba5281");
		assert_eq!(spec_id_of(&a), "spec-bd565c88d933");
	}

	#[test]
	fn the_store_forgets_the_least_used() {
		let mut st = SpecStore::new(2);
		let s1 = parse(r#"{"frames":10}"#).unwrap();
		let s2 = parse(r#"{"frames":20}"#).unwrap();
		let s3 = parse(r#"{"frames":30}"#).unwrap();
		let i1 = st.put(&s1, true);
		let i2 = st.put(&s2, false);
		assert_eq!(st.get(&i1), Some(parse(r#"{"frames":"auto"}"#).unwrap()));
		st.put(&s3, false);
		assert!(st.get(&i2).is_none());
		assert!(st.get(&i1).is_some());
		st.keep_parts(&i1, parse(r#"{"groups":[]}"#).unwrap());
		assert_eq!(st.parts(&i1), Some(parse(r#"{"groups":[]}"#).unwrap()));
		assert_eq!(st.len(), 2);
	}
}
