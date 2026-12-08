//! Port of `src/motion/fix-collisions.js` (849 lines at 7ce50923), lane pose-collide.
//!
//! Body-collision DETECTION: capsule proxies per body segment (bone to child bone axis, radius from the measured
//! contact radii) and the penetrations between them and external blockers. Read-only: the agent's motion check and
//! the collision blockers build on it.
//!
//! Per-rig tables ported as they are (rules 1 and 2 of the owner's rules, named in the lane's handoff):
//! `CAPSULE_DEFS` (one capsule per Mixamo bone pair, with its radius joint and caps), `FINGER_NAMES` (the finger
//! capsules), `CHAIN_ROOT_CAPSULE`, `HOP_SEARCH` and `HOP_LIMIT` (skeleton hop limits).
//!
//! The rig is the traced three.js rig (`TVal::Node`): world positions are read from each node's matrixWorld as the
//! rig carries it (the JS calls `rig.updateMatrixWorld(true)` first; the caller hands over current matrices). The
//! callees of lane pose-ik (findBone, hasBindPose, bindWorldPosition, restWorldPosition, measureContactRadii) answer
//! from the recording inside a trace check (`trace::answer`) and from their port outside one.
#![allow(clippy::all)]
use crate::trace::{self, Call, Node, Res, TVal};
use crate::types::*;
use cc_doc::math;
use std::sync::{Arc, Mutex, OnceLock, Weak};

// ---- JS number helpers (Math.max / Math.min propagate NaN) ----

pub(crate) fn jmax(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a > b {
		a
	} else {
		b
	}
}
pub(crate) fn jmin(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a < b {
		a
	} else {
		b
	}
}

