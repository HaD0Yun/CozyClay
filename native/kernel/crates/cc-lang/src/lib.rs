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
use cc_doc::{Document, KernelError, KernelResult, Value};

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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EvalOptions {
	/// With `strict` a value the document model would clamp or drop is an error at its line; without it the
	/// clamped value lands and a note says so.
	pub strict: bool,
}

/// Run `source` against the declarations so far. No document is read or written. An error is
/// `ErrorCode::Script` with the 1-based line; `before` is not changed.
pub fn declare(_source: &str, _before: &Declarations) -> KernelResult<Declared> {
	Err(KernelError::not_built("cc_lang::declare"))
}

/// Run `source` on the document's active scene: declare, then write objects, people, pins, shots and camera
/// keys for every changed name, remove the records of deleted names, frame again the shots framed from subjects
/// that changed, and store the declarations in the kernel block. Ids come from the block's counters. `probe`
/// answers rest heights and placements. On an error the caller's transaction drops every change.
pub fn eval(_doc: &mut Document, _source: &str, _options: EvalOptions, _probe: &dyn SceneProbe) -> KernelResult<EvalOutcome> {
	Err(KernelError::not_built("cc_lang::eval"))
}

/// The scene as script: every var, def and declared name as last written, one statement per entry in
/// declaration order, then one comment line per record no script declared (`# not from a script: object
/// sculpt-k4 "lamp" at (1, 2)`), and one per name whose record was edited outside the script.
pub fn scene_as_script(_doc: &Document) -> KernelResult<String> {
	Err(KernelError::not_built("cc_lang::scene_as_script"))
}

/// The declarations stored in the document's kernel block.
pub fn declarations_of(doc: &Document) -> Declarations {
	let block = doc.kernel_block();
	Declarations { names: block.names.into_iter().map(|n| (n.name, n.value, n.source)).collect(), vars: block.vars, macros: block.macros }
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::model::Form;
	use cc_doc::ErrorCode;

	#[test]
	fn unbuilt_calls_answer_an_error_value() {
		assert_eq!(declare("a = box(1, 1, 1)", &Declarations::default()).unwrap_err().code, ErrorCode::NotBuilt);
		assert_eq!(scene_as_script(&Document::new_project(Form::Box)).unwrap_err().code, ErrorCode::NotBuilt);
		assert_eq!(declarations_of(&Document::new_project(Form::Box)), Declarations::default());
	}
}
