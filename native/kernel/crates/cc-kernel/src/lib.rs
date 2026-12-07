//! cc-kernel: the facade every surface calls (CONTRACT.md, "Session API"). A `Session` owns one document; a
//! `Kernel` holds sessions by name and answers JSON requests with JSON responses. The native server (cc-cli) and
//! the WASM module (cc-wasm) both pass request lines to `Kernel::handle`, so the two surfaces cannot differ.
//! Core lane fills the bodies marked so; `open`, `new`, `close`, `sessions`, `version`, `doc`, `revision` and
//! `inspect { topic: "unmeasured" }` work today.

use std::collections::BTreeMap;

use cc_doc::model::Form;
use cc_doc::ops::{self, Op};
use cc_doc::{Document, ErrorCode, KernelError, KernelResult, Store, Value};

pub mod base64;

/// The version of CONTRACT.md this build implements; a surface checks it before it talks.
pub const CONTRACT_VERSION: u32 = 1;

fn invalid(message: &str, path: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, message).at_path(path)
}
fn ok(result: Value) -> KernelResult<Value> {
	Ok(result)
}
/// A picture side in pixels: a whole number from 16 to 4096, `fallback` when left out.
fn dimension(params: &Value, key: &str, fallback: u32) -> KernelResult<u32> {
	match params.get(key) {
		None | Some(Value::Null) => Ok(fallback),
		Some(value) => value.as_finite().filter(|n| *n >= 16.0 && *n <= 4096.0 && n.fract() == 0.0).map(|n| n as u32).ok_or_else(|| invalid("a picture side is a whole number of pixels from 16 to 4096", &format!("$.params.{key}"))),
	}
}
/// A frame number: a whole number from 0, none when left out.
fn frame_number(params: &Value, key: &str) -> KernelResult<Option<u32>> {
	match params.get(key) {
		None | Some(Value::Null) => Ok(None),
		Some(value) => value.as_finite().filter(|n| *n >= 0.0 && *n <= 28800.0 && n.fract() == 0.0).map(|n| Some(n as u32)).ok_or_else(|| invalid("a frame is a whole number from 0", &format!("$.params.{key}"))),
	}
}
/// A list of 1 to 8 frame numbers.
fn frame_list(params: &Value, key: &str) -> KernelResult<Vec<u32>> {
	let path = format!("$.params.{key}");
	let items = params.get(key).and_then(Value::as_arr).filter(|l| !l.is_empty() && l.len() <= 8).ok_or_else(|| invalid("a sheet shows 1 to 8 frames", &path))?;
	items.iter().map(|v| v.as_finite().filter(|n| *n >= 0.0 && n.fract() == 0.0).map(|n| n as u32).ok_or_else(|| invalid("a frame is a whole number from 0", &path))).collect()
}

/// One document, its history, and what was already told about it.
pub struct Session {
	store: Store,
	/// The identities (cc_measure::Fact::identity) of the facts the last observation told or counted as standing.
	told: Vec<String>,
}

impl Session {
	/// A session on a new, empty project of `form`.
	pub fn new(form: Form) -> Session {
		Session { store: Store::new(Document::new_project(form)), told: Vec::new() }
	}

	/// A session on the project document in `text`.
	pub fn open(text: &str) -> KernelResult<Session> {
		Ok(Session { store: Store::new(Document::parse(text)?), told: Vec::new() })
	}

	/// A session on a document already parsed.
	pub fn from_document(doc: Document) -> Session {
		Session { store: Store::new(doc), told: Vec::new() }
	}

	pub fn document(&self) -> &Document {
		self.store.doc()
	}
	pub fn revision(&self) -> u64 {
		self.store.revision()
	}

	/// `{ "revision", "branch", "form", "counts": { "objects", "boxes", "people", "shots", "frames" },
	/// "notMeasured": [{ "what", "id", "reason" }] }`: what `open`, `new` and `revision` answer.
	pub fn summary(&self) -> Value {
		let doc = self.store.doc();
		let objects = doc.objects();
		let counts = Value::obj(vec![
			("objects", Value::num(objects.len() as f64)),
			("boxes", Value::num(objects.iter().map(|o| o.parts.len()).sum::<usize>() as f64)),
			("people", Value::num(doc.characters().iter().filter(|c| c.is_box_person()).count() as f64)),
			("shots", Value::num(doc.shots().len() as f64)),
			("frames", Value::num(doc.frame_count() as f64)),
		]);
		Value::obj(vec![
			("revision", Value::num(self.store.revision() as f64)),
			("branch", Value::str(self.store.branch())),
			("form", Value::str(doc.form().as_str())),
			("counts", counts),
			("notMeasured", self.not_measured()),
		])
	}