/// Vector3.lerp: `this + (v - this) * alpha`, per component.
pub(crate) fn lerp(a: V3, b: V3, t: f64) -> V3 {
	[a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add_scaled(a: V3, b: V3, s: f64) -> V3 {
	[a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
fn distance_sq(a: V3, b: V3) -> f64 {
	let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
	dx * dx + dy * dy + dz * dz
}
/// Vector3.distanceTo.
pub(crate) fn distance(a: V3, b: V3) -> f64 {
	math::sqrt(distance_sq(a, b))
}
fn length_sq(a: V3) -> f64 {
	a[0] * a[0] + a[1] * a[1] + a[2] * a[2]
}
/// Vector3.normalize: divide by (length || 1).
pub(crate) fn normalize(a: V3) -> V3 {
	let l = math::sqrt(length_sq(a));
	let d = if l == 0.0 || l.is_nan() { 1.0 } else { l };
	let k = 1.0 / d;
	[a[0] * k, a[1] * k, a[2] * k]
}
/// Vector3.cross (this x v).
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

// ---- the capsule table ----

/// Which IK chain and joint of that chain a capsule rides ("mid" = elbow / knee, "effector" = wrist / ankle).
#[derive(Clone, Debug, PartialEq)]
pub struct Movable {
	pub chain: String,
	pub joint: String,
}

/// One entry of CAPSULE_DEFS (or a blocker's def: id, no movable, `blocker`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CapsuleDef {
	pub id: String,
	pub start: String,
	pub end: Option<String>,
	/// A finger's ends, the first that resolves wins.
	pub ends: Vec<String>,
	pub end_optional: bool,
	pub radius_joint: Option<String>,
	pub max_radius: Option<f64>,
	pub movable: Option<Movable>,
	pub priority: Option<f64>,
	pub optional: bool,
	pub fixed_radius: Option<f64>,
	pub hand_id: Option<String>,
	pub fore_arm_id: Option<String>,
	pub blocker: bool,
}

impl CapsuleDef {
	/// The def as the JS object reads (keys as the JS literal writes them).
	pub fn to_tval(&self) -> TVal {
		let s = |v: &str| TVal::Str(v.to_string());
		let mut f: Vec<(String, TVal)> = vec![("id".into(), s(&self.id))];
		if self.blocker {
			f.push(("movable".into(), TVal::Null));
			f.push(("blocker".into(), TVal::Bool(true)));
			return TVal::Obj(f);
		}
		f.push(("start".into(), s(&self.start)));
		if let Some(e) = &self.end {
			f.push(("end".into(), s(e)));
		}
		if !self.ends.is_empty() {
			f.push(("ends".into(), TVal::Arr(self.ends.iter().map(|e| s(e)).collect())));
		}
		if self.end_optional {
			f.push(("endOptional".into(), TVal::Bool(true)));
		}
		if self.optional {
			f.push(("optional".into(), TVal::Bool(true)));
		}
		if let Some(r) = self.fixed_radius {
			f.push(("fixedRadius".into(), TVal::Num(r)));
		}
		if let Some(h) = &self.hand_id {
			f.push(("handId".into(), s(h)));
		}
		if let Some(h) = &self.fore_arm_id {
			f.push(("foreArmId".into(), s(h)));
		}
		if let Some(r) = &self.radius_joint {
			f.push(("radiusJoint".into(), s(r)));
		}
		if let Some(m) = self.max_radius {
			f.push(("maxRadius".into(), TVal::Num(m)));
		}
		f.push((
			"movable".into(),
			match &self.movable {
				Some(m) => TVal::Obj(vec![("chain".into(), s(&m.chain)), ("joint".into(), s(&m.joint))]),
				None => TVal::Null,
			},
		));
		if let Some(p) = self.priority {
			f.push(("priority".into(), TVal::Num(p)));
		}
		TVal::Obj(f)
	}
}

/// `FINGER_RADIUS`: a finger capsule's constant radius (m).
pub const FINGER_RADIUS: f64 = 0.011;
/// `FINGER_NAMES` (rules 1, 2: the Mixamo finger names).
const FINGER_NAMES: [&str; 5] = ["Thumb", "Index", "Middle", "Ring", "Pinky"];
/// Fallback radius when no measurement exists (ik.js's floor).
const RADIUS_FALLBACK: f64 = 0.01;
/// Soft-tissue compression allowance, as a fraction of the thinner capsule.
pub const DEFAULT_SLACK_FACTOR: f64 = 0.25;
/// How much closer than its reference poses a pair must come before the extra closeness counts.
pub const PAIR_TOLERANCE: f64 = 0.005;
/// The reporting floor: a pair under this depth is not reported.
pub const MIN_DEPTH: f64 = 0.004;
/// The joint-side fraction a neighbouring pair is trimmed by.
pub const TRIM_FRACTION: f64 = 0.45;
/// Compression allowance of a pair that shares a bone, as a fraction of the combined radii.
pub const HINGE_SLACK_FACTOR: f64 = 0.65;
/// `HOP_SEARCH`, `HOP_LIMIT` (rules 1, 2: skeleton hop limits).
const HOP_SEARCH: f64 = 8.0;
const HOP_LIMIT: f64 = 2.0;
/// Ternary-search steps of the segment / box solve.
const BOX_SEARCH_STEPS: usize = 48;

/// `CAPSULE_DEFS` with the finger capsules pushed after the body ones (rules 1, 2: the Mixamo bone table).
pub fn capsule_defs() -> &'static [Arc<CapsuleDef>] {
	static DEFS: OnceLock<Vec<Arc<CapsuleDef>>> = OnceLock::new();
	DEFS.get_or_init(|| {
		let mv = |chain: &str, joint: &str| Some(Movable { chain: chain.into(), joint: joint.into() });
		// (id, start, end, endOptional, radiusJoint, maxRadius, movable, priority)
		let body: Vec<(&str, &str, &str, bool, &str, Option<f64>, Option<Movable>, Option<f64>)> = vec![
			("torso", "mixamorigHips", "mixamorigSpine1", false, "Spine", Some(0.17), None, None),
			("chest", "mixamorigSpine1", "mixamorigSpine2", false, "Spine", Some(0.16), None, None),
			("head", "mixamorigNeck", "mixamorigHead", false, "Head", Some(0.11), None, None),
			("leftUpperArm", "mixamorigLeftArm", "mixamorigLeftForeArm", false, "LeftArm", None, mv("leftHand", "mid"), Some(2.0)),
			("leftForeArm", "mixamorigLeftForeArm", "mixamorigLeftHand", false, "LeftForeArm", None, mv("leftHand", "effector"), Some(2.0)),
			("leftHand", "mixamorigLeftHand", "mixamorigLeftHandMiddle1", true, "LeftHand", Some(0.06), mv("leftHand", "effector"), Some(2.0)),
			("rightUpperArm", "mixamorigRightArm", "mixamorigRightForeArm", false, "RightArm", None, mv("rightHand", "mid"), Some(2.0)),
			("rightForeArm", "mixamorigRightForeArm", "mixamorigRightHand", false, "RightForeArm", None, mv("rightHand", "effector"), Some(2.0)),
			("rightHand", "mixamorigRightHand", "mixamorigRightHandMiddle1", true, "RightHand", Some(0.06), mv("rightHand", "effector"), Some(2.0)),
			("leftThigh", "mixamorigLeftUpLeg", "mixamorigLeftLeg", false, "LeftUpLeg", None, mv("leftFoot", "mid"), Some(1.0)),
			("leftShin", "mixamorigLeftLeg", "mixamorigLeftFoot", false, "LeftLeg", None, mv("leftFoot", "effector"), Some(1.0)),
			("leftFoot", "mixamorigLeftFoot", "mixamorigLeftToeBase", false, "LeftFoot", Some(0.07), mv("leftFoot", "effector"), Some(1.0)),
			("rightThigh", "mixamorigRightUpLeg", "mixamorigRightLeg", false, "RightUpLeg", None, mv("rightFoot", "mid"), Some(1.0)),
			("rightShin", "mixamorigRightLeg", "mixamorigRightFoot", false, "RightLeg", None, mv("rightFoot", "effector"), Some(1.0)),
			("rightFoot", "mixamorigRightFoot", "mixamorigRightToeBase", false, "RightFoot", Some(0.07), mv("rightFoot", "effector"), Some(1.0)),
		];
		let mut defs: Vec<Arc<CapsuleDef>> = body
			.into_iter()
			.map(|(id, start, end, end_optional, radius_joint, max_radius, movable, priority)| {
				Arc::new(CapsuleDef {
					id: id.into(),
					start: start.into(),
					end: Some(end.into()),
					end_optional,
					radius_joint: Some(radius_joint.into()),
					max_radius,
					movable,
					priority,
					..Default::default()
				})
			})
			.collect();
		for side in ["Left", "Right"] {
			let lower = if side == "Left" { "left" } else { "right" };
			for finger in FINGER_NAMES {
				defs.push(Arc::new(CapsuleDef {
					id: format!("{lower}Hand{finger}"),
					start: format!("mixamorig{side}Hand{finger}1"),
					ends: vec![format!("mixamorig{side}Hand{finger}4"), format!("mixamorig{side}Hand{finger}3")],
					optional: true,
					fixed_radius: Some(FINGER_RADIUS),
					hand_id: Some(format!("{lower}Hand")),
					fore_arm_id: Some(format!("{lower}ForeArm")),
					movable: mv(&format!("{lower}Hand"), "effector"),
					priority: Some(2.0),
					..Default::default()
				}));
			}
		}
		defs
	})
}

// ---- the rig as the traced three.js tree ----

/// A traced three.js rig flattened in traverse order (depth first, children in order), with parent links.
#[derive(Clone, Debug)]
pub struct RigIndex {
	pub root: TVal,
	pub nodes: Vec<Arc<Node>>,
	pub parent: Vec<Option<usize>>,
}

impl RigIndex {
	pub fn of(rig: &TVal) -> Option<RigIndex> {
		let TVal::Node(root) = rig else { return None };
		let mut out = RigIndex { root: rig.clone(), nodes: Vec::new(), parent: Vec::new() };
		fn walk(n: &Arc<Node>, parent: Option<usize>, out: &mut RigIndex) {
			let i = out.nodes.len();
			out.nodes.push(n.clone());
			out.parent.push(parent);
			for c in &n.children {
				if let TVal::Node(c) = c {
					walk(c, Some(i), out);
				}
			}
		}
		walk(root, None, &mut out);
		Some(out)
	}
	/// The index of a node a callee answered: the same node object, else the first bone of that name.
	pub fn index_of(&self, node: &TVal) -> Option<usize> {
		let TVal::Node(n) = node else { return None };
		if let Some(i) = self.nodes.iter().position(|x| Arc::ptr_eq(x, n)) {
			return Some(i);
		}
		self.nodes.iter().position(|x| x.bone && x.name == n.name && x.world == n.world).or_else(|| self.nodes.iter().position(|x| x.bone == n.bone && x.name == n.name))
	}
	pub fn node(&self, i: usize) -> TVal {
		TVal::Node(self.nodes[i].clone())
	}
	/// Object3D.getWorldPosition from the carried matrixWorld.
	pub fn world_position(&self, i: usize) -> V3 {
		let w = &self.nodes[i].world;
		[w[12], w[13], w[14]]
	}
}

// ---- callees of lane pose-ik: the recording inside a trace check, their port outside one ----

fn find_bone(rig: &RigIndex, name: &str) -> Option<usize> {
	let found = trace::answer("motion/find-bone.js#findBone").unwrap_or_else(|| crate::m::motion_find_bone::find_bone(&rig.root, name));
	rig.index_of(&found)
}
fn has_bind_pose(rig: &RigIndex) -> bool {
	match trace::answer("motion/ik.js#hasBindPose") {
		Some(v) => v.truthy(),
		None => crate::m::motion_ik::has_bind_pose(&rig.root),
	}
}
fn bind_world_position(rig: &RigIndex, i: usize) -> V3 {
	match trace::answer("motion/ik.js#bindWorldPosition") {
		Some(v) => trace::v3(&v),
		None => crate::m::motion_ik::bind_world_position(&rig.root, &rig.node(i), &TVal::V3([0.0; 3])),
	}
}
fn rest_world_position(rig: &RigIndex, i: usize) -> V3 {
	match trace::answer("motion/ik.js#restWorldPosition") {
		Some(v) => trace::v3(&v),
		None => crate::m::motion_ik::rest_world_position(&rig.root, &rig.node(i), [0.0; 3]),
	}
}
fn measure_contact_radii(rig: &RigIndex) -> TVal {
	trace::answer("motion/ik.js#measureContactRadii").unwrap_or_else(|| crate::m::motion_ik::measure_contact_radii(&rig.root))
}

// ---- capsules ----

/// The shape a capsule record stands for: a body capsule or capsule blocker (`a`-`b` axis, `radius`), or a box
/// blocker (radius 0; the slack rule reads it).
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
	Capsule,
	Box { center: V3, half_extents: V3, yaw: f64 },
}

/// One capsule record: `{ def, bones, a, b, radius }` (bones are node indices of the rig's table).
#[derive(Clone, Debug, PartialEq)]
pub struct Capsule {
	pub def: Arc<CapsuleDef>,
	pub bones: Vec<usize>,
	pub a: V3,
	pub b: V3,
	pub radius: f64,
	pub shape: Shape,
}

/// buildCollisionCapsules' Map (insertion order) and the pair calibration it carries (`pairAllowances`). `parents`
/// is the rig's parent table the bone indices point into; `nodes` the rig's nodes (for the JS form).
#[derive(Clone, Debug, Default)]
pub struct CollisionCapsules {
	pub list: Vec<Capsule>,
	pub parents: Vec<Option<usize>>,
	pub nodes: Vec<Arc<Node>>,
	/// None = the rig has no bind snapshot (restPairOverlaps answered null).
	pub pair_allowances: Option<Arc<Vec<(String, f64)>>>,
}

impl CollisionCapsules {
	pub fn get(&self, id: &str) -> Option<&Capsule> {
		self.list.iter().find(|c| c.def.id == id)
	}
	/// The JS value: a Map of id to `{ def, bones, a, b, radius }` (the Map's pairAllowances is not part of it).
	pub fn to_tval(&self) -> TVal {
		TVal::Map(
			self.list
				.iter()
				.map(|c| {
					let bones = c.bones.iter().map(|i| self.nodes.get(*i).map(|n| TVal::Node(n.clone())).unwrap_or(TVal::Null)).collect();
					(
						TVal::Str(c.def.id.clone()),
						TVal::Obj(vec![
							("def".into(), c.def.to_tval()),
							("bones".into(), TVal::Arr(bones)),
							("a".into(), TVal::V3(c.a)),
							("b".into(), TVal::V3(c.b)),
							("radius".into(), TVal::Num(c.radius)),
						]),
					)
				})
				.collect(),
		)
	}
}

/// `supportsCollisionCleanup`: true when the rig carries every bone the capsule table requires.
pub fn supports_collision_cleanup(rig: &TVal) -> bool {
	let Some(rig) = RigIndex::of(rig) else { return false };
	for def in capsule_defs() {
		if def.optional {
			continue;
		}
		if find_bone(&rig, &def.start).is_none() {
			return false;
		}
		if let Some(end) = &def.end {
			if !def.end_optional && find_bone(&rig, end).is_none() {
				return false;
			}
		}
	}
	true
}

fn radius_of(radii: &TVal, joint: Option<&str>) -> f64 {
	let v = joint.map(|j| radii.get(j)).unwrap_or(&TVal::Undef);
	let x = match v {
		TVal::Undef | TVal::Null => RADIUS_FALLBACK,
		TVal::Num(n) => *n,
		TVal::Bool(b) => *b as i32 as f64,
		// Math.max's ToNumber ("" and " " are 0, "0x10" is 16)
		TVal::Str(s) => cc_view::scene::js::to_number(&cc_doc::json::Value::Str(s.clone())),
		_ => f64::NAN,
	};
	jmax(RADIUS_FALLBACK, x)
}

/// `buildCapsules`: the table against a source of bone positions; None when a required bone is missing.
fn build_capsules(rig: &RigIndex, radii: &TVal, position_of: &mut dyn FnMut(usize) -> V3) -> Option<Vec<Capsule>> {
	let mut capsules: Vec<Capsule> = Vec::new();
	for def in capsule_defs() {
		let Some(start) = find_bone(rig, &def.start) else {
			if def.optional {
				continue;
			}
			return None;
		};
		let mut end = None;
		if !def.ends.is_empty() {
			for name in &def.ends {
				end = find_bone(rig, name);
				if end.is_some() {
					break;
				}
			}
			if end.is_none() {
				continue;
			}
		} else if let Some(name) = &def.end {
			end = find_bone(rig, name);
			if end.is_none() && !def.end_optional {
				return None;
			}
		}
		let a = position_of(start);
		let b = match end {
			Some(e) => position_of(e),
			None => a,
		};
		let measured = radius_of(radii, def.radius_joint.as_deref());
		let radius = match def.fixed_radius {
			Some(r) => r,
			None => match def.max_radius {
				Some(m) if m != 0.0 && !m.is_nan() => jmin(measured, m),
				_ => measured,
			},
		};
		// a Map: a later def of the same id replaces the value in place (ids are unique in the table)
		let entry = Capsule { def: def.clone(), bones: match end { Some(e) => vec![start, e], None => vec![start] }, a, b, radius, shape: Shape::Capsule };
		match capsules.iter_mut().find(|c| c.def.id == def.id) {
			Some(slot) => *slot = entry,
			None => capsules.push(entry),
		}
	}
	Some(capsules)
}

/// `buildCollisionCapsules` typed: world-space capsules of the rig's current pose with the pair calibration, or None
/// when a required bone is missing (or no rig).
pub fn collision_capsules(rig: &TVal, radii: &TVal) -> Option<CollisionCapsules> {
	let index = RigIndex::of(rig)?;
	let radii_map = if radii.is_nullish() { measure_contact_radii(&index) } else { radii.clone() };
	let list = build_capsules(&index, &radii_map, &mut |i| index.world_position(i))?;
	let pair_allowances = rest_pair_overlaps(&index, &radii_map);
	Some(CollisionCapsules { list, parents: index.parent.clone(), nodes: index.nodes.clone(), pair_allowances })
}

/// `buildCollisionCapsules` (motion/fix-collisions.js): the JS Map, or null.
pub fn build_collision_capsules(rig: &TVal, radii: &TVal) -> TVal {
	match collision_capsules(rig, radii) {
		Some(c) => c.to_tval(),
		None => TVal::Null,
	}
}

/// Stable key for an unordered capsule pair.
fn pair_key(a: &str, b: &str) -> String {
	if a < b {
		format!("{a}|{b}")
	} else {
		format!("{b}|{a}")
	}
}

/// `restOverlapCache`: rig -> (radii -> pair overlaps), filled on a rig's first call and read after (a later change
/// of the rig does not reach it). The rig is held weakly, as the JS WeakMap does; the radii are matched by value
/// (the JS matches the radii object; measureContactRadii answers one cached object per rig).
type OverlapCache = Vec<(Weak<Node>, TVal, Arc<Vec<(String, f64)>>)>;
fn overlap_cache() -> &'static Mutex<OverlapCache> {
	static CACHE: OnceLock<Mutex<OverlapCache>> = OnceLock::new();
	CACHE.get_or_init(|| Mutex::new(Vec::new()))
}

