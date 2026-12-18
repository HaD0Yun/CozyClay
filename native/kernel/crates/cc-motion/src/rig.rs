//! rig17.js: the 17-joint figure, read from src/lowvis/rig17.json (the file rig17.js reads) with rig17.js's own
//! arithmetic, so every constant is the JS's double. Metres, Y up, the figure at rest at the origin facing +Z.
use std::sync::OnceLock;

use crate::math::{q_mul, q_rotate, Q, V3, Q_IDENTITY};

pub const RIG17_JSON: &str = include_str!("../../../../../src/lowvis/rig17.json");
pub const JOINT_COUNT: usize = 17;

/// INDEX: joint indices in clip order.
pub mod j {
	pub const HIPS: usize = 0;
	pub const SPINE: usize = 1;
	pub const SPINE2: usize = 2;
	pub const NECK: usize = 3;
	pub const HEAD: usize = 4;
	pub const LEFT_ARM: usize = 5;
	pub const LEFT_FORE_ARM: usize = 6;
	pub const LEFT_HAND: usize = 7;
	pub const RIGHT_ARM: usize = 8;
	pub const RIGHT_FORE_ARM: usize = 9;
	pub const RIGHT_HAND: usize = 10;
	pub const LEFT_UP_LEG: usize = 11;
	pub const LEFT_LEG: usize = 12;
	pub const LEFT_FOOT: usize = 13;
	pub const RIGHT_UP_LEG: usize = 14;
	pub const RIGHT_LEG: usize = 15;
	pub const RIGHT_FOOT: usize = 16;
}

pub struct Rig {
	/// JOINTS: names in clip order.
	pub joints: Vec<String>,
	/// PARENT: -1 for Hips.
	pub parent: [i32; JOINT_COUNT],
	/// REST: rest world position of every joint (m) = worldPos * 0.01.
	pub rest: [V3; JOINT_COUNT],
	/// OFFSET: rest offset from the parent (the Hips entry is its rest position).
	pub offset: [V3; JOINT_COUNT],
	/// TIPS: head top, fingertips, toe tips (m), by name: Head, LeftHand, RightHand, LeftFoot, RightFoot.
	pub tips: Vec<(String, V3)>,
	/// ANKLE_HEIGHT = REST[LeftFoot][1].
	pub ankle_height: f64,
}

impl Rig {
	/// INDEX[name].
	pub fn index(&self, name: &str) -> Option<usize> {
		self.joints.iter().position(|n| n == name)
	}
	pub fn tip(&self, name: &str) -> V3 {
		self.tips.iter().find(|(n, _)| n == name).map(|(_, p)| *p).unwrap_or([f64::NAN; 3])
	}
}

/// The rig (read once).
pub fn rig() -> &'static Rig {
	static RIG: OnceLock<Rig> = OnceLock::new();
	RIG.get_or_init(|| {
		let v = cc_doc::json::parse(RIG17_JSON).expect("rig17.json parses");
		const CM: f64 = 0.01;
		let bones = v.get("bones").and_then(|b| b.as_arr()).expect("rig17.json bones");
		let mut joints = Vec::new();
		let mut parent = [0i32; JOINT_COUNT];
		let mut rest = [[0.0; 3]; JOINT_COUNT];
		for (i, b) in bones.iter().enumerate() {
			joints.push(b.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string());
			parent[i] = b.get("parent").and_then(|p| p.as_f64()).unwrap_or(-1.0) as i32;
			let w = b.get("worldPos").and_then(|p| p.as_arr()).expect("worldPos");
			for k in 0..3 {
				rest[i][k] = w[k].as_f64().unwrap_or(f64::NAN) * CM;
			}
		}
		let mut offset = [[0.0; 3]; JOINT_COUNT];
		for j in 0..JOINT_COUNT {
			offset[j] = if parent[j] < 0 { rest[j] } else { let p = rest[parent[j] as usize]; [rest[j][0] - p[0], rest[j][1] - p[1], rest[j][2] - p[2]] };
		}
		let tips = v.get("tips").and_then(|t| t.as_obj()).unwrap_or(&[]).iter().map(|(k, p)| {
			let a = p.as_arr().unwrap_or(&[]);
			(k.clone(), [0, 1, 2].map(|i| a.get(i).and_then(|x| x.as_f64()).unwrap_or(f64::NAN) * CM))
		}).collect();
		let ankle_height = rest[j::LEFT_FOOT][1];
		Rig { joints, parent, rest, offset, tips, ankle_height }
	})
}

/// A pose in the clip convention: world positions and world rotations from rest of the 17 joints.
#[derive(Clone, Debug, PartialEq)]
pub struct Fk {
	pub pos: [V3; JOINT_COUNT],
	pub quat: [Q; JOINT_COUNT],
}

/// fk(hips, local): forward kinematics from local turns (identity = rest) and the Hips world position.
pub fn fk(hips: V3, local: &[Option<Q>]) -> Fk {
	let r = rig();
	let mut pos = [[0.0; 3]; JOINT_COUNT];
	let mut quat = [Q_IDENTITY; JOINT_COUNT];
	for jn in 0..JOINT_COUNT {
		let p = r.parent[jn];
		let q = local.get(jn).copied().flatten().unwrap_or(Q_IDENTITY);
		if p < 0 {
			quat[jn] = q;
			pos[jn] = hips;
			continue;
		}
		let p = p as usize;
		quat[jn] = q_mul(quat[p], q);
		let o = q_rotate(quat[p], r.offset[jn]);
		pos[jn] = [pos[p][0] + o[0], pos[p][1] + o[1], pos[p][2] + o[2]];
	}
	Fk { pos, quat }
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn rig_reads_as_rig17_js() {
		let r = rig();
		assert_eq!(r.joints.len(), JOINT_COUNT);
		assert_eq!(r.index("RightFoot"), Some(j::RIGHT_FOOT));
		assert_eq!(r.joints[j::LEFT_FORE_ARM], "LeftForeArm");
		// the doubles node gives for rig17.js ANKLE_HEIGHT, REST[6], OFFSET[6] and TIPS.Head
		assert_eq!(r.ankle_height.to_bits(), 0.08729483932050527f64.to_bits());
		assert_eq!(r.rest[6], [0.4300434557545168, 1.4406126546354232, -0.05548455563844584]);
		assert_eq!(r.offset[6], [0.2784152165414878, -4.64927807586335e-7, 2.293350020096674e-7]);
		assert_eq!(r.tip("Head"), [2.98931534294587e-7, 1.8196684091859001, 0.05981578858112073]);
	}
}
