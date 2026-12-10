//! src/motion3/object-keys.js. C14. Held-object keys: spec.objects[id].keys = [{ f, pos, rot }] on a carry entry. Each key
//! is the world pose of the object's root (the group root for a group id, else the body: its base pivot, rot a
//! quaternion [x, y, z, w]) at absolute frame f, grab <= f <= release.
//!   between keys    a cubic Hermite on pos and the same in rotation-vector space on rot (squad like), Catmull-Rom
//!                   tangents through inner keys, zero at the first and last key
//!   around the span the hand blends from the plain carry into the keyed span over KEY_BLEND frames (inside
//!                   grab..release; smoothstep), so nothing jumps; keys that start within KEY_BLEND frames of the grab
//!                   with a grip off where the hand is turn the hand onto it before (hold hook approach)
//!   the object leads the hand: the compile asks the hold hook for the palm frame the keys put the grip at, palm = key o
//!                   attach^-1, and pose.rs solves the hand to it (compiler/hold.rs)
//! The object itself is still drawn in the hand (object_pose.rs): the residual is what the arm and the wrist could not
//! reach, and QA reports it (qa/key_checks.rs).
//!
//! The hook (holdHook) reads the compile result through `KeysHost`: the frames solved without (and with) the keys, the
//! time map, the baked channels, and the calls into modules on other types (seat.js seatOffset, compiler/socket-grip.js
//! graspedBy, second-hand.js). Its caches are the JS's WeakMaps on `out` (per compile: the hook's own fields) and on
//! `out.baked` (cleared when the host's baked_id changes).
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use super::carried::{carried_pose, compose, invert, is_carried, relative};
use super::compiler::hold::{hold_cost, Held, Pose3};
use super::compiler::math::{add, mat_from_quat, quat_from_mat, scale, sub, Q4, V3};
use super::compiler::pose::{side_name, Res};
use super::compiler::quat::{qconj, qdot, qexp, qlog, qmul, qnorm, qrot};
use super::compiler::skeleton::{bone_point, rest_state, Skeleton, State};
use super::edit_lanes::Pose as EPose;
use super::edit_vals::{arr, entries, get, has, m3_of, v3_of};
use super::face_lean::face_leaned;
use super::grip_choice::{between, choose_grip, thin_body, GripArgs, GripChoice, RestPose};
use super::hold_plan::{pole_plan, smooth_path, smoothed};
use super::key_aim::{key_rots, lean_pos, AimKey};
use super::scene::groups_of;
use super::seat::{between as slide, seats_in_hand, settle_at};
use crate::math as jm;
use cc_doc::json::Value;

/// Frames over which the hand blends into and out of the keyed span.
pub const KEY_BLEND: f64 = 8.0;
/// The frames a hand takes to turn into a chosen grip before its grab and out of it after its release (grip_choice.rs).
const GRAB_EASE: f64 = 12.0;
/// How far (m, deg) the grip keys put the hand on at the grab may be from where the reach brought it before the hand
/// turns onto it first.
const OFF_GRIP_M: f64 = 0.01;
const OFF_GRIP_DEG: f64 = 5.0;

fn smooth(x: f64) -> f64 {
	x * x * (3.0 - 2.0 * x)
}

/// A key as the curve reads it: its frame and key-aim.js's fields.
pub fn aim_key(k: &Value) -> AimKey {
	let num = |v: &Value| v.as_f64();
	AimKey {
		pos: v3_of(get(k, "pos")).unwrap_or([f64::NAN; 3]),
		aim: v3_of(get(k, "aim")),
		rot: match get(k, "rot").as_arr() {
			Some(a) if a.len() == 4 => Some([0, 1, 2, 3].map(|i| a[i].as_f64().unwrap_or(f64::NAN))),
			_ => None,
		},
		roll: num(get(k, "roll")),
		lean: num(get(k, "lean")),
	}
}

/// The keys of an entry sorted by f (a stable sort, as Array.prototype.sort): (f, key).
pub fn sorted_keys(o: &Value) -> Vec<(f64, &Value)> {
	let mut keys: Vec<(f64, &Value)> = arr(get(o, "keys")).iter().map(|k| (get(k, "f").as_f64().unwrap_or(f64::NAN), k)).collect();
	keys.sort_by(|a, b| crate::v3::jsv::order(a.0 - b.0));
	keys
}

/// A key curve: times (after a retime), positions, quaternions on one hemisphere (aim keys resolved), tangents, and the
/// resolved rots.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
	pub t: Vec<f64>,
	pub p: Vec<V3>,
	pub q: Vec<Q4>,
	pub m: Vec<V3>,
	pub w: Vec<V3>,
	pub rots: Vec<Q4>,
}

/// strain(t, pos, q, shoulder): the arm's cost of holding the object at frame t at { pos, R(q) }.
pub type Strain<'a> = &'a dyn Fn(f64, V3, Q4, bool) -> f64;

