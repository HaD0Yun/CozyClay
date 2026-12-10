//! compiler/seam `Env` for `Ports`: the neighbouring motion3 modules the compiler calls (group seam-env). Installed
//! per thread with `seam::install(Rc::new(Ports))`.
#![allow(unused_variables, unused_imports)]

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use crate::v3::compiler::channels::Baked;
use crate::v3::compiler::compile::{Engine, Out, Solved};
use crate::v3::compiler::hold::Held;
use crate::v3::compiler::math::{M3, V3};
use crate::v3::compiler::pose::{Chans, Diag, Res};
use crate::v3::compiler::skeleton::{Skeleton, State};
use crate::js::JsVal;
use crate::v3::compiler::seam::*;

impl crate::v3::compiler::seam::Env for crate::v3::bound::Ports {
	fn wrist_body(&self, sk: &Skeleton) -> Option<WristBody> {
		unimplemented!("seam-env: Env::wrist_body")
	}
	fn body_distance(&self, wb: &WristBody, s: &State, p: V3) -> f64 {
		unimplemented!("seam-env: Env::body_distance")
	}
	fn keep_out(&self, wb: &WristBody, sk: &Skeleton, s: &State, p: V3, clear: f64) -> Option<V3> {
		unimplemented!("seam-env: Env::keep_out")
	}
	fn hand_clear(&self) -> f64 {
		unimplemented!("seam-env: Env::hand_clear")
	}
	fn forget_centres(&self, s: &State) {
		unimplemented!("seam-env: Env::forget_centres")
	}
	fn body_for(&self, sk: &Skeleton) -> Option<BodyModel> {
		unimplemented!("seam-env: Env::body_for")
	}
	fn segment_depth(&self, body: &BodyModel, sk: &Skeleton, s: &State, bone: usize, a: V3, b: V3) -> f64 {
		unimplemented!("seam-env: Env::segment_depth")
	}
	fn capsule_depth(&self, entry: &JsVal, a: V3, b: V3, r: f64) -> f64 {
		unimplemented!("seam-env: Env::capsule_depth")
	}
	fn shape_kind(&self, obj: &JsVal) -> String {
		unimplemented!("seam-env: Env::shape_kind")
	}
	fn parts_of(&self, scene: &JsVal, id: &str) -> Vec<String> {
		unimplemented!("seam-env: Env::parts_of")
	}
	fn object_pose_at(&self, out: &Out, id: &str, f: f64, now: Option<&Now>) -> Res<JsVal> {
		unimplemented!("seam-env: Env::object_pose_at")
	}
	fn hand_of(&self, out: &Out, id: &str, f: f64) -> Res<Option<String>> {
		unimplemented!("seam-env: Env::hand_of")
	}
	fn resting_at(&self, out: &Out, id: &str, f: f64) -> Res<JsVal> {
		unimplemented!("seam-env: Env::resting_at")
	}
	fn span_of(&self, out: &Out, o: &JsVal) -> (f64, f64) {
		unimplemented!("seam-env: Env::span_of")
	}
	fn frame_at(&self, out: &Out, f: f64) -> Res<Option<Rc<Solved>>> {
		unimplemented!("seam-env: Env::frame_at")
	}
	fn seats_in_hand(&self, spec: &JsVal, o: &JsVal, scene: &JsVal, id: &str) -> bool {
		unimplemented!("seam-env: Env::seats_in_hand")
	}
	fn sd_box(&self, p: V3, pos: V3, r: &M3, half: V3) -> f64 {
		unimplemented!("seam-env: Env::sd_box")
	}
	fn socket_palm(&self, side: &str, w: &JsVal, grasp: &str, fwd: V3, yaw: &JsVal) -> M3 {
		unimplemented!("seam-env: Env::socket_palm")
	}
	fn sockets_of(&self, scene: &JsVal, id: &str) -> Vec<JsVal> {
		unimplemented!("seam-env: Env::sockets_of")
	}
	fn socket_named(&self, scene: &JsVal, id: &str, name: &JsVal) -> JsVal {
		unimplemented!("seam-env: Env::socket_named")
	}
	fn socket_world(&self, sock: &JsVal, pose: &JsVal) -> JsVal {
		unimplemented!("seam-env: Env::socket_world")
	}
	fn socket_distance(&self, w: &JsVal, near: V3) -> f64 {
		unimplemented!("seam-env: Env::socket_distance")
	}
	fn face_from(&self, boxes: &[JsVal], p: V3) -> JsVal {
		unimplemented!("seam-env: Env::face_from")
	}
	fn rim_point(&self, w: &JsVal, q: V3) -> (V3, V3) {
		unimplemented!("seam-env: Env::rim_point")
	}
	fn support_face(&self, half: V3, across: V3, out: V3) -> JsVal {
		unimplemented!("seam-env: Env::support_face")
	}
	fn support_height(&self, low: f64, press: f64, gap: f64) -> f64 {
		unimplemented!("seam-env: Env::support_height")
	}
	fn gap_under(&self, scene: &JsVal, ids: &[String], points: &JsVal, bodies: &JsVal) -> (f64, Option<String>) {
		unimplemented!("seam-env: Env::gap_under")
	}
	fn bottom_points(&self, pose: &JsVal, half: V3) -> JsVal {
		unimplemented!("seam-env: Env::bottom_points")
	}
	fn support_consts(&self) -> (f64, f64, f64) {
		unimplemented!("seam-env: Env::support_consts")
	}
	fn group_of(&self, scene: &JsVal, id: &str) -> JsVal {
		unimplemented!("seam-env: Env::group_of")
	}
	fn person_joint(&self, scene: &JsVal, person: &JsVal, bone: &JsVal, f: f64) -> Option<V3> {
		unimplemented!("seam-env: Env::person_joint")
	}
	fn people_list(&self, scene: &JsVal) -> String {
		unimplemented!("seam-env: Env::people_list")
	}
	fn is_carried(&self, o: &JsVal) -> bool {
		unimplemented!("seam-env: Env::is_carried")
	}
	fn is_follow(&self, o: &JsVal) -> bool {
		unimplemented!("seam-env: Env::is_follow")
	}
	fn is_switch(&self, o: &JsVal) -> bool {
		unimplemented!("seam-env: Env::is_switch")
	}
	fn moves_record(&self, o: &JsVal) -> bool {
		unimplemented!("seam-env: Env::moves_record")
	}
	fn hinge_pose(&self, entry: &JsVal, o: &JsVal, baked: &Baked, f: f64) -> JsVal {
		unimplemented!("seam-env: Env::hinge_pose")
	}
	fn compose(&self, a: &JsVal, b: &JsVal) -> JsVal {
		unimplemented!("seam-env: Env::compose")
	}
	fn relative(&self, a: &JsVal, b: &JsVal) -> JsVal {
		unimplemented!("seam-env: Env::relative")
	}
	fn is_free(&self, o: &JsVal) -> bool {
		unimplemented!("seam-env: Env::is_free")
	}
	fn free_swung_at(&self, spec: &JsVal, scene: &JsVal, time_map: Option<&TimeMap>, id: &str, f: f64) -> Res<JsVal> {
		unimplemented!("seam-env: Env::free_swung_at")
	}
	fn fix_options(&self, fix: &JsVal) -> JsVal {
		unimplemented!("seam-env: Env::fix_options")
	}
	fn fix_keys(&self) -> Vec<String> {
		unimplemented!("seam-env: Env::fix_keys")
	}
	fn apply_fixes(&self, out: &Out, fix: &JsVal, engine: &dyn Engine, whole: bool, repair: bool) -> Res<JsVal> {
		unimplemented!("seam-env: Env::apply_fixes")
	}
	fn fit_weight(&self, spec: &JsVal, c: &Chans, k: &str) -> f64 {
		unimplemented!("seam-env: Env::fit_weight")
	}
	fn hold_hook(&self, out: &Out) -> Option<Rc<dyn HoldHook>> {
		unimplemented!("seam-env: Env::hold_hook")
	}
	fn sag_of(&self, out: &Out, k: &str, f: f64, s: &State, target: V3, w: f64) -> Res<Option<V3>> {
		unimplemented!("seam-env: Env::sag_of")
	}
	fn fields(&self, name: &str) -> Vec<String> {
		unimplemented!("seam-env: Env::fields")
	}
	fn fields_of(&self, table: &str, key: &str) -> Option<Vec<String>> {
		unimplemented!("seam-env: Env::fields_of")
	}
	fn table_keys(&self, table: &str) -> Vec<String> {
		unimplemented!("seam-env: Env::table_keys")
	}
	fn check_ref(&self, spec: &JsVal, err: &mut dyn FnMut(String), sk: Option<&Skeleton>, scene: &JsVal, at: &str, reference: &str) -> bool {
		unimplemented!("seam-env: Env::check_ref")
	}
	fn goal_kind_names(&self) -> Vec<String> {
		unimplemented!("seam-env: Env::goal_kind_names")
	}
	fn one_ref(&self, kind: &str) -> bool {
		unimplemented!("seam-env: Env::one_ref")
	}
	fn goal_kinds(&self, g: &JsVal) -> Vec<String> {
		unimplemented!("seam-env: Env::goal_kinds")
	}
	fn goal_name(&self, g: &JsVal, i: usize) -> String {
		unimplemented!("seam-env: Env::goal_name")
	}
	fn qa_limit_names(&self) -> Vec<String> {
		unimplemented!("seam-env: Env::qa_limit_names")
	}
}
