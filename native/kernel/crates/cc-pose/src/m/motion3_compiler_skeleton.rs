//! Port of `src/motion3/compiler/skeleton.js` (128 lines at 7ce50923), lane pose-rig: the rig skeleton of the motion3
//! compiler, bind data from a rig JSON (`native/kernel/crates/cc-motion/rigs/<model>.json`) in METRES, the rig root at the origin facing
//! +Z with +X on the character's left.
//!
//! Typed: `Skeleton` (createSkeleton), `State` (a world state { P, R }). The adapters turn the JS values of the
//! traces into these and back (`Skeleton::from_tval`, `Skeleton::to_tval`).
use super::motion3_compiler_math::r3::{self, M3, V};
use super::motion3_compiler_math::{m3_of, m3_tval, q_of, q_tval, v_of, v_tval};
use crate::trace::{self, Call, Res, TVal};
use cc_doc::json::Value;

const CM: f64 = 0.01;

/// landmarks.sole: how far the skin's sole lies below the ToeBase / Toe_End joints at bind (m), and the heel point.
#[derive(Clone, Debug, PartialEq)]
pub struct Sole {
	pub ball: f64,
	pub tip: f64,
	pub heel: Option<Vec<f64>>,
}

/// createSkeleton's landmarks (m; mouth and head centre in the Head bone's rest frame).
#[derive(Clone, Debug, PartialEq)]
pub struct Landmarks {
	pub mouth: V,
	pub head_centre: V,
	pub head_radii: Vec<f64>,
	pub sole: Sole,
	/// An adapted rig's proportions to the X Bot ({ foot, hand, arm, hips, girth }), in written order; absent on the
	/// X/Y Bot.
	pub scale: Option<Vec<(String, f64)>>,
}

/// createSkeleton's answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Skeleton {
	pub model: String,
	pub names: Vec<String>,
	/// name -> index in written order (the joints, then the markers addMarkers adds).
	pub index: Vec<(String, usize)>,
	pub parent: Vec<i64>,
	pub children: Vec<Vec<usize>>,
	/// subtree[i]: i and every descendant, parents before children (then the markers it carries).
	pub subtree: Vec<Vec<usize>>,
	pub rest_local_pos: Vec<V>,
	pub rest_local_rot: Vec<M3>,
	pub rest_world_pos: Vec<V>,
	pub rest_world_rot: Vec<M3>,
	pub landmarks: Landmarks,
	/// The number of markers (0: none, and no `markers` key).
	pub markers: usize,
}

impl Skeleton {
	/// `sk.index[name]`.
	pub fn idx(&self, name: &str) -> Option<usize> {
		self.index.iter().find(|(n, _)| n == name).map(|(_, i)| *i)
	}
}

/// A world state: per joint (and marker) its world position and rotation; None where fk set none.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
	pub p: Vec<Option<V>>,
	pub r: Vec<Option<M3>>,
}

/// A JSON value (a rig file) as a trace value, to read it the one way.
pub fn tval_of_json(v: &Value) -> TVal {
	match v {
		Value::Null => TVal::Null,
		Value::Bool(b) => TVal::Bool(*b),
		Value::Num(n) => TVal::Num(*n),
		Value::Str(s) => TVal::Str(s.clone()),
		Value::Arr(a) => TVal::Arr(a.iter().map(tval_of_json).collect()),
		Value::Obj(f) => TVal::Obj(f.iter().map(|(k, x)| (k.clone(), tval_of_json(x))).collect()),
	}
}

fn nums(v: &TVal) -> Vec<f64> {
	match v {
		TVal::Arr(a) => a.iter().map(TVal::num).collect(),
		_ => Vec::new(),
	}
}