	fn not_measured(&self) -> Value {
		Value::Arr(self.store.doc().uninterpreted().into_iter().map(|u| Value::obj(vec![("what", Value::str(u.what)), ("id", Value::str(u.id)), ("reason", Value::str(u.reason))])).collect())
	}

	/// Answer one request. `params` is the request's `params` object (or null).
	pub fn call(&mut self, method: &str, params: &Value) -> KernelResult<Value> {
		match method {
			"doc" => ok(Value::obj(vec![("revision", Value::num(self.store.revision() as f64)), ("document", self.store.doc().root.clone())])),
			"revision" => ok(self.summary()),
			"eval" => self.eval(params),
			"inspect" => self.inspect(params),
			"tx" => self.tx(params),
			"patch" => self.patch(params),
			"delta" => self.delta(params),
			"measure" => self.measure(params),
			"render" => self.render(params),
			"frames" => self.frames(params),
			_ => Err(KernelError::new(ErrorCode::InvalidArgument, format!("unknown method {method}")).at_path("$.method")),
		}
	}

	/// `eval { script, strict? }` -> an observation (CONTRACT.md, "Observation"). One transaction: on an error the
	/// document and the revision are as before and the error names the line. Core lane: the observation.
	fn eval(&mut self, params: &Value) -> KernelResult<Value> {
		let script = params.get("script").and_then(Value::as_str).ok_or_else(|| invalid("\"script\" is the scene script text", "$.params.script"))?;
		let strict = params.get("strict").and_then(Value::as_bool).unwrap_or(false);
		let outcome = self.store.transact("eval", |doc| cc_lang::eval(doc, script, cc_lang::EvalOptions { strict }, &cc_measure::Probe))?;
		self.observe(outcome)
	}

	/// The observation of an applied eval: delta first, then only the facts new since the last observation, a
	/// count of the ones already told that still stand and of the ones gone. Core lane.
	fn observe(&mut self, _outcome: cc_lang::EvalOutcome) -> KernelResult<Value> {
		let _ = &self.told;
		Err(KernelError::not_built("cc_kernel::Session::observe"))
	}

	/// `inspect {}` -> the scene as script; `{ name }` -> that name's record id, source and facts;
	/// `{ facts: true }` -> every fact now (as `measure`); `{ topic }` -> one of "script", "names", "unmeasured".
	fn inspect(&mut self, params: &Value) -> KernelResult<Value> {
		match params.get("topic").and_then(Value::as_str) {
			Some("unmeasured") => ok(Value::obj(vec![("notMeasured", self.not_measured())])),
			Some("script") | None if params.get("name").is_none() && params.get("facts").is_none() => ok(Value::obj(vec![("script", Value::str(cc_lang::scene_as_script(self.store.doc())?))])),
			_ => Err(KernelError::not_built("cc_kernel::Session::inspect")),
		}
	}

	/// `tx { action: checkpoint|rollback|undo|redo|branch|switch|list, name? }`. Core lane (cc_doc::Store).
	fn tx(&mut self, params: &Value) -> KernelResult<Value> {
		let action = params.get("action").and_then(Value::as_str).ok_or_else(|| invalid("\"action\" is checkpoint, rollback, undo, redo, branch, switch or list", "$.params.action"))?;
		let name = params.get("name").and_then(Value::as_str);
		let revision = |r: u64| Value::obj(vec![("revision", Value::num(r as f64))]);
		match action {
			"checkpoint" => self.store.checkpoint(name).map(|c| Value::obj(vec![("name", Value::str(c.name)), ("revision", Value::num(c.revision as f64)), ("branch", Value::str(c.branch))])),
			"rollback" => self.store.rollback(name).map(revision),
			"undo" => self.store.undo().map(revision),
			"redo" => self.store.redo().map(revision),
			"branch" => {
				let name = name.ok_or_else(|| invalid("branch needs a name", "$.params.name"))?;
				self.store.branch_from_here(name).map(|_| revision(self.store.revision()))
			}
			"switch" => {
				let name = name.ok_or_else(|| invalid("switch needs a name", "$.params.name"))?;
				self.store.switch(name).map(revision)
			}
			"list" => self.store.list().map(|_| Value::Null),
			_ => Err(invalid("\"action\" is checkpoint, rollback, undo, redo, branch, switch or list", "$.params.action")),
		}
	}

