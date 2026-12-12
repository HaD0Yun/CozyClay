//! qa/seam_b `Out` for `Compiled`: the second half of qa over the compile result and the modules it calls (group
//! seam-qb). Each method is a read of the compile result or a call of the port that holds the JS function it names;
//! values cross between the two value types with `conv::value_of` / `conv::js_of`.
//!
//! The skeleton a method takes (`sk: &dyn Sk`) is out.ctx.sk wherever the JS calls these: the methods read the
//! compile's own skeleton in the shape the called port takes (`Compiled::sk`, `Compiled::qa_sk`).
#![allow(unused_variables)]
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::ops::Deref;

use cc_doc::Value;

use super::conv::{b_frame, js_of, value_of};
use super::Compiled;
use crate::js::JsVal;
use crate::v3::compiler::channels::channels_at;
use crate::v3::compiler::compile::{entries as js_entries, m3_of as js_m3, solve_frame, v3_of as js_v3, Out as CompileOut};
use crate::v3::compiler::hold::Pose3;
use crate::v3::compiler::limbs::PalmAxes;
use crate::v3::compiler::pose::{Ch, Chans, Diag, PropPoints, Res};
use crate::v3::compiler::skeleton::State;
use crate::v3::compiler::{anchors, arm_orient, limbs, pose as cpose};
use crate::v3::edit_lanes::Body;
use crate::v3::fix::take::SelfKey;
use crate::v3::qa::host as qh;
use crate::v3::qa::seam_b::*;
use crate::v3::qa::{arm_checks, ballistic, checks, com, explain, finger_checks, flight_checks, floor, geometry, goals, grasp_checks, ground, held_drift, hints_contact};
use crate::v3::{bones, carried, json_patch, load, object_keys, object_pose, scene, seat, shapes, sockets};

/// What the second half reads of a compile that `Compiled`'s own views do not hold: out.baked and out.fixed as JS values
/// (read once, as the other views are), the frames frameAt solved outside the window (the JS's cache on out), and what
/// the fixes leave on the JS's out for QA (out.selfKeys, out.flightMoved: kept here by `Compiled::keep_fix_marks`).
pub struct QbCells {
	baked: OnceCell<JsVal>,
	fixed: OnceCell<JsVal>,
	solved: RefCell<HashMap<i64, Box<Frame>>>,
	self_keys: JsVal,
	flight_moved: Vec<(String, Vec<(i64, V3)>)>,
}

impl Default for QbCells {
	fn default() -> QbCells {
		QbCells { baked: OnceCell::new(), fixed: OnceCell::new(), solved: RefCell::new(HashMap::new()), self_keys: JsVal::Undef, flight_moved: Vec::new() }
	}
}

impl<O: Deref<Target = CompileOut>> Compiled<O> {
	/// What the fix take (fix/take.rs Out) leaves on the JS's out for QA: out.selfKeys ({ j, k, t, d0, d1? } per keyed
	/// free hand) and out.flightMoved ({ <channel>: Map<f, [x, y, z]> }).
	pub fn keep_fix_marks(&mut self, self_keys: Option<&[SelfKey]>, flight_moved: Option<&[(String, Vec<(i64, V3)>)]>) {
		self.qb.self_keys = match self_keys {
			None => JsVal::Undef,
			Some(keys) => JsVal::array(
				keys.iter()
					.map(|k| {
						let mut o = vec![("j".to_string(), JsVal::Num(k.j as f64)), ("k".into(), JsVal::Str(k.k.clone())), ("t".into(), JsVal::from_v3(k.t)), ("d0".into(), JsVal::Num(k.d0))];
						if let Some(d1) = k.d1 {
							o.push(("d1".into(), JsVal::Num(d1)));
						}
						JsVal::object(o)
					})
					.collect(),
			),
		};
		self.qb.flight_moved = flight_moved.map(|m| m.to_vec()).unwrap_or_default();
	}

	/// A JS value of this compile as JSON data: the spec and the scene from their views, anything else converted.
	fn val<'a>(&'a self, v: &'a JsVal) -> Cow<'a, Value> {
		if std::ptr::eq(v, &self.out.ctx.spec) {
			Cow::Borrowed(self.spec_value())
		} else if std::ptr::eq(v, &self.out.ctx.scene) {
			Cow::Borrowed(self.scene_value())
		} else {
			Cow::Owned(value_of(v))
		}
	}

	/// The rig as bones.js resolveBone reads it: { index, names }.
	fn rig_value(&self) -> Value {
		let sk = self.sk();
		let mut index: Vec<(&String, &usize)> = sk.index.iter().collect();
		index.sort_by_key(|(_, i)| **i);
		Value::Obj(vec![
			("index".into(), Value::Obj(index.into_iter().map(|(k, i)| (k.clone(), Value::Num(*i as f64))).collect())),
			("names".into(), Value::Arr(sk.names.iter().map(|n| Value::Str(n.clone())).collect())),
		])
	}

	/// The first half's explain context over this compile, for a hint function of the first half a second-half hint
	/// calls (explain.js passes the one X; here it is made again from the same compile and spec).
	fn first_half_hint<R>(&self, x: &dyn Explain, run: impl FnOnce(&explain::Ctx) -> R) -> R {
		let spec = value_of(x.spec());
		let ctx = explain::Ctx::new(self.qa_sk(), self, &spec);
		run(&ctx)
	}
}

