//! qa/host `Out` for `Compiled`: the first half of qa over the compile result and the modules it calls (group
//! seam-qa). Each method reads the compile (`Compiled::out`, its views) or calls the port of the JS function it names;
//! values cross between the two value types with `conv`.
//!
//! Two pieces are this file's own, each named where it stands:
//! - refPoint and refDistance (refs.js) are written over any `Compiled<O>`: refs.rs takes the compile as edit_lanes
//!   `Lanes::Out`, which is the owned compile only, and the fixes' QA reads a running one (`Compiled<&Out>`);
//! - the hints of the second half carry their fix (qa/seam_b `Fix`, which may hold functions) to patch.js through the
//!   first half's JSON fix: a thread's table keeps the real fix and the JSON names it (`FIX_KEY`).
#![allow(unused_variables)]
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;

use cc_doc::Value;

use super::conv::{js_of, qa_pose, value_of};
use super::{Compiled, Explained};
#[cfg(test)]
use crate::js::JsVal;
use crate::v3::body::{body_for, body_normal as body_normal_at, limb_depth as body_limb_depth};
use crate::v3::compiler::anchors::{object_frame, resolve_anchor};
use crate::v3::compiler::channels::{channels_at, Key as CKey};
use crate::v3::compiler::compile::{entries as js_entries, solve_frame, truthy as js_truthy, Out as CompileOut};
use crate::v3::compiler::head_steady::walk_spans;
use crate::v3::compiler::limbs::{wrist, PalmAxes};
use crate::v3::compiler::pose::{tilt_frame, Ch, Chans, Diag, PropPoints};
use crate::v3::compiler::skeleton::{bone_point, State};
use crate::v3::edit_lanes::{Body, Lanes};
use crate::v3::object_pose as op;
use crate::v3::qa::host::*;
use crate::v3::qa::seam_b as qb;
use crate::v3::shapes::{self, Entry, Shape};

/// What `Compiled` keeps for the first half of qa: out.baked and out.fixed as JSON data, read once.
#[derive(Default)]
pub struct QaCache {
	baked: OnceCell<BTreeMap<String, Vec<Value>>>,
	fixed: OnceCell<Value>,
}

impl<O: Deref<Target = CompileOut>> Compiled<O> {
	fn fail<T>(e: String) -> T {
		panic!("{e}")
	}
	/// A qa pose as the compiler's state.
	fn state_of(s: &Pose) -> State {
		State { p: s.p.clone(), r: s.r.clone() }
	}
}

// ---- values the compiler holds typed, from their JSON form ----

/// A frame's channels { ch: value } as the compiler's.
pub fn chans_of(c: &Value) -> Chans {
	Chans(entries(c).iter().map(|(k, v)| (k.clone(), Ch::from_js(&js_of(v)))).collect())
}

/// A frame's diag as the compiler's: conv::diag_js read back (props { prop: { point..., origin, axes } }, frame, the
/// rest in order).
pub fn diag_of(v: &Value) -> Diag {
	let mut d = Diag::default();
	for (k, x) in entries(v) {
		match k.as_str() {
			"frame" => d.frame = num(x),
			"props" if is_obj(x) => {
				for (name, pts) in entries(x) {
					let mut points = Vec::new();
					let (mut origin, mut axes) = ([f64::NAN; 3], PalmAxes { d: [f64::NAN; 3], l: [f64::NAN; 3], n: [f64::NAN; 3] });
					for (pk, pv) in entries(pts) {
						match pk.as_str() {
							"origin" => origin = v3(pv).unwrap_or([f64::NAN; 3]),
							"axes" => {
								let a = |n: &str| v3(get(pv, n)).unwrap_or([f64::NAN; 3]);
								axes = PalmAxes { d: a("d"), l: a("l"), n: a("n") };
							}
							_ => points.push((pk.clone(), v3(pv).unwrap_or([f64::NAN; 3]))),
						}
					}
					d.props.push((name.clone(), PropPoints { points, origin, axes }));
				}
			}
			_ => d.vals.push((k.clone(), js_of(x))),
		}
	}
	d
}

// ---- refs.js over any compile (see the module head) ----

fn body_of(b: &(String, crate::v3::free_motion::BoxPose)) -> Body {
	Body::new(b.1.pos, b.1.r, b.1.half)
}

