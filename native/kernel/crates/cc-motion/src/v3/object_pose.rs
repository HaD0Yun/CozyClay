//! src/motion3/object-pose.js. C3. Where a scene object or a group is at a frame: the one place refs, probes, goals, the
//! timeline, the take and QA read object poses from.
//!
//! The group (an Empty) is the unit. spec.objects[id] may name a body or a group:
//!   hinge  { pivot, axis, channel }   turns the record by a keyed angle
//!   carry  { prop, grab?, release?, at?, along?, visible?, level? } the record rides prop `prop`'s hand
//!   switch { visible?, level? }       moves nothing
//!   f < grab              the scene pose (or where a fall before the grab left it)
//!   grab <= f <= release  follows the prop's hand; without at/along it keeps the transform it had against the palm axes
//!                         at grab (no jump); at/along pin an offset
//!   f > release           frozen at the release pose; let go over a body that moves on its own, it rides that body's
//!                         mover from the release on (rider_of); a fall from the release on moves it (free_motion.rs)
//!   keys (object_keys.rs): the object leads and the hand follows; the object is still drawn in the hand
//!   follow { follow, offset?, aim? }  rides a point of the body every frame (follow.rs)
//!   free   { keys?, fall? }           moves on its own (free_motion.rs)
//!
//! `PoseOut` is what these functions read of a compile result (`out`): its context, frames, time map, the scene bodies
//! by frame (ctx.objectsAt), the keyed carries' hook (ctx.hold) and the calls into modules on other types (seat.js
//! seatOffset, refs.js refPoint, bones resolveBone). The JS's WeakMap caches on `out` and on each solved frame live in
//! the `PoseCache` the out holds.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::carried::{carried_pose, compose, is_carried, is_follow, moves_record, relative};
use super::compiler::hold::Pose3;
use super::compiler::math::{add, V3};
use super::compiler::pose::Res;
use super::compiler::skeleton::{Skeleton, State};
use super::compiler::spring::{spring_length, spring_opts, spring_rest, spring_step, swing_of, swung_pose, SpringState};
use super::edit_lanes::{Lanes, Pose as EPose};
use super::edit_vals::{arr, entries, get, has};
use super::follow::follow_pose;
use super::free_motion::{after_release, before_grab, corners, falls_after, free_pose_at, free_swung_at, is_free, parts_in, release_fall, rest_of, top_of, under, BoxPose, FreeCache, FreeCtx, TOUCH};
use super::object_keys::pose_of;
use super::scene::groups_of;
use super::seat::{between, seats_in_hand, settle_at};
use crate::math as jm;
use cc_doc::json::Value;

/// The caches object-pose keeps per compile result: frames solved on demand, carried poses per solved frame, riders and
/// spring walks.
#[derive(Default)]
pub struct PoseCache {
	solved: RefCell<HashMap<i64, Rc<State>>>,
	poses: RefCell<HashMap<(usize, String), (Rc<State>, Pose3)>>,
	riders: RefCell<HashMap<String, Option<String>>>,
	springs: RefCell<HashMap<String, Springs>>,
}

struct Springs {
	states: Vec<SpringState>,
	keys: Vec<Option<Rc<State>>>,
	length: f64,
}

