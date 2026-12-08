//! Port of `src/motion/fingers.js` (169 lines at 7ce50923), lane pose-rig: finger posing for the IK layer. Every finger
//! bone (Thumb, Index, Middle, Ring, Pinky 1..3 per side) is an FK joint track ("leftIndex2"); a finger bends about one
//! hinge axis per bone, perpendicular to the bone and to the palm normal, relative to the bind and clamped per joint.
//!
//! Typed on cc-pose's `Rig` (types.rs): `Finger`, `HingeCache` (the JS hingeCache, a first-call cache per bone: the
//! caller keeps one per rig, as the JS's WeakMap keeps one per bone object), `resolve_fingers_rig`, `finger_curl_rig`,
//! `rest_fingers_rig`, `finger_tip_rig`, `solve_finger_curl_rig`, `solve_finger_reach_rig`, `solve_finger_gesture_rig`.
//! The functions with the stubs' signatures (calls across lanes) take and give the JS values.
//!
//! Rules 1 and 2: the finger names (Thumb, Index, Middle, Ring, Pinky), the `mixamorig<Side>Hand...` bone names and the
//! per-joint limits are per-rig data the JS has, ported as they are. The owner ruled fingers out of previs earlier (a
//! video model draws the hands); the port keeps them (PORT-pose.md, owner decisions).
use super::motion3_compiler_math::r3::{js_max, js_min};
use super::poses::{self, Traced};
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use cc_doc::math;
use cc_view::scene::three_object as t;

const FINGER_NAMES: [&str; 5] = ["Thumb", "Index", "Middle", "Ring", "Pinky"];
const DEG: f64 = math::PI / 180.0;
/// [min, max] bend in degrees per joint (base, middle, tip). The thumb folds across the palm, less far.
const LIMITS_THUMB: [[f64; 2]; 3] = [[-20.0, 50.0], [-10.0, 60.0], [-10.0, 75.0]];
const LIMITS_OTHER: [[f64; 2]; 3] = [[-15.0, 90.0], [0.0, 100.0], [0.0, 80.0]];

fn limits_of(name: &str) -> [[f64; 2]; 3] {
	if name == "Thumb" {
		LIMITS_THUMB
	} else {
		LIMITS_OTHER
	}
}

fn finger_track_id(side: &str, name: &str, joint: usize) -> String {
	format!("{}{name}{joint}", side.to_lowercase())
}

/// FINGER_PRESETS: per preset the curl of each finger.
pub const FINGER_PRESETS: [(&str, [(&str, f64); 5]); 3] = [
	("open", [("Thumb", 0.0), ("Index", 0.0), ("Middle", 0.0), ("Ring", 0.0), ("Pinky", 0.0)]),
	("fist", [("Thumb", 0.7), ("Index", 1.0), ("Middle", 1.0), ("Ring", 1.0), ("Pinky", 1.0)]),
	("point", [("Thumb", 0.7), ("Index", 0.0), ("Middle", 1.0), ("Ring", 1.0), ("Pinky", 1.0)]),
];

/// One finger of a rig: its three bones (rig node indices), its tip bone, hinge axes (in each bone's own frame), bind
/// turns, limits and track ids.
#[derive(Clone, Debug, PartialEq)]
pub struct Finger {
	pub id: String,
	pub side: String,
	pub name: String,
	pub bones: [usize; 3],
	pub tip: Option<usize>,
	pub axes: [V3; 3],
	pub bind_quats: [Q; 3],
	pub limits: [[f64; 2]; 3],
	pub track_ids: [String; 3],
}

/// The JS hingeCache: a bone's hinge axis, measured on its first resolve and kept.
#[derive(Clone, Debug, Default)]
pub struct HingeCache(pub Vec<(usize, V3)>);

/// The FK joint record resolveFingers adds for a finger bone, besides `FkJoint`: the track's label and child bone
/// name, and the finger it belongs to (a field types.rs's FkJoint does not have; kept here, named in the handoff).
#[derive(Clone, Debug, PartialEq)]
pub struct FingerTrack {
	pub joint: FkJoint,
	pub label: String,
	pub bone_name: String,
	pub child_name: Option<String>,
	/// The finger's index in resolveFingers's answer.
	pub finger: usize,
}

