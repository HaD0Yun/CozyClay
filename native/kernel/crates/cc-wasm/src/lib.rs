//! cc-wasm: the kernel as a WASM module for the Studio page (CONTRACT.md, "WASM module"). UI lane.
//!
//! The compact build has no imports. Studio supplies a motion clock and uses wasm-bindgen to remove
//! unused bindings. Both expose three C functions over JSON strings:
//!
//!   cc_alloc(len) -> ptr          room for a request of `len` bytes in the module's memory
//!   cc_free(ptr, len)             give that room back
//!   cc_handle(ptr, len) -> ptr    answer the UTF-8 request at ptr; the result points at 4 bytes (the response
//!                                 length, little-endian) followed by the UTF-8 response. It stays valid until the
//!                                 next cc_handle call; the page copies it out.
//!
//! Every request of the Session API goes to `cc_kernel::Kernel::handle` unchanged, so the page and the native
//! binary answer alike (tools/same-surfaces.mjs). Two things are the page's own, and only the page calls them:
//!
//! - A session the page keeps the journal of: `open` or `new` with `"pageJournal": true` and the lines the page kept
//!   (`"lines": [...]`, empty for a new history). The session continues those lines (CONTRACT.md 12) and appends to
//!   a journal in memory; `journal {}` hands the page the lines written since its last call, so the page stores them
//!   where it keeps its scenes and gives them back after a reload. Every other method on such a session is the same
//!   `Session::call` the kernel makes.
//! - `page.measure`: a measurement of a document the page sends with the request (its records as they are now,
//!   also inside an edit it has not committed yet): `{ "document", "ask": "rest", posture, x, z, heading, scale }`
//!   answers `{ y, on }` (cc_measure::rest_height), `{ "ask": "people" }` answers `{ facts }`
//!   (cc_measure::person_facts, with the `clear` facts). Both also answer `notMeasured`: what that document holds
//!   and the kernel did not read (`Document::uninterpreted`), so the page never takes an answer for a measurement
//!   of an object the kernel left out. It keeps no state.
//!
//! One kernel per module instance; the page is single-threaded.

use std::cell::RefCell;
use std::collections::BTreeMap;

use cc_doc::model::{Form, Posture};
use cc_doc::store::MemoryJournal;
use cc_doc::{Document, ErrorCode, KernelError, KernelResult, Value};
use cc_kernel::{Kernel, Session};

/// A session whose journal lines the page keeps, and how many of them the page has taken (taken lines are not held).
struct Journaled {
	session: Session,
	journal: MemoryJournal,
	taken: usize,
}

#[derive(Default)]
struct Page {
	kernel: Kernel,
	journaled: BTreeMap<String, Journaled>,
}

thread_local! {
	static PAGE: RefCell<Page> = RefCell::new(Page::default());
	static RESPONSE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn invalid(message: &str, path: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, message).at_path(path)
}

fn respond(id: &Value, result: KernelResult<Value>) -> String {
	match result {
		Ok(value) => Value::obj(vec![("id", id.clone()), ("ok", Value::Bool(true)), ("result", value)]).to_json(),
		Err(error) => Value::obj(vec![("id", id.clone()), ("ok", Value::Bool(false)), ("error", error.to_value())]).to_json(),
	}
}

fn lines_of(params: &Value) -> KernelResult<Vec<String>> {
	match params.get("lines") {
		None | Some(Value::Null) => Ok(Vec::new()),
		Some(Value::Arr(items)) => items.iter().map(|line| line.as_str().map(str::to_string).ok_or_else(|| invalid("a journal line is a text", "$.params.lines"))).collect(),
		Some(_) => Err(invalid("\"lines\" is the list of journal lines the page kept", "$.params.lines")),
	}
}

fn number(params: &Value, key: &str, fallback: f64) -> KernelResult<f64> {
	match params.get(key) {
		None | Some(Value::Null) => Ok(fallback),
		Some(value) => value.as_finite().ok_or_else(|| invalid(&format!("\"{key}\" is a number"), &format!("$.params.{key}"))),
	}
}

