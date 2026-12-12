//! `motion.v3.<name> { ... }`: the motion3 engine's plain-data functions, ported to cc-motion (crate cc-motion, v3), for
//! the Studio's motion actions (src/commands/motion3*.js through src/kernel/motion-v3.js) and the engine modules that
//! still run as JS. They keep no state and need no session, so the native binary and the WASM module answer alike.
//!
//!   help                                   -> { help }: MOTION_ACTION_HELP, each action's words, byte-equal
//!   applyPatch { doc, patch, lenient? }    -> { doc, notes? } (notes when lenient); a refusal is INVALID_ARGUMENT
//!                                             whose message is the JS's "MOTION_SPEC_INVALID: ..." text
//!   autoSpec { spec, sk? }                 -> { spec }; sk is read for its standing hips height only
//!   authoredOf { spec }                    -> the JS's { keys, values, byChannel }
//!   installVerdict { on, qa }              -> { wanted, note? }
//!   hybridHint { castStyle, stuck, qa, polish } -> { hint } (null when none)
//!   patchTooBroad { patch }                -> { note } (null when none)
//!   smallKeyPatch { before, after }        -> { small }
//!   keptFill { before, after }             -> { kept } (null when the gaps fill again)
//!   delta { baseGroups, groups, base }     -> the JS's deltaOf answer
//!   resolveBone { sk: { index, names }, name } -> { bone, hint }
//!   carryEdit { edit, oldFrames, newFrames } -> { carried } (null: nothing to carry; else { edit, note })
//!
//! The bus commands' reads (src/commands/motion3*.js), each the port of the JS function it replaces:
//!   specId { spec }                        -> { id }: spec-store.js specIdOf
//!   isFillKey { key }                      -> { fill }: bricks/fill-src.js isFillKey
//!   expandPoses { spec, sk? }              -> { spec }: poses.js expandPoses; sk { hips, ankle } are the rig's standing
//!                                             Hips and LeftFoot heights (absent: the X Bot's); a refusal as applyPatch's
//!   blockingOf { groups }                  -> { groups }: qa/blocking.js blockingOf
//!   blockingCount { qa }                   -> { count }: qa/blocking.js blockingCount
//!   blockingSay { qa }                     -> { say }: qa/blocking.js blockingSay
//!   fitOutput { answer, budget? }          -> report.js fitOutput (budget default MOTION_OUTPUT_BUDGET)
//!   fitFlagged { answer, budget? }         -> qa/blocking.js fitFlagged over report.js fitOutput
//!   reportPage { parts, specId, part, from?, budget? } -> report.js reportPage
//!   motionScene { objects }                -> scene.js motionScene
//!   specRefusalPath { message }            -> { path }: schema/fields.js specRefusalPath
//!   repairOfUse { message }                -> use-shape.js repairOfUse: { path, shape, example } or null
//!   describeTopics {}                      -> { topics }: schema/fields.js DESCRIBE_TOPICS
//!   entryKinds { entries }                 -> carried.js on each spec.objects entry: { id: { carried, follow,
//!                                             switch, moves } } in written order
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_motion::v3;

fn invalid(message: &str, path: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, message).at_path(path)
}

fn arr<'a>(params: &'a Value, key: &str) -> &'a [Value] {
	params.get(key).and_then(Value::as_arr).unwrap_or(&[])
}

fn text_or_null(t: Option<String>) -> Value {
	t.map(Value::Str).unwrap_or(Value::Null)
}

