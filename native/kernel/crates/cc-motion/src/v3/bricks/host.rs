//! What the fill asks of its host, and the job the host steps. The JS fill took `compile: spec -> compileSpec result`
//! and `run: async feed -> { out, tokens }` as functions; here a fill asks for them through `Host`, and a `Job` answers
//! each ask from the answers the host has given so far. A fill is deterministic, so a job runs the fill from its start
//! on every step, answering the asks it has answers for, and stops at the first it has none for: the host computes that
//! one (compiles the spec, runs the network) and steps again. The heavy parts (the compile, the network) run once each.
use std::rc::Rc;

use super::model_io::Feed;
use super::{mat3, num, numf, vec3, Compiled, Group, State};
use cc_doc::Value;

/// What a fill asks the host for next.
#[derive(Clone, Debug, PartialEq)]
pub enum Need {
	/// Compile this spec (the motion3 compiler on the job's skeleton and scene).
	Compile(Value),
	/// Run the network on this feed.
	Run(Feed),
}

/// Why a fill stopped before its answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Stop {
	Need(Need),
	/// The JS fill threw: an Error with this message (and code when it had one).
	Thrown { code: Option<String>, message: String },
}
pub type R<T> = Result<T, Stop>;

pub fn thrown<T>(code: Option<&str>, message: impl Into<String>) -> R<T> {
	Err(Stop::Thrown { code: code.map(str::to_string), message: message.into() })
}

/// The network's answer: the raw output (64 x 366), the token count it chose, and the milliseconds the call took.
#[derive(Clone, Debug, PartialEq)]
pub struct RunOut {
	pub out: Rc<Vec<f64>>,
	pub tokens: f64,
	pub ms: f64,
}

/// The host of a fill: the compile and the network.
pub trait Host {
	fn compile(&mut self, spec: &Value) -> R<Rc<Compiled>>;
	fn run(&mut self, feed: &Feed) -> R<RunOut>;
}

/// One answer a host gave.
#[derive(Clone, Debug)]
pub enum Answer {
	Compiled(Rc<Compiled>),
	Run(RunOut),
}

impl Answer {
	/// A compile answer `{ baked, frames: [{ P, R }], groups: [{ kind, subject, first, last, worstFrame, count }] }`
	/// or a network answer `{ out: [...], tokens, ms }`.
	pub fn from_value(v: &Value) -> Result<Answer, String> {
		if let Some(out) = v.get("out") {
			let out = out.as_arr().ok_or("\"out\" is the network's output, a list of numbers")?.iter().map(num).collect();
			return Ok(Answer::Run(RunOut { out: Rc::new(out), tokens: numf(v, "tokens"), ms: v.get("ms").and_then(Value::as_f64).unwrap_or(0.0) }));
		}
		let frames = v.get("frames").and_then(Value::as_arr).ok_or("a compile answer is { baked, frames, groups } or a network answer { out, tokens, ms }")?;
		let frames = frames
			.iter()
			.map(|s| State { p: s.get("P").and_then(Value::as_arr).unwrap_or(&[]).iter().map(vec3).collect(), r: s.get("R").and_then(Value::as_arr).unwrap_or(&[]).iter().map(mat3).collect() })
			.collect();
		let groups = v
			.get("groups")
			.and_then(Value::as_arr)
			.unwrap_or(&[])
			.iter()
			.map(|g| Group {
				kind: g.get("kind").and_then(Value::as_str).unwrap_or("").to_string(),
				subject: g.get("subject").and_then(Value::as_str).unwrap_or("").to_string(),
				first: numf(g, "first"),
				last: numf(g, "last"),
				worst_frame: numf(g, "worstFrame"),
				count: g.get("count").and_then(Value::as_f64),
			})
			.collect();
		Ok(Answer::Compiled(Rc::new(Compiled { baked: v.get("baked").cloned().unwrap_or(Value::Obj(Vec::new())), frames, groups })))
	}
}

/// The host a job runs a fill on: its answers in the order the fill asked for them.
pub struct Replay<'a> {
	pub answers: &'a [Answer],
	pub at: usize,
}

impl Host for Replay<'_> {
	fn compile(&mut self, spec: &Value) -> R<Rc<Compiled>> {
		match self.answers.get(self.at) {
			None => Err(Stop::Need(Need::Compile(spec.clone()))),
			Some(Answer::Compiled(c)) => {
				self.at += 1;
				Ok(c.clone())
			}
			Some(Answer::Run(_)) => thrown(None, "the host answered a compile with a network answer"),
		}
	}
	fn run(&mut self, feed: &Feed) -> R<RunOut> {
		match self.answers.get(self.at) {
			None => Err(Stop::Need(Need::Run(feed.clone()))),
			Some(Answer::Run(r)) => {
				self.at += 1;
				Ok(r.clone())
			}
			Some(Answer::Compiled(_)) => thrown(None, "the host answered a network call with a compile"),
		}
	}
}

/// What one step of a job gives: the fill's answer, what it needs next, or its throw.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
	Done(Value),
	Need(Need),
	Thrown { code: Option<String>, message: String },
}

/// A fill the host steps: the fill (a function of its host) and the answers given so far.
pub struct Job {
	pub fill: Box<dyn Fn(&mut dyn Host) -> R<Value>>,
	pub answers: Vec<Answer>,
}

impl Job {
	pub fn new(fill: Box<dyn Fn(&mut dyn Host) -> R<Value>>) -> Job {
		Job { fill, answers: Vec::new() }
	}
	/// Runs the fill on the answers so far.
	pub fn step(&self) -> Step {
		let mut host = Replay { answers: &self.answers, at: 0 };
		match (self.fill)(&mut host) {
			Ok(v) => Step::Done(v),
			Err(Stop::Need(n)) => Step::Need(n),
			Err(Stop::Thrown { code, message }) => Step::Thrown { code, message },
		}
	}
}
