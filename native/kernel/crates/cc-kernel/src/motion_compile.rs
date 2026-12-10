//! The motion compile and the reads of the motion actions that compile, on the v3 port with its real seams
//! (cc-motion v3 bound: `Ports`, `Compiled`). `motion.v3.<name>` methods (motion_v3.rs passes these names here):
//!
//!   compileJob { job }                     -> { value } | { error: { message, code, name } }: compile-job.js
//!                                             runCompileJob; job.flag adds `flagged`: the QA with every group flagged
//!                                             blocking or warning (qa/blocking.js markBlocking, read on the compile's
//!                                             own frames) and its blocking count
//!   compileTake { source }                 -> the installed take of a saved source (take-source.js compileTakeSource;
//!                                             a raw source is the caller's), or null
//!   ensureRig { model, rig }               -> { ok }: rigs/posted.js ensureRig in this module's rig table
//!   describe { topic?, name? }             -> describe.js describe
//!   describeMany { asks }                  -> describe.js describeMany
//!   keyObject { spec, scene, args, model, size? } -> { spec, keyed }: key-edit.js keyObject over the spec's skill
//!                                             objects (skills expandUse, lenient, on the rig at that size)
//!   expandUse { spec, scene, model, size?, lenient?, auto? } -> { spec, used }: skills/index.js expandUse on model's rig
//!                                             at body size `size`
//!   normalizeCompileArgs { args }          -> { args }: lenient.js normalizeCompileArgs
//!   peopleOf { characters, selfId, takes } -> { people }: people.js peopleOf (takes: id -> installed take; a
//!                                             character's bodyScale, when given, is the page's figure.js bodyScale)
//!   bricksCompile { model, scene, spec }   -> what a compile answers the MotionBricks fill (bricks.fill need.compile):
//!                                             { baked, frames: [{ P, R }], groups } of compileSpec(spec, { sk, scene })
//!   solePoints { model, P, R, side }       -> { heel, ball, tip }: qa/geometry.js solePoints of the pose { P, R } on
//!                                             model's rig, side "Left" or "Right"
//!   specStore { op, store?, ... }          -> spec-store.js createSpecStore: op new { size? } -> { store, size }; put { spec,
//!                                             framesAuto? } -> { id }; get { id } -> { spec }; keepParts { id, parts };
//!                                             parts { id } -> { parts }
//!   repairWatch { op, watch?, ... }        -> repair-watch.js createRepairWatch: op new -> { watch }; note { the
//!                                             compile's facts, take: a token } -> { say, polish, install: { specId,
//!                                             take } | null, kept: [tokens the watch still holds] }
//!
//! The stores live in this module instance (one per thread, as the JS kept them per page): a handle names one.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_motion::v3;
use cc_motion::v3::bound::Ports;
use cc_motion::v3::edit_vals::{get, truthy};

fn invalid(message: impl Into<String>, path: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, message).at_path(path)
}

thread_local! {
	static INSTALLED: Cell<bool> = const { Cell::new(false) };
	static STORES: RefCell<HashMap<u64, v3::spec_store::SpecStore>> = RefCell::new(HashMap::new());
	static WATCHES: RefCell<HashMap<u64, v3::repair_watch::RepairWatch<Value>>> = RefCell::new(HashMap::new());
	static NEXT: Cell<u64> = const { Cell::new(1) };
}

/// The compiler's neighbouring modules for this thread's compiles (compiler/seam.rs), once.
fn ready() {
	INSTALLED.with(|i| {
		if !i.get() {
			v3::compiler::seam::install(Rc::new(Ports));
			i.set(true);
		}
	});
}

fn next_handle() -> u64 {
	NEXT.with(|n| {
		let h = n.get();
		n.set(h + 1);
		h
	})
}

fn text(v: &Value) -> Option<&str> {
	v.as_str()
}