/// `collectPairOverlaps`: every testable pair's overlap in one reference pose, merged by the larger.
fn collect_pair_overlaps(rig: &RigIndex, radii: &TVal, position_of: &mut dyn FnMut(usize) -> V3, into: &mut Vec<(String, f64)>) {
	let Some(list) = build_capsules(rig, radii, position_of) else { return };
	for i in 0..list.len() {
		for j in i + 1..list.len() {
			let Some(geo) = pair_geometry(&list[i], &list[j], &rig.parent) else { continue };
			let (pa, pb, _) = closest_points_segment_segment(geo.a0, geo.a1, geo.b0, geo.b1);
			let overlap = list[i].radius + list[j].radius - distance(pa, pb);
			if !(overlap > 0.0) {
				continue;
			}
			let key = pair_key(&list[i].def.id, &list[j].def.id);
			match into.iter_mut().find(|(k, _)| *k == key) {
				Some(slot) => {
					if overlap > slot.1 {
						slot.1 = overlap;
					}
				}
				None => {
					if overlap > 0.0 {
						into.push((key, overlap));
					}
				}
			}
		}
	}
}

/// `restPairOverlaps`: each pair's overlap in the bind pose and the rest pose (the larger), positive entries only;
/// None on a rig with no bind snapshot.
fn rest_pair_overlaps(rig: &RigIndex, radii: &TVal) -> Option<Arc<Vec<(String, f64)>>> {
	if !has_bind_pose(rig) {
		return None;
	}
	let TVal::Node(root) = &rig.root else { return None };
	{
		let mut cache = overlap_cache().lock().unwrap();
		cache.retain(|(w, _, _)| w.strong_count() > 0);
		if let Some((_, _, o)) = cache.iter().find(|(w, r, _)| std::ptr::eq(w.as_ptr(), Arc::as_ptr(root)) && r == radii) {
			return Some(o.clone());
		}
	}
	let mut overlaps = Vec::new();
	collect_pair_overlaps(rig, radii, &mut |i| bind_world_position(rig, i), &mut overlaps);
	collect_pair_overlaps(rig, radii, &mut |i| rest_world_position(rig, i), &mut overlaps);
	let overlaps = Arc::new(overlaps);
	overlap_cache().lock().unwrap().push((Arc::downgrade(root), radii.clone(), overlaps.clone()));
	Some(overlaps)
}