/// refs.js boxesPoint.
fn boxes_point(boxes: &[Body], which: Option<&str>) -> V3 {
	let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for b in boxes {
		for x in [-1.0, 1.0] {
			for y in [0.0, 2.0] {
				for z in [-1.0, 1.0] {
					let p = add(b.pos, apply(&b.r, [x * b.half[0], y * b.half[1], z * b.half[2]]));
					for i in 0..3 {
						lo[i] = crate::math::min(lo[i], p[i]);
						hi[i] = crate::math::max(hi[i], p[i]);
					}
				}
			}
		}
	}
	let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
	match which {
		Some("top") => [c[0], hi[1], c[2]],
		Some("base") => [c[0], lo[1], c[2]],
		_ => c,
	}
}

/// refs.js rimNear.
fn rim_near(o: V3, n: V3, r: f64, p: V3) -> V3 {
	let v = sub(p, o);
	let along = dot(v, n);
	let across = sub(v, scale(n, along));
	let d = len(across);
	if d > 1e-6 {
		add(o, scale(across, r / d))
	} else {
		o
	}
}

impl<O: Deref<Target = CompileOut>> Compiled<O> {
	/// objectBoxesAt(out, id, f) as bodies.
	fn boxes_at(&self, id: &str, f: i64) -> Option<Vec<Body>> {
		op::object_boxes_at(self, id, f as f64).unwrap_or_else(Self::fail).map(|b| b.iter().map(body_of).collect())
	}
	/// refs.js refPoint(out, f, ref).
	fn ref_point_of(&self, f: i64, r: &str) -> Option<V3> {
		let i = f - self.out.f0 as i64;
		let fr = if i >= 0 { self.out.frames.borrow().get(i as usize).cloned().flatten()? } else { return None };
		let r = crate::v3::refs::parse(r)?;
		let sk = self.sk();
		match r.kind.as_str() {
			"joint" | "bone" => {
				let (bone, _) = crate::v3::bones::resolve_bone(&crate::v3::people::sk_value(self.pose_sk()), Some(&Value::str(r.name.clone())));
				fr.s.p.get(sk.idx(&bone?)?).copied()
			}
			"prop" => fr.diag.props.iter().find(|(k, _)| *k == r.name).and_then(|(_, pts)| pts.get(r.point.as_deref().unwrap_or(""))),
			"anchor" => {
				if !truthy(get(get(self.spec_value(), "anchors"), &r.name)) {
					return None;
				}
				let mut diag = fr.diag.clone();
				diag.frame = Some(f as f64);
				Some(resolve_anchor(&self.out, &r.name, &fr.s, &diag, &fr.c, None).unwrap_or_else(Self::fail))
			}
			"landmark" => {
				let local = match r.name.as_str() {
					"mouth" => sk.landmarks.mouth,
					"headCentre" => sk.landmarks.head_centre,
					_ => return None,
				};
				Some(bone_point(&fr.s, sk.idx("Head")?, local))
			}
			"object" => {
				let boxes = self.boxes_at(&r.name, f)?;
				if r.point.as_deref() == Some("rim") {
					crate::v3::refs::opening_of(&boxes).map(|op| op.o)
				} else {
					Some(boxes_point(&boxes, r.point.as_deref()))
				}
			}
			"person" => crate::v3::people::person_joint(self.scene_value(), &r.name, r.point.as_deref().unwrap_or(""), f as f64),
			_ => None,
		}
	}
	/// refs.js refDistance(out, f, a, b).
	fn ref_distance_of(&self, f: i64, a: &str, b: &str) -> Option<f64> {
		let parse = crate::v3::refs::parse;
		let bare = |r: &str| parse(r).filter(|r| r.kind == "object" && r.point.is_none());
		let surf = match (bare(a), bare(b)) {
			(_, Some(rb)) => Some((a, rb)),
			(Some(ra), None) => Some((b, ra)),
			_ => None,
		};
		if let Some((other, own)) = surf {
			let p = self.ref_point_of(f, other);
			let boxes = self.boxes_at(&own.name, f);
			let (p, boxes) = (p?, boxes?);
			let d = crate::math::min_of(&boxes.iter().map(|x| self.ports.sd_box(p, x)).collect::<Vec<_>>());
			return Some(crate::math::max(0.0, d));
		}
		let rim = |r: &str| parse(r).filter(|r| r.kind == "object" && r.point.as_deref() == Some("rim"));
		let (ra, rb) = (rim(a), rim(b));
		if ra.is_some() || rb.is_some() {
			let (own, other) = match ra {
				Some(ra) => (ra, b),
				None => (rb.unwrap(), a),
			};
			let p = self.ref_point_of(f, other);
			let op = self.boxes_at(&own.name, f).and_then(|bx| crate::v3::refs::opening_of(&bx));
			return match (p, op) {
				(Some(p), Some(op)) => Some(len(sub(p, rim_near(op.o, op.n, op.r, p)))),
				_ => None,
			};
		}
		let p = self.ref_point_of(f, a);
		let q = self.ref_point_of(f, b);
		Some(len(sub(p?, q?)))
	}
	fn cache(&self) -> &QaCache {
		&self.qa
	}
	/// out.ctx.hold?.entry?.(id): object-keys.js holdHook's entry, the carry's keys with its mouth keys leaned
	/// (face-lean.js faceLeaned) on the frames solved without the keys (the hook's plainFrame).
	fn held_entry(&self, id: &str) -> Option<Value> {
		let hold = self.out.ctx.hold.borrow().clone()?;
		let scene = self.scene_value();
		let top = 2.0 * get(get(get(scene, "objects"), id), "half").as_arr().and_then(|h| h.get(1)).and_then(Value::as_f64).unwrap_or(0.0);
		let sk = self.sk();
		let (head, mouth) = (sk.i("Head"), sk.landmarks.mouth);
		let o = get(get(self.spec_value(), "objects"), id);
		let map = |f: f64| match super::fix_host::map_time(&self.out, f) {
			Some(t) => crate::math::round(t),
			None => f,
		};
		let mouth_at = |f: f64| match hold.plain_frame(&self.out, map(f)).unwrap_or_else(Self::fail) {
			Some(s) => bone_point(&s.s, head, mouth),
			None => [f64::NAN; 3],
		};
		Some(crate::v3::face_lean::face_leaned(o, top, &mouth_at))
	}
}

