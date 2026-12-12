//! What the scene language gains for human projects (CONTRACT-HUMAN.md, sections 3 and 4): rig people, parts of
//! any shape, the timeline's length, and body motion asked for in words. Lang lane.
//!
//! In a box project none of this is reached: the three names are no words there, so a box script runs as before.

use cc_doc::model::{Document, KERNEL_BLOCK_KEY};
use cc_doc::probe::SceneProbe;
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};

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
	/// The cast rows whose take the answer set, each with that take's `takeId` (none when the take carries none):
	/// written by `fulfil` from the document, so what the kernel later says of this motion's takes is read from
	/// records, not from the host's words. Empty while asked and when nothing was installed.
	pub took: Vec<(String, Option<String>)>,
}

/// The asks of the active scene, in the order they were written.
pub fn asks_of(doc: &Document) -> KernelResult<Vec<MotionAsk>> {
	let rows = crate::records::stored_asks(doc).unwrap_or_default();
	rows.iter().map(ask_of).collect()
}

fn ask_of(row: &Value) -> KernelResult<MotionAsk> {
	let bad = |what: &str| KernelError::new(ErrorCode::InvalidDocument, format!("stage.kernel.asks: {what}"));
	let text = |k: &str| row.get(k).and_then(Value::as_str).map(str::to_string);
	Ok(MotionAsk {
		id: text("id").ok_or_else(|| bad("an ask needs an id"))?,
		name: text("name").unwrap_or_default(),
		words: text("words").unwrap_or_default(),
		who: row.get("who").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
		frames: row.get("frames").and_then(Value::as_finite).filter(|n| *n >= 1.0).map(|n| n as u32),
		status: row.get("status").and_then(Value::as_str).and_then(AskStatus::parse).ok_or_else(|| bad("an ask's status is asked, installed or notInstalled"))?,
		revision: row.get("revision").and_then(Value::as_finite).filter(|n| *n >= 0.0).map(|n| n as u64).unwrap_or(0),
		result: row.get("result").cloned(),
		took: row.get("took").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|t| Some((t.get("id")?.as_str()?.to_string(), t.get("takeId").and_then(Value::as_str).map(str::to_string)))).collect(),
	})
}

/// The id a saved take carries (`motionTake.takeId`), none when the row has no take or the take no id.
pub fn take_id(doc: &Document, character_id: &str) -> Option<String> {
	doc.character_value(character_id).and_then(|row| row.path(&["motionTake", "takeId"])).and_then(Value::as_str).map(str::to_string)
}

/// The cast rows that still hold the take the ask `asks[at]` installed, in the order it set them. A row holds it
/// while the row is in the cast with a take whose `takeId` is the one written at the install; for a take without an
/// id, while no later installed ask set a take on that row. A motion asked later for the same person replaces the
/// take (a take fills its body's whole motion, CONTRACT-HUMAN.md 3.4), and then the earlier ask holds none.
pub fn live_takes(doc: &Document, asks: &[MotionAsk], at: usize) -> Vec<String> {
	let Some(ask) = asks.get(at) else { return Vec::new() };
	let has_take = |id: &str| doc.character_value(id).and_then(|row| row.get("motionTake")).map(|t| !t.is_null()).unwrap_or(false);
	ask.took
		.iter()
		.filter(|(id, take)| {
			has_take(id)
				&& match take {
					Some(take) => take_id(doc, id).as_deref() == Some(take.as_str()),
					None => !asks[at + 1..].iter().any(|later| later.status == AskStatus::Installed && later.took.iter().any(|(other, _)| other == id)),
				}
		})
		.map(|(id, _)| id.clone())
		.collect()
}

impl MotionAsk {
	/// The JSON form the kernel block stores (CONTRACT-HUMAN.md 4.1).
	pub fn to_value(&self) -> Value {
		let mut fields = vec![
			("id", Value::str(self.id.clone())),
			("name", Value::str(self.name.clone())),
			("words", Value::str(self.words.clone())),
			("who", Value::Arr(self.who.iter().map(|w| Value::str(w.clone())).collect())),
			("frames", self.frames.map(|f| Value::num(f as f64)).unwrap_or(Value::Null)),
			("status", Value::str(self.status.as_str())),
			("revision", Value::num(self.revision as f64)),
		];
		if !self.took.is_empty() {
			fields.push(("took", Value::Arr(self.took.iter().map(|(id, take)| Value::obj(vec![("id", Value::str(id.clone())), ("takeId", take.clone().map(Value::Str).unwrap_or(Value::Null))])).collect())));
		}
		if let Some(result) = &self.result {
			fields.push(("result", result.clone()));
		}
		Value::obj(fields)
	}
}