/// curveOf(o, map, plain, strain, top): the keys of entry o as a curve. plain(t) is the rotation the plain carry gives
/// the object at (mapped) frame t, strain (optional) the arm's cost there.
pub fn curve_of(o: &Value, map: &dyn Fn(f64) -> f64, plain: &dyn Fn(f64) -> Q4, strain: Option<Strain>, top: f64) -> Curve {
	let keys = sorted_keys(o);
	let aims: Vec<AimKey> = keys.iter().map(|(_, k)| aim_key(k)).collect();
	let t: Vec<f64> = keys.iter().map(|(f, _)| map(*f)).collect();
	let strain_of = strain.map(|st| {
		let (t, aims) = (&t, &aims);
		move |i: usize, r: Q4| st(t[i], lean_pos(&aims[i], r, top), r, aims[i].lean.is_some_and(|l| l != 0.0 && !l.is_nan()))
	});
	let rots = key_rots(&aims, &|i| plain(t[i]), strain_of.as_ref().map(|f| f as &dyn Fn(usize, Q4) -> f64));
	let p: Vec<V3> = aims.iter().enumerate().map(|(i, k)| lean_pos(k, qnorm(rots[i]), top)).collect();
	let mut q: Vec<Q4> = Vec::with_capacity(rots.len());
	for r in &rots {
		let n = qnorm(*r);
		let flip = q.last().is_some_and(|last| qdot(*last, n) < 0.0);
		q.push(if flip { n.map(|v| -v) } else { n });
	}
	let last = keys.len().saturating_sub(1);
	let rate = |i: usize| scale(qlog(qmul(qconj(q[i]), q[i + 1])), 1.0 / (t[i + 1] - t[i]));
	let tangent = |i: usize, of: &dyn Fn(usize) -> V3| {
		if i == 0 || i == last {
			[0.0, 0.0, 0.0]
		} else {
			scale(add(scale(of(i), t[i] - t[i - 1]), scale(of(i - 1), t[i + 1] - t[i])), 1.0 / (t[i + 1] - t[i - 1]))
		}
	};
	let m = (0..p.len()).map(|i| tangent(i, &|j| scale(sub(p[j + 1], p[j]), 1.0 / (t[j + 1] - t[j])))).collect();
	let w = (0..q.len()).map(|i| tangent(i, &rate)).collect();
	Curve { t, p, q, m, w, rots }
}

/// keyedPose(curve, f): the world pose the keys ask for at absolute frame f (held at the first / last key outside them).
pub fn keyed_pose(c: &Curve, f: f64) -> Pose3 {
	let n = c.t.len();
	if n == 1 || f <= c.t[0] {
		return Pose3 { pos: c.p[0], r: mat_from_quat(c.q[0]) };
	}
	if f >= c.t[n - 1] {
		return Pose3 { pos: c.p[n - 1], r: mat_from_quat(c.q[n - 1]) };
	}
	let mut i = 0;
	while f > c.t[i + 1] {
		i += 1;
	}
	let h = c.t[i + 1] - c.t[i];
	let u = (f - c.t[i]) / h;
	let u2 = u * u;
	let u3 = u2 * u;
	let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
	let h10 = u3 - 2.0 * u2 + u;
	let h01 = -2.0 * u3 + 3.0 * u2;
	let h11 = u3 - u2;
	let pos = add(add(scale(c.p[i], h00), scale(c.m[i], h * h10)), add(scale(c.p[i + 1], h01), scale(c.m[i + 1], h * h11)));
	// rotation: q_i exp(v), v a Hermite in q_i's frame from 0 to the step to q_i+1 (the end tangent turned into that frame)
	let step = qmul(qconj(c.q[i]), c.q[i + 1]);
	let d = qlog(step);
	let v = add(add(scale(d, h01), scale(c.w[i], h * h10)), scale(qrot(step, c.w[i + 1]), h * h11));
	Pose3 { pos, r: mat_from_quat(qmul(c.q[i], qexp(v))) }
}

/// leadWeight(curve, [grab, release], f): 0..1, how much the keys lead the hand at absolute frame f (1 from the first to
/// the last key). After the last key the hand eases out over KEY_BLEND frames even when the release comes sooner.
pub fn lead_weight(c: &Curve, (grab, release): (f64, f64), f: f64) -> f64 {
	let t0 = c.t[0];
	let t1 = c.t[c.t.len() - 1];
	if f < grab || f > release {
		return 0.0;
	}
	if f >= t0 && f <= t1 {
		return 1.0;
	}
	let b = if f < t0 { jm::min(KEY_BLEND, t0 - grab) } else { KEY_BLEND };
	let gap = if f < t0 { t0 - f } else { f - t1 };
	if b > 0.0 && gap < b {
		smooth(1.0 - gap / b)
	} else {
		0.0
	}
}

/// keyedEntries(spec): the keyed carry entries, [(id, entry)].
pub fn keyed_entries(spec: &Value) -> Vec<(String, Value)> {
	entries(get(spec, "objects")).iter().filter(|(_, o)| is_carried(o) && !arr(get(o, "keys")).is_empty()).map(|(k, o)| (k.clone(), o.clone())).collect()
}

/// A pose { pos, R } of a JSON value.
pub fn pose_of(v: &Value) -> Pose3 {
	Pose3 { pos: v3_of(get(v, "pos")).unwrap_or([f64::NAN; 3]), r: m3_of(get(v, "R")).unwrap_or([[f64::NAN; 3]; 3]) }
}

fn epose(p: &Pose3) -> EPose {
	EPose { pos: p.pos, r: p.r }
}

/// The second hand's grip on a carry (second-hand.js secondGrip's answer) as the hook reads it.
pub trait SecondGripView {
	/// grip.cost(r)
	fn cost(&self, r: f64) -> f64;
	/// grip.point(r)
	fn point(&self, r: f64) -> V3;
	fn softmin(&self) -> f64;
	/// gripGate(grip, roll)
	fn gate(&self, roll: f64) -> f64;
	/// grip.arm(roll).best: (th, pole)
	fn arm_best(&self, roll: f64) -> (f64, V3);
	/// grip.arm(roll).at(th): (cost, elbow, pv)
	fn arm_at(&self, roll: f64, th: f64) -> (f64, V3, V3);
}

