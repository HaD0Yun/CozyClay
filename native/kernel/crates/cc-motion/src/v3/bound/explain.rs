//! qa/seam_b `Explain` for `Explained`: the explain context (qa/explain.rs Ctx) as the second half reads it (group
//! seam-qb). X.sk is the first half's skeleton, X.out the compile, X.fr a frame of the compile in the second half's
//! shape; the key table, X.cause and X.hand are the first half's.
use std::ops::Deref;

use super::Explained;
use crate::v3::compiler::compile::Out as CompileOut;
use crate::v3::qa::explain::{Driver, KeyRef as KeyA};
use crate::v3::qa::seam_b::*;

fn key(k: &KeyA) -> KeyRef {
	KeyRef { f: k.f, src: k.src.clone(), step: k.step, fill: k.fill }
}

impl<O: Deref<Target = CompileOut>> crate::v3::qa::seam_b::Explain for Explained<'_, O> {
	fn sk(&self) -> &dyn Sk {
		self.x.sk
	}
	fn out(&self) -> &dyn Out {
		self.c
	}
	fn spec(&self) -> &JsVal {
		&self.c.out.ctx.spec
	}
	fn fr(&self, f: i64) -> &Frame {
		&self.c.b_frames()[self.x.rel(f)]
	}
	fn rel(&self, f: i64) -> i64 {
		self.x.rel(f) as i64
	}
	fn keys(&self, ch: &str) -> Vec<KeyRef> {
		self.x.keys(ch).iter().map(key).collect()
	}
	fn bracket(&self, ch: &str, f: f64) -> (Option<KeyRef>, Option<KeyRef>) {
		let (a, b) = self.x.bracket(ch, f);
		(a.map(key), b.map(key))
	}
	fn cause(&self, ch: &str, f: i64) -> String {
		self.x.cause(ch, f)
	}
	fn hand(&self, k: &str, f: i64) -> HandDrive {
		let Driver { label, ch, anchor, fit } = self.x.hand(k, f);
		HandDrive { label, ch, anchor, fit }
	}
}

#[cfg(test)]
mod tests {
	use super::super::qb_out::tests::bare_out;
	use super::super::Compiled;
	use super::*;
	use crate::v3::qa::explain::Ctx;
	use crate::v3::qa::host::{self as qh, Frame as QaFrame, Hint as QaHint, Issue as QaIssue, LimbHit, Momentum, ObjBox, Pose as QaPose, Push, Skeleton};
	use cc_doc::Value;

