//! Port of `native/kernel/crates/cc-motion/rigs/adapt-pose.js`. Rest-pose work for adapt.rs: a source skeleton's bind joints brought onto
//! the canonical (Mixamo X Bot) bind the compiler assumes. All in metres. The steps, in order:
//!   source_pose      forward kinematics of the raw bones (any bone axis convention, any root above the hips).
//!   facing_axes      the source's up (feet to head) as the canonical +Y, snapped to the nearest world axis when within
//!                    25 deg (a Z-up export turns upright, a slight lean is straightened), and its left (the mean of the
//!                    right-to-left hip and shoulder lines, across up) as +X, +Z forward. A whole-body turn of any angle
//!                    goes away; a pelvis turned against the chest keeps half the twist each way. A source whose toes
//!                    point backward from that facing (Left and Right swapped, a mirrored export) is refused.
//!   normalise        each arm, leg and foot turned at its root joint onto the X Bot's bind direction: the upper arm,
//!                    forearm and hand (an A-pose's arms go up to the T-pose's horizontal; the palm turns to the X Bot's
//!                    by its knuckle line), the thigh and shin, and the foot's heading. A foot keeps its own pitch
//!                    through the leg's turns, so a flat foot stays flat. The spine, neck and head keep the source's posture.
//!   fill_missing     canonical bones the source lacks: a missing spine or neck joint on the line between its
//!                    neighbours at the X Bot's spacing; a collarbone, toe, head top or finger at the X Bot's offset from
//!                    its parent, scaled by its region (hand, foot, head, shoulder width); a fingertip (joint 4) past
//!                    joint 3 along the last phalanx at the X Bot's ratio.
//!   canonical_frames each bone's bind rotation: the X Bot's, turned by the least rotation taking the X Bot's bone
//!                    (joint to axis child) onto this one; the hips by their hip line too and the hand by its knuckles.
use crate::v3::val::{num, nums};
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{self, add, angle, apply, axis_rot, cross, dist, dot, i3, len, mat_from_quat, mul, norm, scale, sub, t as tr, M3, V};
use cc_pose::m::motion3_compiler_skeleton::Skeleton;

const SIDES: [&str; 2] = ["Left", "Right"];
const TRUNK: [&str; 6] = ["Hips", "Spine", "Spine1", "Spine2", "Neck", "Head"];

/// A JS object keyed by bone name, in written order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Named<T>(pub Vec<(String, T)>);

impl<T: Clone> Named<T> {
	pub fn get(&self, n: &str) -> Option<&T> {
		self.0.iter().find(|(k, _)| k == n).map(|(_, v)| v)
	}
	pub fn has(&self, n: &str) -> bool {
		self.get(n).is_some()
	}
	pub fn set(&mut self, n: &str, v: T) {
		match self.0.iter_mut().find(|(k, _)| k == n) {
			Some(e) => e.1 = v,
			None => self.0.push((n.to_string(), v)),
		}
	}
	/// `J[n]` of a joint the caller knows is there (NaN where it is not, as the JS would carry undefined into NaN).
	pub fn at(&self, n: &str) -> T
	where
		T: NanLike,
	{
		self.get(n).cloned().unwrap_or_else(T::nan)
	}
}

/// A value that stands for a missing joint.
pub trait NanLike {
	fn nan() -> Self;
}
impl NanLike for V {
	fn nan() -> V {
		[f64::NAN; 3]
	}
}
impl NanLike for M3 {
	fn nan() -> M3 {
		[[f64::NAN; 3]; 3]
	}
}

/// A source pose: canonical joints J and source frames SR.
#[derive(Clone, Debug, Default)]
pub struct Pose {
	pub j: Named<V>,
	pub sr: Named<M3>,
}

/// `at(ref, n)`: the X Bot's bind position of a joint.
pub fn at(rf: &Skeleton, n: &str) -> V {
	rf.idx(n).map(|i| rf.rest_world_pos[i]).unwrap_or([f64::NAN; 3])
}
fn lerp(a: V, b: V, t: f64) -> V {
	add(a, scale(sub(b, a), t))
}
fn flat(v: V) -> V {
	[v[0], 0.0, v[2]]
}
/// A vector's part across `axis` (unit).
fn across(v: V, axis: V) -> V {
	sub(v, scale(axis, dot(v, axis)))
}

