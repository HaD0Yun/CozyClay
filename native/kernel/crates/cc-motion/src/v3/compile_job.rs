//! src/motion3/compile-job.js: one motion compile as a job of plain data, the same in the compile worker and on the
//! calling thread: the rig by model name (an adapted rig's JSON rides along and is registered first: rigs/posted.rs),
//! the motion scene (scene.rs motion_scene of the editor's objects), the spec as sent, and what to do with it (probes,
//! checks, lenient, repair, bake). The answer is plain data: QA, observations, the stored spec, and the baked take when
//! asked. The hint patches QA offers are compiled first (hint_check.rs). A refusal is a `JobError` with a code
//! (INVALID_ARGUMENT, MOTION_SPEC_INVALID turned into it), which the client turns back into the Studio's protocol error.
//!
//! src/motion3/compile-worker.js (11 lines) has no module here: it is the browser worker that runs these jobs off the
//! page's main thread (`jobServer`: one job at a time in arrival order, answered with `answerOf`, its typed arrays
//! transferred; the first job waits for the collision-body preload). The kernel runs a job where it is called, so only
//! `answer_of` (the worker's answer to one { id, job }) is kept. compile-job.js `fresh` (literal copies so V8 runs the
//! compiler at full speed) and `buffersOf` (the transfer list) are the worker's and have no use here.
use super::edit_lanes::{CompiledOut, Lanes};
use super::edit_vals::{arr, entries, get, truthy};
use super::hint_check::check_hints;
use super::install_verdict::install_verdict;
use super::people::kept_people;
use super::pipeline::{compile_spec, lift_request, CompileOpts, CompileResult};
use super::repair::{repair_spec, RepairOpts};
use super::rigs::index::skeleton_for;
use super::rigs::posted::{ensure_rig, is_built_in_rig};
use super::take::bake_take;
use super::thin::thin_spec;
use cc_doc::json::Value;
use std::cell::RefCell;
use std::collections::HashMap;

const TIMELINE_FPS: f64 = 24.0;
const HINT_LIMIT_MS: f64 = 20000.0;
const SPEC_INVALID: &str = "MOTION_SPEC_INVALID";

/// A refused or failed job: the Error the JS throws ({ message, code, name }).
#[derive(Clone, Debug, PartialEq)]
pub struct JobError {
	pub message: String,
	pub code: Option<String>,
}

impl JobError {
	/// `asArgument`: a MOTION_SPEC_INVALID message becomes INVALID_ARGUMENT with the message after the prefix; any other
	/// message stays as it is, with no code.
	pub fn of(message: String) -> JobError {
		match message.strip_prefix(SPEC_INVALID) {
			Some(rest) => JobError { message: rest.strip_prefix(':').unwrap_or(rest).trim_start_matches(super::jsv::js_space).to_string(), code: Some("INVALID_ARGUMENT".into()) },
			None => JobError { message, code: None },
		}
	}
	/// The worker's error answer: { message, code, name }.
	pub fn to_value(&self) -> Value {
		Value::obj(vec![("message", Value::str(self.message.clone())), ("code", self.code.clone().map_or(Value::Null, Value::str)), ("name", Value::str("Error"))])
	}
}

/// `{ fps: 24, ...spec }`.
fn with_fps(spec: &Value) -> Value {
	let mut out = Value::obj(vec![("fps", Value::Num(TIMELINE_FPS))]);
	for (k, v) in entries(spec) {
		out.set(k, v.clone());
	}
	out
}

fn num_or(v: Option<&Value>) -> Option<f64> {
	v.filter(|x| !x.is_null()).and_then(Value::as_f64)
}

