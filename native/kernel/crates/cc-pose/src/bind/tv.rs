//! The IK core (motion/ik.js, motion/find-bone.js) in the JS value form the other lanes call it in.
//!
//! pose-ik typed its port on `Rig` (node indices, world matrices); the drag, range pin, collision, exposure and
//! domain lanes call it with the JS's values (`TVal`: three.js nodes, Maps of chains, the IK state object). Each
//! function here runs the typed port through that module's own adapter (the one its trace check runs): the nodes of
//! the arguments become a `Rig`, the typed function runs, and the changed nodes and IK state are written back into
//! the arguments. Nothing is computed here; a result is the typed port's.
//!
//! A `TVal` node is a value, not a shared object: a change written back reaches the caller only through an argument
//! it passed as `&mut`. Where a caller passes `&TVal` (the domain's rig-bound calls), the change stays in the copy;
//! those calls are listed in PORT-pose.md (pose-bind) as waiting for a rig host.
use crate::m::{motion_find_bone, motion_ik};
use crate::trace::{Adapter, Call, TVal};
use crate::types::V3;

fn adapter(table: &[(&str, Adapter)], name: &str) -> Adapter {
	table.iter().find(|(n, _)| *n == name).map(|(_, a)| *a).unwrap_or_else(|| panic!("no adapter {name}"))
}

/// Runs `name` of motion/ik.js on `args`; answers its result and the arguments as the call left them.
pub fn ik(name: &str, args: Vec<TVal>) -> (TVal, Vec<TVal>) {
	run(motion_ik::ADAPTERS, name, args)
}

fn run(table: &[(&str, Adapter)], name: &str, args: Vec<TVal>) -> (TVal, Vec<TVal>) {
	let mut c = Call { args, not_ported: false };
	let out = match adapter(table, name)(&mut c) {
		Ok(v) => v,
		Err(t) => panic!("{name} threw: {}", t.message),
	};
	(out, c.args)
}

fn v3(v: &TVal) -> V3 {
	match v {
		TVal::V3(a) => *a,
		_ => motion_ik::v3_like(v).unwrap_or([f64::NAN; 3]),
	}
}

pub fn find_bone(root: &TVal, name: &str) -> TVal {
	run(motion_find_bone::ADAPTERS, "findBone", vec![root.clone(), TVal::Str(name.into())]).0
}
pub fn has_bind_pose(rig: &TVal) -> bool {
	ik("hasBindPose", vec![rig.clone()]).0.truthy()
}
pub fn bind_world_position(rig: &TVal, node: &TVal, out: &TVal) -> V3 {
	v3(&ik("bindWorldPosition", vec![rig.clone(), node.clone(), out.clone()]).0)
}
pub fn rest_world_position(rig: &TVal, node: &TVal, out: V3) -> V3 {
	v3(&ik("restWorldPosition", vec![rig.clone(), node.clone(), TVal::V3(out)]).0)
}
pub fn measure_contact_radii(rig: &TVal) -> TVal {
	ik("measureContactRadii", vec![rig.clone()]).0
}
pub fn ik_control_is_exposed(target_distance: f64, blocker_distance: &TVal, visibility_depth: f64) -> bool {
	ik("ikControlIsExposed", vec![TVal::Num(target_distance), blocker_distance.clone(), TVal::Num(visibility_depth)]).0.truthy()
}
pub fn resolve_ik_rig(rig: &TVal) -> TVal {
	ik("resolveIkRig", vec![rig.clone()]).0
}
pub fn create_ik_state() -> TVal {
	ik("createIkState", Vec::new()).0
}
pub fn clamp_ik_target_to_floor(track_id: &str, target_world: V3, floor_y: f64, contact_heights: &TVal) -> V3 {
	v3(&ik("clampIkTargetToFloor", vec![TVal::Str(track_id.into()), TVal::V3(target_world), TVal::Num(floor_y), contact_heights.clone()]).0)
}
pub fn ik_keyframes(ik_state: &TVal) -> Vec<f64> {
	match ik("ikKeyframes", vec![ik_state.clone()]).0 {
		TVal::Arr(a) => a.iter().map(motion_ik::jnum).collect(),
		_ => Vec::new(),
	}
}

/// Runs `name` and writes the arguments named in `back` (index, place) as the call left them.
fn ik_mut(name: &str, args: Vec<TVal>, back: &mut [(usize, &mut TVal)]) -> TVal {
	let (out, after) = ik(name, args);
	for (i, slot) in back.iter_mut() {
		**slot = after[*i].clone();
	}
	out
}

