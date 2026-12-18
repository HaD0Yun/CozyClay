//! src/lowvis/studio/attach.js (98 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_attach
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): ATTACH_BONE_OF, STILL.
#![allow(clippy::all)]
use super::scene::jsx::*;
use super::take::xbot;
use cc_motion::math::{acos, asin, atan2, q_conj, q_mul, q_rotate};
use cc_motion::rig::{rig, JOINT_COUNT};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// Lowvis joint -> the Studio's attach bone on it, in the order a carrier is chosen.
pub const ATTACH_BONE_OF: [(&str, &str); 14] = [
	("RightHand", "rightHand"), ("LeftHand", "leftHand"), ("Head", "head"), ("Neck", "neck"), ("RightForeArm", "rightElbow"), ("LeftForeArm", "leftElbow"),
	("RightArm", "rightShoulder"), ("LeftArm", "leftShoulder"), ("Spine", "spine"), ("Hips", "hips"), ("RightFoot", "rightFoot"), ("LeftFoot", "leftFoot"), ("RightLeg", "rightKnee"), ("LeftLeg", "leftKnee"),
];
pub const STILL_PLACE: f64 = 0.0005;
pub const STILL_TURN: f64 = 0.1;
const DEG: f64 = 180.0 / std::f64::consts::PI;
const EPS: f64 = 1e-4;
fn r6(v: f64) -> f64 {
	round(v * 1e6) / 1e6
}
fn rest_of(name: &str) -> [f64; 4] {
	xbot().iter().find(|b| b.name == name).map(|b| b.world).unwrap_or([f64::NAN; 4])
}
pub fn unit(q: [f64; 4]) -> [f64; 4] {
	let nn = { let h = hypot(&q); if h == 0.0 || h.is_nan() { 1.0 } else { h } };
	[q[0] / nn, q[1] / nn, q[2] / nn, q[3] / nn]
}

/// eulerXYZ([x, y, z, w]) -> (rotX, rot, rotZ) in degrees, 6 decimals.
pub fn euler_of(q: [f64; 4]) -> [f64; 3] {
	let [x, y, z, w] = q;
	let m11 = 1.0 - 2.0 * (y * y + z * z);
	let m12 = 2.0 * (x * y - w * z);
	let m13 = 2.0 * (x * z + w * y);
	let m22 = 1.0 - 2.0 * (x * x + z * z);
	let m23 = 2.0 * (y * z - w * x);
	let m32 = 2.0 * (y * z + w * x);
	let m33 = 1.0 - 2.0 * (x * x + y * y);
	let ry = asin(max2(-1.0, min2(1.0, m13)));
	let (rx, rz) = if m13.abs() < 0.9999999 { (atan2(-m23, m33), atan2(-m12, m11)) } else { (atan2(m32, m22), 0.0) };
	[r6(rx * DEG), r6(ry * DEG), r6(rz * DEG)]
}
pub fn euler_obj(q: [f64; 4]) -> JsVal {
	let e = euler_of(q);
	o(vec![("rotX", n(e[0])), ("rot", n(e[1])), ("rotZ", n(e[2]))])
}
/// `eulerXYZ([x, y, z, w])`.
pub fn euler_xyz(arg0: &JsVal) -> Res<JsVal> {
	let v = fl(arg0);
	Ok(euler_obj([v.first().copied().unwrap_or(f64::NAN), v.get(1).copied().unwrap_or(f64::NAN), v.get(2).copied().unwrap_or(f64::NAN), v.get(3).copied().unwrap_or(f64::NAN)]))
}