/// A JS throw where the trait answers a plain value: the error goes up as the JS exception would.
fn throw<T>(r: Res<T>) -> T {
	r.unwrap_or_else(|e| panic!("{e}"))
}

fn state(s: &Pose) -> State {
	State { p: s.p.clone(), r: s.r.clone() }
}
fn qa_pose(s: &Pose) -> qh::Pose {
	qh::Pose { p: s.p.clone(), r: s.r.clone() }
}
fn pose_js(p: &Pose3) -> JsVal {
	JsVal::object(vec![("pos".into(), JsVal::from_v3(p.pos)), ("R".into(), from_mat(p.r))])
}
fn pose3(v: &JsVal) -> Pose3 {
	Pose3 { pos: js_v3(v.get("pos")).unwrap_or([f64::NAN; 3]), r: js_m3(v.get("R")).unwrap_or([[f64::NAN; 3]; 3]) }
}
/// A frame's channels { ch: value } as the compiler holds them.
fn chans(c: &JsVal) -> Chans {
	Chans(js_entries(c).into_iter().map(|(k, v)| (k, Ch::from_js(&v))).collect())
}
/// A frame's diag as the compiler holds it (the inverse of conv::diag_js).
fn diag_of(v: &JsVal) -> Diag {
	let nan = [f64::NAN; 3];
	let mut d = Diag::default();
	for (k, x) in js_entries(v) {
		match k.as_str() {
			"frame" => d.frame = x.num(),
			"props" => {
				for (name, pts) in js_entries(&x) {
					let axes = pts.get("axes");
					d.props.push((
						name,
						PropPoints {
							points: js_entries(&pts).into_iter().filter(|(p, _)| p != "origin" && p != "axes").map(|(p, q)| (p, js_v3(&q).unwrap_or(nan))).collect(),
							origin: js_v3(pts.get("origin")).unwrap_or(nan),
							axes: PalmAxes { d: js_v3(axes.get("d")).unwrap_or(nan), l: js_v3(axes.get("l")).unwrap_or(nan), n: js_v3(axes.get("n")).unwrap_or(nan) },
						},
					));
				}
			}
			_ => d.vals.push((k, x)),
		}
	}
	d
}
fn issue_b(i: qh::Issue) -> Issue {
	Issue { kind: i.kind, msg: i.msg, frame: i.frame, value: i.value, limit: i.limit, off: None }
}
fn issue_a(i: &Issue) -> qh::Issue {
	qh::Issue { kind: i.kind.clone(), msg: i.msg.clone(), frame: i.frame, value: i.value, limit: i.limit }
}
/// A first-half fix value ({ channel, f, delta } | { channel, f, value } | { path, delta } | { path, value }, hold?).
fn fix_of(v: &Value) -> Fix {
	let field = |k: &str| v.get(k).filter(|x| !x.is_null());
	Fix {
		channel: field("channel").and_then(Value::as_str).map(String::from),
		f: field("f").and_then(Value::as_f64),
		delta: field("delta").map(js_of),
		value: field("value").map(js_of),
		path: field("path").and_then(Value::as_str).map(String::from),
		hold: field("hold").is_some_and(qh::truthy),
		ops: None,
		candidates: Vec::new(),
	}
}
fn hint_b(h: qh::Hint) -> Hint {
	Hint { cause: h.cause, hint: h.hint, fix: h.fix.as_ref().map(fix_of) }
}
fn sole_b(s: geometry::Sole) -> Sole {
	Sole { heel: s.heel, ball: s.ball, tip: s.tip }
}
fn cap(c: geometry::Capsule) -> Cap {
	Cap { part: c.0, a: c.1, b: c.2, r: c.3 }
}
fn limits(l: &arm_orient::Limits) -> Vec<(String, f64, f64)> {
	// arm-orient.js writes them { twist, flex, dev }
	["twist", "flex", "dev"].iter().map(|k| (k.to_string(), l.of(k)[0], l.of(k)[1])).collect()
}
/// object-keys.js curveIn's { t, p, q, m, w, rots } as the port holds it.
fn curve_of_js(v: &JsVal) -> object_keys::Curve {
	let vs = |k: &str| items(v.get(k)).iter().map(v3_of).collect::<Vec<V3>>();
	let qs = |k: &str| items(v.get(k)).iter().map(|x| x.q4().unwrap_or([f64::NAN; 4])).collect::<Vec<[f64; 4]>>();
	object_keys::Curve { t: items(v.get("t")).iter().map(|x| x.num().unwrap_or(f64::NAN)).collect(), p: vs("p"), q: qs("q"), m: vs("m"), w: vs("w"), rots: qs("rots") }
}
fn goal_list(goals: &JsVal) -> Vec<Value> {
	items(goals).iter().map(value_of).collect()
}
/// object-keys.js curveIn's answer as the JS object: { t, p, q, m, w, rots }.
fn js_of_curve(c: &object_keys::Curve) -> JsVal {
	let nums = |v: &[f64]| JsVal::array(v.iter().map(|x| JsVal::Num(*x)).collect());
	let rows = |v: &[[f64; 3]]| JsVal::array(v.iter().map(|x| nums(x)).collect());
	let quats = |v: &[[f64; 4]]| JsVal::array(v.iter().map(|x| nums(x)).collect());
	JsVal::object(vec![("t".into(), nums(&c.t)), ("p".into(), rows(&c.p)), ("q".into(), quats(&c.q)), ("m".into(), rows(&c.m)), ("w".into(), rows(&c.w)), ("rots".into(), quats(&c.rots))])
}