/// `swing(a, b)`: the least rotation taking direction a onto direction b (identity when they already agree).
pub fn swing(a: V, b: V) -> M3 {
	let axis = cross(a, b);
	let c = dot(norm(a), norm(b));
	if len(a) < 1e-9 || len(b) < 1e-9 {
		return i3();
	}
	if len(axis) > 1e-12 * len(a) * len(b) {
		return axis_rot(axis, angle(a, b));
	}
	if c > 0.0 {
		i3()
	} else {
		axis_rot(cross(a, if a[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }), 180.0)
	}
}

/// `sourcePose(raw)`'s answer: the world bind of the raw bones { names, P (m), R }.
#[derive(Clone, Debug)]
pub struct Source {
	pub names: Vec<String>,
	pub p: Vec<V>,
	pub r: Vec<M3>,
}

/// `String(b.name)`.
pub fn name_text(v: Option<&Value>) -> String {
	crate::v3::val::text(v)
}

/// `sourcePose(raw)`: the world bind of the raw bones (adapt.rs). Throws (Err) on a bone that is its own ancestor.
pub fn source_pose(raw: &Value) -> Result<Source, String> {
	let k = if raw.get("units").and_then(Value::as_str) == Some("m") { 1.0 } else { 0.01 };
	let bones = raw.get("bones").and_then(Value::as_arr).unwrap_or(&[]);
	let n = bones.len();
	let mut p: Vec<Option<V>> = vec![None; n];
	let mut r: Vec<Option<M3>> = vec![None; n];
	fn visit(i: usize, depth: usize, bones: &[Value], k: f64, p: &mut Vec<Option<V>>, r: &mut Vec<Option<M3>>) -> Result<(), String> {
		if p[i].is_some() {
			return Ok(());
		}
		if depth > bones.len() {
			return Err(format!("adaptRig: bone \"{}\" is its own ancestor", name_text(bones[i].get("name"))));
		}
		let b = &bones[i];
		let parent = num(b.get("parent")).unwrap_or(f64::NAN);
		let q = match b.get("localQuat") {
			Some(Value::Arr(_)) => {
				let q = nums(b.get("localQuat"));
				[0, 1, 2, 3].map(|j| q.get(j).copied().unwrap_or(f64::NAN))
			}
			_ => [0.0, 0.0, 0.0, 1.0],
		};
		let ql = {
			let l = m::hypot_of(&q);
			if l == 0.0 || l.is_nan() { 1.0 } else { l }
		};
		let l = mat_from_quat(q.map(|v| v / ql));
		let t = scale(crate::v3::val::vec3(b.get("localPos")).unwrap_or([0.0; 3]), k);
		// p < 0 (a root): its own transform; the check in adapt.rs keeps every other parent an index of another bone
		if !(parent >= 0.0) {
			r[i] = Some(l);
			p[i] = Some(t);
			return Ok(());
		}
		let pi = parent as usize;
		visit(pi, depth + 1, bones, k, p, r)?;
		let rp = r[pi].unwrap_or([[f64::NAN; 3]; 3]);
		r[i] = Some(mul(&rp, &l));
		p[i] = Some(add(p[pi].unwrap_or([f64::NAN; 3]), apply(&rp, t)));
		Ok(())
	}
	for i in 0..n {
		visit(i, 0, bones, k, &mut p, &mut r)?;
	}
	Ok(Source {
		names: bones.iter().map(|b| name_text(b.get("name"))).collect(),
		p: p.into_iter().map(|x| x.unwrap_or([f64::NAN; 3])).collect(),
		r: r.into_iter().map(|x| x.unwrap_or([[f64::NAN; 3]; 3])).collect(),
	})
}

const SNAP_DEG: f64 = 25.0;

fn snap(v: V) -> Option<V> {
	let snap = m::cos(SNAP_DEG * m::PI / 180.0);
	let k = (0..3).fold(0, |mm, i| if v[i].abs() > v[mm].abs() { i } else { mm });
	if v[k].abs() >= snap {
		let sign = if v[k] > 0.0 { 1.0 } else if v[k] < 0.0 { -1.0 } else { v[k] };
		Some([0, 1, 2].map(|i| if i == k { sign } else { 0.0 }))
	} else {
		None
	}
}

