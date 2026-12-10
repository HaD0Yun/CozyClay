//! object_pose `PoseOut` for `Compiled` (group seam-lanes).
#![allow(unused_variables, unused_imports)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use crate::v3::carried::{carried_pose, compose, is_carried, is_follow, moves_record, relative};
use crate::v3::compiler::hold::Pose3;
use crate::v3::compiler::math::{add, V3};
use crate::v3::compiler::pose::Res;
use crate::v3::compiler::skeleton::{Skeleton, State};
use crate::v3::compiler::spring::{spring_length, spring_opts, spring_rest, spring_step, swing_of, swung_pose, SpringState};
use crate::v3::edit_lanes::{Lanes, Pose as EPose};
use crate::v3::edit_vals::{arr, entries, get, has};
use crate::v3::follow::follow_pose;
use crate::v3::free_motion::{after_release, before_grab, corners, falls_after, free_pose_at, free_swung_at, is_free, parts_in, release_fall, rest_of, top_of, under, BoxPose, FreeCache, FreeCtx, TOUCH};
use crate::v3::object_keys::pose_of;
use crate::v3::scene::groups_of;
use crate::v3::seat::{between, seats_in_hand, settle_at};
use crate::math as jm;
use cc_doc::json::Value;
use crate::v3::object_pose::*;

impl<O: std::ops::Deref<Target = crate::v3::compiler::compile::Out>> crate::v3::object_pose::PoseOut for crate::v3::bound::Compiled<O> {
	type L = crate::v3::bound::Ports;
	fn lanes(&self) -> &Self::L {
		unimplemented!("seam-lanes: PoseOut::lanes")
	}
	fn sk(&self) -> &Skeleton {
		unimplemented!("seam-lanes: PoseOut::sk")
	}
	fn spec(&self) -> &Value {
		unimplemented!("seam-lanes: PoseOut::spec")
	}
	fn scene(&self) -> &Value {
		unimplemented!("seam-lanes: PoseOut::scene")
	}
	fn f0(&self) -> i64 {
		unimplemented!("seam-lanes: PoseOut::f0")
	}
	fn frame(&self, i: i64) -> Option<Rc<State>> {
		unimplemented!("seam-lanes: PoseOut::frame")
	}
	fn frames_len(&self) -> usize {
		unimplemented!("seam-lanes: PoseOut::frames_len")
	}
	fn frame_count(&self) -> f64 {
		unimplemented!("seam-lanes: PoseOut::frame_count")
	}
	fn fps(&self) -> Option<f64> {
		unimplemented!("seam-lanes: PoseOut::fps")
	}
	fn time_map(&self) -> Option<&dyn Fn(f64) -> f64> {
		unimplemented!("seam-lanes: PoseOut::time_map")
	}
	fn map_id(&self) -> usize {
		unimplemented!("seam-lanes: PoseOut::map_id")
	}
	fn solve_frame(&self, f: i64) -> Res<Rc<State>> {
		unimplemented!("seam-lanes: PoseOut::solve_frame")
	}
	fn objects_at(&self, f: i64, id: &str) -> Option<Pose3> {
		unimplemented!("seam-lanes: PoseOut::objects_at")
	}
	fn has_hold(&self) -> bool {
		unimplemented!("seam-lanes: PoseOut::has_hold")
	}
	fn hold_attaching(&self, id: &str) -> bool {
		unimplemented!("seam-lanes: PoseOut::hold_attaching")
	}
	fn hold_attach_at(&self, id: &str, f: f64) -> Res<Pose3> {
		unimplemented!("seam-lanes: PoseOut::hold_attach_at")
	}
	fn seat_offset(&self, id: &str, o: &Value, offset: &Pose3) -> Pose3 {
		unimplemented!("seam-lanes: PoseOut::seat_offset")
	}
	fn ref_point(&self, f: i64, r: &str, now: Option<&State>) -> Option<V3> {
		unimplemented!("seam-lanes: PoseOut::ref_point")
	}
	fn resolve_bone(&self, name: &str) -> Option<String> {
		unimplemented!("seam-lanes: PoseOut::resolve_bone")
	}
	fn free_cache(&self) -> &FreeCache {
		unimplemented!("seam-lanes: PoseOut::free_cache")
	}
	fn pose_cache(&self) -> &PoseCache {
		unimplemented!("seam-lanes: PoseOut::pose_cache")
	}
}