impl<O: Deref<Target = CompileOut>> crate::v3::qa::seam_b::Out for Compiled<O> {
	fn frames(&self) -> &[Frame] {
		self.b_frames()
	}
	fn f0(&self) -> i64 {
		self.out.f0 as i64
	}
	fn fps(&self) -> Option<f64> {
		Some(self.out.fps)
	}
	fn sk(&self) -> &dyn Sk {
		self.qa_sk()
	}
	fn spec(&self) -> &JsVal {
		&self.out.ctx.spec
	}
	fn scene(&self) -> &JsVal {
		&self.out.ctx.scene
	}
	fn baked(&self) -> &JsVal {
		self.qb.baked.get_or_init(|| JsVal::object(self.out.baked.borrow().iter().map(|(k, v)| (k.clone(), JsVal::array(v.iter().map(Ch::to_js).collect()))).collect()))
	}
	fn fixed(&self) -> &JsVal {
		self.qb.fixed.get_or_init(|| self.out.fixed.borrow().clone())
	}
	fn self_keys(&self) -> &JsVal {
		&self.qb.self_keys
	}
	fn flight_moved(&self, ch: &str, f: i64) -> Option<V3> {
		self.qb.flight_moved.iter().find(|(c, _)| c == ch)?.1.iter().find(|(g, _)| *g == f).map(|(_, v)| *v)
	}
	fn objects_at(&self, i: i64) -> JsVal {
		throw(self.out.obstacles_at(i as f64)).map_or(JsVal::Undef, |v| (*v).clone())
	}
	fn ctx_objects_at(&self, f: i64) -> JsVal {
		throw(self.out.objects_at(f as f64)).map_or(JsVal::Undef, |v| (*v).clone())
	}
	fn ctx_object_pose(&self, id: &str, f: i64) -> Option<JsVal> {
		Some(throw(self.out.object_pose(id, f as f64, None))).filter(|v| !v.is_nullish())
	}
	fn swivel(&self, k: &str, f: i64) -> Option<f64> {
		let slot = if k == "l" { 0 } else { 1 };
		self.out.ctx.swivel.borrow()[slot].get(&(f as f64 + 0.0).to_bits()).copied()
	}
	fn hold_entry(&self, id: &str) -> Option<JsVal> {
		super::hold::with_held(&self.out, |h| js_of(&throw(h.entry(id).map(|e| (*e).clone()))))
	}
	fn hold_grips(&self) -> Vec<JsVal> {
		let rows = super::hold::with_held(&self.out, |h| throw(h.grips())).unwrap_or_default();
		rows.iter()
			.map(|g| JsVal::object(vec![("hand".into(), JsVal::Str(g.hand.clone())), ("id".into(), JsVal::Str(g.id.clone())), ("name".into(), JsVal::Str(g.name.clone())), ("cost".into(), JsVal::Num(g.cost)), ("today".into(), JsVal::Num(g.today))]))
			.collect()
	}
	fn socket_owner(&self, name: &str) -> Option<String> {
		self.out.ctx.sockets.borrow().get(name)?.as_ref()?.get("owner").str().map(String::from)
	}

	fn solve_frame(&self, c: &JsVal, f: i64) -> Frame {
		b_frame(&throw(solve_frame(&self.out, &chans(c), f as f64, true)))
	}
	fn channels_at(&self, f: i64) -> JsVal {
		channels_at(&self.out.baked.borrow(), usize::try_from(f).unwrap_or(usize::MAX)).to_js()
	}
	fn resolve_anchor(&self, name: &str, s: &Pose, diag: &JsVal, c: &JsVal) -> Option<V3> {
		Some(throw(anchors::resolve_anchor(&self.out, name, &state(s), &diag_of(diag), &chans(c), None)))
	}
	fn tilt_frame(&self, yaw: f64, pitch: f64, roll: f64) -> Option<M3> {
		cpose::tilt_frame(yaw, pitch, roll).map(|t| t.r)
	}
	fn carried(&self, sk: &dyn Sk, s: &Pose, j: usize, v: V3) -> V3 {
		limbs::carried(self.sk(), &state(s), j, v)
	}
	fn reach_at(&self, a: f64, b: f64, fold: f64) -> f64 {
		limbs::reach_at(a, b, fold)
	}
	fn elbow_fold(&self) -> f64 {
		limbs::ELBOW_FOLD
	}
	fn elbow_stop(&self) -> f64 {
		limbs::ELBOW_STOP
	}
	fn knee_fold(&self) -> f64 {
		limbs::KNEE_FOLD
	}
	fn knee_stop(&self) -> f64 {
		limbs::KNEE_STOP
	}
	fn palm_axes_l(&self, sk: &dyn Sk, s: &Pose, side: &str) -> V3 {
		limbs::palm_axes(self.sk(), &state(s), side).l
	}
	fn wrist_limits(&self) -> Vec<(String, f64, f64)> {
		limits(&arm_orient::WRIST_LIMITS)
	}
	fn wrist_comfort(&self) -> Vec<(String, f64, f64)> {
		limits(&arm_orient::WRIST_COMFORT)
	}
	fn forearm_share(&self) -> f64 {
		arm_orient::FOREARM_SHARE
	}
	fn wrist_need(&self, neutral: M3, r: M3, ax_t: V3, l: V3) -> WristNeed {
		let n = arm_orient::wrist_need(&neutral, &r, ax_t, l);
		WristNeed { flex: n.flex, dev: n.dev, twist: n.twist }
	}

