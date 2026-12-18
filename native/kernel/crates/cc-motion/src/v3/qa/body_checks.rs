//! qa/body-checks.js: BODY on the fitted skin (body.js): an upper arm, forearm or hand going into any other part of the
//! body (torso, hips, head, legs, the other arm) more than L.skin. Each limb probes as spheres on its bone; the body
//! answers from its signed distance grids. The parts are named as the capsules were (geometry.js CAPSULES); a spec's
//! checks.allow { part, object: <part>, depth } lets a declared contact touch deeper.
use super::host::*;
use crate::math as jm;

/// REGIONS: the QA part of a bone name, the first that matches.
fn region(name: &str) -> Option<&'static str> {
	let spine = matches!(name, "Spine" | "Spine1");
	let checks: [(bool, &str); 12] = [
		(name == "Hips", "hips"),
		(spine, "torso_lo"),
		(name == "Spine2", "torso_hi"),
		(name == "Neck", "neck"),
		(name.starts_with("Head"), "head"),
		(name.ends_with("Shoulder"), "shoulder"),
		(name.ends_with("UpLeg"), "thigh"),
		(name.ends_with("Leg"), "shin"),
		(name.contains("Foot") || name.contains("Toe"), "foot"),
		(name.ends_with("ForeArm"), "farm"),
		(name.ends_with("Arm"), "uarm"),
		(name.ends_with("Hand"), "hand"),
	];
	checks.iter().find(|(hit, _)| *hit).map(|(_, r)| *r)
}

/// The QA part name of bone b ("thigh_l", "torso_hi", ...).
pub fn region_of(sk: &Skeleton, b: usize) -> String {
	let name = sk.names.get(b).map(String::as_str).unwrap_or("");
	let side = if name.starts_with("Left") {
		"_l"
	} else if name.starts_with("Right") {
		"_r"
	} else {
		""
	};
	match region(name) {
		Some(r) => format!("{r}{side}"),
		None => name.to_string(),
	}
}

pub const ARM_BONES: [&str; 6] = ["LeftArm", "RightArm", "LeftForeArm", "RightForeArm", "LeftHand", "RightHand"];

/// L.skin (m); push(kind, msg, frame, value, limit); allowed(part, into): a declared depth or None.
pub fn body_checks(sk: &Skeleton, out: &dyn Out, skin: f64, push: &mut Push, allowed: &dyn Fn(&str, &str) -> Option<f64>) {
	if sk.body.is_none() {
		return;
	}
	let limbs: Vec<usize> = ARM_BONES.iter().map(|n| sk.ix(n)).collect();
	for (f, fr) in out.frames().iter().enumerate() {
		for &b in &limbs {
			let hit = out.limb_depth(&fr.s, b);
			let Some(into_b) = hit.into else { continue };
			let part = region_of(sk, b);
			let into = region_of(sk, into_b);
			let lim = jm::max(allowed(&part, &into).unwrap_or(0.0), skin);
			if hit.depth > lim {
				push("BODY", format!("{part} into {into}"), f as i64, hit.depth, lim);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn regions() {
		let names = ["Hips", "Spine1", "Spine2", "HeadTop_End", "LeftShoulder", "RightUpLeg", "LeftLeg", "RightToeBase", "LeftForeArm", "RightArm", "LeftHand", "LeftHandIndex1", "Neck"];
		let sk = Skeleton { names: names.iter().map(|s| s.to_string()).collect(), ..Default::default() };
		let got: Vec<String> = (0..names.len()).map(|b| region_of(&sk, b)).collect();
		assert_eq!(got, ["hips", "torso_lo", "torso_hi", "head", "shoulder_l", "thigh_r", "shin_l", "foot_r", "farm_l", "uarm_r", "hand_l", "LeftHandIndex1", "neck"]);
	}
}
