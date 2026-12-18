//! Port of `src/motion3/bricks/reverse.js` (55 lines at 7ce50923), lane pose-take: a compiled X Bot frame (world bone
//! positions and rotations, CozyClay space) -> the SOMA pose the model reads: a root position and 30 world rotations in
//! SOMA space, positions by SOMA forward kinematics. Each SOMA joint turns with an X Bot bone and a constant frame
//! offset (soma-calib.js). The arms and legs are re-aimed by two-bone IK on SOMA's bone lengths so the wrists and ankles
//! land on the X Bot's, the elbows and knees bending toward the X Bot's. (The calibration of one rig pair: rule 1,
//! ported as it is.)
use super::motion3_bricks_soma::m3::{self, add, apply, axis_rot, clamp, cross, dot, len, mat_from_quat, mul, norm, scale, sub, M, V};
use super::motion3_bricks_soma::{sid, soma_fk, to_soma_point, to_soma_rot, SOMA_JOINTS, SOMA_OFFSET, SOMA_PARENT, XBOT_BONE};
use super::motion3_take_edit::js;
use crate::trace::{self, Call, Res, TVal};
use cc_doc::math;

/// soma-calib.js SOMA_CALIB: the constant frame offset from each SOMA joint's X Bot bone to the joint, [x, y, z, w].
const SOMA_CALIB: [[f64; 4]; 30] = [
	[0.49831, 0.5012, 0.49779, 0.50269],
	[0.54145, 0.4594, 0.53617, 0.45641],
	[0.48901, 0.5157, 0.48194, 0.5125],
	[0.52832, 0.45901, 0.53665, 0.47138],
	[0.62384, 0.34996, 0.61628, 0.32947],
	[0.61809, 0.35819, 0.60614, 0.34966],
	[0.52989, 0.47112, 0.52771, 0.46774],
	[0.53024, 0.47085, 0.52779, 0.46753],
	[0.5299, 0.47129, 0.52792, 0.46733],
	[0.53018, 0.47079, 0.52739, 0.46811],
	[0.07734, 0.07123, 0.70565, 0.70072],
	[0.04574, 0.00151, 0.68674, 0.72546],
	[0.03243, -0.05755, 0.69458, 0.71637],
	[0.12839, 0.04706, 0.71096, 0.68981],
	[0.28834, 0.00956, 0.59058, 0.75364],
	[0.45252, -0.28781, 0.60865, 0.58475],
	[0.69469, -0.70611, 0.06077, -0.12299],
	[0.72159, -0.69037, 0.00353, -0.0518],
	[-0.71268, 0.69963, 0.0348, 0.03728],
	[0.68282, -0.7074, 0.08413, -0.16205],
	[0.76198, -0.57931, 0.02902, -0.288],
	[-0.64039, 0.62067, 0.22759, 0.39099],
	[0.53012, 0.48509, -0.50788, -0.4751],
	[-0.49398, -0.51299, 0.47181, 0.51982],
	[0.40433, 0.68132, -0.40712, -0.45451],
	[-0.51088, -0.50232, 0.61489, 0.32952],
	[0.47453, -0.50845, -0.48303, 0.53196],
	[-0.51936, 0.47403, 0.51091, -0.49449],
	[-0.46666, 0.41791, 0.67023, -0.39796],
	[-0.33589, 0.62103, 0.49772, -0.50376],
];

fn calib(j: usize) -> M {
	let q = SOMA_CALIB[j];
	let n = m3::hypot(&q);
	mat_from_quat(q.map(|v| v / n))
}

/// The limbs re-aimed: SOMA a, b, c and the X Bot bones xa, xb, xc.
fn limbs() -> Vec<[String; 6]> {
	["Left", "Right"]
		.iter()
		.flat_map(|s| [[format!("{s}Arm"), format!("{s}ForeArm"), format!("{s}Hand"), format!("{s}Arm"), format!("{s}ForeArm"), format!("{s}Hand")], [format!("{s}Leg"), format!("{s}Shin"), format!("{s}Foot"), format!("{s}UpLeg"), format!("{s}Leg"), format!("{s}Foot")]])
		.collect()
}

const I3: M = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// The rotation taking unit direction a onto unit direction b by the shortest arc.
fn arc(a: V, b: V) -> M {
	let c = cross(a, b);
	let s = len(c);
	if s < 1e-9 {
		return I3;
	}
	axis_rot(norm(c), math::atan2(s, dot(a, b)) * 180.0 / math::PI)
}