	fn qa_limits(&self) -> JsVal {
		JsVal::object(checks::QA_LIMITS.iter().map(|(k, v)| (k.to_string(), JsVal::Num(*v))).collect())
	}
	fn allowance(&self, allow: &JsVal, part: &str, obj: &str) -> Option<f64> {
		checks::allowance(&value_of(allow), part, obj)
	}
	fn knee_front(&self, sk: &dyn Sk, s: &Pose, side: &str, toward: V3) -> Option<V3> {
		checks::knee_front(self.qa_sk(), &qa_pose(s), side, toward)
	}
	fn capsules(&self) -> Vec<Cap> {
		geometry::capsules().into_iter().map(cap).collect()
	}
	fn capsules_for(&self, sk: &dyn Sk) -> Vec<Cap> {
		geometry::capsules_for(self.qa_sk()).into_iter().map(cap).collect()
	}
	fn seg_points(&self, a: V3, b: V3) -> Vec<V3> {
		geometry::seg_points(a, b, 9)
	}
	fn sd_box(&self, p: V3, b: &JsVal) -> f64 {
		geometry::sd_box(p, &qh::ObjBox::of(&value_of(b)))
	}
	fn box_normal(&self, p: V3, b: &JsVal) -> V3 {
		geometry::box_normal(p, &qh::ObjBox::of(&value_of(b)))
	}
	fn seg_dist(&self, p1: V3, q1: V3, p2: V3, q2: V3) -> f64 {
		geometry::seg_dist(p1, q1, p2, q2)
	}
	fn sole_points(&self, sk: &dyn Sk, s: &Pose, side: &str) -> Sole {
		sole_b(geometry::sole_points(self.qa_sk(), &qa_pose(s), side))
	}
	fn ankle_y(&self, sk: &dyn Sk) -> f64 {
		geometry::ankle_y(self.qa_sk())
	}
	fn visit_skin(&self, sk: &dyn Sk, s: &Pose, visit: &mut dyn FnMut(&str, f64, f64, f64, f64) -> bool, keep: Option<&dyn Fn(&str) -> bool>) -> bool {
		floor::visit_skin(self.qa_sk(), &qa_pose(s), visit, keep)
	}
	fn ground_sole(&self, i: i64, side: &str) -> Sole {
		sole_b(ground::ground_sole(self, i as usize, side).sole)
	}
	fn ground_y(&self, i: i64, p: V3) -> f64 {
		ground::ground_y(self, i as usize, p)
	}
	fn balance_at(&self, i: i64) -> Balance {
		match com::balance_at(self, i as usize) {
			Some(b) => Balance::Margin(b.margin),
			None => Balance::Air,
		}
	}
	/// grasp-checks.js clearanceAt: sockets.js gapUnder over the parts' bottom faces and ctx.objectsAt(f).
	fn clearance_at(&self, id: &str, f: i64) -> (f64, Option<String>) {
		let entries = grasp_checks::entries_at(self, id, f);
		let scene = self.scene_value();
		let mut own = BTreeSet::from([id.to_string()]);
		own.extend(object_pose::parts_of(scene, id));
		let pts: Vec<V3> = entries
			.iter()
			.flat_map(|e| {
				let b = Body::from_value(e);
				sockets::bottom_points(b.pos, &b.r, b.half)
			})
			.collect();
		let bodies: Vec<(String, Body)> = js_entries(&Out::ctx_objects_at(self, f)).into_iter().map(|(k, b)| (k, Body::from_value(&value_of(&b)))).collect();
		sockets::gap_under(&self.ports, scene, &own, &pts, &bodies)
	}
	fn goal_kinds(&self, g: &JsVal) -> Vec<String> {
		goals::goal_kinds(&value_of(g)).into_iter().map(String::from).collect()
	}
	fn goal_name(&self, g: &JsVal, i: usize) -> String {
		goals::goal_name(&value_of(g), i)
	}
	fn goal_need(&self, g: &JsVal, kind: &str) -> String {
		goals::goal_need(&value_of(g), kind).map_or("undefined".into(), ns)
	}
	fn goal_window(&self, goals: &JsVal, i: usize) -> JsVal {
		match goals::goal_window(self, &goal_list(goals), i) {
			goals::Window::Span(a, b) => obj(vec![("a", num(a as f64)), ("b", num(b as f64))]),
			goals::Window::Wait(w) => obj(vec![("wait", JsVal::Str(w))]),
			goals::Window::Skip => obj(vec![("skip", JsVal::Bool(true))]),
		}
	}
	fn moved_home(&self, g: &JsVal, from: &JsVal) -> Option<V3> {
		goals::moved_home(self, &value_of(g), from.num().map(|f| f as i64))
	}
	fn moved_ref(&self, r: &str) -> String {
		goals::moved_ref(r)
	}
	fn near_refs(&self, g: &JsVal) -> (String, String) {
		goals::near_refs(self, self.scene_value(), &value_of(g)).0
	}
	fn ballistic_arc(&self, y: &[f64], a: i64, b: i64, g: f64) -> Option<Arc> {
		ballistic::ballistic_arc(y, a, b, g, ballistic::MAX_FIX).map(|r| Arc { from: r.from, to: r.to, delta: r.delta, worst: r.worst })
	}
	fn arc_frames(&self, arc: &Arc) -> Vec<i64> {
		// arcFrames reads the run's ends only
		ballistic::arc_frames(&ballistic::Arc { from: arc.from, to: arc.to, v0: f64::NAN, delta: arc.delta.clone(), worst: arc.worst })
	}
	fn arc_prescription(&self, y: &[f64], a: i64, b: i64, g: f64) -> Option<Presc> {
		ballistic::arc_prescription(y, a, b, g).map(|p| Presc { off: p.off, frames: p.frames as f64, apex: p.apex, height: p.height, fits: p.fits })
	}
	fn move_hint(&self, x: &dyn Explain, part: &str, f: i64, delta: V3, why: &str) -> Hint {
		hint_b(self.first_half_hint(x, |ctx| hints_contact::move_hint(ctx, part, f, delta, why)))
	}
	fn contact_collide(&self, x: &dyn Explain, g: &Group) -> Option<Hint> {
		let gv = value_of(&g.to_js());
		self.first_half_hint(x, |ctx| hints_contact::contact_hint("COLLIDE", ctx, &gv)).map(hint_b)
	}