/// One `motion.v3.*` method by its name after the prefix.
pub fn call(name: &str, params: &Value) -> KernelResult<Value> {
	// the compile and the reads that compile (motion_compile.rs)
	if let Some(answer) = crate::motion_compile::call(name, params) {
		return answer;
	}
	// a compiled take kept for verify_result's visuals and its reads (motion_take_handle.rs)
	if let Some(answer) = crate::motion_take_handle::call(name, params) {
		return answer;
	}
	// the held framing's reads and a raw take's compile result (motion_held.rs)
	if let Some(answer) = crate::motion_held::call(name, params) {
		return answer;
	}
	let null = Value::Null;
	let field = |k: &str| params.get(k).unwrap_or(&null);
	Ok(match name {
		"help" => Value::obj(vec![("help", v3::docs::motion_action_help())]),
		"applyPatch" => {
			let lenient = params.get("lenient").and_then(Value::as_bool) == Some(true);
			let mut notes = Vec::new();
			let doc = v3::json_patch::apply_patch(field("doc"), field("patch"), if lenient { Some(&mut notes) } else { None })
				.map_err(|message| KernelError::new(ErrorCode::InvalidArgument, message))?;
			let mut out = vec![("doc", doc)];
			if lenient {
				out.push(("notes", Value::Arr(notes.into_iter().map(Value::Str).collect())));
			}
			Value::obj(out)
		}
		"autoSpec" => Value::obj(vec![("spec", v3::auto_spec::auto_spec(field("spec"), params.get("sk").filter(|v| !v.is_null())))]),
		"authoredOf" => v3::auto_spec::authored_of(field("spec")),
		"installVerdict" => {
			let qa = params.get("qa").filter(|v| matches!(v, Value::Obj(_))).ok_or_else(|| invalid("\"qa\" is the new take's QA ({ ok, groups })", "$.params.qa"))?;
			v3::install_verdict::install_verdict(params.get("on"), qa)
		}
		"hybridHint" => Value::obj(vec![("hint", text_or_null(v3::hybrid_hint::hybrid_capsule_hint(params.get("castStyle"), params).map(str::to_string)))]),
		"patchTooBroad" => Value::obj(vec![("note", text_or_null(v3::patch_guard::patch_too_broad(field("patch"))))]),
		"smallKeyPatch" => Value::obj(vec![("small", Value::Bool(v3::patch_guard::small_key_patch(field("before"), field("after"))))]),
		"keptFill" => Value::obj(vec![("kept", v3::patch_guard::kept_fill(field("before"), field("after")).unwrap_or(Value::Null))]),
		"delta" => v3::delta::delta_of(arr(params, "baseGroups"), arr(params, "groups"), field("base")),
		"resolveBone" => {
			let (bone, hint) = v3::bones::resolve_bone(field("sk"), params.get("name"));
			Value::obj(vec![("bone", text_or_null(bone)), ("hint", Value::Str(hint))])
		}
		"carryEdit" => {
			let frames = |k: &str| params.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
			Value::obj(vec![("carried", v3::edit_carry::carry_edit(field("edit"), frames("oldFrames"), frames("newFrames")).unwrap_or(Value::Null))])
		}
		"specId" => Value::obj(vec![("id", Value::Str(v3::spec_store::spec_id_of(field("spec"))))]),
		"isFillKey" => Value::obj(vec![("fill", Value::Bool(v3::bricks::fill_src::is_fill_key(field("key"))))]),
		"expandPoses" => {
			let sk = params.get("sk").filter(|v| matches!(v, Value::Obj(_))).map(|sk| standing_rig(sk.get("hips").and_then(Value::as_f64), sk.get("ankle").and_then(Value::as_f64)));
			let spec = v3::poses::expand_poses(field("spec"), sk.as_ref()).map_err(|message| KernelError::new(ErrorCode::InvalidArgument, message))?;
			Value::obj(vec![("spec", spec)])
		}
		"blockingOf" => Value::obj(vec![("groups", Value::Arr(v3::qa::blocking::blocking_of(arr(params, "groups"))))]),
		"blockingCount" => Value::obj(vec![("count", Value::Num(v3::qa::blocking::blocking_count(field("qa")) as f64))]),
		"blockingSay" => Value::obj(vec![("say", Value::Str(v3::qa::blocking::blocking_say(field("qa"))))]),
		"fitOutput" => v3::report::fit_output(field("answer"), budget(params)),
		"fitFlagged" => v3::qa::blocking::fit_flagged(&|a: &Value, b: f64| v3::report::fit_output(a, b as usize), field("answer"), budget(params)),
		"reportPage" => {
			let from = params.get("from").and_then(Value::as_f64).unwrap_or(0.0);
			let part = params.get("part").and_then(Value::as_str).unwrap_or("");
			v3::report::report_page(field("parts"), field("specId"), part, from.max(0.0) as usize, budget(params))
		}
		"motionScene" => v3::scene::motion_scene(arr(params, "objects")),
		"specRefusalPath" => Value::obj(vec![("path", Value::Str(v3::schema::fields::spec_refusal_path(params.get("message").and_then(Value::as_str).unwrap_or(""))))]),
		"repairOfUse" => match v3::use_shape::repair_of_use(params.get("message").and_then(Value::as_str).unwrap_or("")) {
			Some((path, shape, example)) => Value::obj(vec![("path", Value::Str(path)), ("shape", Value::Str(shape)), ("example", example)]),
			None => Value::Null,
		},
		"describeTopics" => Value::obj(vec![("topics", Value::Arr(v3::schema::fields::DESCRIBE_TOPICS.iter().map(|t| Value::Str(t.to_string())).collect()))]),
		"entryKinds" => {
			use v3::carried::{is_carried, is_follow, is_switch, moves_record};
			let entries = params.get("entries").and_then(Value::as_obj).unwrap_or(&[]);
			Value::Obj(entries.iter().map(|(id, o)| (id.clone(), Value::obj(vec![("carried", Value::Bool(is_carried(o))), ("follow", Value::Bool(is_follow(o))), ("switch", Value::Bool(is_switch(o))), ("moves", Value::Bool(moves_record(o)))]))).collect())
		}
		_ => return Err(KernelError::new(ErrorCode::InvalidArgument, format!("unknown method motion.v3.{name}")).at_path("$.method")),
	})
}