/// A clip character's numbers.
pub struct Body<'a> {
	pub id: &'a JsVal,
	pub pos: Vec<f64>,
	pub quat: Vec<f64>,
	pub scale: f64,
}
impl<'a> Body<'a> {
	pub fn of(c: &'a JsVal) -> Body<'a> {
		Body { id: c.get("id"), pos: fl(c.get("pos")), quat: fl(c.get("quat")), scale: or_n(c.get("scale"), 1.0) }
	}
	pub fn at(&self, f: usize, j: usize) -> [f64; 3] {
		let i = (f * JOINT_COUNT + j) * 3;
		std::array::from_fn(|k| self.pos.get(i + k).copied().unwrap_or(f64::NAN))
	}
	pub fn turn(&self, f: usize, j: usize) -> [f64; 4] {
		let i = (f * JOINT_COUNT + j) * 4;
		std::array::from_fn(|k| self.quat.get(i + k).copied().unwrap_or(f64::NAN))
	}
}
/// The Studio attach frame of joint j of a body at frame f: (place, unit turn).
fn bone_frame(c: &Body, j: usize, f: usize, name: &str) -> ([f64; 3], [f64; 4]) {
	(c.at(f, j), unit(q_mul(c.turn(f, j), rest_of(name))))
}
/// turnOnBone: the world turn on frame 0 of an object attached to `bone` with turn `quat` in its frame, or None.
pub fn turn_on_bone_of(c: &Body, bone: &str, quat: [f64; 4]) -> Option<[f64; 4]> {
	let (joint, _) = ATTACH_BONE_OF.iter().find(|(_, b)| *b == bone)?;
	Some(unit(q_mul(bone_frame(c, rig().index(joint)?, 0, joint).1, quat)))
}
/// `turnOnBone(c, bone, quat)`.
pub fn turn_on_bone(c: &JsVal, bone: &JsVal, quat: &JsVal) -> Res<JsVal> {
	let q = fl(quat);
	Ok(match turn_on_bone_of(&Body::of(c), &js_string(bone), [q[0], q[1], q[2], q[3]]) {
		Some(t) => nums(&t),
		None => NULL,
	})
}
fn local_in(frame: &([f64; 3], [f64; 4]), pose: &([f64; 3], [f64; 4])) -> ([f64; 3], [f64; 4]) {
	let inv = q_conj(frame.1);
	let d = [pose.0[0] - frame.0[0], pose.0[1] - frame.0[1], pose.0[2] - frame.0[2]];
	(q_rotate(inv, d), unit(q_mul(inv, pose.1)))
}
fn angle(x: [f64; 4], y: [f64; 4]) -> f64 {
	2.0 * acos(min2(1.0, (x[0] * y[0] + x[1] * y[1] + x[2] * y[2] + x[3] * y[3]).abs())) * DEG
}
/// The characters (indices) that carry prop `p` on frame f: what its `by` names, through the props it rides.
pub fn carriers_at(clip: &JsVal, p: &JsVal, f: usize, seen: &[String]) -> Vec<usize> {
	let chars = arr(clip.get("characters"));
	let props = arr(clip.get("props"));
	let mut out: Vec<usize> = Vec::new();
	for id in arr(p.get("by").get(&f.to_string())) {
		let found: Vec<usize> = if let Some(i) = chars.iter().rposition(|c| same_key(c.get("id"), id)) {
			vec![i]
		} else if let Some(q) = props.iter().rev().find(|q| same_key(q.get("id"), id)) {
			let key = js_string(id);
			if !seen.contains(&key) {
				let mut next = seen.to_vec();
				next.push(key);
				carriers_at(clip, q, f, &next)
			} else {
				vec![]
			}
		} else {
			vec![]
		};
		for i in found {
			if !out.contains(&i) {
				out.push(i);
			}
		}
	}
	out
}
/// Two values as Map keys (SameValueZero) compare them.
pub fn same_key(x: &JsVal, y: &JsVal) -> bool {
	match (x, y) {
		(JsVal::Num(p), JsVal::Num(q)) => p == q || (p.is_nan() && q.is_nan()),
		(JsVal::Str(p), JsVal::Str(q)) => p == q,
		(JsVal::Bool(p), JsVal::Bool(q)) => p == q,
		(JsVal::Null, JsVal::Null) | (JsVal::Undef, JsVal::Undef) => true,
		_ => false,
	}
}

/// attachOf(clip, prop, poseAt): the bone that carries the prop the whole clip, or null. poseAt(f) -> (pos, quat).
pub fn attach_of_with(clip: &JsVal, prop: &JsVal, pose_at: &mut dyn FnMut(usize) -> ([f64; 3], [f64; 4])) -> JsVal {
	let ppos = fl(prop.get("pos"));
	let pquat = fl(prop.get("quat"));
	let nf = ppos.len() as f64 / 3.0;
	let frames = or_n(clip.get("frameCount"), 0.0);
	if nf < frames || !is_arr(prop.get("by")) {
		return NULL;
	}
	let frames = frames as usize;
	let mut index: i64 = -1;
	let mut moved = false;
	let first_seen = vec![js_string(prop.get("id"))];
	for f in 0..frames {
		let now = carriers_at(clip, prop, f, &first_seen);
		if now.len() != 1 || (index >= 0 && now[0] as i64 != index) {
			return NULL;
		}
		index = now[0] as i64;
		if f > 0 {
			for k in 0..3 {
				if (ppos[f * 3 + k] - ppos[k]).abs() > EPS {
					moved = true;
				}
			}
		}
	}
	if !moved {
		let mut f = 1;
		while f < frames && !moved {
			for k in 0..4 {
				if (pquat[f * 4 + k] - pquat[k]).abs() > EPS {
					moved = true;
				}
			}
			f += 1;
		}
	}
	if index < 0 || !moved {
		return NULL;
	}
	let cv = clip.get("characters").get(&index.to_string());
	let c = Body::of(cv);
	let poses: Vec<([f64; 3], [f64; 4])> = (0..frames).map(|f| pose_at(f)).collect();
	for (joint, bone) in ATTACH_BONE_OF {
		let j = rig().index(joint).unwrap();
		let first = local_in(&bone_frame(&c, j, 0, joint), &poses[0]);
		let (mut place, mut turn) = (0.0f64, 0.0f64);
		let mut f = 1;
		while f < frames && place <= STILL_PLACE && turn <= STILL_TURN {
			let at = local_in(&bone_frame(&c, j, f, joint), &poses[f]);
			place = max2(place, hypot(&[at.0[0] - first.0[0], at.0[1] - first.0[1], at.0[2] - first.0[2]]));
			turn = max2(turn, angle(at.1, first.1));
			f += 1;
		}
		if place > STILL_PLACE || turn > STILL_TURN {
			continue;
		}
		let local = Ob::new().with("x", n(r6(first.0[0]))).with("y", n(r6(first.0[1]))).with("z", n(r6(first.0[2]))).spread(&euler_obj(first.1)).done();
		return o(vec![("index", n(index as f64)), ("joint", s(joint)), ("bone", s(bone)), ("local", local), ("drift", o(vec![("place", n(r6(place))), ("turn", n(round(turn * 1000.0) / 1000.0))]))]);
	}
	NULL
}
fn pose_of(v: &JsVal) -> ([f64; 3], [f64; 4]) {
	let (p, q) = (fl(v.get("pos")), fl(v.get("quat")));
	let g = |x: &Vec<f64>, k: usize| x.get(k).copied().unwrap_or(f64::NAN);
	([g(&p, 0), g(&p, 1), g(&p, 2)], [g(&q, 0), g(&q, 1), g(&q, 2), g(&q, 3)])
}
/// `attachOf(clip, prop, poseAt)` (poseAt: a function; called from Rust through attach_of_with).
pub fn attach_of(clip: &JsVal, prop: &JsVal, pose_at: &JsVal) -> Res<JsVal> {
	Err(thrown(format!("attachOf takes poseAt as a Rust function ({}): call attach_of_with", short_kind(pose_at))))
}
fn short_kind(v: &JsVal) -> &'static str {
	if matches!(v, JsVal::Fn(..)) { "a function" } else { "not a function" }
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("eulerXYZ", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let result_ = euler_xyz(&arg0);
			call.done(result_)
		}),
		("turnOnBone", |call: &mut Call| {
			let c: JsVal = call.arg(0);
			let bone: JsVal = call.arg(1);
			let quat: JsVal = call.arg(2);
			let result_ = turn_on_bone(&c, &bone, &quat);
			call.done(result_)
		}),
		("attachOf", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let prop: JsVal = call.arg(1);
			let mut cb = call.callback(2);
			let result_ = attach_of_with(&clip, &prop, &mut |f| pose_of(&cb(&[n(f as f64)])));
			call.done::<JsVal>(Ok(result_))
		}),
	]
}