// ---- the second half's fix through the first half's JSON fix ----

/// The field of a JSON fix that names its real fix in this thread's table.
const FIX_KEY: &str = "\u{1}fix";

thread_local! {
	static FIXES: RefCell<Vec<qb::Fix>> = const { RefCell::new(Vec::new()) };
}

/// The second half's fix as a JSON fix: its plain fields, and the real fix by its place in the table.
fn fix_value(fix: qb::Fix) -> Value {
	let mut v = Value::Obj(Vec::new());
	if let Some(c) = &fix.channel {
		v.set("channel", Value::str(c.clone()));
	}
	if let Some(f) = fix.f {
		v.set("f", Value::Num(f));
	}
	if let Some(d) = &fix.delta {
		v.set("delta", value_of(d));
	}
	if let Some(x) = &fix.value {
		v.set("value", value_of(x));
	}
	if let Some(p) = &fix.path {
		v.set("path", Value::str(p.clone()));
	}
	if fix.hold {
		v.set("hold", Value::Bool(true));
	}
	let n = FIXES.with(|t| {
		let mut t = t.borrow_mut();
		t.push(fix);
		t.len() - 1
	});
	v.set(FIX_KEY, Value::Num(n as f64));
	v
}

/// A JSON fix as the second half's: the real one when the JSON names it, else its fields.
fn fix_of(v: &Value) -> qb::Fix {
	if let Some(n) = num(get(v, FIX_KEY)) {
		if let Some(f) = FIXES.with(|t| t.borrow().get(n as usize).cloned()) {
			return f;
		}
	}
	let st = |k: &str| s(get(v, k)).map(String::from);
	let opt = |k: &str| v.get(k).map(js_of);
	qb::Fix { channel: st("channel"), f: num(get(v, "f")), delta: opt("delta"), value: opt("value"), path: st("path"), hold: truthy(get(v, "hold")), ops: None, candidates: Vec::new() }
}

fn hint_of(h: qb::Hint) -> Hint {
	Hint { cause: h.cause, hint: h.hint, fix: h.fix.map(fix_value) }
}

/// A QA group (JSON, qa/index.js summarizeIssues and severity.js) as the second half holds it.
pub fn group_of(g: &Value) -> qb::Group {
	let n = |k: &str| num(get(g, k));
	let st = |k: &str| s(get(g, k)).map(String::from);
	qb::Group {
		kind: st("kind").unwrap_or_default(),
		subject: st("subject").unwrap_or_default(),
		count: n("count").unwrap_or(f64::NAN),
		worst: n("worst").unwrap_or(f64::NAN),
		worst_frame: n("worstFrame").unwrap_or(0.0) as i64,
		first: n("first").unwrap_or(0.0) as i64,
		last: n("last").unwrap_or(0.0) as i64,
		limit: n("limit").unwrap_or(f64::NAN),
		excess: n("excess"),
		severity: n("severity"),
		cause: st("cause"),
		hint: st("hint"),
		patch: get(g, "patch").as_arr().map(|a| a.iter().map(js_of).collect()),
		fix: None,
		candidates: Vec::new(),
	}
}

