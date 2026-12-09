//! cc-lang: the scene language of bin/agent/box-script.mjs, the same grammar, words and results, evaluated
//! straight into the document (CONTRACT.md, "Scene language"). Core lane.
//!
//! Two steps, as in the JavaScript:
//! 1. `declare`: text and the scene's declarations so far in, the declarations after it out (box-script.mjs
//!    runScript). Pure; no document. This is the step proven equal to the JavaScript script by script.
//! 2. `eval`: `declare`, then write the changed declarations into the document's records and the kernel block
//!    (what bin/agent/box-script-tools.mjs `apply` does through Studio actions on the base). The caller runs it
//!    inside `Store::transact`, so an error at any line leaves the document as it was.

use cc_doc::probe::SceneProbe;
use cc_doc::{Document, ErrorCode, KernelError, KernelResult, Value};

pub mod effect_record;
pub mod follow;
pub mod human;
pub mod look_record;
pub mod moving;
pub mod parse;
pub mod run;
pub mod span_record;
pub mod stage_record;
pub mod value;
mod records;
mod script;

pub use follow::after_patch;
pub use parse::ScriptError;

/// The declarations a scene holds between evals: what `stage.kernel` stores (CONTRACT.md, "The kernel block").
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Declarations {
	/// (name, declared value, source statement), in declaration order. A value is the JSON form of a thing,
	/// person or shot (CONTRACT.md, "Declared values").
	pub names: Vec<(String, Value, String)>,
	/// Plain values (`k = 2.5`), in declaration order.
	pub vars: Vec<(String, Value)>,
	/// `def` statements as written: (name, source).
	pub macros: Vec<(String, String)>,
	/// (name, earlier name): a name whose value is the very value an earlier name holds (`b = a`), so the next
	/// eval reads them as one value again, as the JavaScript keeps them between evals.
	pub same_as: Vec<(String, String)>,
}

/// A query a script asked with `facts(name)` or `gap(a, b)`; answered in the eval's observation.
#[derive(Clone, Debug, PartialEq)]
pub enum Query {
	/// `facts(a, b)`: the measured facts of these names.
	Facts { names: Vec<String>, line: u32 },
	/// `gap(a, b)`: the text `gap(a, b) = 0.4 m`, computed by the language from the two things' boxes.
	Gap { text: String, line: u32 },
}

/// What one run of a script declared.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Declared {
	/// The scene's declarations after the run.
	pub after: Declarations,
	/// Names assigned in this run, in order, each once (box-script.mjs `touched`).
	pub touched: Vec<String>,
	/// Names removed with `del` (and not declared again after it).
	pub deletes: Vec<String>,
	pub queries: Vec<Query>,
	/// For each touched name, the line of its statement, for errors while the document is written.
	pub lines: Vec<(String, u32)>,
}

/// What an eval did to the document, by script name.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct EvalOutcome {
	pub added: Vec<String>,
	pub changed: Vec<String>,
	pub removed: Vec<String>,
	/// Shots framed from their subjects again because those or the set changed.
	pub reframed: Vec<String>,
	/// Names the script declared again with the same value: nothing written.
	pub same: Vec<String>,
	/// What the language itself has to say about the step (a thing among a shot's subjects is left out, a value
	/// was clamped to a limit). Measured facts are not here: cc-measure tells them.
	pub notes: Vec<String>,
	pub queries: Vec<Query>,
	/// The motion asks this eval wrote (a human project, CONTRACT-HUMAN.md 4.1), as the observation lists them:
	/// `{ "id", "name", "words", "who": [{ "name", "id" }], "frames" }`. None is made yet.
	pub asks: Vec<Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EvalOptions {
	/// With `strict` a value the document model would clamp or drop is an error at its line; without it the
	/// clamped value lands and a note says so.
	pub strict: bool,
	/// The revision the eval's transaction makes, written on the motion asks it adds (0 when the caller keeps no
	/// revisions).
	pub revision: u64,
}

/// Run `source` against the declarations so far. No document is read or written. An error is
/// `ErrorCode::Script` with the 1-based line; `before` is not changed.
pub fn declare(source: &str, before: &Declarations) -> KernelResult<Declared> {
	let state = state_of(before);
	let out = run::run_script(source, &state).map_err(script_error)?;
	Ok(declared_of(&out))
}

/// `declare` for a human project's script (CONTRACT-HUMAN.md 3): `part`, `timeline` and `motion` are words and a
/// person is a rig figure.
pub fn declare_human(source: &str, before: &Declarations) -> KernelResult<Declared> {
	let mut state = state_of(before);
	state.human = true;
	let out = run::run_script(source, &state).map_err(script_error)?;
	Ok(declared_of(&out))
}