/// The output budget of a fitOutput / reportPage call: `budget`, else report.js MOTION_OUTPUT_BUDGET.
fn budget(params: &Value) -> usize {
	params.get("budget").and_then(Value::as_f64).filter(|b| *b >= 0.0).map(|b| b as usize).unwrap_or(v3::report::MOTION_OUTPUT_BUDGET)
}

/// The only part of a rig poses.js reads: its standing Hips and LeftFoot heights (None: the X Bot's numbers).
fn standing_rig(hips: Option<f64>, ankle: Option<f64>) -> cc_pose::m::motion3_compiler_skeleton::Skeleton {
	use cc_pose::m::motion3_compiler_skeleton::{Landmarks, Skeleton, Sole};
	let mut names = Vec::new();
	let mut rest_world_pos = Vec::new();
	for (name, y) in [("Hips", hips), ("LeftFoot", ankle)] {
		if let Some(y) = y {
			names.push(name.to_string());
			rest_world_pos.push([0.0, y, 0.0]);
		}
	}
	let n = names.len();
	Skeleton {
		model: String::new(),
		index: names.iter().cloned().enumerate().map(|(i, name)| (name, i)).collect(),
		names,
		parent: vec![-1; n],
		children: vec![Vec::new(); n],
		subtree: (0..n).map(|i| vec![i]).collect(),
		rest_local_pos: rest_world_pos.clone(),
		rest_local_rot: Vec::new(),
		rest_world_pos,
		rest_world_rot: Vec::new(),
		landmarks: Landmarks { mouth: [0.0; 3], head_centre: [0.0; 3], head_radii: Vec::new(), sole: Sole { ball: 0.0, tip: 0.0, heel: None }, scale: None },
		markers: 0,
	}
}

#[cfg(test)]
mod tests {
	use super::call;
	use cc_doc::Value;

	fn json(text: &str) -> Value {
		cc_doc::json::parse(text).unwrap()
	}