fn world_pos(rig: &Rig, i: usize) -> V3 {
	let w = &rig.world[i];
	[w[12], w[13], w[14]]
}

fn world_quat(rig: &Rig, i: usize) -> Q {
	t::decompose(&rig.world[i]).1
}

/// findBone (motion/find-bone.js, lane pose-ik): the first bone in traverse order whose normalised name equals or
/// ends with the normalised `name`. Written here as the JS has it (10 lines) so this lane does not wait on that one.
/// `bones`: the rig's bones in traverse order with their normalised names (`bone_names`).
fn find_bone(bones: &[(usize, String)], name: &str) -> Option<usize> {
	let target = cc_view::scene::rig_model::normalize_bone_name(name);
	bones.iter().find(|(_, norm)| *norm == target || norm.ends_with(&target)).map(|(i, _)| *i)
}

fn bone_names(rig: &Rig) -> Vec<(usize, String)> {
	poses::traverse(rig, 0).into_iter().filter(|&i| rig.nodes[i].kind == NodeKind::Bone).map(|i| (i, cc_view::scene::rig_model::normalize_bone_name(&rig.nodes[i].name))).collect()
}

fn bind_of(rig: &Rig, bone: usize) -> Option<(V3, Q)> {
	rig.pose_bind.as_ref()?.iter().find(|(i, _, _)| *i == bone).map(|(_, p, q)| (*p, *q))
}

/// The palm normal, pointing to the side the fingers curl toward (the thumb's side of the knuckle plane).
fn palm_normal(rig: &Rig, hand: usize, index1: usize, pinky1: usize, middle1: usize, thumb2: Option<usize>) -> V3 {
	let hand_pos = world_pos(rig, hand);
	let forward = t::sub(world_pos(rig, middle1), hand_pos);
	let across = t::sub(world_pos(rig, index1), world_pos(rig, pinky1));
	let mut normal = t::normalize(t::cross(forward, across));
	let knuckles = t::scale(t::add(world_pos(rig, index1), world_pos(rig, pinky1)), 0.5);
	if let Some(th) = thumb2 {
		if t::dot(t::sub(world_pos(rig, th), knuckles), normal) < 0.0 {
			normal = [-normal[0], -normal[1], -normal[2]];
		}
	}
	normal
}

/// The bone's hinge axis in its own local frame, measured once per bone (a hinge turn leaves it fixed).
fn hinge_axis(rig: &Rig, cache: &mut HingeCache, bone: usize, child: usize, normal: V3) -> Option<V3> {
	if let Some((_, a)) = cache.0.iter().find(|(b, _)| *b == bone) {
		return Some(*a);
	}
	let dir = t::normalize(t::sub(world_pos(rig, child), world_pos(rig, bone)));
	let world = t::cross(dir, normal);
	if t::length_sq(world) < 1e-8 {
		return None;
	}
	let axis = t::apply_quat(t::normalize(world), t::q_invert(world_quat(rig, bone)));
	cache.0.push((bone, axis));
	Some(axis)
}