/// `runCompileJob({ model, rigs?, scene, spec, probes?, checks?, lenient?, repair?, installing?, ifCleanOver?, thin?,
/// protect?, bake?, hintLimitMs?, thinLimitMs? })` -> { stored, qa, observations, used, fixed, search, timeline,
/// probes?, notes?, ms (+ repair: its wall ms), frameCount, label, authored, repair?, thinned?, take? }.
/// rigs: { model: rig JSON } of every adapted rig the job reads, registered first (ensure_rig: unless they already
/// are). installing: the compile installs, so it thins its keys (thin.rs) unless thin is false; protect: frames never
/// thinned. ifCleanOver: install "ifClean": the installed take's { groups } (null when none is on); a repaired result
/// that would not go on over it (install_verdict.rs) is not thinned. bake: { position, yaw, prompt? } bakes the final
/// result's take (prompt: given, else the final spec's label). hintLimitMs: the job's time after which hint patches are
/// no longer compiled (default HINT_LIMIT_MS). thinLimitMs: the thinning's own time limit.
pub fn run_compile_job<L: Lanes>(l: &L, job: &Value) -> Result<Value, JobError> {
	run_compile_job_with(l, job, &mut |_| Vec::new())
}

/// `run_compile_job` with `more`: fields the caller reads from the final result and adds at the end of the answer (the
/// kernel's QA flagged on the compile's own frames: the worker's answer crosses as plain data, where the JS caller read
/// the take). The answer also says `framesAuto: true` when the stored spec is the compile's own spec resolved from
/// frames: "auto" (spec-store.js markFramesAuto, which a mark on the object cannot carry across a call).
pub fn run_compile_job_with<L: Lanes>(l: &L, job: &Value, more: &mut dyn FnMut(&CompileResult<L::Out>) -> Vec<(&'static str, Value)>) -> Result<Value, JobError> {
	for (id, rig) in entries(get(job, "rigs")) {
		ensure_rig(id, rig).map_err(|message| JobError { message, code: is_built_in_rig(id).then(|| "INVALID_ARGUMENT".to_string()) })?;
	}
	let model = super::edit_vals::text(get(job, "model"));
	let sk = skeleton_for(&model).ok_or_else(|| JobError { message: format!("{model} has no rig motion3 can drive"), code: None })?;
	let scene = get(job, "scene");
	let lenient = truthy(get(job, "lenient"));
	let repair = get(job, "repair");
	let sent_probes = job.get("probes").filter(|p| !p.is_null()).cloned();
	// what the agent wrote (#1083), then the spec with what it left to the compiler filled in (auto-spec.rs): repair and
	// thinning patch that one
	let asked = get(job, "spec");
	let authored = super::auto_spec::authored_of(asked);
	let asked = l.auto_spec(asked, &sk);
	let opts = CompileOpts { checks: truthy(get(job, "checks")).then(|| get(job, "checks").clone()), lenient, probes: None };
	// spec.probes and bare moved ids are lifted before fps is filled in, so the specId stays the spec's own
	let lifted = |s: &Value| lift_request(l, s, sent_probes.as_ref());
	let once = |s: &Value| -> Result<CompileResult<L::Out>, String> {
		let (spec, probes) = lifted(s);
		if spec.get("fps").is_some_and(|f| f.as_f64() != Some(TIMELINE_FPS)) {
			return Err(format!("{SPEC_INVALID}: spec.fps must be 24, the timeline rate."));
		}
		compile_spec(l, &with_fps(&spec), &sk, scene, &CompileOpts { probes, ..opts.clone() })
	};
	// the spec stored: the compile's own, or the spec as sent where the compile kept it (r.spec === sent)
	let stored_of = |s: &Value, r: &CompileResult<L::Out>| {
		let (spec, _) = lifted(s);
		if r.spec == with_fps(&spec) {
			spec
		} else {
			r.spec.clone()
		}
	};
	// repair patches address the stored spec, so a repair starts from it corrected (correct.rs), and says what was
	let mut corrected: Vec<String> = Vec::new();
	let start = if truthy(repair) && !lenient { l.prepare_spec(&asked, &sk, scene, &mut corrected, &mut Vec::new()).map_err(JobError::of)? } else { asked.clone() };
	// every compile's QA by its spec, so a hint patch repair already tried is not compiled again (hint_check.rs)
	let seen: RefCell<HashMap<String, Value>> = RefCell::new(HashMap::new());
	let measured = |s: &Value| -> Result<CompileResult<L::Out>, String> {
		let r = once(s)?;
		seen.borrow_mut().insert(s.to_json(), r.qa.clone());
		Ok(r)
	};
	let t0 = l.now_ms();
	let (spec, result, repaired) = if truthy(repair) {
		let ropts = RepairOpts {
			rounds: repair.get("rounds").cloned(),
			limit_ms: num_or(repair.get("limitMs")),
			unless: match repair.get("unless") {
				Some(Value::Arr(u)) => Some(u.iter().map(super::edit_vals::text).collect()),
				_ => None,
			},
		};
		let r = repair_spec(l, &start, &ropts, &mut |s: &Value| measured(s)).map_err(JobError::of)?;
		(r.spec, r.result, Some(r.repair))
	} else {
		(asked.clone(), measured(&asked).map_err(JobError::of)?, None)
	};
	// repair.ms: the repair's own wall time (before thinning)
	let repair_ms = if truthy(repair) { crate::math::round(l.now_ms() - t0) } else { 0.0 };
	// key thinning (thin.rs): an installing compile drops the free-span keys QA does not miss; thin: false opts out;
	// install "ifClean" over a take this one does not beat: it is not installed, so it is not thinned either
	let stays_off = job.get("ifCleanOver").is_some() && !truthy(get(&install_verdict(job.get("ifCleanOver"), &result.qa), "wanted"));
	let thin_on = truthy(get(job, "installing")) && job.get("thin") != Some(&Value::Bool(false)) && !lenient && !stays_off;
	let protect: Vec<f64> = arr(get(job, "protect")).iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect();
	let (spec, mut r, thinned) = if thin_on {
		match thin_spec(l, &spec, result, &mut |s: &Value| measured(s), &protect, num_or(job.get("thinLimitMs"))) {
			Ok(t) => (t.spec, t.result, Some(t.thinned)),
			Err(result) => (spec, result, None),
		}
	} else {
		(spec, result, None)
	};
	// a hint's patch is offered only when its compile helped (hint_check.rs), and only by a compile that repairs: repair
	// has compiled most of the patches already (seen); past hintLimitMs since the job began a patch not compiled yet is
	// dropped
	if truthy(repair) {
		let limit = num_or(job.get("hintLimitMs")).unwrap_or(HINT_LIMIT_MS);
		let mut compile = |s: &Value| -> Result<Option<Value>, String> {
			if let Some(qa) = seen.borrow().get(&s.to_json()) {
				return Ok(Some(qa.clone()));
			}
			if l.now_ms() - t0 > limit {
				return Ok(None);
			}
			measured(s).map(|r| Some(r.qa)).map_err(|e| JobError::of(e).message)
		};
		check_hints(l, &spec, &mut r.qa, &mut compile);
	} else if let Some(Value::Arr(groups)) = r.qa.get_mut("groups") {
		for g in groups {
			g.remove("patch");
		}
	}
	// ms.repair: the whole repair's wall time, so a sweep that repairs every variant shows what it costs
	let stored = stored_of(&spec, &r);
	let label = match get(&spec, "label") {
		Value::Null => Value::Null,
		v => v.clone(),
	};
	let mut ms = r.ms.clone();
	if repaired.is_some() {
		ms.set("repair", Value::Num(crate::math::round(l.now_ms() - t0)));
	}
	let bake = get(job, "bake");
	let take = truthy(bake).then(|| {
		let mut placement = Vec::new();
		for k in ["position", "yaw"] {
			if let Some(v) = bake.get(k) {
				placement.push((k, v.clone()));
			}
		}
		let prompt = match if bake.get("prompt").is_some() { get(bake, "prompt") } else { &label } {
			Value::Null => Value::str(""),
			p => p.clone(),
		};
		let mut take = bake_take(l, &sk, &r.out, Some(&Value::obj(placement)), vec![("spec".into(), stored.clone()), ("prompt".into(), prompt)]);
		// a person anchor's joints (and the bodies fix.person pushed an arm out of) ride with the take, so its saved
		// source compiles the same without the others' takes (people.rs)
		if let Some(people) = kept_people(scene, &Value::Arr(vec![r.expanded.clone(), stored.clone()]), Some(&r.out)) {
			take.meta.push(("people".into(), people));
		}
		take
	});
	let mut out: Vec<(&str, Value)> = vec![
		("stored", stored),
		("qa", r.qa.clone()),
		("observations", r.observations.clone()),
		("used", r.used.clone()),
		("fixed", r.fixed.clone()),
		("search", r.search.clone()),
		("timeline", r.timeline.clone()),
	];
	if let Some(p) = &r.probes {
		out.push(("probes", p.clone()));
	}
	if !r.notes.is_empty() || !corrected.is_empty() {
		let all: Vec<Value> = corrected.iter().chain(r.notes.iter()).map(|n| Value::str(n.clone())).collect();
		out.push(("notes", Value::Arr(all)));
	}
	out.push(("ms", ms));
	out.push(("frameCount", Value::Num(r.out.frame_count() as f64)));
	out.push(("label", label));
	out.push(("authored", authored));
	if let Some(mut rep) = repaired {
		rep.set("ms", Value::Num(repair_ms));
		out.push(("repair", rep));
	}
	if let Some(t) = thinned {
		out.push(("thinned", t));
	}
	if let Some(t) = take {
		out.push(("take", t.to_value()));
	}
	// the mark rides on the compile's own spec only (stored_of: not the spec as sent)
	if r.frames_auto && r.spec != with_fps(&lifted(&spec).0) {
		out.push(("framesAuto", Value::Bool(true)));
	}
	out.extend(more(&r));
	Ok(Value::obj(out))
}

/// `answerOf({ id, job })`: the worker's answer: { id, value } or { id, error: { message, code, name } }.
pub fn answer_of<L: Lanes>(l: &L, id: &Value, job: &Value) -> Value {
	match run_compile_job(l, job) {
		Ok(value) => Value::obj(vec![("id", id.clone()), ("value", value)]),
		Err(e) => Value::obj(vec![("id", id.clone()), ("error", e.to_value())]),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::edit_lanes::tests::Fake;
	use cc_doc::json::parse;

	#[test]
	fn a_refusal_is_an_invalid_argument() {
		let e = JobError::of("MOTION_SPEC_INVALID: spec.frames must be a number".into());
		assert_eq!(e, JobError { message: "spec.frames must be a number".into(), code: Some("INVALID_ARGUMENT".into()) });
		assert_eq!(JobError::of("RIG broke".into()).code, None);
		let job = parse(r#"{"model":"x-bot-tpose","scene":{},"spec":{"fps":30,"frames":10}}"#).unwrap();
		let a = answer_of(&Fake::default(), &Value::Num(3.0), &job);
		assert_eq!(a.to_json(), r#"{"id":3,"error":{"message":"spec.fps must be 24, the timeline rate.","code":"INVALID_ARGUMENT","name":"Error"}}"#);
		let job = parse(r#"{"model":"x-bot-tpose","rigs":{"x-bot-tpose":{}},"scene":{},"spec":{}}"#).unwrap();
		assert_eq!(run_compile_job(&Fake::default(), &job).unwrap_err().code.as_deref(), Some("INVALID_ARGUMENT"));
	}

	#[test]
	fn a_plain_compile_answers_its_stored_spec() {
		let job = parse(r#"{"model":"x-bot-tpose","scene":{"objects":{}},"spec":{"schema":"cozyclay.motion-spec.v1","frames":10,"label":"wave","keys":[{"f":0,"set":{"yaw":0}}]}}"#).unwrap();
		let v = run_compile_job(&Fake::default(), &job).unwrap();
		assert_eq!(get(&v, "stored").to_json(), r#"{"schema":"cozyclay.motion-spec.v1","frames":10,"label":"wave","keys":[{"f":0,"set":{"yaw":0}}]}"#);
		assert_eq!(get(&v, "label"), &Value::str("wave"));
		assert_eq!(get(&v, "authored").to_json(), r#"{"keys":1,"values":1,"byChannel":{"yaw":1}}"#);
		assert_eq!(get(get(&v, "qa"), "ok"), &Value::Bool(true));
		assert!(v.get("repair").is_none() && v.get("take").is_none() && v.get("notes").is_none());
	}
}