impl Page {
	fn handle(&mut self, line: &str) -> String {
		let request = match cc_doc::json::parse(line) {
			Ok(value) => value,
			Err(_) => return self.kernel.handle(line),
		};
		let method = request.get("method").and_then(Value::as_str).unwrap_or("");
		let null = Value::Null;
		let params = request.get("params").unwrap_or(&null);
		let name = request.get("session").and_then(Value::as_str).or_else(|| params.get("session").and_then(Value::as_str)).map(str::to_string);
		let id = request.get("id").cloned().unwrap_or(Value::Null);
		let page_journal = params.get("pageJournal").and_then(Value::as_bool) == Some(true);
		match (method, name) {
			("page.measure", _) => respond(&id, page_measure(params)),
			("open" | "new", Some(name)) if page_journal => {
				let answer = self.open_journaled(method, &name, params);
				respond(&id, answer)
			}
			("sessions", _) => {
				let mut names: Vec<String> = self.kernel_sessions();
				names.extend(self.journaled.keys().cloned());
				names.sort();
				names.dedup();
				respond(&id, Ok(Value::obj(vec![("sessions", Value::Arr(names.into_iter().map(Value::Str).collect()))])))
			}
			(_, Some(name)) if self.journaled.contains_key(&name) => {
				let answer = self.call_journaled(method, &name, params);
				respond(&id, answer)
			}
			("open" | "new", Some(name)) => {
				// one session per name: a plain open replaces a page-journaled one of that name
				self.journaled.remove(&name);
				self.kernel.handle(line)
			}
			_ => self.kernel.handle(line),
		}
	}

