//! The skills on cases the JS answered in Node (car-js.json: expandUse of sitInSeat then exitCar on a turned car),
//! through a host that answers only what those skills read (stateAt, as compiler/walk.js has it).
use super::host::Host;
use super::index::{expand_use, Opts};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{M3, V};
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};

struct TestHost;

impl Host for TestHost {
	fn state_at(&self, keys: &[Value], f: f64) -> Value {
		let mut sorted: Vec<&Value> = keys.iter().collect();
		let kf = |k: &Value| k.get("f").and_then(Value::as_f64).unwrap_or(f64::NAN);
		sorted.sort_by(|a, b| kf(a).partial_cmp(&kf(b)).unwrap_or(std::cmp::Ordering::Equal));
		let mut st = Value::Obj(Vec::new());
		for k in sorted {
			if kf(k) <= f {
				for (c, v) in k.get("set").and_then(Value::as_obj).unwrap_or(&[]) {
					st.set(c, v.clone());
				}
			}
		}
		st
	}
	fn fix_stance(&self, _: Option<&Value>) -> Value {
		Value::Null
	}
	fn walk(&self, _: &Value, _: &[Value], _: &Skeleton, _: &str) -> Result<Vec<Value>, String> { unimplemented!() }
	fn pivot(&self, _: V, _: f64, _: f64, _: V) -> V { unimplemented!() }
	fn tilt_frame(&self, _: f64, _: f64, _: f64) -> Option<M3> { unimplemented!() }
	fn pose(&self, _: &Skeleton, _: &Value) -> State { unimplemented!() }
	fn palm_point(&self, _: &Skeleton, _: &str, _: &str) -> Value { unimplemented!() }
	fn fingers_relaxed(&self, _: &Skeleton, _: &mut State, _: &str) { unimplemented!() }
	fn did_you_mean(&self, _: &str, _: &[String]) -> String { unimplemented!() }
	fn suggest_field(&self, _: &str, _: &[String]) -> String { unimplemented!() }
	fn fmt(&self, _: Option<&Value>) -> String { unimplemented!() }
	fn finger_presets(&self) -> Vec<String> { unimplemented!() }
	fn grasp_fingers(&self, _: &str) -> Option<String> { unimplemented!() }
	fn grasp_points(&self, _: &str) -> Option<V> { unimplemented!() }
	fn palm_grasp(&self, _: &str) -> bool { unimplemented!() }
	fn use_fields(&self) -> Vec<String> { unimplemented!() }
	fn walk_fields(&self) -> Vec<String> { unimplemented!() }
	fn walk_type(&self, _: &str) -> Value { unimplemented!() }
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

fn near(a: &Value, b: &Value, at: &str) {
	match (a, b) {
		(Value::Num(x), Value::Num(y)) => assert!((x - y).abs() <= 1e-9 * (1.0 + y.abs()), "{at}: {x} vs {y}"),
		(Value::Arr(x), Value::Arr(y)) => {
			assert_eq!(x.len(), y.len(), "{at}");
			x.iter().zip(y).enumerate().for_each(|(i, (x, y))| near(x, y, &format!("{at}[{i}]")));
		}
		(Value::Obj(x), Value::Obj(y)) => {
			assert_eq!(x.iter().map(|(k, _)| k).collect::<Vec<_>>(), y.iter().map(|(k, _)| k).collect::<Vec<_>>(), "{at}");
			x.iter().zip(y).for_each(|((k, x), (_, y))| near(x, y, &format!("{at}.{k}")));
		}
		_ => assert_eq!(a, b, "{at}"),
	}
}

#[test]
fn car_skills_expand_as_the_js_does() {
	let js = cc_doc::json::parse(include_str!("car-js.json")).unwrap();
	let sk = cc_pose::m::motion3_rigs_index::skeleton_for_typed("x-bot-tpose").unwrap();
	let scene = js.get("scene").unwrap();
	let (out, used) = expand_use(&TestHost, js.get("spec").unwrap(), &Opts { sk: &sk, scene, lenient: true, auto: false, fit: None }).unwrap();
	near(&out, js.path(&["out", "spec"]).unwrap(), "spec");
	near(&Value::Arr(used), js.path(&["out", "used"]).unwrap(), "used");
}