/// `closestPointsSegmentSegment` (the textbook segment / segment distance): the closest points on p1-q1 and p2-q2
/// (the JS writes them into outA, outB) and the squared distance.
pub fn closest_points_segment_segment(p1: V3, q1: V3, p2: V3, q2: V3) -> (V3, V3, f64) {
	let d1 = sub(q1, p1);
	let d2 = sub(q2, p2);
	let r = sub(p1, p2);
	let a = dot(d1, d1);
	let e = dot(d2, d2);
	let f = dot(d2, r);
	let s;
	let t;
	if a <= 1e-12 && e <= 1e-12 {
		return (p1, p2, dot(r, r));
	}
	if a <= 1e-12 {
		s = 0.0;
		t = jmax(0.0, jmin(1.0, f / e));
	} else {
		let c = dot(d1, r);
		if e <= 1e-12 {
			t = 0.0;
			s = jmax(0.0, jmin(1.0, -c / a));
		} else {
			let b = dot(d1, d2);
			let denom = a * e - b * b;
			let mut s0 = if denom > 1e-12 { jmax(0.0, jmin(1.0, (b * f - c * e) / denom)) } else { 0.0 };
			let mut t0 = (b * s0 + f) / e;
			if t0 < 0.0 {
				t0 = 0.0;
				s0 = jmax(0.0, jmin(1.0, -c / a));
			} else if t0 > 1.0 {
				t0 = 1.0;
				s0 = jmax(0.0, jmin(1.0, (b - c) / a));
			}
			s = s0;
			t = t0;
		}
	}
	let out_a = add_scaled(p1, d1, s);
	let out_b = add_scaled(p2, d2, t);
	(out_a, out_b, distance_sq(out_a, out_b))
}

/// `boneHops`: ancestor hop count between two bones, or Infinity past `limit`.
fn bone_hops(parents: &[Option<usize>], b0: usize, b1: usize, limit: f64) -> f64 {
	let mut hops = 0.0;
	let mut node = Some(b0);
	while let Some(n) = node {
		if !(hops <= limit) {
			break;
		}
		if n == b1 {
			return hops;
		}
		node = parents.get(n).copied().flatten();
		hops += 1.0;
	}
	hops = 0.0;
	let mut node = Some(b1);
	while let Some(n) = node {
		if !(hops <= limit) {
			break;
		}
		if n == b0 {
			return hops;
		}
		node = parents.get(n).copied().flatten();
		hops += 1.0;
	}
	f64::INFINITY
}

fn bones_related(parents: &[Option<usize>], b0: usize, b1: usize) -> bool {
	bone_hops(parents, b0, b1, HOP_LIMIT) <= HOP_LIMIT
}

fn capsules_adjacent(ca: &Capsule, cb: &Capsule, parents: &[Option<usize>]) -> bool {
	ca.bones.iter().any(|ba| cb.bones.iter().any(|bb| bones_related(parents, *ba, *bb)))
}

