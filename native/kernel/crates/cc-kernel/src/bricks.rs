//! The MotionBricks fill (crate cc-motion, v3/bricks) for a host that runs the motion3 compile and the network: the
//! dev server's motion.fill route and the Smart Primitive runner. Needs no session.
//!
//! `bricks.fill { start: { policy, spec, skeleton, at?, auto?, targets?, footLock?, timing?, gate? } }` starts a fill
//! job; `bricks.fill { job, answer }` hands it the answer to what it asked for. Each call answers one of:
//!   `{ job, need: { compile: spec } }`  compile this spec (motion3 compileSpec on the job's skeleton and scene) and
//!                                       answer `{ baked, frames: [{ P, R }], groups: [{ kind, subject, first, last,
//!                                       worstFrame, count }] }` (out.baked, out.frames[f].s, qa.groups)
//!   `{ job, need: { run: feed } }`      run the network on the feed (`{ name: { data, dims, type } }`) and answer
//!                                       `{ out, tokens, ms }`
//!   `{ done: answer }`                  the fill's answer (fill.js fillSpec, fill-native.js fillSpecNative)
//!   `{ thrown: { code, message } }`     the fill refused (the JS's error words; code when the JS gave one)
//! policy: "fill" (fill.js, options at, auto, targets, footLock) or "native" (fill-native.js, options at, timing, gate).
//! skeleton: the compiler skeleton's `{ model, index, restWorldPos, restWorldRot, landmarks }`. `bricks.fill { job,
//! cancel: true }` drops a job.
//!
//! `bricks { op, args }` runs one function of the fill's data side on plain values (the Smart Primitive runner's
//! steps): somaFK, toCozyPoint, toSomaPoint, somaPose, poseAt, encodePoses, decodeMotion, correctMotion, frameChannels,
//! unwrapSeries, roundChannels, saneChannels, sparseKeys, joints.
use std::cell::RefCell;
use std::collections::HashMap;

use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_motion::v3::bricks::fill::{fill_spec, pose_at, sparse_keys, FillOpts, STEP};
use cc_motion::v3::bricks::fill_native::{fill_spec_native, NativeOpts};
use cc_motion::v3::bricks::fill_native_core::{correct_motion, sane_channels};
use cc_motion::v3::bricks::host::{Answer, Host, Job, Need, Step, R};
use cc_motion::v3::bricks::model_io::{decode_motion, encode_poses, Align};
use cc_motion::v3::bricks::{self as b, Dense, Pose, Skeleton, State};

fn invalid(message: &str, path: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, message).at_path(path)
}

thread_local! {
	static JOBS: RefCell<HashMap<u64, Job>> = RefCell::new(HashMap::new());
	static NEXT: RefCell<u64> = const { RefCell::new(0) };
}

fn start(params: &Value) -> KernelResult<Job> {
	let s = params.get("start").ok_or_else(|| invalid("\"start\" starts a fill, or \"job\" with \"answer\" steps one", "$.params"))?;
	let spec = s.get("spec").filter(|v| matches!(v, Value::Obj(_))).cloned().ok_or_else(|| invalid("\"spec\" is the motion spec to fill", "$.params.start.spec"))?;
	let sk = Skeleton::from_value(s.get("skeleton").ok_or_else(|| invalid("\"skeleton\" is the compiler skeleton", "$.params.start.skeleton"))?);
	let at = s.get("at").and_then(Value::as_f64);
	match s.get("policy").and_then(Value::as_str) {
		Some("fill") => {
			let opts = FillOpts {
				at,
				auto: s.get("auto").and_then(Value::as_bool) == Some(true),
				targets: if s.get("targets").and_then(Value::as_f64) == Some(4.0) { 4 } else { 1 },
				foot_lock_speed: s.get("footLock").and_then(Value::as_str) == Some("speed"),
			};
			Ok(Job::new(Box::new(move |host: &mut dyn Host| fill_spec(&spec, &sk, host, &opts))))
		}
		Some("native") => {
			let opts = NativeOpts { at, timing: s.get("timing").and_then(Value::as_str).unwrap_or("exact").to_string(), gate: s.get("gate").and_then(Value::as_bool) != Some(false) };
			Ok(Job::new(Box::new(move |host: &mut dyn Host| fill_spec_native(&spec, &sk, host, &opts))))
		}
		_ => Err(invalid("\"policy\" is fill or native", "$.params.start.policy")),
	}
}