/// What object-pose reads of a compile result.
pub trait PoseOut {
	type L: Lanes;
	fn lanes(&self) -> &Self::L;
	fn sk(&self) -> &Skeleton;
	/// out.ctx.spec (the expanded spec)
	fn spec(&self) -> &Value;
	/// out.ctx.scene
	fn scene(&self) -> &Value;
	/// out.f0 ?? 0
	fn f0(&self) -> i64;
	/// out.frames[i]?.s (i from f0), None past the window or a frame not solved yet.
	fn frame(&self, i: i64) -> Option<Rc<State>>;
	/// out.frames.length
	fn frames_len(&self) -> usize;
	/// out.frameCount
	fn frame_count(&self) -> f64;
	/// out.fps (None: undefined)
	fn fps(&self) -> Option<f64>;
	/// out.timeMap as a function, None without one.
	fn time_map(&self) -> Option<&dyn Fn(f64) -> f64>;
	/// The identity of out.timeMap (0: none), for the caches the JS keys on it.
	fn map_id(&self) -> usize;
	/// solveFrame(out.ctx, channelsAt(out.baked, f), f).s: frame f solved outside the window.
	fn solve_frame(&self, f: i64) -> Res<Rc<State>>;
	/// out.ctx.objectsAt(f)[id]: a scene body where it is at frame f (None: undefined).
	fn objects_at(&self, f: i64, id: &str) -> Option<Pose3>;
	/// out.ctx.hold is set (some carry has keys).
	fn has_hold(&self) -> bool;
	/// out.ctx.hold.attaching(id)
	fn hold_attaching(&self, id: &str) -> bool;
	/// out.ctx.hold.attachAt(id, f)
	fn hold_attach_at(&self, id: &str, f: f64) -> Res<Pose3>;
	/// seat.js seatOffset(sk, spec, scene, id, o, offset)
	fn seat_offset(&self, id: &str, o: &Value, offset: &Pose3) -> Pose3;
	/// refs.js refPoint(out, f, ref); `now`: frame f is this pose (follow.js's { ...out, f0: f, frames: [now] }).
	fn ref_point(&self, f: i64, r: &str, now: Option<&State>) -> Option<V3>;
	/// resolveBone(sk, name).bone
	fn resolve_bone(&self, name: &str) -> Option<String>;
	/// free-motion's caches for this spec and scene.
	fn free_cache(&self) -> &FreeCache;
	/// object-pose's caches for this compile result.
	fn pose_cache(&self) -> &PoseCache;
}

/// partsOf(scene, id): body ids that make up `id` ([id] and the bodies parented under it; every body under a group;
/// [] when the scene knows no such id).
pub fn parts_of(scene: &Value, id: &str) -> Vec<String> {
	parts_in(scene, id)
}

/// inHandAt(o, f): spec.objects entry o holds its record in a hand at absolute frame f.
pub fn in_hand_at(o: &Value, f: f64) -> bool {
	is_carried(o) && f >= get(o, "grab").as_f64().unwrap_or(0.0) && get(o, "release").as_f64().map_or(true, |r| f <= r)
}

/// moverOf(spec, scene, id): the spec.objects key that moves body or group `id`: itself or its nearest group with a
/// carry, follow or hinge entry, or None.
pub fn mover_of(spec: &Value, scene: &Value, id: &str) -> Option<String> {
	let e = get(get(scene, "objects"), id);
	let groups = groups_of(scene);
	let ancestors = if has(e, "ancestors") { arr(get(e, "ancestors")).to_vec() } else { arr(get(get(&groups, id), "ancestors")).to_vec() };
	let objects = get(spec, "objects");
	std::iter::once(id.to_string()).chain(ancestors.iter().filter_map(|a| a.as_str().map(String::from))).find(|k| moves_record(get(objects, k)))
}

fn map_frame<O: PoseOut>(out: &O, f: f64) -> f64 {
	match out.time_map() {
		Some(m) => jm::round(m(f)),
		None => f,
	}
}

/// spanOf(out, o): [grab, release] of a carried entry in absolute frames of `out` (after a retime).
pub fn span_of<O: PoseOut>(out: &O, o: &Value) -> (f64, f64) {
	let release = match get(o, "release").as_f64() {
		Some(r) => map_frame(out, r),
		None => out.frame_count() - 1.0,
	};
	(map_frame(out, get(o, "grab").as_f64().unwrap_or(0.0)), release)
}

/// keepsOffset: without at/along a grabbed body, and a group, keeps its grab-frame palm offset.
fn keeps_offset(scene: &Value, id: &str, o: &Value) -> bool {
	let groups = groups_of(scene);
	!has(o, "at") && !has(o, "along") && ((get(get(scene, "objects"), id).is_null() && !get(&groups, id).is_null()) || has(o, "grab"))
}