	/// `patch { ops, base? }` -> `{ revision, delta }`. With `base`, a revision that is not current is
	/// `CONFLICT`. One transaction. Core lane (cc_doc::ops::apply, the delta).
	fn patch(&mut self, params: &Value) -> KernelResult<Value> {
		let list = Op::list_from_value(params.get("ops").unwrap_or(&Value::Null))?;
		if let Some(base) = params.get("base").and_then(Value::as_finite) {
			if base as u64 != self.store.revision() {
				return Err(KernelError::new(ErrorCode::Conflict, format!("the document is at revision {}, the patch was made on {}", self.store.revision(), base)));
			}
		}
		let before = self.store.revision();
		self.store.transact("patch", |doc| ops::apply(doc, &list))?;
		let delta = self.store.delta(before)?;
		let _ = delta;
		Err(KernelError::not_built("cc_kernel::Session::patch"))
	}

	/// `delta { since }` -> what changed since that revision. Core lane.
	fn delta(&mut self, params: &Value) -> KernelResult<Value> {
		let since = params.get("since").and_then(Value::as_finite).filter(|n| *n >= 0.0).ok_or_else(|| invalid("\"since\" is a revision number", "$.params.since"))?;
		self.store.delta(since as u64).map(|_| Value::Null)
	}

	/// `measure { frames? }` -> `{ revision, facts: [...], notMeasured: [...] }`: every fact now, not only the
	/// new ones; it does not change what counts as told. Core lane wires cc_measure::facts.
	fn measure(&mut self, params: &Value) -> KernelResult<Value> {
		let frames = params.get("frames").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_finite).filter(|n| *n >= 0.0).map(|n| n as u32).collect();
		let facts = cc_measure::facts(self.store.doc(), &cc_measure::MeasureOptions { frames })?;
		ok(Value::obj(vec![("revision", Value::num(self.store.revision() as f64)), ("facts", Value::Arr(facts.iter().map(cc_measure::Fact::to_value).collect())), ("notMeasured", self.not_measured())]))
	}

	/// `render { view?, shot?, frame?, frames?, width, height }` -> `{ width, height, png }` (base64). Core lane
	/// reads the request; cc-render draws.
	fn render(&mut self, params: &Value) -> KernelResult<Value> {
		let doc = self.store.doc();
		let (width, height) = (dimension(params, "width", 640)?, dimension(params, "height", 360)?);
		let view = self.view_of(params)?;
		let image = match params.get("view").and_then(Value::as_str) {
			Some("sheet") => cc_render::render_sheet(doc, &view, &frame_list(params, "frames")?, width, height)?,
			_ => cc_render::render(doc, &cc_render::RenderRequest { view, frame: frame_number(params, "frame")?.unwrap_or(0), width, height })?,
		};
		ok(Value::obj(vec![("width", Value::num(image.width as f64)), ("height", Value::num(image.height as f64)), ("png", Value::str(base64::encode(&cc_render::encode_png(&image))))]))
	}

	/// `frames { shot?, view?, from, to, width, height, dir }` -> `{ files: [...] }`. Native only.
	fn frames(&mut self, params: &Value) -> KernelResult<Value> {
		let doc = self.store.doc();
		let (width, height) = (dimension(params, "width", 640)?, dimension(params, "height", 360)?);
		let from = frame_number(params, "from")?.ok_or_else(|| invalid("\"from\" is the first frame", "$.params.from"))?;
		let to = frame_number(params, "to")?.ok_or_else(|| invalid("\"to\" is the last frame", "$.params.to"))?;
		let dir = params.get("dir").and_then(Value::as_str).ok_or_else(|| invalid("\"dir\" is the folder the files go to", "$.params.dir"))?;
		let files = cc_render::render_frames(doc, &self.view_of(params)?, from, to, width, height, dir)?;
		ok(Value::obj(vec![("files", Value::Arr(files.into_iter().map(Value::Str).collect()))]))
	}

	/// The view a render request names: `view: "plan"`, else the shot `shot` names (a script name or a record
	/// id), else the shot that owns the frame.
	fn view_of(&self, params: &Value) -> KernelResult<cc_render::View> {
		match (params.get("view").and_then(Value::as_str), params.get("shot").and_then(Value::as_str)) {
			(Some("plan"), _) => Ok(cc_render::View::Plan),
			(None | Some("shot") | Some("sheet"), Some(shot)) => Ok(cc_render::View::Shot(self.record_id(shot))),
			(None | Some("shot") | Some("sheet"), None) => Ok(cc_render::View::ShotAtFrame),
			_ => Err(invalid("\"view\" is plan, shot or sheet", "$.params.view")),
		}
	}

	/// The record id a request word names: a script name's record, else the word itself (already an id).
	pub fn record_id(&self, word: &str) -> String {
		self.store.doc().kernel_block().names.into_iter().find(|n| n.name == word).map(|n| n.id).unwrap_or_else(|| word.to_string())
	}
}