/// A method of this module by its name, or None when the name is not one of them.
pub fn call(name: &str, params: &Value) -> Option<KernelResult<Value>> {
	Some(match name {
		"compileJob" => Ok(compile_job(get(params, "job"))),
		"compileTake" => compile_take(get(params, "source")),
		"ensureRig" => {
			let model = text(get(params, "model")).ok_or_else(|| invalid("\"model\" names the rig", "$.params.model"));
			model.and_then(|m| v3::rigs::posted::ensure_rig(m, get(params, "rig")).map_err(|e| invalid(e, "$.params.rig")).map(|sk| Value::obj(vec![("ok", Value::Bool(sk.is_some()))])))
		}
		"describe" => {
			ready();
			let info = v3::skills::info::skill_info(&Ports);
			v3::describe::describe(info, params.get("topic").filter(|v| !v.is_null()), params.get("name").filter(|v| !v.is_null())).map_err(|e| invalid(e, "$.params"))
		}
		"describeMany" => {
			ready();
			let info = v3::skills::info::skill_info(&Ports);
			v3::describe::describe_many(info, get(params, "asks").as_arr().unwrap_or(&[])).map_err(|e| invalid(e, "$.params.asks"))
		}
		"keyObject" => key_object(params),
		"expandUse" => {
			ready();
			let model = text(get(params, "model")).unwrap_or("");
			let size = params.get("size").and_then(Value::as_f64).unwrap_or(1.0);
			let sk = v3::rigs::posted::skeleton_at(model, size).map_err(|e| invalid(e, "$.params.model")).and_then(|sk| sk.ok_or_else(|| invalid(format!("{model} has no rig motion3 can drive"), "$.params.model")));
			sk.and_then(|sk| {
				let opts = v3::skills::index::Opts { sk: &sk, scene: get(params, "scene"), lenient: truthy(get(params, "lenient")), auto: truthy(get(params, "auto")), fit: None };
				v3::skills::index::expand_use(&Ports, get(params, "spec"), &opts).map(|(spec, used)| Value::obj(vec![("spec", spec), ("used", Value::Arr(used))])).map_err(|e| invalid(e, "$.params.spec"))
			})
		}
		"normalizeCompileArgs" => Ok(Value::obj(vec![("args", v3::lenient::normalize_compile_args(get(params, "args")))])),
		"peopleOf" => {
			let takes = get(params, "takes");
			let take_of = |id: &str| takes.get(id).filter(|t| !t.is_null()).cloned();
			let self_id = params.get("selfId").filter(|v| !v.is_null());
			let scale = |c: &Value| c.get("bodyScale").and_then(Value::as_f64).unwrap_or_else(|| cc_view::scene::figure::body_scale(c));
			let people = v3::people::people_of(get(params, "characters").as_arr().unwrap_or(&[]), self_id, &take_of, &scale);
			Ok(Value::obj(vec![("people", people)]))
		}
		"bricksCompile" => {
			let model = text(get(params, "model")).unwrap_or("");
			let sk = v3::rigs::index::skeleton_for(model).ok_or_else(|| invalid(format!("{model} is not a rig the fill can drive"), "$.params.model"));
			sk.and_then(|sk| v3::bound::bricks_host::compiled_value(&sk, get(params, "scene"), get(params, "spec")).map_err(|e| invalid(e, "$.params.spec")))
		}
		"solePoints" => sole_points(params),
		"specStore" => spec_store(params),
		"repairWatch" => repair_watch(params),
		_ => return None,
	})
}

/// runCompileJob, answered as the worker answered: { value } or { error }.
fn compile_job(job: &Value) -> Value {
	ready();
	let flag = truthy(get(job, "flag"));
	let answer = v3::compile_job::run_compile_job_with(&Ports, job, &mut |r| {
		if !flag {
			return Vec::new();
		}
		let out: &dyn v3::qa::host::Out = &r.out;
		let mut make = move || Some(out);
		let groups = v3::qa::blocking::mark_blocking(get(&r.qa, "groups").as_arr().unwrap_or(&[]), Some(&mut make));
		let mut qa = r.qa.clone();
		qa.set("groups", Value::Arr(groups));
		let n = v3::qa::blocking::blocking_count(&qa);
		qa.set("blocking", Value::Num(n as f64));
		vec![("flagged", qa)]
	});
	match answer {
		Ok(value) => Value::obj(vec![("value", value)]),
		Err(e) => Value::obj(vec![("error", e.to_value())]),
	}
}

