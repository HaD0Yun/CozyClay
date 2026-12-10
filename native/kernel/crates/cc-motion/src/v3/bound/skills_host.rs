//! skills/host `Host` for `Ports` (group seam-env).
#![allow(unused_variables, unused_imports)]

use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{M3, V};
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};
use std::cell::RefCell;
use crate::v3::skills::host::*;

impl crate::v3::skills::host::Host for crate::v3::bound::Ports {
	fn state_at(&self, keys: &[Value], f: f64) -> Value {
		unimplemented!("seam-env: Host::state_at")
	}
	fn walk(&self, gen: &Value, keys: &[Value], sk: &Skeleton, tag: &str) -> Result<Vec<Value>, String> {
		unimplemented!("seam-env: Host::walk")
	}
	fn pivot(&self, ball: V, h: f64, fp: f64, foot: V) -> V {
		unimplemented!("seam-env: Host::pivot")
	}
	fn tilt_frame(&self, yaw: f64, pitch: f64, roll: f64) -> Option<M3> {
		unimplemented!("seam-env: Host::tilt_frame")
	}
	fn pose(&self, sk: &Skeleton, c: &Value) -> State {
		unimplemented!("seam-env: Host::pose")
	}
	fn palm_point(&self, sk: &Skeleton, side: &str, grasp: &str) -> Value {
		unimplemented!("seam-env: Host::palm_point")
	}
	fn fingers_relaxed(&self, sk: &Skeleton, s: &mut State, side: &str) {
		unimplemented!("seam-env: Host::fingers_relaxed")
	}
	fn did_you_mean(&self, name: &str, options: &[String]) -> String {
		unimplemented!("seam-env: Host::did_you_mean")
	}
	fn suggest_field(&self, name: &str, fields: &[String]) -> String {
		unimplemented!("seam-env: Host::suggest_field")
	}
	fn fmt(&self, v: Option<&Value>) -> String {
		unimplemented!("seam-env: Host::fmt")
	}
	fn finger_presets(&self) -> Vec<String> {
		unimplemented!("seam-env: Host::finger_presets")
	}
	fn grasp_fingers(&self, grasp: &str) -> Option<String> {
		unimplemented!("seam-env: Host::grasp_fingers")
	}
	fn grasp_points(&self, grasp: &str) -> Option<V> {
		unimplemented!("seam-env: Host::grasp_points")
	}
	fn palm_grasp(&self, grasp: &str) -> bool {
		unimplemented!("seam-env: Host::palm_grasp")
	}
	fn use_fields(&self) -> Vec<String> {
		unimplemented!("seam-env: Host::use_fields")
	}
	fn walk_fields(&self) -> Vec<String> {
		unimplemented!("seam-env: Host::walk_fields")
	}
	fn walk_type(&self, field: &str) -> Value {
		unimplemented!("seam-env: Host::walk_type")
	}
	fn fix_stance(&self, fix: Option<&Value>) -> Value {
		unimplemented!("seam-env: Host::fix_stance")
	}
	fn repair_line(&self, at: &str, skill: Option<&str>) -> String {
		unimplemented!("seam-env: Host::repair_line")
	}
	fn find_params(&self, spec: &Value) -> Vec<(Vec<Value>, Value)> {
		unimplemented!("seam-env: Host::find_params")
	}
	fn bottom_points(&self, pos: V, r: &M3, half: V) -> Vec<V> {
		unimplemented!("seam-env: Host::bottom_points")
	}
	fn on_floor(&self, scene: &Value, own: &[String], pts: &[V]) -> bool {
		unimplemented!("seam-env: Host::on_floor")
	}
	fn parts_of(&self, scene: &Value, id: &str) -> Vec<String> {
		unimplemented!("seam-env: Host::parts_of")
	}
	fn person_joint(&self, scene: &Value, id: &str, bone: &str, f: f64) -> Option<V> {
		unimplemented!("seam-env: Host::person_joint")
	}
	fn sd_box(&self, p: V, b: &Value) -> f64 {
		unimplemented!("seam-env: Host::sd_box")
	}
	fn free_pose_at(&self, flight: &Value, id: &str, f: f64) -> Option<V> {
		unimplemented!("seam-env: Host::free_pose_at")
	}
	fn gravity(&self) -> f64 {
		unimplemented!("seam-env: Host::gravity")
	}
	fn mass_of(&self, spec: &Value, scene: &Value, id: &str) -> f64 {
		unimplemented!("seam-env: Host::mass_of")
	}
	fn is_group(&self, scene: &Value, id: &str) -> bool {
		unimplemented!("seam-env: Host::is_group")
	}
	fn keep_out_hand(&self, sk: &Skeleton, s: &State, p: V) -> V {
		unimplemented!("seam-env: Host::keep_out_hand")
	}
}
