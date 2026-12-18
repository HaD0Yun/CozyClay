//! Port of `native/kernel/crates/cc-motion/rigs/retarget.js`. A take compiled on an adapted rig (adapt.rs adapt_rig) played on the
//! character's own skeleton (its raw). The rig's canonical bones carry the motion; each source bone the report maps
//! (report.retarget[canonical] = { source, offset }) turns as its canonical bone does, through the bind offset: source
//! world rotation (canonical axes) = canonical world rotation x offset, and in the source's own axes T(axes) x that
//! (report.axes: canonical = axes x source). Every other source bone (a root or armature above the hips, twist and roll
//! bones, metacarpals, face bones) keeps its bind local rotation, so it rides its parent rigidly. The source's hips bone
//! takes the position of the canonical Hips, back in the source's axes and units, as a local position under its own
//! parent (the root above it stays at its bind). Positions follow from the source's own bone offsets: a mapped joint
//! lands where its canonical joint is whenever the canonical bone between them has a source bone of its own (a
//! canonical bone adapt.rs made up, such as a VRM's missing Spine1, bends where the source has no joint, and the
//! source's chain cannot follow that bend exactly).
use super::adapt_pose::source_pose;
use crate::v3::val::{fields, m3, nums, text};
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{apply, mat_from_quat, mul, quat_from_mat, scale, sub, t as tr, M3, Q4, V};
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};

fn unit(q: Q4) -> Q4 {
	let l = m::hypot_of(&q);
	let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
	q.map(|v| v / l)
}

fn quat_of(v: Option<&Value>) -> Q4 {
	match v {
		Some(Value::Arr(_)) => {
			let q = nums(v);
			[0, 1, 2, 3].map(|i| q.get(i).copied().unwrap_or(f64::NAN))
		}
		_ => [0.0, 0.0, 0.0, 1.0],
	}
}

/// retargetPlan's answer.
#[derive(Clone, Debug)]
pub struct Plan {
	pub n: usize,
	pub parent: Vec<i64>,
	/// parents before children
	pub order: Vec<usize>,
	pub rest_local: Vec<M3>,
	/// raw bone -> (canonical bone, bind offset)
	pub mapped: Vec<Option<(usize, M3)>>,
	pub b: M3,
	pub k: f64,
	pub hips: usize,
	pub hb: usize,
	pub shift: V,
	pub bind_p: Vec<V>,
	pub bind_r: Vec<M3>,
}

/// `retargetPlan(raw, report, sk)`: raw is the source skeleton adapt_rig read, report its report, sk the adapted rig's
/// skeleton. Refused when a mapped source bone is not in raw.
pub fn retarget_plan(raw: &Value, report: &Value, sk: &Skeleton) -> Result<Plan, String> {
	let src = source_pose(raw)?;
	let bones = raw.get("bones").and_then(Value::as_arr).unwrap_or(&[]);
	let n = bones.len();
	let k = if raw.get("units").and_then(Value::as_str) == Some("m") { 1.0 } else { 0.01 };
	let parent: Vec<i64> = bones
		.iter()
		.map(|b| match b.get("parent").and_then(Value::as_f64) {
			Some(p) if p == p.trunc() && p >= 0.0 && p < n as f64 => p as i64,
			_ => -1,
		})
		.collect();
	let rest_local: Vec<M3> = bones.iter().map(|b| mat_from_quat(unit(quat_of(b.get("localQuat"))))).collect();
	let mut mapped: Vec<Option<(usize, M3)>> = vec![None; n];
	for (canonical, entry) in fields(report.get("retarget")) {
		let source = text(entry.get("source"));
		let i = src.names.iter().position(|x| *x == source);
		let b = sk.idx(canonical);
		let (Some(i), Some(b)) = (i, b) else {
			return Err(format!("retargetPlan: no source bone \"{source}\" or canonical bone \"{canonical}\""));
		};
		mapped[i] = Some((b, mat_from_quat(unit(quat_of(entry.get("offset"))))));
	}
	// parents before children (a stable sort by depth)
	let depth = |mut i: usize| {
		let mut d = 0;
		while parent[i] >= 0 && d <= n {
			i = parent[i] as usize;
			d += 1;
		}
		d
	};
	let mut order: Vec<usize> = (0..n).collect();
	order.sort_by_key(|i| depth(*i));
	let b = m3(report.get("axes")).unwrap_or([[f64::NAN; 3]; 3]);
	let hips_source = text(report.get("retarget").and_then(|r| r.get("Hips")).and_then(|h| h.get("source")));
	let hips = src.names.iter().position(|x| *x == hips_source).ok_or_else(|| format!("retargetPlan: no source bone \"{hips_source}\" or canonical bone \"Hips\""))?;
	let hb = sk.idx("Hips").ok_or_else(|| "retargetPlan: the rig has no Hips".to_string())?;
	// the canonical point of a source point: apply(B, p) + shift (metres); the hips do not move in adapt.rs after the axes
	let shift = sub(sk.rest_world_pos[hb], apply(&b, src.p[hips]));
	Ok(Plan { n, parent, order, rest_local, mapped, b, k, hips, hb, shift, bind_p: src.p, bind_r: src.r })
}