/// How the ask `asks[at]` stands, read from the document: `asked, not made yet`, `installed, <n> frames` (n: the
/// longest take among the rows that still hold a take it set), `installed, its take since replaced or removed`
/// (no row holds one), or `not installed: <the host's text on one line>`. `inspect` ends a motion's line with it,
/// and an eval that declares an answered motion again with the same request says it.
pub fn ask_state(doc: &Document, asks: &[MotionAsk], at: usize) -> String {
	let Some(ask) = asks.get(at) else { return "no ask".to_string() };
	match ask.status {
		AskStatus::Asked => "asked, not made yet".to_string(),
		AskStatus::NotInstalled => format!("not installed: {}", ask.result.as_ref().and_then(|r| r.get("notInstalled")).and_then(Value::as_str).unwrap_or("the host gave no reason").split_whitespace().collect::<Vec<_>>().join(" ")),
		AskStatus::Installed => {
			let frames = live_takes(doc, asks, at).iter().filter_map(|id| doc.character_value(id)).filter_map(|row| row.path(&["motionTake", "spec", "frames"]).and_then(Value::as_finite)).fold(None, |m: Option<f64>, f| Some(m.map_or(f, |m| m.max(f))));
			match frames {
				Some(f) => format!("installed, {} frames", cc_doc::json::fmt_number(f)),
				None => "installed, its take since replaced or removed".to_string(),
			}
		}
	}
}

/// Write the asks back into the active scene's kernel block (the host's answer to one of them, `fulfil`).
pub fn set_asks(doc: &mut Document, asks: &[MotionAsk]) -> KernelResult<()> {
	let stage = doc.scene_mut().and_then(|s| s.get_mut("stage")).ok_or_else(|| KernelError::new(ErrorCode::InvalidDocument, "the scene has no stage"))?;
	if stage.get(KERNEL_BLOCK_KEY).and_then(Value::as_obj).is_none() {
		return Err(KernelError::new(ErrorCode::NotFound, "the scene has no kernel block: no motion was asked here"));
	}
	if let Some(block) = stage.get_mut(KERNEL_BLOCK_KEY) {
		block.set("asks", Value::Arr(asks.iter().map(MotionAsk::to_value).collect()));
	}
	Ok(())
}

/// What `reframe_after_install` did: the shots framed again, by script name, and one note per shot that could not
/// be framed (its camera stays).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Reframed {
	pub shots: Vec<String>,
	pub notes: Vec<String>,
}

/// After a motion was installed on the cast rows `took`: frame again, from its own declared intent and at its
/// first frame, every shot a script framed from a size word whose subjects include one of those rows. An installed
/// take puts its body elsewhere at that frame than the body stood when the shot was framed, which is a change of
/// the people the shot is framed from, as a person an eval moved is (CONTRACT.md 6.3). Fixed cameras and shots a
/// page edited are left as they are. The caller runs it in the install's transaction.
pub fn reframe_after_install(doc: &mut Document, probe: &dyn SceneProbe, took: &[String]) -> KernelResult<Reframed> {
	let (shots, notes) = crate::records::reframe_after_install(doc, probe, took)?;
	Ok(Reframed { shots, notes })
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
pub fn needs_of(source: &str, before: &Declarations) -> KernelResult<Vec<RecipeNeed>> {
	let mut state = crate::state_of(before);
	state.human = true;
	let run = crate::run::run_script(source, &state).map_err(crate::script_error)?;
	let mut out = Vec::new();
	for name in &run.touched {
		let Some(d) = run.decls.get(name) else { continue };
		if let crate::value::Rec::Thing(t) = &*d.value {
			if crate::records::needs_recipe(t) {
				out.push(RecipeNeed { name: name.clone(), line: d.line, recipe: crate::records::written_recipe(t) });
			}
		}
	}
	Ok(out)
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
pub fn eval_prepared(doc: &mut Document, source: &str, options: EvalOptions, probe: &dyn SceneProbe, prepared: &[Prepared]) -> KernelResult<EvalOutcome> {
	crate::run::shapes::with_answers(prepared, || crate::records::eval(doc, source, options, probe, Some(prepared)))
}
