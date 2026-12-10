//! Where the compiler meets the motion3 modules outside src/motion3/compiler (body, shapes, sockets, object poses,
//! carries, free motion, fixes, object keys, load, schema fields, refs, QA goals and limits). The JS imports them by
//! name; here each is a method of `Env`, which the module that joins the v3 port installs once per thread (`install`)
//! with the ported functions. The signatures carry the JS's own arguments: scene and spec data as JS values, poses as
//! the compiler's types. Nothing here decides anything: it only names what the compiler calls.
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use super::channels::Baked;
use super::compile::{Engine, Out, Solved};
use super::hold::Held;
use super::math::{M3, V3};
use super::pose::{Chans, Diag, Res};
use super::skeleton::{Skeleton, State};
use crate::js::JsVal;

/// body.js wristBody(sk): the collision body the hands keep out of ({ body, skip }), opaque to the compiler.
pub type WristBody = Rc<dyn Any>;
/// body.js bodyFor(sk): a rig's collision body, opaque to the compiler.
pub type BodyModel = Rc<dyn Any>;
/// out.timeMap (fix/retime.js): the retime's frame map, opaque to the compiler; compared by identity.
pub type TimeMap = Rc<dyn Any>;

/// What an object pose is read on (object-pose.js objectPoseAt's `now`): the pose being solved, its diag and channels.
pub struct Now<'a> {
	pub s: &'a State,
	pub diag: Option<&'a Diag>,
	pub c: Option<&'a Chans>,
}

/// object-keys.js holdHook(ctx, out, plainSolve, solve): a held object's keys lead the hand.
pub trait HoldHook {
	/// lead(side, f, s, c): what the keys ask of hand `k` at frame f on pose s, or None.
	fn lead(&self, out: &Out, k: &str, f: f64, s: &State, c: &Chans) -> Res<Option<Held>>;
	/// attaching(id): the keyed offset of carry `id` is being taken (its grab frame solved without the keys).
	fn attaching(&self, id: &str) -> bool;
	/// span(key) -> [grab, release] of keyed carry `key`.
	fn span(&self, out: &Out, key: &str) -> Res<(f64, f64)>;
	/// firstKey(key): the frame of carry `key`'s first key.
	fn first_key(&self, out: &Out, key: &str) -> Res<f64>;
	/// plainFrame(g): frame g solved without the object keys.
	fn plain_frame(&self, out: &Out, g: f64) -> Res<Option<Rc<Solved>>>;
	/// The hook itself, for the readers of its other members (entry, attachAt, grips, curveIn): None when it has none.
	fn as_any(&self) -> Option<&dyn std::any::Any> {
		None
	}
}