/// What the hold hook reads of the compile (holdHook's ctx, out, solvePlain and solveLed) and the calls it makes into
/// modules on other types.
pub trait KeysHost {
	/// A solved frame's channels (solveLed(f).c).
	type C;
	type Grip: SecondGripView;
	fn sk(&self) -> &Rc<Skeleton>;
	fn spec(&self) -> &Value;
	fn scene(&self) -> &Value;
	/// out.frameCount
	fn frame_count(&self) -> f64;
	/// out.timeMap?.(f): None without a time map.
	fn time_map(&self, f: f64) -> Option<f64>;
	/// The identity of out.timeMap (0: none), for the caches the JS keys on it.
	fn map_id(&self) -> usize;
	/// The identity of out.baked, for the caches the JS keeps on it.
	fn baked_id(&self) -> usize;
	/// out.baked?.[ch]?.[f]
	fn baked(&self, ch: &str, f: f64) -> Option<f64>;
	/// solvePlain(f).s: frame f solved without the keys.
	fn solve_plain(&self, f: f64) -> Res<Rc<State>>;
	/// solveLed(f): frame f solved with the keys, the second hands left out: (s, c).
	fn solve_led(&self, f: f64) -> Res<(Rc<State>, Rc<Self::C>)>;
	/// ctx.restingAt?.(id, f) (object-pose.js restingAt).
	fn resting_at(&self, id: &str, f: f64) -> Res<Option<Pose3>>;
	/// seat.js seatOffset(sk, spec, scene, id, o, offset).
	fn seat_offset(&self, id: &str, o: &Value, offset: &Pose3) -> Pose3;
	/// compiler/socket-grip.js graspedBy(spec, scene, id, k).
	fn grasped_by(&self, id: &str, k: &str) -> bool;
	/// second-hand.js secondGrip(sk, spec, id, s, c, axis).
	fn second_grip(&self, id: &str, s: &State, c: &Self::C, axis: V3) -> Option<Self::Grip>;
	/// second-hand.js secondHold(grip, w, roll, gate, pole).
	fn second_hold(&self, grip: &Self::Grip, w: f64, roll: f64, gate: f64, pole: V3) -> Held;
}

/// A chosen grip as observations.wrist reads it: { id, hand, name, cost, today }.
#[derive(Clone, Debug, PartialEq)]
pub struct GripRow {
	pub id: String,
	pub hand: String,
	pub name: String,
	pub cost: f64,
	pub today: f64,
}

/// What a lead answers before the hold: the blend weight, the palm frame, the measure (carry o's palm frame on a pose),
/// the planned pole and whether the wrist is priced for comfort.
struct Lead {
	w: f64,
	palm: Pose3,
	pole: Option<V3>,
	comfort: bool,
}

struct Planned {
	roll: f64,
	gate: f64,
	pole: V3,
}

/// A per-bake cache (the JS's WeakMap on out.baked): its entries belong to bake `id`.
struct Baked<T> {
	id: Cell<usize>,
	map: RefCell<HashMap<String, T>>,
}
impl<T: Clone> Baked<T> {
	fn new() -> Self {
		Baked { id: Cell::new(usize::MAX), map: RefCell::new(HashMap::new()) }
	}
	fn get(&self, baked: usize, key: &str) -> Option<T> {
		if self.id.get() != baked {
			self.id.set(baked);
			self.map.borrow_mut().clear();
		}
		self.map.borrow().get(key).cloned()
	}
	fn set(&self, key: &str, v: T) {
		self.map.borrow_mut().insert(key.to_string(), v);
	}
}

/// holdHook(ctx, out, solvePlain, solveLed): the hooks a compile needs when some carry has keys (None otherwise). See the
/// module head; `lead`, `attach`, `attach_at`, `attaching`, `plain_frame`, `entry`, `carry_on`, `strain_on`, `span`,
/// `first_key`, `grips` and `curve_in` are the JS hook's members.
pub struct HoldHook<'h, H: KeysHost> {
	host: &'h H,
	held: Vec<(String, Value)>,
	seated: BTreeSet<String>,
	entries: RefCell<HashMap<String, Rc<Value>>>,
	choices: RefCell<HashMap<String, Option<Rc<GripChoice>>>>,
	attached: Baked<(Pose3, Pose3, bool)>,
	attaching: RefCell<BTreeSet<String>>,
	curves: RefCell<HashMap<String, (usize, usize, Rc<Curve>)>>,
	plans: Baked<(usize, Rc<BTreeMap<i64, V3>>)>,
	roll_plans: Baked<(usize, Rc<BTreeMap<i64, Rc<Planned>>>)>,
	off_grips: Baked<(usize, bool)>,
	planning: Cell<bool>,
}

/// holdHook(ctx, out, solvePlain, solveLed): None when no carry has keys.
pub fn hold_hook<H: KeysHost>(host: &H) -> Option<HoldHook<'_, H>> {
	let spec = host.spec();
	let held = keyed_entries(spec);
	if held.is_empty() {
		return None;
	}
	let seated = held.iter().filter(|(id, o)| seats_in_hand(spec, o, host.scene(), id)).map(|(id, _)| id.clone()).collect();
	Some(HoldHook {
		host,
		held,
		seated,
		entries: RefCell::new(HashMap::new()),
		choices: RefCell::new(HashMap::new()),
		attached: Baked::new(),
		attaching: RefCell::new(BTreeSet::new()),
		curves: RefCell::new(HashMap::new()),
		plans: Baked::new(),
		roll_plans: Baked::new(),
		off_grips: Baked::new(),
		planning: Cell::new(false),
	})
}

