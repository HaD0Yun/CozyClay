//! cc-kernel: the facade every surface calls (CONTRACT.md, "Session API"). A `Session` owns one document; a
//! `Kernel` holds sessions by name and answers JSON requests with JSON responses. The native server (cc-cli) and
//! the WASM module (cc-wasm) both pass request lines to `Kernel::handle`, so the two surfaces cannot differ.
//! Measurement is the measure lane's crate; a session reaches it through `Measure` (facts) and
//! `cc_doc::probe::SceneProbe` (what the language asks while it writes), so tests can hand it a double.

use std::collections::BTreeMap;

use cc_doc::journal::FileJournal;
use cc_doc::model::Form;
use cc_doc::ops::{self, Op};
use cc_doc::probe::SceneProbe;
use cc_doc::store::JournalSink;
use cc_doc::{Document, ErrorCode, KernelError, KernelResult, Store, Value};
use cc_measure::{Fact, FactKind, MeasureOptions};

#[cfg(feature = "studio")]
pub mod base64;
#[cfg(feature = "studio")]
mod png;
// the agent's contact sheet: tiles of the installed pictures laid out with their frame numbers (lane plan-picture)
#[cfg(feature = "studio")]
pub mod sheet;
#[cfg(feature = "studio")]
pub use sheet::{encode_png, Image};
mod json_words;
#[cfg(feature = "studio")]
pub mod motion;
/// The motion3 engine's plain-data functions (`motion.v3.*`, crate cc-motion v3).
#[cfg(feature = "studio")]
pub mod motion_v3;
// the motion compile and the reads that compile, with their stores (motion_compile.rs)
#[cfg(feature = "studio")]
mod motion_compile;
// The same placed solids answer camera fitting and take verification.
#[cfg(feature = "studio")]
mod motion_solids;
// a compiled take kept for verify_result's visuals (motion_take_handle.rs)
#[cfg(feature = "studio")]
mod motion_take_handle;
// the held framing's reads of installed takes and a raw take's compile result (motion_held.rs)
#[cfg(feature = "studio")]
mod motion_held;
/// The host's clock for the motion compile in a module with none of its own (cc-wasm: the page's performance.now).
#[cfg(feature = "studio")]
pub fn set_motion_clock(now: fn() -> f64) {
	cc_motion::v3::bound::set_clock(now);
}
/// The MotionBricks fill (cc-motion v3/bricks) for the host that compiles and runs the network.
#[cfg(feature = "studio")]
pub mod bricks;
#[cfg(feature = "studio")]
pub mod pose;
mod observe;
pub mod shapes;
#[cfg(feature = "studio")]
pub mod told;
#[cfg(feature = "studio")]
pub mod doc;

/// Where a session's facts come from: cc-measure in the kernel, a double in tests.
pub trait Measure {
	/// Every fact the kernel measures on the document (cc_measure::facts: people, objects, shots, notMeasured).
	fn facts(&self, doc: &Document, options: &MeasureOptions) -> KernelResult<Vec<Fact>>;
}

/// The kernel's own measurement.
pub struct KernelMeasure;

impl Measure for KernelMeasure {
	fn facts(&self, doc: &Document, options: &MeasureOptions) -> KernelResult<Vec<Fact>> {
		cc_measure::facts(doc, options)
	}
}

/// The version of CONTRACT.md this build implements; a surface checks it before it talks.
pub const CONTRACT_VERSION: u32 = 1;

#[cfg(not(feature = "studio"))]
fn needs_studio(method: &str) -> KernelError {
	KernelError::new(ErrorCode::Unsupported, format!("{method} needs the Studio build")).at_path("$.method")
}

fn invalid(message: &str, path: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, message).at_path(path)
}
fn ok(result: Value) -> KernelResult<Value> {
	Ok(result)
}
/// A picture side in pixels: a whole number from 16 to 4096, `fallback` when left out.
#[cfg(feature = "studio")]
fn dimension(params: &Value, key: &str, fallback: u32) -> KernelResult<u32> {
	match params.get(key) {
		None | Some(Value::Null) => Ok(fallback),
		Some(value) => value.as_finite().filter(|n| *n >= 16.0 && *n <= 4096.0 && n.fract() == 0.0).map(|n| n as u32).ok_or_else(|| invalid("a picture side is a whole number of pixels from 16 to 4096", &format!("$.params.{key}"))),
	}
}
/// A frame number: a whole number from 0, none when left out.
#[cfg(feature = "studio")]
fn frame_number(params: &Value, key: &str) -> KernelResult<Option<u32>> {
	match params.get(key) {
		None | Some(Value::Null) => Ok(None),
		Some(value) => value.as_finite().filter(|n| *n >= 0.0 && *n <= 28800.0 && n.fract() == 0.0).map(|n| Some(n as u32)).ok_or_else(|| invalid("a frame is a whole number from 0", &format!("$.params.{key}"))),
	}
}
/// A list of 1 to 8 frame numbers.
#[cfg(feature = "studio")]
fn frame_list(params: &Value, key: &str) -> KernelResult<Vec<u32>> {
	let path = format!("$.params.{key}");
	let items = params.get(key).and_then(Value::as_arr).filter(|l| !l.is_empty() && l.len() <= 8).ok_or_else(|| invalid("a sheet shows 1 to 8 frames", &path))?;
	items.iter().map(|v| v.as_finite().filter(|n| *n >= 0.0 && n.fract() == 0.0).map(|n| n as u32).ok_or_else(|| invalid("a frame is a whole number from 0", &path))).collect()
}

/// The recipes a host prepared for an eval (`eval { recipes }`, CONTRACT-HUMAN.md 3.2):
/// `{ "<name>": { "recipe", "footprint", "height", "skipped"? } | { "error" } }`.
fn prepared_of(params: &Value) -> KernelResult<Vec<cc_lang::human::Prepared>> {
	match params.get("recipes") {
		None | Some(Value::Null) => Ok(Vec::new()),
		Some(Value::Obj(fields)) => fields
			.iter()
			.map(|(name, answer)| {
				if answer.as_obj().is_none() {
					return Err(invalid("a prepared recipe is { recipe, footprint, height } or { error }", &format!("$.params.recipes.{name}")));
				}
				Ok(cc_lang::human::Prepared { name: name.clone(), answer: answer.clone() })
			})
			.collect(),
		Some(_) => Err(invalid("\"recipes\" is an object of prepared recipes by thing name", "$.params.recipes")),
	}
}