/// The functions of the neighbouring motion3 modules the compiler calls, by the JS module that has them.
pub trait Env {
	// body.js
	fn wrist_body(&self, sk: &Skeleton) -> Option<WristBody>;
	/// bodyDistance(wb.body, s, p, wb.skip).d
	fn body_distance(&self, wb: &WristBody, s: &State, p: V3) -> f64;
	/// keepOut(wb.body, sk, s, p, clear, wb.skip): None where the point stays (the JS answers the same array).
	fn keep_out(&self, wb: &WristBody, sk: &Skeleton, s: &State, p: V3, clear: f64) -> Option<V3>;
	/// HAND_CLEAR, m.
	fn hand_clear(&self) -> f64;
	fn forget_centres(&self, s: &State);
	fn body_for(&self, sk: &Skeleton) -> Option<BodyModel>;
	fn segment_depth(&self, body: &BodyModel, sk: &Skeleton, s: &State, bone: usize, a: V3, b: V3) -> f64;
	// shapes.js
	fn capsule_depth(&self, entry: &JsVal, a: V3, b: V3, r: f64) -> f64;
	/// shapeOf(obj).kind
	fn shape_kind(&self, obj: &JsVal) -> String;
	// object-pose.js
	fn parts_of(&self, scene: &JsVal, id: &str) -> Vec<String>;
	/// objectPoseAt(out, id, f, now) (undefined: JsVal::Undef).
	fn object_pose_at(&self, out: &Out, id: &str, f: f64, now: Option<&Now>) -> Res<JsVal>;
	/// handOf(out, id, f): the side ("l" | "r") that holds object `id` at frame f.
	fn hand_of(&self, out: &Out, id: &str, f: f64) -> Res<Option<String>>;
	fn resting_at(&self, out: &Out, id: &str, f: f64) -> Res<JsVal>;
	/// spanOf(out, o) -> [grab, release].
	fn span_of(&self, out: &Out, o: &JsVal) -> (f64, f64);
	/// frameAt(out, f): frame f solved.
	fn frame_at(&self, out: &Out, f: f64) -> Res<Option<Rc<Solved>>>;
	// seat.js
	fn seats_in_hand(&self, spec: &JsVal, o: &JsVal, scene: &JsVal, id: &str) -> bool;
	// qa/geometry.js
	/// sdBox(p, { pos, R, half })
	fn sd_box(&self, p: V3, pos: V3, r: &M3, half: V3) -> f64;
	// sockets.js
	fn socket_palm(&self, side: &str, w: &JsVal, grasp: &str, fwd: V3, yaw: &JsVal) -> M3;
	fn sockets_of(&self, scene: &JsVal, id: &str) -> Vec<JsVal>;
	fn socket_named(&self, scene: &JsVal, id: &str, name: &JsVal) -> JsVal;
	fn socket_world(&self, sock: &JsVal, pose: &JsVal) -> JsVal;
	fn socket_distance(&self, w: &JsVal, near: V3) -> f64;
	/// faceFrom(boxes, p): the direction the palm comes from against the face nearest p.
	fn face_from(&self, boxes: &[JsVal], p: V3) -> JsVal;
	/// rimPoint(w, q) -> { p, axis }
	fn rim_point(&self, w: &JsVal, q: V3) -> (V3, V3);
	/// supportFace(half, across, out) -> { axis, sign, at, ... }
	fn support_face(&self, half: V3, across: V3, out: V3) -> JsVal;
	fn support_height(&self, low: f64, press: f64, gap: f64) -> f64;
	/// gapUnder(scene, ids, points, bodies) -> { gap, on }
	fn gap_under(&self, scene: &JsVal, ids: &[String], points: &JsVal, bodies: &JsVal) -> (f64, Option<String>);
	fn bottom_points(&self, pose: &JsVal, half: V3) -> JsVal;
	/// [SUPPORT_CLEAR, SUPPORT_SLIDE, SUPPORT_LEAD]
	fn support_consts(&self) -> (f64, f64, f64);
	// scene.js
	/// groupsOf(scene)[id]
	fn group_of(&self, scene: &JsVal, id: &str) -> JsVal;
	// people.js
	fn person_joint(&self, scene: &JsVal, person: &JsVal, bone: &JsVal, f: f64) -> Option<V3>;
	fn people_list(&self, scene: &JsVal) -> String;
	// carried.js
	fn is_carried(&self, o: &JsVal) -> bool;
	fn is_follow(&self, o: &JsVal) -> bool;
	fn is_switch(&self, o: &JsVal) -> bool;
	fn moves_record(&self, o: &JsVal) -> bool;
	fn hinge_pose(&self, entry: &JsVal, o: &JsVal, baked: &Baked, f: f64) -> JsVal;
	fn compose(&self, a: &JsVal, b: &JsVal) -> JsVal;
	fn relative(&self, a: &JsVal, b: &JsVal) -> JsVal;
	// free-motion.js
	fn is_free(&self, o: &JsVal) -> bool;
	/// freeSwungAt({ spec, scene, timeMap }, id, f)
	fn free_swung_at(&self, spec: &JsVal, scene: &JsVal, time_map: Option<&TimeMap>, id: &str, f: f64) -> Res<JsVal>;
	// fix/index.js, fix/self.js
	fn fix_options(&self, fix: &JsVal) -> JsVal;
	fn fix_keys(&self) -> Vec<String>;
	/// applyFixes(out, fix, engine, { whole, repair }) -> out.fixed
	fn apply_fixes(&self, out: &Out, fix: &JsVal, engine: &dyn Engine, whole: bool, repair: bool) -> Res<JsVal>;
	fn fit_weight(&self, spec: &JsVal, c: &Chans, k: &str) -> f64;
	// object-keys.js
	fn hold_hook(&self, out: &Out) -> Option<Rc<dyn HoldHook>>;
	// load.js
	/// sagOf(ctx, k, f, s, target, w)
	fn sag_of(&self, out: &Out, k: &str, f: f64, s: &State, target: V3, w: f64) -> Res<Option<V3>>;
	// schema/fields.js
	/// A list of field names by its export name (SPEC_FIELDS, KEY_FIELDS, PROP_FIELDS, FIT_FIELDS, WALK_FIELDS,
	/// CHECK_FIELDS, GOAL_FIELDS, OBJECT_KEY_FIELDS, FALL_FIELDS, SPRING_FIELDS).
	fn fields(&self, name: &str) -> Vec<String>;
	/// A table's entry (ANCHOR_FIELDS[kind], OBJECT_FIELDS[kind], CHECK_ENTRY_FIELDS[name]); None where it has none.
	fn fields_of(&self, table: &str, key: &str) -> Option<Vec<String>>;
	/// Object.keys of a table.
	fn table_keys(&self, table: &str) -> Vec<String>;
	// refs.js
	/// checkRef(spec, err, { sk, scene }, at, ref)
	fn check_ref(&self, spec: &JsVal, err: &mut dyn FnMut(String), sk: Option<&Skeleton>, scene: &JsVal, at: &str, reference: &str) -> bool;
	// qa/goals.js
	fn goal_kind_names(&self) -> Vec<String>;
	fn one_ref(&self, kind: &str) -> bool;
	fn goal_kinds(&self, g: &JsVal) -> Vec<String>;
	fn goal_name(&self, g: &JsVal, i: usize) -> String;
	// qa/checks.js
	/// Object.keys(QA_LIMITS)
	fn qa_limit_names(&self) -> Vec<String>;
}

thread_local! {
	static ENV: RefCell<Option<Rc<dyn Env>>> = const { RefCell::new(None) };
}

/// Installs the neighbours for this thread's compiles.
pub fn install(env: Rc<dyn Env>) {
	ENV.with(|e| *e.borrow_mut() = Some(env));
}

/// The installed neighbours. A compile before the v3 port is joined is a build error, not a runtime state.
pub fn env() -> Rc<dyn Env> {
	ENV.with(|e| e.borrow().clone()).expect("motion3 compiler: the neighbouring v3 modules are not joined (seam::install)")
}
