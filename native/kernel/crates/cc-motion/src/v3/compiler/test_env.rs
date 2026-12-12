//! The neighbours a unit test of the compiler installs (seam.rs): a scene with no bodies and no collision body, fixes
//! off. fixOptions and fitWeight are the JS's own (fix/index.js, fix/self.js); what a test never reaches panics.
use std::rc::Rc;

use super::channels::Baked;
use super::compile::{truthy, Engine, Out, Solved};
use super::math::{M3, V3};
use super::pose::{Chans, Res};
use super::seam::{self, BodyModel, Env, HoldHook, Now, TimeMap, WristBody};
use super::skeleton::{Skeleton, State};
use crate::js::JsVal;
use crate::math as jm;

pub struct Bare;

impl Env for Bare {
	fn wrist_body(&self, _: &Skeleton) -> Option<WristBody> {
		None
	}
	fn body_distance(&self, _: &WristBody, _: &State, _: V3) -> f64 {
		unreachable!()
	}
	fn keep_out(&self, _: &WristBody, _: &Skeleton, _: &State, _: V3, _: f64) -> Option<V3> {
		unreachable!()
	}
	fn hand_clear(&self) -> f64 {
		unreachable!()
	}
	fn forget_centres(&self, _: &State) {}
	fn body_for(&self, _: &Skeleton) -> Option<BodyModel> {
		None
	}
	fn segment_depth(&self, _: &BodyModel, _: &Skeleton, _: &State, _: usize, _: V3, _: V3) -> f64 {
		unreachable!()
	}
	fn capsule_depth(&self, _: &JsVal, _: V3, _: V3, _: f64) -> f64 {
		unreachable!()
	}
	fn shape_kind(&self, _: &JsVal) -> String {
		unreachable!()
	}
	fn parts_of(&self, scene: &JsVal, id: &str) -> Vec<String> {
		if truthy(scene.get("objects").get(id)) {
			vec![id.to_string()]
		} else {
			Vec::new()
		}
	}
	fn object_pose_at(&self, _: &Out, _: &str, _: f64, _: Option<&Now>) -> Res<JsVal> {
		unreachable!()
	}
	fn hand_of(&self, _: &Out, _: &str, _: f64) -> Res<Option<String>> {
		Ok(None)
	}
	fn resting_at(&self, _: &Out, _: &str, _: f64) -> Res<JsVal> {
		Ok(JsVal::Undef)
	}
	fn span_of(&self, _: &Out, _: &JsVal) -> (f64, f64) {
		unreachable!()
	}
	fn frame_at(&self, out: &Out, f: f64) -> Res<Option<Rc<Solved>>> {
		Ok(out.frame(f as usize))
	}
	fn seats_in_hand(&self, _: &JsVal, _: &JsVal, _: &JsVal, _: &str) -> bool {
		false
	}
	fn sd_box(&self, _: V3, _: V3, _: &M3, _: V3) -> f64 {
		unreachable!()
	}
	fn socket_palm(&self, _: &str, _: &JsVal, _: &str, _: V3, _: &JsVal) -> M3 {
		unreachable!()
	}
	fn sockets_of(&self, _: &JsVal, _: &str) -> Vec<JsVal> {
		Vec::new()
	}
	fn socket_named(&self, _: &JsVal, _: &str, _: &JsVal) -> JsVal {
		JsVal::Null
	}
	fn socket_world(&self, _: &JsVal, _: &JsVal) -> JsVal {
		unreachable!()
	}
	fn socket_distance(&self, _: &JsVal, _: V3) -> f64 {
		unreachable!()
	}
	fn face_from(&self, _: &[JsVal], _: V3) -> JsVal {
		unreachable!()
	}
	fn rim_point(&self, _: &JsVal, _: V3) -> (V3, V3) {
		unreachable!()
	}
	fn support_face(&self, _: V3, _: V3, _: V3) -> JsVal {
		unreachable!()
	}
	fn support_height(&self, _: f64, _: f64, _: f64) -> f64 {
		unreachable!()
	}
	fn gap_under(&self, _: &JsVal, _: &[String], _: &JsVal, _: &JsVal) -> (f64, Option<String>) {
		unreachable!()
	}
	fn bottom_points(&self, _: &JsVal, _: V3) -> JsVal {
		unreachable!()
	}
	fn support_consts(&self) -> (f64, f64, f64) {
		unreachable!()
	}
	fn group_of(&self, _: &JsVal, _: &str) -> JsVal {
		JsVal::Undef
	}
	fn person_joint(&self, _: &JsVal, _: &JsVal, _: &JsVal, _: f64) -> Option<V3> {
		None
	}
	fn people_list(&self, _: &JsVal) -> String {
		"none".into()
	}
	fn is_carried(&self, o: &JsVal) -> bool {
		truthy(o.get("prop"))
	}
	fn is_follow(&self, o: &JsVal) -> bool {
		!matches!(o.get("follow"), JsVal::Undef)
	}
	fn is_switch(&self, _: &JsVal) -> bool {
		false
	}
	fn moves_record(&self, o: &JsVal) -> bool {
		truthy(o)
	}
	fn hinge_pose(&self, _: &JsVal, _: &JsVal, _: &Baked, _: f64) -> JsVal {
		unreachable!()
	}
	fn compose(&self, _: &JsVal, _: &JsVal) -> JsVal {
		unreachable!()
	}
	fn relative(&self, _: &JsVal, _: &JsVal) -> JsVal {
		unreachable!()
	}
	fn is_free(&self, _: &JsVal) -> bool {
		false
	}
	fn free_swung_at(&self, _: &JsVal, _: &JsVal, _: Option<&TimeMap>, _: &str, _: f64) -> Res<JsVal> {
		unreachable!()
	}
	fn fix_options(&self, fix: &JsVal) -> JsVal {
		let b = |v: bool| JsVal::Bool(v);
		if matches!(fix, JsVal::Bool(false)) {
			return JsVal::object(["reach", "slide", "clear", "self", "retime", "stance", "grasp", "person", "ballistic", "spin"].iter().map(|k| (k.to_string(), b(false))).chain([("penetration".to_string(), JsVal::Num(0.0))]).collect());
		}
		let on = |k: &str| !matches!(fix.get(k), JsVal::Bool(false));
		let pen = match fix.get("penetration") {
			JsVal::Bool(true) => 0.02,
			v => jm::min(0.05, jm::max(0.0, v.num().filter(|x| !x.is_nan()).unwrap_or(0.0))),
		};
		let mut fields: Vec<(String, JsVal)> = ["reach", "slide", "clear"].iter().map(|k| (k.to_string(), b(on(k)))).collect();
		fields.push(("penetration".into(), JsVal::Num(pen)));
		fields.extend(["self", "retime", "stance", "grasp", "person", "ballistic", "spin"].iter().map(|k| (k.to_string(), b(on(k)))));
		JsVal::object(fields)
	}
	fn fix_keys(&self) -> Vec<String> {
		["reach", "slide", "clear", "penetration", "self", "retime", "stance", "grasp", "person", "ballistic", "spin"].iter().map(|s| s.to_string()).collect()
	}
	fn apply_fixes(&self, _: &Out, _: &JsVal, _: &dyn Engine, _: bool, _: bool) -> Res<JsVal> {
		unreachable!()
	}
	fn fit_weight(&self, spec: &JsVal, c: &Chans, k: &str) -> f64 {
		let mut w: f64 = 0.0;
		for fit in spec.get("fits").arr().unwrap_or(&[]) {
			let anchor = super::overlap::prop_key(fit.get("anchor"));
			let a = spec.get("anchors").get(&anchor);
			let on = c.or(&format!("w_{anchor}_{}", super::overlap::prop_key(fit.get("side"))), 0.0);
			if fit.get("side").str() == Some(k) || (a.get("kind").str() == Some("prop") && spec.get("props").get(&super::overlap::prop_key(a.get("prop"))).get("hand").str() == Some(k)) {
				w = jm::max(w, on);
			}
		}
		jm::min(1.0, w)
	}
	fn hold_hook(&self, _: &Out) -> Option<Rc<dyn HoldHook>> {
		None
	}
	fn sag_of(&self, _: &Out, _: &str, _: f64, _: &State, _: V3, _: f64) -> Res<Option<V3>> {
		Ok(None)
	}
	fn fields(&self, name: &str) -> Vec<String> {
		// schema/fields.js
		let list: &[&str] = match name {
			"SPEC_FIELDS" => &["schema", "fps", "frames", "label", "keys", "anchors", "props", "fits", "objects", "generators", "checks", "fix", "use", "channels", "detourRadius", "search", "goals", "flow", "idle", "fill", "look", "auto"],
			"KEY_FIELDS" => &["f", "set", "step", "src"],
			"CHECK_FIELDS" => &["contacts", "orient", "below", "clearance", "appear", "supports", "allow", "limits", "mouthPoints"],
			"PROP_FIELDS" => &["hand", "origin", "points"],
			"FIT_FIELDS" => &["side", "anchor", "effector", "offset", "orient"],
			"WALK_FIELDS" => &["type", "f0", "steps", "step", "period", "swing", "halfWidth", "lift", "heading", "turnDistance", "pelvisHigh", "pelvisLow", "firstStep", "armSwing", "vary"],
			"GOAL_FIELDS" => &["name", "near", "above", "moved", "still", "speed", "tol", "by", "at", "mode", "after", "before"],
			_ => unreachable!(),
		};
		list.iter().map(|s| s.to_string()).collect()
	}
	fn fields_of(&self, _: &str, _: &str) -> Option<Vec<String>> {
		None
	}
	fn table_keys(&self, _: &str) -> Vec<String> {
		unreachable!()
	}
	fn check_ref(&self, _: &JsVal, _: &mut dyn FnMut(String), _: Option<&Skeleton>, _: &JsVal, _: &str, _: &str) -> bool {
		unreachable!()
	}
	fn goal_kind_names(&self) -> Vec<String> {
		unreachable!()
	}
	fn one_ref(&self, _: &str) -> bool {
		unreachable!()
	}
	fn goal_kinds(&self, _: &JsVal) -> Vec<String> {
		unreachable!()
	}
	fn goal_name(&self, _: &JsVal, _: usize) -> String {
		unreachable!()
	}
	fn qa_limit_names(&self) -> Vec<String> {
		Vec::new()
	}
}

pub fn install() {
	seam::install(Rc::new(Bare));
}