impl<'h, H: KeysHost> HoldHook<'h, H> {
	fn spec(&self) -> &Value {
		self.host.spec()
	}
	fn scene(&self) -> &Value {
		self.host.scene()
	}
	fn sk(&self) -> &Skeleton {
		self.host.sk()
	}
	fn o(&self, id: &str) -> &Value {
		get(get(self.spec(), "objects"), id)
	}
	fn hand_of(&self, o: &Value) -> Option<String> {
		get(get(get(self.spec(), "props"), get(o, "prop").as_str().unwrap_or_default()), "hand").as_str().map(String::from)
	}
	/// mapped(f): out.timeMap ? round(timeMap(f)) : f
	fn mapped(&self, f: f64) -> f64 {
		match self.host.time_map(f) {
			Some(t) => jm::round(t),
			None => f,
		}
	}
	/// spanIn(out, o): [grab, release] in absolute frames.
	pub fn span_in(&self, o: &Value) -> (f64, f64) {
		let grab = get(o, "grab").as_f64().unwrap_or(0.0);
		let release = match get(o, "release").as_f64() {
			Some(r) => self.mapped(r),
			None => self.host.frame_count() - 1.0,
		};
		(self.mapped(grab), release)
	}
	/// span(id)
	pub fn span(&self, id: &str) -> (f64, f64) {
		self.span_in(self.o(id))
	}
	/// plainFrame(f)
	pub fn plain_frame(&self, f: f64) -> Res<Rc<State>> {
		self.host.solve_plain(f)
	}
	/// attaching(id): the keyed offset of carry id is being taken (its grab frame solved without the keys).
	pub fn attaching(&self, id: &str) -> bool {
		self.attaching.borrow().contains(id)
	}
	fn with_attaching<T>(&self, id: &str, run: impl FnOnce() -> T) -> T {
		self.attaching.borrow_mut().insert(id.to_string());
		let out = run();
		self.attaching.borrow_mut().remove(id);
		out
	}

	/// entry(id): the entry as the compile holds it: mouth keys leaned (faceLeaned), read once per compile on the frames
	/// without keys.
	pub fn entry(&self, id: &str) -> Res<Rc<Value>> {
		if let Some(e) = self.entries.borrow().get(id) {
			return Ok(e.clone());
		}
		let top = 2.0 * half_y(self.scene(), id);
		let sk = self.sk();
		let head = sk.i("Head");
		let mouth = sk.landmarks.mouth;
		let err = RefCell::new(None);
		let leaned = face_leaned(self.o(id), top, &|f| match self.host.solve_plain(self.mapped(f)) {
			Ok(s) => bone_point(&s, head, mouth),
			Err(e) => {
				err.borrow_mut().get_or_insert(e);
				[f64::NAN; 3]
			}
		});
		if let Some(e) = err.into_inner() {
			return Err(e);
		}
		let leaned = Rc::new(leaned);
		self.entries.borrow_mut().insert(id.to_string(), leaned.clone());
		Ok(leaned)
	}

	/// palmOf(o, s): carry o's palm frame on pose s (the prop alone; seated: the origin rides the hand bone).
	fn palm_of(&self, id: &str, o: &Value, s: &State) -> Pose3 {
		carried_pose(self.sk(), self.spec(), s, &prop_only(o), self.seated.contains(id))
	}
	/// The measure a held answer carries: carry o's palm frame on a pose.
	fn measure(&self, id: &str, o: &Value) -> Box<dyn Fn(&State) -> Pose3> {
		let sk = self.host.sk().clone();
		let prop = get(o, "prop").as_str().unwrap_or_default().to_string();
		let spec = Value::obj(vec![("props", Value::obj(vec![(prop.as_str(), get(get(self.spec(), "props"), &prop).clone())]))]);
		let o = prop_only(o);
		let seated = self.seated.contains(id);
		Box::new(move |s: &State| carried_pose(&sk, &spec, s, &o, seated))
	}

	/// restAt(id, f): ctx.restingAt ?? the scene pose ?? the group's.
	fn rest_at(&self, id: &str, f: f64) -> Res<Option<RestPose>> {
		if let Some(p) = self.host.resting_at(id, f)? {
			return Ok(Some(RestPose { pose: p, half: None }));
		}
		Ok(scene_rest(self.scene(), id))
	}

	/// chosen(id): the grip a keyed carry of a thin body whose grip is free keeps (grip_choice.rs), chosen once per compile.
	fn chosen(&self, id: &str) -> Res<Option<Rc<GripChoice>>> {
		if let Some(c) = self.choices.borrow().get(id) {
			return Ok(c.clone());
		}
		self.choices.borrow_mut().insert(id.to_string(), None);
		let (spec, scene, o) = (self.spec(), self.scene(), self.o(id));
		let Some(k) = self.hand_of(o).filter(|k| !k.is_empty()) else { return Ok(None) };
		let grab = self.span_in(o).0;
		let free = !has(o, "at")
			&& !has(o, "along")
			&& (has(o, "grab") || get(get(scene, "objects"), id).is_null())
			&& thin_body(scene, id)
			&& !arr(get(spec, "fits")).iter().any(|fit| get(fit, "side").as_str() == Some(k.as_str()) && get(fit, "orient") == &Value::Bool(false))
			&& !self.host.grasped_by(id, &k)
			&& !["wtwist", "wflex"].iter().any(|ch| self.host.baked(&format!("{ch}_{k}"), grab).unwrap_or(0.0).abs() > 1e-3)
			// keys that start after the grab: the body rides the hand from where it rests, which only today's grip meets
			&& self.mapped(arr(get(o, "keys")).iter().map(|key| get(key, "f").as_f64().unwrap_or(f64::NAN)).fold(f64::INFINITY, jm::min)) <= grab;
		if !free {
			return Ok(None);
		}
		let entry = self.entry(id)?;
		let rest = self.rest_at(id, grab)?;
		let picked = self.with_attaching(id, || {
			choose_grip(GripArgs {
				sk: self.sk(),
				o: &entry,
				side: side_name(&k),
				grab,
				rest: rest.as_ref(),
				plain: &|f| self.host.solve_plain(f),
				palm_of: &|s| self.palm_of(id, o, s),
				map: &|f| self.mapped(f),
			})
		})?;
		let picked = Rc::new(picked);
		self.choices.borrow_mut().insert(id.to_string(), Some(picked.clone()));
		Ok(Some(picked))
	}