/// freeCtx(out): what free_motion.rs reads of a compile result.
fn free_ctx<O: PoseOut>(out: &O) -> FreeCtx<'_, O::L> {
	FreeCtx { l: out.lanes(), spec: out.spec(), scene: out.scene(), time_map: out.time_map(), map_id: out.map_id(), cache: out.free_cache() }
}

const NAN_POSE: Pose3 = Pose3 { pos: [f64::NAN; 3], r: [[f64::NAN; 3]; 3] };

fn rest_pose(scene: &Value, id: &str) -> Option<Pose3> {
	rest_of(scene, id)
}

/// restingAt(out, id, f): where a carried body or group `id` (or a part of one) rests at absolute f before its grab, and
/// where the hand took it from after: its scene pose, or where a fall before the grab left it. None when no carry moves
/// it.
pub fn resting_at<O: PoseOut>(out: &O, id: &str, f: f64) -> Option<Pose3> {
	let (spec, scene) = (out.spec(), out.scene());
	let mover = mover_of(spec, scene, id)?;
	let o = get(get(spec, "objects"), &mover);
	if !is_carried(o) {
		return None;
	}
	let root = before_grab(&free_ctx(out), &mover, o, f, span_of(out, o).0)?;
	Some(if mover == id { root } else { compose(&root, &relative(&rest_pose(scene, &mover).unwrap_or(NAN_POSE), &rest_pose(scene, id).unwrap_or(NAN_POSE))) })
}

/// riderOf(out, id): the spec.objects key a carry `id` rides after its release: the key that moves the highest body
/// under the record's centre at the release frame, when that key moves on its own (keys, a fall or a hinge) and is not
/// the record itself. None when the carry falls after its release, is never let go, or nothing under it moves.
pub fn rider_of<O: PoseOut>(out: &O, id: &str) -> Res<Option<String>> {
	if let Some(r) = out.pose_cache().riders.borrow().get(id) {
		return Ok(r.clone());
	}
	let (spec, scene) = (out.spec(), out.scene());
	let o = get(get(spec, "objects"), id);
	let rest = rest_pose(scene, id);
	let parts = parts_of(scene, id);
	let mut best: Option<(String, f64)> = None;
	if let (true, true, Some(rest), false) = (is_carried(o), has(o, "release"), rest, parts.is_empty()) {
		let release = span_of(out, o).1;
		if release < out.frame_count() - 1.0 && !falls_after(&free_ctx(out), o, release) {
			let at = carried_at(out, id, o, release)?;
			let pts: Vec<V3> = parts
				.iter()
				.flat_map(|p| {
					let e = get(get(scene, "objects"), p);
					let q = compose(&at, &relative(&rest, &pose_of(e)));
					corners(&BoxPose { pos: q.pos, r: q.r, half: BoxPose::of(e).half })
				})
				.collect();
			let low = jm::min_of(&pts.iter().map(|p| p[1]).collect::<Vec<_>>());
			let c = pts.iter().fold([0.0, 0.0, 0.0], |a, p| add(a, *p)).map(|v| v / pts.len() as f64);
			for (k, body) in entries(get(scene, "objects")) {
				let mover = if parts.contains(k) { None } else { mover_of(spec, scene, k) };
				let Some(mover) = mover else { continue };
				let entry = get(get(spec, "objects"), &mover);
				if mover == id || is_carried(entry) || is_follow(entry) {
					continue;
				}
				let Some(pose) = object_pose_at(out, k, release, None)? else { continue };
				let b = BoxPose { pos: pose.pos, r: pose.r, half: BoxPose::of(body).half };
				let top = top_of(&b);
				if under(&b, c) && top <= low + TOUCH && best.as_ref().map_or(true, |x| top > x.1) {
					best = Some((mover, top));
				}
			}
		}
	}
	let r = best.map(|b| b.0);
	out.pose_cache().riders.borrow_mut().insert(id.to_string(), r.clone());
	Ok(r)
}