/// One document, its history, and what was already told about it (the store journals both).
pub struct Session {
	store: Store,
	measure: Box<dyn Measure>,
	probe: Box<dyn SceneProbe>,
}

fn counts(doc: &Document) -> Value {
	let objects = doc.objects();
	if doc.form() == Form::Human {
		// a human project's people are its rig figures and box people; its takes are what motion installed
		// (CONTRACT-HUMAN.md 7)
		let cast = doc.characters();
		return Value::obj(vec![
			("objects", Value::num(objects.len() as f64)),
			("boxes", Value::num(objects.iter().map(|o| o.parts.len()).sum::<usize>() as f64)),
			("people", Value::num(cast.iter().filter(|c| c.is_box_person() || c.is_rig_model()).count() as f64)),
			("shots", Value::num(doc.shots().len() as f64)),
			("frames", Value::num(doc.frame_count() as f64)),
			("takes", Value::num(cast.iter().filter(|c| c.has_take).count() as f64)),
		]);
	}
	Value::obj(vec![
		("objects", Value::num(objects.len() as f64)),
		("boxes", Value::num(objects.iter().map(|o| o.parts.len()).sum::<usize>() as f64)),
		("people", Value::num(doc.characters().iter().filter(|c| c.is_box_person()).count() as f64)),
		("shots", Value::num(doc.shots().len() as f64)),
		("frames", Value::num(doc.frame_count() as f64)),
	])
}

impl Session {
	/// A session on a new, empty project of `form`.
	pub fn new(form: Form) -> Session {
		Session::from_document(Document::new_project(form))
	}

	/// A session on the project document in `text`.
	pub fn open(text: &str) -> KernelResult<Session> {
		Ok(Session::from_document(read_document(cc_doc::json::parse(text)?)?))
	}

	/// A session on a document already parsed.
	pub fn from_document(doc: Document) -> Session {
		Session::with_store(Store::new(doc))
	}

	/// A session on a store (one with a journal, or one a journal replayed).
	pub fn with_store(store: Store) -> Session {
		Session { store, measure: Box::new(KernelMeasure), probe: Box::new(cc_measure::Probe) }
	}

	/// The same session measuring through `measure` and `probe` (tests hand doubles here).
	pub fn with_measure(mut self, measure: Box<dyn Measure>, probe: Box<dyn SceneProbe>) -> Session {
		self.measure = measure;
		self.probe = probe;
		self
	}

	/// A session whose history is the journal in directory `dir` (native): the journal's lines when it has any,
	/// else `doc` as its first state.
	pub fn with_journal_dir(doc: Option<Document>, dir: &str) -> KernelResult<Session> {
		let (journal, lines) = FileJournal::open(dir)?;
		Session::with_journal_lines(doc, Box::new(journal), &lines)
	}

	/// A session that continues journal `lines` (when there are any) and appends to `journal`.
	pub fn with_journal_lines(doc: Option<Document>, journal: Box<dyn JournalSink>, lines: &[String]) -> KernelResult<Session> {
		let store = Store::continue_journal(doc.unwrap_or_else(|| Document::new_project(Form::Box)), journal, lines)?;
		Ok(Session::with_store(store))
	}

	pub fn document(&self) -> &Document {
		self.store.doc()
	}
	pub fn revision(&self) -> u64 {
		self.store.revision()
	}
	pub fn store(&self) -> &Store {
		&self.store
	}

	/// `{ "revision", "branch", "form", "counts": { "objects", "boxes", "people", "shots", "frames" },
	/// "notMeasured": [{ "what", "id", "reason" }] }`: what `open`, `new` and `revision` answer.
	pub fn summary(&self) -> Value {
		let doc = self.store.doc();
		Value::obj(vec![
			("revision", Value::num(self.store.revision() as f64)),
			("branch", Value::str(self.store.branch())),
			("form", Value::str(doc.form().as_str())),
			("counts", counts(doc)),
			("notMeasured", self.not_measured()),
		])
	}

	fn not_measured(&self) -> Value {
		observe::not_measured(self.store.doc())
	}

	/// Answer one request. `params` is the request's `params` object (or null).
	pub fn call(&mut self, method: &str, params: &Value) -> KernelResult<Value> {
		#[cfg(feature = "studio")]
		{
			cc_motion::v3::saved::bind();
			cc_pose::bind::playback::bind();
		}
		match method {
			"doc" => ok(Value::obj(vec![("revision", Value::num(self.store.revision() as f64)), ("document", self.store.doc().root.clone())])),
			"revision" => ok(self.summary()),
			"eval" => self.eval(params),
			"inspect" => self.inspect(params),
			"tx" => self.tx(params),
			"patch" => self.patch(params),
			"delta" => self.delta(params),
			"measure" => self.measure(params),
			#[cfg(feature = "studio")]
			"render" => self.render(params),
			#[cfg(feature = "studio")]
			"frames" => self.frames(params),
			#[cfg(not(feature = "studio"))]
			"render" | "frames" | "pose" => Err(needs_studio(method)),
			// human projects (CONTRACT-HUMAN.md 4, 7)
			"prepare" => self.prepare(params),
			"asks" => self.asks(params),
			"fulfil" => self.fulfil(params),
			#[cfg(feature = "studio")]
			"pose" => pose::call(&mut self.store, params),
			_ => Err(KernelError::new(ErrorCode::InvalidArgument, format!("unknown method {method}")).at_path("$.method")),
		}
	}