	/// attach(id) with the offset taken at the grab and whether the object slides into its seat from it.
	fn attached(&self, id: &str) -> Res<(Pose3, Pose3, bool)> {
		let baked = self.host.baked_id();
		if let Some(a) = self.attached.get(baked, id) {
			return Ok(a);
		}
		let (spec, scene, o) = (self.spec(), self.scene(), self.o(id));
		let seated = self.seated.contains(id);
		if let Some(picked) = self.chosen(id)?.filter(|p| p.name != "today") {
			let a = if seated { self.host.seat_offset(id, o, &picked.offset) } else { picked.offset };
			let v = (a, picked.offset, seated);
			self.attached.set(id, v);
			return Ok(v);
		}
		let scene_entry = get(get(scene, "objects"), id);
		let group = groups_of(scene);
		let rest = if scene_entry.is_null() { get(&group, id) } else { scene_entry };
		let is_group = scene_entry.is_null() && !rest.is_null();
		let keeps = !has(o, "at") && !has(o, "along") && (is_group || has(o, "grab"));
		// the grab frame solved without the keys: a left hand anchored on id reads it there (object-pose.js), where this
		// offset puts it
		let grab = self.span_in(o).0;
		let s = if keeps { self.with_attaching(id, || self.host.solve_plain(grab))? } else { Rc::new(rest_state(self.sk())) };
		let at = if keeps {
			match self.host.resting_at(id, grab)? {
				Some(p) => p,
				None => pose_of(rest),
			}
		} else {
			carried_pose(self.sk(), spec, &s, o, false)
		};
		let taken = relative(&self.palm_of(id, o, &s), &at);
		let slides = keeps && seated;
		let a = if slides { self.host.seat_offset(id, o, &taken) } else { taken };
		let v = (a, taken, slides);
		self.attached.set(id, v);
		Ok(v)
	}

	/// attach(id): the object in the palm frame (the plain carry's offset: at/along, or the grab-frame offset solved
	/// without the keys, or a chosen grip).
	pub fn attach(&self, id: &str) -> Res<Pose3> {
		Ok(self.attached(id)?.0)
	}

	/// attachAt(id, f): on the grasp path a keyed carry's hand slides from where it took the object into its seat over
	/// the settle (seat.js).
	pub fn attach_at(&self, id: &str, f: Option<f64>) -> Res<Pose3> {
		let (a, taken, slides) = self.attached(id)?;
		match f {
			Some(f) if slides => {
				let p = slide(&epose(&taken), &epose(&a), settle_at(self.span_in(self.o(id)).0, f));
				Ok(Pose3 { pos: p.pos, r: p.r })
			}
			_ => Ok(a),
		}
	}

	/// carryOn(id, s): where the plain carry holds id on pose s (where an aim key turns from).
	pub fn carry_on(&self, id: &str, s: &State) -> Res<Pose3> {
		Ok(compose(&self.palm_of(id, self.o(id), s), &self.attach(id)?))
	}

	/// strainOn(id, s, pose, opts): the arm's cost of holding id at world pose `pose` on pose s.
	pub fn strain_on(&self, id: &str, s: &State, pose: &Pose3, shoulder: bool) -> Res<f64> {
		let o = self.o(id);
		let side = side_name(&self.hand_of(o).unwrap_or_default());
		Ok(hold_cost(self.sk(), s, side, &compose(pose, &invert(&self.attach(id)?)), &self.palm_of(id, o, s), shoulder))
	}

	/// curveIn(out, id): the key curve of spec.objects[id] (cached per time map and baked channels).
	pub fn curve_in(&self, id: &str) -> Res<Rc<Curve>> {
		let (map, baked) = (self.host.map_id(), self.host.baked_id());
		if let Some((m, b, c)) = self.curves.borrow().get(id) {
			if *m == map && *b == baked {
				return Ok(c.clone());
			}
		}
		let solved: RefCell<HashMap<i64, Rc<State>>> = RefCell::new(HashMap::new());
		let err: RefCell<Option<String>> = RefCell::new(None);
		let at = |t: f64| -> Option<Rc<State>> {
			let f = jm::round(t) as i64;
			if let Some(s) = solved.borrow().get(&f) {
				return Some(s.clone());
			}
			match self.host.solve_plain(f as f64) {
				Ok(s) => {
					solved.borrow_mut().insert(f, s.clone());
					Some(s)
				}
				Err(e) => {
					err.borrow_mut().get_or_insert(e);
					None
				}
			}
		};
		let keep = |r: Res<Q4>| r.unwrap_or_else(|e| {
			err.borrow_mut().get_or_insert(e);
			[f64::NAN; 4]
		});
		let plain = |t: f64| match at(t) {
			Some(s) => keep(self.carry_on(id, &s).map(|p| quat_from_mat(&p.r))),
			None => [f64::NAN; 4],
		};
		let strain = |t: f64, pos: V3, q: Q4, shoulder: bool| match at(t) {
			Some(s) => self.strain_on(id, &s, &Pose3 { pos, r: mat_from_quat(q) }, shoulder).unwrap_or_else(|e| {
				err.borrow_mut().get_or_insert(e);
				f64::NAN
			}),
			None => f64::NAN,
		};
		let entry = self.entry(id)?;
		let top = 2.0 * half_y(self.scene(), id);
		let curve = curve_of(&entry, &|f| self.host.time_map(f).unwrap_or(f), &plain, Some(&strain), top);
		if let Some(e) = err.into_inner() {
			return Err(e);
		}
		let curve = Rc::new(curve);
		self.curves.borrow_mut().insert(id.to_string(), (map, baked, curve.clone()));
		Ok(curve)
	}