/// Sessions by name, and the JSON protocol over them.
#[derive(Default)]
pub struct Kernel {
	sessions: BTreeMap<String, Session>,
}

impl Kernel {
	pub fn new() -> Kernel {
		Kernel::default()
	}

	pub fn session(&self, name: &str) -> Option<&Session> {
		self.sessions.get(name)
	}

	/// Answer one request line with one response line (no newline inside either):
	/// `{ "id"?, "method", "session"?, "params"? }` -> `{ "id", "ok": true, "result" }` or
	/// `{ "id", "ok": false, "error": { "code", "message", "line"?, "path"? } }`. Never panics on bad input.
	pub fn handle(&mut self, line: &str) -> String {
		let request = match cc_doc::json::parse(line) {
			Ok(value) => value,
			Err(error) => return respond(&Value::Null, Err(error)),
		};
		let id = request.get("id").cloned().unwrap_or(Value::Null);
		respond(&id, self.dispatch(&request))
	}

	fn dispatch(&mut self, request: &Value) -> KernelResult<Value> {
		let method = request.get("method").and_then(Value::as_str).ok_or_else(|| invalid("a request needs \"method\"", "$.method"))?;
		let null = Value::Null;
		let params = request.get("params").unwrap_or(&null);
		let name = request.get("session").and_then(Value::as_str).or_else(|| params.get("session").and_then(Value::as_str));
		match method {
			"version" => ok(Value::obj(vec![("kernel", Value::str(env!("CARGO_PKG_VERSION"))), ("contract", Value::num(CONTRACT_VERSION as f64))])),
			"sessions" => ok(Value::obj(vec![("sessions", Value::Arr(self.sessions.keys().map(|k| Value::str(k.clone())).collect()))])),
			"open" | "new" => {
				let name = name.ok_or_else(|| invalid("\"session\" names the session", "$.session"))?;
				if params.get("journal").is_some() {
					// Core lane: open or continue the journal in this directory (cc_doc::journal, Store::replay).
					return Err(KernelError::not_built("a session with a journal"));
				}
				let session = if method == "new" {
					let form = match params.get("form").and_then(Value::as_str) {
						None => Form::Box,
						Some(text) => Form::parse(text).ok_or_else(|| invalid("\"form\" is box or human", "$.params.form"))?,
					};
					Session::new(form)
				} else if let Some(document) = params.get("document") {
					Session::from_document(Document::from_value(document.clone())?)
				} else if let Some(text) = params.get("text").and_then(Value::as_str) {
					Session::open(text)?
				} else if let Some(path) = params.get("path").and_then(Value::as_str) {
					let text = std::fs::read_to_string(path).map_err(|e| KernelError::new(ErrorCode::Io, format!("cannot read {path}: {e}")))?;
					Session::open(&text)?
				} else {
					return Err(invalid("open needs \"document\" (JSON), \"text\" or \"path\"", "$.params"));
				};
				let mut summary = session.summary();
				summary.set("session", Value::str(name));
				self.sessions.insert(name.to_string(), session);
				ok(summary)
			}
			"close" => {
				let name = name.ok_or_else(|| invalid("\"session\" names the session", "$.session"))?;
				self.sessions.remove(name).map(|_| Value::obj(vec![("closed", Value::str(name))])).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no session {name}")))
			}
			_ => {
				let name = name.ok_or_else(|| invalid("\"session\" names the session", "$.session"))?;
				let session = self.sessions.get_mut(name).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no session {name}")))?;
				session.call(method, params)
			}
		}
	}
}

fn respond(id: &Value, result: KernelResult<Value>) -> String {
	match result {
		Ok(value) => Value::obj(vec![("id", id.clone()), ("ok", Value::Bool(true)), ("result", value)]).to_json(),
		Err(error) => Value::obj(vec![("id", id.clone()), ("ok", Value::Bool(false)), ("error", error.to_value())]).to_json(),
	}
}
