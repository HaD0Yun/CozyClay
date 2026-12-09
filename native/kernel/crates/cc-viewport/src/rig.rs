//! The rig reads the page's plain modules make of a character's body, answered by cc-pose's ports (one synchronous
//! JSON call each; the page's glue is `src/kernel/rig-kernel.js`):
//! - `rig.skeleton` { model }: `skeletonFor(model)` (src/motion3/rigs/index.js, cc-pose motion3_rigs_index.rs): the
//!   skeleton createSkeleton makes, or null for a body no rig drives.
//! - `rig.fk` { model, quats, hips, turns? }: `fk(skeletonFor(model), quats, hips)` (compiler/skeleton.js): { P, R } per
//!   joint, null where fk sets none (with turns: true also Q, each R through math.js quatFromMat); null without a
//!   skeleton. `points` is its P as plain numbers, for readers that ask once a frame (web.rs `rig_points`, no JSON).
//! - `rig.register` { id, rig }: `registerRig(id, rig)` (rigs/index.js): skeletonFor(id) answers this rig from now on;
//!   answers the skeleton. A refused rig is an error with the JS's words.
//! - `rig.file` { model }: the shipped rig file of `model` (x-bot-tpose.json, y-bot-tpose.json: the bones, landmarks and
//!   tips the skeletons are made from, the files cc-view reads) as its JSON value, or null for any other model.
//! - `rig.baked` { take: { bones, frameCount, baked }, rotLength, hipsLength }: `applyBaked(take)` (motion3/take-baked.js,
//!   cc-pose motion3_take_baked.rs) as the writes it makes, { rot: [[index, value]], hips: [[index, value]] }, or null
//!   when the take has no patches (the JS then answers the same take object).
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3;
use cc_pose::m::motion3_compiler_skeleton::{fk_typed, tval_of_json, Skeleton};
use cc_pose::m::motion3_rigs_index::{register_rig_typed, skeleton_for_typed};
use cc_pose::m::motion3_take_baked::{apply_baked, normalize_baked};
use cc_pose::m::motion_ik::tval_to_value;
use cc_pose::trace::TVal;

pub const METHODS: [&str; 5] = ["rig.skeleton", "rig.fk", "rig.register", "rig.baked", "rig.file"];

fn nums(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}

fn rows(m: &[[f64; 3]; 3]) -> Value {
	Value::Arr(m.iter().map(|row| nums(row)).collect())
}

fn skeleton_value(sk: &Skeleton) -> Value {
	tval_to_value(&sk.to_tval())
}

fn model_of(params: &Value, key: &str) -> Result<String, String> {
	params.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("{key} must be a string"))
}

fn quat(v: &Value) -> Option<[f64; 4]> {
	match v {
		Value::Arr(a) if a.len() >= 4 => Some([0, 1, 2, 3].map(|i| a[i].as_f64().unwrap_or(f64::NAN))),
		_ => None,
	}
}

/// `fk(skeletonFor(model), quats, hips).P` as numbers (web.rs `rig_points`): `quats` 4 numbers a joint, `hips` 3; out 4
/// numbers a joint, [1, x, y, z] where fk sets a point and [0, 0, 0, 0] where it sets none. Empty without a skeleton.
pub fn points(model: &str, quats: &[f64], hips: &[f64]) -> Vec<f64> {
	let Some(sk) = skeleton_for_typed(model) else { return Vec::new() };
	let q: Vec<Option<[f64; 4]>> = quats.chunks_exact(4).map(|c| Some([c[0], c[1], c[2], c[3]])).collect();
	let h = [0, 1, 2].map(|i| hips.get(i).copied().unwrap_or(f64::NAN));
	fk_typed(&sk, &q, h).p.iter().flat_map(|p| p.map(|v| [1.0, v[0], v[1], v[2]]).unwrap_or([0.0; 4])).collect()
}