fn answer_of(job: u64, step: Step) -> Value {
	match step {
		Step::Done(v) => Value::obj(vec![("done", v)]),
		Step::Need(Need::Compile(spec)) => Value::obj(vec![("job", Value::Num(job as f64)), ("need", Value::obj(vec![("compile", spec)]))]),
		Step::Need(Need::Run(feed)) => Value::obj(vec![("job", Value::Num(job as f64)), ("need", Value::obj(vec![("run", feed.to_value())]))]),
		Step::Thrown { code, message } => Value::obj(vec![("thrown", Value::obj(vec![("code", code.map(Value::Str).unwrap_or(Value::Null)), ("message", Value::Str(message))]))]),
	}
}

fn run_step(id: u64, job: &Job) -> Step {
	match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job.step())) {
		Ok(s) => s,
		Err(p) => Step::Thrown { code: None, message: format!("the fill panicked: {}", p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| format!("job {id}"))) },
	}
}

/// `bricks.fill`.
pub fn fill(params: &Value) -> KernelResult<Value> {
	let Some(id) = params.get("job").and_then(Value::as_f64).map(|n| n as u64) else {
		let job = start(params)?;
		let id = NEXT.with(|n| {
			*n.borrow_mut() += 1;
			*n.borrow()
		});
		let step = run_step(id, &job);
		if matches!(step, Step::Need(_)) {
			JOBS.with(|j| j.borrow_mut().insert(id, job));
		}
		return Ok(answer_of(id, step));
	};
	if params.get("cancel").and_then(Value::as_bool) == Some(true) {
		let had = JOBS.with(|j| j.borrow_mut().remove(&id)).is_some();
		return Ok(Value::obj(vec![("cancelled", Value::Bool(had))]));
	}
	let answer = Answer::from_value(params.get("answer").ok_or_else(|| invalid("\"answer\" answers what the job asked for", "$.params.answer"))?).map_err(|m| invalid(&m, "$.params.answer"))?;
	let step = JOBS.with(|j| {
		let mut jobs = j.borrow_mut();
		let job = jobs.get_mut(&id).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no fill job {id}")))?;
		job.answers.push(answer);
		Ok::<Step, KernelError>(run_step(id, job))
	})?;
	if !matches!(step, Step::Need(_)) {
		JOBS.with(|j| j.borrow_mut().remove(&id));
	}
	Ok(answer_of(id, step))
}

// ---- the stateless functions ----

fn pose_of(v: &Value) -> Pose {
	let list = |k: &str| v.get(k).and_then(Value::as_arr).unwrap_or(&[]).to_vec();
	Pose {
		root: v.get("root").filter(|r| r.as_arr().is_some()).map(b::vec3),
		p: list("P").iter().map(b::vec3).collect(),
		r: list("R").iter().map(b::mat3).collect(),
		contacts: v.get("contacts").and_then(Value::as_arr).filter(|a| a.len() == 4).map(|a| [0, 1, 2, 3].map(|i| b::num(&a[i]))),
	}
}
fn pose_val(p: &Pose) -> Value {
	let mut f = Vec::new();
	if let Some(r) = p.root {
		f.push(("root", b::v_val(r)));
	}
	f.push(("R", Value::Arr(p.r.iter().map(b::m_val).collect())));
	f.push(("P", Value::Arr(p.p.iter().map(|q| b::v_val(*q)).collect())));
	if let Some(c) = p.contacts {
		f.push(("contacts", Value::Arr(c.iter().map(|x| Value::Num(*x)).collect())));
	}
	Value::obj(f)
}
fn state_of(v: &Value) -> State {
	let list = |k: &str| v.get(k).and_then(Value::as_arr).unwrap_or(&[]).to_vec();
	State { p: list("P").iter().map(b::vec3).collect(), r: list("R").iter().map(b::mat3).collect() }
}
fn points(v: &Value) -> Vec<b::V> {
	v.as_arr().unwrap_or(&[]).iter().map(b::vec3).collect()
}
fn rows(v: &Value) -> Vec<b::Channels> {
	v.as_arr().unwrap_or(&[]).iter().map(b::row_of).collect()
}
fn rows_val(r: &[b::Channels]) -> Value {
	Value::Arr(r.iter().map(b::row_val).collect())
}
fn r_value(r: R<Value>) -> KernelResult<Value> {
	r.map_err(|e| match e {
		cc_motion::v3::bricks::host::Stop::Thrown { message, .. } => KernelError::new(ErrorCode::InvalidArgument, message),
		cc_motion::v3::bricks::host::Stop::Need(_) => KernelError::new(ErrorCode::InvalidArgument, "this function needs no host"),
	})
}