/// `createSkeleton(rigJson)`.
pub fn create_skeleton_typed(rig: &TVal) -> Skeleton {
	let bones = match rig.get("bones") {
		TVal::Arr(b) => b.clone(),
		_ => Vec::new(),
	};
	let names: Vec<String> = bones.iter().map(|b| b.get("name").str().to_string()).collect();
	let mut index: Vec<(String, usize)> = Vec::new();
	for (i, n) in names.iter().enumerate() {
		match index.iter_mut().find(|(k, _)| k == n) {
			Some(e) => e.1 = i,
			None => index.push((n.clone(), i)),
		}
	}
	let mut parent: Vec<i64> = bones.iter().map(|b| b.get("parent").num() as i64).collect();
	let mut children: Vec<Vec<usize>> = vec![Vec::new(); names.len()];
	for (i, &p) in parent.iter().enumerate() {
		if p >= 0 {
			children[p as usize].push(i);
		}
	}
	// subtree[i] = i and every descendant, parents before children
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
	let m = |v: &TVal| -> V {
		let a = nums(v);
		[a.first().copied().unwrap_or(f64::NAN) * CM, a.get(1).copied().unwrap_or(f64::NAN) * CM, a.get(2).copied().unwrap_or(f64::NAN) * CM]
	};
	let mut rest_local_pos: Vec<V> = bones.iter().map(|b| m(b.get("localPos"))).collect();
	let mut rest_local_rot: Vec<M3> = bones.iter().map(|b| r3::mat_from_quat(q_of(b.get("localQuat")))).collect();
	let mut rest_world_pos: Vec<V> = bones.iter().map(|b| m(b.get("worldPos"))).collect();
	let mut rest_world_rot: Vec<M3> = bones.iter().map(|b| r3::mat_from_quat(q_of(b.get("worldQuat")))).collect();
	let tips = rig.get("tips");
	let markers = if tips.truthy() {
		let mut sk = Parts { index: &mut index, parent: &mut parent, children: &mut children, subtree: &mut subtree, rest_local_pos: &mut rest_local_pos, rest_local_rot: &mut rest_local_rot, rest_world_pos: &mut rest_world_pos, rest_world_rot: &mut rest_world_rot };
		add_markers(tips, &mut sk)
	} else {
		0
	};
	let l = rig.get("landmarks");
	let head = index.iter().find(|(n, _)| n == "Head").map(|(_, i)| *i);
	let to_head = |p: &TVal| -> V {
		let Some(h) = head else { return [f64::NAN; 3] };
		r3::apply(&r3::t(&rest_world_rot[h]), r3::sub(m(p), rest_world_pos[h]))
	};
	let sole = l.get("sole");
	let landmarks = Landmarks {
		mouth: to_head(l.get("mouth")),
		head_centre: to_head(l.get("headEllipsoid").get("centre")),
		head_radii: nums(l.get("headEllipsoid").get("radii")).iter().map(|v| v * CM).collect(),
		sole: Sole {
			ball: if sole.get("ball").is_nullish() { 0.0 } else { sole.get("ball").num() } * CM,
			tip: if sole.get("tip").is_nullish() { 0.0 } else { sole.get("tip").num() } * CM,
			heel: if sole.get("heel").truthy() { Some(nums(sole.get("heel")).iter().map(|v| v * CM).collect()) } else { None },
		},
		scale: match l.get("scale") {
			TVal::Obj(f) if l.get("scale").truthy() => Some(f.iter().map(|(k, v)| (k.clone(), v.num())).collect()),
			_ => None,
		},
	};
	Skeleton { model: rig.get("model").str().to_string(), names, index, parent, children, subtree, rest_local_pos, rest_local_rot, rest_world_pos, rest_world_rot, landmarks, markers }
}

struct Parts<'a> {
	index: &'a mut Vec<(String, usize)>,
	parent: &'a mut Vec<i64>,
	children: &'a mut Vec<Vec<usize>>,
	subtree: &'a mut Vec<Vec<usize>>,
	rest_local_pos: &'a mut Vec<V>,
	rest_local_rot: &'a mut Vec<M3>,
	rest_world_pos: &'a mut Vec<V>,
	rest_world_rot: &'a mut Vec<M3>,
}