/// frameAt(out, f): the solved frame at absolute f: out.frames, or solved once on demand outside a window.
pub fn frame_at<O: PoseOut>(out: &O, f: i64) -> Res<Rc<State>> {
	if let Some(s) = out.frame(f - out.f0()) {
		return Ok(s);
	}
	if let Some(s) = out.pose_cache().solved.borrow().get(&f) {
		return Ok(s.clone());
	}
	let s = out.solve_frame(f)?;
	out.pose_cache().solved.borrow_mut().insert(f, s.clone());
	Ok(s)
}

fn prop_only(o: &Value) -> Value {
	Value::obj(vec![("prop", get(o, "prop").clone())])
}
fn e(p: &Pose3) -> EPose {
	EPose { pos: p.pos, r: p.r }
}
fn p3(p: &EPose) -> Pose3 {
	Pose3 { pos: p.pos, r: p.r }
}

/// carriedOn(out, id, o, f, s): the pose of the record a carried entry moves at in-hand frame f, on that frame's pose s.
fn carried_on<O: PoseOut>(out: &O, id: &str, o: &Value, f: f64, s: &State) -> Res<Pose3> {
	let (sk, spec, scene) = (out.sk(), out.spec(), out.scene());
	if !keeps_offset(scene, id, o) {
		return Ok(carried_pose(sk, spec, s, o, false));
	}
	// keyed (object_keys.rs): the grab-frame offset solved without the keys, which the hand followed. While that grab
	// frame is solved (a hand anchored on the object reads it), the object is where the offset puts it: at rest.
	let seat = seats_in_hand(spec, o, scene, id);
	let rest = || rest_pose(scene, id).unwrap_or(NAN_POSE);
	if !arr(get(o, "keys")).is_empty() && out.has_hold() {
		if out.hold_attaching(id) {
			return Ok(rest());
		}
		let held = compose(&carried_pose(sk, spec, s, &prop_only(o), seat), &out.hold_attach_at(id, f)?);
		let grab = span_of(out, o).0;
		return Ok(if seat { p3(&between(&e(&resting_at(out, id, grab).unwrap_or_else(rest)), &e(&held), settle_at(grab, f))) } else { held });
	}
	let palm = |st: &State| carried_pose(sk, spec, st, &prop_only(o), seat);
	let grab = span_of(out, o).0;
	let at_grab = if grab == f { palm(s) } else { let fr = frame_at(out, grab as i64)?; palm(&fr) };
	let taken = relative(&at_grab, &resting_at(out, id, grab).unwrap_or_else(rest));
	// on the grasp path the object eases into its seat against the palm (seat.js)
	Ok(if seat {
		p3(&between(&e(&compose(&palm(s), &taken)), &e(&compose(&palm(s), &out.seat_offset(id, o, &taken))), settle_at(grab, f)))
	} else {
		compose(&palm(s), &taken)
	})
}

/// carriedAt(out, id, o, f): carriedOn on the solved frame f, cached on that frame.
fn carried_at<O: PoseOut>(out: &O, id: &str, o: &Value, f: f64) -> Res<Pose3> {
	let fr = frame_at(out, f as i64)?;
	let key = (Rc::as_ptr(&fr) as usize, id.to_string());
	if let Some((_, p)) = out.pose_cache().poses.borrow().get(&key) {
		return Ok(*p);
	}
	let p = carried_on(out, id, o, f, &fr)?;
	out.pose_cache().poses.borrow_mut().insert(key, (fr, p));
	Ok(p)
}

/// rootPoseAt(out, id, f, now): the world pose of the record spec.objects[id] moves at absolute frame f: carried, hinged
/// or still, turned by its spring. None for an id the scene does not know. `now` is frame f's pose while the compiler
/// solves it.
pub fn root_pose_at<O: PoseOut>(out: &O, id: &str, f: f64, now: Option<&State>) -> Res<Option<Pose3>> {
	let o = get(get(out.spec(), "objects"), id);
	let spring = super::edit_vals::truthy(get(o, "spring"));
	if spring && is_free(o) {
		return Ok(free_swung_at(&free_ctx(out), id, f));
	}
	let pose = base_pose_at(out, id, f, now)?;
	match pose {
		Some(p) if spring && is_carried(o) => Ok(Some(swung_pose(&p, spring_at(out, id, o, f, if now.is_some() { Some(&p) } else { None })?))),
		_ => Ok(pose),
	}
}

