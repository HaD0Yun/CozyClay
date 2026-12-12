//! The rig reads the page's plain modules make of a character's body, answered by cc-pose's ports (one synchronous
//! JSON call each; the page's glue is `src/kernel/rig-kernel.js`):
//! - `rig.skeleton` { model }: `skeletonFor(model)` (native/kernel/crates/cc-motion/rigs/index.js, cc-pose motion3_rigs_index.rs): the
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
//! The rest are src/motion3/rigs' readers of an imported character (cc-motion v3/rigs):
//! - `rig.templates` {}: the template ids a user may force (templates.js TEMPLATES).
//! - `rig.adapt` { raw, template? }: `adaptRig(raw, { template })` (adapt.js): { rig, template, report }, or an error
//!   with the JS's words.
//! - `rig.readSkeleton` { nodes, humanoid?, units?, model? } | { gltf, skin?, units?, model? }: read-skeleton.js's
//!   readThreeSkeleton past its walk of the loaded scene (the page lists the scene's nodes in walk order: name, parent,
//!   position, quaternion, scale, joint) or readGltfSkeleton: { raw, unitsDetected, extent, template, sources, scaled }.
//! - `rig.ensure` { model, rig }: posted.js `ensureRig`: registers the rig unless that JSON is registered as it already
//!   (and its collision body with it); answers the skeleton.
//! - `rig.at` { model, size }: posted.js `skeletonAt`: the skeleton of a body `size` times the rig's own, or null.
//! - `rig.sized` { model, size }: index.js `sizedRig`: { id, rig } or null; `rig.ownSize` { size }: posted.js `ownSize`.
//! - `rig.unitTake` { take, model, size }: posted.js `unitTake` (hips as plain numbers).
//! - `rig.retargetCheck` { model, rig, raw, report }: whether the rig builds its skeleton and retarget plan and plays its
//!   bind (character-rig.js rigPlays), registering nothing.
//! - `rig.retargetPlan` { model, raw, report }: retarget.js `retargetPlan` on skeletonFor(model), kept for the model;
//!   answers { axes, k, shift } (the source's top joint's parent space, character-playback.js canonicalFrame).
//! - `rig.retarget` { model, quats, hips }: one frame on the source's bones: fk of skeletonFor(model), then retarget.js
//!   `retargetPose` with the model's plan: { quats: [x, y, z, w] or null per raw bone, hips: { bone, position } }, or
//!   null without a plan.
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3;
use cc_pose::m::motion3_compiler_skeleton::{fk_typed, tval_of_json, Skeleton};
use cc_pose::m::motion3_rigs_index::skeleton_for_typed;
use cc_pose::m::motion3_take_baked::{apply_baked, normalize_baked};
use cc_pose::m::motion_ik::tval_to_value;
use cc_pose::trace::TVal;

pub const METHODS: [&str; 17] = [
	"rig.skeleton",
	"rig.fk",
	"rig.register",
	"rig.baked",
	"rig.file",
	"rig.templates",
	"rig.adapt",
	"rig.readSkeleton",
	"rig.ensure",
	"rig.at",
	"rig.sized",
	"rig.ownSize",
	"rig.unitTake",
	"rig.retargetCheck",
	"rig.retargetPlan",
	"rig.retarget",
	"rig.posable",
];

/// The retarget plans of the registered imported rigs (character-rig.js `registered`): model -> (its skeleton, plan).
fn plans() -> &'static std::sync::Mutex<Vec<(String, std::sync::Arc<Skeleton>, cc_motion::v3::rigs::retarget::Plan)>> {
	static P: std::sync::OnceLock<std::sync::Mutex<Vec<(String, std::sync::Arc<Skeleton>, cc_motion::v3::rigs::retarget::Plan)>>> = std::sync::OnceLock::new();
	P.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

fn size_of(params: &Value) -> f64 {
	params.get("size").and_then(Value::as_f64).unwrap_or(1.0)
}