/// `resolveFingers(rig, fkJoints)`: the fingers of a rig ("leftIndex" ... in side then FINGER_NAMES order), each bone
/// added to `fk_joints` under its track id (a Map's set: an id already there keeps its place). A rig without finger
/// bones, or a finger missing one, has no entry. Updates the rig's world matrices first.
pub fn resolve_fingers_rig(rig: &mut Rig, fk_joints: &mut Vec<FingerTrack>, cache: &mut HingeCache) -> Vec<Finger> {
	let mut fingers: Vec<Finger> = Vec::new();
	poses::update_all(rig);
	let names = bone_names(rig);
	for side in ["Left", "Right"] {
		let bone = |name: &str| find_bone(&names, &format!("mixamorig{side}{name}"));
		let (Some(hand), Some(index1), Some(pinky1), Some(middle1)) = (bone("Hand"), bone("HandIndex1"), bone("HandPinky1"), bone("HandMiddle1")) else { continue };
		let normal = palm_normal(rig, hand, index1, pinky1, middle1, bone("HandThumb2"));
		for name in FINGER_NAMES {
			let found: Vec<Option<usize>> = (1..=3).map(|j| bone(&format!("Hand{name}{j}"))).collect();
			if found.iter().any(Option::is_none) {
				continue;
			}
			let bones = [found[0].unwrap(), found[1].unwrap(), found[2].unwrap()];
			let tip = bone(&format!("Hand{name}4"));
			let mut axes = [[0.0; 3]; 3];
			let mut ok = true;
			for i in 0..3 {
				let child = if i < 2 { Some(bones[i + 1]) } else { tip.or_else(|| rig.nodes[bones[i]].children.first().copied()) };
				// a bone with no child to run to: the JS reads a property of undefined and throws (an engine error)
				let Some(child) = child else { panic!("TypeError: Cannot read properties of undefined (reading 'getWorldPosition')") };
				match hinge_axis(rig, cache, bones[i], child, normal) {
					Some(a) => axes[i] = a,
					None => {
						ok = false;
						break;
					}
				}
			}
			if !ok {
				continue;
			}
			let id = format!("{}{name}", side.to_lowercase());
			let track_ids = [finger_track_id(side, name, 1), finger_track_id(side, name, 2), finger_track_id(side, name, 3)];
			let bind_quats = bones.map(|b| bind_of(rig, b).map(|(_, q)| q).unwrap_or(rig.nodes[b].quaternion));
			let finger = Finger { id: id.clone(), side: side.to_string(), name: name.to_string(), bones, tip, axes, bind_quats, limits: limits_of(name), track_ids: track_ids.clone() };
			let at = match fingers.iter().position(|f| f.id == id) {
				Some(k) => {
					fingers[k] = finger;
					k
				}
				None => {
					fingers.push(finger);
					fingers.len() - 1
				}
			};
			for (i, &entry) in bones.iter().enumerate() {
				let child = if i < 2 { Some(bones[i + 1]) } else { tip };
				let record = FingerTrack {
					joint: FkJoint { track: track_ids[i].clone(), bone: entry, child, bind_pos: bind_of(rig, entry).map(|(p, _)| p).unwrap_or(rig.nodes[entry].position) },
					label: format!("{side} {name} {}", i + 1),
					bone_name: rig.nodes[entry].name.clone(),
					child_name: child.map(|c| rig.nodes[c].name.clone()),
					finger: at,
				};
				match fk_joints.iter_mut().find(|r| r.joint.track == track_ids[i]) {
					Some(r) => *r = record,
					None => fk_joints.push(record),
				}
			}
		}
	}
	fingers
}

/// The joint's current bend around its hinge, in radians from bind.
fn joint_angle(rig: &Rig, finger: &Finger, i: usize) -> f64 {
	let rel = t::q_mul(t::q_invert(finger.bind_quats[i]), rig.nodes[finger.bones[i]].quaternion);
	let axis = finger.axes[i];
	2.0 * math::atan2(rel[0] * axis[0] + rel[1] * axis[1] + rel[2] * axis[2], rel[3])
}

fn q_axis_angle(axis: V3, angle: f64) -> Q {
	let half = angle / 2.0;
	let s = math::sin(half);
	[axis[0] * s, axis[1] * s, axis[2] * s, math::cos(half)]
}

/// Sets the joint's bend around its hinge and keeps the rest of the bone's turn from bind (the swing): only the
/// twist about the hinge is replaced.
fn set_joint_angle(rig: &mut Rig, finger: &Finger, i: usize, angle: f64) {
	let [min, max] = finger.limits[i];
	let axis = finger.axes[i];
	let clamped = js_min(max * DEG, js_max(min * DEG, angle));
	let bone = finger.bones[i];
	let rel = t::q_mul(t::q_invert(finger.bind_quats[i]), rig.nodes[bone].quaternion);
	let along = rel[0] * axis[0] + rel[1] * axis[1] + rel[2] * axis[2];
	let twist = [axis[0] * along, axis[1] * along, axis[2] * along, rel[3]];
	let len_sq = twist[0] * twist[0] + twist[1] * twist[1] + twist[2] * twist[2] + twist[3] * twist[3];
	let swing = if len_sq < 1e-12 { rel } else { t::q_mul(rel, t::q_invert(t::q_normalize(twist))) };
	rig.nodes[bone].quaternion = t::q_mul(t::q_mul(finger.bind_quats[i], swing), q_axis_angle(axis, clamped));
	poses::update_world(rig, bone);
}

