//! Port of `src/motion3/poses.js` (60 lines). Named key poses for MotionBricks fills: a key { f, pose: "sit_floor",
//! at?: [x, z], face?: deg, set? } stands for the channels below, fitted to the rig (heights scale with its rest hips,
//! the ankle sits at its own height), turned by face and moved by at; set overrides single channels. The poses are the
//! JS's table as it is (per-pose data, rules 1 and 2: listed in the lane's handoff).
use super::edit_vals::{entries, get, has, nums, plain};
use crate::math::{cos, sin, to_fixed, PI};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_skeleton::Skeleton;

/// Y Bot rest hips and ankle height: the poses are written on it.
const Y_HIPS: f64 = 0.99792;
const Y_ANKLE: f64 = 0.10492;

/// A channel value: a number or a point.
#[derive(Clone, Debug, PartialEq)]
enum Ch {
	N(f64),
	P([f64; 3]),
}
use Ch::{N, P};

fn legs(x: f64, y: f64, z: f64, kx: f64, ky: f64, kz: f64) -> Vec<(&'static str, Ch)> {
	vec![("foot_l", P([x, y, z])), ("foot_r", P([-x, y, z])), ("knee_l", P([kx, ky, kz])), ("knee_r", P([-kx, ky, kz]))]
}
fn arms_down(bend: f64, swing: f64) -> Vec<(&'static str, Ch)> {
	vec![("armw_l", N(0.0)), ("armw_r", N(0.0)), ("abend_l", N(bend)), ("abend_r", N(bend)), ("aswing_l", N(swing)), ("aswing_r", N(swing))]
}
fn hands_at(x: f64, y: f64, z: f64) -> Vec<(&'static str, Ch)> {
	vec![("armw_l", N(1.0)), ("armw_r", N(1.0)), ("hand_l", P([x, y, z])), ("hand_r", P([-x, y, z]))]
}
/// `{ ...a, ...b }` of channel lists.
fn merge(parts: Vec<Vec<(&'static str, Ch)>>) -> Vec<(&'static str, Ch)> {
	let mut out: Vec<(&'static str, Ch)> = Vec::new();
	for part in parts {
		for (k, v) in part {
			match out.iter_mut().find(|(x, _)| *x == k) {
				Some(slot) => slot.1 = v,
				None => out.push((k, v)),
			}
		}
	}
	out
}
fn root(x: f64, y: f64, z: f64) -> Vec<(&'static str, Ch)> {
	vec![("root", P([x, y, z]))]
}
fn one(k: &'static str, v: f64) -> Vec<(&'static str, Ch)> {
	vec![(k, N(v))]
}

/// POSE_NAMES in the table's order.
pub const POSE_NAMES: [&str; 8] = ["stand", "ready", "crouch", "squat", "sit_floor", "kneel", "kneel_one", "lunge"];

/// `POSES[name]`: { says, set } in Y Bot units (metres, character space, +Z forward).
fn pose(name: &str) -> Option<(&'static str, Vec<(&'static str, Ch)>)> {
	Some(match name {
		"stand" => ("standing, arms down", merge(vec![root(0.0, 0.99, 0.0), legs(0.1, 0.105, 0.0, 0.1, 0.0, 1.0), arms_down(10.0, 0.0)])),
		"ready" => ("athletic stance, knees bent (before a run, a jump, a catch)", merge(vec![root(0.0, 0.9, -0.03), legs(0.14, 0.105, 0.02, 0.15, 0.1, 1.0), one("spine_pitch", 10.0), arms_down(35.0, 10.0)])),
		"crouch" => ("half squat, hips at knee height", merge(vec![root(0.0, 0.6, -0.1), legs(0.13, 0.105, 0.05, 0.08, 0.29, 0.96), one("spine_pitch", 20.0), arms_down(20.0, -25.0)])),
		"squat" => ("deep squat, heels down", merge(vec![root(0.0, 0.42, -0.12), legs(0.16, 0.105, 0.05, 0.25, 0.3, 0.92), one("spine_pitch", 30.0), arms_down(40.0, 20.0)])),
		"sit_floor" => ("sitting on the floor, legs out, hands on the floor behind", merge(vec![root(0.0, 0.16, -0.1), legs(0.19, 0.105, 0.6, 0.06, 0.29, 0.96), one("spine_pitch", 5.0), hands_at(0.3, 0.1, -0.28)])),
		"kneel" => ("kneeling on both knees, upright, knees on the floor", merge(vec![root(0.0, 0.5, 0.0), legs(0.12, 0.11, -0.42, 0.1, -0.6, 0.8), arms_down(15.0, 0.0)])),
		"kneel_one" => (
			"on the right knee (on the floor), left foot forward",
			merge(vec![root(0.0, 0.52, -0.05), vec![("foot_l", P([0.13, 0.105, 0.32])), ("foot_r", P([-0.13, 0.11, -0.42])), ("knee_l", P([0.1, 0.3, 1.0])), ("knee_r", P([-0.1, -0.6, 0.8]))], arms_down(20.0, 0.0)]),
		),
		"lunge" => (
			"lunge, left foot forward",
			merge(vec![root(0.0, 0.72, 0.0), vec![("foot_l", P([0.12, 0.105, 0.4])), ("foot_r", P([-0.12, 0.17, -0.45])), ("knee_l", P([0.1, 0.2, 1.0])), ("knee_r", P([-0.1, -0.2, 1.0]))], one("fpitch_r", 30.0), one("spine_pitch", 5.0), arms_down(20.0, 0.0)]),
		),
		_ => return None,
	})
}

/// `POSES[name].says`.
pub fn pose_says(name: &str) -> Option<&'static str> {
	pose(name).map(|p| p.0)
}