	/// heldAt(id, o, f): what the keys ask of the holding hand at f, or None.
	fn held_at(&self, id: &str, o: &Value, f: f64) -> Res<Option<Lead>> {
		let curve = self.curve_in(id)?;
		let w = lead_weight(&curve, self.span_in(o), f);
		if w <= 0.0 {
			return Ok(None);
		}
		let palm = compose(&keyed_pose(&curve, f), &invert(&self.attach_at(id, Some(f))?));
		let entry = self.entry(id)?;
		let comfort = arr(get(&entry, "keys")).iter().any(|k| get(k, "lean").as_f64().is_some_and(|l| l > 0.0));
		Ok(Some(Lead { w, palm, pole: None, comfort }))
	}

	/// planOf(id, o): the elbow's planned path over the frames the keys lead (hold-plan.js), once per bake and time map.
	fn plan_of(&self, id: &str, o: &Value) -> Res<Rc<BTreeMap<i64, V3>>> {
		let map = self.host.map_id();
		if let Some((m, plan)) = self.plans.get(self.host.baked_id(), id) {
			if m == map {
				return Ok(plan);
			}
		}
		let (grab, release) = self.span_in(o);
		let curve = self.curve_in(id)?;
		let mut frames = Vec::new();
		let mut f = jm::max(0.0, grab);
		while f <= jm::min(self.host.frame_count() - 1.0, release) {
			if lead_weight(&curve, (grab, release), f) > 0.0 {
				frames.push(f as i64);
			}
			f += 1.0;
		}
		let side = side_name(&self.hand_of(o).unwrap_or_default());
		let plan = pole_plan(self.sk(), side, &frames, &mut |f| {
			let s = self.host.solve_plain(f as f64)?;
			let held = self.held_at(id, o, f as f64)?.map(|l| self.to_held(id, o, l));
			// the frames listed are the ones the keys lead: the hand holds something on each
			Ok((s, held.ok_or_else(|| "object-keys: no hold on a led frame".to_string())?))
		})?;
		let plan = Rc::new(plan);
		self.plans.set(id, (map, plan.clone()));
		Ok(plan)
	}

	fn to_held(&self, id: &str, o: &Value, l: Lead) -> Held {
		Held { w: l.w, palm: l.palm, measure: self.measure(id, o), pole: l.pole, second: None, pin: None, comfort: l.comfort }
	}

	/// gripAt(id, s, c): the second hand's grip on carry id on a pose (second-hand.js), about the object's +Y.
	fn grip_at(&self, id: &str, s: &State, c: &H::C) -> Res<Option<H::Grip>> {
		let r = self.carry_on(id, s)?.r;
		Ok(self.host.second_grip(id, s, c, [r[0][1], r[1][1], r[2][1]]))
	}

	/// rollsOf(id, o): the second hand's roll, gate and pole over the frames the keys lead, planned like the elbow.
	fn rolls_of(&self, id: &str, o: &Value) -> Res<Rc<BTreeMap<i64, Rc<Planned>>>> {
		let map = self.host.map_id();
		if let Some((m, plan)) = self.roll_plans.get(self.host.baked_id(), id) {
			if m == map {
				return Ok(plan);
			}
		}
		let (grab, release) = self.span_in(o);
		let mut plan: BTreeMap<i64, Rc<Planned>> = BTreeMap::new();
		self.planning.set(true);
		let mut run: Vec<(i64, H::Grip)> = Vec::new();
		let flush = |run: &mut Vec<(i64, H::Grip)>, plan: &mut BTreeMap<i64, Rc<Planned>>| {
			let x0: Vec<f64> = run.iter().map(|g| g.1.softmin()).collect();
			let x = smooth_path(&|i, r| run[i].1.cost(r), &|i, r| run[i].1.point(r), &x0, None);
			let gate = smoothed(&run.iter().enumerate().map(|(i, g)| g.1.gate(x[i])).collect::<Vec<_>>());
			// then its elbow's path at those rolls, like the holding elbow's (hold-plan.js)
			let t0: Vec<f64> = run.iter().enumerate().map(|(i, g)| g.1.arm_best(x[i]).0).collect();
			let th = smooth_path(&|i, t| run[i].1.arm_at(x[i], t).0, &|i, t| run[i].1.arm_at(x[i], t).1, &t0, None);
			for (i, g) in run.iter().enumerate() {
				plan.insert(g.0, Rc::new(Planned { roll: x[i], gate: gate[i], pole: g.1.arm_at(x[i], th[i]).2 }));
			}
			run.clear();
		};
		let result = (|| -> Res<()> {
			let curve = self.curve_in(id)?;
			let mut f = jm::max(0.0, grab);
			while f <= jm::min(self.host.frame_count() - 1.0, release) {
				let grip = if lead_weight(&curve, (grab, release), f) > 0.0 {
					let (s, c) = self.host.solve_led(f)?;
					self.grip_at(id, &s, &c)?
				} else {
					None
				};
				match grip {
					Some(g) => run.push((f as i64, g)),
					None if !run.is_empty() => flush(&mut run, &mut plan),
					None => {}
				}
				f += 1.0;
			}
			if !run.is_empty() {
				flush(&mut run, &mut plan);
			}
			Ok(())
		})();
		self.planning.set(false);
		result?;
		let plan = Rc::new(plan);
		self.roll_plans.set(id, (map, plan.clone()));
		Ok(plan)
	}

