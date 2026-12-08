//! Port of `src/motion/range-pin.js` (299 lines at 7ce50923), lane pose-drag: range pins hold one limb's effector on
//! a target for every frame of an inclusive range, over the motion already there. A pin is data; its keys are the
//! bake (per-frame DELTA IK keys over the raw clip, tagged with the pin's id and blend). Body reach also bakes a
//! translation-only hips delta and re-planted legs.
//!
//! The pose a bake reads and writes is the JS's: `chains` (track id -> chain, its `bones` three.js nodes),
//! `fkJoints` (track id -> joint, its `bone`) and the IK state, as trace values. The page's callbacks (`applyRaw`,
//! `applyLayer`, `objectWorldMatrix`) are Rust closures. Calls into other lanes (motion/ik.js) go through `callee`:
//! the other lane's function, or, while it is still a stub inside a trace check, the result the JS call recorded.
//!
//! This file also holds the small helpers the lane's other modules share (trace values as JS objects and Maps).
use crate::trace::{self, Call, Res, Thrown, TVal};
use crate::types::*;
use crate::m::motion_physics_review::js_number;
use cc_doc::json::Value;
use cc_doc::math;
use cc_view::scene::three_object::{apply_m4, length, sub};

// ---- shared helpers of the lane (pub(crate)) ----

/// A JS throw with the words a refusal or receipt carries.
pub(crate) fn throw(name: &str, code: Option<&str>, message: impl Into<String>) -> Thrown {
	Thrown { name: name.into(), message: message.into(), code: code.map(str::to_string) }
}

/// The RangePinError of range-pin.js (code and message byte-exact: a receipt carries them).
pub(crate) fn pin_error(code: &str, message: impl Into<String>) -> Thrown {
	throw("RangePinError", Some(code), message)
}

/// JS `String(value)` / template interpolation for the values these modules print.
pub(crate) fn js_string(v: &TVal) -> String {
	match v {
		TVal::Str(s) => s.clone(),
		TVal::Undef => "undefined".into(),
		TVal::Null => "null".into(),
		TVal::Bool(b) => b.to_string(),
		TVal::Num(n) => {
			if n.is_nan() {
				"NaN".into()
			} else if n.is_infinite() {
				if *n > 0.0 { "Infinity".into() } else { "-Infinity".into() }
			} else {
				js_number(*n)
			}
		}
		TVal::Arr(items) => items.iter().map(|x| if x.is_nullish() { String::new() } else { js_string(x) }).collect::<Vec<_>>().join(","),
		TVal::Fn(_) => "function".into(),
		_ => "[object Object]".into(),
	}
}

/// A trace value as JSON (an undefined field is left out, as JSON.stringify does).
pub(crate) fn to_value(v: &TVal) -> Value {
	match v {
		TVal::Undef | TVal::Null | TVal::Fn(_) | TVal::Cut | TVal::Opaque(_) => Value::Null,
		TVal::Bool(b) => Value::Bool(*b),
		TVal::Num(n) => Value::Num(*n),
		TVal::Str(s) => Value::Str(s.clone()),
		TVal::Arr(items) | TVal::Set(items) => Value::Arr(items.iter().map(to_value).collect()),
		TVal::Obj(f) | TVal::Inst(_, f) | TVal::Three(_, f) => Value::Obj(f.iter().filter(|(_, x)| !matches!(x, TVal::Undef | TVal::Fn(_))).map(|(k, x)| (k.clone(), to_value(x))).collect()),
		TVal::V2(a) => Value::Arr(a.iter().map(|x| Value::Num(*x)).collect()),
		TVal::V3(a) | TVal::Color(a) => Value::Arr(a.iter().map(|x| Value::Num(*x)).collect()),
		TVal::V4(a) | TVal::Quat(a) => Value::Arr(a.iter().map(|x| Value::Num(*x)).collect()),
		_ => Value::Obj(Vec::new()),
	}
}

/// JS `typeof value === "object" && value !== null`.
pub(crate) fn is_object(v: &TVal) -> bool {
	!matches!(v, TVal::Undef | TVal::Null | TVal::Bool(_) | TVal::Num(_) | TVal::Str(_) | TVal::Fn(_))
}

/// Map.get with a string key.
pub(crate) fn map_get<'a>(m: &'a TVal, key: &str) -> Option<&'a TVal> {
	match m {
		TVal::Map(e) => e.iter().find(|(k, _)| k.str() == key && matches!(k, TVal::Str(_))).map(|(_, v)| v),
		_ => None,
	}
}

pub(crate) fn map_get_mut<'a>(m: &'a mut TVal, key: &str) -> Option<&'a mut TVal> {
	match m {
		TVal::Map(e) => e.iter_mut().find(|(k, _)| matches!(k, TVal::Str(s) if s == key)).map(|(_, v)| v),
		_ => None,
	}
}

/// Map.set: replace in place, or append.
pub(crate) fn map_set(m: &mut TVal, key: TVal, value: TVal) {
	if let TVal::Map(e) = m {
		if let Some(slot) = e.iter_mut().find(|(k, _)| *k == key) {
			slot.1 = value;
		} else {
			e.push((key, value));
		}
	}
}

/// `obj.key = value` on a plain object: replace in place, or append.
pub(crate) fn obj_set(o: &mut TVal, key: &str, value: TVal) {
	if let TVal::Obj(f) | TVal::Inst(_, f) = o {
		if let Some(slot) = f.iter_mut().find(|(k, _)| k == key) {
			slot.1 = value;
		} else {
			f.push((key.to_string(), value));
		}
	}
}