/// releaseArgs: the release pose and the one a frame before (afterRelease / releaseFall's arguments).
fn release_poses<O: PoseOut>(out: &O, id: &str, o: &Value, release: f64) -> Res<(Pose3, Option<Pose3>)> {
	let at = carried_at(out, id, o, release)?;
	let before = if release > 0.0 { Some(carried_at(out, id, o, release - 1.0)?) } else { None };
	Ok((at, before))
}

/// springAt(out, id, o, f, nowPose): the swing [tx, tz] of spring carry `id` at absolute f: the solver walks frames 0..f
/// of the record's unswung pose, each state cached with the solved frame it was read on and reused while frames 0..k
/// are still those frames.
fn spring_at<O: PoseOut>(out: &O, id: &str, o: &Value, f: f64, now_pose: Option<&Pose3>) -> Res<[f64; 2]> {
	let f0 = out.f0();
	let fps = out.fps().unwrap_or_else(|| match get(out.spec(), "fps") {
		Value::Null => 30.0,
		v => v.as_f64().unwrap_or(f64::NAN),
	});
	let scene = out.scene();
	if !out.pose_cache().springs.borrow().contains_key(id) {
		let pts: Vec<V3> = parts_of(scene, id).iter().flat_map(|p| corners(&BoxPose::of(get(get(scene, "objects"), p)))).collect();
		out.pose_cache().springs.borrow_mut().insert(id.to_string(), Springs { states: Vec::new(), keys: Vec::new(), length: spring_length(&pts) });
	}
	let spring = get(o, "spring");
	let length = out.pose_cache().springs.borrow()[id].length;
	let opts = spring_opts(get(spring, "length").as_f64(), get(spring, "stiffness").as_f64(), get(spring, "damping").as_f64(), fps, length);
	let release = span_of(out, o).1;
	let end = if now_pose.is_some() { f - 1.0 } else { f };
	let same = |a: &Option<Rc<State>>, b: &Option<Rc<State>>| match (a, b) {
		(None, None) => true,
		(Some(x), Some(y)) => Rc::ptr_eq(x, y),
		_ => false,
	};
	let mut k = 0usize;
	{
		let cache = out.pose_cache().springs.borrow();
		let c = &cache[id];
		while (k as f64) <= end && k < c.states.len() && same(&c.keys[k], &out.frame(k as i64 - f0)) {
			k += 1;
		}
	}
	{
		let mut cache = out.pose_cache().springs.borrow_mut();
		let c = cache.get_mut(id).unwrap();
		c.states.truncate(k);
		c.keys.truncate(k);
	}
	// let go and fallen (free_motion.rs releaseFall): from its landing it rests and hangs from nothing
	let step = |prev: &SpringState, j: f64, pose: Option<&Pose3>| -> Res<SpringState> {
		let fell = if j > release {
			let (at, before) = release_poses(out, id, o, release)?;
			release_fall(&free_ctx(out), id, o, j, release, &at, before.as_ref())
		} else {
			None
		};
		let p = match (pose, &fell) {
			(Some(p), _) => *p,
			(None, Some((p, _))) => *p,
			(None, None) => base_pose_at(out, id, j, None)?.unwrap_or(NAN_POSE),
		};
		let s = spring_step(prev, p.pos, &opts);
		Ok(if fell.is_some_and(|x| x.1) { SpringState { th: [0.0, 0.0], w: [0.0, 0.0], ..s } } else { s })
	};
	while (k as f64) <= end {
		let prev = if k > 0 { out.pose_cache().springs.borrow()[id].states[k - 1].clone() } else { spring_rest() };
		let s = step(&prev, k as f64, None)?;
		let key = out.frame(k as i64 - f0);
		let mut cache = out.pose_cache().springs.borrow_mut();
		let c = cache.get_mut(id).unwrap();
		c.states.push(s);
		c.keys.push(key);
		k += 1;
	}
	let last = if end >= 0.0 { out.pose_cache().springs.borrow()[id].states.get(end as usize).cloned().unwrap_or_else(spring_rest) } else { spring_rest() };
	Ok(swing_of(&match now_pose {
		Some(p) => step(&last, f, Some(p))?,
		None => last,
	}))
}