	/// gripAround(id, o, f): around its keys the hand holds a chosen grip: it turns into it over the GRAB_EASE frames
	/// before the grab, holds it from the grab until the keys lead, keeps it on the body where the last key left it, and
	/// turns out of it over the GRAB_EASE frames after the release.
	fn grip_around(&self, id: &str, o: &Value, f: f64) -> Res<Option<Lead>> {
		let Some(pick) = self.chosen(id)?.filter(|p| p.name != "today") else { return Ok(None) };
		let curve = self.curve_in(id)?;
		let (t0, t1) = (curve.t[0], curve.t[curve.t.len() - 1]);
		let (grab, release) = self.span_in(o);
		if f >= t0 && f <= t1 {
			return Ok(None);
		}
		let end = if f < t0 { t0 } else { t1 };
		let on = keyed_pose(&curve, end);
		let grip = compose(&on, &invert(&pick.offset));
		let pole = self.plan_of(id, o)?.get(&fk(jm::round(end))).copied();
		if f < grab || f > release {
			let w = smooth(jm::max(0.0, 1.0 - (if f < grab { grab - f } else { f - release }) / GRAB_EASE));
			return Ok(if w > 1e-3 { Some(Lead { w, palm: grip, pole, comfort: false }) } else { None });
		}
		let palm = match self.held_at(id, o, f)? {
			Some(h) => Pose3 { pos: add(scale(grip.pos, 1.0 - h.w), scale(h.palm.pos, h.w)), r: between(&grip.r, &h.palm.r, h.w) },
			None => grip,
		};
		Ok(Some(Lead { w: 1.0, palm, pole, comfort: false }))
	}

	/// offGrip(id, o, grip): the grip the first key puts the hand on is off where the reach would bring it (OFF_GRIP).
	fn off_grip(&self, id: &str, o: &Value, grip: &Pose3) -> Res<bool> {
		let map = self.host.map_id();
		if let Some((m, off)) = self.off_grips.get(self.host.baked_id(), id) {
			if m == map {
				return Ok(off);
			}
		}
		let f = jm::max(self.span_in(o).0, jm::round(self.curve_in(id)?.t[0]));
		let s = self.with_attaching(id, || self.host.solve_plain(f))?;
		let palm = self.palm_of(id, o, &s);
		let turn = relative(&palm, grip).r;
		let deg = (jm::acos(jm::min(1.0, jm::max(-1.0, (turn[0][0] + turn[1][1] + turn[2][2] - 1.0) / 2.0))) * 180.0) / jm::PI;
		let d = sub(grip.pos, palm.pos);
		let off = jm::hypot3(d[0], d[1], d[2]) > OFF_GRIP_M || deg > OFF_GRIP_DEG;
		self.off_grips.set(id, (map, off));
		Ok(off)
	}

	/// approach(id, o, f): keys that lead from the grab frame, or from fewer than KEY_BLEND frames after it, with a grip
	/// off where the hand would be: the hand turns onto it over the GRAB_EASE frames up to the first key.
	fn approach(&self, id: &str, o: &Value, f: f64) -> Res<Option<Lead>> {
		let curve = self.curve_in(id)?;
		let (grab, release) = self.span_in(o);
		let t0 = jm::max(grab, jm::round(curve.t[0]));
		if !(f < t0 && f >= t0 - GRAB_EASE) || t0 - grab >= KEY_BLEND || t0 > release {
			return Ok(None);
		}
		let grip = compose(&keyed_pose(&curve, t0), &invert(&self.attach(id)?));
		if !self.off_grip(id, o, &grip)? {
			return Ok(None);
		}
		let w = smooth(1.0 - (t0 - f) / GRAB_EASE);
		if w <= 1e-3 {
			return Ok(None);
		}
		let pole = self.plan_of(id, o)?.get(&fk(t0)).copied();
		Ok(Some(Lead { w, palm: grip, pole, comfort: false }))
	}

	/// pastRelease(id, o, f): a release within KEY_BLEND frames of the last key: (curve, release, w).
	fn past_release(&self, id: &str, o: &Value, f: f64) -> Res<Option<(Rc<Curve>, f64, f64)>> {
		let curve = self.curve_in(id)?;
		let t1 = curve.t[curve.t.len() - 1];
		let release = self.span_in(o).1;
		Ok(if f > release && f - t1 < KEY_BLEND { Some((curve, release, smooth(1.0 - (f - t1) / KEY_BLEND))) } else { None })
	}

	fn ease_out(&self, id: &str, o: &Value, f: f64) -> Res<Option<Lead>> {
		let Some((curve, release, w)) = self.past_release(id, o, f)? else { return Ok(None) };
		let palm = compose(&keyed_pose(&curve, release), &invert(&self.attach(id)?));
		let pole = self.plan_of(id, o)?.get(&fk(release)).copied();
		Ok(Some(Lead { w, palm, pole, comfort: false }))
	}

	/// lead(k, f, s, c): what the keys ask of hand k at frame f (the holding hand follows its keys; a left hand anchored
	/// to a carry the right hand holds grips it too), or None.
	pub fn lead(&self, k: &str, f: f64, s: Option<&State>, c: Option<&H::C>) -> Res<Option<Held>> {
		for (id, o) in &self.held {
			let holds = self.hand_of(o).as_deref() == Some(k);
			if holds {
				let pre = match self.grip_around(id, o, f)? {
					Some(l) => Some(l),
					None => match self.approach(id, o, f)? {
						Some(l) => Some(l),
						None => self.ease_out(id, o, f)?,
					},
				};
				if let Some(l) = pre {
					return Ok(Some(self.to_held(id, o, l)));
				}
				if let Some(mut h) = self.held_at(id, o, f)? {
					h.pole = self.plan_of(id, o)?.get(&fk(f)).copied();
					return Ok(Some(self.to_held(id, o, h)));
				}
			}
			let (Some(s), true, false) = (s, k == "l", self.planning.get()) else { continue };
			let after = self.past_release(id, o, f)?;
			let curve = self.curve_in(id)?;
			let lw = lead_weight(&curve, self.span_in(o), f);
			let w = if lw != 0.0 && !lw.is_nan() { lw } else { after.as_ref().map(|a| a.2).unwrap_or(0.0) };
			let grip = match (w > 0.0, c) {
				(true, Some(c)) => self.grip_at(id, s, c)?,
				_ => None,
			};
			let Some(grip) = grip else { continue };
			let at = after.as_ref().map(|a| a.1).unwrap_or(f);
			let planned = self.rolls_of(id, o)?.get(&fk(at)).cloned();
			let roll = planned.as_ref().map(|p| p.roll).unwrap_or_else(|| grip.softmin());
			let gate = planned.as_ref().map(|p| p.gate).unwrap_or_else(|| grip.gate(roll));
			let pole = planned.as_ref().map(|p| p.pole).unwrap_or_else(|| grip.arm_best(roll).1);
			return Ok(Some(self.host.second_hold(&grip, w, roll, gate, pole)));
		}
		Ok(None)
	}