pub(crate) fn obj_get_mut<'a>(o: &'a mut TVal, key: &str) -> Option<&'a mut TVal> {
	match o {
		TVal::Obj(f) | TVal::Inst(_, f) => f.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
		_ => None,
	}
}

/// A three.js node's local quaternion, position and scale; its world position (getWorldPosition: the world matrix's
/// translation as the node holds it).
pub(crate) fn node_q(n: &TVal) -> Q {
	match n {
		TVal::Node(n) => n.quaternion,
		_ => [f64::NAN; 4],
	}
}
pub(crate) fn node_p(n: &TVal) -> V3 {
	match n {
		TVal::Node(n) => n.position,
		_ => [f64::NAN; 3],
	}
}
pub(crate) fn node_world_pos(n: &TVal) -> V3 {
	match n {
		TVal::Node(n) => [n.world[12], n.world[13], n.world[14]],
		_ => [f64::NAN; 3],
	}
}
pub(crate) fn set_node_q(n: &mut TVal, q: Q) {
	if let TVal::Node(rc) = n {
		std::sync::Arc::make_mut(rc).quaternion = q;
	}
}
pub(crate) fn set_node_p(n: &mut TVal, p: V3) {
	if let TVal::Node(rc) = n {
		std::sync::Arc::make_mut(rc).position = p;
	}
}

/// A chain's bones (root, mid, effector) as trace values.
pub(crate) fn bones(chain: &TVal) -> &[TVal] {
	match chain.get("bones") {
		TVal::Arr(b) => b,
		_ => &[],
	}
}
pub(crate) fn bones_mut(chain: &mut TVal) -> Option<&mut Vec<TVal>> {
	match obj_get_mut(chain, "bones") {
		Some(TVal::Arr(b)) => Some(b),
		_ => None,
	}
}

/// JS `Math.max(a, b)`: NaN when either is NaN.
pub(crate) fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// JS `Math.min(a, b)`: NaN when either is NaN.
pub(crate) fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

/// JS `Math.hypot(a, b, c)` as the page's engine computes it: an Infinity wins, then a NaN, then the terms scaled by
/// the largest and summed with compensation (bit for bit with node on 2,000,000 seeded triples).
pub(crate) fn js_hypot3(a: f64, b: f64, c: f64) -> f64 {
	let terms = [a.abs(), b.abs(), c.abs()];
	if terms.iter().any(|x| x.is_infinite()) {
		return f64::INFINITY;
	}
	if terms.iter().any(|x| x.is_nan()) {
		return f64::NAN;
	}
	let max = terms.iter().fold(0.0f64, |m, x| if *x > m { *x } else { m });
	if max == 0.0 {
		return 0.0;
	}
	let (mut sum, mut compensation) = (0.0f64, 0.0f64);
	for x in terms {
		let n = x / max;
		let summand = n * n - compensation;
		let preliminary = sum + summand;
		compensation = (preliminary - sum) - summand;
		sum = preliminary;
	}
	math::sqrt(sum) * max
}

/// Vector3.distanceTo.
pub(crate) fn distance(a: V3, b: V3) -> f64 {
	let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
	math::sqrt(dx * dx + dy * dy + dz * dz)
}

/// A call into another lane: its port, or, while that is still a stub (`todo!`) inside a trace check, the result
/// the JS call recorded (`trace::answer`, in order). Outside a trace check a stub still panics.
pub(crate) fn callee<T>(name: &str, real: impl FnOnce() -> T, recorded: impl FnOnce(TVal) -> T) -> T {
	match std::panic::catch_unwind(std::panic::AssertUnwindSafe(real)) {
		Ok(v) => v,
		Err(p) => {
			let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
			if msg.contains("not yet implemented") {
				if let Some(v) = trace::answer(name) {
					return recorded(v);
				}
			}
			std::panic::resume_unwind(p)
		}
	}
}

/// A call into another lane whose JS changes its arguments in place (a solve, a bake into a state): its port, or,
/// while it is a stub, a "not yet implemented" panic, so a trace sample that needs the change counts as not ported
/// (waiting on that lane) rather than as a difference. Its recorded result is consumed all the same.
pub(crate) fn callee_mut(name: &str, real: impl FnOnce()) {
	match std::panic::catch_unwind(std::panic::AssertUnwindSafe(real)) {
		Ok(()) => {}
		Err(p) => {
			let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
			if msg.contains("not yet implemented") {
				let _ = trace::answer(name);
				std::panic::panic_any(format!("not yet implemented: {name} changes its arguments in place (another lane's stub)"));
			}
			std::panic::resume_unwind(p)
		}
	}
}

fn exact_hinge() -> TVal {
	TVal::Obj(vec![("exactHinge".into(), TVal::Bool(true))])
}