fn issue_of(i: qb::Issue) -> Issue {
	Issue { kind: i.kind, msg: i.msg, frame: i.frame, value: i.value, limit: i.limit }
}

impl<O: Deref<Target = CompileOut>> Out for Compiled<O> {
	fn frames(&self) -> &[Frame] {
		self.qa_frames()
	}
	fn f0(&self) -> i64 {
		self.out.f0 as i64
	}
	fn fps(&self) -> Option<f64> {
		Some(self.out.fps)
	}
	fn frame_count(&self) -> i64 {
		self.out.frame_count as i64
	}
	fn sk(&self) -> &Skeleton {
		self.qa_sk()
	}
	fn spec(&self) -> &Value {
		self.spec_value()
	}
	fn scene(&self) -> &Value {
		self.scene_value()
	}
	/// out.objectsAt(i): the obstacles (the carried bodies left out) at frame f0 + i.
	fn objects_at(&self, i: usize) -> Vec<(String, ObjBox)> {
		match self.out.obstacles_at(i as f64).unwrap_or_else(Self::fail) {
			Some(all) => js_entries(&all).into_iter().map(|(id, b)| (id, ObjBox::of(&value_of(&b)))).collect(),
			None => Vec::new(),
		}
	}
	fn time_map(&self, t: f64) -> f64 {
		super::fix_host::map_time(&self.out, t).unwrap_or(t)
	}
	fn hold_entry(&self, id: &str) -> Option<Value> {
		self.held_entry(id)
	}
	fn baked(&self, ch: &str) -> Option<&[Value]> {
		let all = self.cache().baked.get_or_init(|| self.out.baked.borrow().iter().map(|(k, v)| (k.clone(), v.iter().map(|x| value_of(&x.to_js())).collect())).collect());
		all.get(ch).map(|v| v.as_slice())
	}
	fn keys(&self) -> &[Value] {
		self.keys_value()
	}
	fn flight_runs(&self) -> Vec<(i64, i64)> {
		super::fix_host::flight_of(&self.out).and_then(|f| f.runs.clone()).unwrap_or_default()
	}
	fn flight_pop(&self, key: &str) -> Option<Issue> {
		let f = super::fix_host::flight_of(&self.out)?;
		let (_, p) = f.pops.as_ref()?.iter().find(|(k, _)| k == key)?;
		Some(Issue { kind: p.kind.clone(), msg: p.msg.clone(), frame: p.frame, value: p.value, limit: p.limit })
	}
	fn fixed(&self) -> &Value {
		self.cache().fixed.get_or_init(|| value_of(&self.out.fixed.borrow()))
	}
	fn socket_rim(&self, name: &str) -> bool {
		self.out.ctx.sockets.borrow().get(name).and_then(|s| s.as_ref()).is_some_and(|s| js_truthy(s.get("rim")))
	}

