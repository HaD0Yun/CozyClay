//! Port of `src/motion/ik.js` (1277 lines at 7ce50923), lane pose-ik. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `shareContactMeasurements` (motion/ik.js). Not traced: no run reached it.
pub fn share_contact_measurements(from: &TVal, to: &TVal) -> TVal {
	todo!("motion/ik.js shareContactMeasurements")
}

/// `hasBindPose` (motion/ik.js). Traced: 16 samples.
pub fn has_bind_pose(rig: &TVal) -> bool {
	todo!("motion/ik.js hasBindPose")
}

/// `bindWorldPosition` (motion/ik.js). Traced: 16 samples.
pub fn bind_world_position(rig: &TVal, node: &TVal, out: &TVal) -> V3 {
	todo!("motion/ik.js bindWorldPosition")
}

/// `restWorldPosition` (motion/ik.js). Traced: 16 samples.
pub fn rest_world_position(rig: &TVal, node: &TVal, out: V3) -> V3 {
	todo!("motion/ik.js restWorldPosition")
}

/// `measureContactRadii` (motion/ik.js). Traced: 16 samples.
pub fn measure_contact_radii(rig: &TVal) -> TVal {
	todo!("motion/ik.js measureContactRadii")
}

/// `ikControlIsExposed` (motion/ik.js). Traced: 16 samples.
pub fn ik_control_is_exposed(target_distance: f64, blocker_distance: &TVal, visibility_depth: f64) -> bool {
	todo!("motion/ik.js ikControlIsExposed")
}

/// `resolveIkRig` (motion/ik.js). Traced: 16 samples.
pub fn resolve_ik_rig(rig: &TVal) -> TVal {
	todo!("motion/ik.js resolveIkRig")
}

/// `solveIk` (motion/ik.js). Traced: 16 samples.
pub fn solve_ik(chain: &TVal, target_world: V3, arg2: &TVal) -> TVal {
	todo!("motion/ik.js solveIk")
}

/// `clampIkTargetToFloor` (motion/ik.js). Traced: 16 samples.
pub fn clamp_ik_target_to_floor(track_id: &str, target_world: V3, floor_y: f64, contact_heights: &TVal) -> V3 {
	todo!("motion/ik.js clampIkTargetToFloor")
}

/// `solveHipsTranslateToFloor` (motion/ik.js). Traced: 16 samples.
pub fn solve_hips_translate_to_floor(joint: &TVal, world_delta: V3, start_local_pos: V3, floor_y: f64, contact_heights: &TVal, contact_radii: &TVal) -> TVal {
	todo!("motion/ik.js solveHipsTranslateToFloor")
}

/// `solveMidJoint` (motion/ik.js). Traced: 16 samples.
pub fn solve_mid_joint(chain: &TVal, mid_target_world: V3) -> V3 {
	todo!("motion/ik.js solveMidJoint")
}

/// `solveSwingAngle` (motion/ik.js). Traced: 16 samples.
pub fn solve_swing_angle(joint: &TVal, axis_world: V3, angle_rad: f64, start_quat: Q, start_parent_quat: Q) -> TVal {
	todo!("motion/ik.js solveSwingAngle")
}

/// `solveEffectorSwing` (motion/ik.js). Traced: 16 samples.
pub fn solve_effector_swing(chain: &TVal, axis_world: V3, angle_rad: f64, start_quat: Q, start_parent_quat: Q) -> TVal {
	todo!("motion/ik.js solveEffectorSwing")
}

/// `solveHipsTranslate` (motion/ik.js). Traced: 16 samples.
pub fn solve_hips_translate(joint: &TVal, world_delta: V3, start_local_pos: V3) -> TVal {
	todo!("motion/ik.js solveHipsTranslate")
}

/// `createIkState` (motion/ik.js). Traced: 1 samples.
pub fn create_ik_state() -> TVal {
	todo!("motion/ik.js createIkState")
}

/// `ikTouch` (motion/ik.js). Traced: 16 samples.
pub fn ik_touch(ik_state: &TVal, track_id: &str) -> TVal {
	todo!("motion/ik.js ikTouch")
}

/// `ikSeedTargets` (motion/ik.js). Traced: 16 samples.
pub fn ik_seed_targets(chains: &TVal, ik_state: &TVal) -> TVal {
	todo!("motion/ik.js ikSeedTargets")
}

/// `ikBakeKeyframe` (motion/ik.js). Traced: 16 samples.
pub fn ik_bake_keyframe(rig: &TVal, ik_state: &TVal, frame: f64, fk_joints: &TVal, only_ids: &TVal, base_positions: &TVal, base_quats: &TVal) -> TVal {
	todo!("motion/ik.js ikBakeKeyframe")
}

/// `ikRemoveKeyframe` (motion/ik.js). Traced: 16 samples.
pub fn ik_remove_keyframe(ik_state: &TVal, frame: f64) -> TVal {
	todo!("motion/ik.js ikRemoveKeyframe")
}

/// `ikPlantFeet` (motion/ik.js). Traced: 11 samples.
pub fn ik_plant_feet(chains: &TVal, ik_state: &TVal, max_y: &TVal) -> TVal {
	todo!("motion/ik.js ikPlantFeet")
}