fn turn(p: [f64; 3], deg: f64) -> [f64; 3] {
	let a = deg * PI / 180.0;
	let (c, s) = (cos(a), sin(a));
	[p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c]
}

// every body channel a pose leaves out is its neutral value
const NEUTRAL: [&str; 12] = ["pitch", "roll", "spine_yaw", "spine_pitch", "spine_roll", "head_yaw", "head_pitch", "head_roll", "fyaw_l", "fyaw_r", "fpitch_l", "fpitch_r"];
// positions are world metres (turned by face, moved by at); knee and elbow poles are body-frame
const POINTS: [&str; 5] = ["root", "foot_l", "foot_r", "hand_l", "hand_r"];

/// `+n.toFixed(4)`.
fn fixed4(n: f64) -> f64 {
	to_fixed(n, 4).parse::<f64>().unwrap_or(f64::NAN)
}

/// `poseChannels(name, sk, { at, face })`: the channels of a named pose on this rig, turned by face (deg) and moved by
/// at [x, z]. Err: the refusal (`MOTION_SPEC_INVALID: pose "<name>" is not a pose (poses: ...)`).
pub fn pose_channels(name: &str, sk: Option<&Skeleton>, at: [f64; 2], face: f64) -> Result<Vec<(String, Value)>, String> {
	let Some((_, set)) = pose(name) else {
		return Err(format!("MOTION_SPEC_INVALID: pose \"{name}\" is not a pose (poses: {})", POSE_NAMES.join(", ")));
	};
	let rest_y = |bone: &str| sk.and_then(|sk| sk.idx(bone).and_then(|i| sk.rest_world_pos.get(i)).map(|p| p[1]));
	let hips = rest_y("Hips").unwrap_or(Y_HIPS);
	let ankle = rest_y("LeftFoot").unwrap_or(Y_ANKLE);
	let k = hips / Y_HIPS;
	let all = merge(vec![NEUTRAL.iter().map(|c| (*c, N(0.0))).collect(), set]);
	let mut out: Vec<(String, Value)> = Vec::new();
	for (ch, v) in all {
		let value = match v {
			P(v) if POINTS.contains(&ch) => {
				let y = if ch.starts_with("foot_") { ankle + (v[1] - 0.105) * k } else { v[1] * k };
				let p = turn([v[0] * k, y, v[2] * k], face);
				nums(&[fixed4(p[0] + at[0]), fixed4(p[1]), fixed4(p[2] + at[1])])
			}
			P(v) => nums(&v),
			N(n) => Value::Num(if ch == "yaw" { n + face } else { n }),
		};
		out.push((ch.to_string(), value));
	}
	if !out.iter().any(|(k, _)| k == "yaw") {
		out.push(("yaw".into(), Value::Num(face)));
	}
	Ok(out)
}

