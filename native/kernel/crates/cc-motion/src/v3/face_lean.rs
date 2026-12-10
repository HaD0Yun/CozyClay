//! src/motion3/face-lean.js: a held object brought to the face leans by default. An aim key at the lips without lean or
//! roll (a cup tipped to the mouth) leans FACE_LEAN deg unless it gives lean or roll: its top (the rim) within FACE_NEAR
//! m of the mouth at its frame, on the pose without the keys, on a body at most SIP m tall (a cup, a can, a bottle); the
//! rim stays where aim put it (key_aim lean_pos). Ported as it is: a default for one kind of hold (rules 1, 2).
use crate::v3::compiler::math::{add, dist, norm, scale, V as V3};
use crate::v3::jsv::{to_number, vec_n};
use cc_doc::Value;

pub const FACE_LEAN: f64 = 45.0;
const FACE_NEAR: f64 = 0.25;
const SIP: f64 = 0.3;

/// Entry o of a body `top` m tall (0: a group) with FACE_LEAN on its aim keys (no lean, no roll) whose top is within
/// FACE_NEAR of the mouth at their frame; mouth_at(f) the mouth on the pose without the keys. o itself when none is,
/// or the body is no sip.
pub fn face_leaned(o: &Value, top: f64, mouth_at: &dyn Fn(f64) -> V3) -> Value {
	if !(top > 0.0 && top <= SIP) {
		return o.clone();
	}
	let mut any = false;
	let keys: Vec<Value> = o.get("keys").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|k| {
		let aim = k.get("aim");
		if !crate::v3::jsv::truthy(aim) || k.get("lean").is_some() || k.get("roll").is_some() {
			return k.clone();
		}
		let (Some(pos), Some(aim)) = (vec_n::<3>(k.get("pos")), vec_n::<3>(aim)) else { return k.clone() };
		if !(dist(add(pos, scale(norm(aim), top)), mouth_at(to_number(k.get("f")))) < FACE_NEAR) {
			return k.clone();
		}
		any = true;
		let mut out = k.clone();
		out.set("lean", Value::Num(FACE_LEAN));
		out.set("leaned", Value::Bool(true));
		out
	}).collect();
	if !any {
		return o.clone();
	}
	let mut out = o.clone();
	out.set("keys", Value::Arr(keys));
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn leans_a_sip() {
		let o = parse(r#"{"prop":"p","keys":[{"f":10,"pos":[0,1.5,0.1],"aim":[0,1,0]},{"f":20,"pos":[0,1.5,0.1],"aim":[0,1,0],"roll":0}]}"#).unwrap();
		let out = face_leaned(&o, 0.1, &|_| [0.0, 1.6, 0.12]);
		assert_eq!(out.to_json(), r#"{"prop":"p","keys":[{"f":10,"pos":[0,1.5,0.1],"aim":[0,1,0],"lean":45,"leaned":true},{"f":20,"pos":[0,1.5,0.1],"aim":[0,1,0],"roll":0}]}"#);
		assert_eq!(face_leaned(&o, 0.5, &|_| [0.0, 1.6, 0.12]), o);
	}
}
