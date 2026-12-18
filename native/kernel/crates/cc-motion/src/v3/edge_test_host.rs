//! A skills host for the unit tests of describe.rs and correct.rs: it answers the schema tables skills/info.rs builds
//! SKILL_INFO from (WALK_FIELDS, WALK_TYPES, FINGER_PRESETS, USE_FIELDS) and vocab's didYouMean; every other call panics.
use super::skills::host::Host;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{M3, V};
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};

pub struct SchemaHost;

impl Host for SchemaHost {
	fn state_at(&self, _: &[Value], _: f64) -> Value { unimplemented!() }
	fn walk(&self, _: &Value, _: &[Value], _: &Skeleton, _: &str) -> Result<Vec<Value>, String> { unimplemented!() }
	fn pivot(&self, _: V, _: f64, _: f64, _: V) -> V { unimplemented!() }
	fn tilt_frame(&self, _: f64, _: f64, _: f64) -> Option<M3> { unimplemented!() }
	fn pose(&self, _: &Skeleton, _: &Value) -> State { unimplemented!() }
	fn palm_point(&self, _: &Skeleton, _: &str, _: &str) -> Value { unimplemented!() }
	fn fingers_relaxed(&self, _: &Skeleton, _: &mut State, _: &str) { unimplemented!() }
	fn did_you_mean(&self, name: &str, options: &[String]) -> String {
		super::compiler::vocab::did_you_mean(name, options)
	}
	fn suggest_field(&self, _: &str, _: &[String]) -> String { unimplemented!() }
	fn fmt(&self, _: Option<&Value>) -> String { unimplemented!() }
	fn finger_presets(&self) -> Vec<String> {
		super::compiler::vocab::FINGER_PRESETS.iter().map(|s| s.to_string()).collect()
	}
	fn grasp_fingers(&self, _: &str) -> Option<String> { unimplemented!() }
	fn grasp_points(&self, _: &str) -> Option<V> { unimplemented!() }
	fn palm_grasp(&self, _: &str) -> bool { unimplemented!() }
	fn use_fields(&self) -> Vec<String> {
		super::schema::fields::USE_FIELDS.iter().map(|s| s.to_string()).collect()
	}
	fn walk_fields(&self) -> Vec<String> {
		super::schema::fields::WALK_FIELDS.iter().map(|s| s.to_string()).collect()
	}
	fn walk_type(&self, field: &str) -> Value {
		super::schema::types::walk_types().get(field).cloned().unwrap_or(Value::Null)
	}
	fn fix_stance(&self, _: Option<&Value>) -> Value { unimplemented!() }
	fn repair_line(&self, _: &str, _: Option<&str>) -> String { unimplemented!() }
	fn find_params(&self, _: &Value) -> Vec<(Vec<Value>, Value)> { unimplemented!() }
	fn bottom_points(&self, _: V, _: &M3, _: V) -> Vec<V> { unimplemented!() }
	fn on_floor(&self, _: &Value, _: &[String], _: &[V]) -> bool { unimplemented!() }
	fn parts_of(&self, _: &Value, _: &str) -> Vec<String> { unimplemented!() }
	fn person_joint(&self, _: &Value, _: &str, _: &str, _: f64) -> Option<V> { unimplemented!() }
	fn sd_box(&self, _: V, _: &Value) -> f64 { unimplemented!() }
	fn free_pose_at(&self, _: &Value, _: &str, _: f64) -> Option<V> { unimplemented!() }
	fn gravity(&self) -> f64 { unimplemented!() }
	fn mass_of(&self, _: &Value, _: &Value, _: &str) -> f64 { unimplemented!() }
	fn is_group(&self, _: &Value, _: &str) -> bool { unimplemented!() }
	fn keep_out_hand(&self, _: &Skeleton, _: &State, p: V) -> V { p }
}

/// SKILL_INFO as the JS builds it.
pub fn skill_info() -> &'static Value {
	super::skills::info::skill_info(&SchemaHost)
}

/// FNV-1a 64 of a text, as hex: the expected-answer files keep this and the length, not the answers themselves.
pub fn fnv(text: &str) -> String {
	let mut h: u64 = 0xcbf29ce484222325;
	for b in text.bytes() {
		h ^= b as u64;
		h = h.wrapping_mul(0x100000001b3);
	}
	format!("{h:016x}")
}