/// Which end of `ca` faces `cb` on the skeleton: true = the start endpoint.
fn joint_side_is_start(ca: &Capsule, cb: &Capsule, parents: &[Option<usize>]) -> bool {
	let hops_of = |bone: usize| cb.bones.iter().map(|other| bone_hops(parents, bone, *other, HOP_SEARCH)).fold(f64::INFINITY, jmin);
	let first = hops_of(ca.bones[0]);
	let last = if ca.bones.len() > 1 { hops_of(ca.bones[ca.bones.len() - 1]) } else { first };
	first <= last
}

/// `ca` with the joint-side TRIM_FRACTION cut off.
fn trim_toward_joint(ca: &Capsule, cb: &Capsule, parents: &[Option<usize>]) -> (V3, V3) {
	if joint_side_is_start(ca, cb, parents) {
		(lerp(ca.a, ca.b, TRIM_FRACTION), ca.b)
	} else {
		(ca.a, lerp(ca.b, ca.a, TRIM_FRACTION))
	}
}

fn shared_bone_count(ca: &Capsule, cb: &Capsule) -> usize {
	ca.bones.iter().filter(|b| cb.bones.contains(b)).count()
}

/// `pairExcluded`: pairs never tested (finger rules, same chain without a shared joint).
fn pair_excluded(ca: &Capsule, cb: &Capsule) -> bool {
	let fa = ca.def.hand_id.as_deref().filter(|s| !s.is_empty());
	let fb = cb.def.hand_id.as_deref().filter(|s| !s.is_empty());
	if fa.is_some() && fb.is_some() {
		return true;
	}
	if let Some(fa) = fa {
		if cb.def.id == fa || Some(cb.def.id.as_str()) == ca.def.fore_arm_id.as_deref() {
			return true;
		}
	}
	if let Some(fb) = fb {
		if ca.def.id == fb || Some(ca.def.id.as_str()) == cb.def.fore_arm_id.as_deref() {
			return true;
		}
	}
	let chain_a = ca.def.movable.as_ref().map(|m| m.chain.as_str()).filter(|s| !s.is_empty());
	let chain_b = cb.def.movable.as_ref().map(|m| m.chain.as_str());
	if chain_a.is_some() && chain_a == chain_b && shared_bone_count(ca, cb) == 0 {
		return true;
	}
	false
}

struct Geometry {
	a0: V3,
	a1: V3,
	b0: V3,
	b1: V3,
	hinge: bool,
}

/// `pairGeometry`: the segments to test for one pair, or None when the pair is not testable.
fn pair_geometry(ca: &Capsule, cb: &Capsule, parents: &[Option<usize>]) -> Option<Geometry> {
	if pair_excluded(ca, cb) {
		return None;
	}
	if !capsules_adjacent(ca, cb, parents) {
		return Some(Geometry { a0: ca.a, a1: ca.b, b0: cb.a, b1: cb.b, hinge: false });
	}
	let shared = shared_bone_count(ca, cb);
	if shared >= 2 || ca.bones.is_empty() || cb.bones.is_empty() {
		return None;
	}
	if ca.def.movable.is_none() && cb.def.movable.is_none() {
		return None;
	}
	let (a0, a1) = trim_toward_joint(ca, cb, parents);
	let (b0, b1) = trim_toward_joint(cb, ca, parents);
	Some(Geometry { a0, a1, b0, b1, hinge: shared == 1 })
}

// ---- external blockers ----

/// A blocker as collision-blockers.js builds it: `{ id, kind: "capsule", a, b, radius }` or
/// `{ id, kind: "box", center, halfExtents, yaw }` (radians about world Y), world space.
#[derive(Clone, Debug, PartialEq)]
pub enum Blocker {
	Capsule { id: String, a: V3, b: V3, radius: f64 },
	Box { id: String, center: V3, half_extents: V3, yaw: f64 },
}

impl Blocker {
	pub fn id(&self) -> &str {
		match self {
			Blocker::Capsule { id, .. } | Blocker::Box { id, .. } => id,
		}
	}
	/// The JS record (Vector3s as V3).
	pub fn to_tval(&self) -> TVal {
		match self {
			Blocker::Capsule { id, a, b, radius } => TVal::Obj(vec![
				("id".into(), TVal::Str(id.clone())),
				("kind".into(), TVal::Str("capsule".into())),
				("a".into(), TVal::V3(*a)),
				("b".into(), TVal::V3(*b)),
				("radius".into(), TVal::Num(*radius)),
			]),
			Blocker::Box { id, center, half_extents, yaw } => TVal::Obj(vec![
				("id".into(), TVal::Str(id.clone())),
				("kind".into(), TVal::Str("box".into())),
				("center".into(), TVal::V3(*center)),
				("halfExtents".into(), TVal::V3(*half_extents)),
				("yaw".into(), TVal::Num(*yaw)),
			]),
		}
	}
	/// A blocker from a JS-shaped record (`{x, y, z}` objects or Vector3s); None when it is not one.
	pub fn from_tval(v: &TVal) -> Option<Blocker> {
		let point = |p: &TVal| -> Option<V3> {
			match p {
				TVal::V3(a) => Some(*a),
				TVal::Obj(_) => Some([p.get("x").num(), p.get("y").num(), p.get("z").num()]),
				_ => None,
			}
		};
		let id = match v.get("id") {
			TVal::Str(s) => s.clone(),
			_ => return None,
		};
		match v.get("kind").str() {
			"capsule" => Some(Blocker::Capsule { id, a: point(v.get("a"))?, b: point(v.get("b"))?, radius: match v.get("radius") { TVal::Num(n) => *n, _ => f64::NAN } }),
			"box" => Some(Blocker::Box { id, center: point(v.get("center"))?, half_extents: point(v.get("halfExtents"))?, yaw: match v.get("yaw") { TVal::Num(n) => *n, _ => f64::NAN } }),
			_ => None,
		}
	}
}

fn finite3(p: V3) -> bool {
	p.iter().all(|x| x.is_finite())
}

/// `blockerEntry`: a blocker as a capsule record (never movable, no bones), or None when it is malformed.
fn blocker_entry(shape: &Blocker) -> Option<Capsule> {
	let def = Arc::new(CapsuleDef { id: shape.id().to_string(), blocker: true, ..Default::default() });
	match shape {
		Blocker::Capsule { a, b, radius, .. } => {
			if !finite3(*a) || !finite3(*b) || !radius.is_finite() || *radius < 0.0 {
				return None;
			}
			Some(Capsule { def, bones: vec![], a: *a, b: *b, radius: *radius, shape: Shape::Capsule })
		}
		Blocker::Box { center, half_extents, yaw, .. } => {
			if !finite3(*center) || !finite3(*half_extents) {
				return None;
			}
			let h = [half_extents[0].abs(), half_extents[1].abs(), half_extents[2].abs()];
			let yaw = if yaw.is_finite() { *yaw } else { 0.0 };
			Some(Capsule { def, bones: vec![], a: [0.0; 3], b: [0.0; 3], radius: 0.0, shape: Shape::Box { center: *center, half_extents: h, yaw } })
		}
	}
}