/// `ikSolvePlantedFeet` (motion/ik.js). Traced: 16 samples.
pub fn ik_solve_planted_feet(chains: &TVal, ik_state: &TVal) -> TVal {
	todo!("motion/ik.js ikSolvePlantedFeet")
}

/// `applyBodyContact` (motion/ik.js). Traced: 16 samples.
pub fn apply_body_contact(chains: &TVal, fk_joints: &TVal, floor_y: f64, arg3: &TVal) -> bool {
	todo!("motion/ik.js applyBodyContact")
}

/// `ikKeyframes` (motion/ik.js). Traced: 16 samples.
pub fn ik_keyframes(ik_state: &TVal) -> TVal {
	todo!("motion/ik.js ikKeyframes")
}

/// `ikEvaluate` (motion/ik.js). Traced: 16 samples.
pub fn ik_evaluate(rig: &TVal, ik_state: &TVal, frame: f64, fk_joints: &TVal, blend_window: f64) -> TVal {
	todo!("motion/ik.js ikEvaluate")
}

/// `correctionWeight` (motion/ik.js). Traced: 16 samples.
pub fn correction_weight(keys: &TVal, track_id: &str, frame: f64, blend_window: f64) -> f64 {
	todo!("motion/ik.js correctionWeight")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("hasBindPose", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(has_bind_pose(c.arg(0)))) }),
	("bindWorldPosition", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(bind_world_position(c.arg(0), c.arg(1), c.arg(2)))) }),
	("restWorldPosition", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(rest_world_position(c.arg(0), c.arg(1), trace::v3(c.arg(2))))) }),
	("measureContactRadii", |c: &mut Call| -> Res<TVal> { Ok(measure_contact_radii(c.arg(0))) }),
	("ikControlIsExposed", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(ik_control_is_exposed(trace::num(c.arg(0)), c.arg(1), trace::num(c.arg(2))))) }),
	("resolveIkRig", |c: &mut Call| -> Res<TVal> { Ok(resolve_ik_rig(c.arg(0))) }),
	("solveIk", |c: &mut Call| -> Res<TVal> { Ok(solve_ik(c.arg(0), trace::v3(c.arg(1)), c.arg(2))) }),
	("clampIkTargetToFloor", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(clamp_ik_target_to_floor(trace::string(c.arg(0)), trace::v3(c.arg(1)), trace::num(c.arg(2)), c.arg(3)))) }),
	("solveHipsTranslateToFloor", |c: &mut Call| -> Res<TVal> { Ok(solve_hips_translate_to_floor(c.arg(0), trace::v3(c.arg(1)), trace::v3(c.arg(2)), trace::num(c.arg(3)), c.arg(4), c.arg(5))) }),
	("solveMidJoint", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(solve_mid_joint(c.arg(0), trace::v3(c.arg(1))))) }),
	("solveSwingAngle", |c: &mut Call| -> Res<TVal> { Ok(solve_swing_angle(c.arg(0), trace::v3(c.arg(1)), trace::num(c.arg(2)), trace::quat(c.arg(3)), trace::quat(c.arg(4)))) }),
	("solveEffectorSwing", |c: &mut Call| -> Res<TVal> { Ok(solve_effector_swing(c.arg(0), trace::v3(c.arg(1)), trace::num(c.arg(2)), trace::quat(c.arg(3)), trace::quat(c.arg(4)))) }),
	("solveHipsTranslate", |c: &mut Call| -> Res<TVal> { Ok(solve_hips_translate(c.arg(0), trace::v3(c.arg(1)), trace::v3(c.arg(2)))) }),
	("createIkState", |c: &mut Call| -> Res<TVal> { Ok(create_ik_state()) }),
	("ikTouch", |c: &mut Call| -> Res<TVal> { Ok(ik_touch(c.arg(0), trace::string(c.arg(1)))) }),
	("ikSeedTargets", |c: &mut Call| -> Res<TVal> { Ok(ik_seed_targets(c.arg(0), c.arg(1))) }),
	("ikBakeKeyframe", |c: &mut Call| -> Res<TVal> { Ok(ik_bake_keyframe(c.arg(0), c.arg(1), trace::num(c.arg(2)), c.arg(3), c.arg(4), c.arg(5), c.arg(6))) }),
	("ikRemoveKeyframe", |c: &mut Call| -> Res<TVal> { Ok(ik_remove_keyframe(c.arg(0), trace::num(c.arg(1)))) }),
	("ikPlantFeet", |c: &mut Call| -> Res<TVal> { Ok(ik_plant_feet(c.arg(0), c.arg(1), c.arg(2))) }),
	("ikSolvePlantedFeet", |c: &mut Call| -> Res<TVal> { Ok(ik_solve_planted_feet(c.arg(0), c.arg(1))) }),
	("applyBodyContact", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(apply_body_contact(c.arg(0), c.arg(1), trace::num(c.arg(2)), c.arg(3)))) }),
	("ikKeyframes", |c: &mut Call| -> Res<TVal> { Ok(ik_keyframes(c.arg(0))) }),
	("ikEvaluate", |c: &mut Call| -> Res<TVal> { Ok(ik_evaluate(c.arg(0), c.arg(1), trace::num(c.arg(2)), c.arg(3), trace::num(c.arg(4)))) }),
	("correctionWeight", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(correction_weight(c.arg(0), trace::string(c.arg(1)), trace::num(c.arg(2)), trace::num(c.arg(3))))) }),
];