/// take-source.js compileTakeSource for a source with a spec: the spec compiled leniently on the rig at the size the take
/// was made for, baked at the source's placement and kept in the rig's own size, with `frames`. null when the source's
/// rig has no skeleton or its spec is not an object.
fn compile_take(source: &Value) -> KernelResult<Value> {
	ready();
	let spec = get(source, "spec");
	let rig = text(get(source, "rig")).unwrap_or("");
	// sizeOf: a source made for another size than its rig's own keeps that size
	let size = match source.get("scale").and_then(Value::as_f64) {
		Some(s) if s.is_finite() && get(spec, "raw").is_null() && !v3::rigs::posted::own_size(s) => s,
		_ => 1.0,
	};
	let sk = v3::rigs::posted::skeleton_at(rig, size).map_err(|e| invalid(e, "$.params.source.rig"))?;
	let (Some(sk), Value::Obj(_)) = (sk, spec) else { return Ok(Value::Null) };
	let mut sent = Value::obj(vec![("fps", Value::Num(24.0))]);
	for (k, v) in spec.as_obj().unwrap_or(&[]) {
		sent.set(k, v.clone());
	}
	let empty = Value::obj(vec![("objects", Value::Obj(Vec::new()))]);
	let scene = source.get("scene").filter(|s| !s.is_null()).unwrap_or(&empty);
	let r = v3::pipeline::compile_spec(&Ports, &sent, &sk, scene, &v3::pipeline::CompileOpts { lenient: true, ..Default::default() }).map_err(|e| invalid(e, "$.params.source.spec"))?;
	let prompt = match get(spec, "label") {
		Value::Null => Value::str(""),
		l => l.clone(),
	};
	let placement = source.get("placement").filter(|p| !p.is_null());
	let take = v3::take::bake_take(&Ports, &sk, &r.out, placement, vec![("spec".into(), spec.clone()), ("prompt".into(), prompt)]);
	let mut take = v3::rigs::posted::unit_take(&take.to_value(), rig, size);
	let frames = get(&take, "frameCount").clone();
	take.set("frames", frames);
	Ok(take)
}

/// motion.keyObject's edit: the key written into the installed take's spec, the spec's skill objects read from its
/// skills expanded on the rig at the size the character stands as.
fn key_object(params: &Value) -> KernelResult<Value> {
	ready();
	let model = text(get(params, "model")).unwrap_or("");
	let size = params.get("size").and_then(Value::as_f64).unwrap_or(1.0);
	let sk = v3::rigs::posted::skeleton_at(model, size).map_err(|e| invalid(e, "$.params.model"))?.ok_or_else(|| invalid(format!("{model} has no rig motion3 can drive"), "$.params.model"))?;
	let (spec, scene) = (get(params, "spec"), get(params, "scene"));
	let opts = v3::skills::index::Opts { sk: &sk, scene, lenient: true, auto: false, fit: None };
	let (expanded, _) = v3::skills::index::expand_use(&Ports, spec, &opts).map_err(|e| invalid(e, "$.params.spec"))?;
	let (spec, keyed) = v3::key_edit::key_object(spec, scene, get(params, "args"), get(&expanded, "objects")).map_err(|e| invalid(e, "$.params.args"))?;
	Ok(Value::obj(vec![("spec", spec), ("keyed", keyed)]))
}

fn handle(params: &Value, key: &str) -> KernelResult<u64> {
	params.get(key).and_then(Value::as_f64).map(|h| h as u64).ok_or_else(|| invalid(format!("\"{key}\" is the handle new answered"), &format!("$.params.{key}")))
}

fn spec_store(params: &Value) -> KernelResult<Value> {
	let op = text(get(params, "op")).unwrap_or("");
	if op == "new" {
		let size = params.get("size").and_then(Value::as_f64).map(|s| s as usize).unwrap_or(v3::spec_store::SPEC_STORE_SIZE);
		let h = next_handle();
		STORES.with(|s| s.borrow_mut().insert(h, v3::spec_store::SpecStore::new(size)));
		return Ok(Value::obj(vec![("store", Value::Num(h as f64)), ("size", Value::Num(size as f64))]));
	}
	let h = handle(params, "store")?;
	let id = text(get(params, "id")).unwrap_or("").to_string();
	STORES.with(|s| {
		let mut stores = s.borrow_mut();
		let store = stores.get_mut(&h).ok_or_else(|| invalid("no such spec store", "$.params.store"))?;
		Ok(match op {
			"put" => Value::obj(vec![("id", Value::str(store.put(get(params, "spec"), truthy(get(params, "framesAuto")))))]),
			"get" => Value::obj(vec![("spec", store.get(&id).unwrap_or(Value::Null))]),
			"keepParts" => {
				store.keep_parts(&id, get(params, "parts").clone());
				Value::obj(vec![("ok", Value::Bool(true))])
			}
			"parts" => Value::obj(vec![("parts", store.parts(&id).unwrap_or(Value::Null))]),
			_ => return Err(invalid("op is new, put, get, keepParts or parts", "$.params.op")),
		})
	})
}