/// `CHAIN_ROOT_CAPSULE` (rules 1, 2: the Mixamo chains' root capsules).
fn chain_root_capsule(chain: &str) -> Option<&'static str> {
	match chain {
		"leftHand" => Some("leftUpperArm"),
		"rightHand" => Some("rightUpperArm"),
		"leftFoot" => Some("leftThigh"),
		"rightFoot" => Some("rightThigh"),
		_ => None,
	}
}

fn normalize_blockers(blockers: &[Blocker]) -> Vec<Capsule> {
	blockers.iter().filter_map(blocker_entry).collect()
}

/// `boxSignedDistance`: signed distance from `point` to an oriented box (negative inside), the closest surface
/// point and the outward normal there; `prefer` picks the exit face of an inside point.
fn box_signed_distance(center: V3, h: V3, yaw: f64, point: V3, prefer: Option<V3>) -> (f64, V3, V3) {
	let cos = math::cos(yaw);
	let sin = math::sin(yaw);
	let dx = point[0] - center[0];
	let dy = point[1] - center[1];
	let dz = point[2] - center[2];
	let local = [cos * dx - sin * dz, dy, sin * dx + cos * dz];
	let outward = |l: V3| -> V3 {
		let w = [cos * l[0] + sin * l[2], l[1], -sin * l[0] + cos * l[2]];
		[w[0] + center[0], w[1] + center[1], w[2] + center[2]]
	};
	let outside_x = local[0].abs() - h[0];
	let outside_y = local[1].abs() - h[1];
	let outside_z = local[2].abs() - h[2];
	if outside_x > 0.0 || outside_y > 0.0 || outside_z > 0.0 {
		let clamped = [jmax(-h[0], jmin(h[0], local[0])), jmax(-h[1], jmin(h[1], local[1])), jmax(-h[2], jmin(h[2], local[2]))];
		let dist = distance(local, clamped);
		let surface = outward(clamped);
		let normal;
		if dist > 1e-9 {
			let nx = (local[0] - clamped[0]) / dist;
			let ny = (local[1] - clamped[1]) / dist;
			let nz = (local[2] - clamped[2]) / dist;
			normal = normalize([cos * nx + sin * nz, ny, -sin * nx + cos * nz]);
		} else {
			let gaps = [h[0] - local[0].abs(), h[1] - local[1].abs(), h[2] - local[2].abs()];
			let m = gaps.iter().copied().fold(f64::INFINITY, jmin);
			// indexOf(NaN) is -1: local[-1] is undefined, axis -1 sets no component
			let axis = gaps.iter().position(|g| *g == m);
			let mut l = [0.0; 3];
			if let Some(axis) = axis {
				l[axis] = if local[axis] < 0.0 { -1.0 } else { 1.0 };
			}
			normal = normalize([cos * l[0] + sin * l[2], l[1], -sin * l[0] + cos * l[2]]);
		}
		return (dist, surface, normal);
	}
	let mut best_axis = 0;
	let mut best_sign = 1.0;
	let mut best_exit = f64::INFINITY;
	let mut best_aligned = false;
	for axis in 0..3 {
		for sign in [-1.0, 1.0] {
			let exit = h[axis] - sign * local[axis];
			let mut aligned = false;
			if let Some(p) = prefer {
				let face = [cos * (if axis == 0 { sign } else { 0.0 }) + sin * (if axis == 2 { sign } else { 0.0 }), if axis == 1 { sign } else { 0.0 }, -sin * (if axis == 0 { sign } else { 0.0 }) + cos * (if axis == 2 { sign } else { 0.0 })];
				aligned = dot(face, p) > 0.0;
			}
			if (aligned && !best_aligned) || (aligned == best_aligned && exit < best_exit) {
				best_axis = axis;
				best_sign = sign;
				best_exit = exit;
				best_aligned = aligned;
			}
		}
	}
	let mut clamped = local;
	clamped[best_axis] = best_sign * h[best_axis];
	let surface = outward(clamped);
	let normal = normalize([
		cos * (if best_axis == 0 { best_sign } else { 0.0 }) + sin * (if best_axis == 2 { best_sign } else { 0.0 }),
		if best_axis == 1 { best_sign } else { 0.0 },
		-sin * (if best_axis == 0 { best_sign } else { 0.0 }) + cos * (if best_axis == 2 { best_sign } else { 0.0 }),
	]);
	(-best_exit, surface, normal)
}

/// `closestSegmentBox`: ternary search of the segment's parameter; (signed distance, segment point, surface point,
/// normal).
fn closest_segment_box(p: V3, q: V3, center: V3, h: V3, yaw: f64, prefer: Option<V3>) -> (f64, V3, V3, V3) {
	let mut surface = [0.0; 3];
	let mut normal = [0.0; 3];
	let at = |t: f64, surface: &mut V3, normal: &mut V3| -> f64 {
		let (d, s, n) = box_signed_distance(center, h, yaw, lerp(p, q, t), None);
		*surface = s;
		*normal = n;
		d
	};
	let mut lo = 0.0;
	let mut hi = 1.0;
	for _ in 0..BOX_SEARCH_STEPS {
		let third = (hi - lo) / 3.0;
		let m1 = lo + third;
		let m2 = hi - third;
		if at(m1, &mut surface, &mut normal) < at(m2, &mut surface, &mut normal) {
			hi = m2;
		} else {
			lo = m1;
		}
	}
	let t = (lo + hi) / 2.0;
	let mut dist = at(t, &mut surface, &mut normal);
	if dist < 0.0 {
		if let Some(pr) = prefer {
			let (d, s, n) = box_signed_distance(center, h, yaw, lerp(p, q, t), Some(pr));
			dist = d;
			surface = s;
			normal = n;
		}
	}
	(dist, lerp(p, q, t), surface, normal)
}

