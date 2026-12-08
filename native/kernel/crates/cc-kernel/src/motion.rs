//! `motion { scene, spec, demo?, balance? }`: one build of the motion engine (crate cc-motion, the port of
//! src/lowvis/engine-simple) for a host that makes a motion: the scene is what buildClip takes as its def (frames,
//! characters, props, as the motion writer's compile tool hands it), the spec the writer's. It keeps no state and
//! needs no session, so the native binary and the WASM module answer it alike.
//!
//! -> `{ clip, aux }` as buildClip gives them (typed arrays and the numbers JSON has no word for in the forms of
//! native/kernel/tools/oracle/js-value.mjs: `{"$": "f32", "v": [...]}`, `{"$": "nan"}`, `{"$": "-0"}`, ...), or
//! `{ thrown: "refusal" | "other", message }` where the engine throws: a refusal carries the engine's own words (an
//! "engine-simple:" message), "other" a failure of the build that the JS engine would answer with its own error.
//! balance: the balance assist on (true) or off (false) for this build; left out, the environment's
//! LOWVIS_BALANCE_ASSIST as the JS engine reads it (the WASM module has none: off).
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};

pub fn build(params: &Value) -> KernelResult<Value> {
	let invalid = |message: &str, path: &str| KernelError::new(ErrorCode::InvalidArgument, message).at_path(path);
	let scene = params.get("scene").filter(|v| matches!(v, Value::Obj(_))).ok_or_else(|| invalid("\"scene\" is the scene the engine builds in (frames, characters, props)", "$.params.scene"))?;
	let spec = params.get("spec").filter(|v| matches!(v, Value::Obj(_))).ok_or_else(|| invalid("\"spec\" is the motion spec ({ <id>: [[frame, verb, options], ...] })", "$.params.spec"))?;
	let demo = match params.get("demo") {
		None | Some(Value::Null) => None,
		Some(Value::Str(s)) => Some(s.as_str()),
		Some(_) => return Err(invalid("\"demo\" is the clip's name", "$.params.demo")),
	};
	let balance = match params.get("balance") {
		None | Some(Value::Null) => None,
		Some(Value::Bool(b)) => Some(*b),
		Some(_) => return Err(invalid("\"balance\" is true or false", "$.params.balance")),
	};
	Ok(cc_motion::build(scene, spec, demo, balance))
}