	/// The first half's view of the compile, for the explain context X only (qa/host `Out` is bound by group seam-qa):
	/// the frames, keys, skeleton, spec and scene X reads.
	struct FirstHalf<'a>(&'a Compiled);
	#[allow(unused_variables)]
	impl qh::Out for FirstHalf<'_> {
		fn frames(&self) -> &[QaFrame] {
			self.0.qa_frames()
		}
		fn f0(&self) -> i64 {
			self.0.out.f0 as i64
		}
		fn fps(&self) -> Option<f64> {
			unreachable!("fps")
		}
		fn frame_count(&self) -> i64 {
			unreachable!("frame_count")
		}
		fn sk(&self) -> &Skeleton {
			self.0.qa_sk()
		}
		fn spec(&self) -> &Value {
			self.0.spec_value()
		}
		fn scene(&self) -> &Value {
			self.0.scene_value()
		}
		fn objects_at(&self, i: usize) -> Vec<(String, ObjBox)> {
			unreachable!("objects_at")
		}
		fn time_map(&self, t: f64) -> f64 {
			unreachable!("time_map")
		}
		fn hold_entry(&self, id: &str) -> Option<Value> {
			unreachable!("hold_entry")
		}
		fn baked(&self, ch: &str) -> Option<&[Value]> {
			unreachable!("baked")
		}
		fn keys(&self) -> &[Value] {
			self.0.keys_value()
		}
		fn flight_runs(&self) -> Vec<(i64, i64)> {
			unreachable!("flight_runs")
		}
		fn flight_pop(&self, key: &str) -> Option<QaIssue> {
			unreachable!("flight_pop")
		}
		fn fixed(&self) -> &Value {
			unreachable!("fixed")
		}
		fn socket_rim(&self, name: &str) -> bool {
			unreachable!("socket_rim")
		}
		fn ref_point(&self, f: i64, r: &str) -> Option<V3> {
			unreachable!("ref_point")
		}
		fn ref_distance(&self, f: i64, a: &str, b: &str) -> Option<f64> {
			unreachable!("ref_distance")
		}
		fn opening_of(&self, boxes: &[Value]) -> V3 {
			unreachable!("opening_of")
		}
		fn parts_of(&self, scene: &Value, id: &str) -> Vec<String> {
			unreachable!("parts_of")
		}
		fn object_boxes_at(&self, id: &str, f: i64) -> Option<Vec<ObjBox>> {
			unreachable!("object_boxes_at")
		}
		fn hand_of(&self, id: &str, f: i64) -> Option<String> {
			unreachable!("hand_of")
		}
		fn mover_of(&self, id: &str) -> String {
			unreachable!("mover_of")
		}
		fn span_of(&self, o: &Value) -> (f64, f64) {
			unreachable!("span_of")
		}
		fn object_pose_at(&self, part: &str, f: i64) -> Value {
			unreachable!("object_pose_at")
		}
		fn shape_kind(&self, o: &Value) -> String {
			unreachable!("shape_kind")
		}
		fn normal_at(&self, e: &Value, p: V3) -> V3 {
			unreachable!("normal_at")
		}
		fn closest_point(&self, e: &Value, p: V3) -> V3 {
			unreachable!("closest_point")
		}
		fn capsule_depth(&self, e: &Value, a: V3, b: V3, r: f64) -> f64 {
			unreachable!("capsule_depth")
		}
		fn signed_distance(&self, e: &Value, p: V3) -> f64 {
			unreachable!("signed_distance")
		}
		fn gap_under(&self, ids: &[String], points: &[V3], f: i64) -> f64 {
			unreachable!("gap_under")
		}
		fn bottom_points(&self, e: &Value, half: V3) -> Vec<V3> {
			unreachable!("bottom_points")
		}
		fn seats_in_hand(&self, spec: &Value, o: &Value, id: &str) -> bool {
			unreachable!("seats_in_hand")
		}
		fn is_carried(&self, o: &Value) -> bool {
			unreachable!("is_carried")
		}
		fn is_follow(&self, o: &Value) -> bool {
			unreachable!("is_follow")
		}
		fn moves_record(&self, o: &Value) -> bool {
			unreachable!("moves_record")
		}
		fn keyed_entries(&self, spec: &Value) -> Vec<(String, Value)> {
			unreachable!("keyed_entries")
		}
		fn resolve_anchor(&self, name: &str, s: &QaPose, diag: &Value, c: &Value) -> Result<V3, String> {
			unreachable!("resolve_anchor")
		}
		fn object_frame(&self, a: &Value, name: &str, fr: &QaFrame, k: &str) -> M3 {
			unreachable!("object_frame")
		}
		fn solve_frame(&self, channels: &Value, f: i64) -> QaPose {
			unreachable!("solve_frame")
		}
		fn channels_at(&self, f: i64) -> Value {
			unreachable!("channels_at")
		}
		fn tilt_frame(&self, yaw: f64, pitch: f64, roll: f64) -> Option<M3> {
			unreachable!("tilt_frame")
		}
		fn wrist(&self, s: &mut QaPose, side: &str, twist: f64, flex: f64) {
			unreachable!("wrist")
		}
		fn walk_spans(&self, keys: &[Value]) -> Vec<(f64, f64)> {
			unreachable!("walk_spans")
		}
		fn limb_depth(&self, s: &QaPose, b: usize) -> LimbHit {
			unreachable!("limb_depth")
		}
		fn body_normal(&self, s: &QaPose, p: V3, bone: usize) -> Option<V3> {
			unreachable!("body_normal")
		}
		fn pop_checks(&self, limits: &Value, push: &mut Push) {
			unreachable!("pop_checks")
		}
		fn float_checks(&self, checks: &Value) -> Vec<QaIssue> {
			unreachable!("float_checks")
		}
		fn air_runs(&self, supports: &Value) -> Vec<(usize, usize)> {
			unreachable!("air_runs")
		}
		fn missing_fall(&self, a: i64, b: i64) -> f64 {
			unreachable!("missing_fall")
		}
		fn float_limit(&self) -> f64 {
			unreachable!("float_limit")
		}
		fn active(&self, f: usize, when: &Value) -> bool {
			unreachable!("active")
		}
		fn contact_gap(&self, f: usize, k: &Value) -> Option<f64> {
			unreachable!("contact_gap")
		}
		fn momentum_of(&self, f: usize, fps: f64) -> Option<Momentum> {
			unreachable!("momentum_of")
		}
		fn person_capsules(&self, person: &Value, f: i64) -> Vec<(String, V3, V3, f64)> {
			unreachable!("person_capsules")
		}
		fn knee_why(&self, prefix: &str, fold: &Value) -> String {
			unreachable!("knee_why")
		}
		fn knee_fold_hint(&self, x: &Ctx, k: &str, f: i64, why: &str, foot: &Value) -> Option<QaHint> {
			unreachable!("knee_fold_hint")
		}
		fn self_note(&self, x: &Ctx, g: &Value, part: Option<&str>) -> String {
			unreachable!("self_note")
		}
		fn sibling_hint(&self, kind: &str, x: &Ctx, g: &Value) -> Option<Option<QaHint>> {
			unreachable!("sibling_hint")
		}
		fn attach_patches(&self, groups: Vec<Value>, fixes: Vec<Option<Value>>, x: &Ctx, user_spec: Option<&Value>) -> Vec<Value> {
			unreachable!("attach_patches")
		}
	}

	#[test]
	fn the_explain_context_reads_as_the_second_half_explain() {
		let spec = r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":12,"fits":[{"anchor":"cup","side":"r"}]}"#;
		let mut out = bare_out(spec, 2, 6);
		// two keys of yaw (frames 2 and 6) and a fill key of root at 4
		*out.keys.get_mut() = std::rc::Rc::new(
			[r#"{"f":2,"set":{"yaw":0}}"#, r#"{"f":6,"set":{"yaw":10},"src":"gen"}"#, r#"{"f":4,"set":{"root":[0,1,0]},"src":"fill","fill":true}"#]
				.iter()
				.map(|t| crate::v3::compiler::channels::Key::from_js(&crate::js::parse(t).unwrap()))
				.collect(),
		);
		let c = Compiled::new(out);
		let spec_v = c.spec_value().clone();
		let first = FirstHalf(&c);
		let ctx = Ctx::new(c.qa_sk(), &first, &spec_v);
		let x = Explained { x: &ctx, c: &c };
		let e: &dyn Explain = &x;
		assert_eq!(e.sk().index("Head"), c.sk().idx("Head"));
		assert_eq!(e.spec().get("frames").num(), Some(12.0));
		assert_eq!(e.out().f0(), 2);
		assert_eq!(e.rel(0), 0);
		assert_eq!(e.rel(5), 3);
		assert_eq!(e.rel(99), 5);
		assert_eq!(e.fr(5).c.get("yaw").num(), Some(5.0));
		assert_eq!(e.keys("yaw").iter().map(|k| k.f).collect::<Vec<_>>(), vec![2.0, 6.0]);
		let (a, b) = e.bracket("yaw", 3.0);
		assert_eq!((a.map(|k| k.f), b.map(|k| k.src)), (Some(2.0), Some("gen".to_string())));
		// a key within 2 frames names it, else the two around f
		assert_eq!(e.cause("yaw", 4), "keys f2 yaw");
		assert_eq!(e.cause("yaw", 7), "gen f6 yaw");
		assert_eq!(e.cause("yaw", 9), "yaw held since gen f6");
		assert!(e.cause("root", 4).starts_with("fill f4 root (a MotionBricks fill key"));
		assert_eq!(e.cause("pitch", 4), "pitch (not keyed)");
		let h = e.hand("r", 3);
		assert_eq!((h.ch.as_str(), h.anchor, h.fit), ("aswing_r", None, None));
	}
}