/// `fingerTip(finger)`: the fingertip in world space, the tip bone or the last bone extended by its own length.
pub fn finger_tip_rig(rig: &Rig, finger: &Finger) -> V3 {
	if let Some(tip) = finger.tip {
		return world_pos(rig, tip);
	}
	let end = world_pos(rig, finger.bones[2]);
	let mid = world_pos(rig, finger.bones[1]);
	t::add(end, t::sub(end, mid))
}

/// `fingerCurl(finger)`: how curled the finger is now, 0..1 (the mean of the joints' share of their maximum bend).
pub fn finger_curl_rig(rig: &Rig, finger: &Finger) -> f64 {
	let sum: f64 = (0..3).map(|i| js_max(0.0, joint_angle(rig, finger, i)) / (finger.limits[i][1] * DEG)).fold(0.0, |s, v| s + v);
	js_min(1.0, sum / 3.0)
}

/// `solveFingerCurl(finger, amount)`: curls the whole finger to `amount` (0 straight, 1 every joint at its maximum),
/// each joint moving the same fraction of the way, so a bent finger keeps its shape.
pub fn solve_finger_curl_rig(rig: &mut Rig, finger: &Finger, amount: f64) {
	let t = js_min(1.0, js_max(0.0, amount));
	let now = finger_curl_rig(rig, finger);
	let share = |rig: &Rig, i: usize| js_max(0.0, joint_angle(rig, finger, i)) / (finger.limits[i][1] * DEG);
	let shares: Vec<f64> = (0..3).map(|i| if t <= now { share(rig, i) * (if now > 1e-6 { t / now } else { 0.0 }) } else { share(rig, i) + (1.0 - share(rig, i)) * ((t - now) / (1.0 - now)) }).collect();
	for (i, value) in shares.iter().enumerate() {
		set_joint_angle(rig, finger, i, value * finger.limits[i][1] * DEG);
	}
}

/// `restFingers(fkJoints)`: every finger back at its bind turn.
pub fn rest_fingers_rig(rig: &mut Rig, fingers: &[Finger]) {
	for finger in fingers {
		for (i, &bone) in finger.bones.iter().enumerate() {
			rig.nodes[bone].quaternion = finger.bind_quats[i];
			poses::update_world(rig, bone);
		}
	}
}

/// Vector3.projectOnPlane.
fn project_on_plane(v: V3, n: V3) -> V3 {
	let d = t::length_sq(n);
	let along = if d == 0.0 { [0.0; 3] } else { t::scale(n, t::dot(n, v) / d) };
	t::sub(v, along)
}

/// `solveFingerReach(finger, target, iterations = 20)`: fingertip IK, cyclic coordinate descent over the three hinges
/// toward `target`, inside each joint's limits.
pub fn solve_finger_reach_rig(rig: &mut Rig, finger: &Finger, target: V3, iterations: usize) {
	for _ in 0..iterations {
		for i in (0..3).rev() {
			let bone = finger.bones[i];
			let joint = world_pos(rig, bone);
			let tip = finger_tip_rig(rig, finger);
			let axis = t::normalize(t::apply_quat(finger.axes[i], world_quat(rig, bone)));
			let to_tip = project_on_plane(t::sub(tip, joint), axis);
			let to_target = project_on_plane(t::sub(target, joint), axis);
			if t::length_sq(to_tip) < 1e-12 || t::length_sq(to_target) < 1e-12 {
				continue;
			}
			let delta = math::atan2(t::dot(t::cross(to_tip, to_target), axis), t::dot(to_tip, to_target));
			let a = joint_angle(rig, finger, i);
			set_joint_angle(rig, finger, i, a + delta);
		}
		if math::sqrt(t::distance_sq(finger_tip_rig(rig, finger), target)) < 1e-4 {
			break;
		}
	}
}

/// One pose-mode gesture on a finger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
	/// { curl }: bends the whole finger (the panel).
	Curl(f64),
	/// A world point: the fingertip's IK target.
	Reach(V3),
}