	/// `eval { script, strict? }` -> an observation (CONTRACT.md, "Observation"). One transaction: on an error the
	/// document and the revision are as before and the error names the line.
	fn eval(&mut self, params: &Value) -> KernelResult<Value> {
		let script = params.get("script").and_then(Value::as_str).ok_or_else(|| invalid("\"script\" is the scene script text", "$.params.script"))?;
		let strict = params.get("strict").and_then(Value::as_bool).unwrap_or(false);
		let prepared = prepared_of(params)?;
		let options = cc_lang::EvalOptions { strict, revision: self.store.revision() + 1 };
		let (measure, probe) = (&self.measure, &self.probe);
		let mut observation: Value = self.store.transact_told("eval", |doc, told| {
			let outcome = if doc.form() == Form::Human { cc_lang::human::eval_prepared(doc, script, options, probe.as_ref(), &prepared)? } else { cc_lang::eval(doc, script, options, probe.as_ref())? };
			observe::observe(doc, &outcome, measure.as_ref(), told)
		})?;
		observation.set("revision", Value::num(self.store.revision() as f64));
		// the revision goes first, as the contract writes the observation
		if let Value::Obj(fields) = &mut observation {
			if let Some(at) = fields.iter().position(|(k, _)| k == "revision") {
				let field = fields.remove(at);
				fields.insert(0, field);
			}
		}
		Ok(observation)
	}