/// motion/ik.js solveIk(chain, target, { exactHinge: true }) (pose-ik).
pub(crate) fn ik_solve_ik_exact(chain: &mut TVal, target: V3) {
	let opts = exact_hinge();
	callee_mut("motion/ik.js#solveIk", || { let _ = crate::bind::tv::solve_ik(chain, target, &opts); });
}
/// motion/ik.js solveMidJoint (pose-ik).
pub(crate) fn ik_solve_mid_joint(chain: &mut TVal, target: V3) {
	callee_mut("motion/ik.js#solveMidJoint", || { let _ = crate::bind::tv::solve_mid_joint(chain, target); });
}
/// motion/ik.js createIkState (pose-ik).
pub(crate) fn ik_create_ik_state() -> TVal {
	callee("motion/ik.js#createIkState", crate::bind::tv::create_ik_state, |v| v)
}
/// motion/ik.js ikBakeKeyframe (pose-ik): bakes into `state`.
pub(crate) fn ik_bake_keyframe(chains: &mut TVal, state: &mut TVal, frame: f64, fk_joints: &TVal, only: &TVal, base_positions: &TVal, base_quats: &TVal) {
	callee_mut("motion/ik.js#ikBakeKeyframe", || { let _ = crate::bind::tv::ik_bake_keyframe(chains, state, frame, fk_joints, only, base_positions, base_quats); });
}
/// motion/ik.js ikTouch (pose-ik).
pub(crate) fn ik_touch(state: &mut TVal, id: &str) {
	callee_mut("motion/ik.js#ikTouch", || { let _ = crate::bind::tv::ik_touch(state, id); });
}
/// motion/ik.js clampIkTargetToFloor (pose-ik).
pub(crate) fn ik_clamp_target_to_floor(track: &str, target: V3, floor_y: f64, heights: &TVal) -> V3 {
	callee("motion/ik.js#clampIkTargetToFloor", || crate::bind::tv::clamp_ik_target_to_floor(track, target, floor_y, heights), |v| trace::v3(&v))
}
/// motion/ik.js solveHipsTranslateToFloor (pose-ik).
fn ik_solve_hips_translate_to_floor(joint: &mut TVal, delta: V3, start: V3, floor_y: f64, heights: &TVal, radii: &TVal) {
	callee_mut("motion/ik.js#solveHipsTranslateToFloor", || { let _ = crate::bind::tv::solve_hips_translate_to_floor(joint, delta, start, floor_y, heights, radii); });
}

// ---- range-pin.js ----

const RANGE_PIN_TRACKS: [&str; 4] = ["leftHand", "rightHand", "leftFoot", "rightFoot"];
pub(crate) const LEGS: [&str; 2] = ["leftFoot", "rightFoot"];
pub(crate) const REACH_MARGIN: f64 = 0.005;
pub(crate) const BODY_STEP: f64 = 0.01;
pub(crate) const BODY_VERTICAL: f64 = 0.1;
/// Same bounds character.setIkKey accepts for a key's blend and pin id.
const BLEND_MAX: f64 = 240.0;
const ID_MAX: usize = 64;

/// `rangePinTracks(pin)`: the tracks a pin owns. Body pins share the hips and legs.
pub fn range_pin_tracks(pin: &TVal) -> TVal {
	let track = pin.get("track").clone();
	if pin.get("reach").str() == "body" && matches!(pin.get("reach"), TVal::Str(_)) {
		let mut out: Vec<TVal> = Vec::new();
		for t in [track, TVal::Str("hips".into()), TVal::Str(LEGS[0].into()), TVal::Str(LEGS[1].into())] {
			if !out.contains(&t) {
				out.push(t);
			}
		}
		TVal::Arr(out)
	} else {
		TVal::Arr(vec![track])
	}
}

fn is_int(v: &TVal) -> bool {
	matches!(v, TVal::Num(n) if n.is_finite() && n.trunc() == *n)
}

fn is_vec3(v: &TVal) -> bool {
	matches!(v, TVal::Arr(a) if a.len() == 3 && a.iter().all(|n| matches!(n, TVal::Num(x) if x.is_finite())))
}

/// `normalizeRangePin(pin, { clipFrames })`: a validated copy of a pin, or a RangePinError naming what is wrong.
/// `clipFrames` (frame count) bounds endFrame when given.
pub fn normalize_range_pin(pin: &TVal, opts: &TVal) -> Res<TVal> {
	if !pin.truthy() || !is_object(pin) {
		return Err(pin_error("BAD_PIN", "A pin must be an object."));
	}
	// `{ clipFrames = null } = {}`: destructuring null throws in JS
	if matches!(opts, TVal::Null) {
		return Err(throw("TypeError", None, "Cannot destructure property 'clipFrames' of 'object null' as it is null."));
	}
	let clip_frames = match opts.get("clipFrames") {
		TVal::Undef => TVal::Null,
		v => v.clone(),
	};
	let (id, track, start, end, blend, target, reach) = (pin.get("id"), pin.get("track"), pin.get("startFrame"), pin.get("endFrame"), pin.get("blend"), pin.get("target"), pin.get("reach"));
	if !matches!(reach, TVal::Undef) && reach != &TVal::Str("limb".into()) && reach != &TVal::Str("body".into()) {
		return Err(pin_error("BAD_PIN", "reach must be \"limb\" or \"body\"."));
	}
	match id {
		TVal::Str(s) if !s.is_empty() && s.encode_utf16().count() <= ID_MAX => {}
		_ => return Err(pin_error("BAD_PIN", format!("Pin id must be a string of 1-{ID_MAX} characters."))),
	}
	if !matches!(track, TVal::Str(t) if RANGE_PIN_TRACKS.contains(&t.as_str())) {
		return Err(pin_error("UNKNOWN_TRACK", format!("Unknown pin track \"{}\" (expected {}).", js_string(track), RANGE_PIN_TRACKS.join(", "))));
	}
	if !is_int(start) || !is_int(end) {
		return Err(pin_error("BAD_RANGE", "startFrame and endFrame must be integers."));
	}
	let (s, e) = (start.num(), end.num());
	if s > e {
		return Err(pin_error("BAD_RANGE", format!("startFrame {} is after endFrame {}.", js_string(start), js_string(end))));
	}
	if s < 0.0 {
		return Err(pin_error("OUT_OF_RANGE", format!("startFrame {} is before frame 0.", js_string(start))));
	}
	if !clip_frames.is_nullish() {
		let last = clip_frames.num() - 1.0;
		if e > last {
			return Err(pin_error("OUT_OF_RANGE", format!("endFrame {} is past the last frame {}.", js_string(end), js_string(&TVal::Num(last)))));
		}
	}
	if !is_int(blend) || blend.num() < 1.0 || blend.num() > BLEND_MAX {
		return Err(pin_error("BAD_PIN", format!("blend must be an integer of 1-{} frames.", js_number(BLEND_MAX))));
	}
	if !target.truthy() || !is_object(target) {
		return Err(pin_error("BAD_TARGET", "A pin needs a target."));
	}
	let space = target.get("space");
	let copy = if space == &TVal::Str("world".into()) {
		if !is_vec3(target.get("position")) {
			return Err(pin_error("BAD_TARGET", "A world target needs position [x, y, z]."));
		}
		TVal::Obj(vec![("space".into(), TVal::Str("world".into())), ("position".into(), target.get("position").clone())])
	} else if space == &TVal::Str("object".into()) {
		match target.get("objectId") {
			TVal::Str(o) if !o.is_empty() => {}
			_ => return Err(pin_error("BAD_TARGET", "An object target needs objectId.")),
		}
		if !is_vec3(target.get("local")) {
			return Err(pin_error("BAD_TARGET", "An object target needs local [x, y, z]."));
		}
		TVal::Obj(vec![("space".into(), TVal::Str("object".into())), ("objectId".into(), target.get("objectId").clone()), ("local".into(), target.get("local").clone())])
	} else {
		return Err(pin_error("BAD_TARGET", format!("Unknown target space \"{}\".", js_string(space))));
	};
	let mut out = vec![
		("id".to_string(), id.clone()),
		("track".to_string(), track.clone()),
		("startFrame".to_string(), start.clone()),
		("endFrame".to_string(), end.clone()),
		("blend".to_string(), blend.clone()),
		("target".to_string(), copy),
	];
	if !matches!(reach, TVal::Undef) {
		out.push(("reach".into(), reach.clone()));
	}
	Ok(TVal::Obj(out))
}

