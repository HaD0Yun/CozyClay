//! fix/ext `Host` for `FixRun`: the fixes on the running compile (compile.js engine) and the QA, body, anchor and
//! object-pose functions they call; `apply_fixes` is what compiler/seam `Env::apply_fixes` calls (group seam-qa).
#![allow(unused_variables, unused_imports)]

/// The fixes' host over a compile in progress. Its fields are the group's to choose.
pub struct FixRun<'a> {
	pub engine: &'a dyn crate::v3::compiler::compile::Engine,
}

/// applyFixes(out, fix, engine, { whole, repair }) on the compiler's out: the take as fix/ holds it is read from `out`,
/// the fixes run on it through `FixRun`, the levers they set are written back to out.ctx and out.fixed is answered.
pub fn apply_fixes(out: &crate::v3::compiler::compile::Out, fix: &crate::js::JsVal, engine: &dyn crate::v3::compiler::compile::Engine, whole: bool, repair: bool) -> crate::v3::compiler::pose::Res<crate::js::JsVal> {
	unimplemented!("seam-qa: apply_fixes")
}

use std::rc::Rc;
use cc_doc::Value;
use crate::v3::fix::take::{Ctx, Frame, Key, ObjBox, Out, Pop, Solved};
use crate::math as jm;
use crate::v3::fix::ext::*;

