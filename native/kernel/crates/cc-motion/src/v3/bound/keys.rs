//! object_keys `KeysHost` for `KeysView` and `SecondGripView` for `HeldGrip` (group seam-env).
#![allow(unused_variables, unused_imports)]

/// holdHook's ctx, out, solvePlain and solveLed over the running compile. Its fields are the group's to choose.
pub struct KeysView;
/// second-hand.js secondGrip's answer, owned. Its fields are the group's to choose.
pub struct HeldGrip;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use crate::v3::carried::{carried_pose, compose, invert, is_carried, relative};
use crate::v3::compiler::hold::{hold_cost, Held, Pose3};
use crate::v3::compiler::math::{add, mat_from_quat, quat_from_mat, scale, sub, Q4, V3};
use crate::v3::compiler::pose::{side_name, Res};
use crate::v3::compiler::quat::{qconj, qdot, qexp, qlog, qmul, qnorm, qrot};
use crate::v3::compiler::skeleton::{bone_point, rest_state, Skeleton, State};
use crate::v3::edit_lanes::Pose as EPose;
use crate::v3::edit_vals::{arr, entries, get, has, m3_of, v3_of};
use crate::v3::face_lean::face_leaned;
use crate::v3::grip_choice::{between, choose_grip, thin_body, GripArgs, GripChoice, RestPose};
use crate::v3::hold_plan::{pole_plan, smooth_path, smoothed};
use crate::v3::key_aim::{key_rots, lean_pos, AimKey};
use crate::v3::scene::groups_of;
use crate::v3::seat::{between as slide, seats_in_hand, settle_at};
use crate::math as jm;
use cc_doc::json::Value;
use crate::v3::object_keys::*;

impl crate::v3::object_keys::KeysHost for KeysView {
	type C = crate::v3::compiler::pose::Chans;
	type Grip = HeldGrip;
	fn sk(&self) -> &Rc<Skeleton> {
		unimplemented!("seam-env: KeysHost::sk")
	}
	fn spec(&self) -> &Value {
		unimplemented!("seam-env: KeysHost::spec")
	}
	fn scene(&self) -> &Value {
		unimplemented!("seam-env: KeysHost::scene")
	}
	fn frame_count(&self) -> f64 {
		unimplemented!("seam-env: KeysHost::frame_count")
	}
	fn time_map(&self, f: f64) -> Option<f64> {
		unimplemented!("seam-env: KeysHost::time_map")
	}
	fn map_id(&self) -> usize {
		unimplemented!("seam-env: KeysHost::map_id")
	}
	fn baked_id(&self) -> usize {
		unimplemented!("seam-env: KeysHost::baked_id")
	}
	fn baked(&self, ch: &str, f: f64) -> Option<f64> {
		unimplemented!("seam-env: KeysHost::baked")
	}
	fn solve_plain(&self, f: f64) -> Res<Rc<State>> {
		unimplemented!("seam-env: KeysHost::solve_plain")
	}
	fn solve_led(&self, f: f64) -> Res<(Rc<State>, Rc<Self::C>)> {
		unimplemented!("seam-env: KeysHost::solve_led")
	}
	fn resting_at(&self, id: &str, f: f64) -> Res<Option<Pose3>> {
		unimplemented!("seam-env: KeysHost::resting_at")
	}
	fn seat_offset(&self, id: &str, o: &Value, offset: &Pose3) -> Pose3 {
		unimplemented!("seam-env: KeysHost::seat_offset")
	}
	fn grasped_by(&self, id: &str, k: &str) -> bool {
		unimplemented!("seam-env: KeysHost::grasped_by")
	}
	fn second_grip(&self, id: &str, s: &State, c: &Self::C, axis: V3) -> Option<Self::Grip> {
		unimplemented!("seam-env: KeysHost::second_grip")
	}
	fn second_hold(&self, grip: &Self::Grip, w: f64, roll: f64, gate: f64, pole: V3) -> Held {
		unimplemented!("seam-env: KeysHost::second_hold")
	}
}

impl crate::v3::object_keys::SecondGripView for HeldGrip {
	fn cost(&self, r: f64) -> f64 {
		unimplemented!("seam-env: SecondGripView::cost")
	}
	fn point(&self, r: f64) -> V3 {
		unimplemented!("seam-env: SecondGripView::point")
	}
	fn softmin(&self) -> f64 {
		unimplemented!("seam-env: SecondGripView::softmin")
	}
	fn gate(&self, roll: f64) -> f64 {
		unimplemented!("seam-env: SecondGripView::gate")
	}
	fn arm_best(&self, roll: f64) -> (f64, V3) {
		unimplemented!("seam-env: SecondGripView::arm_best")
	}
	fn arm_at(&self, roll: f64, th: f64) -> (f64, V3, V3) {
		unimplemented!("seam-env: SecondGripView::arm_at")
	}
}