	fn ref_point(&self, f: i64, r: &str) -> Option<V3> {
		self.ref_point_of(f, r)
	}
	fn ref_distance(&self, f: i64, a: &str, b: &str) -> Option<f64> {
		self.ref_distance_of(f, a, b)
	}
	fn opening_of(&self, boxes: &[Value]) -> V3 {
		let bodies: Vec<Body> = boxes.iter().map(Body::from_value).collect();
		match crate::v3::refs::opening_of(&bodies) {
			Some(op) => op.o,
			None => panic!("Cannot read properties of null (reading 'o')"),
		}
	}
	fn parts_of(&self, scene: &Value, id: &str) -> Vec<String> {
		op::parts_of(scene, id)
	}
	fn object_boxes_at(&self, id: &str, f: i64) -> Option<Vec<ObjBox>> {
		let boxes = op::object_boxes_at(self, id, f as f64).unwrap_or_else(Self::fail)?;
		Some(boxes.into_iter().map(|(_, b)| ObjBox { pos: b.pos, r: b.r, half: Some(b.half), ignore: false }).collect())
	}
	fn hand_of(&self, id: &str, f: i64) -> Option<String> {
		op::hand_of(self, id, f as f64)
	}
	/// moverOf(spec, scene, id); undefined reads as the key "undefined" where the JS indexes spec.objects with it.
	fn mover_of(&self, id: &str) -> String {
		op::mover_of(self.spec_value(), self.scene_value(), id).unwrap_or_else(|| "undefined".into())
	}
	fn span_of(&self, o: &Value) -> (f64, f64) {
		op::span_of(self, o)
	}
	fn object_pose_at(&self, part: &str, f: i64) -> Value {
		match op::object_pose_at(self, part, f as f64, None).unwrap_or_else(Self::fail) {
			Some(p) => Value::obj(vec![("pos", vv(p.pos)), ("R", mv(&p.r))]),
			None => Value::Null,
		}
	}
	fn shape_kind(&self, o: &Value) -> String {
		match shapes::shape_of(&Entry::from_value(o)) {
			Shape::Sphere { .. } => "sphere",
			Shape::Cylinder { .. } => "cylinder",
			Shape::Box => "box",
		}
		.into()
	}
	fn normal_at(&self, e: &Value, p: V3) -> V3 {
		shapes::normal_at(&self.ports, &Entry::from_value(e), p)
	}
	fn closest_point(&self, e: &Value, p: V3) -> V3 {
		shapes::closest_point(&self.ports, &Entry::from_value(e), p)
	}
	fn capsule_depth(&self, e: &Value, a: V3, b: V3, r: f64) -> f64 {
		shapes::capsule_depth(&self.ports, &Entry::from_value(e), a, b, r)
	}
	fn signed_distance(&self, e: &Value, p: V3) -> f64 {
		shapes::signed_distance(&self.ports, &Entry::from_value(e), p)
	}
	/// gapUnder(scene, ids, points, out.ctx.objectsAt?.(f)).gap: every body at f (absolute), the carried ones too.
	fn gap_under(&self, ids: &[String], points: &[V3], f: i64) -> f64 {
		let bodies: Vec<(String, Body)> = match self.out.objects_at(f as f64).unwrap_or_else(Self::fail) {
			Some(all) => js_entries(&all).into_iter().map(|(id, b)| (id, Body::from_value(&value_of(&b)))).collect(),
			None => Vec::new(),
		};
		let own: BTreeSet<String> = ids.iter().cloned().collect();
		crate::v3::sockets::gap_under(&self.ports, self.scene_value(), &own, points, &bodies).0
	}
	fn bottom_points(&self, e: &Value, half: V3) -> Vec<V3> {
		let b = Body::from_value(e);
		crate::v3::sockets::bottom_points(b.pos, &b.r, half)
	}
	fn seats_in_hand(&self, spec: &Value, o: &Value, id: &str) -> bool {
		crate::v3::seat::seats_in_hand(spec, o, self.scene_value(), id)
	}
	fn is_carried(&self, o: &Value) -> bool {
		crate::v3::carried::is_carried(o)
	}
	fn is_follow(&self, o: &Value) -> bool {
		crate::v3::carried::is_follow(o)
	}
	fn moves_record(&self, o: &Value) -> bool {
		crate::v3::carried::moves_record(o)
	}
	fn keyed_entries(&self, spec: &Value) -> Vec<(String, Value)> {
		crate::v3::object_keys::keyed_entries(spec)
	}
	fn resolve_anchor(&self, name: &str, s: &Pose, diag: &Value, c: &Value) -> Result<V3, String> {
		resolve_anchor(&self.out, name, &Self::state_of(s), &diag_of(diag), &chans_of(c), None)
	}
	fn object_frame(&self, a: &Value, name: &str, fr: &Frame, k: &str) -> M3 {
		let o = object_frame(&self.out, &js_of(a), name, &Self::state_of(&fr.s), &diag_of(&fr.diag), Some(&chans_of(&fr.c)), Some(k)).unwrap_or_else(Self::fail);
		crate::v3::compiler::compile::m3_of(o.get("R")).unwrap_or_else(|| panic!("Cannot read properties of undefined (reading 'R')"))
	}
	fn solve_frame(&self, channels: &Value, f: i64) -> Pose {
		qa_pose(&solve_frame(&self.out, &chans_of(channels), f as f64, true).unwrap_or_else(Self::fail).s)
	}
	fn channels_at(&self, f: i64) -> Value {
		value_of(&channels_at(&self.out.baked.borrow(), f as usize).to_js())
	}
	fn tilt_frame(&self, yaw: f64, pitch: f64, roll: f64) -> Option<M3> {
		tilt_frame(yaw, pitch, roll).map(|t| t.r)
	}
	fn wrist(&self, s: &mut Pose, side: &str, twist: f64, flex: f64) {
		let mut st = Self::state_of(s);
		wrist(self.sk(), &mut st, side, twist, flex);
		*s = qa_pose(&st);
	}
	fn walk_spans(&self, keys: &[Value]) -> Vec<(f64, f64)> {
		let keys: Vec<CKey> = keys.iter().map(|k| CKey::from_js(&js_of(k))).collect();
		walk_spans(&keys)
	}
	/// limbDepth(bodyFor(sk), sk, s, b).
	fn limb_depth(&self, s: &Pose, b: usize) -> LimbHit {
		let body = body_for(self.sk()).unwrap_or_else(|| panic!("Cannot read properties of null (reading 'grids')"));
		let hit = body_limb_depth(&body, self.sk(), &Self::state_of(s), b);
		LimbHit { into: (hit.into >= 0).then_some(hit.into as usize), depth: hit.depth, p: hit.p }
	}
	fn body_normal(&self, s: &Pose, p: V3, bone: usize) -> Option<V3> {
		let body = body_for(self.sk()).unwrap_or_else(|| panic!("Cannot read properties of null (reading 'skip')"));
		body_normal_at(&body, &Self::state_of(s), p, body.skip.get(&bone), 0.01)
	}