/// A page callback answering an object's world matrix at a frame (null when it has none).
pub type ObjectWorldMatrix<'a> = &'a mut dyn FnMut(&str, f64) -> Option<M4>;

/// The object's world matrix at `frame`, or a typed error when there is none.
fn object_matrix(object_world_matrix: &mut Option<ObjectWorldMatrix>, object_id: &TVal, frame: f64) -> Res<M4> {
	let matrix = match object_world_matrix {
		Some(f) => f(object_id.str(), frame),
		None => None,
	};
	match matrix {
		Some(m) if m.iter().all(|x| x.is_finite()) => Ok(m),
		_ => Err(pin_error("OBJECT_UNAVAILABLE", format!("No world transform for object \"{}\" at frame {}.", js_string(object_id), js_string(&TVal::Num(frame))))),
	}
}

fn from_array(v: &TVal) -> V3 {
	[v.at(0).num(), v.at(1).num(), v.at(2).num()]
}

/// `rangePinTargetWorld(pin, frame, { objectWorldMatrix })`: the world-space target of a pin at a frame. Object
/// targets ride the object's full world transform at that frame (translation, rotation, scale).
pub fn range_pin_target_world(pin: &TVal, frame: f64, object_world_matrix: &mut Option<ObjectWorldMatrix>) -> Res<V3> {
	let target = pin.get("target");
	if target.get("space") == &TVal::Str("world".into()) {
		return Ok(from_array(target.get("position")));
	}
	let m = object_matrix(object_world_matrix, target.get("objectId"), frame)?;
	Ok(apply_m4(from_array(target.get("local")), &m))
}

/// A page callback that poses the rig: the clip alone (`applyRaw`) or the clip and the IK layer (`applyLayer`) at a
/// frame. It receives the pose the bake reads (chains, fkJoints).
pub type ApplyFrame<'a> = &'a mut dyn FnMut(&mut TVal, &mut TVal, f64);

fn chain_for<'a>(chains: &'a TVal, track: &TVal) -> Res<&'a TVal> {
	match track {
		TVal::Str(t) => map_get(chains, t),
		_ => None,
	}
	.ok_or_else(|| pin_error("UNKNOWN_TRACK", format!("The rig has no \"{}\" chain.", js_string(track))))
}

/// `captureRangePinTarget({ chains, track, frame, applyFrame, space, objectId, objectWorldMatrix })`: the pin target
/// that keeps `track`'s effector where it is at `frame` as posed by `applyFrame`; the rig is left as it was found.
/// Not reached by the recorded runs (the range pin panel's capture); ported from reading.
pub fn capture_range_pin_target(chains: &mut TVal, fk_joints: &mut TVal, track: &TVal, frame: f64, apply_frame: ApplyFrame, space: &str, object_id: &TVal, mut object_world_matrix: Option<ObjectWorldMatrix>) -> Res<TVal> {
	chain_for(chains, track)?;
	let held = (chains.clone(), fk_joints.clone());
	apply_frame(chains, fk_joints, frame);
	let world = node_world_pos(&bones(chain_for(chains, track)?)[2]);
	*chains = held.0;
	*fk_joints = held.1;
	let arr = |v: V3| TVal::Arr(v.iter().map(|x| TVal::Num(*x)).collect());
	if space == "world" {
		return Ok(TVal::Obj(vec![("space".into(), TVal::Str("world".into())), ("position".into(), arr(world))]));
	}
	if space != "object" {
		return Err(pin_error("BAD_TARGET", format!("Unknown target space \"{space}\".")));
	}
	let inverse = cc_view::scene::three_object::invert(&object_matrix(&mut object_world_matrix, object_id, frame)?);
	Ok(TVal::Obj(vec![("space".into(), TVal::Str("object".into())), ("objectId".into(), object_id.clone()), ("local".into(), arr(apply_m4(world, &inverse)))]))
}