/// `bricks { op, args }`.
pub fn call(params: &Value) -> KernelResult<Value> {
	let op = params.get("op").and_then(Value::as_str).ok_or_else(|| invalid("\"op\" names the function", "$.params.op"))?;
	let null = Value::Null;
	let args = params.get("args").and_then(Value::as_arr).unwrap_or(&[]);
	let arg = |i: usize| args.get(i).unwrap_or(&null);
	Ok(match op {
		"joints" => Value::obj(vec![("joints", Value::Arr(b::SOMA_JOINTS.iter().map(|n| Value::str(*n)).collect())), ("step", Value::Num(STEP))]),
		"somaFK" => Value::Arr(b::soma_fk(b::vec3(arg(0)), &arg(1).as_arr().unwrap_or(&[]).iter().map(b::mat3).collect::<Vec<_>>()).into_iter().map(b::v_val).collect()),
		"toCozyPoint" => b::v_val(b::to_cozy_point(b::vec3(arg(0)))),
		"toSomaPoint" => b::v_val(b::to_soma_point(b::vec3(arg(0)))),
		"somaPose" => r_value(cc_motion::v3::bricks::fill::soma_of(&Skeleton::from_value(arg(0)), &state_of(arg(1))).map(|p| pose_val(&p)))?,
		"poseAt" => {
			let frames: Vec<State> = arg(1).as_arr().unwrap_or(&[]).iter().map(state_of).collect();
			let mut cache = HashMap::new();
			r_value(pose_at(&Skeleton::from_value(arg(0)), &frames, &mut cache, b::num(arg(2))).map(|p| pose_val(&p)))?
		}
		"encodePoses" => {
			let poses: Vec<Pose> = arg(0).as_arr().unwrap_or(&[]).iter().map(pose_of).collect();
			if poses.len() < 5 {
				return Err(invalid("encodePoses takes 4 context and 1 to 4 target poses", "$.params.args"));
			}
			let tokens: Vec<i64> = arg(1).as_arr().unwrap_or(&[]).iter().filter_map(Value::as_f64).map(|t| t as i64).collect();
			let (feed, align) = encode_poses(&poses, &tokens);
			Value::obj(vec![("feed", feed.to_value()), ("align", Value::obj(vec![("Ap", b::v_val(align.ap)), ("AR", b::m_val(&align.ar))]))])
		}
		"decodeMotion" => {
			let out: Vec<f64> = arg(0).as_arr().unwrap_or(&[]).iter().map(b::num).collect();
			let align = Align { ap: b::vec3(arg(2).get("Ap").unwrap_or(&null)), ar: b::mat3(arg(2).get("AR").unwrap_or(&null)) };
			Value::Arr(decode_motion(&out, b::num(arg(1)), &align).iter().map(pose_val).collect())
		}
		"correctMotion" => {
			let motion: Vec<Pose> = arg(0).as_arr().unwrap_or(&[]).iter().map(pose_of).collect();
			Value::Arr(correct_motion(&motion, &pose_of(arg(1)), &pose_of(arg(2))).iter().map(pose_val).collect())
		}
		"frameChannels" => b::row_val(&b::frame_channels(&points(arg(0)))),
		"unwrapSeries" => {
			let mut frames = rows(arg(0));
			let from = (!arg(1).is_null()).then(|| b::row_of(arg(1)));
			b::unwrap_series(&mut frames, from.as_ref());
			rows_val(&frames)
		}
		"roundChannels" => b::row_val(&b::round_channels(&b::row_of(arg(0)))),
		"saneChannels" => {
			let mut row = b::row_of(arg(0));
			sane_channels(&mut row);
			b::row_val(&row)
		}
		"sparseKeys" => {
			let dense = Dense { rows: rows(arg(0)), holds: None };
			let gap = match arg(2) {
				Value::Str(s) => s.clone(),
				v => v.to_json(),
			};
			Value::Arr(sparse_keys(&dense, b::num(arg(1)), &gap, args.get(3).and_then(Value::as_f64).unwrap_or(1.0)))
		}
		_ => return Err(invalid("\"op\" is one of somaFK, toCozyPoint, toSomaPoint, somaPose, poseAt, encodePoses, decodeMotion, correctMotion, frameChannels, unwrapSeries, roundChannels, saneChannels, sparseKeys, joints", "$.params.op")),
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn a_job_asks_for_a_compile_and_refuses_an_adapted_rig() {
		let spec = parse(r#"{"schema":"cozyclay.motion-spec.v1","keys":[{"f":0,"set":{"yaw":0}},{"f":30,"set":{"yaw":90}}]}"#).unwrap();
		let start = |model: &str| Value::obj(vec![("start", Value::obj(vec![("policy", Value::str("fill")), ("spec", spec.clone()), ("skeleton", Value::obj(vec![("model", Value::str(model))]))]))]);
		let refused = fill(&start("my-rig")).unwrap();
		assert_eq!(refused.get("thrown").and_then(|t| t.get("code")).and_then(Value::as_str), Some("TARGET_NOT_READY"));
		// auto off: no pass-through, the first gap compiles the spec as it stands
		let asked = fill(&start("x-bot-tpose")).unwrap();
		let job = asked.get("job").cloned().unwrap();
		assert!(asked.get("need").and_then(|n| n.get("compile")).is_some(), "{}", asked.to_json());
		// yaw 0 against 90 is no hold, but no foot is keyed: the gap is unsafe and skipped; then the spans compile
		let compiled = parse(r#"{"baked":{"root":[]},"frames":[],"groups":[]}"#).unwrap();
		let step = fill(&Value::obj(vec![("job", job.clone()), ("answer", compiled.clone())])).unwrap();
		assert!(step.get("need").and_then(|n| n.get("compile")).is_some(), "{}", step.to_json());
		let done = fill(&Value::obj(vec![("job", job), ("answer", compiled)])).unwrap();
		let out = done.get("done").unwrap();
		assert_eq!(out.get("calls").and_then(Value::as_f64), Some(0.0));
		assert_eq!(out.get("skipped").unwrap().to_json(), r#"[{"f":[0,30],"reason":"unsafe_gap"}]"#);
	}

	#[test]
	fn the_plain_functions_answer() {
		let j = call(&parse(r#"{"op":"joints"}"#).unwrap()).unwrap();
		assert_eq!(j.get("joints").and_then(Value::as_arr).map(|a| a.len()), Some(30));
		let p = call(&parse(r#"{"op":"toSomaPoint","args":[[0,0.0214,0]]}"#).unwrap()).unwrap();
		assert_eq!(p.to_json(), "[0,0,0]");
		let keys = call(&parse(r#"{"op":"sparseKeys","args":[[{"yaw":0},{"yaw":30},{"yaw":0}],5,"vault",0.15]}"#).unwrap()).unwrap();
		assert_eq!(keys.as_arr().map(|k| k.len()), Some(1));
		assert!(call(&parse(r#"{"op":"nothing"}"#).unwrap()).is_err());
	}
}