	fn in_hand_at(&self, o: &JsVal, f: i64) -> bool {
		object_pose::in_hand_at(&self.val(o), f as f64)
	}
	fn parts_of(&self, scene: &JsVal, id: &str) -> Vec<String> {
		object_pose::parts_of(&self.val(scene), id)
	}
	fn resting_at(&self, id: &str, f: i64) -> Option<JsVal> {
		object_pose::resting_at(self, id, f as f64).as_ref().map(pose_js)
	}
	fn object_pose_at(&self, id: &str, f: i64) -> Option<JsVal> {
		throw(object_pose::object_pose_at(self, id, f as f64, None)).as_ref().map(pose_js)
	}
	fn object_boxes_at(&self, id: &str, f: i64) -> Option<Vec<JsVal>> {
		throw(object_pose::object_boxes_at(self, id, f as f64)).map(|boxes| {
			boxes.into_iter().map(|(p, b)| JsVal::object(vec![("id".into(), JsVal::Str(p)), ("pos".into(), JsVal::from_v3(b.pos)), ("R".into(), from_mat(b.r)), ("half".into(), JsVal::from_v3(b.half))])).collect()
		})
	}
	fn span_of(&self, o: &JsVal) -> (f64, f64) {
		object_pose::span_of(self, &self.val(o))
	}
	fn base_pose_at(&self, id: &str, f: i64) -> Option<JsVal> {
		throw(object_pose::base_pose_at(self, id, f as f64, None)).as_ref().map(pose_js)
	}
	/// object-pose.js frameAt: out.frames[f - f0], or frame f solved once on demand (kept on this compile's view).
	fn frame_at(&self, f: i64) -> &Frame {
		let i = f - self.out.f0 as i64;
		if i >= 0 && self.out.frames.borrow().get(i as usize).is_some_and(Option::is_some) {
			return &self.b_frames()[i as usize];
		}
		if !self.qb.solved.borrow().contains_key(&f) {
			let fr = b_frame(&throw(solve_frame(&self.out, &channels_at(&self.out.baked.borrow(), usize::try_from(f).unwrap_or(usize::MAX)), f as f64, true)));
			self.qb.solved.borrow_mut().insert(f, Box::new(fr));
		}
		let at: *const Frame = &**self.qb.solved.borrow().get(&f).unwrap();
		// SAFETY: a solved frame is boxed and never removed or replaced while this view lives (only absent keys are
		// inserted), so the box's address stays valid for &self.
		unsafe { &*at }
	}
	fn hand_of(&self, id: &str, f: i64) -> Option<String> {
		object_pose::hand_of(self, id, f as f64)
	}
	fn is_carried(&self, o: &JsVal) -> bool {
		carried::is_carried(&self.val(o))
	}
	fn is_follow(&self, o: &JsVal) -> bool {
		carried::is_follow(&self.val(o))
	}
	fn prop_origin(&self, s: &Pose, o: &JsVal) -> V3 {
		carried::prop_origin(self.sk(), self.spec_value(), &state(s), &self.val(o))
	}
	fn relative(&self, root: &JsVal, b: &JsVal) -> (V3, M3) {
		let r = carried::relative(&pose3(root), &pose3(b));
		(r.pos, r.r)
	}
	fn groups_of(&self, scene: &JsVal) -> JsVal {
		js_of(&scene::groups_of(&self.val(scene)))
	}
	fn shape_kind(&self, part: &JsVal) -> String {
		match shapes::shape_of(&shapes::Entry::from_value(&value_of(part))) {
			shapes::Shape::Sphere { .. } => "sphere".into(),
			shapes::Shape::Cylinder { .. } => "cylinder".into(),
			shapes::Shape::Box => "box".into(),
		}
	}
	fn normal_at(&self, e: &JsVal, p: V3) -> V3 {
		shapes::normal_at(&self.ports, &shapes::Entry::from_value(&value_of(e)), p)
	}
	fn signed_distance(&self, e: &JsVal, p: V3) -> f64 {
		shapes::signed_distance(&self.ports, &shapes::Entry::from_value(&value_of(e)), p)
	}
	/// refs.rs refPoint is written over edit_lanes `Lanes`, whose Out is the owned `Compiled`; the first half's binding
	/// of the same function (qa/host `Out`) serves a borrowed one as well.
	fn ref_point(&self, f: i64, r: &str) -> Option<V3> {
		qh::Out::ref_point(self, f, r)
	}
	fn ref_distance(&self, f: i64, a: &str, b: &str) -> Option<f64> {
		qh::Out::ref_distance(self, f, a, b)
	}
	fn resolve_bone(&self, sk: &dyn Sk, name: &str) -> Option<String> {
		bones::resolve_bone(&self.rig_value(), Some(&Value::Str(name.to_string()))).0
	}
	fn seats_in_hand(&self, o: &JsVal, id: &str) -> bool {
		seat::seats_in_hand(self.spec_value(), &self.val(o), self.scene_value(), id)
	}
	fn keyed_entries(&self, spec: &JsVal) -> Vec<(String, JsVal)> {
		object_keys::keyed_entries(&self.val(spec)).into_iter().map(|(id, o)| (id, js_of(&o))).collect()
	}
	/// object-keys.js curveIn: the hold hook's curve (out.ctx.hold); a compile without one throws there.
	fn curve_in(&self, id: &str) -> JsVal {
		let curve = super::hold::with_held(&self.out, |h| throw(h.curve_in(id))).unwrap_or_else(|| panic!("TypeError: Cannot read properties of undefined (reading 'plainFrame')"));
		js_of_curve(&curve)
	}
	fn keyed_pose(&self, curve: &JsVal, f: i64) -> (V3, M3) {
		let p = object_keys::keyed_pose(&curve_of_js(curve), f as f64);
		(p.pos, p.r)
	}