/// Pull every key tagged `pin_id` out of the layer: [(frame, track, key)].
pub(crate) fn take_pin_keys(ik_state: &mut TVal, pin_id: &TVal) -> Vec<(TVal, TVal, TVal)> {
	let mut taken = Vec::new();
	let Some(TVal::Map(frames)) = obj_get_mut(ik_state, "keys") else { return taken };
	let mut i = 0;
	while i < frames.len() {
		let frame = frames[i].0.clone();
		if let TVal::Map(entry) = &mut frames[i].1 {
			let mut j = 0;
			while j < entry.len() {
				// `key?.pin !== pinId` (a nullish key reads undefined)
				if entry[j].1.get("pin") == pin_id {
					let (track, key) = entry.remove(j);
					taken.push((frame.clone(), track, key));
				} else {
					j += 1;
				}
			}
			if entry.is_empty() {
				frames.remove(i);
				continue;
			}
		}
		i += 1;
	}
	taken
}

pub(crate) fn put_pin_keys(ik_state: &mut TVal, taken: Vec<(TVal, TVal, TVal)>) {
	let Some(keys) = obj_get_mut(ik_state, "keys") else { return };
	for (frame, track, key) in taken {
		let TVal::Map(frames) = keys else { return };
		if !frames.iter().any(|(f, _)| *f == frame) {
			frames.push((frame.clone(), TVal::Map(Vec::new())));
		}
		let entry = &mut frames.iter_mut().find(|(f, _)| *f == frame).unwrap().1;
		map_set(entry, track, key);
	}
}

/// `removeRangePinKeys(ikState, pinId)`: remove only the track entries tagged with `pinId` (a frame left empty goes
/// too). Answers how many were removed.
pub fn remove_range_pin_keys(ik_state: &mut TVal, pin_id: &str) -> f64 {
	take_pin_keys(ik_state, &TVal::Str(pin_id.into())).len() as f64
}

pub(crate) struct Ball {
	pub(crate) center: V3,
	pub(crate) radius: f64,
}

fn reach_ball(chain: &TVal, target: V3, margin: f64) -> Ball {
	let b = bones(chain);
	let (root, mid, end) = (node_world_pos(&b[0]), node_world_pos(&b[1]), node_world_pos(&b[2]));
	Ball { center: sub(target, root), radius: js_max(1e-6, distance(root, mid) + distance(mid, end) - margin) }
}

/// Weighted projection onto a reach sphere in world-offset space: moving Y costs 16x as much as X/Z.
pub(crate) fn project_reach(offset: &mut V3, ball: &Ball) {
	let delta = sub(*offset, ball.center);
	if length(delta) <= ball.radius {
		return;
	}
	let (mut low, mut high) = (0.0f64, 16.0 * length(delta) / ball.radius);
	for _ in 0..32 {
		let t = (low + high) / 2.0;
		let d = js_hypot3(delta[0] / (1.0 + t), delta[1] / (1.0 + t / 16.0), delta[2] / (1.0 + t));
		if d > ball.radius {
			low = t;
		} else {
			high = t;
		}
	}
	*offset = [ball.center[0] + delta[0] / (1.0 + high), ball.center[1] + delta[1] / (1.0 + high / 16.0), ball.center[2] + delta[2] / (1.0 + high)];
}

/// Vector3.clampLength(min, max): divideScalar(length || 1), a multiply by the reciprocal, then
/// multiplyScalar(clamp(length, min, max)).
pub(crate) fn clamp_length(v: V3, min: f64, max: f64) -> V3 {
	let l = length(v);
	let r = 1.0 / if l == 0.0 || l.is_nan() { 1.0 } else { l };
	let s = js_max(min, js_min(max, l));
	[v[0] * r * s, v[1] * r * s, v[2] * r * s]
}

/// The hips offsets of a body pin over its whole range (look ahead: limb reach, both leg reaches, a floor-safe
/// +/-10 cm band, adjacent-offset speed balls), or None when the limb reaches every frame without help.
fn body_offsets(chains: &mut TVal, fk_joints: &mut TVal, pin: &TVal, apply_layer: &mut ApplyFrame, owm: &mut Option<ObjectWorldMatrix>) -> Res<Option<Vec<V3>>> {
	let track = pin.get("track").str().to_string();
	let mut samples: Vec<(Vec<Ball>, V3)> = Vec::new();
	let mut needs_assist = false;
	let mut min_y = -BODY_VERTICAL;
	let (start, end) = (pin.get("startFrame").num(), pin.get("endFrame").num());
	let mut frame = start;
	while frame <= end {
		let target = range_pin_target_world(pin, frame, owm)?;
		apply_layer(chains, fk_joints, frame);
		let chain = map_get(chains, &track).cloned().unwrap_or(TVal::Undef);
		let limb = reach_ball(&chain, target, REACH_MARGIN);
		needs_assist = needs_assist || length(limb.center) > limb.radius;
		let mut balls = vec![limb];
		for id in LEGS {
			if id == track {
				continue; // the pinned foot goes to its target, not its old plant
			}
			let leg = map_get(chains, id).cloned().unwrap_or(TVal::Undef);
			let plant = node_world_pos(&bones(&leg)[2]);
			balls.push(reach_ball(&leg, plant, 1e-5));
		}
		let joint = map_get(fk_joints, "hips").cloned().unwrap_or(TVal::Undef);
		let y = node_world_pos(joint.get("bone"))[1];
		let hips = match chain.get("contactHeights").get("Hips") {
			TVal::Undef | TVal::Null => 0.01,
			v => v.num(),
		};
		min_y = js_max(min_y, hips - y);
		samples.push((balls, [0.0; 3]));
		frame += 1.0;
	}
	if !needs_assist {
		return Ok(None);
	}
	let max_y = js_max(min_y, BODY_VERTICAL); // floor safety wins even on an already sunk clip
	let clamp_y = |o: &mut V3| o[1] = js_max(min_y, js_min(max_y, o[1]));
	let origin = Ball { center: [0.0; 3], radius: BODY_STEP };
	for _pass in 0..256 {
		let mut change: f64 = 0.0;
		for (balls, offset) in samples.iter_mut() {
			let before = *offset;
			for ball in balls.iter() {
				project_reach(offset, ball);
			}
			clamp_y(offset);
			change = js_max(change, distance(before, *offset));
		}
		for i in (1..samples.len()).rev() {
			let (a, b) = (samples[i - 1].1, samples[i].1);
			let delta = sub(b, a);
			let mut limited = delta;
			project_reach(&mut limited, &origin);
			let correction = [(delta[0] - limited[0]) * 0.5, (delta[1] - limited[1]) * 0.5, (delta[2] - limited[2]) * 0.5];
			samples[i - 1].1 = [a[0] + correction[0], a[1] + correction[1], a[2] + correction[2]];
			samples[i].1 = [b[0] - correction[0], b[1] - correction[1], b[2] - correction[2]];
			change = js_max(change, length(correction));
		}
		if change < 1e-7 {
			break;
		}
	}
	// Guarantee speed and floor limits even when the reach constraints conflict.
	for i in 0..samples.len() {
		let mut offset = samples[i].1;
		clamp_y(&mut offset);
		if i > 0 {
			let prev = samples[i - 1].1;
			let delta = clamp_length(sub(offset, prev), 0.0, BODY_STEP);
			offset = [prev[0] + delta[0], prev[1] + delta[1], prev[2] + delta[2]];
		}
		samples[i].1 = offset;
	}
	Ok(Some(samples.into_iter().map(|(_, o)| o).collect()))
}