/// `blockerContact`: one capsule against one blocker: (gap from the capsule's axis to the blocker's surface,
/// normal from the blocker toward the capsule, point on the capsule axis, point on the blocker surface).
fn blocker_contact(capsule: &Capsule, blocker: &Capsule, root_anchor: Option<V3>) -> (f64, V3, V3, V3) {
	if let Shape::Box { center, half_extents, yaw } = &blocker.shape {
		let mut prefer = None;
		if let Some(anchor) = root_anchor {
			let v = sub(anchor, lerp(capsule.a, capsule.b, 0.5));
			if length_sq(v) > 1e-12 {
				prefer = Some(normalize(v));
			}
		}
		let (gap, pa, pb, normal) = closest_segment_box(capsule.a, capsule.b, *center, *half_extents, *yaw, prefer);
		return (gap, normal, pa, pb);
	}
	let (pa, pb, _) = closest_points_segment_segment(capsule.a, capsule.b, blocker.a, blocker.b);
	let axis_gap = distance(pa, pb);
	let mut normal = sub(pa, pb);
	if length_sq(normal) < 1e-12 {
		normal = cross([0.0, 0.0, 1.0], sub(capsule.b, capsule.a));
		if length_sq(normal) < 1e-12 {
			normal = [0.0, 1.0, 0.0];
		}
	}
	let normal = normalize(normal);
	let pb = add_scaled(pb, normal, blocker.radius);
	(axis_gap - blocker.radius, normal, pa, pb)
}

/// What `detectPenetrations` reads from its options; `Default` is the JS defaults (pairAllowances undefined = the
/// capsules' own calibration).
#[derive(Clone, Debug)]
pub struct DetectOptions {
	pub offset: f64,
	pub slack_factor: f64,
	/// None = undefined (use the capsules' own); Some(None) = null (no calibration).
	pub pair_allowances: Option<Option<Arc<Vec<(String, f64)>>>>,
	pub blockers: Vec<Blocker>,
}

impl Default for DetectOptions {
	fn default() -> Self {
		DetectOptions { offset: 0.002, slack_factor: DEFAULT_SLACK_FACTOR, pair_allowances: None, blockers: Vec::new() }
	}
}

/// One penetration record: `{ a, b, depth, normal, pointA, pointB }`, normal from b toward a.
#[derive(Clone, Debug, PartialEq)]
pub struct Penetration {
	pub a: Capsule,
	pub b: Capsule,
	pub depth: f64,
	pub normal: V3,
	pub point_a: V3,
	pub point_b: V3,
}

/// `detectPenetrations`: every penetrating pair (self pairs, then blockers against movable capsules), deepest first.
pub fn detect_penetrations(capsules: Option<&CollisionCapsules>, options: &DetectOptions) -> Vec<Penetration> {
	let Some(capsules) = capsules else { return Vec::new() };
	let calibration = match &options.pair_allowances {
		None => capsules.pair_allowances.clone(),
		Some(c) => c.clone(),
	};
	let (offset, slack_factor) = (options.offset, options.slack_factor);
	let list = &capsules.list;
	let parents = &capsules.parents;
	let mut out: Vec<Penetration> = Vec::new();
	for i in 0..list.len() {
		for j in i + 1..list.len() {
			let (ca, cb) = (&list[i], &list[j]);
			let Some(geo) = pair_geometry(ca, cb, parents) else { continue };
			let (pa, pb, _) = closest_points_segment_segment(geo.a0, geo.a1, geo.b0, geo.b1);
			let overlap = ca.radius + cb.radius + offset - distance(pa, pb);
			let slack = if geo.hinge { HINGE_SLACK_FACTOR * (ca.radius + cb.radius) } else { slack_factor * jmin(ca.radius, cb.radius) };
			let key = pair_key(&ca.def.id, &cb.def.id);
			let bind_overlap = calibration.as_ref().and_then(|c| c.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)).unwrap_or(0.0);
			let allowance = jmax(slack, if bind_overlap > 0.0 { bind_overlap + PAIR_TOLERANCE } else { 0.0 });
			let depth = overlap - allowance;
			if depth < MIN_DEPTH {
				continue;
			}
			let mut normal = sub(pa, pb);
			if length_sq(normal) < 1e-12 {
				normal = cross([0.0, 0.0, 1.0], sub(ca.b, ca.a));
				if length_sq(normal) < 1e-12 {
					normal = [0.0, 1.0, 0.0];
				}
			}
			out.push(Penetration { a: ca.clone(), b: cb.clone(), depth, normal: normalize(normal), point_a: pa, point_b: pb });
		}
	}
	let shapes = normalize_blockers(&options.blockers);
	for blocker in &shapes {
		let reach = match &blocker.shape {
			Shape::Box { half_extents, .. } => Some(math::sqrt(length_sq(*half_extents))),
			Shape::Capsule => None,
		};
		for capsule in list {
			let Some(movable) = &capsule.def.movable else { continue };
			if let (Some(reach), Shape::Box { center, .. }) = (reach, &blocker.shape) {
				let gap = jmax(0.0, capsule.radius * (1.0 - slack_factor) + offset - MIN_DEPTH);
				if crate::m::motion_far_box::far_from_box(capsule.a, capsule.b, *center, reach, gap) {
					continue;
				}
			}
			let root_anchor = chain_root_capsule(&movable.chain).and_then(|id| capsules.get(id)).map(|c| c.a);
			let (gap, normal, pa, pb) = blocker_contact(capsule, blocker, root_anchor);
			let overlap = capsule.radius + offset - gap;
			let slack = slack_factor * if matches!(blocker.shape, Shape::Box { .. }) { capsule.radius } else { jmin(capsule.radius, blocker.radius) };
			let depth = overlap - slack;
			if depth < MIN_DEPTH {
				continue;
			}
			out.push(Penetration { a: capsule.clone(), b: blocker.clone(), depth, normal, point_a: pa, point_b: pb });
		}
	}
	// deepest first, stable (Array.prototype.sort with `y.depth - x.depth`). Changed (listed): a NaN depth (only
	// from a radius that is not a number) goes last; the JS's comparator answers NaN for it, and the order the
	// engine's sort then leaves, real depths included, is its own.
	out.sort_by(|x, y| match (x.depth.is_nan(), y.depth.is_nan()) {
		(false, false) => y.depth.partial_cmp(&x.depth).unwrap_or(std::cmp::Ordering::Equal),
		(a, b) => a.cmp(&b),
	});
	out
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("buildCollisionCapsules", |c: &mut Call| -> Res<TVal> { Ok(build_collision_capsules(c.arg(0), c.arg(1))) }),
	("closestPointsSegmentSegment", |c: &mut Call| -> Res<TVal> {
		let (a, b, d) = closest_points_segment_segment(trace::v3(c.arg(0)), trace::v3(c.arg(1)), trace::v3(c.arg(2)), trace::v3(c.arg(3)));
		// outA and outB are written in place
		if c.args.len() > 5 {
			c.args[4] = TVal::V3(a);
			c.args[5] = TVal::V3(b);
		}
		Ok(TVal::Num(d))
	}),
];

#[cfg(test)]
mod tests {
	use super::*;

