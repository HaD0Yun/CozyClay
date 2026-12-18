//! src/lowvis/studio/take.js (57 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_take
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): TRACK_RIG, MIDDLE_BIND.
#![allow(clippy::all)]
use super::scene::jsx::*;
use cc_motion::math::{q_conj, q_mul, sin, cos};
use cc_motion::rig::{rig, JOINT_COUNT};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use std::sync::OnceLock;

pub const TRACK_RIG: &str = "x-bot-tpose";

/// One bone of the X Bot skeleton (native/kernel/crates/cc-motion/rigs/x-bot-tpose.json, as cc_body reads it).
pub struct XBone {
	pub name: String,
	pub parent: i32,
	pub local: [f64; 4],
	pub world: [f64; 4],
	/// Its rig17 joint, or -1.
	pub joint: i32,
	/// A finger joint: (the holds bit of its hand, its bind turn curled).
	pub curl: Option<(u32, [f64; 4])>,
}
const CURL: [(&str, [f64; 3]); 5] = [("Index", [75.0, 90.0, 60.0]), ("Middle", [75.0, 90.0, 60.0]), ("Ring", [75.0, 90.0, 60.0]), ("Pinky", [75.0, 90.0, 60.0]), ("Thumb", [0.0, 30.0, 30.0])];
fn axis_angle(ax: [f64; 3], deg: f64) -> [f64; 4] {
	let h = deg * std::f64::consts::PI / 360.0;
	let sn = sin(h);
	[ax[0] * sn, ax[1] * sn, ax[2] * sn, cos(h)]
}
fn rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
	let u = q_mul(q_mul(q, [v[0], v[1], v[2], 0.0]), q_conj(q));
	[u[0], u[1], u[2]]
}
/// The X Bot's bones in rig order.
pub fn xbot() -> &'static [XBone] {
	static BONES: OnceLock<Vec<XBone>> = OnceLock::new();
	BONES.get_or_init(|| {
		let t = cc_body::tables().expect("body data");
		let r = rig();
		t.bones
			.iter()
			.map(|bone| {
				let curl = (|| {
					let name = bone.name.as_str();
					let (side, rest) = if let Some(x) = name.strip_prefix("LeftHand") { ("Left", x) } else if let Some(x) = name.strip_prefix("RightHand") { ("Right", x) } else { return None };
					let digit = rest.chars().last()?;
					let finger = &rest[..rest.len() - 1];
					let k = match digit { '1' => 0, '2' => 1, '3' => 2, _ => return None };
					let (_, angles) = CURL.iter().find(|(f, _)| *f == finger)?;
					let deg = angles[k] * if side == "Left" { -1.0 } else { 1.0 };
					let axis = rotate(q_conj(bone.world_quat), [0.0, 0.0, 1.0]);
					Some((if side == "Left" { 1 } else { 2 }, q_mul(bone.local_quat, axis_angle(axis, deg))))
				})();
				XBone { name: bone.name.clone(), parent: bone.parent.map(|p| p as i32).unwrap_or(-1), local: bone.local_quat, world: bone.world_quat, joint: r.index(&bone.name).map(|j| j as i32).unwrap_or(-1), curl }
			})
			.collect()
	})
}

/// `clipTrack(clip, index)`: the raw track (Float32 rot and hips) of clip character `index`.
pub fn clip_track(clip: &JsVal, index: &JsVal) -> Res<JsVal> {
	let i = index.num().unwrap_or(0.0) as usize;
	let character = clip.get("characters").get(&i.to_string());
	let frames = or_n(clip.get("frameCount"), 0.0) as usize;
	let bones = xbot();
	let nb = bones.len();
	let sc = or_n(character.get("scale"), 1.0);
	let (pos, quat) = (fl(character.get("pos")), fl(character.get("quat")));
	let holds = fl(character.get("holds"));
	let holds_at = |f: usize| -> u32 { holds.get(f).filter(|v| v.is_finite()).map(|v| *v as i64 as u32).unwrap_or(0) };
	let mut rot = vec![0.0f64; frames * nb * 4];
	let mut hips = vec![0.0f64; frames * 3];
	let mut world = vec![[0.0; 4]; nb];
	for f in 0..frames {
		for bi in 0..nb {
			let bone = &bones[bi];
			let j = bone.joint;
			world[bi] = if j >= 0 {
				let at = (f * JOINT_COUNT + j as usize) * 4;
				q_mul([quat[at], quat[at + 1], quat[at + 2], quat[at + 3]], bone.world)
			} else if bone.parent < 0 {
				bone.world
			} else {
				q_mul(world[bone.parent as usize], bone.local)
			};
			let curl = match bone.curl {
				Some((bit, local)) if holds_at(f) & bit != 0 => Some(local),
				_ => None,
			};
			if let Some(c) = curl {
				world[bi] = q_mul(world[bone.parent as usize], c);
			}
			let local = if bone.parent < 0 { world[bi] } else if j >= 0 { q_mul(q_conj(world[bone.parent as usize]), world[bi]) } else { curl.unwrap_or(bone.local) };
			let nn = { let h = hypot(&local); if h == 0.0 || h.is_nan() { 1.0 } else { h } };
			for k in 0..4 {
				rot[(f * nb + bi) * 4 + k] = (local[k] / nn) as f32 as f64;
			}
		}
		for k in 0..3 {
			hips[f * 3 + k] = (pos[f * JOINT_COUNT * 3 + k] / sc) as f32 as f64;
		}
	}
	let mut ob = Ob::new()
		.with("schema", s("cozyclay.take.v3"))
		.with("fps", n(or_n(clip.get("fps"), 24.0)))
		.with("frameCount", n(frames as f64))
		.with("rig", s(TRACK_RIG))
		.with("bones", a(bones.iter().map(|x| s(x.name.clone())).collect()))
		.with("rot", JsVal::Typed("f32".into(), rot))
		.with("hips", JsVal::Typed("f32".into(), hips))
		.with("objects", o(vec![]));
	if sc != 1.0 {
		ob.set("scale", n(sc));
	}
	Ok(ob.done())
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("clipTrack", |call: &mut Call| {
		let clip: JsVal = call.arg(0);
		let index: JsVal = call.arg(1);
		let result_ = clip_track(&clip, &index);
		call.done(result_)
	})]
}