impl crate::v3::fix::ext::Host for FixRun<'_> {
	type X = ();
	type Body = std::rc::Rc<crate::v3::body::Body>;
	type Qa = crate::v3::qa::index::QaResult;
	fn solve(&mut self, out: &mut Out<Self::X>, frames: &[i64]) {
		unimplemented!("seam-qa: Host::solve")
	}
	fn rebake(&mut self, out: &mut Out<Self::X>, keys: Vec<Key>) {
		unimplemented!("seam-qa: Host::rebake")
	}
	fn all(&self, out: &Out<Self::X>) -> Vec<i64> {
		unimplemented!("seam-qa: Host::all")
	}
	fn objects_at(&self, out: &Out<Self::X>, i: i64) -> Vec<(String, ObjBox)> {
		unimplemented!("seam-qa: Host::objects_at")
	}
	fn object_hand(&self, out: &Out<Self::X>, id: &str, f: i64) -> bool {
		unimplemented!("seam-qa: Host::object_hand")
	}
	fn run_motion_qa(&self, out: &Out<Self::X>, spec: &Value) -> Self::Qa {
		unimplemented!("seam-qa: Host::run_motion_qa")
	}
	fn no_worse(&self, a: &Self::Qa, b: &Self::Qa) -> bool {
		unimplemented!("seam-qa: Host::no_worse")
	}
	fn compare_qa(&self, a: &Self::Qa, b: &Self::Qa) -> Verdict {
		unimplemented!("seam-qa: Host::compare_qa")
	}
	fn group_key(&self, g: &QaGroup) -> String {
		unimplemented!("seam-qa: Host::group_key")
	}
	fn air_runs(&self, out: &Out<Self::X>, supports: &[Value]) -> Vec<(i64, i64)> {
		unimplemented!("seam-qa: Host::air_runs")
	}
	fn speed_excess(&self, out: &Out<Self::X>, lim: Option<&Value>, limits: &Value) -> Vec<f64> {
		unimplemented!("seam-qa: Host::speed_excess")
	}
	fn missing_fall(&self, out: &Out<Self::X>, a: i64, b: i64) -> f64 {
		unimplemented!("seam-qa: Host::missing_fall")
	}
	fn is_pop(&self, k: &Kin, f: usize, floor: f64) -> bool {
		unimplemented!("seam-qa: Host::is_pop")
	}
	fn pop_checks(&self, out: &Out<Self::X>, frames: &[Rc<Frame>], limits: &Value) -> Vec<(String, String, i64, f64, f64)> {
		unimplemented!("seam-qa: Host::pop_checks")
	}
	fn flights(&self, out: &Out<Self::X>, runs: &[(i64, i64)]) -> Vec<(i64, i64)> {
		unimplemented!("seam-qa: Host::flights")
	}
	fn falling_runs(&self, out: &Out<Self::X>, runs: &[(i64, i64)]) -> Vec<(i64, i64)> {
		unimplemented!("seam-qa: Host::falling_runs")
	}
	fn pops_of(&self, out: &Out<Self::X>) -> Vec<(String, Pop)> {
		unimplemented!("seam-qa: Host::pops_of")
	}
	fn run_drift(&self, out: &Out<Self::X>, a: i64, b: i64) -> f64 {
		unimplemented!("seam-qa: Host::run_drift")
	}
	fn world_checks(&self, out: &Out<Self::X>, i: i64, objs: &[(String, ObjBox)], limits: &Value, allow: Option<&Value>) -> Vec<(String, String, f64)> {
		unimplemented!("seam-qa: Host::world_checks")
	}
	fn object_checks(&self, out: &Out<Self::X>) -> Vec<Issue> {
		unimplemented!("seam-qa: Host::object_checks")
	}
	fn people_checks(&self, out: &Out<Self::X>, ctx: &Ctx, f0: i64, frames: &[Rc<Frame>], checks: &Value) -> Vec<Issue> {
		unimplemented!("seam-qa: Host::people_checks")
	}
	fn goal_checks(&self, out: &Out<Self::X>, goals: &Value) -> Vec<(String, bool)> {
		unimplemented!("seam-qa: Host::goal_checks")
	}
	fn person_capsules(&self, out: &Out<Self::X>, id: &str, f: i64) -> Vec<(String, V3, V3, f64)> {
		unimplemented!("seam-qa: Host::person_capsules")
	}
	fn apart_of(&self, out: &Out<Self::X>, id: &str) -> f64 {
		unimplemented!("seam-qa: Host::apart_of")
	}
	fn capsules_for(&self, out: &Out<Self::X>) -> Vec<(String, String, String, f64)> {
		unimplemented!("seam-qa: Host::capsules_for")
	}
	fn seg_points(&self, a: V3, b: V3, n: usize) -> Vec<V3> {
		unimplemented!("seam-qa: Host::seg_points")
	}
	fn sd_box(&self, p: V3, b: &ObjBox) -> f64 {
		unimplemented!("seam-qa: Host::sd_box")
	}
	fn box_normal(&self, p: V3, b: &ObjBox) -> V3 {
		unimplemented!("seam-qa: Host::box_normal")
	}
	fn seg_dist(&self, p1: V3, q1: V3, p2: V3, q2: V3) -> f64 {
		unimplemented!("seam-qa: Host::seg_dist")
	}
	fn head_depth(&self, out: &Out<Self::X>, s: &Solved, p: V3) -> f64 {
		unimplemented!("seam-qa: Host::head_depth")
	}
	fn sole_points(&self, out: &Out<Self::X>, s: &Solved, side: &str) -> Sole {
		unimplemented!("seam-qa: Host::sole_points")
	}
	fn ground_sole(&self, out: &Out<Self::X>, i: i64, side: &str) -> Sole {
		unimplemented!("seam-qa: Host::ground_sole")
	}
	fn ground_y(&self, out: &Out<Self::X>, i: i64, p: V3) -> f64 {
		unimplemented!("seam-qa: Host::ground_y")
	}
	fn foot_probes(&self, out: &Out<Self::X>, s: &Solved, side: &str) -> Vec<V3> {
		unimplemented!("seam-qa: Host::foot_probes")
	}
	fn foot_depths(&self, probes: &[V3], b: &ObjBox) -> FootDepth {
		unimplemented!("seam-qa: Host::foot_depths")
	}
	fn region_of(&self, out: &Out<Self::X>, b: usize) -> String {
		unimplemented!("seam-qa: Host::region_of")
	}
	fn body_centre(&self, out: &Out<Self::X>, s: &Solved) -> V3 {
		unimplemented!("seam-qa: Host::body_centre")
	}
	fn ballistic_arc(&self, y: &[f64], a: i64, b: i64, g: f64, max_fix: f64) -> Option<Vec<f64>> {
		unimplemented!("seam-qa: Host::ballistic_arc")
	}
	fn momentum_of(&self, out: &Out<Self::X>, i: i64, fps: f64) -> Option<(V3, M3)> {
		unimplemented!("seam-qa: Host::momentum_of")
	}
	fn rotation_vector(&self, r: M3) -> V3 {
		unimplemented!("seam-qa: Host::rotation_vector")
	}
	fn body_for(&self, out: &Out<Self::X>) -> Option<Self::Body> {
		unimplemented!("seam-qa: Host::body_for")
	}
	fn body_skip(&self, body: &Self::Body, b: usize) -> Vec<usize> {
		unimplemented!("seam-qa: Host::body_skip")
	}
	fn body_normal(&self, body: &Self::Body, s: &Solved, p: V3, skip: &[usize]) -> Option<V3> {
		unimplemented!("seam-qa: Host::body_normal")
	}
	fn limb_depth(&self, body: &Self::Body, out: &Out<Self::X>, s: &Solved, b: usize) -> LimbDepth {
		unimplemented!("seam-qa: Host::limb_depth")
	}
	fn segment_depth(&self, body: &Self::Body, out: &Out<Self::X>, s: &Solved, bone: usize, a: V3, b: V3) -> f64 {
		unimplemented!("seam-qa: Host::segment_depth")
	}
	fn body_distance(&self, body: &Self::Body, s: &Solved, p: V3, skip: &[usize]) -> (i64, f64) {
		unimplemented!("seam-qa: Host::body_distance")
	}
	fn axis_end(&self, out: &Out<Self::X>, b: usize) -> usize {
		unimplemented!("seam-qa: Host::axis_end")
	}
	fn resolve_anchor(&self, out: &Out<Self::X>, name: &str, frame: &Frame, f: i64) -> Option<V3> {
		unimplemented!("seam-qa: Host::resolve_anchor")
	}
	fn arm_reach(&self, out: &Out<Self::X>, k: &str) -> f64 {
		unimplemented!("seam-qa: Host::arm_reach")
	}
	fn root_pose_at(&self, out: &Out<Self::X>, id: &str, f: i64) -> Option<(V3, M3)> {
		unimplemented!("seam-qa: Host::root_pose_at")
	}
	fn span_of(&self, out: &Out<Self::X>, o: &Value) -> (i64, i64) {
		unimplemented!("seam-qa: Host::span_of")
	}
}