/// retargetPose's answer: a quaternion [x, y, z, w] or None per raw bone (None: keep its bind local rotation), and the
/// hips: (raw bone index, local position in raw units).
#[derive(Clone, Debug, PartialEq)]
pub struct Posed {
	pub quats: Vec<Option<Q4>>,
	pub hips_bone: usize,
	pub hips_position: V,
}

impl Posed {
	pub fn to_value(&self) -> Value {
		Value::obj(vec![
			("quats", Value::Arr(self.quats.iter().map(|q| q.map(|q| crate::v3::val::arr(&q)).unwrap_or(Value::Null)).collect())),
			("hips", Value::obj(vec![("bone", Value::Num(self.hips_bone as f64)), ("position", crate::v3::val::arr(&self.hips_position))])),
		])
	}
}

/// `retargetPose(plan, state)`: state a pose of the adapted rig { P, R } in metres (a compile's frame, or fk of a take's
/// frame).
pub fn retarget_pose(plan: &Plan, state: &State) -> Posed {
	let nan = [[f64::NAN; 3]; 3];
	let mut w: Vec<M3> = vec![nan; plan.n];
	let mut quats = vec![None; plan.n];
	let bt = tr(&plan.b);
	for &i in &plan.order {
		let p = plan.parent[i];
		w[i] = match &plan.mapped[i] {
			Some((b, offset)) => mul(&bt, &mul(&state.r.get(*b).copied().flatten().unwrap_or(nan), offset)),
			None if p < 0 => plan.rest_local[i],
			None => mul(&w[p as usize], &plan.rest_local[i]),
		};
		if plan.mapped[i].is_some() {
			quats[i] = Some(quat_from_mat(&if p < 0 { w[i] } else { mul(&tr(&w[p as usize]), &w[i]) }));
		}
	}
	let world = apply(&bt, sub(state.p.get(plan.hb).copied().flatten().unwrap_or([f64::NAN; 3]), plan.shift));
	let p = plan.parent[plan.hips];
	// the hips' parent chain keeps its bind, so its world frame is the bind's
	let local = if p < 0 { world } else { apply(&tr(&plan.bind_r[p as usize]), sub(world, plan.bind_p[p as usize])) };
	Posed { quats, hips_bone: plan.hips, hips_position: scale(local, 1.0 / plan.k) }
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::rigs::adapt::adapt_rig;
	use cc_pose::m::motion3_compiler_skeleton::{create_skeleton_typed, rest_state, tval_of_json};

	#[test]
	fn the_bind_plays_back_as_the_bind() {
		// a small source: an armature root above the hips, Z-up is not needed; a T-posed stick figure in metres
		let raw = cc_doc::json::parse(
			r#"{"units":"m","bones":[
			{"name":"Root","parent":-1,"localPos":[0,0,0]},
			{"name":"Hips","parent":0,"localPos":[0,1,0]},
			{"name":"Spine","parent":1,"localPos":[0,0.1,0]},
			{"name":"Head","parent":2,"localPos":[0,0.5,0]},
			{"name":"LeftArm","parent":2,"localPos":[0.2,0.35,0]},
			{"name":"LeftForeArm","parent":4,"localPos":[0.28,0,0]},
			{"name":"LeftHand","parent":5,"localPos":[0.25,0,0]},
			{"name":"RightArm","parent":2,"localPos":[-0.2,0.35,0]},
			{"name":"RightForeArm","parent":7,"localPos":[-0.28,0,0]},
			{"name":"RightHand","parent":8,"localPos":[-0.25,0,0]},
			{"name":"LeftUpLeg","parent":1,"localPos":[0.09,-0.05,0]},
			{"name":"LeftLeg","parent":10,"localPos":[0,-0.45,0]},
			{"name":"LeftFoot","parent":11,"localPos":[0,-0.42,0]},
			{"name":"LeftToeBase","parent":12,"localPos":[0,-0.05,0.12]},
			{"name":"RightUpLeg","parent":1,"localPos":[-0.09,-0.05,0]},
			{"name":"RightLeg","parent":14,"localPos":[0,-0.45,0]},
			{"name":"RightFoot","parent":15,"localPos":[0,-0.42,0]},
			{"name":"RightToeBase","parent":16,"localPos":[0,-0.05,0.12]}]}"#,
		)
		.unwrap();
		let adapted = adapt_rig(&raw, None).unwrap();
		let mut rig = tval_of_json(&adapted.rig);
		if let cc_pose::trace::TVal::Obj(f) = &mut rig {
			f.retain(|(k, _)| k != "model");
			f.push(("model".into(), cc_pose::trace::TVal::Str("stick".into())));
		}
		let sk = create_skeleton_typed(&rig);
		let plan = retarget_plan(&raw, &adapted.report, &sk).unwrap();
		assert_eq!(plan.order[0], 0);
		let posed = retarget_pose(&plan, &rest_state(&sk));
		assert_eq!(posed.quats.len(), 18);
		assert!(posed.quats[0].is_none());
		assert_eq!(posed.hips_bone, 1);
		// the stick figure with its arms down, as retarget.js poses its bind in Node (stick-js.json)
		let raw = crate::v3::rigs::adapt::tests::stick_raw();
		let want = crate::v3::rigs::adapt::tests::stick_js();
		let adapted = adapt_rig(&raw, None).unwrap();
		let mut rig = tval_of_json(&adapted.rig);
		if let cc_pose::trace::TVal::Obj(f) = &mut rig {
			f.retain(|(k, _)| k != "model");
			f.push(("model".into(), cc_pose::trace::TVal::Str("stick".into())));
		}
		let sk = create_skeleton_typed(&rig);
		let posed = retarget_pose(&retarget_plan(&raw, &adapted.report, &sk).unwrap(), &rest_state(&sk)).to_value();
		let near = crate::v3::rigs::adapt::tests::near;
		near(&posed.get("quats").unwrap().as_arr().unwrap()[1], want.path(&["pose", "q1"]).unwrap());
		near(&posed.get("quats").unwrap().as_arr().unwrap()[5], want.path(&["pose", "q5"]).unwrap());
		near(posed.get("hips").unwrap(), want.path(&["pose", "hips"]).unwrap());
		let bad = cc_doc::json::parse(r#"{"retarget":{"Hips":{"source":"nope","offset":[0,0,0,1]}},"axes":[[1,0,0],[0,1,0],[0,0,1]]}"#).unwrap();
		assert_eq!(retarget_plan(&raw, &bad, &sk).unwrap_err(), "retargetPlan: no source bone \"nope\" or canonical bone \"Hips\"");
	}
}