	fn kernel_sessions(&mut self) -> Vec<String> {
		let answer = cc_doc::json::parse(&self.kernel.handle(r#"{"method":"sessions"}"#)).unwrap_or(Value::Null);
		answer.get("result").and_then(|r| r.get("sessions")).and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_str).map(str::to_string).collect()
	}

	fn open_journaled(&mut self, method: &str, name: &str, params: &Value) -> KernelResult<Value> {
		let lines = lines_of(params)?;
		let doc = if method == "new" {
			let form = match params.get("form").and_then(Value::as_str) {
				None => Form::Box,
				Some(text) => Form::parse(text).ok_or_else(|| invalid("\"form\" is box or human", "$.params.form"))?,
			};
			Document::new_project(form)
		} else if let Some(document) = params.get("document") {
			Document::from_value(document.clone())?
		} else if let Some(text) = params.get("text").and_then(Value::as_str) {
			Document::parse(text)?
		} else if !lines.is_empty() {
			Document::new_project(Form::Box)
		} else {
			return Err(invalid("open needs \"document\" (JSON) or \"text\", or the journal \"lines\" to continue", "$.params"));
		};
		let journal = MemoryJournal::default();
		let session = Session::with_journal_lines(Some(doc), Box::new(journal.clone()), &lines)?;
		// the sink holds only what this module wrote (the header and first state of a new history); the lines the page
		// gave back are kept by the page already
		let taken = 0;
		let mut summary = session.summary();
		summary.set("session", Value::str(name));
		summary.set("continued", Value::Bool(!lines.is_empty()));
		let _ = self.kernel.handle(&Value::obj(vec![("method", Value::str("close")), ("session", Value::str(name))]).to_json());
		self.journaled.insert(name.to_string(), Journaled { session, journal, taken });
		Ok(summary)
	}

	fn call_journaled(&mut self, method: &str, name: &str, params: &Value) -> KernelResult<Value> {
		if method == "close" {
			self.journaled.remove(name);
			return Ok(Value::obj(vec![("closed", Value::str(name))]));
		}
		let entry = self.journaled.get_mut(name).expect("checked by the caller");
		if method == "journal" {
			// the lines handed over leave the module: the page keeps them, so a long history holds no second copy here
			let fresh: Vec<Value> = entry.journal.lines.borrow_mut().drain(..).map(Value::Str).collect();
			entry.taken += fresh.len();
			return Ok(Value::obj(vec![("lines", Value::Arr(fresh)), ("written", Value::num(entry.taken as f64))]));
		}
		entry.session.call(method, params)
	}
}

/// What the document holds and the kernel does not read, as the Session API's `notMeasured` rows.
fn not_measured(doc: &Document) -> Value {
	Value::Arr(cc_measure::not_measured(doc).into_iter().map(|u| Value::obj(vec![("what", Value::str(u.what)), ("id", Value::str(u.id)), ("reason", Value::str(u.reason))])).collect())
}

/// `page.measure { document, ask: "rest" | "people", ... }`: the kernel's measurement of a document the page sends.
fn page_measure(params: &Value) -> KernelResult<Value> {
	let document = params.get("document").ok_or_else(|| invalid("\"document\" is the project document to measure", "$.params.document"))?;
	let doc = Document::from_value(document.clone())?;
	match params.get("ask").and_then(Value::as_str) {
		Some("rest") => {
			let posture = params.get("posture").and_then(Value::as_str).and_then(Posture::parse).ok_or_else(|| invalid("\"posture\" is stand, sit or lie", "$.params.posture"))?;
			let rest = cc_measure::rest_height(&doc, posture, number(params, "x", 0.0)?, number(params, "z", 0.0)?, number(params, "heading", 0.0)?, number(params, "scale", 1.0)?)?;
			Ok(Value::obj(vec![("y", Value::num(rest.y)), ("on", rest.on.map(Value::Str).unwrap_or(Value::Null)), ("notMeasured", not_measured(&doc))]))
		}
		Some("people") => {
			let facts = cc_measure::person_facts(&doc)?;
			Ok(Value::obj(vec![("facts", Value::Arr(facts.iter().map(|f| f.to_value()).collect())), ("notMeasured", not_measured(&doc))]))
		}
		_ => Err(invalid("\"ask\" is rest or people", "$.params.ask")),
	}
}

/// Answer a request and keep the framed response (length + bytes) until the next call.
pub fn handle(request: &str) -> *const u8 {
	let response = PAGE.with(|page| page.borrow_mut().handle(request));
	RESPONSE.with(|slot| {
		let mut framed = slot.borrow_mut();
		framed.clear();
		framed.extend_from_slice(&(response.len() as u32).to_le_bytes());
		framed.extend_from_slice(response.as_bytes());
		framed.as_ptr()
	})
}

// The bare module keeps cc.now_ms. The page resolves the same clock relative to its generated bindings.
#[cfg(all(target_arch = "wasm32", feature = "studio"))]
#[cfg_attr(feature = "page", link(wasm_import_module = "./clock.js"))]
#[cfg_attr(not(feature = "page"), link(wasm_import_module = "cc"))]
extern "C" {
	fn now_ms() -> f64;
}
#[cfg(all(target_arch = "wasm32", feature = "studio"))]
fn page_clock() -> f64 {
	unsafe { now_ms() }
}

#[no_mangle]
pub extern "C" fn cc_alloc(len: usize) -> *mut u8 {
	let mut buffer = Vec::<u8>::with_capacity(len.max(1));
	let ptr = buffer.as_mut_ptr();
	core::mem::forget(buffer);
	ptr
}

/// # Safety
/// `ptr` and `len` are a pair `cc_alloc(len)` returned, not freed before.
#[no_mangle]
pub unsafe extern "C" fn cc_free(ptr: *mut u8, len: usize) {
	if !ptr.is_null() {
		drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
	}
}

/// # Safety
/// `ptr` points at `len` readable bytes (a request the page wrote into room from `cc_alloc`).
#[no_mangle]
pub unsafe extern "C" fn cc_handle(ptr: *const u8, len: usize) -> *const u8 {
	#[cfg(all(target_arch = "wasm32", feature = "studio"))]
	cc_kernel::set_motion_clock(page_clock);
	let bytes = if ptr.is_null() { &[][..] } else { core::slice::from_raw_parts(ptr, len) };
	handle(&String::from_utf8_lossy(bytes))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn call(request: &str) -> String {
		let ptr = cc_alloc(request.len());
		unsafe {
			core::ptr::copy_nonoverlapping(request.as_ptr(), ptr, request.len());
			let out = cc_handle(ptr, request.len());
			cc_free(ptr, request.len());
			let len = u32::from_le_bytes([*out, *out.add(1), *out.add(2), *out.add(3)]) as usize;
			String::from_utf8(core::slice::from_raw_parts(out.add(4), len).to_vec()).unwrap()
		}
	}
	fn result(answer: &str) -> Value {
		let v = cc_doc::json::parse(answer).unwrap();
		assert_eq!(v.get("ok"), Some(&Value::Bool(true)), "{answer}");
		v.get("result").unwrap().clone()
	}

	#[test]
	fn the_c_surface_answers_like_the_kernel() {
		assert_eq!(call(r#"{"id":1,"method":"version"}"#), r#"{"id":1,"ok":true,"result":{"kernel":"0.1.0","contract":1}}"#);
		let opened = call(r#"{"id":2,"method":"new","session":"page","params":{"form":"box"}}"#);
		assert!(opened.starts_with(r#"{"id":2,"ok":true,"result":{"revision":1,"branch":"main","form":"box","#), "{opened}");
		// an eval answers what the kernel itself answers to the same requests, whatever is built behind it
		let eval = r#"{"id":3,"method":"eval","session":"page","params":{"script":"a = box(1, 1, 1)"}}"#;
		let mut kernel = cc_kernel::Kernel::new();
		kernel.handle(r#"{"id":2,"method":"new","session":"page","params":{"form":"box"}}"#);
		assert_eq!(call(eval), kernel.handle(eval));
		assert!(call("not json").contains(r#""code":"INVALID_DOCUMENT""#));
	}

	#[test]
	fn a_page_journal_continues_after_a_reload() {
		let opened = result(&call(r#"{"id":1,"method":"new","session":"j","params":{"form":"box","pageJournal":true,"lines":[]}}"#));
		assert_eq!(opened.get("continued"), Some(&Value::Bool(false)));
		result(&call(r#"{"method":"eval","session":"j","params":{"script":"a = box(1, 1, 1)"}}"#));
		result(&call(r#"{"method":"tx","session":"j","params":{"action":"checkpoint","name":"one"}}"#));
		result(&call(r#"{"method":"eval","session":"j","params":{"script":"b = box(2, 1, 1) | at(3, 0)"}}"#));
		let first = result(&call(r#"{"method":"journal","session":"j"}"#));
		let lines: Vec<Value> = first.get("lines").and_then(Value::as_arr).unwrap().to_vec();
		assert!(lines.len() >= 4, "{lines:?}");
		// nothing new since: an empty list, and the module holds none of the lines it handed over
		let again = result(&call(r#"{"method":"journal","session":"j"}"#));
		assert_eq!(again.get("lines").and_then(Value::as_arr).map(|l| l.len()), Some(0));
		assert_eq!(again.get("written").and_then(Value::as_finite), Some(lines.len() as f64));
		PAGE.with(|page| assert!(page.borrow().journaled.get("j").unwrap().journal.lines.borrow().is_empty()));
		let doc_before = result(&call(r#"{"method":"doc","session":"j"}"#));
		// a new module instance is a reload: the same lines give the same document, history and checkpoint
		PAGE.with(|page| *page.borrow_mut() = Page::default());
		let request = Value::obj(vec![("method", Value::str("open")), ("session", Value::str("j")), ("params", Value::obj(vec![("pageJournal", Value::Bool(true)), ("lines", Value::Arr(lines))]))]);
		let reopened = result(&call(&request.to_json()));
		assert_eq!(reopened.get("continued"), Some(&Value::Bool(true)));
		assert_eq!(result(&call(r#"{"method":"doc","session":"j"}"#)), doc_before);
		let list = result(&call(r#"{"method":"tx","session":"j","params":{"action":"list"}}"#));
		assert_eq!(list.get("checkpoints").and_then(Value::as_arr).map(|c| c.len()), Some(1));
		assert_eq!(list.get("undo").and_then(Value::as_finite), Some(2.0));
		result(&call(r#"{"method":"tx","session":"j","params":{"action":"undo"}}"#));
		let names = result(&call(r#"{"method":"inspect","session":"j","params":{"topic":"names"}}"#));
		assert_eq!(names.get("names").and_then(Value::as_arr).map(|n| n.len()), Some(1));
		assert!(result(&call(r#"{"method":"sessions"}"#)).to_json().contains("\"j\""));
	}

	#[test]
	fn page_measure_reads_the_document_it_is_sent() {
		let made = result(&call(r#"{"method":"new","session":"m","params":{"form":"box"}}"#));
		assert_eq!(made.get("form").and_then(Value::as_str), Some("box"));
		result(&call(r#"{"method":"eval","session":"m","params":{"script":"bench = box(1.2, 0.45, 0.5)\nana = person(sit, at=(0, 0))"}}"#));
		let doc = result(&call(r#"{"method":"doc","session":"m"}"#)).get("document").unwrap().clone();
		let ask = |extra: Vec<(&str, Value)>| {
			let mut fields = vec![("document", doc.clone())];
			fields.extend(extra);
			Value::obj(vec![("method", Value::str("page.measure")), ("params", Value::obj(fields))]).to_json()
		};
		let rest = result(&call(&ask(vec![("ask", Value::str("rest")), ("posture", Value::str("sit")), ("x", Value::num(0.0)), ("z", Value::num(0.0))])));
		assert_eq!(rest.get("y").and_then(Value::as_finite), Some(0.45));
		let people = result(&call(&ask(vec![("ask", Value::str("people"))])));
		assert!(people.to_json().contains("\"kind\":\"support\""), "{}", people.to_json());
		assert!(call(&ask(vec![("ask", Value::str("nothing"))])).contains("INVALID_ARGUMENT"));
		// every part read: nothing is named as left out
		assert_eq!(people.get("notMeasured").and_then(Value::as_arr).map(|rows| rows.len()), Some(0));
	}

	#[test]
	fn page_measure_names_what_it_did_not_read() {
		result(&call(r#"{"method":"new","session":"n","params":{"form":"box"}}"#));
		result(&call(r#"{"method":"eval","session":"n","params":{"script":"bench = box(1.2, 0.45, 0.5)\nana = person(sit, at=(0, 0))"}}"#));
		let mut doc = result(&call(r#"{"method":"doc","session":"n"}"#)).get("document").unwrap().clone();
		// the page's user gives the bench a part that is not a plain box
		let text = doc.to_json().replace(r#""shape":"box""#, r#""shape":"cylinder""#);
		doc = cc_doc::json::parse(&text).unwrap();
		let ask = Value::obj(vec![("method", Value::str("page.measure")), ("params", Value::obj(vec![("document", doc), ("ask", Value::str("rest")), ("posture", Value::str("sit"))]))]).to_json();
		let rest = result(&call(&ask));
		assert_eq!(rest.get("y").and_then(Value::as_finite), Some(0.0), "the kernel does not read the part");
		let rows = rest.get("notMeasured").and_then(Value::as_arr).unwrap();
		assert_eq!(rows.len(), 1, "{rows:?}");
		assert_eq!(rows[0].get("what").and_then(Value::as_str), Some("object"));
	}
}
