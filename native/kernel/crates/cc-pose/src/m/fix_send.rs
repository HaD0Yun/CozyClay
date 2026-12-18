//! Port of the engine part of `src/fix-send.js` (Send fixes, lane pose-app): how far each bone a fix island moved
//! turned from the take, in degrees, by bone name (`deltasOf`, `degrees`, `boneName`). The chip's words and the
//! composer stay in the page.
//!
//! The JS read the bones of a track from the page's three.js rig (`resolveIkRig`: the chain bones of a limb, the FK
//! joint's bone, a finger's joint bone). The page holds no three.js rig now, so the bones are the ones `resolveIkRig`
//! looks for by name: CHAINS and FK_TRACKS of motion/ik.js and the finger bones of motion/fingers.js (Mixamo
//! spelling, rules 1 and 2, as the JS has them).
use super::domains_motion_motion_intent_codec::try_decode_motion_keys;
use super::motion_ik::{chain_names, FK_TRACKS, IK_TRACKS};
use crate::trace::{Res, TVal};
use cc_view::camera::three_math::acos;

const FINGER_NAMES: [&str; 5] = ["Thumb", "Index", "Middle", "Ring", "Pinky"];

/// The bones `resolveIkRig` gives a track, root -> effector: a limb's chain (`chains.get(track).bones`), else the FK
/// joint's bone (`fkJoints.get(track).bone`; a finger joint "leftIndex2" is mixamorigLeftHandIndex2). None for a
/// track that has no bone (the placement track, a name the rig does not have).
pub fn track_bones(track: &str) -> Option<Vec<String>> {
	if let Some((_, _, kind, side, _)) = IK_TRACKS.iter().find(|t| t.0 == track) {
		return Some(chain_names(kind, side).to_vec());
	}
	if let Some((_, _, bone, ..)) = FK_TRACKS.iter().find(|t| t.0 == track) {
		return Some(vec![bone.to_string()]);
	}
	for side in ["Left", "Right"] {
		for name in FINGER_NAMES {
			for joint in 1..=3 {
				if track == format!("{}{name}{joint}", side.to_lowercase()) {
					return Some(vec![format!("mixamorig{side}Hand{name}{joint}")]);
				}
			}
		}
	}
	None
}

/// `boneName(bone)`: the name without its "mixamorig" or "mixamorig:" prefix.
pub fn bone_name(name: &str) -> &str {
	let rest = name.strip_prefix("mixamorig").unwrap_or(name);
	if rest.len() == name.len() {
		return name;
	}
	rest.strip_prefix(':').unwrap_or(rest)
}

/// `degrees(base, q)`: the angle between two unit quaternions, in degrees, to one decimal.
pub fn degrees(base: [f64; 4], q: [f64; 4]) -> f64 {
	let dot = base[0] * q[0] + base[1] * q[1] + base[2] * q[2] + base[3] * q[3];
	let deg = (2.0 * acos(dot.abs().min(1.0)) * 180.0) / cc_doc::math::PI;
	js_round(deg * 10.0) / 10.0
}

/// JS `Math.round` (ties toward +Infinity).
fn js_round(x: f64) -> f64 {
	let r = x.floor();
	if x - r >= 0.5 {
		r + 1.0
	} else {
		r
	}
}

fn quat(v: &TVal) -> Option<[f64; 4]> {
	match v {
		TVal::Quat(a) | TVal::V4(a) => Some(*a),
		_ => None,
	}
}

/// `deltasOf(entry, resolved)` over one decoded frame (track -> key): for each fix key with `q` and `baseQ`, each
/// bone's turn, by bone name (a later track's bone of the same name takes the value, in its first place).
pub fn deltas_of(entry: &TVal) -> Vec<(String, f64)> {
	let mut out: Vec<(String, f64)> = Vec::new();
	let TVal::Map(tracks) = entry else { return out };
	for (track, key) in tracks {
		if !key.get("fix").truthy() || !key.get("q").truthy() || !key.get("baseQ").truthy() {
			continue;
		}
		let Some(bones) = track_bones(track.str()) else { continue };
		let (TVal::Arr(qs), TVal::Arr(base)) = (key.get("q"), key.get("baseQ")) else { continue };
		for (i, q) in qs.iter().enumerate() {
			let (Some(q), Some(b), Some(bone)) = (quat(q), base.get(i).and_then(quat), bones.get(i)) else { continue };
			let name = bone_name(bone).to_string();
			let deg = degrees(b, q);
			match out.iter_mut().find(|(n, _)| *n == name) {
				Some(e) => e.1 = deg,
				None => out.push((name, deg)),
			}
		}
	}
	out
}