/// One `rig.*` request, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"rig.skeleton" => Ok(skeleton_for_typed(&model_of(params, "model")?).map(|sk| skeleton_value(&sk)).unwrap_or(Value::Null)),
		"rig.fk" => {
			let Some(sk) = skeleton_for_typed(&model_of(params, "model")?) else { return Ok(Value::Null) };
			// quats[j] ?? [0, 0, 0, 1]: a missing or null entry is the identity (fk_typed's None)
			let quats: Vec<Option<[f64; 4]>> = match params.get("quats") {
				Some(Value::Arr(a)) => a.iter().map(quat).collect(),
				_ => Vec::new(),
			};
			let hips = match params.get("hips") {
				Some(Value::Arr(a)) if a.len() >= 3 => [0, 1, 2].map(|i| a[i].as_f64().unwrap_or(f64::NAN)),
				_ => return Err("hips must be [x, y, z]".to_string()),
			};
			let s = fk_typed(&sk, &quats, hips);
			let mut out = vec![
				("P", Value::Arr(s.p.iter().map(|p| p.map(|v| nums(&v)).unwrap_or(Value::Null)).collect())),
				("R", Value::Arr(s.r.iter().map(|r| r.as_ref().map(rows).unwrap_or(Value::Null)).collect())),
			];
			// turns: true adds Q, each R as a quaternion (math.js quatFromMat)
			if params.get("turns").and_then(Value::as_bool) == Some(true) {
				out.push(("Q", Value::Arr(s.r.iter().map(|r| r.as_ref().map(|m| nums(&r3::quat_from_mat(m))).unwrap_or(Value::Null)).collect())));
			}
			Ok(Value::obj(out))
		}
		"rig.file" => {
			let text = match model_of(params, "model")?.as_str() {
				"x-bot-tpose" => cc_view::scene::rig_model::X_BOT_JSON,
				"y-bot-tpose" => cc_view::scene::rig_model::Y_BOT_JSON,
				_ => return Ok(Value::Null),
			};
			cc_doc::json::parse(text).map_err(|e| format!("the rig file does not read: {e:?}"))
		}
		"rig.register" => {
			let id = model_of(params, "id")?;
			let rig = tval_of_json(params.get("rig").unwrap_or(&Value::Null));
			register_rig_typed(&id, &rig).map(|sk| skeleton_value(&sk))
		}
		"rig.baked" => {
			// The take's arrays stay in the page: they come as their lengths, filled here with NaN, and the answer is
			// the places applyBaked wrote (a patch's numbers are finite: normalizeBaked refuses any other), each
			// [index, value], for the page to write over its own copy.
			let take = tval_of_json(params.get("take").unwrap_or(&Value::Null));
			let len = |k: &str| params.get(k).and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as usize;
			let mut fields = match take {
				TVal::Obj(f) => f,
				_ => return Ok(Value::Null),
			};
			for (k, n) in [("rot", len("rotLength")), ("hips", len("hipsLength"))] {
				let filled = TVal::Typed("Float32Array".into(), std::sync::Arc::new(vec![f64::NAN; n]));
				match fields.iter_mut().find(|(name, _)| name == k) {
					Some(e) => e.1 = filled,
					None => fields.push((k.to_string(), filled)),
				}
			}
			let out = apply_baked(&TVal::Obj(fields));
			let written = |v: &TVal| match v {
				TVal::Typed(_, d) => Value::Arr(d.iter().enumerate().filter(|(_, x)| !x.is_nan()).map(|(i, x)| Value::Arr(vec![Value::Num(i as f64), Value::Num(*x)])).collect()),
				_ => Value::Arr(Vec::new()),
			};
			// no patches (or none that apply_baked takes): null, and the page keeps its own take object
			if normalize_baked(out.get("baked")).truthy() {
				Ok(Value::obj(vec![("rot", written(out.get("rot"))), ("hips", written(out.get("hips")))]))
			} else {
				Ok(Value::Null)
			}
		}
		_ => Err(format!("unknown method {method}")),
	}
}