/// What applyRangePin reads and calls (its one argument in the JS).
pub struct ApplyRangePin<'a> {
	pub chains: &'a mut TVal,
	pub fk_joints: &'a mut TVal,
	pub ik_state: &'a mut TVal,
	pub pin: &'a TVal,
	pub apply_raw: ApplyFrame<'a>,
	pub apply_layer: ApplyFrame<'a>,
	pub object_world_matrix: Option<ObjectWorldMatrix<'a>>,
}

fn quats(chain: &TVal) -> TVal {
	TVal::Arr(bones(chain).iter().map(|b| TVal::Quat(node_q(b))).collect())
}

/// `applyRangePin({ chains, fkJoints, ikState, pin, applyRaw, applyLayer, objectWorldMatrix })`: solve `pin` over
/// the existing motion and answer its keys without writing them: { entries: Map(frame -> Map(track -> key)),
/// residuals: [{ frame, errorM }] }. This pin's own keys are held out of `ikState` while the layer is posed; the rig
/// and the layer are left as they were found.
pub fn apply_range_pin(a: ApplyRangePin) -> Res<TVal> {
	let ApplyRangePin { chains, fk_joints, ik_state, pin, apply_raw, apply_layer, mut object_world_matrix } = a;
	chain_for(chains, pin.get("track"))?;
	let own = take_pin_keys(ik_state, pin.get("id"));
	let held = (chains.clone(), fk_joints.clone());
	let out = (|| -> Res<TVal> {
		let track = pin.get("track").str().to_string();
		let body = pin.get("reach") == &TVal::Str("body".into());
		let has_joint = map_get(fk_joints, "hips").is_some();
		if body && !has_joint {
			return Err(pin_error("UNKNOWN_TRACK", "Body reach needs a hips joint."));
		}
		let mut apply_layer = apply_layer;
		let offsets = if body { body_offsets(chains, fk_joints, pin, &mut apply_layer, &mut object_world_matrix)? } else { None };
		let ids: Vec<TVal> = if offsets.is_some() {
			match range_pin_tracks(pin) {
				TVal::Arr(v) => v,
				_ => Vec::new(),
			}
		} else {
			vec![pin.get("track").clone()]
		};
		let mut entries: Vec<(TVal, TVal)> = Vec::new();
		let mut residuals: Vec<TVal> = Vec::new();
		let (start, end) = (pin.get("startFrame").num(), pin.get("endFrame").num());
		let mut frame = start;
		while frame <= end {
			let target = range_pin_target_world(pin, frame, &mut object_world_matrix)?;
			apply_raw(chains, fk_joints, frame);
			let base_quats = TVal::Map(ids.iter().filter_map(|id| map_get(chains, id.str()).filter(|_| matches!(id, TVal::Str(_))).map(|c| (id.clone(), quats(c)))).collect());
			let base_positions = if offsets.is_some() {
				let joint = map_get(fk_joints, "hips").unwrap();
				TVal::Map(vec![(TVal::Str("hips".into()), TVal::V3(node_p(joint.get("bone"))))])
			} else {
				TVal::Null
			};
			apply_layer(chains, fk_joints, frame);
			let mut plants: Vec<(&str, V3)> = Vec::new();
			if let Some(offsets) = &offsets {
				for id in LEGS {
					plants.push((id, node_world_pos(&bones(map_get(chains, id).unwrap_or(&TVal::Undef)).get(2).cloned().unwrap_or(TVal::Undef))));
				}
				let chain = map_get(chains, &track).unwrap().clone();
				let joint = map_get_mut(fk_joints, "hips").unwrap();
				let start_pos = node_p(joint.get("bone"));
				ik_solve_hips_translate_to_floor(joint, offsets[(frame - start) as usize], start_pos, 0.0, chain.get("contactHeights"), chain.get("contactRadii"));
				for (id, plant) in &plants {
					if let Some(leg) = map_get_mut(chains, id) {
						ik_solve_ik_exact(leg, *plant);
					}
				}
			}
			let chain = map_get_mut(chains, &track).unwrap();
			ik_solve_ik_exact(chain, target);
			let effector = node_world_pos(&bones(chain)[2]);
			let mut residual = vec![("frame".to_string(), TVal::Num(frame)), ("errorM".to_string(), TVal::Num(distance(effector, target)))];
			if body {
				// a pinned foot intentionally leaves its old clip position; only supporting feet count
				let mut feet: f64 = 0.0;
				for (id, plant) in plants.iter().filter(|(id, _)| *id != track) {
					let at = node_world_pos(&bones(map_get(chains, id).unwrap_or(&TVal::Undef)).get(2).cloned().unwrap_or(TVal::Undef));
					feet = js_max(feet, distance(at, *plant));
				}
				residual.push(("feetErrorM".into(), TVal::Num(feet)));
			}
			residuals.push(TVal::Obj(residual));
			let mut scratch = ik_create_ik_state();
			ik_bake_keyframe(chains, &mut scratch, frame, fk_joints, &TVal::Arr(ids.clone()), &base_positions, &base_quats);
			let mut entry = match scratch.get("keys") {
				TVal::Map(e) => e.iter().find(|(f, _)| *f == TVal::Num(frame)).map(|(_, v)| v.clone()),
				_ => None,
			}
			.ok_or_else(|| throw("TypeError", None, "Cannot read properties of undefined (reading 'values')"))?;
			if let TVal::Map(keys) = &mut entry {
				for (_, key) in keys.iter_mut() {
					obj_set(key, "blend", pin.get("blend").clone());
					obj_set(key, "pin", pin.get("id").clone());
				}
			}
			if let Some(slot) = entries.iter_mut().find(|(f, _)| *f == TVal::Num(frame)) {
				slot.1 = entry;
			} else {
				entries.push((TVal::Num(frame), entry));
			}
			frame += 1.0;
		}
		Ok(TVal::Obj(vec![("entries".into(), TVal::Map(entries)), ("residuals".into(), TVal::Arr(residuals))]))
	})();
	*chains = held.0;
	*fk_joints = held.1;
	put_pin_keys(ik_state, own);
	out
}