/// `expandPoses(spec, sk)`: a spec whose keys name poses, with each such key's channels written out (the pose's, then
/// key.set over them); others as sent. The spec itself (cloned) when no key names a pose.
pub fn expand_poses(spec: &Value, sk: Option<&Skeleton>) -> Result<Value, String> {
	let keys = match get(spec, "keys") {
		Value::Arr(k) => k,
		_ => return Ok(spec.clone()),
	};
	if !keys.iter().any(|k| matches!(get(k, "pose"), Value::Str(_))) {
		return Ok(spec.clone());
	}
	let mut out = Vec::with_capacity(keys.len());
	for k in keys {
		let Value::Str(pose_name) = get(k, "pose") else {
			out.push(k.clone());
			continue;
		};
		let at = match get(k, "at") {
			Value::Null => [0.0, 0.0],
			a => [super::edit_vals::at(a, 0).as_f64().unwrap_or(f64::NAN), super::edit_vals::at(a, 1).as_f64().unwrap_or(f64::NAN)],
		};
		let face = match get(k, "face") {
			Value::Null => 0.0,
			f => f.as_f64().unwrap_or(f64::NAN),
		};
		let set = get(k, "set");
		let mut rest: Vec<(String, Value)> = entries(k).iter().filter(|(n, _)| !["pose", "at", "face", "set"].contains(&n.as_str())).cloned().collect();
		// fyaw is a world heading: a key that turns the body with set.yaw turns the feet with it unless it keys them
		let mut channels = pose_channels(pose_name, sk, at, face)?;
		if let Some(yaw) = super::edit_vals::finite(get(set, "yaw")) {
			for side in ["l", "r"] {
				let key = format!("fyaw_{side}");
				if !has(set, &key) {
					put(&mut channels, &key, Value::Num(yaw));
				}
			}
		}
		if plain(set) {
			for (ch, v) in entries(set) {
				put(&mut channels, ch, v.clone());
			}
		}
		rest.push(("set".into(), Value::Obj(channels)));
		out.push(Value::Obj(rest));
	}
	let mut spec = spec.clone();
	spec.set("keys", Value::Arr(out));
	Ok(spec)
}

fn put(list: &mut Vec<(String, Value)>, key: &str, v: Value) {
	match list.iter_mut().find(|(k, _)| k == key) {
		Some(slot) => slot.1 = v,
		None => list.push((key.to_string(), v)),
	}
}

/// `POSE_NAMES` with what each says, for a help text.
pub fn pose_list() -> Vec<(&'static str, &'static str)> {
	POSE_NAMES.iter().map(|n| (*n, pose_says(n).unwrap_or(""))).collect()
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn stand_on_the_y_bot_turned_and_moved() {
		let ch = pose_channels("stand", None, [1.0, 2.0], 90.0).unwrap();
		let get = |k: &str| ch.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap();
		// root [0, 0.99, 0] turned 90 deg is [0, 0.99, 0], moved by at
		assert_eq!(get("root"), nums(&[1.0, 0.99, 2.0]));
		// foot_l [0.1, 0.105, 0] turned: [0, ankle, -0.1]
		assert_eq!(get("foot_l"), nums(&[1.0, 0.1049, 1.9]));
		assert_eq!(get("knee_l"), nums(&[0.1, 0.0, 1.0]));
		assert_eq!(get("yaw"), Value::Num(90.0));
		assert_eq!(get("pitch"), Value::Num(0.0));
		assert_eq!(ch[0].0, "pitch");
		assert!(pose_channels("dab", None, [0.0, 0.0], 0.0).unwrap_err().starts_with("MOTION_SPEC_INVALID: pose \"dab\" is not a pose (poses: stand, ready"));
	}

	#[test]
	fn expand_writes_the_channels_out() {
		let spec = parse(r#"{"keys":[{"f":0,"pose":"squat","set":{"yaw":30,"spine_pitch":10}},{"f":5,"set":{"yaw":0}}]}"#).unwrap();
		let out = expand_poses(&spec, None).unwrap();
		let k0 = super::super::edit_vals::at(get(&out, "keys"), 0);
		assert!(get(k0, "pose").is_null());
		let set = get(k0, "set");
		assert_eq!(get(set, "fyaw_l"), &Value::Num(30.0));
		assert_eq!(get(set, "spine_pitch"), &Value::Num(10.0));
		assert_eq!(get(set, "yaw"), &Value::Num(30.0));
		assert_eq!(super::super::edit_vals::at(get(&out, "keys"), 1), &parse(r#"{"f":5,"set":{"yaw":0}}"#).unwrap());
		let none = parse(r#"{"keys":[{"f":0}]}"#).unwrap();
		assert_eq!(expand_poses(&none, None).unwrap(), none);
	}
}