/// basePoseAt(out, id, f, now): rootPoseAt before a spring swings it: where the keys and the hand put it.
pub fn base_pose_at<O: PoseOut>(out: &O, id: &str, f: f64, now: Option<&State>) -> Res<Option<Pose3>> {
	let (spec, scene) = (out.spec(), out.scene());
	let entry = get(get(spec, "objects"), id);
	let o = if moves_record(entry) { entry } else { &Value::Null };
	let rest = rest_pose(scene, id);
	if is_follow(o) {
		return Ok(follow_pose(out, o, f, now));
	}
	if is_carried(o) && (rest.is_some() || !keeps_offset(scene, id, o)) {
		let (grab, release) = span_of(out, o);
		let g = jm::max(grab, jm::min(f, release));
		if f < grab && rest.is_some() {
			return Ok(resting_at(out, id, f));
		}
		if f > release {
			let (at, before) = release_poses(out, id, o, release)?;
			if let Some(after) = after_release(&free_ctx(out), id, o, f, release, &at, before.as_ref()) {
				return Ok(Some(after));
			}
			if let Some(by) = rider_of(out, id)? {
				let (Some(now_by), Some(then_by)) = (root_pose_at(out, &by, f, None)?, root_pose_at(out, &by, release, None)?) else { return Ok(Some(NAN_POSE)) };
				return Ok(Some(compose(&now_by, &relative(&then_by, &at))));
			}
		}
		return Ok(Some(match now {
			Some(s) if g == f => carried_on(out, id, o, f, s)?,
			_ => carried_at(out, id, o, g)?,
		}));
	}
	let Some(rest) = rest else { return Ok(None) };
	if is_free(o) {
		return Ok(free_pose_at(&free_ctx(out), id, f));
	}
	if !o.is_null() && !get(get(scene, "objects"), id).is_null() {
		return Ok(out.objects_at(f as i64, id));
	}
	if !o.is_null() {
		let part = parts_of(scene, id).into_iter().next().unwrap_or_default();
		let Some(b) = out.objects_at(f as i64, &part) else { return Ok(Some(NAN_POSE)) };
		return Ok(Some(compose(&b, &relative(&pose_of(get(get(scene, "objects"), &part)), &rest))));
	}
	Ok(Some(rest))
}

/// objectBoxesAt(out, id, f): the boxes of `id` at absolute frame f: [(part, pos, R, half)] for a body or a group, None
/// when f is outside the compiled window or the scene has no such id.
pub fn object_boxes_at<O: PoseOut>(out: &O, id: &str, f: f64) -> Res<Option<Vec<(String, BoxPose)>>> {
	let scene = out.scene();
	let parts = parts_of(scene, id);
	if out.frame(f as i64 - out.f0()).is_none() || f.fract() != 0.0 || parts.is_empty() {
		return Ok(None);
	}
	let mut boxes = Vec::with_capacity(parts.len());
	for p in parts {
		let pose = object_pose_at(out, &p, f, None)?.unwrap_or(NAN_POSE);
		let half = BoxPose::of(get(get(scene, "objects"), &p)).half;
		boxes.push((p, BoxPose { pos: pose.pos, r: pose.r, half }));
	}
	Ok(Some(boxes))
}