/// A traced `objectWorldMatrix` callback: the page's answers it through rangePinObjectMatrixAt, whose recorded
/// results stand in for it inside a trace check.
fn traced_object_matrix(_id: &str, _frame: f64) -> Option<M4> {
	match trace::answer("range-pin-object-transform.js#rangePinObjectMatrixAt") {
		Some(TVal::M4(m)) => Some(m),
		_ => None,
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("rangePinTracks", |c: &mut Call| -> Res<TVal> { Ok(range_pin_tracks(c.arg(0))) }),
	("normalizeRangePin", |c: &mut Call| -> Res<TVal> { normalize_range_pin(c.arg(0), c.arg(1)) }),
	("rangePinTargetWorld", |c: &mut Call| -> Res<TVal> {
		let mut f = traced_object_matrix;
		let mut owm: Option<ObjectWorldMatrix> = if matches!(c.arg(2).get("objectWorldMatrix"), TVal::Fn(_)) { Some(&mut f) } else { None };
		Ok(TVal::V3(range_pin_target_world(c.arg(0), trace::num(c.arg(1)), &mut owm)?))
	}),
	("removeRangePinKeys", |c: &mut Call| -> Res<TVal> {
		let id = trace::string(c.arg(1)).to_string();
		Ok(TVal::Num(remove_range_pin_keys(&mut c.args[0], &id)))
	}),
	("captureRangePinTarget", |c: &mut Call| -> Res<TVal> {
		let arg = c.arg(0).clone();
		let (mut chains, mut fk) = (arg.get("chains").clone(), TVal::Null);
		// a page applyFrame that changes the pose is not in a recording; the cases' applyFrame leaves it as it is
		let mut apply = |_: &mut TVal, _: &mut TVal, _: f64| {};
		let mut f = traced_object_matrix;
		let owm: Option<ObjectWorldMatrix> = if matches!(arg.get("objectWorldMatrix"), TVal::Fn(_)) { Some(&mut f) } else { None };
		let space = match arg.get("space") {
			TVal::Undef => "world".to_string(),
			v => js_string(v),
		};
		let out = capture_range_pin_target(&mut chains, &mut fk, arg.get("track"), arg.get("frame").num(), &mut apply, &space, arg.get("objectId"), owm);
		obj_set(&mut c.args[0], "chains", chains);
		out
	}),
	("applyRangePin", |c: &mut Call| -> Res<TVal> {
		let arg = c.arg(0).clone();
		let (mut chains, mut fk, mut state, pin) = (arg.get("chains").clone(), arg.get("fkJoints").clone(), arg.get("ikState").clone(), arg.get("pin").clone());
		// the page's callbacks pose the rig from the take; inside a trace check their effect is not replayed
		let mut raw = |_: &mut TVal, _: &mut TVal, _: f64| {};
		let mut layer = |_: &mut TVal, _: &mut TVal, _: f64| {};
		let mut f = traced_object_matrix;
		let owm: Option<ObjectWorldMatrix> = if matches!(arg.get("objectWorldMatrix"), TVal::Fn(_)) { Some(&mut f) } else { None };
		let out = apply_range_pin(ApplyRangePin { chains: &mut chains, fk_joints: &mut fk, ik_state: &mut state, pin: &pin, apply_raw: &mut raw, apply_layer: &mut layer, object_world_matrix: owm });
		let a0 = &mut c.args[0];
		for (k, v) in [("chains", chains), ("fkJoints", fk), ("ikState", state)] {
			if !matches!(a0.get(k), TVal::Undef) {
				obj_set(a0, k, v);
			}
		}
		out
	}),
];

#[cfg(test)]
mod tests {
	use crate::trace::{decode, Bins, Call};
	use cc_doc::json::{self, Value};

	/// Body reach offsets (bodyOffsets) on cases the JS answered (`CC_POSE_DRAG_BODY=<cases.json>`, made by the lane
	/// notes' body-cases.mjs; run with --ignored): per case the pose after each applyLayer and the object matrices are
	/// handed back in the JS's order; the offsets are compared by the oracle's rule and bit for bit.
	#[test]
	#[ignore]
	fn body_offsets_cases() {
		use super::*;
		let Some(file) = std::env::var_os("CC_POSE_DRAG_BODY") else { return };
		let doc = json::parse(&std::fs::read_to_string(file).unwrap()).unwrap();
		let bins = Bins(Default::default());
		let (mut same, mut exact, mut differ) = (0, 0, Vec::new());
		let cases = doc.as_arr().unwrap();
		for (n, c) in cases.iter().enumerate() {
			let pin = decode(c.get("pin").unwrap(), &bins);
			let mut frames: std::collections::VecDeque<TVal> = c.get("frames").and_then(Value::as_arr).unwrap().iter().map(|f| decode(f, &bins)).collect();
			let mats: Vec<(f64, M4)> = c.get("matrices").and_then(Value::as_arr).unwrap().iter().map(|m| {
				let a = m.as_arr().unwrap();
				let e: Vec<f64> = a[1].as_arr().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
				(a[0].as_f64().unwrap(), e.try_into().unwrap())
			}).collect();
			let first = frames.front().cloned().unwrap();
			let (mut chains, mut fk) = (first.get("chains").clone(), first.get("fkJoints").clone());
			let mut layer = |c: &mut TVal, f: &mut TVal, _: f64| {
				let pose = frames.pop_front().unwrap();
				*c = pose.get("chains").clone();
				*f = pose.get("fkJoints").clone();
			};
			let mut layer_ref: ApplyFrame = &mut layer;
			let mut owm_fn = |_: &str, frame: f64| mats.iter().find(|(f, _)| *f == frame).map(|(_, m)| *m);
			let mut owm: Option<ObjectWorldMatrix> = Some(&mut owm_fn);
			let got = body_offsets(&mut chains, &mut fk, &pin, &mut layer_ref, &mut owm).unwrap();
			let want = c.get("offsets").unwrap();
			let ok = match (&got, want) {
				(None, Value::Null) => (true, true),
				(Some(g), Value::Arr(w)) if g.len() == w.len() => {
					let w: Vec<V3> = w.iter().map(|o| { let a = o.as_arr().unwrap(); [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()] }).collect();
					(g.iter().zip(&w).all(|(a, b)| (0..3).all(|i| trace::near(a[i], b[i]))), g.iter().zip(&w).all(|(a, b)| a == b))
				}
				_ => (false, false),
			};
			if ok.0 { same += 1 } else { differ.push(n) }
			if ok.1 { exact += 1 }
		}
		println!("BODY cases {} same {same} bit-exact {exact} differ {:?}", cases.len(), differ);
		assert!(differ.is_empty());
	}

	/// The port's time per call on a corpus of calls (`CC_POSE_DRAG_BENCH=<traces dir>`; run with --ignored): each
	/// adapter on each sample, the arguments cloned outside the timer, 2,000 rounds.
	#[test]
	#[ignore]
	fn bench_corpus() {
		let Some(dir) = std::env::var_os("CC_POSE_DRAG_BENCH") else { return };
		let dir = std::path::PathBuf::from(dir);
		let mods = [("motion/range-pin.js", super::ADAPTERS), ("motion/physics-review.js", crate::m::motion_physics_review::ADAPTERS), ("motion3/qa/checks.js", crate::m::motion3_qa_checks::ADAPTERS), ("range-pin-object-transform.js", crate::m::range_pin_object_transform::ADAPTERS), ("motion/ik-drag.js", crate::m::motion_ik_drag::ADAPTERS)];
		for (module, adapters) in mods {
			for (name, adapter) in adapters.iter() {
				if ["removeRangePinKeys", "applyRangePin", "clampDragTarget", "bakeIkDragRange", "bakeIkDragKey", "solveDragTarget", "ikDragTouch", "chainsChangedBy"].contains(name) {
					continue;
				}
				let Ok(text) = std::fs::read_to_string(dir.join(module).join(format!("{name}.json"))) else { continue };
				let doc = json::parse(&text).unwrap();
				let bins = Bins(doc.get("bins").and_then(Value::as_obj).unwrap_or(&[]).iter().cloned().collect());
				let samples: Vec<Vec<crate::trace::TVal>> = doc.get("samples").and_then(Value::as_arr).unwrap().iter().map(|s| match decode(s.get("args").unwrap(), &bins) {
					crate::trace::TVal::Arr(a) => a,
					_ => Vec::new(),
				}).collect();
				let mut ns = 0u128;
				let rounds = 2000;
				for _ in 0..rounds {
					for args in &samples {
						let mut call = Call { args: args.clone(), not_ported: false };
						let t = std::time::Instant::now();
						let _ = std::hint::black_box(adapter(&mut call));
						ns += t.elapsed().as_nanos();
					}
				}
				println!("BENCH {module}#{name} calls {} ns_per_call {:.1}", samples.len() * rounds, ns as f64 / (samples.len() * rounds) as f64);
			}
		}
	}
}