	fn pop_checks(&self, limits: &Value, push: &mut Push) {
		crate::v3::qa::style::pop_checks(self.qa_sk(), self.b_frames(), &js_of(limits), &mut |k: &str, m: String, f: i64, v: f64, l: f64| push(k, m, f, v, l));
	}
	/// floatChecks(out, checks): its runs airRuns(out, checks.supports).
	fn float_checks(&self, checks: &Value) -> Vec<Issue> {
		crate::v3::qa::style::float_checks_of(self, &js_of(checks)).into_iter().map(issue_of).collect()
	}
	fn air_runs(&self, supports: &Value) -> Vec<(usize, usize)> {
		crate::v3::qa::style::air_runs(self, &js_of(supports), true).into_iter().map(|(a, b)| (a as usize, b as usize)).collect()
	}
	fn missing_fall(&self, a: i64, b: i64) -> f64 {
		crate::v3::qa::style::missing_fall(self, a, b)
	}
	fn float_limit(&self) -> f64 {
		crate::v3::qa::style::FLOAT_LIMIT
	}
	fn active(&self, f: usize, when: &Value) -> bool {
		crate::v3::qa::spec_checks::active(self, f as i64, &js_of(when))
	}
	fn contact_gap(&self, f: usize, k: &Value) -> Option<f64> {
		crate::v3::qa::spec_checks::contact_gap(self, f as i64, &js_of(k))
	}
	fn momentum_of(&self, f: usize, fps: f64) -> Option<Momentum> {
		crate::v3::qa::inertia::momentum_of(self.qa_sk(), self.b_frames(), f as i64, fps).map(|m| Momentum { l: m.l, j: m.j })
	}
	fn person_capsules(&self, person: &Value, f: i64) -> Vec<(String, V3, V3, f64)> {
		crate::v3::qa::people_checks::person_capsules(self, &js_of(person), f)
	}
	/// kneeWhy(prefix, fold): fold is the knee's asked fold (diag.leg_fold_k), deg.
	fn knee_why(&self, prefix: &str, fold: &Value) -> String {
		crate::v3::qa::hints_knee::knee_why(self, prefix, num(fold).unwrap_or(f64::NAN))
	}
	fn knee_fold_hint(&self, x: &crate::v3::qa::explain::Ctx, k: &str, f: i64, why: &str, foot: &Value) -> Option<Hint> {
		let t = v3(foot).unwrap_or_else(|| panic!("Cannot read properties of undefined (reading '0')"));
		Some(hint_of(crate::v3::qa::hints_knee::knee_fold_hint(&Explained { x, c: self }, k, f, why, t)))
	}
	fn self_note(&self, x: &crate::v3::qa::explain::Ctx, g: &Value, part: Option<&str>) -> String {
		crate::v3::qa::hints_self::self_note(&Explained { x, c: self }, &group_of(g), part.unwrap_or(""))
	}
	/// explain.js HINTS for the kinds the second half's tables answer; a later table wins (keyReach, motion, object,
	/// goal, wrist, load, grasp in that order).
	fn sibling_hint(&self, kind: &str, x: &crate::v3::qa::explain::Ctx, g: &Value) -> Option<Option<Hint>> {
		use crate::v3::qa::{hints_goal, hints_grasp, hints_motion, hints_object, key_reach, wrist_checks};
		let xb = Explained { x, c: self };
		let gb = group_of(g);
		if let Some(h) = hints_grasp::grasp_hints(kind) {
			return Some(h(&xb, &gb).map(hint_of));
		}
		if kind == "LOAD" {
			return Some(crate::v3::load::load_hint(x.spec, Some(self), &gb).map(hint_of));
		}
		let table = wrist_checks::wrist_hints(kind)
			.or_else(|| hints_goal::goal_hints(kind))
			.or_else(|| hints_object::object_hints(kind))
			.or_else(|| hints_motion::motion_hints(kind))
			.or_else(|| key_reach::key_reach_hints(kind));
		table.map(|h| h(&xb, &gb).map(hint_of))
	}
	fn attach_patches(&self, groups: Vec<Value>, fixes: Vec<Option<Value>>, x: &crate::v3::qa::explain::Ctx, user_spec: Option<&Value>) -> Vec<Value> {
		let mut gs: Vec<qb::Group> = groups.iter().zip(fixes.iter()).map(|(g, f)| qb::Group { fix: f.as_ref().map(fix_of), ..group_of(g) }).collect();
		let user = user_spec.map(js_of);
		crate::v3::qa::patch::attach_patches(self, &mut gs, Some(&Explained { x, c: self }), user.as_ref());
		FIXES.with(|t| t.borrow_mut().clear());
		groups
			.into_iter()
			.zip(gs)
			.map(|(mut g, b)| {
				if let Some(p) = b.patch {
					g.set("patch", Value::Arr(p.iter().map(value_of).collect()));
				}
				g
			})
			.collect()
	}
}