/// `solveFingerGesture(finger, target, touch)`: one gesture on a finger; every joint of the finger is keyed (touch).
pub fn solve_finger_gesture_rig(rig: &mut Rig, finger: Option<&Finger>, target: Gesture, touch: &mut dyn FnMut(&str)) {
	let Some(finger) = finger else { return };
	match target {
		Gesture::Curl(c) => solve_finger_curl_rig(rig, finger, c),
		Gesture::Reach(p) => solve_finger_reach_rig(rig, finger, p, 20),
	}
	for id in &finger.track_ids {
		touch(id);
	}
}

// ---------------------------------------------------------------------------------------------------------------
// JS values

/// A finger JS value (resolveFingers's record) as a `Finger` of the traced rig; None when the value is not one (a
/// part the trace cut).
pub fn finger_of(tr: &Traced, v: &TVal) -> Option<Finger> {
	let TVal::Obj(_) = v else { return None };
	let bone = |b: &TVal| tr.index_of(b);
	let bones = [bone(v.get("bones").at(0))?, bone(v.get("bones").at(1))?, bone(v.get("bones").at(2))?];
	let lim = |i: usize| {
		let l = v.get("limits").at(i);
		[l.at(0).num(), l.at(1).num()]
	};
	let name = v.get("name").str().to_string();
	let limits = if matches!(v.get("limits"), TVal::Arr(_)) { [lim(0), lim(1), lim(2)] } else { limits_of(&name) };
	Some(Finger {
		id: v.get("id").str().to_string(),
		side: v.get("side").str().to_string(),
		name,
		bones,
		tip: tr.index_of(v.get("tip")),
		axes: [0, 1, 2].map(|i| trace::v3(v.get("axes").at(i))),
		bind_quats: [0, 1, 2].map(|i| trace::quat(v.get("bindQuats").at(i))),
		limits,
		track_ids: [0, 1, 2].map(|i| v.get("trackIds").at(i).str().to_string()),
	})
}

/// A finger as the JS value resolveFingers makes.
pub fn finger_tval(tr: &Traced, f: &Finger) -> TVal {
	let s = |x: &str| TVal::Str(x.to_string());
	TVal::Obj(vec![
		("id".into(), s(&f.id)),
		("side".into(), s(&f.side)),
		("name".into(), s(&f.name)),
		("bones".into(), TVal::Arr(f.bones.iter().map(|b| tr.node(*b)).collect())),
		("tip".into(), f.tip.map(|b| tr.node(b)).unwrap_or(TVal::Null)),
		("axes".into(), TVal::Arr(f.axes.iter().map(|a| TVal::V3(*a)).collect())),
		("bindQuats".into(), TVal::Arr(f.bind_quats.iter().map(|q| TVal::Quat(*q)).collect())),
		("limits".into(), TVal::Arr(f.limits.iter().map(|l| TVal::Arr(vec![TVal::Num(l[0]), TVal::Num(l[1])])).collect())),
		("trackIds".into(), TVal::Arr(f.track_ids.iter().map(|x| s(x)).collect())),
	])
}

fn record_tval(tr: &Traced, r: &FingerTrack, finger: &TVal) -> TVal {
	let track = TVal::Obj(vec![
		("id".into(), TVal::Str(r.joint.track.clone())),
		("label".into(), TVal::Str(r.label.clone())),
		("bone".into(), TVal::Str(r.bone_name.clone())),
		("child".into(), r.child_name.clone().map(TVal::Str).unwrap_or(TVal::Null)),
		("finger".into(), TVal::Bool(true)),
		("group".into(), TVal::Str("finger".into())),
		("visibilityDepth".into(), TVal::Num(0.05)),
	]);
	TVal::Obj(vec![
		("track".into(), track),
		("bone".into(), tr.node(r.joint.bone)),
		("child".into(), r.joint.child.map(|c| tr.node(c)).unwrap_or(TVal::Null)),
		("finger".into(), finger.clone()),
		("bindPos".into(), TVal::V3(r.joint.bind_pos)),
	])
}

/// The fingers of an FK joint map (JS value): each finger joint record's finger, by finger id, first place kept. A
/// record whose finger the trace cut (a repeat of one met before) adds nothing new.
fn fingers_of_values(fk_joints: &TVal) -> Vec<(String, TVal)> {
	let mut out: Vec<(String, TVal)> = Vec::new();
	if let TVal::Map(entries) = fk_joints {
		for (_, record) in entries {
			let f = record.get("finger");
			if !f.truthy() || matches!(f, TVal::Cut) {
				continue;
			}
			let id = f.get("id").str().to_string();
			match out.iter_mut().find(|(k, _)| *k == id) {
				Some(e) => e.1 = f.clone(),
				None => out.push((id, f.clone())),
			}
		}
	}
	out
}

