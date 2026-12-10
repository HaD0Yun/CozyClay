//! src/motion3/compiler/skeleton.js: the rig skeleton for the motion3 compiler, bind data from
//! src/motion3/rigs/<model>.json (in metres, rig root at the origin facing +Z with +X on the character's left), the
//! world-space pose state and the subtree turn every edit goes through. The shipped rigs' JSON comes in through
//! include_str! (`shipped_rig`).
use std::collections::HashMap;

use super::math::{add, apply, mat_from_quat, mul, quat_from_mat, scale, sub, t, M3, Q4, V3};
use crate::js::JsVal;

const CM: f64 = 0.01;

/// The rig JSON of a shipped model (rigs/index.js RIGS), or None.
pub fn shipped_rig(model: &str) -> Option<&'static str> {
	match model {
		"x-bot-tpose" => Some(include_str!("../../../../../../../src/motion3/rigs/x-bot-tpose.json")),
		"y-bot-tpose" => Some(include_str!("../../../../../../../src/motion3/rigs/y-bot-tpose.json")),
		_ => None,
	}
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sole {
	pub ball: f64,
	pub tip: f64,
	/// [back, up] of the heel from the ankle at bind (m), on an adapted rig.
	pub heel: Option<[f64; 2]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Landmarks {
	pub mouth: V3,
	pub head_centre: V3,
	pub head_radii: V3,
	pub sole: Sole,
	/// An adapted rig's proportions to the X Bot ({ foot, hand, arm, hips, girth }); None on the X/Y Bot.
	pub scale: Option<Vec<(String, f64)>>,
}

impl Landmarks {
	/// A landmark by name as anchors.js reads `sk.landmarks[a.name]` (a point on the Head bone).
	pub fn point(&self, name: &str) -> Option<V3> {
		match name {
			"mouth" => Some(self.mouth),
			"headCentre" => Some(self.head_centre),
			_ => None,
		}
	}
}

#[derive(Clone, Debug)]
pub struct Skeleton {
	pub model: String,
	pub names: Vec<String>,
	pub index: HashMap<String, usize>,
	/// -1 for the root.
	pub parent: Vec<i64>,
	pub children: Vec<Vec<usize>>,
	/// subtree[i] = i and every descendant, parents before children (a marker's own is empty).
	pub subtree: Vec<Vec<usize>>,
	pub rest_local_pos: Vec<V3>,
	pub rest_local_rot: Vec<M3>,
	pub rest_world_pos: Vec<V3>,
	pub rest_world_rot: Vec<M3>,
	pub landmarks: Landmarks,
	/// The number of markers (addMarkers); 0 on a rig with every joint.
	pub markers: usize,
}

impl Skeleton {
	/// sk.index[name], None where the rig has no such joint.
	pub fn idx(&self, name: &str) -> Option<usize> {
		self.index.get(name).copied()
	}
	/// sk.index[name] for a joint every rig the compiler drives has (a marker stands in where the rig lacks it).
	pub fn i(&self, name: &str) -> usize {
		match self.index.get(name) {
			Some(&j) => j,
			None => panic!("motion3 skeleton {}: no joint {name}", self.model),
		}
	}
}

fn v3_of(v: &JsVal) -> V3 {
	let n = |i: usize| v.get(&i.to_string()).num().unwrap_or(f64::NAN);
	[n(0), n(1), n(2)]
}
fn q4_of(v: &JsVal) -> Q4 {
	let n = |i: usize| v.get(&i.to_string()).num().unwrap_or(f64::NAN);
	[n(0), n(1), n(2), n(3)]
}
fn cm(v: V3) -> V3 {
	[v[0] * CM, v[1] * CM, v[2] * CM]
}

/// createSkeleton(rigJson) from the rig JSON's text.
pub fn create_skeleton_text(text: &str) -> Result<Skeleton, String> {
	Ok(create_skeleton(&crate::js::parse(text)?))
}

pub fn create_skeleton(rig: &JsVal) -> Skeleton {
	let bones = rig.get("bones").arr().unwrap_or(&[]).to_vec();
	let names: Vec<String> = bones.iter().map(|b| b.get("name").str().unwrap_or("").to_string()).collect();
	let mut index: HashMap<String, usize> = HashMap::new();
	for (i, n) in names.iter().enumerate() {
		index.insert(n.clone(), i);
	}
	let mut parent: Vec<i64> = bones.iter().map(|b| b.get("parent").num().map(|p| p as i64).unwrap_or(-1)).collect();
	let mut children: Vec<Vec<usize>> = names.iter().map(|_| Vec::new()).collect();
	for (i, &p) in parent.iter().enumerate() {
		if p >= 0 {
			children[p as usize].push(i);
		}
	}
	let mut subtree: Vec<Vec<usize>> = (0..names.len())
		.map(|i| {
			let mut out = Vec::new();
			let mut stack = std::collections::VecDeque::from([i]);
			while let Some(j) = stack.pop_front() {
				out.push(j);
				for &c in children[j].iter().rev() {
					stack.push_front(c);
				}
			}
			out
		})
		.collect();
	let mut rest_local_pos: Vec<V3> = bones.iter().map(|b| cm(v3_of(b.get("localPos")))).collect();
	let mut rest_local_rot: Vec<M3> = bones.iter().map(|b| mat_from_quat(q4_of(b.get("localQuat")))).collect();
	let mut rest_world_pos: Vec<V3> = bones.iter().map(|b| cm(v3_of(b.get("worldPos")))).collect();
	let mut rest_world_rot: Vec<M3> = bones.iter().map(|b| mat_from_quat(q4_of(b.get("worldQuat")))).collect();
	let tips = rig.get("tips");
	let markers = if tips.is_nullish() {
		0
	} else {
		add_markers(tips, &mut index, &mut parent, &mut children, &mut subtree, &mut rest_local_pos, &mut rest_local_rot, &mut rest_world_pos, &mut rest_world_rot)
	};
	let l = rig.get("landmarks");
	let head = index["Head"];
	// Landmarks re-expressed in the Head bone's rest frame, so they ride the head.
	let to_head = |p: V3| apply(&t(&rest_world_rot[head]), sub(cm(p), rest_world_pos[head]));
	let sole = l.get("sole");
	let num_or0 = |v: &JsVal| v.num().unwrap_or(0.0);
	let heel = sole.get("heel");
	let landmarks = Landmarks {
		mouth: to_head(v3_of(l.get("mouth"))),
		head_centre: to_head(v3_of(l.get("headEllipsoid").get("centre"))),
		head_radii: cm(v3_of(l.get("headEllipsoid").get("radii"))),
		sole: Sole {
			ball: num_or0(sole.get("ball")) * CM,
			tip: num_or0(sole.get("tip")) * CM,
			heel: if heel.is_nullish() || matches!(heel, JsVal::Bool(false)) {
				None
			} else {
				Some([heel.get("0").num().unwrap_or(f64::NAN) * CM, heel.get("1").num().unwrap_or(f64::NAN) * CM])
			},
		},
		scale: match l.get("scale") {
			JsVal::Obj(fields) => Some(fields.iter().map(|(k, v)| (k.clone(), v.num().unwrap_or(f64::NAN))).collect()),
			_ => None,
		},
	};
	Skeleton {
		model: rig.get("model").str().unwrap_or("").to_string(),
		names,
		index,
		parent,
		children,
		subtree,
		rest_local_pos,
		rest_local_rot,
		rest_world_pos,
		rest_world_rot,
		landmarks,
		markers,
	}
}

/// addMarkers: a rig without toe, finger, head-top or Spine1 joints still has those places on its segments; each
/// becomes a point fixed to the joint that carries it, at the X Bot's share of the segment (skeleton.js). Returns the
/// number of markers.
#[allow(clippy::too_many_arguments)]
fn add_markers(
	tips: &JsVal,
	index: &mut HashMap<String, usize>,
	parent: &mut Vec<i64>,
	children: &mut Vec<Vec<usize>>,
	subtree: &mut Vec<Vec<usize>>,
	rest_local_pos: &mut Vec<V3>,
	rest_local_rot: &mut Vec<M3>,
	rest_world_pos: &mut Vec<V3>,
	rest_world_rot: &mut Vec<M3>,
) -> usize {
	let n0 = rest_world_pos.len();
	let tip = |name: &str| -> Option<V3> {
		let v = tips.get(name);
		if v.is_nullish() {
			None
		} else {
			Some(cm(v3_of(v)))
		}
	};
	let mut put = |index: &mut HashMap<String, usize>, rest_world_pos: &mut Vec<V3>, name: String, bone: &str, world: Option<V3>| {
		let Some(&b) = index.get(bone) else { return };
		let Some(world) = world else { return };
		if index.contains_key(&name) {
			return;
		}
		let j = rest_world_pos.len();
		index.insert(name, j);
		parent.push(b as i64);
		children.push(Vec::new());
		subtree.push(Vec::new());
		rest_world_pos.push(world);
		rest_world_rot.push(rest_world_rot[b]);
		rest_local_pos.push(apply(&t(&rest_world_rot[b]), sub(world, rest_world_pos[b])));
		rest_local_rot.push([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
		let mut a = b as i64;
		while a >= 0 {
			subtree[a as usize].push(j);
			a = parent[a as usize];
		}
	};
	let p_of = |index: &HashMap<String, usize>, rest_world_pos: &Vec<V3>, name: &str| index.get(name).map(|&i| rest_world_pos[i]);
	put(index, rest_world_pos, "HeadTop_End".into(), "Head", tip("Head"));
	if let (Some(a), Some(b)) = (p_of(index, rest_world_pos, "Spine"), p_of(index, rest_world_pos, "Spine2")) {
		put(index, rest_world_pos, "Spine1".into(), "Spine", Some(scale(add(a, b), 0.5)));
	}
	for s in ["Left", "Right"] {
		let foot = p_of(index, rest_world_pos, &format!("{s}Foot"));
		let hand = p_of(index, rest_world_pos, &format!("{s}Hand"));
		let toe = tip(&format!("{s}Foot"));
		let htip = tip(&format!("{s}Hand"));
		if let (Some(foot), Some(toe)) = (foot, toe) {
			put(index, rest_world_pos, format!("{s}ToeBase"), &format!("{s}Foot"), Some([foot[0] + 0.54 * (toe[0] - foot[0]), toe[1], foot[2] + 0.54 * (toe[2] - foot[2])]));
			put(index, rest_world_pos, format!("{s}Toe_End"), &format!("{s}Foot"), Some(toe));
		}
		if let (Some(hand), Some(htip)) = (hand, htip) {
			let along = sub(htip, hand);
			let at = |t: f64| add(hand, scale(along, t));
			let w = crate::math::hypot(&along);
			for (i, t) in [0.5, 0.69, 0.85, 1.0].iter().enumerate() {
				put(index, rest_world_pos, format!("{s}HandMiddle{}", i + 1), &format!("{s}Hand"), Some(at(*t)));
			}
			put(index, rest_world_pos, format!("{s}HandIndex1"), &format!("{s}Hand"), Some(add(at(0.47), [0.0, 0.0, 0.12 * w])));
			put(index, rest_world_pos, format!("{s}HandIndex2"), &format!("{s}Hand"), Some(add(at(0.67), [0.0, 0.0, 0.12 * w])));
			put(index, rest_world_pos, format!("{s}HandPinky1"), &format!("{s}Hand"), Some(add(at(0.42), [0.0, 0.0, -0.2 * w])));
		}
	}
	rest_world_pos.len() - n0
}

/// Rig sk's size over the X Bot's for body part `part` (landmarks.scale); 1 on the X/Y Bot, which carry none.
pub fn rig_scale(sk: &Skeleton, part: &str) -> f64 {
	sk.landmarks.scale.as_ref().and_then(|s| s.iter().find(|(k, _)| k == part).map(|(_, v)| *v)).unwrap_or(1.0)
}

/// [back, up] of the heel point from the ankle at bind (m): landmarks.sole.heel on an adapted rig, else the X/Y Bot's.
pub fn sole_heel(sk: &Skeleton) -> [f64; 2] {
	sk.landmarks.sole.heel.unwrap_or([0.045, 0.005])
}

/// A world-space pose: every joint's position and rotation.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
	pub p: Vec<V3>,
	pub r: Vec<M3>,
}

/// Rest pose as a mutable world-space state { P, R }.
pub fn rest_state(sk: &Skeleton) -> State {
	State { p: sk.rest_world_pos.clone(), r: sk.rest_world_rot.clone() }
}

/// Rigidly rotate bone `b`'s subtree by world rotation R about world point `pivot`.
pub fn rotate_subtree(sk: &Skeleton, s: &mut State, b: usize, pivot: V3, r: &M3) {
	for &j in &sk.subtree[b] {
		s.p[j] = add(pivot, apply(r, sub(s.p[j], pivot)));
		s.r[j] = mul(r, &s.r[j]);
	}
}

/// World state -> per-bone LOCAL quaternions [x,y,z,w] plus the hips local position (m).
pub fn to_local(sk: &Skeleton, s: &State) -> (Vec<Q4>, V3) {
	let quats = (0..sk.names.len())
		.map(|j| {
			let p = sk.parent[j];
			quat_from_mat(&if p < 0 { s.r[j] } else { mul(&t(&s.r[p as usize]), &s.r[j]) })
		})
		.collect();
	(quats, s.p[sk.i("Hips")])
}

/// Forward kinematics from local quaternions + hips position back to a world state (joints outside the hips' subtree
/// stay at the rest pose's; the JS leaves them empty).
pub fn fk(sk: &Skeleton, quats: &[Q4], hips: V3) -> State {
	let mut s = rest_state(sk);
	for &j in &sk.subtree[sk.i("Hips")] {
		let p = sk.parent[j];
		let lr = mat_from_quat(quats.get(j).copied().unwrap_or([0.0, 0.0, 0.0, 1.0]));
		if p < 0 {
			s.r[j] = lr;
			s.p[j] = hips;
			continue;
		}
		let p = p as usize;
		s.r[j] = mul(&s.r[p], &lr);
		s.p[j] = add(s.p[p], apply(&s.r[p], sk.rest_local_pos[j]));
	}
	s
}

/// Point fixed to a bone, given in that bone's own frame (e.g. a landmark).
pub fn bone_point(s: &State, b: usize, local: V3) -> V3 {
	add(s.p[b], apply(&s.r[b], local))
}

#[cfg(test)]
pub(crate) fn x_bot() -> &'static Skeleton {
	use std::sync::OnceLock;
	static SK: OnceLock<Skeleton> = OnceLock::new();
	SK.get_or_init(|| create_skeleton_text(shipped_rig("x-bot-tpose").unwrap()).unwrap())
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn x_bot_round_trip() {
		let sk = x_bot();
		assert_eq!(sk.markers, 0);
		let hips = sk.i("Hips");
		assert_eq!(sk.subtree[hips][0], hips);
		assert_eq!(sk.subtree[hips].len(), sk.names.len());
		let mut s = rest_state(sk);
		let a = sk.i("LeftArm");
		let pa = s.p[a];
		rotate_subtree(sk, &mut s, a, pa, &super::super::math::rz(-72.0));
		let (q, h) = to_local(sk, &s);
		let back = fk(sk, &q, h);
		for j in 0..sk.names.len() {
			for c in 0..3 {
				assert!((back.p[j][c] - s.p[j][c]).abs() < 1e-9);
			}
		}
		assert_eq!(sole_heel(sk), [0.045, 0.005]);
		assert_eq!(rig_scale(sk, "hand"), 1.0);
	}
}