/// A compile of `n` frames by hand (the tests of this group: a compile needs the other groups' seams): the rest pose
/// carried along +z by its root channel, one key at each end.
#[cfg(test)]
pub(super) fn bare_out(n: usize) -> CompileOut {
	use crate::v3::compiler::compile::{Ctx, Solved};
	use crate::v3::compiler::skeleton::{create_skeleton_text, rest_state, shipped_rig};
	use std::cell::{Cell, RefCell};
	use std::collections::HashMap;
	use std::rc::Rc;
	let sk = Rc::new(create_skeleton_text(shipped_rig("x-bot-tpose").unwrap()).unwrap());
	let root = |i: usize| [0.0, 0.95, 0.1 * i as f64];
	let mut baked = crate::v3::compiler::channels::Baked::default();
	baked.set("root", (0..n).map(|i| Ch::Vec(root(i).to_vec())).collect());
	let frames = (0..n)
		.map(|i| {
			let mut s = rest_state(&sk);
			for p in s.p.iter_mut() {
				p[2] += root(i)[2];
			}
			let diag = Diag { frame: Some(i as f64), ..Diag::default() };
			Some(Rc::new(Solved { s, diag, c: Chans(vec![("root".into(), Ch::Vec(root(i).to_vec()))]) }))
		})
		.collect();
	let key = |f: usize| CKey { f: f as f64, set: Chans(vec![("root".into(), Ch::Vec(root(f).to_vec()))]), step: None, src: None, fill: false };
	let spec = JsVal::object(vec![("schema".into(), JsVal::Str("cozyclay.motion-spec.v1".into())), ("fps".into(), JsVal::Num(24.0)), ("frames".into(), JsVal::Num(n as f64)), ("fix".into(), JsVal::Bool(false))]);
	CompileOut {
		ctx: Ctx {
			sk,
			spec,
			scene: JsVal::object(vec![]),
			grasp: false,
			soft_reach: false,
			push: RefCell::new([HashMap::new(), HashMap::new()]),
			swivel: RefCell::new([HashMap::new(), HashMap::new()]),
			skin_push: RefCell::new([HashMap::new(), HashMap::new()]),
			fk_arm: RefCell::new([HashMap::new(), HashMap::new()]),
			keep_out: None,
			frame_count: n,
			sockets: RefCell::new(HashMap::new()),
			supports: RefCell::new(HashMap::new()),
			rims: RefCell::new(Vec::new()),
			grasp_plans: RefCell::new(HashMap::new()),
			socket_turns: RefCell::new(HashMap::new()),
			nest: Cell::new(0),
			busy: RefCell::new([None, None]),
			idle: RefCell::new(None),
			tracks: RefCell::new(None),
			hold: RefCell::new(None),
		},
		fps: 24.0,
		frame_count: n,
		f0: 0,
		frames: RefCell::new(frames),
		keys: RefCell::new(Rc::new(vec![key(0), key(n - 1)])),
		baked: RefCell::new(Rc::new(baked)),
		auto: RefCell::new(None),
		time_map: RefCell::new(None),
		fixed: RefCell::new(JsVal::object(vec![])),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::rc::Rc;

	#[test]
	fn the_compile_reads_as_the_first_half_of_qa() {
		let c = Compiled::new(bare_out(4));
		let q: &dyn Out = &c;
		assert_eq!(q.frames().len(), 4);
		assert_eq!(q.f0(), 0);
		assert_eq!(q.fps(), Some(24.0));
		assert_eq!(q.frame_count(), 4);
		assert_eq!(q.time_map(2.5), 2.5);
		assert!(q.baked("root").is_some_and(|r| r.len() == 4 && r[2] == vv([0.0, 0.95, 0.2])));
		assert_eq!(q.channels_at(3), Value::obj(vec![("root", vv([0.0, 0.95, 0.30000000000000004]))]));
		assert_eq!(q.keys().len(), 2);
		assert!(q.flight_runs().is_empty());
		assert!(q.flight_pop("Hips 2").is_none());
		assert!(!q.socket_rim("cup"));
		assert!(q.objects_at(0).is_empty());
		assert_eq!(q.fixed(), &Value::Obj(vec![]));
		assert_eq!(q.float_limit(), 0.75);
		let hips = q.sk().ix("Hips");
		assert_eq!(q.ref_point(2, "joint:Hips"), Some(q.frames()[2].s.p[hips]));
		assert_eq!(q.ref_point(2, "bone:hips"), Some(q.frames()[2].s.p[hips]));
		assert_eq!(q.ref_point(9, "joint:Hips"), None);
		assert_eq!(q.ref_point(1, "anchor:cup"), None);
		let d = q.ref_distance(1, "joint:Hips", "joint:Head").unwrap();
		assert!(d > 0.3 && d < 1.0);
		assert!(q.ref_point(1, "landmark:mouth").is_some());
		assert_eq!(q.walk_spans(&[]), vec![]);
		assert!(q.tilt_frame(0.0, 10.0, 0.0).is_none());
		assert!(q.tilt_frame(0.0, 120.0, 0.0).is_some());
		assert_eq!(q.shape_kind(&Value::obj(vec![("renderer", Value::str("cylinder")), ("half", vv([0.1, 0.2, 0.1]))])), "cylinder");
		assert_eq!(q.bottom_points(&Value::obj(vec![("pos", vv([0.0; 3])), ("R", mv(&[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]))]), [0.1, 0.1, 0.1]).len(), 9);
		assert!(q.is_carried(&Value::obj(vec![("prop", Value::str("cup"))])));
		assert!(q.keyed_entries(&Value::Obj(vec![])).is_empty());
		assert_eq!(q.parts_of(&Value::Obj(vec![]), "cup"), Vec::<String>::new());
		assert_eq!(q.opening_of(&[Value::obj(vec![("pos", vv([0.0; 3])), ("half", vv([0.1, 0.2, 0.1]))])]), [0.0, 0.4, 0.0]);
		// the rest pose's hand is clear of the body
		let s = q.frames()[1].s.clone();
		let hit = q.limb_depth(&s, q.sk().ix("LeftHand"));
		assert!(hit.into.is_none() || hit.depth >= 0.0);
		let mut w = s.clone();
		q.wrist(&mut w, "Left", 0.0, 30.0);
		let tip = q.sk().ix("LeftHandMiddle1");
		assert!(dist(w.p[tip], s.p[tip]) > 1e-3);
	}

	#[test]
	fn diag_and_fix_round_trip() {
		let v = Value::obj(vec![("leg_miss_l", Value::Num(0.1)), ("props", Value::obj(vec![("cup", Value::obj(vec![("rim", vv([1.0, 2.0, 3.0])), ("origin", vv([0.0; 3])), ("axes", Value::obj(vec![("d", vv([1.0, 0.0, 0.0])), ("l", vv([0.0, 1.0, 0.0])), ("n", vv([0.0, 0.0, 1.0]))]))]))])), ("frame", Value::Num(3.0))]);
		let d = diag_of(&v);
		assert_eq!(d.frame, Some(3.0));
		assert_eq!(value_of(&super::super::conv::diag_js(&d)), v);
		let f = qb::Fix { candidates: vec![Rc::new(|_: &JsVal| None)], ..qb::Fix::delta("hand_l", 4.0, [0.1, 0.0, 0.0]) };
		let j = fix_value(f);
		assert_eq!(get(&j, "channel"), &Value::str("hand_l"));
		assert_eq!(fix_of(&j).candidates.len(), 1);
		assert_eq!(fix_of(&Value::obj(vec![("path", Value::str("/fix/self"))])).path.as_deref(), Some("/fix/self"));
		let g = group_of(&Value::obj(vec![("kind", Value::str("REACH")), ("subject", Value::str("hand_l")), ("count", Value::Num(2.0)), ("worstFrame", Value::Num(7.0))]));
		assert_eq!((g.kind.as_str(), g.worst_frame, g.count), ("REACH", 7, 2.0));
	}
}