/// addMarkers: a rig without toe, finger, head-top or Spine1 joints (a lowvis rig; `tips` gives the far end of its
/// head, hands and feet at bind, cm) gets a MARKER for each of those places, a point fixed to the joint that carries
/// it at the X Bot's share of the segment. The names and shares are the X Bot's (rules 1 and 2: per-rig code, kept as
/// the JS has it). Returns the number of markers.
fn add_markers(tips: &TVal, sk: &mut Parts) -> usize {
	let m = |v: &TVal| -> Option<V> {
		let a = nums(v);
		(a.len() >= 3).then(|| [a[0] * CM, a[1] * CM, a[2] * CM])
	};
	let n0 = sk.rest_world_pos.len();
	fn idx(sk: &Parts, name: &str) -> Option<usize> {
		sk.index.iter().find(|(n, _)| n == name).map(|(_, i)| *i)
	}
	fn put(sk: &mut Parts, name: &str, bone: &str, world: Option<V>) {
		let b = idx(sk, bone);
		let (Some(b), Some(world)) = (b, world) else { return };
		if idx(sk, name).is_some() {
			return;
		}
		let j = sk.rest_world_pos.len();
		sk.index.push((name.to_string(), j));
		sk.parent.push(b as i64);
		sk.children.push(Vec::new());
		sk.subtree.push(Vec::new());
		sk.rest_world_pos.push(world);
		let rot = sk.rest_world_rot[b];
		sk.rest_world_rot.push(rot);
		let local = r3::apply(&r3::t(&rot), r3::sub(world, sk.rest_world_pos[b]));
		sk.rest_local_pos.push(local);
		sk.rest_local_rot.push(r3::i3());
		let mut a = b as i64;
		while a >= 0 {
			sk.subtree[a as usize].push(j);
			a = sk.parent[a as usize];
		}
	}
	let p = |sk: &Parts, name: &str| idx(sk, name).map(|i| sk.rest_world_pos[i]);
	put(sk, "HeadTop_End", "Head", if tips.get("Head").truthy() { m(tips.get("Head")) } else { None });
	if let (Some(a), Some(b)) = (p(sk, "Spine"), p(sk, "Spine2")) {
		put(sk, "Spine1", "Spine", Some(r3::scale(r3::add(a, b), 0.5)));
	}
	for s in ["Left", "Right"] {
		let foot = p(sk, &format!("{s}Foot"));
		let hand = p(sk, &format!("{s}Hand"));
		let toe = m(tips.get(&format!("{s}Foot")));
		let tip = m(tips.get(&format!("{s}Hand")));
		if let (Some(foot), Some(toe)) = (foot, toe) {
			// the ball of the foot: 0.54 of the way from the ankle to the toe tip, at the tip's height (the X Bot's ToeBase)
			put(sk, &format!("{s}ToeBase"), &format!("{s}Foot"), Some([foot[0] + 0.54 * (toe[0] - foot[0]), toe[1], foot[2] + 0.54 * (toe[2] - foot[2])]));
			put(sk, &format!("{s}Toe_End"), &format!("{s}Foot"), Some(toe));
		}
		if let (Some(hand), Some(tip)) = (hand, tip) {
			// the middle finger's joints at 0.5, 0.69, 0.85 and 1 of the hand; the index and pinky knuckles beside it
			let along = r3::sub(tip, hand);
			let at = |t: f64| r3::add(hand, r3::scale(along, t));
			let w = r3::len(along);
			for (i, t) in [0.5, 0.69, 0.85, 1.0].iter().enumerate() {
				put(sk, &format!("{s}HandMiddle{}", i + 1), &format!("{s}Hand"), Some(at(*t)));
			}
			put(sk, &format!("{s}HandIndex1"), &format!("{s}Hand"), Some(r3::add(at(0.47), [0.0, 0.0, 0.12 * w])));
			put(sk, &format!("{s}HandIndex2"), &format!("{s}Hand"), Some(r3::add(at(0.67), [0.0, 0.0, 0.12 * w])));
			put(sk, &format!("{s}HandPinky1"), &format!("{s}Hand"), Some(r3::add(at(0.42), [0.0, 0.0, -0.2 * w])));
		}
	}
	sk.rest_world_pos.len() - n0
}