	fn apply_patch(&self, doc: &JsVal, ops: &[JsVal]) -> Result<JsVal, String> {
		json_patch::apply_patch(&value_of(doc), &Value::Arr(ops.iter().map(value_of).collect()), None).map(|v| js_of(&v))
	}
	fn is_fill_key(&self, k: &JsVal) -> bool {
		crate::v3::bricks::fill_src::is_fill_key(&value_of(k))
	}

	fn general_checks(&self, sk: &dyn Sk, opts: &JsVal) -> Vec<Issue> {
		let o = checks::Opts {
			limits: value_of(opts.get("limits")),
			allow: value_of(opts.get("allow")),
			mouth_points: items(opts.get("mouthPoints")).iter().filter_map(|x| x.str().map(String::from)).collect(),
		};
		checks::general_checks(self.qa_sk(), self, &o).into_iter().map(issue_b).collect()
	}
	fn contact_pop(&self, i: Issue) -> Option<Issue> {
		let off = i.off;
		flight_checks::contact_pops(self)(&issue_a(&i)).map(|j| Issue { off, ..issue_b(j) })
	}
	fn flight_checks(&self, checks: &JsVal, runs: &[(i64, i64)]) -> Vec<Issue> {
		let runs: Vec<(usize, usize)> = runs.iter().map(|(a, b)| (*a as usize, *b as usize)).collect();
		flight_checks::flight_checks(self, &value_of(checks), Some(runs.as_slice())).into_iter().map(issue_b).collect()
	}
	fn grasp_checks(&self, sk: &dyn Sk) -> Vec<Issue> {
		grasp_checks::grasp_checks(self.qa_sk(), self).into_iter().map(issue_b).collect()
	}
	fn finger_checks(&self, sk: &dyn Sk) -> Vec<Issue> {
		finger_checks::finger_checks(self.qa_sk(), self).into_iter().map(issue_b).collect()
	}
	fn load_checks(&self, sk: &dyn Sk) -> Vec<Issue> {
		load::load_checks(self.sk(), self)
	}
	fn held_drift_issues(&self, sk: &dyn Sk) -> Vec<Issue> {
		held_drift::held_drift_issues(self.qa_sk(), self).into_iter().map(issue_b).collect()
	}
	fn goal_checks(&self, goals: &JsVal) -> (Vec<Issue>, JsVal) {
		let (issues, results) = goals::goal_checks(self, &goal_list(goals));
		(issues.into_iter().map(issue_b).collect(), JsVal::array(results.iter().map(|r| js_of(&r.to_value())).collect()))
	}
	fn arm_warnings(&self, sk: &dyn Sk) -> Vec<JsVal> {
		arm_checks::arm_warnings(self.qa_sk(), self).into_iter().map(JsVal::Str).collect()
	}
	/// explain.js explainGroups (default limit 16) over the groups as JS objects; what it adds (cause, hint, patch, and a
	/// fix where the answer carries one) goes back onto the groups.
	fn explain_groups(&self, sk: &dyn Sk, spec: &JsVal, groups: &mut Vec<Group>, user_spec: Option<&JsVal>) {
		let user = user_spec.map(value_of);
		let done = explain::explain_groups(self.qa_sk(), self, &self.val(spec), groups.iter().map(|g| value_of(&g.to_js())).collect(), 16, user.as_ref());
		for (g, v) in groups.iter_mut().zip(done.iter()) {
			if let Some(c) = v.get("cause").and_then(Value::as_str) {
				g.cause = Some(c.to_string());
			}
			if let Some(h) = v.get("hint").and_then(Value::as_str) {
				g.hint = Some(h.to_string());
			}
			if let Some(p) = v.get("patch").and_then(Value::as_arr) {
				g.patch = Some(p.iter().map(js_of).collect());
			}
			if let Some(fx) = v.get("fix").filter(|x| !x.is_null()) {
				g.fix = Some(fix_of(fx));
			}
		}
	}
}