	/// `inspect {}` -> the scene as script; `{ name }` -> that name's record id, source and facts;
	/// `{ facts: true }` -> every fact now (as `measure`); `{ topic }` -> one of "script", "names", "unmeasured".
	fn inspect(&mut self, params: &Value) -> KernelResult<Value> {
		let doc = self.store.doc();
		if let Some(name) = params.get("name").and_then(Value::as_str) {
			let block = doc.kernel_block();
			let binding = block.names.iter().find(|n| n.name == name).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("{name}: not in the scene")).at_path("$.params.name"))?;
			let edited = observe::is_edited(doc, name);
			let facts = match self.measure.facts(doc, &MeasureOptions::default()) {
				Ok(all) => Value::Arr(all.iter().filter(|f| f.subject == binding.id && f.kind != FactKind::NotMeasured).map(|f| observe::fact_value(doc, f)).collect()),
				Err(e) => Value::obj(vec![("notMeasured", Value::str(e.message))]),
			};
			let mut out = vec![("name", Value::str(name)), ("kind", Value::str(binding.kind.clone())), ("id", Value::str(binding.id.clone())), ("source", Value::str(cc_lang::run::shapes::source_line(&binding.name, &binding.value).unwrap_or_else(|| binding.source.clone())))];
			if edited {
				out.push(("edited", Value::Bool(true)));
			}
			out.push(("facts", facts));
			if binding.kind == "motion" {
				if let Some(ask) = cc_lang::human::asks_of(doc)?.into_iter().find(|a| a.id == binding.id) {
					out.push(("status", Value::str(ask.status.as_str())));
				}
			}
			return ok(Value::obj(out));
		}
		if params.get("facts").and_then(Value::as_bool) == Some(true) {
			return self.measure(&Value::Null);
		}
		match params.get("topic").and_then(Value::as_str) {
			None | Some("script") => ok(Value::obj(vec![("script", Value::str(cc_lang::scene_as_script(doc)?))])),
			Some("names") => ok(Value::obj(vec![("names", Value::Arr(doc.kernel_block().names.iter().map(|n| Value::obj(vec![("name", Value::str(n.name.clone())), ("kind", Value::str(n.kind.clone())), ("id", Value::str(n.id.clone()))])).collect()))])),
			Some("unmeasured") => ok(Value::obj(vec![("notMeasured", self.not_measured())])),
			Some(_) => Err(invalid("\"topic\" is script, names or unmeasured", "$.params.topic")),
		}
	}

	/// `tx { action: checkpoint|rollback|undo|redo|branch|switch|list, name? }`.
	fn tx(&mut self, params: &Value) -> KernelResult<Value> {
		let action = params.get("action").and_then(Value::as_str).ok_or_else(|| invalid("\"action\" is checkpoint, rollback, undo, redo, branch, switch or list", "$.params.action"))?;
		let name = match params.get("name") {
			None | Some(Value::Null) => None,
			Some(Value::Str(s)) => Some(s.as_str()),
			Some(_) => return Err(invalid("\"name\" is a text", "$.params.name")),
		};
		let rev = |s: &Store| Value::num(s.revision() as f64);
		let branch = |s: &Store| Value::str(s.branch());
		match action {
			"checkpoint" => self.store.checkpoint(name).map(|c| Value::obj(vec![("name", Value::str(c.name)), ("revision", Value::num(c.revision as f64)), ("branch", Value::str(c.branch))])),
			"rollback" => {
				let to = self.store.rollback_to(name)?;
				ok(Value::obj(vec![("revision", rev(&self.store)), ("branch", branch(&self.store)), ("to", Value::str(to.name)), ("counts", counts(self.store.doc()))]))
			}
			"undo" | "redo" => {
				let label = if action == "undo" { self.store.undo_label() } else { self.store.redo_label() }.map(str::to_string);
				if action == "undo" {
					self.store.undo()?;
				} else {
					self.store.redo()?;
				}
				let key = if action == "undo" { "undone" } else { "redone" };
				ok(Value::obj(vec![("revision", rev(&self.store)), ("branch", branch(&self.store)), (key, Value::str(label.unwrap_or_default())), ("counts", counts(self.store.doc()))]))
			}
			"branch" | "switch" => {
				let name = name.ok_or_else(|| invalid(&format!("{action} needs a name"), "$.params.name"))?;
				if action == "branch" {
					self.store.branch_from_here(name)?;
				} else {
					self.store.switch(name)?;
				}
				ok(Value::obj(vec![("revision", rev(&self.store)), ("branch", branch(&self.store)), ("counts", counts(self.store.doc()))]))
			}
			"list" => {
				let list = self.store.list()?;
				ok(Value::obj(vec![
					("branch", Value::str(list.branch)),
					("branches", Value::Arr(list.branches.into_iter().map(Value::Str).collect())),
					("checkpoints", Value::Arr(list.checkpoints.into_iter().map(|c| Value::obj(vec![("name", Value::str(c.name)), ("revision", Value::num(c.revision as f64)), ("branch", Value::str(c.branch))])).collect())),
					("undo", Value::num(list.undo_depth as f64)),
					("redo", Value::num(list.redo_depth as f64)),
				]))
			}
			_ => Err(invalid("\"action\" is checkpoint, rollback, undo, redo, branch, switch or list", "$.params.action")),
		}
	}

	/// `patch { ops, base? }` -> `{ revision, delta }`. With `base`, a revision that is not current is
	/// `CONFLICT`. One transaction; the kernel block follows the edit (CONTRACT.md 5).
	fn patch(&mut self, params: &Value) -> KernelResult<Value> {
		let list = Op::list_from_value(params.get("ops").unwrap_or(&Value::Null))?;
		match params.get("base") {
			None | Some(Value::Null) => {}
			Some(base) => {
				let base = base.as_finite().filter(|b| *b >= 0.0 && b.fract() == 0.0).ok_or_else(|| invalid("\"base\" is a revision number", "$.params.base"))?;
				if base as u64 != self.store.revision() {
					return Err(KernelError::new(ErrorCode::Conflict, format!("the document is at revision {}, the patch was made on {}", self.store.revision(), base)));
				}
			}
		}
		let before = self.store.revision();
		self.store.transact("patch", |doc| {
			let was = doc.clone();
			ops::apply(doc, &list)?;
			cc_lang::after_patch(&was, doc);
			Ok(())
		})?;
		let delta = self.store.delta(before)?;
		ok(Value::obj(vec![("revision", Value::num(self.store.revision() as f64)), ("delta", delta.to_value())]))
	}

	/// `prepare { script }` -> `{ recipes: [{ name, line, recipe }] }` (CONTRACT-HUMAN.md 3.2): the things of a
	/// human project's script whose parts are not all plain boxes, each recipe as the script wrote it, for the host
	/// to make with the Studio's own functions. Writes nothing. A box project needs none.
	fn prepare(&mut self, params: &Value) -> KernelResult<Value> {
		let script = params.get("script").and_then(Value::as_str).ok_or_else(|| invalid("\"script\" is the scene script text", "$.params.script"))?;
		let doc = self.store.doc();
		let needs = if doc.form() == Form::Human { cc_lang::human::needs_of(script, &cc_lang::declarations_of(doc))? } else { Vec::new() };
		// `make: true`: each need also carries the kernel's own answer (`made`, cc-shape), which the host sends the eval
		let make = params.get("make").and_then(Value::as_bool).unwrap_or(false);
		ok(Value::obj(vec![(
			"recipes",
			Value::Arr(
				needs
					.into_iter()
					.map(|n| {
						let mut row = vec![("name", Value::str(n.name)), ("line", Value::num(n.line as f64))];
						let made = make.then(|| shapes::make(&Value::obj(vec![("recipe", n.recipe.clone())])));
						row.push(("recipe", n.recipe));
						if let Some(answer) = made {
							row.push(("made", answer));
						}
						Value::obj(row)
					})
					.collect(),
			),
		)]))
	}

	/// `asks { status? }` -> `{ asks: [...] }`: the motion asks of the active scene, in the order they were written.
	fn asks(&mut self, params: &Value) -> KernelResult<Value> {
		let status = match params.get("status") {
			None | Some(Value::Null) => None,
			Some(v) => Some(v.as_str().and_then(cc_lang::human::AskStatus::parse).ok_or_else(|| invalid("\"status\" is asked, installed or notInstalled", "$.params.status"))?),
		};
		let asks = cc_lang::human::asks_of(self.store.doc())?;
		ok(Value::obj(vec![("asks", Value::Arr(asks.iter().filter(|a| status.map(|s| a.status == s).unwrap_or(true)).map(|a| a.to_value()).collect()))]))
	}

	/// `fulfil { ask, ops?, result }` -> an observation (CONTRACT-HUMAN.md 4.5): the host's answer to a motion ask.
	/// With `result.installed` true, the ops (patch ops: the records the install wrote) and the ask's new state land
	/// in one transaction labelled `motion`, so one undo takes the motion back; the ops must set a take on at least
	/// one cast row. With false, no ops, and the ask is `notInstalled` with the host's text. Only an ask still asked
	/// is answered.
	fn fulfil(&mut self, params: &Value) -> KernelResult<Value> {
		let word = params.get("ask").and_then(Value::as_str).ok_or_else(|| invalid("\"ask\" names the motion ask (its id or its script name)", "$.params.ask"))?;
		let result = params.get("result").filter(|r| r.as_obj().is_some()).cloned().ok_or_else(|| invalid("\"result\" is an object with \"installed\"", "$.params.result"))?;
		let installed = result.get("installed").and_then(Value::as_bool).ok_or_else(|| invalid("\"result.installed\" is true or false", "$.params.result.installed"))?;
		let ops = match params.get("ops") {
			None | Some(Value::Null) => Vec::new(),
			Some(list) => Op::list_from_value(list)?,
		};
		if !installed && !ops.is_empty() {
			return Err(invalid("a motion not installed writes no record: send no ops", "$.params.ops"));
		}
		let mut asks = cc_lang::human::asks_of(self.store.doc())?;
		let at = asks.iter().position(|a| a.id == word).or_else(|| asks.iter().rposition(|a| a.name == word)).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no motion ask {word}")).at_path("$.params.ask"))?;
		if asks[at].status != cc_lang::human::AskStatus::Asked {
			return Err(invalid(&format!("{} is {} already: a change of a motion is another ask", asks[at].id, asks[at].status.as_str()), "$.params.ask"));
		}
		let (measure, probe) = (&self.measure, &self.probe);
		let observation: Value = self.store.transact_told("motion", |doc, told| {
			let was = doc.clone();
			ops::apply(doc, &ops)?;
			cc_lang::after_patch(&was, doc);
			let took = observe::takes_changed(&was, doc);
			if installed && took.is_empty() {
				return Err(invalid("an installed motion sets a take (motionTake) on at least one cast row: no op did", "$.params.ops"));
			}
			// the shots framed from a size word on these bodies are framed again where the takes put them
			let reframed = if installed { cc_lang::human::reframe_after_install(doc, probe.as_ref(), &took)? } else { cc_lang::human::Reframed::default() };
			let ask = &mut asks[at];
			ask.status = if installed { cc_lang::human::AskStatus::Installed } else { cc_lang::human::AskStatus::NotInstalled };
			ask.result = Some(result.clone());
			ask.took = took.iter().map(|id| (id.clone(), cc_lang::human::take_id(doc, id))).collect();
			cc_lang::human::set_asks(doc, &asks)?;
			// the objects the install's records added or changed: the things the bodies handle
			let wrote: Vec<String> = doc.objects().into_iter().filter(|o| was.object_value(&o.id) != doc.object_value(&o.id)).map(|o| o.id).collect();
			observe::observe_motion(doc, &asks[at], &took, &wrote, &reframed, measure.as_ref(), told)
		})?;
		let mut observation = observation;
		observation.set("revision", Value::num(self.store.revision() as f64));
		if let Value::Obj(fields) = &mut observation {
			if let Some(at) = fields.iter().position(|(k, _)| k == "revision") {
				let field = fields.remove(at);
				fields.insert(0, field);
			}
		}
		Ok(observation)
	}

	/// `delta { since }` -> what changed since that revision.
	fn delta(&mut self, params: &Value) -> KernelResult<Value> {
		let since = params.get("since").and_then(Value::as_finite).filter(|n| *n >= 0.0 && n.fract() == 0.0).ok_or_else(|| invalid("\"since\" is a revision number", "$.params.since"))?;
		self.store.delta(since as u64).map(|d| d.to_value())
	}

	/// `measure { frames? }` -> `{ revision, facts: [...], notMeasured: [...] }`: every fact now, not only the
	/// new ones; it does not change what counts as told.
	fn measure(&mut self, params: &Value) -> KernelResult<Value> {
		let frames = params.get("frames").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_finite).filter(|n| *n >= 0.0).map(|n| n as u32).collect();
		let doc = self.store.doc();
		let facts = self.measure.facts(doc, &MeasureOptions { frames })?;
		ok(Value::obj(vec![("revision", Value::num(self.store.revision() as f64)), ("facts", Value::Arr(facts.iter().filter(|f| f.kind != FactKind::NotMeasured).map(|f| observe::fact_value(doc, f)).collect())), ("notMeasured", self.not_measured())]))
	}
}