pub fn solve_ik(chain: &mut TVal, target_world: V3, opts: &TVal) {
	let args = vec![chain.clone(), TVal::V3(target_world), opts.clone()];
	ik_mut("solveIk", args, &mut [(0, chain)]);
}
pub fn solve_mid_joint(chain: &mut TVal, mid_target_world: V3) -> V3 {
	let args = vec![chain.clone(), TVal::V3(mid_target_world)];
	v3(&ik_mut("solveMidJoint", args, &mut [(0, chain)]))
}
pub fn solve_hips_translate_to_floor(joint: &mut TVal, world_delta: V3, start_local_pos: V3, floor_y: f64, contact_heights: &TVal, contact_radii: &TVal) {
	let args = vec![joint.clone(), TVal::V3(world_delta), TVal::V3(start_local_pos), TVal::Num(floor_y), contact_heights.clone(), contact_radii.clone()];
	ik_mut("solveHipsTranslateToFloor", args, &mut [(0, joint)]);
}
pub fn solve_hips_translate(joint: &mut TVal, world_delta: V3, start_local_pos: V3) {
	let args = vec![joint.clone(), TVal::V3(world_delta), TVal::V3(start_local_pos)];
	ik_mut("solveHipsTranslate", args, &mut [(0, joint)]);
}
pub fn solve_swing_angle(joint: &mut TVal, axis: V3, angle: f64, start_quat: [f64; 4], start_parent_quat: [f64; 4]) {
	let args = vec![joint.clone(), TVal::V3(axis), TVal::Num(angle), TVal::Quat(start_quat), TVal::Quat(start_parent_quat)];
	ik_mut("solveSwingAngle", args, &mut [(0, joint)]);
}
pub fn solve_effector_swing(chain: &mut TVal, axis: V3, angle: f64, start_quat: [f64; 4], start_parent_quat: [f64; 4]) {
	let args = vec![chain.clone(), TVal::V3(axis), TVal::Num(angle), TVal::Quat(start_quat), TVal::Quat(start_parent_quat)];
	ik_mut("solveEffectorSwing", args, &mut [(0, chain)]);
}
pub fn ik_touch(ik_state: &mut TVal, track_id: &str) {
	let args = vec![ik_state.clone(), TVal::Str(track_id.into())];
	ik_mut("ikTouch", args, &mut [(0, ik_state)]);
}
pub fn ik_remove_keyframe(ik_state: &mut TVal, frame: f64) {
	let args = vec![ik_state.clone(), TVal::Num(frame)];
	ik_mut("ikRemoveKeyframe", args, &mut [(0, ik_state)]);
}
pub fn ik_seed_targets(chains: &TVal, ik_state: &mut TVal) {
	let args = vec![chains.clone(), ik_state.clone()];
	ik_mut("ikSeedTargets", args, &mut [(1, ik_state)]);
}
#[allow(clippy::too_many_arguments)]
pub fn ik_bake_keyframe(chains: &TVal, ik_state: &mut TVal, frame: f64, fk_joints: &TVal, only_ids: &TVal, base_positions: &TVal, base_quats: &TVal) {
	let args = vec![chains.clone(), ik_state.clone(), TVal::Num(frame), fk_joints.clone(), only_ids.clone(), base_positions.clone(), base_quats.clone()];
	ik_mut("ikBakeKeyframe", args, &mut [(1, ik_state)]);
}
pub fn ik_plant_feet(chains: &mut TVal, ik_state: &mut TVal, max_y: &TVal) {
	let args = vec![chains.clone(), ik_state.clone(), max_y.clone()];
	let (_, after) = ik("ikPlantFeet", args);
	*chains = after[0].clone();
	*ik_state = after[1].clone();
}
pub fn ik_solve_planted_feet(chains: &mut TVal, ik_state: &TVal) {
	let args = vec![chains.clone(), ik_state.clone()];
	ik_mut("ikSolvePlantedFeet", args, &mut [(0, chains)]);
}
pub fn apply_body_contact(chains: &mut TVal, fk_joints: &TVal, floor_y: f64, opts: &TVal) -> bool {
	let args = vec![chains.clone(), fk_joints.clone(), TVal::Num(floor_y), opts.clone()];
	ik_mut("applyBodyContact", args, &mut [(0, chains)]).truthy()
}
pub fn ik_evaluate(chains: &mut TVal, ik_state: &TVal, frame: f64, fk_joints: &TVal, blend_window: f64) {
	let args = vec![chains.clone(), ik_state.clone(), TVal::Num(frame), fk_joints.clone(), TVal::Num(blend_window)];
	ik_mut("ikEvaluate", args, &mut [(0, chains)]);
}
