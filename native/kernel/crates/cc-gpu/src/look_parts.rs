//! Figure look: parts.js (the shared pieces of the looks).
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/looks/parts.js 129` (DEFAULT_TINT, clayMaterial, accentColor, createJointRig, span, PARTS, KNUCKLES,
//!   restOf; solidsOf is in `look_solids.rs` beside the convex hull it uses)
//!
//! Measured by: through looks (module cases looks.jsonl).
use crate::looks::{add, color_mul, length, normalize, q_from_unit_vectors, rig17, scale, sub, Graph, Kind, Mat, Rgb, JOINT_COUNT, Q, V3};

pub const DEFAULT_TINT: &str = "#c9b7a4";

/// `clayMaterial(color)`: the Studio's clay values.
pub fn clay_material(color: Rgb) -> Mat {
	Mat { env_map_intensity: 0.35, ..Mat::standard(color, 0.66, 0.0) }
}

/// `accentColor(tint, k)`: a darker shade of the tint.
pub fn accent_color(tint: Rgb, k: f64) -> Rgb {
	color_mul(tint, k)
}

/// `createJointRig()`: a root group and 17 joint groups at rest. Returns (root, joints).
pub fn create_joint_rig(g: &mut Graph) -> (usize, Vec<usize>) {
	let rig = rig17();
	let root = g.node(Kind::Group, None);
	let joints = (0..JOINT_COUNT)
		.map(|j| {
			let n = g.node(Kind::Group, Some(root));
			g.nodes[n].position = rig.rest[j];
			n
		})
		.collect();
	(root, joints)
}

/// createJointRig's `setPose(pos, quat, frame)`.
pub fn set_joint_pose(g: &mut Graph, joints: &[usize], pos: &[f64], quat: &[f64], frame: usize) {
	let (p, q) = (frame * JOINT_COUNT * 3, frame * JOINT_COUNT * 4);
	for (j, &n) in joints.iter().enumerate() {
		g.nodes[n].position = [pos[p + j * 3], pos[p + j * 3 + 1], pos[p + j * 3 + 2]];
		g.nodes[n].quaternion = [quat[q + j * 4], quat[q + j * 4 + 1], quat[q + j * 4 + 2], quat[q + j * 4 + 3]];
	}
}

/// createJointRig's `attach(name, mesh, centre)`: parents `mesh` to joint `name` at `centre` (rest world space).
pub fn attach(g: &mut Graph, joints: &[usize], name: &str, mesh: usize, centre: V3) -> usize {
	let rig = rig17();
	let j = rig.index(name);
	let r = rig.rest[j];
	g.nodes[mesh].position = [centre[0] - r[0], centre[1] - r[1], centre[2] - r[2]];
	g.nodes[mesh].cast_shadow = true;
	g.nodes[mesh].receive_shadow = true;
	g.nodes[mesh].parent = Some(joints[j]);
	g.nodes[joints[j]].children.push(mesh);
	mesh
}

/// A drawn node with no parent yet (attach parents it).
pub fn loose(g: &mut Graph, kind: Kind, geometry: usize, material: usize) -> usize {
	g.mesh(kind, None, geometry, material)
}

/// `restOf(name)` (J): the joint's rest world position.
pub fn rest_of(name: &str) -> V3 {
	rig17().rest_of(name)
}

/// `span(a, b)`: midpoint, length and the turn of +Y onto a -> b.
pub struct Span {
	pub centre: V3,
	pub length: f64,
	pub quaternion: Q,
}

pub fn span(a: V3, b: V3) -> Span {
	let dir = sub(b, a);
	let length_ = length(dir);
	Span { centre: scale(add(a, b), 0.5), length: length_, quaternion: q_from_unit_vectors([0.0, 1.0, 0.0], normalize(dir)) }
}

/// One entry of PARTS: a limb (from, to, w, d), a block (centre, size), with the head and foot flags.
#[derive(Debug, Clone)]
pub struct Part {
	pub id: String,
	pub joint: String,
	pub from: Option<V3>,
	pub to: Option<V3>,
	pub w: f64,
	pub d: f64,
	pub hand: bool,
	pub foot: bool,
	pub head: bool,
	pub centre: V3,
	pub size: V3,
}

fn block_part(id: &str, joint: &str, centre: V3, size: V3, head: bool) -> Part {
	Part { id: id.into(), joint: joint.into(), from: None, to: None, w: 0.0, d: 0.0, hand: false, foot: false, head, centre, size }
}

fn limbs(side: &str) -> Vec<Part> {
	let rig = rig17();
	let s = if side == "Left" { 1.0 } else { -1.0 };
	let j = |n: &str| rig.rest_of(&format!("{side}{n}"));
	let ankle = j("Foot");
	let toe = rig.tip(&format!("{side}Foot"));
	let limb = |id: &str, joint: &str, from: V3, to: V3, w: f64, d: f64, hand: bool| Part { id: format!("{side}{id}"), joint: format!("{side}{joint}"), from: Some(from), to: Some(to), w, d, hand, foot: false, head: false, centre: [0.0; 3], size: [0.0; 3] };
	vec![
		limb("UpperArm", "Arm", j("Arm"), j("ForeArm"), 0.09, 0.095, false),
		limb("ForeArm", "ForeArm", j("ForeArm"), j("Hand"), 0.078, 0.082, false),
		limb("Hand", "Hand", j("Hand"), rig.tip(&format!("{side}Hand")), 0.04, 0.095, true),
		limb("Thigh", "UpLeg", j("Leg"), j("UpLeg"), 0.13, 0.135, false),
		limb("Shin", "Leg", [ankle[0], ankle[1] - 0.012, ankle[2]], j("Leg"), 0.1, 0.105, false),
		Part {
			id: format!("{side}Foot"),
			joint: format!("{side}Foot"),
			from: None,
			to: None,
			w: 0.0,
			d: 0.0,
			hand: false,
			foot: true,
			head: false,
			centre: [s * ankle[0].abs(), 0.04, (toe[2] + ankle[2] - 0.06) / 2.0],
			size: [0.1, 0.08, toe[2] - ankle[2] + 0.06],
		},
	]
}

/// PARTS: the torso and head blocks, then the left and the right limbs.
pub fn parts() -> Vec<Part> {
	let mut out = vec![
		block_part("Pelvis", "Hips", [0.0, 1.045, 0.005], [0.3, 0.185, 0.19], false),
		block_part("Belly", "Spine", [0.0, 1.238, 0.0], [0.245, 0.17, 0.16], false),
		block_part("Chest", "Spine2", [0.0, 1.42, -0.025], [0.31, 0.165, 0.2], false),
		block_part("Neck", "Neck", [0.0, 1.548, -0.025], [0.085, 0.075, 0.085], false),
		block_part("Head", "Head", [0.0, 1.7, 0.005], [0.175, 0.235, 0.2], true),
	];
	out.extend(limbs("Left"));
	out.extend(limbs("Right"));
	out
}

/// KNUCKLES: [joint, size].
pub fn knuckles() -> Vec<(String, f64)> {
	["Left", "Right"]
		.iter()
		.flat_map(|side| [("Arm", 0.075), ("ForeArm", 0.065), ("Hand", 0.055), ("UpLeg", 0.105), ("Leg", 0.085), ("Foot", 0.07)].map(|(n, s)| (format!("{side}{n}"), s)))
		.collect()
}

/// The module against the JS original's records: parts.js is measured through every look of looks.jsonl.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	crate::looks::check(inputs)
}