#[cfg(feature = "studio")]
impl Session {
	/// `render { view?, shot?, frame?, frames?, camera?, fade?, only?, width, height, toon? }` -> `{ width, height,
	/// png }` (base64). Every picture is the Studio's picture of the document, drawn by the pictures the binary installed
	/// (`set_pictures`: cozykernel draws them, with cc-gpu but for the plan, the Studio's plan diagram drawn on its CPU):
	/// the plan, a shot (`shot`, the shot that owns the
	/// frame), each tile of a `sheet` (laid out by sheet.rs) and a given camera (`view: "camera"`, renderFrameBuffer's
	/// view: `camera { eye, quaternion, fovDeg, near?, far? }`, `fade` records drawn see-through, `only` the records drawn
	/// alone). A build without them refuses it.
	fn render(&mut self, params: &Value) -> KernelResult<Value> {
		let doc = self.store.doc();
		let (width, height) = (dimension(params, "width", 640)?, dimension(params, "height", 360)?);
		let view = self.view_of(params)?;
		let toon = toon_of(params)?;
		let image = if params.get("view").and_then(Value::as_str) == Some("sheet") {
			// each tile is the Studio's picture of its frame through the shot cameras (as `shot` draws it)
			sheet::sheet(&frame_list(params, "frames")?, width, height, &mut |frame, w, h| {
				let ask = PictureAsk { view: view.clone(), from: frame, to: frame, width: w, height: h, toon };
				let mut one = None;
				draw_pictures(doc, &ask, &mut |_, rgba| {
					one = Some(rgba.to_vec());
					Ok(())
				})?;
				one.ok_or_else(|| KernelError::new(ErrorCode::Io, "the picture was not drawn"))
			})?
		} else {
			let frame = frame_number(params, "frame")?.unwrap_or(0);
			let ask = PictureAsk { view, from: frame, to: frame, width, height, toon };
			let mut one = None;
			draw_pictures(doc, &ask, &mut |_, rgba| {
				one = Some(rgba.to_vec());
				Ok(())
			})?;
			Image { width, height, rgba: one.ok_or_else(|| KernelError::new(ErrorCode::Io, "the picture was not drawn"))? }
		};
		ok(Value::obj(vec![("width", Value::num(image.width as f64)), ("height", Value::num(image.height as f64)), ("png", Value::str(base64::encode(&encode_png(&image))))]))
	}