	/// The pair calibration and detectPenetrations against the JS original on the 16 recorded rigs, with seeded
	/// blockers and options (the lane's collide-ref.mjs writes the cases; the recorded callee answers ride along).
	/// `CC_POSE_COLLIDE_REF=<corpus/pose-collide/traces> cargo test -p cc-pose --lib collision_report`
	static DETECT_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

	#[test]
	fn collision_report_as_the_js() {
		let Some(dir) = std::env::var_os("CC_POSE_COLLIDE_REF") else { return };
		let adapters: &[(&str, trace::Adapter)] = &[("collisionReport", |c: &mut Call| -> Res<TVal> {
			let caps = collision_capsules(c.arg(0), c.arg(1));
			let Some(caps) = caps else { return Ok(TVal::Null) };
			let allowances = match &caps.pair_allowances {
				Some(a) => TVal::Arr(a.iter().map(|(k, v)| TVal::Arr(vec![TVal::Str(k.clone()), TVal::Num(*v)])).collect()),
				None => TVal::Null,
			};
			let TVal::Arr(options) = c.arg(2).clone() else { return Ok(TVal::Null) };
			let mut cases = Vec::new();
			for o in &options {
				let mut opts = DetectOptions::default();
				if let TVal::Num(n) = o.get("offset") {
					opts.offset = *n;
				}
				if let TVal::Num(n) = o.get("slackFactor") {
					opts.slack_factor = *n;
				}
				if matches!(o.get("pairAllowances"), TVal::Null) {
					opts.pair_allowances = Some(None);
				}
				if let TVal::Arr(b) = o.get("blockers") {
					opts.blockers = b.iter().filter_map(Blocker::from_tval).collect();
				}
				let found = detect_penetrations(Some(&caps), &opts);
				// timing against the JS on the same inputs (collide-time.mjs: x100 per option set, after a warm-up)
				for _ in 0..10 {
					std::hint::black_box(detect_penetrations(Some(&caps), &opts));
				}
				let t0 = std::time::Instant::now();
				for _ in 0..100 {
					std::hint::black_box(detect_penetrations(Some(&caps), &opts));
				}
				DETECT_NS.fetch_add(t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
				cases.push(TVal::Arr(
					found
						.iter()
						.map(|p| {
							TVal::Obj(vec![
								("a".into(), TVal::Str(p.a.def.id.clone())),
								("b".into(), TVal::Str(p.b.def.id.clone())),
								("depth".into(), TVal::Num(p.depth)),
								("normal".into(), TVal::V3(p.normal)),
								("pointA".into(), TVal::V3(p.point_a)),
								("pointB".into(), TVal::V3(p.point_b)),
							])
						})
						.collect(),
				));
			}
			Ok(TVal::Obj(vec![("allowances".into(), allowances), ("cases".into(), TVal::Arr(cases))]))
		}), ("rigVariants", rig_variants)];
		let r = trace::check_module(std::path::Path::new(&dir), "motion/fix-collisions.js", adapters);
		println!("collisionReport and rigVariants: {} of {} samples pass; detect_penetrations 6400 calls: {:.1} ms", r.pass, r.samples, DETECT_NS.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1e6);
		for d in r.differ.iter().take(10) {
			println!("  differ: {d}");
		}
		assert_eq!(r.pass, r.samples);
	}

	/// rigVariants: supportsCollisionCleanup, buildCollisionCapsules (twice on one rig: warm, or with an equal radii copy) and
	/// detectPenetrations against the JS original on the recorded rigs with bones taken away, no bind snapshot or no
	/// radii, and blockers placed on the limbs (the lane's rig-variants.mjs writes the cases with the JS's callee
	/// answers). Checked by collision_report_as_the_js.
	fn rig_variants(c: &mut Call) -> Res<TVal> {
		let rig = c.arg(0).clone();
		let radii = c.arg(1).clone();
		let blockers: Vec<Blocker> = match c.arg(3) {
			TVal::Arr(b) => b.iter().filter_map(Blocker::from_tval).collect(),
			_ => Vec::new(),
		};
		let supports = supports_collision_cleanup(&rig);
		let report = |caps: Option<CollisionCapsules>| -> TVal {
			let Some(caps) = caps else { return TVal::Null };
			let list = caps
				.list
				.iter()
				.map(|k| {
					let bones = k.bones.iter().map(|i| TVal::Str(caps.nodes[*i].name.clone())).collect();
					TVal::Arr(vec![TVal::Str(k.def.id.clone()), TVal::Arr(bones), TVal::V3(k.a), TVal::V3(k.b), TVal::Num(k.radius)])
				})
				.collect();
			let allowances = match &caps.pair_allowances {
				Some(a) => TVal::Arr(a.iter().map(|(k, v)| TVal::Arr(vec![TVal::Str(k.clone()), TVal::Num(*v)])).collect()),
				None => TVal::Null,
			};
			let options = [
				DetectOptions::default(),
				DetectOptions { pair_allowances: Some(None), slack_factor: 0.1, ..Default::default() },
				DetectOptions { blockers: blockers.clone(), ..Default::default() },
				DetectOptions { blockers: blockers.clone(), offset: 0.03, slack_factor: 0.4, ..Default::default() },
			];
			let pens = options
				.iter()
				.map(|o| {
					TVal::Arr(
						detect_penetrations(Some(&caps), o)
							.iter()
							.map(|p| {
								TVal::Obj(vec![
									("a".into(), TVal::Str(p.a.def.id.clone())),
									("b".into(), TVal::Str(p.b.def.id.clone())),
									("depth".into(), TVal::Num(p.depth)),
									("normal".into(), TVal::V3(p.normal)),
									("pointA".into(), TVal::V3(p.point_a)),
									("pointB".into(), TVal::V3(p.point_b)),
								])
							})
							.collect(),
					)
				})
				.collect();
			TVal::Obj(vec![("caps".into(), TVal::Arr(list)), ("allowances".into(), allowances), ("pens".into(), TVal::Arr(pens))])
		};
		let first = report(collision_capsules(&rig, &radii));
		// "copy": an equal radii object (the JS misses its identity cache; this port's cache matches by value)
		let second = report(collision_capsules(&rig, &radii));
		Ok(TVal::Obj(vec![("supports".into(), TVal::Bool(supports)), ("first".into(), first), ("second".into(), second)]))
	}

	#[test]
	fn segment_distance_degenerate_cases() {
		// both points: the plain distance; a point against a segment: clamped
		let (a, b, d) = closest_points_segment_segment([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
		assert_eq!((a, b, d), ([0.0; 3], [1.0, 0.0, 0.0], 1.0));
		let (_, b, d) = closest_points_segment_segment([0.5, 1.0, 0.0], [0.5, 1.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
		assert_eq!((b, d), ([0.5, 0.0, 0.0], 1.0));
	}
}