fn repair_watch(params: &Value) -> KernelResult<Value> {
	let op = text(get(params, "op")).unwrap_or("");
	if op == "new" {
		let h = next_handle();
		WATCHES.with(|w| w.borrow_mut().insert(h, v3::repair_watch::RepairWatch::new()));
		return Ok(Value::obj(vec![("watch", Value::Num(h as f64))]));
	}
	if op != "note" {
		return Err(invalid("op is new or note", "$.params.op"));
	}
	let h = handle(params, "watch")?;
	let opt = |k: &str| params.get(k).and_then(Value::as_str);
	let character = opt("characterId").unwrap_or("").to_string();
	let spec_id = opt("specId").unwrap_or("").to_string();
	let at = opt("at").unwrap_or("").to_string();
	let qa = get(params, "qa").clone();
	let take = params.get("take").filter(|t| !t.is_null()).cloned();
	WATCHES.with(|w| {
		let mut watches = w.borrow_mut();
		let watch = watches.get_mut(&h).ok_or_else(|| invalid("no such repair watch", "$.params.watch"))?;
		let note = watch.note(
			&Ports,
			v3::repair_watch::Compile { character_id: &character, turn_id: opt("turnId"), call_id: opt("callId"), spec_id: &spec_id, base: opt("base"), qa: &qa, at: &at, take, installed: truthy(get(params, "installed")), current: opt("current") },
		);
		let install = match note.install {
			Some((id, take)) => Value::obj(vec![("specId", Value::str(id)), ("take", take)]),
			None => Value::Null,
		};
		Ok(Value::obj(vec![("say", note.say.map(Value::Str).unwrap_or(Value::Null)), ("polish", Value::Bool(note.polish)), ("install", install), ("kept", Value::Arr(watch.takes()))]))
	})
}