/// `facingAxes(pos)`: rows [left, up, forward] of the source: a canonical point is apply(B, source point). pos(name)
/// gives a source joint (None for a bone the source lacks).
pub fn facing_axes(pos: &dyn Fn(&str) -> Option<V>) -> Result<M3, String> {
	let p = |n: &str| pos(n).unwrap_or([f64::NAN; 3]);
	let lean = norm(sub(p("Head"), scale(add(p("LeftFoot"), p("RightFoot")), 0.5)));
	let up = snap(lean).unwrap_or(lean);
	let line = |a: &str, b: &str| norm(across(sub(p(a), p(b)), up));
	let left = norm(add(line("LeftUpLeg", "RightUpLeg"), line("LeftArm", "RightArm")));
	let forward = cross(left, up);
	let toes: Vec<V> = SIDES.iter().filter(|s| pos(&format!("{s}ToeBase")).is_some()).map(|s| across(sub(p(&format!("{s}ToeBase")), p(&format!("{s}Foot"))), up)).collect();
	if !toes.is_empty() {
		let sum = toes[1..].iter().fold(toes[0], |a, b| add(a, *b));
		if dot(sum, forward) <= 0.0 {
			return Err("adaptRig: the toes point backward from the hips and shoulders (Left bones on the character's right): the source is mirrored or its Left and Right names are swapped".to_string());
		}
	}
	Ok([left, up, forward])
}

/// Turns canonical bone `name`'s subtree (the X Bot's hierarchy) about its joint by rm: joints and source frames.
fn turn_subtree(rf: &Skeleton, pose: &mut Pose, name: &str, rm: &M3) {
	let pivot = pose.j.at(name);
	let Some(b) = rf.idx(name) else { return };
	for &j in &rf.subtree[b] {
		let n = &rf.names[j];
		if let Some(p) = pose.j.get(n).copied() {
			pose.j.set(n, add(pivot, apply(rm, sub(p, pivot))));
		}
		if let Some(s) = pose.sr.get(n).copied() {
			pose.sr.set(n, mul(rm, &s));
		}
	}
}

fn align_bone(rf: &Skeleton, pose: &mut Pose, a: &str, b: &str) {
	if let (Some(ja), Some(jb)) = (pose.j.get(a).copied(), pose.j.get(b).copied()) {
		let rm = swing(sub(jb, ja), sub(at(rf, b), at(rf, a)));
		turn_subtree(rf, pose, a, &rm);
	}
}

fn align_hand(rf: &Skeleton, pose: &mut Pose, s: &str) {
	let (h, mm, i, p) = (format!("{s}Hand"), format!("{s}HandMiddle1"), format!("{s}HandIndex1"), format!("{s}HandPinky1"));
	if !pose.j.has(&mm) {
		return;
	}
	align_bone(rf, pose, &h, &mm);
	if !pose.j.has(&i) || !pose.j.has(&p) {
		return;
	}
	let axis = norm(sub(at(rf, &mm), at(rf, &h)));
	let rm = swing(across(sub(pose.j.at(&i), pose.j.at(&p)), axis), across(sub(at(rf, &i), at(rf, &p)), axis));
	turn_subtree(rf, pose, &h, &rm);
}

/// `normalise(ref, pose)`: brings the limbs of the pose onto the X Bot's bind directions (see the head of this file);
/// answers how far the upper arms hung below horizontal before (deg, the mean of both sides).
pub fn normalise(rf: &Skeleton, pose: &mut Pose) -> f64 {
	let down: Vec<f64> = SIDES
		.iter()
		.map(|s| {
			let d = sub(pose.j.at(&format!("{s}ForeArm")), pose.j.at(&format!("{s}Arm")));
			m::atan2(-d[1], m::hypot(d[0], d[2])) * 180.0 / m::PI
		})
		.collect();
	for s in SIDES {
		let (f, t) = (format!("{s}Foot"), format!("{s}ToeBase"));
		let source_foot = pose.j.get(&t).map(|jt| sub(*jt, pose.j.at(&f)));
		align_bone(rf, pose, &format!("{s}Arm"), &format!("{s}ForeArm"));
		align_bone(rf, pose, &format!("{s}ForeArm"), &format!("{s}Hand"));
		align_hand(rf, pose, s);
		align_bone(rf, pose, &format!("{s}UpLeg"), &format!("{s}Leg"));
		align_bone(rf, pose, &format!("{s}Leg"), &f);
		let Some(source_foot) = source_foot else { continue };
		let rm = swing(sub(pose.j.at(&t), pose.j.at(&f)), source_foot);
		turn_subtree(rf, pose, &f, &rm);
		let rm = swing(flat(sub(pose.j.at(&t), pose.j.at(&f))), flat(sub(at(rf, &t), at(rf, &f))));
		turn_subtree(rf, pose, &f, &rm);
	}
	(down[0] + down[1]) / 2.0
}