/// resolveFingers on JS values: changes `rig` (world matrices) and `fk_joints` (the finger tracks added) in place and
/// answers the Map of fingers.
pub fn resolve_fingers_in(rig: &mut TVal, fk_joints: &mut TVal, cache: &mut HingeCache) -> TVal {
	let mut tr = Traced::of(&[rig, fk_joints]);
	let mut tracks = Vec::new();
	let fingers = resolve_fingers_rig(&mut tr.rig, &mut tracks, cache);
	let finger_vals: Vec<TVal> = fingers.iter().map(|f| finger_tval(&tr, f)).collect();
	*rig = tr.rewrite(rig);
	let mut entries = match tr.rewrite(fk_joints) {
		TVal::Map(e) => e,
		_ => Vec::new(),
	};
	for r in &tracks {
		let v = record_tval(&tr, r, &finger_vals[r.finger]);
		let key = TVal::Str(r.joint.track.clone());
		match entries.iter_mut().find(|(k, _)| *k == key) {
			Some(e) => e.1 = v,
			None => entries.push((key, v)),
		}
	}
	*fk_joints = TVal::Map(entries);
	TVal::Map(fingers.iter().zip(finger_vals).map(|(f, v)| (TVal::Str(f.id.clone()), v)).collect())
}

/// restFingers on JS values: the bones' changes written back into `fk_joints`.
pub fn rest_fingers_in(fk_joints: &mut TVal) {
	let mut tr = Traced::of(&[fk_joints]);
	let fingers: Vec<Finger> = fingers_of_values(fk_joints).iter().filter_map(|(_, f)| finger_of(&tr, f)).collect();
	rest_fingers_rig(&mut tr.rig, &fingers);
	*fk_joints = tr.rewrite(fk_joints);
}

// ---- the stubs' signatures (calls across lanes) ----

/// `resolveFingers` (motion/fingers.js): answers the Map of fingers (a cold hinge cache); the changes it makes are
/// `resolve_fingers_in` / `resolve_fingers_rig`.
pub fn resolve_fingers(rig: &TVal, fk_joints: &TVal) -> TVal {
	let (mut r, mut f) = (rig.clone(), fk_joints.clone());
	resolve_fingers_in(&mut r, &mut f, &mut HingeCache::default())
}

/// `fingerTip` (motion/fingers.js).
pub fn finger_tip(finger: &TVal, _out: &TVal) -> TVal {
	let tr = Traced::of(&[finger]);
	match finger_of(&tr, finger) {
		Some(f) => TVal::V3(finger_tip_rig(&tr.rig, &f)),
		None => TVal::Undef,
	}
}

/// `solveFingerCurl` (motion/fingers.js): answers undefined; the turns are set by `solve_finger_curl_rig`.
pub fn solve_finger_curl(_finger: &TVal, _amount: &TVal) -> TVal {
	TVal::Undef
}

/// `restFingers` (motion/fingers.js): answers undefined; the turns are set by `rest_fingers_in` / `rest_fingers_rig`.
pub fn rest_fingers(fk_joints: &TVal) -> TVal {
	let mut v = fk_joints.clone();
	rest_fingers_in(&mut v);
	TVal::Undef
}

/// `fingerCurl` (motion/fingers.js).
pub fn finger_curl(finger: &TVal) -> f64 {
	let tr = Traced::of(&[finger]);
	finger_of(&tr, finger).map(|f| finger_curl_rig(&tr.rig, &f)).unwrap_or(f64::NAN)
}

/// `solveFingerReach` (motion/fingers.js): answers undefined; the turns are set by `solve_finger_reach_rig`.
pub fn solve_finger_reach(_finger: &TVal, _target: &TVal, _iterations: &TVal) -> TVal {
	TVal::Undef
}