impl Skeleton {
	/// The skeleton as the JS object createSkeleton answers.
	pub fn to_tval(&self) -> TVal {
		let ints = |v: &[usize]| TVal::Arr(v.iter().map(|i| TVal::Num(*i as f64)).collect());
		let mut landmarks = vec![
			("mouth".to_string(), v_tval(self.landmarks.mouth)),
			("headCentre".to_string(), v_tval(self.landmarks.head_centre)),
			("headRadii".to_string(), TVal::Arr(self.landmarks.head_radii.iter().map(|x| TVal::Num(*x)).collect())),
		];
		let mut sole = vec![("ball".to_string(), TVal::Num(self.landmarks.sole.ball)), ("tip".to_string(), TVal::Num(self.landmarks.sole.tip))];
		if let Some(h) = &self.landmarks.sole.heel {
			sole.push(("heel".to_string(), TVal::Arr(h.iter().map(|x| TVal::Num(*x)).collect())));
		}
		landmarks.push(("sole".to_string(), TVal::Obj(sole)));
		if let Some(s) = &self.landmarks.scale {
			landmarks.push(("scale".to_string(), TVal::Obj(s.iter().map(|(k, v)| (k.clone(), TVal::Num(*v))).collect())));
		}
		let mut out = vec![
			("model".to_string(), TVal::Str(self.model.clone())),
			("names".to_string(), TVal::Arr(self.names.iter().map(|n| TVal::Str(n.clone())).collect())),
			("index".to_string(), TVal::Obj(self.index.iter().map(|(n, i)| (n.clone(), TVal::Num(*i as f64))).collect())),
			("parent".to_string(), TVal::Arr(self.parent.iter().map(|p| TVal::Num(*p as f64)).collect())),
			("children".to_string(), TVal::Arr(self.children.iter().map(|c| ints(c)).collect())),
			("subtree".to_string(), TVal::Arr(self.subtree.iter().map(|c| ints(c)).collect())),
			("restLocalPos".to_string(), TVal::Arr(self.rest_local_pos.iter().map(|v| v_tval(*v)).collect())),
			("restLocalRot".to_string(), TVal::Arr(self.rest_local_rot.iter().map(m3_tval).collect())),
			("restWorldPos".to_string(), TVal::Arr(self.rest_world_pos.iter().map(|v| v_tval(*v)).collect())),
			("restWorldRot".to_string(), TVal::Arr(self.rest_world_rot.iter().map(m3_tval).collect())),
			("landmarks".to_string(), TVal::Obj(landmarks)),
		];
		if self.markers > 0 {
			out.push(("markers".to_string(), TVal::Num(self.markers as f64)));
		}
		TVal::Obj(out)
	}

	/// A skeleton from the JS object createSkeleton answers.
	pub fn from_tval(v: &TVal) -> Skeleton {
		let arr = |k: &str| match v.get(k) {
			TVal::Arr(a) => a.clone(),
			_ => Vec::new(),
		};
		let ints = |t: &TVal| nums(t).iter().map(|x| *x as usize).collect::<Vec<_>>();
		let l = v.get("landmarks");
		let sole = l.get("sole");
		Skeleton {
			model: v.get("model").str().to_string(),
			names: arr("names").iter().map(|n| n.str().to_string()).collect(),
			index: match v.get("index") {
				TVal::Obj(f) => f.iter().map(|(k, x)| (k.clone(), x.num() as usize)).collect(),
				_ => Vec::new(),
			},
			parent: arr("parent").iter().map(|p| p.num() as i64).collect(),
			children: arr("children").iter().map(ints).collect(),
			subtree: arr("subtree").iter().map(ints).collect(),
			rest_local_pos: arr("restLocalPos").iter().map(v_of).collect(),
			rest_local_rot: arr("restLocalRot").iter().map(m3_of).collect(),
			rest_world_pos: arr("restWorldPos").iter().map(v_of).collect(),
			rest_world_rot: arr("restWorldRot").iter().map(m3_of).collect(),
			landmarks: Landmarks {
				mouth: v_of(l.get("mouth")),
				head_centre: v_of(l.get("headCentre")),
				head_radii: nums(l.get("headRadii")),
				sole: Sole { ball: sole.get("ball").num(), tip: sole.get("tip").num(), heel: (!sole.get("heel").is_nullish()).then(|| nums(sole.get("heel"))) },
				scale: match l.get("scale") {
					TVal::Obj(f) => Some(f.iter().map(|(k, x)| (k.clone(), x.num())).collect()),
					_ => None,
				},
			},
			markers: if v.get("markers").is_nullish() { 0 } else { v.get("markers").num() as usize },
		}
	}
}

/// `restState(sk)`: the rest pose as a world state.
pub fn rest_state(sk: &Skeleton) -> State {
	State { p: sk.rest_world_pos.iter().map(|p| Some(*p)).collect(), r: sk.rest_world_rot.iter().map(|r| Some(*r)).collect() }
}

/// `rotateSubtree(sk, s, b, pivot, R)`: rigidly rotates bone b's subtree by world rotation R about world point pivot.
pub fn rotate_subtree(sk: &Skeleton, s: &mut State, b: usize, pivot: V, r: &M3) {
	for &j in &sk.subtree[b] {
		let (Some(p), Some(rj)) = (s.p[j], s.r[j]) else { continue };
		s.p[j] = Some(r3::add(pivot, r3::apply(r, r3::sub(p, pivot))));
		s.r[j] = Some(r3::mul(r, &rj));
	}
}

