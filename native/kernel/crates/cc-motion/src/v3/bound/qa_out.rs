//! qa/host `Out` for `Compiled`: the first half of qa over the compile result and the modules it calls (group
//! seam-qa).
#![allow(unused_variables, unused_imports)]

use crate::math as jm;
use cc_doc::Value;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use crate::v3::qa::host::*;

impl<O: std::ops::Deref<Target = crate::v3::compiler::compile::Out>> crate::v3::qa::host::Out for crate::v3::bound::Compiled<O> {
	fn frames(&self) -> &[Frame] {
		unimplemented!("seam-qa: Out::frames")
	}
	fn f0(&self) -> i64 {
		unimplemented!("seam-qa: Out::f0")
	}
	fn fps(&self) -> Option<f64> {
		unimplemented!("seam-qa: Out::fps")
	}
	fn frame_count(&self) -> i64 {
		unimplemented!("seam-qa: Out::frame_count")
	}
	fn sk(&self) -> &Skeleton {
		unimplemented!("seam-qa: Out::sk")
	}
	fn spec(&self) -> &Value {
		unimplemented!("seam-qa: Out::spec")
	}
	fn scene(&self) -> &Value {
		unimplemented!("seam-qa: Out::scene")
	}
	fn objects_at(&self, i: usize) -> Vec<(String, ObjBox)> {
		unimplemented!("seam-qa: Out::objects_at")
	}
	fn time_map(&self, t: f64) -> f64 {
		unimplemented!("seam-qa: Out::time_map")
	}
	fn hold_entry(&self, id: &str) -> Option<Value> {
		unimplemented!("seam-qa: Out::hold_entry")
	}
	fn baked(&self, ch: &str) -> Option<&[Value]> {
		unimplemented!("seam-qa: Out::baked")
	}
	fn keys(&self) -> &[Value] {
		unimplemented!("seam-qa: Out::keys")
	}
	fn flight_runs(&self) -> Vec<(i64, i64)> {
		unimplemented!("seam-qa: Out::flight_runs")
	}
	fn flight_pop(&self, key: &str) -> Option<Issue> {
		unimplemented!("seam-qa: Out::flight_pop")
	}
	fn fixed(&self) -> &Value {
		unimplemented!("seam-qa: Out::fixed")
	}
	fn socket_rim(&self, name: &str) -> bool {
		unimplemented!("seam-qa: Out::socket_rim")
	}
	fn ref_point(&self, f: i64, r: &str) -> Option<V3> {
		unimplemented!("seam-qa: Out::ref_point")
	}
	fn ref_distance(&self, f: i64, a: &str, b: &str) -> Option<f64> {
		unimplemented!("seam-qa: Out::ref_distance")
	}
	fn opening_of(&self, boxes: &[Value]) -> V3 {
		unimplemented!("seam-qa: Out::opening_of")
	}
	fn parts_of(&self, scene: &Value, id: &str) -> Vec<String> {
		unimplemented!("seam-qa: Out::parts_of")
	}
	fn object_boxes_at(&self, id: &str, f: i64) -> Option<Vec<ObjBox>> {
		unimplemented!("seam-qa: Out::object_boxes_at")
	}
	fn hand_of(&self, id: &str, f: i64) -> Option<String> {
		unimplemented!("seam-qa: Out::hand_of")
	}
	fn mover_of(&self, id: &str) -> String {
		unimplemented!("seam-qa: Out::mover_of")
	}
	fn span_of(&self, o: &Value) -> (f64, f64) {
		unimplemented!("seam-qa: Out::span_of")
	}
	fn object_pose_at(&self, part: &str, f: i64) -> Value {
		unimplemented!("seam-qa: Out::object_pose_at")
	}
	fn shape_kind(&self, o: &Value) -> String {
		unimplemented!("seam-qa: Out::shape_kind")
	}
	fn normal_at(&self, e: &Value, p: V3) -> V3 {
		unimplemented!("seam-qa: Out::normal_at")
	}
	fn closest_point(&self, e: &Value, p: V3) -> V3 {
		unimplemented!("seam-qa: Out::closest_point")
	}
	fn capsule_depth(&self, e: &Value, a: V3, b: V3, r: f64) -> f64 {
		unimplemented!("seam-qa: Out::capsule_depth")
	}
	fn signed_distance(&self, e: &Value, p: V3) -> f64 {
		unimplemented!("seam-qa: Out::signed_distance")
	}
	fn gap_under(&self, ids: &[String], points: &[V3], f: i64) -> f64 {
		unimplemented!("seam-qa: Out::gap_under")
	}
	fn bottom_points(&self, e: &Value, half: V3) -> Vec<V3> {
		unimplemented!("seam-qa: Out::bottom_points")
	}
	fn seats_in_hand(&self, spec: &Value, o: &Value, id: &str) -> bool {
		unimplemented!("seam-qa: Out::seats_in_hand")
	}
	fn is_carried(&self, o: &Value) -> bool {
		unimplemented!("seam-qa: Out::is_carried")
	}
	fn is_follow(&self, o: &Value) -> bool {
		unimplemented!("seam-qa: Out::is_follow")
	}
	fn moves_record(&self, o: &Value) -> bool {
		unimplemented!("seam-qa: Out::moves_record")
	}
	fn keyed_entries(&self, spec: &Value) -> Vec<(String, Value)> {
		unimplemented!("seam-qa: Out::keyed_entries")
	}
	fn resolve_anchor(&self, name: &str, s: &Pose, diag: &Value, c: &Value) -> Result<V3, String> {
		unimplemented!("seam-qa: Out::resolve_anchor")
	}
	fn object_frame(&self, a: &Value, name: &str, fr: &Frame, k: &str) -> M3 {
		unimplemented!("seam-qa: Out::object_frame")
	}
	fn solve_frame(&self, channels: &Value, f: i64) -> Pose {
		unimplemented!("seam-qa: Out::solve_frame")
	}
	fn channels_at(&self, f: i64) -> Value {
		unimplemented!("seam-qa: Out::channels_at")
	}
	fn tilt_frame(&self, yaw: f64, pitch: f64, roll: f64) -> Option<M3> {
		unimplemented!("seam-qa: Out::tilt_frame")
	}
	fn wrist(&self, s: &mut Pose, side: &str, twist: f64, flex: f64) {
		unimplemented!("seam-qa: Out::wrist")
	}
	fn walk_spans(&self, keys: &[Value]) -> Vec<(f64, f64)> {
		unimplemented!("seam-qa: Out::walk_spans")
	}
	fn limb_depth(&self, s: &Pose, b: usize) -> LimbHit {
		unimplemented!("seam-qa: Out::limb_depth")
	}
	fn body_normal(&self, s: &Pose, p: V3, bone: usize) -> Option<V3> {
		unimplemented!("seam-qa: Out::body_normal")
	}
	fn pop_checks(&self, limits: &Value, push: &mut Push) {
		unimplemented!("seam-qa: Out::pop_checks")
	}
	fn float_checks(&self, checks: &Value) -> Vec<Issue> {
		unimplemented!("seam-qa: Out::float_checks")
	}
	fn air_runs(&self, supports: &Value) -> Vec<(usize, usize)> {
		unimplemented!("seam-qa: Out::air_runs")
	}
	fn missing_fall(&self, a: i64, b: i64) -> f64 {
		unimplemented!("seam-qa: Out::missing_fall")
	}
	fn float_limit(&self) -> f64 {
		unimplemented!("seam-qa: Out::float_limit")
	}
	fn active(&self, f: usize, when: &Value) -> bool {
		unimplemented!("seam-qa: Out::active")
	}
	fn contact_gap(&self, f: usize, k: &Value) -> Option<f64> {
		unimplemented!("seam-qa: Out::contact_gap")
	}
	fn momentum_of(&self, f: usize, fps: f64) -> Option<Momentum> {
		unimplemented!("seam-qa: Out::momentum_of")
	}
	fn person_capsules(&self, person: &Value, f: i64) -> Vec<(String, V3, V3, f64)> {
		unimplemented!("seam-qa: Out::person_capsules")
	}
	fn knee_why(&self, prefix: &str, fold: &Value) -> String {
		unimplemented!("seam-qa: Out::knee_why")
	}
	fn knee_fold_hint(&self, x: &crate::v3::qa::explain::Ctx, k: &str, f: i64, why: &str, foot: &Value) -> Option<Hint> {
		unimplemented!("seam-qa: Out::knee_fold_hint")
	}
	fn self_note(&self, x: &crate::v3::qa::explain::Ctx, g: &Value, part: Option<&str>) -> String {
		unimplemented!("seam-qa: Out::self_note")
	}
	fn sibling_hint(&self, kind: &str, x: &crate::v3::qa::explain::Ctx, g: &Value) -> Option<Option<Hint>> {
		unimplemented!("seam-qa: Out::sibling_hint")
	}
	fn attach_patches(&self, groups: Vec<Value>, fixes: Vec<Option<Value>>, x: &crate::v3::qa::explain::Ctx, user_spec: Option<&Value>) -> Vec<Value> {
		unimplemented!("seam-qa: Out::attach_patches")
	}
}