/// A script error as the kernel's error value: code SCRIPT, the line, the message.
pub fn script_error(error: ScriptError) -> KernelError {
	KernelError::new(ErrorCode::Script, error.message).at_line(error.line)
}

/// The run state the stored declarations stand for (values parsed back from their JSON, defs from their source).
pub fn state_of(before: &Declarations) -> run::State {
	let mut state = run::State::default();
	for (name, value, source) in &before.names {
		let earlier = before.same_as.iter().find(|(n, _)| n == name).and_then(|(_, e)| state.decls.get(e)).map(|d| d.value.clone());
		let value = match earlier {
			Some(v) => Some(v),
			None => value::rec_from_value(value).map(std::rc::Rc::new),
		};
		if let Some(value) = value {
			state.decls.set(name, run::Decl { value, line: 0, source: source.clone() });
		}
	}
	for (name, value) in &before.vars {
		let v = value::var_from_value_with(value, &|n| state.decls.get(n).map(|d| d.value.clone()));
		state.vars.set(name, v);
	}
	for (name, source) in &before.macros {
		if let Some(m) = run::macro_from_source(name, source) {
			state.macros.set(name, m);
		}
	}
	state
}

/// The declarations a run leaves, in the stored form.
pub fn declared_of(out: &run::Run) -> Declared {
	let first_name = |r: &std::rc::Rc<value::Rec>| out.decls.items.iter().find(|(_, d)| std::rc::Rc::ptr_eq(&d.value, r)).map(|(n, _)| n.clone());
	let same_as = out.decls.items.iter().filter_map(|(n, d)| first_name(&d.value).filter(|first| first != n).map(|first| (n.clone(), first))).collect();
	let after = Declarations {
		names: out.decls.items.iter().map(|(n, d)| (n.clone(), value::rec_to_value(&d.value), d.source.clone())).collect(),
		vars: out.vars.items.iter().map(|(n, v)| (n.clone(), value::var_to_value_with(v, &first_name))).collect(),
		macros: out.macros.items.iter().map(|(n, m)| (n.clone(), m.source.clone())).collect(),
		same_as,
	};
	let queries = out
		.queries
		.iter()
		.map(|q| match q {
			run::RunQuery::Facts { names, line } => Query::Facts { names: names.clone(), line: *line },
			run::RunQuery::Gap { text, line } => Query::Gap { text: text.clone(), line: *line },
			run::RunQuery::GapBodies { names, line } => Query::Gap { text: format!("gap({}): read from the document when the records are written", names.join(", ")), line: *line },
		})
		.collect();
	let lines = out.touched.iter().map(|n| (n.clone(), out.decls.get(n).map(|d| d.line).unwrap_or(0))).collect();
	Declared { after, touched: out.touched.clone(), deletes: out.deletes.clone(), queries, lines }
}

/// Run `source` on the document's active scene: declare, then write objects, people, pins, shots and camera
/// keys for every changed name, remove the records of deleted names, frame again the shots framed from subjects
/// that changed, and store the declarations in the kernel block. Ids come from the block's counters. `probe`
/// answers rest heights and placements. On an error the caller's transaction drops every change.
/// A document of a human project is written as `human::eval_prepared` writes it with no prepared recipe.
pub fn eval(doc: &mut Document, source: &str, options: EvalOptions, probe: &dyn SceneProbe) -> KernelResult<EvalOutcome> {
	records::eval(doc, source, options, probe, None)
}

/// The scene as script: every var, def and declared name as last written, one statement per entry in
/// declaration order, then one comment line per record no script declared (`# not from a script: object
/// sculpt-k4 "lamp" at (1, 2)`), and one per name whose record was edited outside the script.
pub fn scene_as_script(doc: &Document) -> KernelResult<String> {
	Ok(script::scene_as_script(doc))
}

/// The declarations stored in the document's kernel block.
pub fn declarations_of(doc: &Document) -> Declarations {
	let block = doc.kernel_block();
	let same_as = doc
		.scene()
		.and_then(|s| s.path(&["stage", cc_doc::model::KERNEL_BLOCK_KEY, "names"]))
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.filter_map(|row| Some((row.get("name")?.as_str()?.to_string(), row.get("sameAs")?.as_str()?.to_string())))
		.collect();
	Declarations { names: block.names.into_iter().map(|n| (n.name, n.value, n.source)).collect(), vars: block.vars, macros: block.macros, same_as }
}