/// `toLocal(sk, s)`: a world state as per-bone LOCAL quaternions [x, y, z, w] and the hips local position (m).
pub fn to_local(sk: &Skeleton, s: &State) -> (Vec<[f64; 4]>, V) {
	let nan = [[f64::NAN; 3]; 3];
	let quats = (0..sk.names.len())
		.map(|j| {
			let p = sk.parent[j];
			let rj = s.r[j].unwrap_or(nan);
			r3::quat_from_mat(&if p < 0 { rj } else { r3::mul(&r3::t(&s.r[p as usize].unwrap_or(nan)), &rj) })
		})
		.collect();
	let hips = sk.idx("Hips").and_then(|h| s.p[h]).unwrap_or([f64::NAN; 3]);
	(quats, hips)
}

/// `fk(sk, quats, hips)`: forward kinematics from local quaternions and the hips position back to a world state. A
/// marker (addMarkers) has no quaternion of its own: a missing one is the identity.
pub fn fk_typed(sk: &Skeleton, quats: &[Option<[f64; 4]>], hips: V) -> State {
	let n = sk.parent.len();
	let mut s = State { p: vec![None; n], r: vec![None; n] };
	let Some(h) = sk.idx("Hips") else { return s };
	for &j in &sk.subtree[h] {
		let p = sk.parent[j];
		let lr = r3::mat_from_quat(quats.get(j).copied().flatten().unwrap_or([0.0, 0.0, 0.0, 1.0]));
		if p < 0 {
			s.r[j] = Some(lr);
			s.p[j] = Some(hips);
			continue;
		}
		let p = p as usize;
		let nan = [[f64::NAN; 3]; 3];
		let rp = s.r[p].unwrap_or(nan);
		s.r[j] = Some(r3::mul(&rp, &lr));
		s.p[j] = Some(r3::add(s.p[p].unwrap_or([f64::NAN; 3]), r3::apply(&rp, sk.rest_local_pos[j])));
	}
	s
}

/// `rigScale(sk, part)`: rig sk's size over the X Bot's for body part `part`; 1 on the X/Y Bot.
pub fn rig_scale_typed(sk: &Skeleton, part: &str) -> f64 {
	sk.landmarks.scale.as_ref().and_then(|s| s.iter().find(|(k, _)| k == part)).map(|(_, v)| *v).unwrap_or(1.0)
}

/// `soleHeel(sk)`: [back, up] of the heel point from the ankle at bind (m); the X/Y Bot's when the rig has none.
pub fn sole_heel_typed(sk: &Skeleton) -> Vec<f64> {
	sk.landmarks.sole.heel.clone().unwrap_or_else(|| vec![0.045, 0.005])
}

/// `bonePoint(s, b, local)`: a point fixed to a bone, given in that bone's own frame.
pub fn bone_point_typed(s: &State, b: usize, local: V) -> V {
	let nan = [[f64::NAN; 3]; 3];
	r3::add(s.p[b].unwrap_or([f64::NAN; 3]), r3::apply(&s.r[b].unwrap_or(nan), local))
}

fn state_tval(s: &State) -> TVal {
	TVal::Obj(vec![
		("P".to_string(), TVal::Arr(s.p.iter().map(|p| p.map(v_tval).unwrap_or(TVal::Undef)).collect())),
		("R".to_string(), TVal::Arr(s.r.iter().map(|r| r.as_ref().map(m3_tval).unwrap_or(TVal::Undef)).collect())),
	])
}

fn state_of(v: &TVal) -> State {
	let list = |k: &str| match v.get(k) {
		TVal::Arr(a) => a.clone(),
		_ => Vec::new(),
	};
	State {
		p: list("P").iter().map(|x| (!x.is_nullish()).then(|| v_of(x))).collect(),
		r: list("R").iter().map(|x| (!x.is_nullish()).then(|| m3_of(x))).collect(),
	}
}

// ---- JS values in and out ----