/// `solveFingerGesture` (motion/fingers.js): answers undefined; the gesture runs in `solve_finger_gesture_rig` (touch
/// is a JS function, which a JS value cannot call).
pub fn solve_finger_gesture(_finger: &TVal, _target: &TVal, _touch: &TVal) -> TVal {
	TVal::Undef
}

/// `fingersOf` (motion/fingers.js).
pub fn fingers_of(fk_joints: &TVal) -> TVal {
	TVal::Map(fingers_of_values(fk_joints).into_iter().map(|(k, v)| (TVal::Str(k), v)).collect())
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("resolveFingers", |c: &mut Call| -> Res<TVal> {
		let (mut r, mut f) = (c.arg(0).clone(), c.arg(1).clone());
		let out = resolve_fingers_in(&mut r, &mut f, &mut HingeCache::default());
		c.args[0] = r;
		c.args[1] = f;
		Ok(out)
	}),
	("restFingers", |c: &mut Call| -> Res<TVal> {
		let mut f = c.arg(0).clone();
		rest_fingers_in(&mut f);
		c.args[0] = f;
		Ok(TVal::Undef)
	}),
	("fingerCurl", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(finger_curl(c.arg(0)))) }),
	("fingersOf", |c: &mut Call| -> Res<TVal> { Ok(fingers_of(c.arg(0))) }),
	("fingerTip", |c: &mut Call| -> Res<TVal> {
		// the tip is written into `out` when one is given
		let tip = finger_tip(c.arg(0), c.arg(1));
		if matches!(c.arg(1), TVal::V3(_)) {
			c.args[1] = tip.clone();
		}
		Ok(tip)
	}),
	("solveFingerCurl", |c: &mut Call| -> Res<TVal> {
		let amount = trace::num(c.arg(1));
		on_finger(c, |rig, f| solve_finger_curl_rig(rig, f, amount));
		Ok(TVal::Undef)
	}),
	("solveFingerReach", |c: &mut Call| -> Res<TVal> {
		let target = trace::v3(c.arg(1));
		// iterations = 20 when undefined
		let n = if matches!(c.arg(2), TVal::Undef) { 20 } else { trace::num(c.arg(2)) as usize };
		on_finger(c, |rig, f| solve_finger_reach_rig(rig, f, target, n));
		Ok(TVal::Undef)
	}),
];

