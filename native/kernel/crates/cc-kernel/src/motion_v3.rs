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
//!   motionScene { objects }                -> scene.js motionScene(objects): { objects, groups, others }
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
		"motionScene" => v3::scene::motion_scene(arr(params, "objects")),
		"entryKinds" => {
			use v3::carried::{is_carried, is_follow, is_switch, moves_record};
			let entries = params.get("entries").and_then(Value::as_obj).unwrap_or(&[]);
			Value::Obj(entries.iter().map(|(id, o)| (id.clone(), Value::obj(vec![("carried", Value::Bool(is_carried(o))), ("follow", Value::Bool(is_follow(o))), ("switch", Value::Bool(is_switch(o))), ("moves", Value::Bool(moves_record(o)))]))).collect())
		}
		_ => return Err(KernelError::new(ErrorCode::InvalidArgument, format!("unknown method motion.v3.{name}")).at_path("$.method")),
	})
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