	/// `frames { shot?, view?, from, to, width, height, dir, threads?, toon? }` -> `{ files: [...], renderer? }`.
	/// Native only. The frames are drawn by the installed pictures (the plan and a shot camera's alike), in frame order,
	/// each written as a PNG file (on `threads` threads: the files are the same bytes on any number); `renderer` names
	/// what drew them.
	fn frames(&mut self, params: &Value) -> KernelResult<Value> {
		let doc = self.store.doc();
		let (width, height) = (dimension(params, "width", 640)?, dimension(params, "height", 360)?);
		// view "timeline" without a range: every frame the Studio's export of the whole timeline records (draw lane)
		let whole = params.get("view").and_then(Value::as_str) == Some("timeline");
		let from = match frame_number(params, "from")? {
			Some(n) => n,
			None if whole => 0,
			None => return Err(invalid("\"from\" is the first frame", "$.params.from")),
		};
		let to = match frame_number(params, "to")? {
			Some(n) => n,
			None if whole => timeline_frames(doc).saturating_sub(1),
			None => return Err(invalid("\"to\" is the last frame", "$.params.to")),
		};
		let dir = params.get("dir").and_then(Value::as_str).ok_or_else(|| invalid("\"dir\" is the folder the files go to", "$.params.dir"))?;
		// "threads" (CONTRACT-HUMAN.md 6.1): absent or 1 writes the files one by one; 0 is one thread per core
		let threads = match params.get("threads") {
			None | Some(Value::Null) => 1,
			Some(value) => value.as_finite().filter(|n| *n >= 0.0 && *n <= 256.0 && n.fract() == 0.0).map(|n| n as u32).ok_or_else(|| invalid("\"threads\" is a whole number from 0 (one per core) to 256", "$.params.threads"))?,
		};
		native_only()?;
		check_range(from, to)?;
		let seen = self.view_of(params)?;
		std::fs::create_dir_all(dir).map_err(|e| KernelError::new(ErrorCode::Io, format!("cannot make {dir}: {e}")))?;
		let dir = dir.trim_end_matches('/');
		let toon = toon_of(params)?;
		let file = |frame: u32| format!("{dir}/frame-{frame:06}.png");
		let write = |frame: u32, image: &Image| -> KernelResult<String> {
			let path = file(frame);
			std::fs::write(&path, encode_png(image)).map_err(|e| KernelError::new(ErrorCode::Io, format!("cannot write {path}: {e}")))?;
			Ok(path)
		};
		let ask = PictureAsk { view: seen, from, to, width, height, toon };
		let files = {
			let workers = thread_count(threads, to - from + 1);
			if workers == 1 {
				let mut files = Vec::new();
				draw_pictures(doc, &ask, &mut |frame, rgba| {
					files.push(write(frame, &Image { width, height, rgba: rgba.to_vec() })?);
					Ok(())
				})?;
				files
			} else {
				// the frames come from the device in order; the PNG files are written by `workers` threads
				let (send, receive) = std::sync::mpsc::sync_channel::<(u32, Vec<u8>)>(workers as usize * 2);
				let receive = std::sync::Mutex::new(receive);
				let failed: std::sync::Mutex<Option<KernelError>> = std::sync::Mutex::new(None);
				std::thread::scope(|scope| {
					for _ in 0..workers {
						scope.spawn(|| loop {
							let next = receive.lock().map(|r| r.recv());
							let Ok(Ok((frame, rgba))) = next else { break };
							if let Err(e) = write(frame, &Image { width, height, rgba }) {
								failed.lock().unwrap().get_or_insert(e);
							}
						});
					}
					let drawn = draw_pictures(doc, &ask, &mut |frame, rgba| send.send((frame, rgba.to_vec())).map_err(|_| KernelError::new(ErrorCode::Io, "the file writers stopped")));
					drop(send);
					if let Err(e) = drawn {
						failed.lock().unwrap().get_or_insert(e);
					}
				});
				if let Some(e) = failed.into_inner().unwrap() {
					return Err(e);
				}
				(from..=to).map(file).collect()
			}
		};
		ok(Value::obj(vec![("files", Value::Arr(files.into_iter().map(Value::Str).collect())), ("renderer", pictures_info())]))
	}

	/// What a render request looks through: `view: "plan"` the plan, `view: "camera"` the camera `camera` gives, else
	/// the shot `shot` names (a script name or a record id), the whole timeline, or the shot that owns the frame.
	fn view_of(&self, params: &Value) -> KernelResult<PictureView> {
		match (params.get("view").and_then(Value::as_str), params.get("shot").and_then(Value::as_str)) {
			(Some("plan"), _) => Ok(PictureView::Plan),
			(Some("camera"), _) => Ok(PictureView::Camera(self.given_camera(params)?)),
			// the whole timeline as the Studio's export records it (CONTRACT-HUMAN.md 6.1); draw lane
			(Some("timeline"), _) => Ok(PictureView::Timeline),
			(None | Some("shot") | Some("sheet"), Some(shot)) => Ok(PictureView::Shot(self.record_id(shot))),
			(None | Some("shot") | Some("sheet"), None) => Ok(PictureView::ShotAtFrame),
			_ => Err(invalid("\"view\" is plan, shot, sheet, timeline or camera", "$.params.view")),
		}
	}

	/// `camera { eye, quaternion, fovDeg, near?, far? }`, `fade`, `only` of a `view: "camera"` request (renderFrameBuffer's
	/// view, stage-capture.jsx `renderView`); the ids may be script names.
	fn given_camera(&self, params: &Value) -> KernelResult<GivenCamera> {
		let cam = params.get("camera").filter(|c| c.as_obj().is_some()).ok_or_else(|| invalid("\"camera\" is { eye, quaternion, fovDeg }", "$.params.camera"))?;
		let numbers = |key: &str, n: usize| -> KernelResult<Vec<f64>> {
			cam.get(key).and_then(Value::as_arr).filter(|a| a.len() == n).and_then(|a| a.iter().map(Value::as_finite).collect::<Option<Vec<f64>>>()).ok_or_else(|| invalid(&format!("\"{key}\" is {n} numbers"), &format!("$.params.camera.{key}")))
		};
		let (eye, quaternion) = (numbers("eye", 3)?, numbers("quaternion", 4)?);
		let fov_deg = cam.get("fovDeg").and_then(Value::as_finite).filter(|f| *f > 0.0 && *f < 180.0).ok_or_else(|| invalid("\"fovDeg\" is between 0 and 180", "$.params.camera.fovDeg"))?;
		let plane = |key: &str| -> KernelResult<Option<f64>> {
			match cam.get(key) {
				None | Some(Value::Null) => Ok(None),
				Some(v) => v.as_finite().filter(|n| *n > 0.0).map(Some).ok_or_else(|| invalid(&format!("\"{key}\" is a distance above 0"), &format!("$.params.camera.{key}"))),
			}
		};
		let ids = |key: &str| -> KernelResult<Option<Vec<String>>> {
			match params.get(key) {
				None | Some(Value::Null) => Ok(None),
				Some(Value::Arr(a)) => a.iter().map(|v| v.as_str().map(|w| self.record_id(w))).collect::<Option<Vec<String>>>().map(Some).ok_or_else(|| invalid(&format!("\"{key}\" is a list of record ids"), &format!("$.params.{key}"))),
				Some(_) => Err(invalid(&format!("\"{key}\" is a list of record ids"), &format!("$.params.{key}"))),
			}
		};
		Ok(GivenCamera { eye: [eye[0], eye[1], eye[2]], quaternion: [quaternion[0], quaternion[1], quaternion[2], quaternion[3]], fov_deg, near: plane("near")?, far: plane("far")?, fade: ids("fade")?.unwrap_or_default(), only: ids("only")? })
	}
}

