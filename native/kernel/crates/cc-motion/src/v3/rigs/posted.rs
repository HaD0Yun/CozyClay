//! Port of `native/kernel/crates/cc-motion/rigs/posted.js`. A rig that travels with its character: an adapted skeleton (adapt.rs's rig) the
//! project file keeps reaches every compile as data. A compile job carries the rig JSON and each compile registers it
//! here before it compiles; the same JSON again registers nothing, so the skeleton, its plans and its collision body stay
//! cached from job to job. A changed rig registers anew (index.rs register_rig).
use super::index::{register_rig, sized_rig, skeleton_for};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_skeleton::{tval_of_json, Skeleton};
use std::sync::{Arc, Mutex, OnceLock};

/// The bodies motion3 ships (index.rs): a character on one carries no rig, and the MotionBricks fill runs on these only.
const BUILT_IN: [&str; 2] = ["x-bot-tpose", "y-bot-tpose"];

fn posted() -> &'static Mutex<Vec<(String, String)>> {
	static P: OnceLock<Mutex<Vec<(String, String)>>> = OnceLock::new();
	P.get_or_init(|| Mutex::new(Vec::new()))
}

/// `isBuiltInRig(model)`.
pub fn is_built_in_rig(model: &str) -> bool {
	BUILT_IN.contains(&model)
}

/// `ensureRig(model, rig)` -> skeleton_for(model): registers rig JSON `rig` as character model `model` unless this same
/// JSON is registered as it already. A built-in model refuses a rig (the JS's INVALID_ARGUMENT, its words);
/// register_rig's own checks refuse too.
pub fn ensure_rig(model: &str, rig: &Value) -> Result<Option<Arc<Skeleton>>, String> {
	if is_built_in_rig(model) {
		return Err(format!("{model} is a built-in rig: its character carries no rig"));
	}
	let key = rig.to_json();
	let mut list = posted().lock().unwrap();
	if list.iter().find(|(m, _)| m == model).map(|(_, k)| k) != Some(&key) {
		list.retain(|(m, _)| m != model);
		register_rig(model, &tval_of_json(rig))?;
		list.push((model.to_string(), key));
	}
	drop(list);
	Ok(skeleton_for(model))
}

/// `ownSize(size)`: whether a body `size` times its rig's own is the rig's own body (a compile for it runs on the rig as
/// shipped). Not a positive number counts as its own size.
pub fn own_size(size: f64) -> bool {
	!(size > 0.0) || (size - 1.0).abs() <= 1e-6
}

/// `skeletonAt(model, size = 1)`: the skeleton a compile for a body `size` times model `model`'s own runs on: the rig
/// itself at its own size, else the rig at that size (index.rs sized_rig), registered unless it is. None for a body
/// motion3 cannot drive.
pub fn skeleton_at(model: &str, size: f64) -> Result<Option<Arc<Skeleton>>, String> {
	if own_size(size) {
		return Ok(skeleton_for(model));
	}
	match sized_rig(model, size) {
		Some((id, rig)) => ensure_rig(&id, &cc_pose::m::motion_ik::tval_to_value(&rig)),
		None => Ok(None),
	}
}

/// `unitTake(take, model, size)`: a take baked on model `model`'s rig at `size`, as every take is kept: its numbers in
/// the rig's own size (hips / size) and the size it was made for (take.scale). At the rig's own size: the take itself.
pub fn unit_take(take: &Value, model: &str, size: f64) -> Value {
	if own_size(size) {
		return take.clone();
	}
	let mut out = take.clone();
	out.set("rig", Value::str(model));
	let hips = crate::v3::val::nums(take.get("hips")).into_iter().map(|v| v / size).collect::<Vec<_>>();
	out.set("hips", crate::v3::val::arr(&hips));
	out.set("scale", Value::Num(size));
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn sizes_and_built_ins() {
		assert!(own_size(1.0) && own_size(0.0) && own_size(f64::NAN) && own_size(1.0000005) && !own_size(1.01));
		assert_eq!(ensure_rig("x-bot-tpose", &Value::Null).unwrap_err(), "x-bot-tpose is a built-in rig: its character carries no rig");
		let sk = skeleton_at("y-bot-tpose", 0.9).unwrap().unwrap();
		assert_eq!(sk.model, "y-bot-tpose@0.9");
		assert!(Arc::ptr_eq(&sk, &skeleton_at("y-bot-tpose", 0.9).unwrap().unwrap()));
		assert_eq!(skeleton_at("x-bot-tpose", 1.0).unwrap().unwrap().model, "x-bot-tpose");
		assert!(skeleton_at("nobody", 2.0).unwrap().is_none());
		let take = cc_doc::json::parse(r#"{"rig":"x","hips":[2,4],"frameCount":1}"#).unwrap();
		assert_eq!(unit_take(&take, "x-bot-tpose", 2.0).to_json(), r#"{"rig":"x-bot-tpose","hips":[1,2],"frameCount":1,"scale":2}"#);
		assert_eq!(unit_take(&take, "x-bot-tpose", 1.0), take);
	}
}