#[cfg(test)]
pub(crate) mod tests {
	use super::*;
	use crate::js::parse;
	use crate::v3::compiler::channels::Baked;
	use crate::v3::compiler::compile::{Ctx, Out as CompileOut, Solved};
	use crate::v3::compiler::skeleton::{create_skeleton_text, rest_state, shipped_rig};
	use std::cell::Cell;
	use std::rc::Rc;

	/// A compile result as compileMotion leaves it, made by hand: the X Bot at rest on `frames` frames from f0, a yaw
	/// channel baked 0, 1, 2 ..., no scene bodies, no fixes.
	pub(crate) fn bare_out(spec: &str, f0: usize, frames: usize) -> CompileOut {
		let sk = Rc::new(create_skeleton_text(shipped_rig("x-bot-tpose").unwrap()).unwrap());
		let rest = rest_state(&sk);
		let n = f0 + frames;
		let mut baked = Baked::default();
		baked.set_nums("yaw", (0..n).map(|i| i as f64).collect());
		let solved: Vec<Option<Rc<Solved>>> = (0..frames).map(|i| Some(Rc::new(Solved { s: rest.clone(), diag: Diag { frame: Some((f0 + i) as f64), ..Diag::default() }, c: Chans(vec![("yaw".into(), Ch::Num((f0 + i) as f64))]) }))).collect();
		let ctx = Ctx {
			keep_out: None,
			sk,
			spec: parse(spec).unwrap(),
			scene: parse(r#"{"objects":{}}"#).unwrap(),
			grasp: false,
			soft_reach: false,
			push: RefCell::new([HashMap::new(), HashMap::new()]),
			swivel: RefCell::new([HashMap::new(), HashMap::from([((4.0f64 + 0.0).to_bits(), 12.5)])]),
			skin_push: RefCell::new([HashMap::new(), HashMap::new()]),
			fk_arm: RefCell::new([HashMap::new(), HashMap::new()]),
			frame_count: n,
			sockets: RefCell::new(HashMap::from([("cup_r".to_string(), Some(parse(r#"{"owner":"cup"}"#).unwrap()))])),
			supports: RefCell::new(HashMap::new()),
			rims: RefCell::new(Vec::new()),
			grasp_plans: RefCell::new(HashMap::new()),
			socket_turns: RefCell::new(HashMap::new()),
			nest: Cell::new(0),
			busy: RefCell::new([None, None]),
			idle: RefCell::new(None),
			tracks: RefCell::new(None),
			hold: RefCell::new(None),
		};
		CompileOut {
			ctx,
			fps: 24.0,
			frame_count: n,
			f0,
			frames: RefCell::new(solved),
			keys: RefCell::new(Rc::new(Vec::new())),
			baked: RefCell::new(Rc::new(baked)),
			auto: RefCell::new(None),
			time_map: RefCell::new(None),
			fixed: RefCell::new(parse(r#"{"ground":1}"#).unwrap()),
		}
	}

	const SPEC: &str = r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":12,
"props":{"cup":{"hand":"r","origin":["RightHandIndex1","RightHandPinky1"]}},
"objects":{"cup":{"prop":"cup","grab":2,"release":8},"door":{"follow":"joint:Head"}}}"#;

	#[test]
	fn the_compile_reads_as_the_second_half_out() {
		let mut c = Compiled::new(bare_out(SPEC, 2, 6));
		let out: &dyn Out = &c;
		// own fields
		assert_eq!(out.frames().len(), 6);
		assert_eq!(out.f0(), 2);
		assert_eq!(out.fps(), Some(24.0));
		assert_eq!(out.sk().index("Hips"), c.sk().idx("Hips"));
		assert_eq!(out.spec().get("frames").num(), Some(12.0));
		assert_eq!(out.fixed().get("ground").num(), Some(1.0));
		assert_eq!(baked_at(out, "yaw", 5).num(), Some(5.0));
		assert!(baked_at(out, "yaw", 99).is_nullish());
		assert_eq!(out.swivel("r", 4), Some(12.5));
		assert_eq!(out.swivel("l", 4), None);
		assert_eq!(out.socket_owner("cup_r").as_deref(), Some("cup"));
		assert_eq!(out.socket_owner("pan_l"), None);
		assert!(out.hold_entry("cup").is_none());
		assert!(out.hold_grips().is_empty());
		assert!(out.self_keys().is_nullish());
		assert_eq!(out.channels_at(3).get("yaw").num(), Some(3.0));
		// frameAt inside the window is out.frames
		assert!(std::ptr::eq(out.frame_at(3), &out.frames()[1]));
		// the fix take's marks
		c.keep_fix_marks(Some(&[SelfKey { j: 3, k: "r".into(), t: [0.0, 1.0, 0.0], d0: 0.1, d1: None }]), Some(&[("hand_r".to_string(), vec![(4, [0.0, 0.02, 0.0])])]));
		let out: &dyn Out = &c;
		assert_eq!(js_str(items(out.self_keys())[0].get("k")), "r");
		assert_eq!(out.flight_moved("hand_r", 4), Some([0.0, 0.02, 0.0]));
		assert_eq!(out.flight_moved("hand_r", 5), None);
	}

	#[test]
	fn the_compiler_and_first_half_functions_answer_as_their_ports() {
		let c = Compiled::new(bare_out(SPEC, 0, 4));
		let out: &dyn Out = &c;
		let s = &out.frames()[0].s;
		// compiler
		assert_eq!(out.elbow_fold(), 145.0);
		assert_eq!(out.knee_stop(), 160.0);
		assert_eq!(out.forearm_share(), 0.5);
		assert_eq!(out.wrist_limits(), vec![("twist".to_string(), -85.0, 85.0), ("flex".into(), -70.0, 70.0), ("dev".into(), -35.0, 20.0)]);
		assert!((out.reach_at(0.3, 0.25, 0.0) - 0.55).abs() < 1e-12);
		assert!(out.tilt_frame(0.0, 10.0, 0.0).is_none());
		assert!(out.tilt_frame(0.0, 170.0, 0.0).is_some());
		let need = out.wrist_need(cm::ry(0.0), cm::ry(0.0), [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
		assert!(need.flex.abs() < 1e-9 && need.dev.abs() < 1e-9 && need.twist.abs() < 1e-9);
		let hips = out.sk().index("Hips").unwrap();
		assert_eq!(out.carried(out.sk(), s, hips, [0.0, 1.0, 0.0]), limbs::carried(c.sk(), &rest_state(c.sk()), hips, [0.0, 1.0, 0.0]));
		let l = out.palm_axes_l(out.sk(), s, "Right");
		assert!((cm::len(l) - 1.0).abs() < 1e-9);
		// first half
		assert_eq!(out.qa_limits().get("self").num(), Some(checks::qa_limit("self")));
		assert_eq!(out.capsules().len(), 14);
		assert_eq!(out.capsules_for(out.sk())[0].part, "torso_lo");
		assert_eq!(out.seg_points([0.0; 3], [8.0, 0.0, 0.0])[4], [4.0, 0.0, 0.0]);
		assert_eq!(out.seg_dist([0.0; 3], [1.0, 0.0, 0.0], [0.5, 1.0, 0.0], [0.5, 2.0, 0.0]), 1.0);
		let bx = parse(r#"{"pos":[0,0,0],"R":[[1,0,0],[0,1,0],[0,0,1]],"half":[1,1,1]}"#).unwrap();
		assert!((out.sd_box([0.0, 3.0, 0.0], &bx) - 1.0).abs() < 1e-12);
		assert_eq!(out.ankle_y(out.sk()), geometry::ankle_y(c.qa_sk()));
		let sole = out.sole_points(out.sk(), s, "Left");
		assert!(sole.heel[1] < sole.tip[1] + 0.1);
		// goals, ballistic
		let g = parse(r#"{"moved":"object:cup","by":0.2}"#).unwrap();
		assert_eq!(out.goal_kinds(&g), vec!["moved".to_string()]);
		assert_eq!(out.goal_name(&g, 3), "goals[3]");
		assert_eq!(out.goal_need(&g, "moved"), "0.2");
		assert_eq!(out.moved_ref("object:cup"), "object:cup.base");
		let y: Vec<f64> = (0..10).map(|i| 1.0 - 0.5 * 9.81 * (i as f64 / 24.0).powi(2)).collect();
		let arc = out.ballistic_arc(&y, 1, 8, 9.81 / 576.0).unwrap();
		assert_eq!((arc.from, arc.to), (0, 9));
		assert!(arc.delta.iter().all(|d| d.abs() < 1e-12));
		// Math.round(4.5) is 5
		assert_eq!(out.arc_frames(&arc), vec![2, 5, 7]);
		// objects and plain data
		assert!(out.is_carried(out.spec().get("objects").get("cup")));
		assert!(out.is_follow(out.spec().get("objects").get("door")));
		assert!(out.in_hand_at(out.spec().get("objects").get("cup"), 5));
		assert!(!out.in_hand_at(out.spec().get("objects").get("cup"), 9));
		assert_eq!(out.resolve_bone(out.sk(), "mixamorig:Head").as_deref(), Some("Head"));
		let origin = out.prop_origin(s, out.spec().get("objects").get("cup"));
		assert!(origin.iter().all(|x| x.is_finite()));
		let (pos, r) = out.relative(&parse(r#"{"pos":[1,0,0],"R":[[1,0,0],[0,1,0],[0,0,1]]}"#).unwrap(), &bx);
		assert_eq!(pos, [-1.0, 0.0, 0.0]);
		assert_eq!(r[1][1], 1.0);
		assert!(out.is_fill_key(&parse(r#"{"src":"fill#2"}"#).unwrap()));
		let doc = parse(r#"{"a":1}"#).unwrap();
		let got = out.apply_patch(&doc, &[parse(r#"{"op":"replace","path":"/a","value":2}"#).unwrap()]).unwrap();
		assert_eq!(got.get("a").num(), Some(2.0));
		assert!(out.apply_patch(&doc, &[parse(r#"{"op":"remove","path":"/b"}"#).unwrap()]).is_err());
		let curve = parse(r#"{"t":[0,10],"p":[[0,0,0],[1,0,0]],"q":[[0,0,0,1],[0,0,0,1]],"m":[[0,0,0],[0,0,0]],"w":[[0,0,0],[0,0,0]],"rots":[[0,0,0,1],[0,0,0,1]]}"#).unwrap();
		let (p, _) = out.keyed_pose(&curve, 5);
		assert!((p[0] - 0.5).abs() < 1e-12);
		assert_eq!(out.shape_kind(&parse(r#"{"renderer":"cylinder","half":[0.1,0.2,0.1]}"#).unwrap()), "cylinder");
	}
}
