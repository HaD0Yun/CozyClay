//! edit_lanes `Lanes` for `Ports`: each method delegates to the port that holds the JS function it names (group
//! seam-lanes).
#![allow(unused_variables, unused_imports)]

use crate::v3::edit_vals::{get, m3_of, v3_of};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{M3, V};
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};
use crate::v3::edit_lanes::*;

impl crate::v3::edit_lanes::Lanes for crate::v3::bound::Ports {
	type Out = crate::v3::bound::Compiled;
	type BendPlane = [f64; 3];
	type Skin = std::rc::Rc<crate::v3::body::Body>;
	fn now_ms(&self) -> f64 {
		unimplemented!("seam-lanes: Lanes::now_ms")
	}
	fn resolve_bone(&self, sk: &Skeleton, name: &str) -> (Option<String>, String) {
		unimplemented!("seam-lanes: Lanes::resolve_bone")
	}
	fn object_boxes_at(&self, out: &Self::Out, id: &str, f: i64) -> Option<Vec<Body>> {
		unimplemented!("seam-lanes: Lanes::object_boxes_at")
	}
	fn parts_of(&self, scene: &Value, id: &str) -> Vec<String> {
		unimplemented!("seam-lanes: Lanes::parts_of")
	}
	fn in_hand_at(&self, o: &Value, f: i64) -> bool {
		unimplemented!("seam-lanes: Lanes::in_hand_at")
	}
	fn root_pose_at(&self, out: &Self::Out, id: &str, f: i64) -> Option<Pose> {
		unimplemented!("seam-lanes: Lanes::root_pose_at")
	}
	fn span_of(&self, out: &Self::Out, o: &Value) -> (f64, f64) {
		unimplemented!("seam-lanes: Lanes::span_of")
	}
	fn rider_of(&self, out: &Self::Out, id: &str) -> bool {
		unimplemented!("seam-lanes: Lanes::rider_of")
	}
	fn is_carried(&self, o: &Value) -> bool {
		unimplemented!("seam-lanes: Lanes::is_carried")
	}
	fn is_follow(&self, o: &Value) -> bool {
		unimplemented!("seam-lanes: Lanes::is_follow")
	}
	fn is_switch(&self, o: &Value) -> bool {
		unimplemented!("seam-lanes: Lanes::is_switch")
	}
	fn moves_record(&self, o: &Value) -> bool {
		unimplemented!("seam-lanes: Lanes::moves_record")
	}
	fn is_free(&self, o: &Value) -> bool {
		unimplemented!("seam-lanes: Lanes::is_free")
	}
	fn carried_pose(&self, sk: &Skeleton, spec: &Value, s: &State, prop: &str, fixed: bool) -> Pose {
		unimplemented!("seam-lanes: Lanes::carried_pose")
	}
	fn compose(&self, a: &Pose, b: &Pose) -> Pose {
		unimplemented!("seam-lanes: Lanes::compose")
	}
	fn relative(&self, a: &Pose, b: &Pose) -> Pose {
		unimplemented!("seam-lanes: Lanes::relative")
	}
	fn free_g(&self) -> f64 {
		unimplemented!("seam-lanes: Lanes::free_g")
	}
	fn flight_time(&self, h: f64, vy: f64, g: f64) -> f64 {
		unimplemented!("seam-lanes: Lanes::flight_time")
	}
	fn person_joint(&self, scene: &Value, id: &str, bone: &str, f: i64) -> Option<V> {
		unimplemented!("seam-lanes: Lanes::person_joint")
	}
	fn people_list(&self, scene: &Value) -> String {
		unimplemented!("seam-lanes: Lanes::people_list")
	}
	fn object_ok(&self, err: &mut dyn FnMut(String), scene: &Value, tag: &str, name: &str, groups: bool) -> bool {
		unimplemented!("seam-lanes: Lanes::object_ok")
	}
	fn resolve_anchor(&self, out: &Self::Out, name: &str, i: usize, f: i64) -> Option<V> {
		unimplemented!("seam-lanes: Lanes::resolve_anchor")
	}
	fn did_you_mean(&self, name: &str, options: &[String]) -> String {
		unimplemented!("seam-lanes: Lanes::did_you_mean")
	}
	fn fmt(&self, v: Option<&Value>) -> String {
		unimplemented!("seam-lanes: Lanes::fmt")
	}
	fn canonical_goals(&self, goals: &Value) -> Option<Value> {
		unimplemented!("seam-lanes: Lanes::canonical_goals")
	}
	fn palm_axes(&self, sk: &Skeleton, s: &State, side: &str) -> (V, V, V) {
		unimplemented!("seam-lanes: Lanes::palm_axes")
	}
	fn landscape<'a>(&'a self, sk: &'a Skeleton, s: &'a State, side: &str, hand: &M3, w: V, plane: &Self::BendPlane) -> Box<dyn ArmLandscape + 'a> {
		unimplemented!("seam-lanes: Lanes::landscape")
	}
	fn bend_plane(&self, sk: &Skeleton, s: &State, side: &str) -> Self::BendPlane {
		unimplemented!("seam-lanes: Lanes::bend_plane")
	}
	fn body_for(&self, sk: &Skeleton) -> Option<Self::Skin> {
		unimplemented!("seam-lanes: Lanes::body_for")
	}
	fn segment_depth(&self, skin: &Self::Skin, sk: &Skeleton, s: &State, bone: usize, a: V, b: V) -> f64 {
		unimplemented!("seam-lanes: Lanes::segment_depth")
	}
	fn sd_box(&self, p: V, b: &Body) -> f64 {
		unimplemented!("seam-lanes: Lanes::sd_box")
	}
	fn box_normal(&self, p: V, b: &Body) -> V {
		unimplemented!("seam-lanes: Lanes::box_normal")
	}
	fn seg_points(&self, a: V, b: V) -> Vec<V> {
		unimplemented!("seam-lanes: Lanes::seg_points")
	}
	fn capsules_for(&self, sk: &Skeleton) -> Vec<(String, String, String, f64)> {
		unimplemented!("seam-lanes: Lanes::capsules_for")
	}
	fn qa_limit(&self, name: &str) -> f64 {
		unimplemented!("seam-lanes: Lanes::qa_limit")
	}
	fn ground_sole(&self, out: &Self::Out, i: usize, side: &str) -> Option<(V, V)> {
		unimplemented!("seam-lanes: Lanes::ground_sole")
	}
	fn ref_kinds(&self) -> Vec<String> {
		unimplemented!("seam-lanes: Lanes::ref_kinds")
	}
	fn probe_fields(&self) -> Vec<String> {
		unimplemented!("seam-lanes: Lanes::probe_fields")
	}
	fn clamp_probe(&self, frames: &Value, last: f64, at: &str, notes: &mut Vec<String>) -> Option<[f64; 2]> {
		unimplemented!("seam-lanes: Lanes::clamp_probe")
	}
	fn fit_every(&self, every: f64, span: f64, max: f64, at: &str, notes: &mut Vec<String>) -> f64 {
		unimplemented!("seam-lanes: Lanes::fit_every")
	}
	fn relax_spec(&self, spec: Value, scene: &Value, notes: &mut Vec<String>, sk: &Skeleton) -> Value {
		unimplemented!("seam-lanes: Lanes::relax_spec")
	}
	fn skill_info(&self) -> &Value {
		unimplemented!("seam-lanes: Lanes::skill_info")
	}
	fn expand_use(&self, spec: &Value, ctx: &mut Ctx) -> Result<(Value, Value), String> {
		unimplemented!("seam-lanes: Lanes::expand_use")
	}
	fn resolve_frames(&self, spec: &Value, ctx: &mut Ctx) -> Result<Value, String> {
		unimplemented!("seam-lanes: Lanes::resolve_frames")
	}
	fn excess_of(&self, g: &Value) -> f64 {
		unimplemented!("seam-lanes: Lanes::excess_of")
	}
	fn weight_of(&self, g: &Value) -> f64 {
		unimplemented!("seam-lanes: Lanes::weight_of")
	}
	fn group_key(&self, g: &Value) -> String {
		unimplemented!("seam-lanes: Lanes::group_key")
	}
	fn compare_qa(&self, next: &Value, base: &Value) -> Value {
		unimplemented!("seam-lanes: Lanes::compare_qa")
	}
	fn no_worse(&self, next: &Value, base: &Value) -> bool {
		unimplemented!("seam-lanes: Lanes::no_worse")
	}
	fn blocking_of(&self, groups: &[Value]) -> Vec<Value> {
		unimplemented!("seam-lanes: Lanes::blocking_of")
	}
	fn blocking_count(&self, qa: &Value) -> f64 {
		unimplemented!("seam-lanes: Lanes::blocking_count")
	}
	fn qa_problems(&self, qa: &Value) -> f64 {
		unimplemented!("seam-lanes: Lanes::qa_problems")
	}
	fn apply_patch(&self, doc: &Value, patch: &Value) -> Result<Value, String> {
		unimplemented!("seam-lanes: Lanes::apply_patch")
	}
	fn compile_motion(&self, spec: &Value, ctx: &mut Ctx, opts: &Value) -> Result<Self::Out, String> {
		unimplemented!("seam-lanes: Lanes::compile_motion")
	}
	fn validate_spec(&self, spec: &Value, ctx: &mut Ctx) -> Result<(), String> {
		unimplemented!("seam-lanes: Lanes::validate_spec")
	}
	fn expand_generators(&self, spec: &Value, sk: &Skeleton) -> Result<Value, String> {
		unimplemented!("seam-lanes: Lanes::expand_generators")
	}
	fn bake_channels(&self, keys: &Value, frames: f64, flow: &Value) -> Value {
		unimplemented!("seam-lanes: Lanes::bake_channels")
	}
	fn flow_options(&self, flow: &Value) -> Value {
		unimplemented!("seam-lanes: Lanes::flow_options")
	}
	fn state_at(&self, keys: &Value, f: f64) -> Result<Value, String> {
		unimplemented!("seam-lanes: Lanes::state_at")
	}
	fn prepare_spec(&self, spec: &Value, sk: &Skeleton, scene: &Value, notes: &mut Vec<String>, refusals: &mut Vec<String>) -> Result<Value, String> {
		unimplemented!("seam-lanes: Lanes::prepare_spec")
	}
	fn auto_spec(&self, spec: &Value, sk: &Skeleton) -> Value {
		unimplemented!("seam-lanes: Lanes::auto_spec")
	}
	fn name_checks(&self, spec: &Value) -> Value {
		unimplemented!("seam-lanes: Lanes::name_checks")
	}
	fn is_fill_key(&self, k: &Value) -> bool {
		unimplemented!("seam-lanes: Lanes::is_fill_key")
	}
	fn classify_spans(&self, spec: &Value, baked: &Value, frames: usize) -> (Vec<String>, Vec<(f64, f64, String)>) {
		unimplemented!("seam-lanes: Lanes::classify_spans")
	}
	fn run_motion_qa(&self, sk: &Skeleton, out: &Self::Out, spec: &Value, opts: &Value) -> Result<Value, String> {
		unimplemented!("seam-lanes: Lanes::run_motion_qa")
	}
	fn air_runs(&self, out: &Self::Out, supports: &Value) -> Vec<[f64; 2]> {
		unimplemented!("seam-lanes: Lanes::air_runs")
	}
	fn min_flight(&self) -> f64 {
		unimplemented!("seam-lanes: Lanes::min_flight")
	}
	fn observe_motion(&self, sk: &Skeleton, out: &Self::Out, checks: &Value) -> Value {
		unimplemented!("seam-lanes: Lanes::observe_motion")
	}
	fn held_readings(&self, out: &Self::Out) -> Option<Value> {
		unimplemented!("seam-lanes: Lanes::held_readings")
	}
	fn observe_near(&self, sk: &Skeleton, out: &Self::Out) -> Option<Value> {
		unimplemented!("seam-lanes: Lanes::observe_near")
	}
	fn observe_wrist(&self, sk: &Skeleton, out: &Self::Out) -> Option<Value> {
		unimplemented!("seam-lanes: Lanes::observe_wrist")
	}
	fn observe_load(&self, sk: &Skeleton, out: &Self::Out) -> Option<Value> {
		unimplemented!("seam-lanes: Lanes::observe_load")
	}
	fn observe_life(&self, sk: &Skeleton, out: &Self::Out, keys: &Value) -> Value {
		unimplemented!("seam-lanes: Lanes::observe_life")
	}
	fn observe_gait(&self, sk: &Skeleton, out: &Self::Out, keys: &Value) -> Option<Value> {
		unimplemented!("seam-lanes: Lanes::observe_gait")
	}
	fn spring_pivots(&self, out: &Self::Out) -> Option<Value> {
		unimplemented!("seam-lanes: Lanes::spring_pivots")
	}
	fn observe_asked(&self, out: &Self::Out, used: &Value, use_: &Value, checks: &Value, goals: &Value, results: &Value) -> Option<Value> {
		unimplemented!("seam-lanes: Lanes::observe_asked")
	}
	fn units(&self, name: &str) -> String {
		unimplemented!("seam-lanes: Lanes::units")
	}
}