fn world_pos(root: V, r: &[M], j: usize) -> V {
	let mut p = [0.0; 3];
	let mut a = j;
	while a > 0 {
		let parent = SOMA_PARENT[a] as usize;
		p = add(p, apply(&r[parent], SOMA_OFFSET[a]));
		a = parent;
	}
	add(root, p)
}

/// Aims limb a-b-c (SOMA joints) at target t with the middle joint toward pole point m. Changes R.
fn aim_limb(root: V, r: &mut [M], a: usize, b: usize, c: usize, t: V, m: V) {
	let pa = world_pos(root, r, a);
	let (l1, l2) = (len(SOMA_OFFSET[b]), len(SOMA_OFFSET[c]));
	let d = clamp(len(sub(t, pa)), (l1 - l2).abs() + 1e-4, l1 + l2 - 1e-4);
	let u = norm(sub(t, pa));
	let pm = sub(m, pa);
	let v = norm(sub(pm, scale(u, dot(pm, u))));
	let ca = clamp((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d), -1.0, 1.0);
	let pb = add(pa, add(scale(u, l1 * ca), scale(v, l1 * math::sqrt(1.0 - ca * ca))));
	let e = add(pa, scale(u, d));
	r[a] = mul(&arc(norm(apply(&r[a], SOMA_OFFSET[b])), norm(sub(pb, pa))), &r[a]);
	r[b] = mul(&arc(norm(apply(&r[b], SOMA_OFFSET[c])), norm(sub(e, pb))), &r[b]);
}

/// The SOMA pose: root, 30 world rotations, 30 world positions (SOMA space).
#[derive(Clone, Debug, PartialEq)]
pub struct SomaPose {
	pub root: V,
	pub r: Vec<M>,
	pub p: Vec<V>,
}

/// `somaPose(sk, s)`: `index` is the compiler skeleton's bone index by name (sk.index); `sp`, `sr` the compiled frame
/// state's world positions and rotations ({ P, R }, CozyClay space). None where the JS throws (a bone the skeleton has
/// not).
pub fn soma_pose(index: &dyn Fn(&str) -> Option<usize>, sp: &[V], sr: &[M]) -> Option<SomaPose> {
	let mut r: Vec<M> = Vec::with_capacity(SOMA_JOINTS.len());
	for j in 0..SOMA_JOINTS.len() {
		r.push(to_soma_rot(&mul(sr.get(index(XBOT_BONE[j])?)?, &calib(j))));
	}
	let x = |n: &str| -> Option<V> { Some(to_soma_point(*sp.get(index(n)?)?)) };
	let hipmid = scale(add(x("LeftUpLeg")?, x("RightUpLeg")?), 0.5);
	let root = sub(hipmid, apply(&r[0], scale(add(SOMA_OFFSET[sid("LeftLeg")], SOMA_OFFSET[sid("RightLeg")]), 0.5)));
	for [a, b, c, xa, xb, xc] in limbs() {
		// the pole point: the X Bot's elbow/knee, moved with the limb root so it is read relative to SOMA's joint
		let shift = sub(world_pos(root, &r, sid(&a)), x(&xa)?);
		let (t, m) = (x(&xc)?, add(x(&xb)?, shift));
		aim_limb(root, &mut r, sid(&a), sid(&b), sid(&c), t, m);
	}
	let p = soma_fk(root, &r);
	Some(SomaPose { root, r, p })
}

/// A traced compiler skeleton's `index` as a lookup.
pub fn index_of(sk: &TVal) -> impl Fn(&str) -> Option<usize> + '_ {
	move |name: &str| match sk.get("index").get(name) {
		TVal::Num(n) if *n >= 0.0 => Some(*n as usize),
		_ => None,
	}
}
/// A traced frame state { P, R }.
pub fn state_of(s: &TVal) -> (Vec<V>, Vec<M>) {
	(js::arr(s.get("P")).iter().map(m3::v_of).collect(), js::arr(s.get("R")).iter().map(m3::m_of).collect())
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[("somaPose", |c: &mut Call| -> Res<TVal> {
	let (sp, sr) = state_of(c.arg(1));
	let pose = soma_pose(&index_of(c.arg(0)), &sp, &sr).ok_or_else(|| js::type_error("Cannot read properties of undefined"))?;
	Ok(js::obj(vec![("root", m3::v_t(pose.root)), ("R", TVal::Arr(pose.r.iter().map(m3::m_t).collect())), ("P", TVal::Arr(pose.p.into_iter().map(m3::v_t).collect()))]))
})];