	// expected values: the JS functions (spec-store.js, qa/blocking.js, schema/fields.js, poses.js) run once in Node
	#[test]
	fn bus_reads_answer_as_the_js() {
		let spec = r#"{"fps":24,"frames":40,"keys":[{"f":0,"pose":"crouch","at":[1,2],"face":90},{"f":30,"set":{"yaw":10}}]}"#;
		let id = call("specId", &json(&format!(r#"{{"spec":{spec}}}"#))).unwrap();
		assert_eq!(id.get("id").and_then(Value::as_str), Some("spec-063327c60366"));
		let say = call("blockingSay", &json(r#"{"qa":{"ok":false,"groups":[]}}"#)).unwrap();
		assert_eq!(say.get("say").and_then(Value::as_str), Some("1 blocking, 0 warnings"));
		let count = call("blockingCount", &json(r#"{"qa":{"ok":true}}"#)).unwrap();
		assert_eq!(count.get("count").and_then(Value::as_f64), Some(0.0));
		let path = call("specRefusalPath", &json(r#"{"message":"MOTION_SPEC_INVALID: keys[0] bad"}"#)).unwrap();
		assert_eq!(path.get("path").and_then(Value::as_str), Some("$.args.spec.keys"));
		assert!(call("repairOfUse", &json(r#"{"message":"x"}"#)).unwrap().is_null());
		let fill = call("isFillKey", &json(r#"{"key":{"f":1,"src":"fill"}}"#)).unwrap();
		assert_eq!(fill.get("fill").and_then(Value::as_bool), Some(true));
	}

	#[test]
	fn expand_poses_reads_the_rig_heights() {
		let spec = r#"{"fps":24,"frames":40,"keys":[{"f":0,"pose":"crouch","at":[1,2],"face":90},{"f":30,"set":{"yaw":10}}]}"#;
		let out = call("expandPoses", &json(&format!(r#"{{"spec":{spec},"sk":{{"hips":1.0,"ankle":0.1}}}}"#))).unwrap();
		let set = out.get("spec").and_then(|s| s.get("keys")).and_then(Value::as_arr).unwrap()[0].get("set").unwrap().clone();
		assert_eq!(set.get("root").unwrap(), &json("[0.8998,0.6013,2]"));
		assert_eq!(set.get("foot_l").unwrap(), &json("[1.0501,0.1,1.8697]"));
		assert_eq!(set.get("yaw").unwrap(), &json("90"));
		let refused = call("expandPoses", &json(r#"{"spec":{"keys":[{"f":0,"pose":"cartwheel"}]}}"#)).unwrap_err();
		assert!(refused.message.starts_with("MOTION_SPEC_INVALID: pose \"cartwheel\""));
	}
}

#[cfg(test)]
mod page_tests {
	use super::*;

	fn v(s: &str) -> Value {
		cc_doc::json::parse(s).unwrap()
	}

	/// motionScene: a box on its base with its half size, a group known by its parts, an empty in others (the JS's answer).
	#[test]
	fn motion_scene() {
		let out = call("motionScene", &v(r#"{"objects":[{"id":"g","renderer":"empty"},{"id":"b","name":"Box","renderer":"box","parent":"g","x":1,"footprint":{"width":2,"depth":1}},{"id":"h","renderer":"box","hidden":true}]}"#)).unwrap();
		let b = out.get("objects").and_then(|o| o.get("b")).unwrap();
		assert_eq!(b.get("pos"), Some(&v("[1,0,0]")));
		assert_eq!(b.get("ancestors"), Some(&v(r#"["g"]"#)));
		assert_eq!(b.get("half"), Some(&v("[1,0.5,0.5]")));
		assert_eq!(out.get("others").and_then(|o| o.get("g")), Some(&v(r#"{"renderer":"empty","ancestors":[]}"#)));
		assert_eq!(out.get("groups").and_then(|g| g.get("g")).and_then(|g| g.get("children")), Some(&v(r#"["b"]"#)));
		assert!(out.get("objects").and_then(|o| o.get("h")).is_none());
	}

	/// entryKinds: carried.js's predicates per entry, in written order.
	#[test]
	fn entry_kinds() {
		let out = call("entryKinds", &v(r#"{"entries":{"cup":{"prop":"p","grab":2},"lamp":{"visible":"on"}}}"#)).unwrap();
		assert_eq!(out, v(r#"{"cup":{"carried":true,"follow":false,"switch":false,"moves":true},"lamp":{"carried":false,"follow":false,"switch":true,"moves":false}}"#));
	}
}