/// Runs `f` on the finger of argument 0 and writes the changed bones back into the call's arguments.
fn on_finger(c: &mut Call, f: impl FnOnce(&mut Rig, &Finger)) {
	let mut tr = Traced::of(&[c.arg(0)]);
	if let Some(finger) = finger_of(&tr, c.arg(0)) {
		f(&mut tr.rig, &finger);
		c.args = c.args.iter().map(|a| tr.rewrite(a)).collect();
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::{self, Value};

	/// resolveFingers with the page's hinge cache: the traced calls of one session (one page, one rig object) share one
	/// HingeCache, in the order the sources name them (edit, fixoff, fixoffload, keys). The one-sample trace check
	/// starts every call cold; a call the JS made with the cache warm from an earlier call on the same rig differs there
	/// and is the same here.
	#[test]
	fn resolve_fingers_with_the_page_cache() {
		let Some(dir) = std::env::var_os("CC_POSE_TRACES") else { return };
		let path = std::path::Path::new(&dir).join("motion/fingers.js/resolveFingers.json");
		let doc = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let bins = trace::Bins(doc.get("bins").and_then(Value::as_obj).unwrap_or(&[]).iter().cloned().collect());
		let mut caches: Vec<(String, HingeCache)> = Vec::new();
		let (mut same, mut total) = (0, 0);
		for s in doc.get("samples").and_then(Value::as_arr).unwrap() {
			let source = s.get("source").and_then(Value::as_str).unwrap();
			let session = source.split('.').next().unwrap().to_string();
			let TVal::Arr(mut args) = trace::decode(s.get("args").unwrap(), &bins) else { panic!() };
			if !matches!(args[0], TVal::Node(_)) {
				continue;
			}
			if !caches.iter().any(|(k, _)| *k == session) {
				caches.push((session.clone(), HingeCache::default()));
			}
			let cache = &mut caches.iter_mut().find(|(k, _)| *k == session).unwrap().1;
			let (mut r, mut f) = (args[0].clone(), args[1].clone());
			let out = resolve_fingers_in(&mut r, &mut f, cache);
			args[0] = r;
			args[1] = f;
			total += 1;
			let want = trace::decode(s.get("ret").unwrap(), &bins);
			let after = trace::decode(s.get("after").unwrap(), &bins);
			match trace::same(&want, &out).or_else(|| trace::same(&after, &TVal::Arr(args))) {
				None => same += 1,
				Some(d) => println!("{source}: {d:?}"),
			}
		}
		println!("resolveFingers with one hinge cache per session: {same} of {total} the same");
		assert_eq!(same, total);
	}

	/// The functions no run reached (fingerTip, solveFingerCurl, solveFingerReach, solveFingerGesture), from the JS on
	/// the X Bot's hand: a curl read back is the curl set; a reach toward a point the fingertip can touch ends near it;
	/// a gesture keys the finger's three tracks.
	#[test]
	fn unreached_from_the_js() {
		let model = cc_view::scene::rig_model::build_rig_model("x-bot-tpose").unwrap();
		// the rig as a Rig: a root group, then the bones in traverse order
		let mut nodes = vec![RigNode { name: String::new(), kind: NodeKind::Group, parent: None, children: Vec::new(), position: [0.0; 3], quaternion: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], visible: true, mesh: None }];
		let mut at = vec![0usize; model.order.len()];
		for &b in &model.order {
			let i = nodes.len();
			at[b] = i;
			let p = model.data.parent[b];
			let parent = if p < 0 { 0 } else { at[p as usize] };
			nodes.push(RigNode { name: model.bone_names[b].clone(), kind: NodeKind::Bone, parent: Some(parent), children: Vec::new(), position: model.position[b], quaternion: model.quaternion[b], scale: [1.0; 3], visible: true, mesh: None });
			nodes[parent].children.push(i);
		}
		let n = nodes.len();
		let mut rig = Rig { model: "x-bot-tpose".into(), nodes, parent_world: IDENTITY, world: vec![IDENTITY; n], pose_bind: None };
		poses::prime_bind_pose_rig(&mut rig);
		let mut tracks = Vec::new();
		let fingers = resolve_fingers_rig(&mut rig, &mut tracks, &mut HingeCache::default());
		assert_eq!(fingers.len(), 10);
		assert_eq!(tracks.len(), 30);
		assert_eq!(tracks[0].joint.track, "leftThumb1");
		assert_eq!(tracks[0].label, "Left Thumb 1");
		let index = fingers.iter().find(|f| f.id == "leftIndex").unwrap().clone();
		assert!(finger_curl_rig(&rig, &index).abs() < 1e-9);
		solve_finger_curl_rig(&mut rig, &index, 0.6);
		assert!((finger_curl_rig(&rig, &index) - 0.6).abs() < 1e-9);
		solve_finger_curl_rig(&mut rig, &index, 0.3);
		assert!((finger_curl_rig(&rig, &index) - 0.3).abs() < 1e-9);
		// reach: a point the finger reaches at a curl of 0.5
		let before = finger_tip_rig(&rig, &index);
		solve_finger_curl_rig(&mut rig, &index, 0.5);
		let target = finger_tip_rig(&rig, &index);
		solve_finger_curl_rig(&mut rig, &index, 0.0);
		assert!(t::distance_sq(finger_tip_rig(&rig, &index), target) > 1e-2);
		let mut touched = Vec::new();
		solve_finger_gesture_rig(&mut rig, Some(&index), Gesture::Reach(target), &mut |id| touched.push(id.to_string()));
		assert!(math::sqrt(t::distance_sq(finger_tip_rig(&rig, &index), target)) < 0.5, "{before:?}");
		assert_eq!(touched, ["leftIndex1", "leftIndex2", "leftIndex3"]);
		rest_fingers_rig(&mut rig, &fingers);
		assert!(finger_curl_rig(&rig, &index).abs() < 1e-9);
		// a finger without a tip bone: the last bone extended by its own length
		let mut no_tip = index.clone();
		no_tip.tip = None;
		let (end, mid) = (world_pos(&rig, index.bones[2]), world_pos(&rig, index.bones[1]));
		assert_eq!(finger_tip_rig(&rig, &no_tip), t::add(end, t::sub(end, mid)));
	}
}