fn sole_points(params: &Value) -> KernelResult<Value> {
	let model = text(get(params, "model")).unwrap_or("");
	let sk = v3::rigs::index::skeleton_for(model).ok_or_else(|| invalid(format!("{model} has no rig"), "$.params.model"))?;
	let sk = v3::bound::conv::qa_skeleton(&v3::bound::conv::compiler_skeleton(&sk));
	let row = |v: &Value| -> [f64; 3] {
		let a = v.as_arr().unwrap_or(&[]);
		std::array::from_fn(|k| a.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN))
	};
	let list = |k: &str| get(params, k).as_arr().unwrap_or(&[]).to_vec();
	let pose = v3::qa::host::Pose { p: list("P").iter().map(row).collect(), r: list("R").iter().map(|m| { let rows = m.as_arr().unwrap_or(&[]); std::array::from_fn(|i| rows.get(i).map(row).unwrap_or([f64::NAN; 3])) }).collect() };
	let side = text(get(params, "side")).unwrap_or("Left");
	let s = v3::qa::geometry::sole_points(&sk, &pose, side);
	let v = |p: [f64; 3]| Value::Arr(p.iter().map(|x| Value::Num(*x)).collect());
	Ok(Value::obj(vec![("heel", v(s.heel)), ("ball", v(s.ball)), ("tip", v(s.tip))]))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	const SPEC: &str = r#"{"schema":"cozyclay.motion-spec.v1","frames":12,"label":"turn","keys":[{"f":0,"set":{"root":[0,1.0,0],"foot_l":[0.1,0.087,0],"foot_r":[-0.1,0.087,0],"yaw":0}},{"f":11,"set":{"yaw":20,"spine_pitch":10}}]}"#;

	fn run(name: &str, params: &str) -> Value {
		call(name, &parse(params).unwrap()).expect("a method of this module").unwrap_or_else(|e| panic!("{name}: {}", e.to_value().to_json()))
	}

	#[test]
	fn a_job_answers_its_take_and_flagged_qa_and_a_saved_source_compiles_to_the_same_take() {
		let job = format!(r#"{{"job":{{"model":"x-bot-tpose","scene":{{"objects":{{}}}},"spec":{SPEC},"bake":{{"position":[1,0,2],"yaw":30}},"flag":true}}}}"#);
		let answer = run("compileJob", &job);
		let value = get(&answer, "value");
		assert_eq!(get(value, "frameCount"), &Value::Num(12.0));
		assert_eq!(get(value, "label"), &Value::str("turn"));
		let take = get(value, "take");
		assert_eq!(get(take, "frameCount"), &Value::Num(12.0));
		assert_eq!(get(get(take, "spec"), "label"), &Value::str("turn"));
		let flagged = get(value, "flagged");
		assert_eq!(get(flagged, "blocking"), &Value::Num(0.0));
		assert_eq!(get(flagged, "groups").as_arr().map(|g| g.len()), get(get(value, "qa"), "groups").as_arr().map(|g| g.len()));
		// the take's own source, compiled back (take-source.js compileTakeSource): the same bones
		let source = format!(r#"{{"source":{{"schema":"cozyclay.take.v3","rig":"x-bot-tpose","spec":{SPEC},"placement":{{"position":[1,0,2],"yaw":30}},"scene":{{"objects":{{}}}}}}}}"#);
		let again = run("compileTake", &source);
		assert_eq!(get(&again, "frames"), &Value::Num(12.0));
		assert_eq!(get(&again, "rot"), get(take, "rot"));
		assert_eq!(get(&again, "hips"), get(take, "hips"));
	}

	#[test]
	fn a_refused_spec_is_an_error_answer() {
		let answer = run("compileJob", r#"{"job":{"model":"x-bot-tpose","scene":{},"spec":{"fps":30,"frames":10}}}"#);
		assert_eq!(get(get(&answer, "error"), "code"), &Value::str("INVALID_ARGUMENT"));
		assert!(answer.get("value").is_none());
	}

	#[test]
	fn the_spec_store_keeps_specs_and_parts_by_id() {
		let store = get(&run("specStore", r#"{"op":"new","size":2}"#), "store").clone();
		let s = |op: &str, rest: &str| run("specStore", &format!(r#"{{"op":"{op}","store":{},{rest}}}"#, store.to_json()));
		let a = get(&s("put", r#""spec":{"frames":10},"framesAuto":true"#), "id").clone();
		assert_eq!(&a, get(&crate::motion_v3::call("specId", &parse(r#"{"spec":{"frames":10}}"#).unwrap()).unwrap(), "id"));
		assert_eq!(get(&s("get", &format!(r#""id":{}"#, a.to_json())), "spec").to_json(), r#"{"frames":"auto"}"#);
		s("keepParts", &format!(r#""id":{},"parts":{{"groups":[]}}"#, a.to_json()));
		assert_eq!(get(&s("parts", &format!(r#""id":{}"#, a.to_json())), "parts").to_json(), r#"{"groups":[]}"#);
		// the oldest goes past the size
		s("put", r#""spec":{"frames":11}"#);
		s("put", r#""spec":{"frames":12}"#);
		assert_eq!(get(&s("get", &format!(r#""id":{}"#, a.to_json())), "spec"), &Value::Null);
	}

	#[test]
	fn the_repair_watch_hands_back_the_takes_it_keeps() {
		let watch = get(&run("repairWatch", r#"{"op":"new"}"#), "watch").to_json();
		let fail = r#"{"ok":false,"groups":[{"kind":"FLOAT","subject":"s","severity":1}]}"#;
		let note = |spec: &str, take: u32| run("repairWatch", &format!(r#"{{"op":"note","watch":{watch},"characterId":"c","specId":"{spec}","qa":{fail},"at":"p","take":{take},"installed":false}}"#));
		let first = note("spec-a", 1);
		assert_eq!(get(&first, "kept").to_json(), "[1]");
		let mut last = first;
		for (i, id) in ["spec-b", "spec-c", "spec-d"].into_iter().enumerate() {
			last = note(id, i as u32 + 2);
		}
		// the first take stays the best at this place (no later one beats it), and every token kept is one it was given
		let kept = get(&last, "kept").as_arr().unwrap();
		assert!(kept.contains(&Value::Num(1.0)));
		assert!(kept.iter().all(|t| matches!(t.as_f64(), Some(n) if (1.0..=4.0).contains(&n))));
	}

	#[test]
	fn describe_and_args_answer_as_the_ports_do() {
		let d = run("describe", r#"{"topic":"examples"}"#);
		assert_eq!(get(&d, "topic"), &Value::str("examples"));
		let args = run("normalizeCompileArgs", r#"{"args":{"characterId":"c","install":"Always"}}"#);
		assert_eq!(get(get(&args, "args"), "install"), &Value::Bool(true));
		assert!(call("nothing", &Value::Null).is_none());
	}
}
