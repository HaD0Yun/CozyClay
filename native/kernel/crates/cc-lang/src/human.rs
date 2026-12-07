//! What the scene language gains for human projects (CONTRACT-HUMAN.md, sections 3 and 4): rig people, parts of
//! any shape, the timeline's length, and body motion asked for in words. Lang lane.
//!
//! Contract skeleton: types and signatures are fixed; a body answers `NOT_BUILT` until the lang lane writes it.
//! Nothing here is called by `eval` yet, so box projects run exactly as before.

use cc_doc::model::Document;
use cc_doc::probe::SceneProbe;
use cc_doc::{KernelError, KernelResult, Value};

use crate::{Declarations, EvalOptions, EvalOutcome};

/// The words the language gains, all general (root rules 1, 2, 5): none names a thing, a motion or a scene.
pub const HUMAN_WORDS: [&str; 3] = ["part", "timeline", "motion"];

/// Where a motion ask stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskStatus {
	/// Written by an eval; the host has not answered.
	Asked,
	/// The host installed a motion for it.
	Installed,
	/// The host answered with no motion installed; `MotionAsk::result` says why.
	NotInstalled,
}

impl AskStatus {
	pub fn as_str(self) -> &'static str {
		match self {
			AskStatus::Asked => "asked",
			AskStatus::Installed => "installed",
			AskStatus::NotInstalled => "notInstalled",
		}
	}
	pub fn parse(text: &str) -> Option<AskStatus> {
		match text {
			"asked" => Some(AskStatus::Asked),
			"installed" => Some(AskStatus::Installed),
			"notInstalled" => Some(AskStatus::NotInstalled),
			_ => None,
		}
	}
}

/// A request for body motion in words, as the kernel block keeps it (`stage.kernel.asks[]`).
#[derive(Clone, Debug, PartialEq)]
pub struct MotionAsk {
	/// `motion-k<n>`
	pub id: String,
	/// The script name that declared it.
	pub name: String,
	/// The request, as written.
	pub words: String,
	/// The cast ids it names, in the script's order; empty: every rig figure.
	pub who: Vec<String>,
	/// The clip length it asks for, frames; none: the timeline's.
	pub frames: Option<u32>,
	pub status: AskStatus,
	/// The revision the ask was written at.
	pub revision: u64,
	/// What the host answered (`fulfil`): report, missing, frames, the motion run's name; none while asked.
	pub result: Option<Value>,
}

/// The asks of the active scene, in the order they were written.
pub fn asks_of(_doc: &Document) -> KernelResult<Vec<MotionAsk>> {
	Err(KernelError::not_built("cc_lang::human::asks_of"))
}

/// A thing whose parts the host must make into a recipe before the eval can write it: every declared thing with
/// a part that is not a plain box.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeNeed {
	/// The script name.
	pub name: String,
	/// The 1-based line of its statement.
	pub line: u32,
	/// `{ "version": 1, "parts": [...] }` as the script wrote the parts (CONTRACT-HUMAN.md 3.2).
	pub recipe: Value,
}

/// What the host must prepare for `source`: the recipes of the things it declares with parts of other shapes
/// than a box. No document is written (the `prepare` request).
pub fn needs_of(_source: &str, _before: &Declarations) -> KernelResult<Vec<RecipeNeed>> {
	Err(KernelError::not_built("cc_lang::human::needs_of"))
}

/// A recipe the host made from a `RecipeNeed` with the Studio's own functions, or its refusal.
#[derive(Clone, Debug, PartialEq)]
pub struct Prepared {
	pub name: String,
	/// `{ "recipe": {...}, "footprint": { "width", "depth" }, "height" }`, or `{ "error": text }`.
	pub answer: Value,
}

/// `crate::eval` for a script of a human project: the same transaction, with the prepared recipes of its things
/// that have other parts than plain boxes, rig people, `timeline` and `motion` (CONTRACT-HUMAN.md 3). A thing
/// that needs a recipe none was prepared for is `UNSUPPORTED` at its line.
pub fn eval_prepared(_doc: &mut Document, _source: &str, _options: EvalOptions, _probe: &dyn SceneProbe, _prepared: &[Prepared]) -> KernelResult<EvalOutcome> {
	Err(KernelError::not_built("cc_lang::human::eval_prepared"))
}
