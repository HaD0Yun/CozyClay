//! qa/seam_b `Out` for `Compiled`: the second half of qa over the compile result and the modules it calls (group
//! seam-qb).
#![allow(unused_variables, unused_imports)]

use std::rc::Rc;
use crate::math as jm;
use crate::v3::qa::seam_b::*;

impl<O: std::ops::Deref<Target = crate::v3::compiler::compile::Out>> crate::v3::qa::seam_b::Out for crate::v3::bound::Compiled<O> {
	fn frames(&self) -> &[Frame] {
		unimplemented!("seam-qb: Out::frames")
	}
	fn f0(&self) -> i64 {
		unimplemented!("seam-qb: Out::f0")
	}
	fn fps(&self) -> Option<f64> {
		unimplemented!("seam-qb: Out::fps")
	}
	fn sk(&self) -> &dyn Sk {
		unimplemented!("seam-qb: Out::sk")
	}
	fn spec(&self) -> &JsVal {
		unimplemented!("seam-qb: Out::spec")
	}
	fn scene(&self) -> &JsVal {
		unimplemented!("seam-qb: Out::scene")
	}
	fn baked(&self) -> &JsVal {
		unimplemented!("seam-qb: Out::baked")
	}
	fn fixed(&self) -> &JsVal {
		unimplemented!("seam-qb: Out::fixed")
	}
	fn self_keys(&self) -> &JsVal {
		unimplemented!("seam-qb: Out::self_keys")
	}
	fn flight_moved(&self, ch: &str, f: i64) -> Option<V3> {
		unimplemented!("seam-qb: Out::flight_moved")
	}
	fn objects_at(&self, i: i64) -> JsVal {
		unimplemented!("seam-qb: Out::objects_at")
	}
	fn ctx_objects_at(&self, f: i64) -> JsVal {
		unimplemented!("seam-qb: Out::ctx_objects_at")
	}
	fn ctx_object_pose(&self, id: &str, f: i64) -> Option<JsVal> {
		unimplemented!("seam-qb: Out::ctx_object_pose")
	}
	fn swivel(&self, k: &str, f: i64) -> Option<f64> {
		unimplemented!("seam-qb: Out::swivel")
	}
	fn hold_entry(&self, id: &str) -> Option<JsVal> {
		unimplemented!("seam-qb: Out::hold_entry")
	}
	fn hold_grips(&self) -> Vec<JsVal> {
		unimplemented!("seam-qb: Out::hold_grips")
	}
	fn socket_owner(&self, name: &str) -> Option<String> {
		unimplemented!("seam-qb: Out::socket_owner")
	}
	fn solve_frame(&self, c: &JsVal, f: i64) -> Frame {
		unimplemented!("seam-qb: Out::solve_frame")
	}
	fn channels_at(&self, f: i64) -> JsVal {
		unimplemented!("seam-qb: Out::channels_at")
	}
	fn resolve_anchor(&self, name: &str, s: &Pose, diag: &JsVal, c: &JsVal) -> Option<V3> {
		unimplemented!("seam-qb: Out::resolve_anchor")
	}
	fn tilt_frame(&self, yaw: f64, pitch: f64, roll: f64) -> Option<M3> {
		unimplemented!("seam-qb: Out::tilt_frame")
	}
	fn carried(&self, sk: &dyn Sk, s: &Pose, j: usize, v: V3) -> V3 {
		unimplemented!("seam-qb: Out::carried")
	}
	fn reach_at(&self, a: f64, b: f64, fold: f64) -> f64 {
		unimplemented!("seam-qb: Out::reach_at")
	}
	fn elbow_fold(&self) -> f64 {
		unimplemented!("seam-qb: Out::elbow_fold")
	}
	fn elbow_stop(&self) -> f64 {
		unimplemented!("seam-qb: Out::elbow_stop")
	}
	fn knee_fold(&self) -> f64 {
		unimplemented!("seam-qb: Out::knee_fold")
	}
	fn knee_stop(&self) -> f64 {
		unimplemented!("seam-qb: Out::knee_stop")
	}
	fn palm_axes_l(&self, sk: &dyn Sk, s: &Pose, side: &str) -> V3 {
		unimplemented!("seam-qb: Out::palm_axes_l")
	}
	fn wrist_limits(&self) -> Vec<(String, f64, f64)> {
		unimplemented!("seam-qb: Out::wrist_limits")
	}
	fn wrist_comfort(&self) -> Vec<(String, f64, f64)> {
		unimplemented!("seam-qb: Out::wrist_comfort")
	}
	fn forearm_share(&self) -> f64 {
		unimplemented!("seam-qb: Out::forearm_share")
	}
	fn wrist_need(&self, neutral: M3, r: M3, ax_t: V3, l: V3) -> WristNeed {
		unimplemented!("seam-qb: Out::wrist_need")
	}
	fn qa_limits(&self) -> JsVal {
		unimplemented!("seam-qb: Out::qa_limits")
	}
	fn allowance(&self, allow: &JsVal, part: &str, obj: &str) -> Option<f64> {
		unimplemented!("seam-qb: Out::allowance")
	}
	fn knee_front(&self, sk: &dyn Sk, s: &Pose, side: &str, toward: V3) -> Option<V3> {
		unimplemented!("seam-qb: Out::knee_front")
	}
	fn capsules(&self) -> Vec<Cap> {
		unimplemented!("seam-qb: Out::capsules")
	}
	fn capsules_for(&self, sk: &dyn Sk) -> Vec<Cap> {
		unimplemented!("seam-qb: Out::capsules_for")
	}
	fn seg_points(&self, a: V3, b: V3) -> Vec<V3> {
		unimplemented!("seam-qb: Out::seg_points")
	}
	fn sd_box(&self, p: V3, b: &JsVal) -> f64 {
		unimplemented!("seam-qb: Out::sd_box")
	}
	fn box_normal(&self, p: V3, b: &JsVal) -> V3 {
		unimplemented!("seam-qb: Out::box_normal")
	}
	fn seg_dist(&self, p1: V3, q1: V3, p2: V3, q2: V3) -> f64 {
		unimplemented!("seam-qb: Out::seg_dist")
	}
	fn sole_points(&self, sk: &dyn Sk, s: &Pose, side: &str) -> Sole {
		unimplemented!("seam-qb: Out::sole_points")
	}
	fn ankle_y(&self, sk: &dyn Sk) -> f64 {
		unimplemented!("seam-qb: Out::ankle_y")
	}
	fn visit_skin(&self, sk: &dyn Sk, s: &Pose, visit: &mut dyn FnMut(&str, f64, f64, f64, f64) -> bool, keep: Option<&dyn Fn(&str) -> bool>) -> bool {
		unimplemented!("seam-qb: Out::visit_skin")
	}
	fn ground_sole(&self, i: i64, side: &str) -> Sole {
		unimplemented!("seam-qb: Out::ground_sole")
	}
	fn ground_y(&self, i: i64, p: V3) -> f64 {
		unimplemented!("seam-qb: Out::ground_y")
	}
	fn balance_at(&self, i: i64) -> Balance {
		unimplemented!("seam-qb: Out::balance_at")
	}
	fn clearance_at(&self, id: &str, f: i64) -> (f64, Option<String>) {
		unimplemented!("seam-qb: Out::clearance_at")
	}
	fn goal_kinds(&self, g: &JsVal) -> Vec<String> {
		unimplemented!("seam-qb: Out::goal_kinds")
	}
	fn goal_name(&self, g: &JsVal, i: usize) -> String {
		unimplemented!("seam-qb: Out::goal_name")
	}
	fn goal_need(&self, g: &JsVal, kind: &str) -> String {
		unimplemented!("seam-qb: Out::goal_need")
	}
	fn goal_window(&self, goals: &JsVal, i: usize) -> JsVal {
		unimplemented!("seam-qb: Out::goal_window")
	}
	fn moved_home(&self, g: &JsVal, from: &JsVal) -> Option<V3> {
		unimplemented!("seam-qb: Out::moved_home")
	}
	fn moved_ref(&self, r: &str) -> String {
		unimplemented!("seam-qb: Out::moved_ref")
	}
	fn near_refs(&self, g: &JsVal) -> (String, String) {
		unimplemented!("seam-qb: Out::near_refs")
	}
	fn ballistic_arc(&self, y: &[f64], a: i64, b: i64, g: f64) -> Option<Arc> {
		unimplemented!("seam-qb: Out::ballistic_arc")
	}
	fn arc_frames(&self, arc: &Arc) -> Vec<i64> {
		unimplemented!("seam-qb: Out::arc_frames")
	}
	fn arc_prescription(&self, y: &[f64], a: i64, b: i64, g: f64) -> Option<Presc> {
		unimplemented!("seam-qb: Out::arc_prescription")
	}
	fn move_hint(&self, x: &dyn Explain, part: &str, f: i64, delta: V3, why: &str) -> Hint {
		unimplemented!("seam-qb: Out::move_hint")
	}
	fn contact_collide(&self, x: &dyn Explain, g: &Group) -> Option<Hint> {
		unimplemented!("seam-qb: Out::contact_collide")
	}
	fn in_hand_at(&self, o: &JsVal, f: i64) -> bool {
		unimplemented!("seam-qb: Out::in_hand_at")
	}
	fn parts_of(&self, scene: &JsVal, id: &str) -> Vec<String> {
		unimplemented!("seam-qb: Out::parts_of")
	}
	fn resting_at(&self, id: &str, f: i64) -> Option<JsVal> {
		unimplemented!("seam-qb: Out::resting_at")
	}
	fn object_pose_at(&self, id: &str, f: i64) -> Option<JsVal> {
		unimplemented!("seam-qb: Out::object_pose_at")
	}
	fn object_boxes_at(&self, id: &str, f: i64) -> Option<Vec<JsVal>> {
		unimplemented!("seam-qb: Out::object_boxes_at")
	}
	fn span_of(&self, o: &JsVal) -> (f64, f64) {
		unimplemented!("seam-qb: Out::span_of")
	}
	fn base_pose_at(&self, id: &str, f: i64) -> Option<JsVal> {
		unimplemented!("seam-qb: Out::base_pose_at")
	}
	fn frame_at(&self, f: i64) -> &Frame {
		unimplemented!("seam-qb: Out::frame_at")
	}
	fn hand_of(&self, id: &str, f: i64) -> Option<String> {
		unimplemented!("seam-qb: Out::hand_of")
	}
	fn is_carried(&self, o: &JsVal) -> bool {
		unimplemented!("seam-qb: Out::is_carried")
	}
	fn is_follow(&self, o: &JsVal) -> bool {
		unimplemented!("seam-qb: Out::is_follow")
	}
	fn prop_origin(&self, s: &Pose, o: &JsVal) -> V3 {
		unimplemented!("seam-qb: Out::prop_origin")
	}
	fn relative(&self, root: &JsVal, b: &JsVal) -> (V3, M3) {
		unimplemented!("seam-qb: Out::relative")
	}
	fn groups_of(&self, scene: &JsVal) -> JsVal {
		unimplemented!("seam-qb: Out::groups_of")
	}
	fn shape_kind(&self, part: &JsVal) -> String {
		unimplemented!("seam-qb: Out::shape_kind")
	}
	fn normal_at(&self, e: &JsVal, p: V3) -> V3 {
		unimplemented!("seam-qb: Out::normal_at")
	}
	fn signed_distance(&self, e: &JsVal, p: V3) -> f64 {
		unimplemented!("seam-qb: Out::signed_distance")
	}
	fn ref_point(&self, f: i64, r: &str) -> Option<V3> {
		unimplemented!("seam-qb: Out::ref_point")
	}
	fn ref_distance(&self, f: i64, a: &str, b: &str) -> Option<f64> {
		unimplemented!("seam-qb: Out::ref_distance")
	}
	fn resolve_bone(&self, sk: &dyn Sk, name: &str) -> Option<String> {
		unimplemented!("seam-qb: Out::resolve_bone")
	}
	fn seats_in_hand(&self, o: &JsVal, id: &str) -> bool {
		unimplemented!("seam-qb: Out::seats_in_hand")
	}
	fn keyed_entries(&self, spec: &JsVal) -> Vec<(String, JsVal)> {
		unimplemented!("seam-qb: Out::keyed_entries")
	}
	fn curve_in(&self, id: &str) -> JsVal {
		unimplemented!("seam-qb: Out::curve_in")
	}
	fn keyed_pose(&self, curve: &JsVal, f: i64) -> (V3, M3) {
		unimplemented!("seam-qb: Out::keyed_pose")
	}
	fn apply_patch(&self, doc: &JsVal, ops: &[JsVal]) -> Result<JsVal, String> {
		unimplemented!("seam-qb: Out::apply_patch")
	}
	fn is_fill_key(&self, k: &JsVal) -> bool {
		unimplemented!("seam-qb: Out::is_fill_key")
	}
	fn general_checks(&self, sk: &dyn Sk, opts: &JsVal) -> Vec<Issue> {
		unimplemented!("seam-qb: Out::general_checks")
	}
	fn contact_pop(&self, i: Issue) -> Option<Issue> {
		unimplemented!("seam-qb: Out::contact_pop")
	}
	fn flight_checks(&self, checks: &JsVal, runs: &[(i64, i64)]) -> Vec<Issue> {
		unimplemented!("seam-qb: Out::flight_checks")
	}
	fn grasp_checks(&self, sk: &dyn Sk) -> Vec<Issue> {
		unimplemented!("seam-qb: Out::grasp_checks")
	}
	fn finger_checks(&self, sk: &dyn Sk) -> Vec<Issue> {
		unimplemented!("seam-qb: Out::finger_checks")
	}
	fn load_checks(&self, sk: &dyn Sk) -> Vec<Issue> {
		unimplemented!("seam-qb: Out::load_checks")
	}
	fn held_drift_issues(&self, sk: &dyn Sk) -> Vec<Issue> {
		unimplemented!("seam-qb: Out::held_drift_issues")
	}
	fn goal_checks(&self, goals: &JsVal) -> (Vec<Issue>, JsVal) {
		unimplemented!("seam-qb: Out::goal_checks")
	}
	fn arm_warnings(&self, sk: &dyn Sk) -> Vec<JsVal> {
		unimplemented!("seam-qb: Out::arm_warnings")
	}
	fn explain_groups(&self, sk: &dyn Sk, spec: &JsVal, groups: &mut Vec<Group>, user_spec: Option<&JsVal>) {
		unimplemented!("seam-qb: Out::explain_groups")
	}
}
