//! Port of `src/motion3/bricks/soma.js` (45 lines at 7ce50923), lane pose-take: the MotionBricks model's 30-joint
//! SOMA skeleton and how it sits against the X Bot (motion3 rig). SOMA model space is Y up and faces +X with +Z on the
//! right; CozyClay faces +Z with +X on the left, so a SOMA point (x, y, z) is (-z, y, x) here. Both directions also
//! scale the body (SOMA hips stand 1.0128 m, the X Bot's 1.03 m) and lift it so a planted ankle stands where the X
//! Bot's does. (This is the data of one rig pair the fill hand-over is made for: rule 1, ported as it is.)
//!
//! `m3` holds motion3/compiler/math.js's vector and 3x3 helpers the bricks use (row-major matrices acting on column
//! vectors), typed, with the JS engine's `Math.hypot`.
use crate::trace::{self, Call, Res, TVal};

/// motion3/compiler/math.js, typed: vectors [x, y, z], row-major 3x3 matrices.
pub mod m3 {
	use cc_doc::math;
	pub type V = [f64; 3];
	pub type M = [[f64; 3]; 3];

	/// `Math.hypot` as the JS engine computes it (scaled by the largest term, compensated sum).
	pub fn hypot(values: &[f64]) -> f64 {
		let mut max = 0.0f64;
		let mut nan = false;
		for v in values {
			let a = v.abs();
			if a.is_nan() {
				nan = true;
			} else if a > max {
				max = a;
			}
		}
		if max == f64::INFINITY {
			return f64::INFINITY;
		}
		if nan {
			return f64::NAN;
		}
		if max == 0.0 {
			return 0.0;
		}
		let (mut sum, mut comp) = (0.0f64, 0.0f64);
		for v in values {
			let n = v.abs() / max;
			let summand = n * n - comp;
			let pre = sum + summand;
			comp = (pre - sum) - summand;
			sum = pre;
		}
		math::sqrt(sum) * max
	}
	pub fn add(a: V, b: V) -> V {
		[a[0] + b[0], a[1] + b[1], a[2] + b[2]]
	}
	pub fn sub(a: V, b: V) -> V {
		[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
	}
	pub fn scale(a: V, s: f64) -> V {
		[a[0] * s, a[1] * s, a[2] * s]
	}
	pub fn dot(a: V, b: V) -> f64 {
		a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
	}
	pub fn cross(a: V, b: V) -> V {
		[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
	}
	pub fn len(a: V) -> f64 {
		hypot(&a)
	}
	pub fn norm(a: V) -> V {
		let l = len(a);
		if l > 1e-12 {
			[a[0] / l, a[1] / l, a[2] / l]
		} else {
			[0.0; 3]
		}
	}
	pub fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
		hi.min(lo.max(x))
	}
	fn rad(d: f64) -> f64 {
		d * math::PI / 180.0
	}
	pub fn mul(a: &M, b: &M) -> M {
		let mut c = [[0.0; 3]; 3];
		for i in 0..3 {
			for j in 0..3 {
				c[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
			}
		}
		c
	}
	pub fn apply(r: &M, v: V) -> V {
		[r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2], r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2], r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2]]
	}
	pub fn t(r: &M) -> M {
		[[r[0][0], r[1][0], r[2][0]], [r[0][1], r[1][1], r[2][1]], [r[0][2], r[1][2], r[2][2]]]
	}
	pub fn cols(a: V, b: V, c: V) -> M {
		[[a[0], b[0], c[0]], [a[1], b[1], c[1]], [a[2], b[2], c[2]]]
	}
	pub fn ry(d: f64) -> M {
		let t = rad(d);
		let (c, s) = (math::cos(t), math::sin(t));
		[[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
	}
	/// Rotation by `d` degrees about the normalised axis `ax` (Rodrigues).
	pub fn axis_rot(ax: V, d: f64) -> M {
		let [x, y, z] = norm(ax);
		let t = rad(d);
		let (c, s) = (math::cos(t), math::sin(t));
		let k = 1.0 - c;
		[[c + x * x * k, x * y * k - z * s, x * z * k + y * s], [y * x * k + z * s, c + y * y * k, y * z * k - x * s], [z * x * k - y * s, z * y * k + x * s, c + z * z * k]]
	}
	pub fn mat_from_quat([x, y, z, w]: [f64; 4]) -> M {
		[
			[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
			[2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
			[2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
		]
	}

	// ---- trace conversions ----
	use crate::trace::TVal;
	pub fn v_of(v: &TVal) -> V {
		[v.at(0).num(), v.at(1).num(), v.at(2).num()]
	}
	pub fn m_of(v: &TVal) -> M {
		[v_of(v.at(0)), v_of(v.at(1)), v_of(v.at(2))]
	}
	pub fn v_t(v: V) -> TVal {
		TVal::Arr(v.iter().map(|x| TVal::Num(*x)).collect())
	}
	pub fn m_t(m: &M) -> TVal {
		TVal::Arr(m.iter().map(|r| v_t(*r)).collect())
	}
}

use m3::{apply, mul, t, M, V};

pub const SOMA_JOINTS: [&str; 30] = [
	"Hips", "Spine1", "Spine2", "Chest", "Neck1", "Neck2", "Head", "Jaw", "LeftEye", "RightEye", "LeftShoulder", "LeftArm", "LeftForeArm", "LeftHand", "LeftHandThumbEnd", "LeftHandMiddleEnd", "RightShoulder", "RightArm", "RightForeArm", "RightHand", "RightHandThumbEnd", "RightHandMiddleEnd", "LeftLeg",
	"LeftShin", "LeftFoot", "LeftToeBase", "RightLeg", "RightShin", "RightFoot", "RightToeBase",
];
/// `SID[name]`: a SOMA joint's index.
pub fn sid(name: &str) -> usize {
	SOMA_JOINTS.iter().position(|n| *n == name).expect("a SOMA joint")
}
/// Nearest model joint above each joint (the thumb and middle tips ride the hand).
pub const SOMA_PARENT: [i32; 30] = [-1, 0, 1, 2, 3, 4, 5, 6, 6, 6, 3, 10, 11, 12, 13, 13, 3, 16, 17, 18, 19, 19, 0, 22, 23, 24, 0, 26, 27, 28];
/// Each joint's offset from its parent in the parent's frame (m, SOMA rig; the finger tips with the fingers at rest).
pub const SOMA_OFFSET: [V; 30] = [
	[0.0, 0.0, 0.0],
	[0.05004, -0.00037, -0.00014],
	[0.07125, 0.0, 0.0],
	[0.07594, 0.0, 0.0],
	[0.26313, -0.0046, -0.00182],
	[0.08046, 0.0, 0.0],
	[0.06433, 0.0, 0.0],
	[0.00109, 0.03129, 0.00003],
	[0.04452, 0.08166, 0.03206],
	[0.04437, 0.08136, -0.03222],
	[0.23219, 0.05196, 0.01622],
	[0.15902, 0.0, 0.0],
	[0.28739, 0.0, 0.0],
	[0.27094, 0.0, 0.0],
	[0.11841, 0.03503, 0.04782],
	[0.16599, 0.00293, 0.05824],
	[0.23162, 0.05296, -0.0138],
	[-0.16027, 0.0, 0.0],
	[-0.28737, 0.0, 0.0],
	[-0.27134, 0.0, 0.0],
	[-0.11938, -0.04084, -0.04284],
	[-0.1733, -0.00382, -0.04847],
	[-0.08443, 0.02568, 0.10043],
	[0.43229, 0.0, 0.0],
	[0.42299, 0.0, 0.0],
	[0.14166, 0.0, 0.0],
	[-0.08304, 0.02593, -0.10047],
	[-0.4337, 0.0, 0.0],
	[-0.42261, 0.0, 0.0],
	[-0.14222, 0.0, 0.0],
];
/// The X Bot bone whose rotation each SOMA joint follows (soma-calib.js holds the constant frame offset between the two).
pub const XBOT_BONE: [&str; 30] = [
	"Hips", "Spine", "Spine1", "Spine2", "Neck", "Neck", "Head", "Head", "Head", "Head", "LeftShoulder", "LeftArm", "LeftForeArm", "LeftHand", "LeftHand", "LeftHand", "RightShoulder", "RightArm", "RightForeArm", "RightHand", "RightHand", "RightHand", "LeftUpLeg", "LeftLeg", "LeftFoot", "LeftToeBase",
	"RightUpLeg", "RightLeg", "RightFoot", "RightToeBase",
];

const AXES: M = [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
const BODY_SCALE: f64 = 1.03 / 1.01282;
/// Ankle lift (m): SOMA's planted ankle stands about 0.0645 m, the X Bot's 0.087 m.
const LIFT: f64 = 0.0214;

/// `toCozyPoint(p)`: SOMA point -> CozyClay point (scaled, lifted).
pub fn to_cozy_point(p: V) -> V {
	let q = apply(&AXES, p);
	[q[0] * BODY_SCALE, q[1] * BODY_SCALE + LIFT, q[2] * BODY_SCALE]
}
/// `toSomaPoint(q)`.
pub fn to_soma_point(q: V) -> V {
	apply(&t(&AXES), [q[0] / BODY_SCALE, (q[1] - LIFT) / BODY_SCALE, q[2] / BODY_SCALE])
}
/// `toSomaRot(R)`: a joint's world frame in CozyClay space (columns = its local axes) -> the same frame in SOMA space.
pub fn to_soma_rot(r: &M) -> M {
	mul(&t(&AXES), r)
}

/// `somaFK(root, R)`: forward kinematics on the SOMA rig: root position + 30 world rotations -> 30 world positions.
pub fn soma_fk(root: V, r: &[M]) -> Vec<V> {
	let mut p = vec![root];
	for j in 1..SOMA_JOINTS.len() {
		let parent = SOMA_PARENT[j] as usize;
		let o = apply(&r[parent], SOMA_OFFSET[j]);
		p.push([p[parent][0] + o[0], p[parent][1] + o[1], p[parent][2] + o[2]]);
	}
	p
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("somaFK", |c: &mut Call| -> Res<TVal> {
		let r: Vec<M> = super::motion3_take_edit::js::arr(c.arg(1)).iter().map(m3::m_of).collect();
		Ok(TVal::Arr(soma_fk(m3::v_of(c.arg(0)), &r).into_iter().map(m3::v_t).collect()))
	}),
	("toCozyPoint", |c: &mut Call| -> Res<TVal> { Ok(m3::v_t(to_cozy_point(m3::v_of(c.arg(0))))) }),
	("toSomaPoint", |c: &mut Call| -> Res<TVal> { Ok(m3::v_t(to_soma_point(m3::v_of(c.arg(0))))) }),
	("toSomaRot", |c: &mut Call| -> Res<TVal> { Ok(m3::m_t(&to_soma_rot(&m3::m_of(c.arg(0))))) }),
];