/// Length ratio (this skeleton / X Bot) of the joint chain `names`.
fn chain(rf: &Skeleton, j: &Named<V>, names: &[&str]) -> f64 {
	let mut a = 0.0;
	let mut b = 0.0;
	for i in 1..names.len() {
		a += dist(j.at(names[i]), j.at(names[i - 1]));
	}
	for i in 1..names.len() {
		b += dist(at(rf, names[i]), at(rf, names[i - 1]));
	}
	a / b
}

/// `ratios(...)`: size ratios to the X Bot read off the joints present.
#[derive(Clone, Debug, PartialEq)]
pub struct Ratios {
	pub body: f64,
	pub head: f64,
	pub width: f64,
	/// [Left, Right]
	pub arm: [f64; 2],
	pub leg: [f64; 2],
	pub hand: [f64; 2],
	pub foot: [f64; 2],
}

/// The side index of "Left" / "Right".
pub fn side_index(s: &str) -> usize {
	if s == "Left" {
		0
	} else {
		1
	}
}

/// `ratios(ref, J, mapped)`.
pub fn ratios(rf: &Skeleton, j: &Named<V>, mapped: &dyn Fn(&str) -> bool) -> Ratios {
	let per = |f: &dyn Fn(&str) -> f64| [f("Left"), f("Right")];
	let body = chain(rf, j, &["Hips", "Head"]);
	let arm = per(&|s| chain(rf, j, &[&format!("{s}Arm"), &format!("{s}ForeArm"), &format!("{s}Hand")]));
	let leg = per(&|s| chain(rf, j, &[&format!("{s}UpLeg"), &format!("{s}Leg"), &format!("{s}Foot")]));
	let knuckle = |s: &str| [format!("{s}HandMiddle1"), format!("{s}HandIndex1"), format!("{s}HandRing1")].into_iter().find(|n| mapped(n));
	Ratios {
		body,
		arm,
		leg,
		head: if mapped("HeadTop_End") { chain(rf, j, &["Head", "HeadTop_End"]) } else { body },
		width: dist(j.at("LeftArm"), j.at("RightArm")) / dist(at(rf, "LeftArm"), at(rf, "RightArm")),
		hand: per(&|s| match knuckle(s) {
			Some(k) => chain(rf, j, &[&format!("{s}Hand"), &k]),
			None => arm[side_index(s)],
		}),
		foot: per(&|s| if mapped(&format!("{s}ToeBase")) { chain(rf, j, &[&format!("{s}Foot"), &format!("{s}ToeBase")]) } else { leg[side_index(s)] }),
	}
}

/// /^(Left|Right)Hand(Thumb|Index|Middle|Ring|Pinky)(\d)$/ -> (finger, digit).
fn finger(n: &str) -> Option<(&str, &str)> {
	let rest = n.strip_prefix("Left").or_else(|| n.strip_prefix("Right"))?.strip_prefix("Hand")?;
	for f in ["Thumb", "Index", "Middle", "Ring", "Pinky"] {
		if let Some(d) = rest.strip_prefix(f) {
			if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() {
				return Some((f, d));
			}
		}
	}
	None
}

/// `fillMissing(ref, J, r)`: adds every canonical joint J lacks (see the head of this file).
pub fn fill_missing(rf: &Skeleton, j: &mut Named<V>, r: &Ratios) {
	let cum: Vec<f64> = (0..TRUNK.len()).map(|i| (1..=i).fold(0.0, |s, k| s + dist(at(rf, TRUNK[k]), at(rf, TRUNK[k - 1])))).collect();
	for i in 1..TRUNK.len() - 1 {
		if j.has(TRUNK[i]) {
			continue;
		}
		let mut b = i + 1;
		while !j.has(TRUNK[b]) {
			b += 1;
		}
		let v = lerp(j.at(TRUNK[i - 1]), j.at(TRUNK[b]), (cum[i] - cum[i - 1]) / (cum[b] - cum[i - 1]));
		j.set(TRUNK[i], v);
	}
	for (jj, n) in rf.names.iter().enumerate() {
		if j.has(n) {
			continue;
		}
		let s = if n.starts_with("Left") { "Left" } else { "Right" };
		let f = finger(n);
		if let Some((fname, "4")) = f {
			let (n2, n3) = (format!("{s}Hand{fname}2"), format!("{s}Hand{fname}3"));
			if let (Some(a), Some(b)) = (j.get(&n2).copied(), j.get(&n3).copied()) {
				let k = dist(b, a) / dist(at(rf, &n3), at(rf, &n2));
				j.set(n, add(b, scale(norm(sub(b, a)), dist(at(rf, n), at(rf, &n3)) * k)));
				continue;
			}
		}
		if n.ends_with("Shoulder") {
			let arm = format!("{s}Arm");
			j.set(n, add(j.at(&arm), scale(sub(at(rf, n), at(rf, &arm)), r.width)));
			continue;
		}
		let p = &rf.names[rf.parent[jj] as usize];
		let si = side_index(s);
		let k = if f.is_some() {
			r.hand[si]
		} else if n.contains("Toe") {
			r.foot[si]
		} else if n == "HeadTop_End" {
			r.head
		} else {
			r.body
		};
		j.set(n, add(j.at(p), scale(sub(at(rf, n), at(rf, p)), k)));
	}
}

