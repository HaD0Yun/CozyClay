//! The motion domain's lanes as the kernel binds them: every call goes to the cc-pose modules (`CrateLanes`) but the
//! rig-bound ones, which run on the live rigs of the rig host (`super::rigs`, and a drag's in `super::drag`). Generated from the `Lanes` trait: one
//! forwarding method per lane call.
#![allow(clippy::too_many_arguments)]
use crate::m::domains_motion::{CrateLanes, Lanes, Motion, ObjectMatrix, PResult};
use crate::trace::TVal;
use crate::types::*;
use std::sync::Arc;

/// The lanes of a kernel session.
pub struct BoundLanes;

impl Lanes for BoundLanes {
	fn same_motion_intent(&self, a: &TVal, b: &TVal) -> bool {
		CrateLanes.same_motion_intent(a, b)
	}
	fn empty_motion_layer(&self, id: &str) -> TVal {
		CrateLanes.empty_motion_layer(id)
	}
	fn encode_motion_keys(&self, keys: &TVal) -> TVal {
		CrateLanes.encode_motion_keys(keys)
	}
	fn decode_motion_keys(&self, rows: &TVal) -> TVal {
		CrateLanes.decode_motion_keys(rows)
	}
	fn clone_range_pin(&self, pin: &TVal) -> TVal {
		CrateLanes.clone_range_pin(pin)
	}
	fn encode_range_pins(&self, pins: &TVal) -> TVal {
		CrateLanes.encode_range_pins(pins)
	}
	fn decode_range_pins(&self, rows: &TVal) -> TVal {
		CrateLanes.decode_range_pins(rows)
	}
	fn encode_range_pin_residuals(&self, values: &TVal) -> TVal {
		CrateLanes.encode_range_pin_residuals(values)
	}
	fn decode_range_pin_residuals(&self, rows: &TVal) -> TVal {
		CrateLanes.decode_range_pin_residuals(rows)
	}
	fn take_source(&self, take: &TVal, scene_objects: &TVal) -> TVal {
		CrateLanes.take_source(take, scene_objects)
	}
	fn normalize_take_source(&self, value: &TVal) -> TVal {
		CrateLanes.normalize_take_source(value)
	}
	fn compile_take_source(&self, source: &TVal) -> Result<TVal, String> {
		CrateLanes.compile_take_source(source)
	}
	fn render_take_edit(&self, take: &TVal) -> TVal {
		CrateLanes.render_take_edit(take)
	}
	fn apply_baked(&self, take: &TVal) -> TVal {
		CrateLanes.apply_baked(take)
	}
	fn register_timing(&self, registry: &mut crate::m::commands_motion::Registry) {
		CrateLanes.register_timing(registry)
	}
	fn timing_declarations(&self) -> Vec<cc_doc::json::Value> {
		CrateLanes.timing_declarations()
	}
	fn ensure_range_pin_state(&self, state: &mut TVal) {
		CrateLanes.ensure_range_pin_state(state)
	}
	fn range_pin_conflict_frames(&self, draft: &TVal, state: &TVal) -> TVal {
		CrateLanes.range_pin_conflict_frames(draft, state)
	}
	fn overlapping_range_pin(&self, draft: &TVal, state: &TVal) -> TVal {
		CrateLanes.overlapping_range_pin(draft, state)
	}
	fn range_pin_overlap_message(&self, pin: &TVal) -> String {
		CrateLanes.range_pin_overlap_message(pin)
	}
	fn same_range_pin_preview(&self, a: &TVal, b: &TVal) -> bool {
		CrateLanes.same_range_pin_preview(a, b)
	}
	fn bake_fix_island(&self, motion: &mut Motion, take: &Arc<TVal>, drag: &TVal, preimage: &TVal) -> bool {
		super::drag::bake_fix_island(motion, take, drag, preimage)
	}
	fn convert_band_keys(&self, rows: &TVal, last: f64) -> TVal {
		CrateLanes.convert_band_keys(rows, last)
	}
	fn create_ik_state(&self) -> TVal {
		CrateLanes.create_ik_state()
	}
	fn resolve_ik_rig(&self, rig: &TVal) -> TVal {
		super::rigs::resolve(rig)
	}
	fn ik_touch(&self, state: &mut TVal, track: &str) {
		CrateLanes.ik_touch(state, track)
	}
	fn ik_keyframes(&self, state: &TVal) -> Vec<f64> {
		CrateLanes.ik_keyframes(state)
	}
	fn ik_remove_keyframe(&self, state: &mut TVal, frame: f64) {
		CrateLanes.ik_remove_keyframe(state, frame)
	}
	fn ik_seed_targets(&self, chains: &TVal, state: &mut TVal) {
		super::rigs::ik_seed_targets(chains, state)
	}
	fn ik_bake_keyframe(&self, chains: &TVal, state: &mut TVal, frame: f64, fk_joints: &TVal) {
		super::rigs::ik_bake_keyframe(chains, state, frame, fk_joints)
	}
	fn ik_evaluate(&self, chains: &TVal, state: &TVal, frame: f64, fk_joints: &TVal, blend: f64) {
		super::rigs::ik_evaluate(chains, state, frame, fk_joints, blend)
	}
	fn ik_plant_feet(&self, chains: &TVal, state: &mut TVal) {
		super::drag::ik_plant_feet(chains, state)
	}
	fn ik_solve_planted_feet(&self, chains: &TVal, state: &mut TVal) {
		super::drag::ik_solve_planted_feet(chains, state)
	}
	fn apply_body_contact(&self, chains: &TVal, fk_joints: &TVal, floor_y: f64, skip_feet: bool) -> bool {
		super::drag::apply_body_contact(chains, fk_joints, floor_y, skip_feet)
	}
	fn solve_effector_swing(&self, chain: &TVal, axis: V3, angle: f64, start_quat: Q, start_parent_quat: Q) {
		super::drag::solve_effector_swing(chain, axis, angle, start_quat, start_parent_quat)
	}
	fn solve_swing_angle(&self, joint: &TVal, axis: V3, angle: f64, start_quat: Q, start_parent_quat: Q) {
		super::drag::solve_swing_angle(joint, axis, angle, start_quat, start_parent_quat)
	}
	fn solve_hips_translate(&self, joint: &TVal, world_delta: V3, start_local_pos: V3) {
		super::drag::solve_hips_translate(joint, world_delta, start_local_pos)
	}
	fn solve_hips_translate_to_floor(&self, joint: &TVal, world_delta: V3, start_local_pos: V3, floor_y: f64, contact_heights: &TVal, contact_radii: &TVal) {
		super::drag::solve_hips_translate_to_floor(joint, world_delta, start_local_pos, floor_y, contact_heights, contact_radii)
	}
	fn mid_track_chain(&self, track: &str) -> Option<String> {
		CrateLanes.mid_track_chain(track)
	}
	fn ik_drag_record(&self, current: &TVal, frame: f64) -> TVal {
		CrateLanes.ik_drag_record(current, frame)
	}
	fn ik_drag_touch(&self, state: &mut TVal, record: &mut TVal, id: &str) {
		CrateLanes.ik_drag_touch(state, record, id)
	}
	fn clamp_drag_target(&self, args: &TVal) -> V3 {
		super::drag::clamp_drag_target(args)
	}
	fn solve_drag_target(&self, kind: &str, chain: &TVal, target: V3) {
		super::drag::solve_drag_target(kind, chain, target)
	}
	fn chains_changed_by(&self, chains: &TVal, write: &mut dyn FnMut()) -> Vec<String> {
		super::drag::chains_changed_by(chains, write)
	}
	fn bake_ik_drag_key(&self, chains: &TVal, fk_joints: &TVal, frame: f64, ids: &TVal, apply_raw: Option<&mut dyn FnMut(&TVal, f64)>) -> TVal {
		super::drag::bake_ik_drag_key(chains, fk_joints, frame, ids, apply_raw)
	}
	fn bake_ik_drag_range(&self, chains: &TVal, fk_joints: &TVal, entry: &TVal, start: f64, end: f64, ids: &TVal, apply_raw: &mut dyn FnMut(&TVal, f64)) -> TVal {
		super::drag::bake_ik_drag_range(chains, fk_joints, entry, start, end, ids, apply_raw)
	}
	fn copy_physics_keys(&self, keys: &TVal) -> TVal {
		CrateLanes.copy_physics_keys(keys)
	}
	fn normalize_range_pin(&self, spec: &TVal, clip_frames: f64) -> PResult<TVal> {
		CrateLanes.normalize_range_pin(spec, clip_frames)
	}
	fn range_pin_tracks(&self, pin: &TVal) -> Vec<String> {
		CrateLanes.range_pin_tracks(pin)
	}
	fn remove_range_pin_keys(&self, state: &mut TVal, pin_id: &str) -> f64 {
		CrateLanes.remove_range_pin_keys(state, pin_id)
	}
	fn range_pin_target_world(&self, pin: &TVal, frame: f64, object_world_matrix: Option<ObjectMatrix>) -> V3 {
		// the JS throws out of the caller when an object has no world transform
		let mut owm = object_world_matrix;
		crate::m::motion_range_pin::range_pin_target_world(pin, frame, &mut owm).unwrap_or_else(|t| panic!("{}", t.message))
	}
	fn capture_range_pin_target(&self, chains: &TVal, track: &str, frame: f64, apply_frame: &mut dyn FnMut(f64), space: &str, object_id: Option<&str>, object_world_matrix: Option<ObjectMatrix>) -> PResult<TVal> {
		super::rigs::capture_range_pin_target(chains, track, frame, apply_frame, space, object_id, object_world_matrix)
	}
	fn apply_range_pin(&self, resolved: &TVal, state: &mut TVal, pin: &TVal, object_world_matrix: ObjectMatrix, apply_raw: &mut dyn FnMut(f64), apply_layer: &mut dyn FnMut(f64)) -> PResult<TVal> {
		super::rigs::apply_range_pin(resolved, state, pin, object_world_matrix, apply_raw, apply_layer)
	}
	fn range_pin_object_matrix_at(&self, object: &TVal, frame: f64, frame_count: f64, fps: f64) -> M4 {
		CrateLanes.range_pin_object_matrix_at(object, frame, frame_count, fps)
	}
	fn ik_key_json(&self, entry: &TVal) -> TVal {
		CrateLanes.ik_key_json(entry)
	}
	fn ik_track_key_from_json(&self, key: &TVal) -> TVal {
		CrateLanes.ik_track_key_from_json(key)
	}
	fn placement_rows(&self, ik_keys: &TVal) -> TVal {
		CrateLanes.placement_rows(ik_keys)
	}
	fn placement_track_key(&self, placement: &TVal) -> TVal {
		CrateLanes.placement_track_key(placement)
	}
	fn default_pose(&self) -> TVal {
		CrateLanes.default_pose()
	}
	fn pose_bone_ids(&self) -> Vec<String> {
		CrateLanes.pose_bone_ids()
	}
	fn restore_bind_positions(&self, rig: &TVal) {
		super::rigs::restore_bind_positions(rig)
	}
	fn apply_pose(&self, rig: &TVal, bones: &TVal) {
		super::rigs::apply_pose(rig, bones)
	}
	fn apply_hips_offset(&self, rig: &TVal, root_y: f64) {
		super::rigs::apply_hips_offset(rig, root_y)
	}
	fn rest_fingers(&self, fk_joints: &TVal) {
		super::rigs::rest_fingers(fk_joints)
	}
	fn fingers_of(&self, fk_joints: &TVal) -> TVal {
		super::rest::fingers_of(fk_joints)
	}
	fn solve_finger_gesture(&self, finger: &TVal, target: &TVal, touch: &mut dyn FnMut(&str)) -> TVal {
		super::rest::solve_finger_gesture(finger, target, touch)
	}
	fn choose_ik_entry_pose(&self, args: &TVal) -> TVal {
		CrateLanes.choose_ik_entry_pose(args)
	}
}