/// `deltasOf(decodeMotionKeys(rows).get(frame) ?? new Map(), resolved)`.
pub fn fix_deltas(rows: &TVal, frame: f64) -> Res<Vec<(String, f64)>> {
	let keys = try_decode_motion_keys(rows)?;
	let TVal::Map(frames) = &keys else { return Ok(Vec::new()) };
	Ok(frames.iter().find(|(f, _)| matches!(f, TVal::Num(x) if *x == frame)).map(|(_, entry)| deltas_of(entry)).unwrap_or_default())
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::m::domains_motion::js;

	fn rows(text: &str) -> TVal {
		js::from_json(&cc_doc::json::parse(text).unwrap())
	}

	#[test]
	fn bones_of_tracks() {
		assert_eq!(track_bones("leftHand").unwrap(), vec!["mixamorigLeftArm", "mixamorigLeftForeArm", "mixamorigLeftHand"]);
		assert_eq!(track_bones("rightFoot").unwrap(), vec!["mixamorigRightUpLeg", "mixamorigRightLeg", "mixamorigRightFoot"]);
		assert_eq!(track_bones("chest").unwrap(), vec!["mixamorigSpine1"]);
		assert_eq!(track_bones("leftIndex2").unwrap(), vec!["mixamorigLeftHandIndex2"]);
		assert!(track_bones("placement").is_none());
		assert_eq!(bone_name("mixamorigLeftArm"), "LeftArm");
		assert_eq!(bone_name("mixamorig:Hips"), "Hips");
		assert_eq!(bone_name("Hips"), "Hips");
	}

	// Expected values: fix-send.js degrees() run in Node over the same quaternions.
	#[test]
	fn degrees_as_the_js() {
		let h = std::f64::consts::FRAC_1_SQRT_2;
		assert_eq!(degrees([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0]), 0.0);
		assert_eq!(degrees([0.0, 0.0, 0.0, 1.0], [h, 0.0, 0.0, h]), 90.0);
		assert_eq!(degrees([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, -1.0]), 0.0);
		// 2 acos(0.99) = 16.218... degrees
		assert_eq!(degrees([0.0, 0.0, 0.0, 1.0], [0.0, (1.0f64 - 0.99 * 0.99).sqrt(), 0.0, 0.99]), 16.2);
	}

	#[test]
	fn deltas_of_a_fix_frame() {
		let h = std::f64::consts::FRAC_1_SQRT_2;
		let text = format!(
			r#"[{{"frame":10,"tracks":{{
				"leftHand":{{"q":[{{"x":0,"y":0,"z":0,"w":1}},{{"x":{h},"y":0,"z":0,"w":{h}}},{{"x":0,"y":0,"z":0,"w":1}}],
					"baseQ":[{{"x":0,"y":0,"z":0,"w":1}},{{"x":0,"y":0,"z":0,"w":1}},{{"x":0,"y":0,"z":0,"w":1}}],"fix":{{"id":"a","kf":true}}}},
				"head":{{"q":[{{"x":0,"y":{h},"z":0,"w":{h}}}],"baseQ":[{{"x":0,"y":0,"z":0,"w":1}}]}},
				"chest":{{"q":[{{"x":0,"y":{h},"z":0,"w":{h}}}],"baseQ":[{{"x":0,"y":0,"z":0,"w":1}}],"fix":{{"id":"a"}}}}}}}}]"#
		);
		let out = fix_deltas(&rows(&text), 10.0).unwrap();
		// head has no fix: left out
		assert_eq!(out, vec![("LeftArm".to_string(), 0.0), ("LeftForeArm".to_string(), 90.0), ("LeftHand".to_string(), 0.0), ("Spine1".to_string(), 90.0)]);
		assert!(fix_deltas(&rows(&text), 11.0).unwrap().is_empty());
		assert!(fix_deltas(&TVal::Str("x".into()), 10.0).is_err());
	}
}