	/// firstKey(id): the frame of carry id's first key, after a retime.
	pub fn first_key(&self, id: &str) -> f64 {
		let t = arr(get(self.o(id), "keys")).iter().map(|k| get(k, "f").as_f64().unwrap_or(f64::NAN)).fold(f64::INFINITY, jm::min);
		self.mapped(t)
	}

	/// grips(): the grips chosen for keyed carries (observations.wrist reads them).
	pub fn grips(&self) -> Res<Vec<GripRow>> {
		let mut out = Vec::new();
		for (id, o) in &self.held {
			if let Some(p) = self.chosen(id)? {
				out.push(GripRow { id: id.clone(), hand: self.hand_of(o).unwrap_or_default(), name: p.name.clone(), cost: p.cost, today: p.today });
			}
		}
		Ok(out)
	}
}

/// A frame as a plan's key (a Map's number key): a frame that is no integer finds nothing.
fn fk(f: f64) -> i64 {
	if f.fract() == 0.0 && f.is_finite() {
		f as i64
	} else {
		i64::MIN
	}
}

/// { prop: o.prop }
fn prop_only(o: &Value) -> Value {
	Value::obj(vec![("prop", get(o, "prop").clone())])
}

/// scene.objects[id].half[1], 0 when the scene has no such body.
fn half_y(scene: &Value, id: &str) -> f64 {
	get(get(get(scene, "objects"), id), "half").as_arr().and_then(|h| h.get(1)).and_then(Value::as_f64).unwrap_or(0.0)
}

/// The scene pose of a body (with its half sizes) or a group root, or None.
pub fn scene_rest(scene: &Value, id: &str) -> Option<RestPose> {
	let e = get(get(scene, "objects"), id);
	if !e.is_null() {
		return Some(RestPose { pose: pose_of(e), half: v3_of(get(e, "half")) });
	}
	let groups = groups_of(scene);
	let g = get(&groups, id);
	(!g.is_null()).then(|| RestPose { pose: pose_of(g), half: None })
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn q_close(a: Q4, b: Q4) -> bool {
		(0..4).all(|i| (a[i] - b[i]).abs() < 1e-9)
	}

	#[test]
	fn curve_through_rot_keys() {
		let o = parse(r#"{"keys":[{"f":20,"pos":[0,1,0],"rot":[0,0,0,1]},{"f":0,"pos":[0,0,0],"rot":[0,0,0,1]},{"f":10,"pos":[1,0,0],"rot":[0,0.7071067811865476,0,0.7071067811865476]}]}"#).unwrap();
		let c = curve_of(&o, &|f| f, &|_| [0.0, 0.0, 0.0, 1.0], None, 0.0);
		assert_eq!(c.t, vec![0.0, 10.0, 20.0]);
		// the ends hold their keys, the middle key is met, the tangent at the ends is zero
		let a = keyed_pose(&c, -5.0);
		assert_eq!(a.pos, [0.0, 0.0, 0.0]);
		let m = keyed_pose(&c, 10.0);
		assert!((m.pos[0] - 1.0).abs() < 1e-12 && m.pos[1].abs() < 1e-12);
		assert!(q_close(quat_from_mat(&m.r), [0.0, 0.7071067811865476, 0.0, 0.7071067811865476]));
		assert_eq!(c.m[0], [0.0; 3]);
		// Catmull-Rom tangent through the middle key: the mean slope
		assert!((c.m[1][0] - 0.0).abs() < 1e-12 && (c.m[1][1] - 0.05).abs() < 1e-12);
		let e = keyed_pose(&c, 25.0);
		assert_eq!(e.pos, [0.0, 1.0, 0.0]);
	}

	#[test]
	fn lead_weight_blends() {
		let c = Curve { t: vec![10.0, 20.0], p: vec![[0.0; 3]; 2], q: vec![[0.0, 0.0, 0.0, 1.0]; 2], m: vec![[0.0; 3]; 2], w: vec![[0.0; 3]; 2], rots: vec![] };
		assert_eq!(lead_weight(&c, (0.0, 30.0), 15.0), 1.0);
		assert_eq!(lead_weight(&c, (0.0, 30.0), 40.0), 0.0);
		// 4 frames before the first key with a full blend: smooth(1 - 4/8)
		assert_eq!(lead_weight(&c, (0.0, 30.0), 6.0), 0.5);
		// a grab 2 frames before the first key blends over those 2
		assert_eq!(lead_weight(&c, (8.0, 30.0), 9.0), 0.5);
		assert_eq!(lead_weight(&c, (0.0, 30.0), 28.0), 0.0);
	}

	#[test]
	fn keyed_entries_are_carries_with_keys() {
		let spec = parse(r#"{"objects":{"a":{"prop":"p","keys":[{"f":0}]},"b":{"prop":"p"},"c":{"keys":[{"f":0}]}}}"#).unwrap();
		let k = keyed_entries(&spec);
		assert_eq!(k.len(), 1);
		assert_eq!(k[0].0, "a");
	}
}