impl Session {
	/// The record id a request word names: a script name's record, else the word itself (already an id).
	pub fn record_id(&self, word: &str) -> String {
		self.store.doc().kernel_block().names.into_iter().find(|n| n.name == word).map(|n| n.id).unwrap_or_else(|| word.to_string())
	}
}

/// What a picture of the Studio looks through (CONTRACT-HUMAN.md 6.1): a shot by record id, the shot that owns each
/// frame, the whole timeline (a frame no shot owns through the shot camera of the page opened on the document), the plan (the
/// Studio's plan diagram), or a camera the caller gives.
#[derive(Clone, Debug, PartialEq)]
pub enum PictureView {
	Shot(String),
	ShotAtFrame,
	Timeline,
	Plan,
	Camera(GivenCamera),
}

/// A camera the caller gives (renderFrameBuffer's view): where it stands, how it is turned ([x, y, z, w]), its
/// vertical field in degrees and its planes when given; the records drawn see-through, and the records drawn alone.
#[derive(Clone, Debug, PartialEq)]
pub struct GivenCamera {
	pub eye: [f64; 3],
	pub quaternion: [f64; 4],
	pub fov_deg: f64,
	pub near: Option<f64>,
	pub far: Option<f64>,
	pub fade: Vec<String>,
	pub only: Option<Vec<String>>,
}

/// Colour pictures of frames `from..=to` through `view`, `width x height` pixels; `toon`: the Studio's view setting
/// "Toon look" (a box project draws its plain look either way).
#[derive(Clone, Debug, PartialEq)]
pub struct PictureAsk {
	pub view: PictureView,
	pub from: u32,
	pub to: u32,
	pub width: u32,
	pub height: u32,
	pub toon: bool,
}

/// The pictures of the Studio a binary draws (cozykernel: the document through cc-view's draw list and cc-gpu's pass
/// graph, crate cc-viewport). The kernel itself holds no GPU code, so its WASM module and its tests draw none.
pub trait Pictures {
	/// Draws the frames `ask` names and hands each one's RGBA bytes (rows top first, 4 bytes a pixel) to `take`, in
	/// frame order. A frame it cannot draw ends the range with the error.
	fn draw(&mut self, doc: &Document, ask: &PictureAsk, take: &mut dyn FnMut(u32, &[u8]) -> KernelResult<()>) -> KernelResult<()>;
	/// What draws: `{ sign, backend, adapter, driver }` once a device is open, else what is known.
	fn info(&self) -> Value;
}

thread_local! {
	static PICTURES: std::cell::RefCell<Option<Box<dyn Pictures>>> = std::cell::RefCell::new(None);
}

/// Gives this thread's kernel its pictures (or takes them away). cozykernel installs its GPU pictures at start.
pub fn set_pictures(pictures: Option<Box<dyn Pictures>>) {
	PICTURES.with(|p| *p.borrow_mut() = pictures);
}

/// Draws `ask` through the installed pictures; `Unsupported` with the reason when this build has none.
pub fn draw_pictures(doc: &Document, ask: &PictureAsk, take: &mut dyn FnMut(u32, &[u8]) -> KernelResult<()>) -> KernelResult<()> {
	check_range(ask.from, ask.to)?;
	PICTURES.with(|p| match p.borrow_mut().as_mut() {
		Some(pictures) => pictures.draw(doc, ask, take),
		None => Err(KernelError::new(ErrorCode::Unsupported, "this build of the kernel draws no pictures (the plan, a shot, a sheet, a video): the native binary cozykernel draws them (the plan on its CPU, the others on its GPU)")),
	})
}

/// What the installed pictures say they are (null when none).
pub fn pictures_info() -> Value {
	PICTURES.with(|p| p.borrow().as_ref().map_or(Value::Null, |p| p.info()))
}

/// `toon`: true (the Studio's default) unless the request says false.
#[cfg(feature = "studio")]
fn toon_of(params: &Value) -> KernelResult<bool> {
	match params.get("toon") {
		None | Some(Value::Null) => Ok(true),
		Some(Value::Bool(b)) => Ok(*b),
		Some(_) => Err(invalid("\"toon\" is true or false (the Studio's toon look; a box project draws its plain look)", "$.params.toon")),
	}
}

/// `frames` writes files: the native kernel only.
#[cfg(feature = "studio")]
fn native_only() -> KernelResult<()> {
	if cfg!(target_arch = "wasm32") {
		return Err(KernelError::new(ErrorCode::Unsupported, "frames: the native kernel only"));
	}
	Ok(())
}

/// The checks a range of frames passes before anything is drawn.
fn check_range(from: u32, to: u32) -> KernelResult<()> {
	if to < from {
		return Err(invalid("\"to\" is before \"from\"", "$.params.to"));
	}
	if to - from >= 28800 {
		return Err(invalid("at most 28800 frames", "$.params.to"));
	}
	Ok(())
}

/// The threads a request of `threads` uses for `frames` frames: 0 is one per core the machine reports (1 when it
/// reports none), never more than the frames.
pub fn thread_count(threads: u32, frames: u32) -> u32 {
	let wanted = if threads == 0 { std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1) } else { threads };
	wanted.clamp(1, frames.max(1))
}

/// How many frames the Studio's export of the whole timeline records (src/domains/shots.js:406,
/// src/App.jsx:2933 currentRecordFrameCount, src/timeline-extent.js:11): the longest saved take of the cast when
/// any row holds one, else the timeline's length; never ending before a shot's last frame.
pub fn timeline_frames(doc: &Document) -> u32 {
	let takes = doc
		.characters()
		.iter()
		.filter(|c| c.has_take)
		.filter_map(|c| doc.character_value(&c.id).and_then(|r| r.path(&["motionTake", "spec", "frames"])).and_then(Value::as_finite))
		.filter(|f| *f > 0.0)
		.fold(0.0f64, f64::max);
	let extent = if takes > 0.0 { takes } else { doc.frame_count() as f64 };
	let shot_end = doc.shots().iter().map(|s| s.end_frame + 1.0).fold(0.0f64, f64::max);
	cc_doc::math::round(extent.max(shot_end)).max(1.0) as u32
}