/// The bone a canonical bone points along: a hand's middle knuckle, else its first child (the X Bot's order).
fn axis_child(rf: &Skeleton, j: usize) -> Option<usize> {
	if rf.names[j].ends_with("Hand") {
		rf.idx(&format!("{}Middle1", rf.names[j]))
	} else {
		rf.children[j].first().copied()
	}
}

/// `canonicalFrames(ref, J)`: the bind world rotation of every canonical bone for joints J.
pub fn canonical_frames(rf: &Skeleton, j: &Named<V>) -> Named<M3> {
	let mut r: Named<M3> = Named::default();
	for (jj, n) in rf.names.iter().enumerate() {
		let rr = rf.rest_world_rot[jj];
		let Some(c) = axis_child(rf, jj) else {
			let p = rf.parent[jj] as usize;
			let v = mul(&mul(&r.at(&rf.names[p]), &tr(&rf.rest_world_rot[p])), &rr);
			r.set(n, v);
			continue;
		};
		let d0 = sub(rf.rest_world_pos[c], rf.rest_world_pos[jj]);
		let d1 = sub(j.at(&rf.names[c]), j.at(n));
		let second = if n == "Hips" {
			Some(("LeftUpLeg".to_string(), "RightUpLeg".to_string()))
		} else if n.ends_with("Hand") {
			Some((format!("{n}Index1"), format!("{n}Pinky1")))
		} else {
			None
		};
		let turn = match second {
			Some((a, b)) => r3::align(d0, sub(at(rf, &a), at(rf, &b)), d1, sub(j.at(&a), j.at(&b))),
			None => swing(d0, d1),
		};
		r.set(n, mul(&turn, &rr));
	}
	r
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn swing_turns_a_onto_b() {
		let r = swing([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
		let v = apply(&r, [1.0, 0.0, 0.0]);
		assert!((v[1] - 1.0).abs() < 1e-12 && v[0].abs() < 1e-12);
		assert_eq!(swing([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]), i3());
		let back = apply(&swing([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]), [1.0, 0.0, 0.0]);
		assert!((back[0] + 1.0).abs() < 1e-12);
	}

	#[test]
	fn fingers_read_as_the_regex() {
		assert_eq!(finger("LeftHandIndex4"), Some(("Index", "4")));
		assert_eq!(finger("RightHandThumb12"), None);
		assert_eq!(finger("LeftHand"), None);
	}

	#[test]
	fn facing_refuses_a_mirrored_source() {
		let mut j: Named<V> = Named::default();
		for (n, p) in [("Head", [0.0, 1.6, 0.0]), ("LeftFoot", [0.1, 0.1, 0.0]), ("RightFoot", [-0.1, 0.1, 0.0]), ("LeftUpLeg", [0.1, 1.0, 0.0]), ("RightUpLeg", [-0.1, 1.0, 0.0]), ("LeftArm", [0.2, 1.4, 0.0]), ("RightArm", [-0.2, 1.4, 0.0]), ("LeftToeBase", [0.1, 0.0, 0.1]), ("RightToeBase", [-0.1, 0.0, 0.1])] {
			j.set(n, p);
		}
		let b = facing_axes(&|n| j.get(n).copied()).unwrap();
		assert_eq!(b, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
		j.set("LeftToeBase", [0.1, 0.0, -0.1]);
		j.set("RightToeBase", [-0.1, 0.0, -0.1]);
		assert!(facing_axes(&|n| j.get(n).copied()).unwrap_err().contains("mirrored"));
	}
}