/// handOf(out, id, f): the hand ("l" | "r") body or group `id` rides at absolute frame f: a carry while in hand, a
/// follow on a joint of that arm or a point of its prop. None otherwise.
pub fn hand_of<O: PoseOut>(out: &O, id: &str, f: f64) -> Option<String> {
	let (spec, scene) = (out.spec(), out.scene());
	let entry = mover_of(spec, scene, id).map(|m| get(get(spec, "objects"), &m)).unwrap_or(&Value::Null);
	let hand = |prop: &str| get(get(get(spec, "props"), prop), "hand").as_str().map(String::from);
	if is_carried(entry) {
		let (grab, release) = span_of(out, entry);
		return if f >= grab && f <= release { hand(get(entry, "prop").as_str().unwrap_or_default()) } else { None };
	}
	if !is_follow(entry) {
		return None;
	}
	let follow = super::jsv::js_string(entry.get("follow"));
	let (kind, rest) = match follow.split_once(':') {
		Some((k, r)) => (k.to_string(), r.to_string()),
		None => (follow.clone(), String::new()),
	};
	if kind == "prop" {
		return hand(rest.split('.').next().unwrap_or_default());
	}
	if kind != "joint" && kind != "bone" {
		return None;
	}
	let bone = out.resolve_bone(&rest).unwrap_or_default();
	let side = if bone.starts_with("Left") { "l" } else if bone.starts_with("Right") { "r" } else { return None };
	let tail = &bone[if side == "l" { 4 } else { 5 }..];
	(tail.starts_with("Arm") || tail.starts_with("ForeArm") || tail.starts_with("Hand")).then(|| side.to_string())
}

/// objectPoseAt(out, id, f, now): the world pose of a body (its base pivot) or a group (its origin) at absolute frame f:
/// the one pose refs, probes, goals, QA and object anchors read. None for an id the scene does not know.
pub fn object_pose_at<O: PoseOut>(out: &O, id: &str, f: f64, now: Option<&State>) -> Res<Option<Pose3>> {
	let (spec, scene) = (out.spec(), out.scene());
	let Some(rest) = rest_pose(scene, id) else { return Ok(None) };
	let mover = mover_of(spec, scene, id);
	let entry = mover.as_ref().map(|m| get(get(spec, "objects"), m)).unwrap_or(&Value::Null);
	if is_carried(entry) || is_follow(entry) || is_free(entry) {
		let m = mover.unwrap_or_default();
		let root = root_pose_at(out, &m, f, now)?;
		return Ok(root.map(|r| compose(&r, &relative(&rest_pose(scene, &m).unwrap_or(NAN_POSE), &rest))));
	}
	let Some(m) = mover else { return Ok(Some(rest)) };
	if !get(get(scene, "objects"), id).is_null() {
		return Ok(Some(out.objects_at(f as i64, id).unwrap_or(rest)));
	}
	if m == id {
		return root_pose_at(out, id, f, None);
	}
	let root = root_pose_at(out, &m, f, None)?;
	Ok(root.map(|r| compose(&r, &relative(&rest_pose(scene, &m).unwrap_or(NAN_POSE), &rest))))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn movers_and_hands() {
		let scene = parse(r#"{"objects":{"lid":{"pos":[0,1,0],"half":[0.1,0.01,0.1],"ancestors":["kit"],"ancestorPoses":[{"pos":[0,0,0]}]},"base":{"pos":[0,0,0],"half":[0.1,0.1,0.1],"ancestors":["kit"],"ancestorPoses":[{"pos":[0,0,0]}]},"cup":{"pos":[1,0,0],"half":[0.04,0.06,0.04]}}}"#).unwrap();
		let spec = parse(r#"{"objects":{"kit":{"prop":"p","grab":5},"cup":{"visible":0}}}"#).unwrap();
		assert_eq!(mover_of(&spec, &scene, "lid").as_deref(), Some("kit"));
		assert_eq!(mover_of(&spec, &scene, "kit").as_deref(), Some("kit"));
		assert_eq!(mover_of(&spec, &scene, "cup"), None);
		assert_eq!(parts_of(&scene, "kit"), vec!["lid".to_string(), "base".to_string()]);
		assert!(in_hand_at(get(get(&spec, "objects"), "kit"), 5.0));
		assert!(!in_hand_at(get(get(&spec, "objects"), "kit"), 4.0));
		assert!(keeps_offset(&scene, "kit", get(get(&spec, "objects"), "kit")));
		assert!(!keeps_offset(&scene, "cup", &parse(r#"{"prop":"p"}"#).unwrap()));
	}
}