/// `createSkeleton` (motion3/compiler/skeleton.js).
pub fn create_skeleton(rig_json: &TVal) -> TVal {
	create_skeleton_typed(rig_json).to_tval()
}
/// `fk`.
pub fn fk(sk: &TVal, quats: &TVal, hips: &TVal) -> TVal {
	let q: Vec<Option<[f64; 4]>> = match quats {
		TVal::Arr(a) => a.iter().map(|x| (!x.is_nullish()).then(|| q_of(x))).collect(),
		_ => Vec::new(),
	};
	state_tval(&fk_typed(&Skeleton::from_tval(sk), &q, v_of(hips)))
}
/// `rigScale`.
pub fn rig_scale(sk: &TVal, part: &str) -> f64 {
	// sk?.landmarks?.scale?.[part] ?? 1: read off the JS value as it is
	let v = sk.get("landmarks").get("scale").get(part);
	if v.is_nullish() {
		1.0
	} else {
		v.num()
	}
}
/// `soleHeel`.
pub fn sole_heel(sk: &TVal) -> TVal {
	let h = sk.get("landmarks").get("sole").get("heel");
	if h.is_nullish() {
		TVal::Arr(vec![TVal::Num(0.045), TVal::Num(0.005)])
	} else {
		h.clone()
	}
}
/// `bonePoint`.
pub fn bone_point(s: &TVal, b: f64, local: &TVal) -> TVal {
	v_tval(bone_point_typed(&state_of(s), b as usize, v_of(local)))
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("createSkeleton", |c: &mut Call| -> Res<TVal> { Ok(create_skeleton(c.arg(0))) }),
	("fk", |c: &mut Call| -> Res<TVal> { Ok(fk(c.arg(0), c.arg(1), c.arg(2))) }),
	("rigScale", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(rig_scale(c.arg(0), trace::string(c.arg(1))))) }),
	("soleHeel", |c: &mut Call| -> Res<TVal> { Ok(sole_heel(c.arg(0))) }),
	("bonePoint", |c: &mut Call| -> Res<TVal> { Ok(bone_point(c.arg(0), trace::num(c.arg(1)), c.arg(2))) }),
	("restState", |c: &mut Call| -> Res<TVal> { Ok(state_tval(&rest_state(&Skeleton::from_tval(c.arg(0))))) }),
	("toLocal", |c: &mut Call| -> Res<TVal> {
		let (q, hips) = to_local(&Skeleton::from_tval(c.arg(0)), &state_of(c.arg(1)));
		Ok(TVal::Obj(vec![("quats".to_string(), TVal::Arr(q.into_iter().map(q_tval).collect())), ("hips".to_string(), v_tval(hips))]))
	}),
	("rotateSubtree", |c: &mut Call| -> Res<TVal> {
		let mut s = state_of(c.arg(1));
		rotate_subtree(&Skeleton::from_tval(c.arg(0)), &mut s, trace::num(c.arg(2)) as usize, v_of(c.arg(3)), &m3_of(c.arg(4)));
		c.args[1] = state_tval(&s);
		Ok(TVal::Undef)
	}),
];

#[cfg(test)]
mod tests {
	use super::*;

	/// restState, rotateSubtree and toLocal (no run reached them), from the JS: the rest state turned back to locals
	/// gives the rest local turns, and a quarter turn of the hips subtree about the hips turns every joint with it.
	#[test]
	fn unreached_from_the_js() {
		let rig = tval_of_json(&cc_doc::json::parse(cc_view::scene::rig_model::X_BOT_JSON).unwrap());
		let sk = create_skeleton_typed(&rig);
		let s = rest_state(&sk);
		let (q, hips) = to_local(&sk, &s);
		assert_eq!(hips, sk.rest_world_pos[0]);
		for (j, qj) in q.iter().enumerate() {
			let back = r3::mat_from_quat(*qj);
			for a in 0..3 {
				for b in 0..3 {
					assert!((back[a][b] - sk.rest_local_rot[j][a][b]).abs() < 1e-9, "joint {j}");
				}
			}
		}
		let mut s2 = rest_state(&sk);
		let r = r3::ry(90.0);
		rotate_subtree(&sk, &mut s2, 0, sk.rest_world_pos[0], &r);
		let head = sk.idx("Head").unwrap();
		let want = r3::add(sk.rest_world_pos[0], r3::apply(&r, r3::sub(sk.rest_world_pos[head], sk.rest_world_pos[0])));
		assert_eq!(s2.p[head], Some(want));
		// fk of the rest locals gives the rest world state back
		let back = fk_typed(&sk, &q.iter().map(|x| Some(*x)).collect::<Vec<_>>(), hips);
		for j in 0..sk.names.len() {
			let (a, b) = (back.p[j].unwrap(), sk.rest_world_pos[j]);
			assert!(r3::dist(a, b) < 1e-9, "joint {j}");
		}
	}
}