/// Makes the measurement a new session uses (the kernel's own unless a caller set another).
pub type MeasureFactory = fn() -> (Box<dyn Measure>, Box<dyn SceneProbe>);

/// Sessions by name, and the JSON protocol over them.
#[derive(Default)]
pub struct Kernel {
	sessions: BTreeMap<String, Session>,
	factory: Option<MeasureFactory>,
	/// The motion writers' tools (told.rs `compile.*`).
	#[cfg(feature = "studio")]
	tools: told::Tools,
}

impl Kernel {
	pub fn new() -> Kernel {
		Kernel::default()
	}

	/// New sessions measure through what `factory` makes (tests hand a double; the surfaces never call this).
	pub fn set_measure_factory(&mut self, factory: MeasureFactory) {
		self.factory = Some(factory);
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
				let journal = match params.get("journal") {
					None | Some(Value::Null) => None,
					Some(Value::Str(dir)) if !dir.is_empty() => Some(dir.clone()),
					Some(_) => return Err(invalid("\"journal\" is a directory", "$.params.journal")),
				};
				let session = if method == "new" {
					let form = match params.get("form").and_then(Value::as_str) {
						None => Form::Box,
						Some(text) => Form::parse(text).ok_or_else(|| invalid("\"form\" is box or human", "$.params.form"))?,
					};
					Session::new(form)
				} else if let Some(document) = params.get("document") {
					Session::from_document(read_document(document.clone())?)
				} else if let Some(text) = params.get("text").and_then(Value::as_str) {
					Session::open(text)?
				} else if let Some(path) = params.get("path").and_then(Value::as_str) {
					let text = std::fs::read_to_string(path).map_err(|e| KernelError::new(ErrorCode::Io, format!("cannot read {path}: {e}")))?;
					Session::open(&text)?
				} else if journal.is_some() {
					Session::new(Form::Box)
				} else {
					return Err(invalid("open needs \"document\" (JSON), \"text\" or \"path\"", "$.params"));
				};
				// with a journal directory that holds lines, the session continues from them (CONTRACT.md 7)
				let session = match journal {
					None => session,
					Some(dir) => Session::with_journal_dir(Some(session.store.doc().clone()), &dir)?,
				};
				let session = match self.factory {
					Some(make) => {
						let (measure, probe) = make();
						session.with_measure(measure, probe)
					}
					None => session,
				};
				let mut summary = session.summary();
				summary.set("session", Value::str(name));
				self.sessions.insert(name.to_string(), session);
				ok(summary)
			}
			#[cfg(not(feature = "studio"))]
			m if matches!(m, "motion" | "answer" | "bricks" | "bricks.fill" | "doc.call" | "doc.constants" | "measure.solidModel")
				|| m.starts_with("compile.") || m.starts_with("told.") || m.starts_with("motion.v3.") =>
				Err(needs_studio(m)),
			// `make { needs: [{ name, recipe }] }` -> `{ made: [answer] }`: prepare's `make` for needs
			// given outright (the host's replay and the oracle compare it with the JS functions)
			"make" => {
				let needs = params.get("needs").and_then(Value::as_arr).ok_or_else(|| invalid("\"needs\" is a list of { name, recipe }", "$.params.needs"))?;
				ok(Value::obj(vec![("made", Value::Arr(needs.iter().map(shapes::make).collect()))]))
			}
			"close" => {
				let name = name.ok_or_else(|| invalid("\"session\" names the session", "$.session"))?;
				self.sessions.remove(name).map(|_| Value::obj(vec![("closed", Value::str(name))])).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no session {name}")))
			}
			_ => self.call_method(method, name, params),
		}
	}

	fn call_method(&mut self, method: &str, name: Option<&str>, params: &Value) -> KernelResult<Value> {
		#[cfg(feature = "studio")]
		match method {
			// a model file for the solids of the records the kernel's sight lines read (motion_take_handle.rs takeBlockersAt):
			// the same reader the viewport module answers (cc-measure page_solid)
			"measure.solidModel" => return cc_measure::page_solid::call(method, params).map_err(|e| KernelError::new(ErrorCode::InvalidArgument, e)),
			"motion" => return motion::build(params),
			// the motion3 engine's plain-data functions (motion_v3.rs)
			m if m.starts_with("motion.v3.") => return motion_v3::call(&m["motion.v3.".len()..], params),
			// the MotionBricks fill: a job the host steps (bricks.rs), and its plain functions
			"bricks.fill" => return bricks::fill(params),
			"bricks" => return bricks::call(params),
			// the document store's record functions, no session (doc/mod.rs)
			"doc.call" => return doc::call(params),
			"doc.constants" => return ok(doc::constants()),
			// the motion writer's plain reads, no session (told.rs `told.*`)
			m if m.starts_with("told.") => return told::plain(m, params),
			// the motion writer's tool, one per writer session (told.rs)
			"compile.open" | "compile.call" | "compile.prepare" | "compile.shapes" | "compile.close" => return self.tools.handle(method, params),
			// the motion asks of a session answered by the kernel (told.rs)
			"answer" => {
				let name = name.ok_or_else(|| invalid("\"session\" names the session", "$.session"))?;
				let session = self.sessions.get_mut(name).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no session {name}")))?;
				return told::answer(session, name, params);
			}
			_ => {}
		}
		let name = name.ok_or_else(|| invalid("\"session\" names the session", "$.session"))?;
		let session = self.sessions.get_mut(name).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no session {name}")))?;
		session.call(method, params)
	}
}

fn respond(id: &Value, result: KernelResult<Value>) -> String {
	match result {
		Ok(value) => Value::obj(vec![("id", id.clone()), ("ok", Value::Bool(true)), ("result", value)]).to_json(),
		Err(error) => Value::obj(vec![("id", id.clone()), ("ok", Value::Bool(false)), ("error", error.to_value())]).to_json(),
	}
}

/// A project document as the Studio reads it on load: a scene's shot document of version 7 is read as version 8
/// (cc-doc shot_document, src/shot-authoring.js readShotAuthoringDocument), then the kernel's own checks.
fn read_document(mut root: Value) -> KernelResult<Document> {
	cc_doc::shot_document::read_version_7(&mut root);
	Document::from_value(root)
}