fn opts_of(params: &Value) -> cc_motion::v3::rigs::read_skeleton::Opts {
	cc_motion::v3::rigs::read_skeleton::Opts { units: params.get("units").filter(|v| !v.is_null()).cloned(), model: params.get("model").and_then(Value::as_str).map(str::to_string) }
}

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
		// whether Pose mode can pose a character of the model (the rig it builds carries a bind): the entity row's
		// capabilities.ik
		"rig.posable" => Ok(Value::Bool(cc_pose::bind::rigs::posable(&model_of(params, "model")?))),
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
			// index.js registerRig: the rig and its collision body (cc-motion v3/rigs/index.rs)
			cc_motion::v3::rigs::index::register_rig(&id, &rig).map(|sk| skeleton_value(&sk))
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
		"rig.templates" => Ok(cc_motion::v3::val::strs(&cc_motion::v3::rigs::templates::template_ids())),
		"rig.adapt" => {
			let template = params.get("template").and_then(Value::as_str);
			cc_motion::v3::rigs::adapt::adapt_rig(params.get("raw").unwrap_or(&Value::Null), template).map(|a| a.to_value())
		}
		"rig.readSkeleton" => {
			use cc_motion::v3::rigs::read_skeleton::{read_gltf_skeleton, read_node_skeleton};
			let read = match params.get("gltf") {
				Some(json) => read_gltf_skeleton(json, &opts_of(params), params.get("skin").and_then(Value::as_f64).map(|s| s as usize)),
				None => read_node_skeleton(params.get("nodes").unwrap_or(&Value::Null), params.get("humanoid"), &opts_of(params)),
			};
			read.map(|r| r.to_value())
		}
		"rig.ensure" => {
			let model = model_of(params, "model")?;
			let sk = cc_motion::v3::rigs::posted::ensure_rig(&model, params.get("rig").unwrap_or(&Value::Null))?;
			Ok(sk.map(|sk| skeleton_value(&sk)).unwrap_or(Value::Null))
		}
		"rig.at" => {
			let sk = cc_motion::v3::rigs::posted::skeleton_at(&model_of(params, "model")?, size_of(params))?;
			Ok(sk.map(|sk| skeleton_value(&sk)).unwrap_or(Value::Null))
		}
		"rig.sized" => Ok(cc_motion::v3::rigs::index::sized_rig(&model_of(params, "model")?, size_of(params))
			.map(|(id, rig)| Value::obj(vec![("id", Value::str(id)), ("rig", tval_to_value(&rig))]))
			.unwrap_or(Value::Null)),
		"rig.ownSize" => Ok(Value::Bool(cc_motion::v3::rigs::posted::own_size(params.get("size").and_then(Value::as_f64).unwrap_or(f64::NAN)))),
		"rig.unitTake" => Ok(cc_motion::v3::rigs::posted::unit_take(params.get("take").unwrap_or(&Value::Null), &model_of(params, "model")?, size_of(params))),
		"rig.retargetCheck" => {
			use cc_motion::v3::rigs::retarget::{retarget_plan, retarget_pose};
			use cc_pose::m::motion3_compiler_skeleton::{create_skeleton_typed, rest_state};
			let model = model_of(params, "model")?;
			let raw = params.get("raw").unwrap_or(&Value::Null);
			let mut rig = params.get("rig").cloned().unwrap_or(Value::Null);
			rig.set("model", Value::str(&model));
			let sk = create_skeleton_typed(&tval_of_json(&rig));
			let ok = std::panic::catch_unwind(|| retarget_plan(raw, params.get("report").unwrap_or(&Value::Null), &sk).map(|plan| retarget_pose(&plan, &rest_state(&sk)).quats.len()))
				.ok()
				.and_then(Result::ok)
				.is_some_and(|n| Some(n) == raw.get("bones").and_then(Value::as_arr).map(<[Value]>::len));
			Ok(Value::Bool(ok))
		}
		"rig.retargetPlan" => {
			let model = model_of(params, "model")?;
			let Some(sk) = skeleton_for_typed(&model) else { return Err(format!("retargetPlan: no rig \"{model}\" is registered")) };
			let plan = cc_motion::v3::rigs::retarget::retarget_plan(params.get("raw").unwrap_or(&Value::Null), params.get("report").unwrap_or(&Value::Null), &sk)?;
			let out = Value::obj(vec![("axes", rows(&plan.b)), ("k", Value::Num(plan.k)), ("shift", nums(&plan.shift))]);
			let mut list = plans().lock().unwrap();
			list.retain(|(m, _, _)| *m != model);
			list.push((model, sk, plan));
			Ok(out)
		}
		"rig.retarget" => {
			let model = model_of(params, "model")?;
			let list = plans().lock().unwrap();
			let Some((_, sk, plan)) = list.iter().find(|(m, _, _)| *m == model) else { return Ok(Value::Null) };
			let quats: Vec<Option<[f64; 4]>> = match params.get("quats") {
				Some(Value::Arr(a)) => a.iter().map(quat).collect(),
				_ => Vec::new(),
			};
			let hips = match params.get("hips") {
				Some(Value::Arr(a)) if a.len() >= 3 => [0, 1, 2].map(|i| a[i].as_f64().unwrap_or(f64::NAN)),
				_ => return Err("hips must be [x, y, z]".to_string()),
			};
			Ok(cc_motion::v3::rigs::retarget::retarget_pose(plan, &fk_typed(sk, &quats, hips)).to_value())
		}
		_ => Err(format!("unknown method {method}")),
	}
}

#[cfg(test)]
mod posable_tests {
	use super::*;

	#[test]
	fn shipped_rigs_are_posable_others_are_not() {
		let ask = |model: &str| call("rig.posable", &Value::obj(vec![("model", Value::Str(model.to_string()))])).unwrap();
		assert_eq!(ask("x-bot-tpose"), Value::Bool(true));
		assert_eq!(ask("y-bot-tpose"), Value::Bool(true));
		// an imported character's model and a proxy figure: Pose mode builds no rig for them
		assert_eq!(ask("imported-abc"), Value::Bool(false));
		assert_eq!(ask("capsule"), Value::Bool(false));
		assert!(call("rig.posable", &Value::obj(Vec::<(String, Value)>::new())).is_err());
	}
}
