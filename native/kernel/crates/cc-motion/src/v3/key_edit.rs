//! src/motion3/key-edit.js. motion.keyObject (C14): one key of an object the take moves, upserted into (or removed
//! from) a copy of the take's spec. The caller compiles and installs the copy.
//!   carry  objects.<id>.keys[{ f, pos, rot }] or [{ f, pos, aim, roll? }] (C16): the world pose of its base (a group:
//!          its root), only while it is in hand (grab..release); kept sorted by f; the last one removed drops `keys`
//!   hinge  spec.keys[{ f, set: { <channel>: degrees } }]: `angle`, or the turn of `rot` (the drawn world rotation)
//!          about the hinge axis from the scene pose; a key at f is reused
//! An object a skill moves (exitCar's door hinge) is keyed the same way: a hinge through its channel, a carry by
//! copying the skill's entry into spec.objects with the keys (the spec's own entry wins). Frames are the spec's
//! (absolute). Errors carry the MOTION_SPEC_INVALID: prefix (INVALID_ARGUMENT).
use super::carried::{is_carried, is_follow, moves_record};
use super::edit_vals::{arr, entries, get, has, m3_of, num_text, text, truthy};
use super::jsv::{order, to_number};
use super::scene::groups_of;
use crate::math as jm;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{mat_from_quat, mul, norm, quat_from_mat, t, V};

fn bad<T>(msg: String) -> Result<T, String> {
	Err(format!("MOTION_SPEC_INVALID: {msg}"))
}
fn round(v: f64, d: f64) -> f64 {
	jm::round(v * d) / d
}
fn frames_of(list: &[Value]) -> String {
	if list.is_empty() {
		"none".to_string()
	} else {
		list.iter().map(|f| format!("f{}", text(f))).collect::<Vec<_>>().join(", ")
	}
}
fn nums(v: &Value) -> Vec<f64> {
	arr(v).iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()
}
fn num_list(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}
fn is_arr(v: &Value) -> bool {
	matches!(v, Value::Arr(_))
}

/// `moverOf(spec, scene, id)`: the spec.objects key that moves scene body `id` (itself or its nearest group; a switch
/// moves nothing), or None.
fn mover_of(objects: &Value, scene: &Value, id: &str) -> Option<String> {
	let ancestors = arr(get(get(get(scene, "objects"), id), "ancestors"));
	std::iter::once(id.to_string()).chain(ancestors.iter().map(text)).find(|k| moves_record(get(objects, k)))
}

/// `hingeAngle(rot, rest, axis)`: degrees the world rotation `rot` turns about `axis` from the rest rotation (the
/// twist, -180..180).
pub fn hinge_angle(rot: [f64; 4], rest_r: &[[f64; 3]; 3], axis: V) -> f64 {
	let q = quat_from_mat(&mul(&mat_from_quat(rot), &t(rest_r)));
	let a = norm(axis);
	let sg = if q[3] < 0.0 { -1.0 } else { 1.0 };
	let deg = 2.0 * jm::atan2(sg * (q[0] * a[0] + q[1] * a[1] + q[2] * a[2]), sg * q[3]) * 180.0 / std::f64::consts::PI;
	round(if deg > 180.0 { deg - 360.0 } else { deg }, 100.0)
}

/// keyObject's args: { objectId, frame, pos?, rot?, aim?, roll?, angle?, remove? }, as sent.
fn carry_key(spec: &mut Value, id: &str, o: &Value, args: &Value, frame: f64) -> Result<Value, String> {
	let remove = truthy(get(args, "remove"));
	let lo = match get(o, "grab") {
		Value::Null => Value::Num(0.0),
		v => v.clone(),
	};
	let hi = match get(o, "release") {
		Value::Null => Value::Num(to_number(spec.get("frames")) - 1.0),
		v => v.clone(),
	};
	let all = arr(get(o, "keys")).to_vec();
	let mut keys: Vec<Value> = all.iter().filter(|k| get(k, "f").as_f64() != Some(frame)).cloned().collect();
	if frame < to_number(Some(&lo)) || frame > to_number(Some(&hi)) {
		return bad(format!(
			"\"{id}\" is in hand only f{}..f{} (grab..release); at f{} the take does not hold it, so drag it as a scene object, or change objects.{id}.grab/release first",
			text(&lo),
			text(&hi),
			num_text(frame)
		));
	}
	if remove {
		if keys.len() == all.len() {
			let fs: Vec<Value> = all.iter().map(|k| get(k, "f").clone()).collect();
			return bad(format!("\"{id}\" has no key at f{}; its keys: {}", num_text(frame), frames_of(&fs)));
		}
	} else {
		let (pos, rot, aim, roll) = (get(args, "pos"), get(args, "rot"), get(args, "aim"), get(args, "roll"));
		if !is_arr(pos) || is_arr(rot) == is_arr(aim) {
			return bad(format!("keying \"{id}\" (carried) needs pos [x, y, z] and rot [x, y, z, w] or aim [x, y, z] (+ roll), one of the two: the world pose of its base (a group: its root)"));
		}
		let mut key = vec![("f", Value::Num(frame)), ("pos", num_list(&nums(pos).into_iter().map(|v| round(v, 1e4)).collect::<Vec<_>>()))];
		if is_arr(rot) {
			key.push(("rot", num_list(&nums(rot).into_iter().map(|v| round(v, 1e5)).collect::<Vec<_>>())));
		} else {
			key.push(("aim", num_list(&nums(aim).into_iter().map(|v| round(v, 1e5)).collect::<Vec<_>>())));
			if let Some(r) = roll.as_f64().filter(|r| r.is_finite() && *r != 0.0) {
				key.push(("roll", Value::Num(round(r, 100.0))));
			}
		}
		keys.push(Value::obj(key));
	}
	let mut rest = o.clone();
	rest.remove("keys");
	if !keys.is_empty() {
		keys.sort_by(|a, b| order(to_number(a.get("f")) - to_number(b.get("f"))));
		rest.set("keys", Value::Arr(keys.clone()));
	}
	if let Some(objects) = spec.get_mut("objects") {
		objects.set(id, rest);
	}
	let mut out = vec![("kind", Value::str("carry")), ("f", Value::Num(frame))];
	if remove {
		out.push(("removed", Value::Bool(true)));
	}
	out.push(("keys", Value::Arr(keys.iter().map(|k| get(k, "f").clone()).collect())));
	Ok(Value::obj(out))
}

fn hinge_key(spec: &mut Value, scene: &Value, id: &str, o: &Value, args: &Value, frame: f64) -> Result<Value, String> {
	let ch = text(get(o, "channel"));
	let keys = arr(get(spec, "keys")).to_vec();
	let has_ch = |k: &Value| truthy(get(k, "set")) && has(get(k, "set"), &ch);
	let i = keys.iter().position(|k| get(k, "f").as_f64() == Some(frame) && !truthy(get(k, "src")) && has_ch(k));
	if truthy(get(args, "remove")) {
		let Some(i) = i else {
			let fs: Vec<Value> = keys.iter().filter(|k| has_ch(k)).map(|k| get(k, "f").clone()).collect();
			return bad(format!("\"{id}\" (hinge, channel \"{ch}\") has no key at f{}; {ch} is keyed at {}", num_text(frame), frames_of(&fs)));
		};
		let mut set = get(&keys[i], "set").clone();
		set.remove(&ch);
		let next: Vec<Value> = if !entries(&set).is_empty() {
			keys.iter()
				.enumerate()
				.map(|(j, k)| {
					if j != i {
						return k.clone();
					}
					let mut k2 = k.clone();
					k2.set("set", set.clone());
					if truthy(get(k, "step")) {
						k2.set("step", Value::Arr(arr(get(k, "step")).iter().filter(|c| c.as_str() != Some(ch.as_str())).cloned().collect()));
					}
					k2
				})
				.collect()
		} else {
			keys.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, k)| k.clone()).collect()
		};
		spec.set("keys", Value::Arr(next));
		return Ok(Value::obj(vec![("kind", Value::str("hinge")), ("channel", Value::str(ch)), ("f", Value::Num(frame)), ("removed", Value::Bool(true))]));
	}
	let rest = match get(get(scene, "objects"), id) {
		Value::Null => get(&groups_of(scene), id).clone(),
		r => r.clone(),
	};
	let value = match get(args, "angle").as_f64().filter(|a| a.is_finite()) {
		Some(a) => round(a, 100.0),
		None => {
			let rot = get(args, "rot");
			if is_arr(rot) && truthy(&rest) {
				let q = nums(rot);
				let q = [0, 1, 2, 3].map(|k| q.get(k).copied().unwrap_or(f64::NAN));
				let axis = match get(o, "axis") {
					Value::Null => [0.0, 1.0, 0.0],
					a => {
						let a = nums(a);
						[0, 1, 2].map(|k| a.get(k).copied().unwrap_or(f64::NAN))
					}
				};
				hinge_angle(q, &m3_of(get(&rest, "R")).unwrap_or([[f64::NAN; 3]; 3]), axis)
			} else {
				return bad(format!("keying \"{id}\" (a hinge on channel \"{ch}\") needs angle (degrees) or rot [x, y, z, w] (its drawn world rotation; the turn about the hinge axis is kept)"));
			}
		}
	};
	let at = keys.iter().position(|k| get(k, "f").as_f64() == Some(frame) && !truthy(get(k, "src")));
	let next: Vec<Value> = match at {
		None => {
			let mut n = keys.clone();
			n.push(Value::obj(vec![("f", Value::Num(frame)), ("set", Value::obj(vec![(ch.as_str(), Value::Num(value))]))]));
			n
		}
		Some(at) => keys
			.iter()
			.enumerate()
			.map(|(j, k)| {
				if j != at {
					return k.clone();
				}
				let mut set = match get(k, "set") {
					s @ Value::Obj(_) => s.clone(),
					_ => Value::Obj(Vec::new()),
				};
				set.set(&ch, Value::Num(value));
				let mut k2 = k.clone();
				k2.set("set", set);
				k2
			})
			.collect(),
	};
	spec.set("keys", Value::Arr(next));
	Ok(Value::obj(vec![("kind", Value::str("hinge")), ("channel", Value::str(ch)), ("f", Value::Num(frame)), ("angle", Value::Num(value))]))
}

/// `keyObject(spec, scene, { objectId, frame, pos?, rot?, aim?, roll?, angle?, remove? }, skillObjects?)` -> (spec,
/// keyed): a copy of the spec with the key written, and what was written ({ objectId, kind, f, ... }). skill_objects
/// are the spec.objects entries its skills add (skills/index.rs expand_use); Null for none.
pub fn key_object(stored: &Value, scene: &Value, args: &Value, skill_objects: &Value) -> Result<(Value, Value), String> {
	let mut spec = stored.clone();
	let id_v = get(args, "objectId");
	let id = text(id_v);
	let frame_v = get(args, "frame");
	let own = get(get(&spec, "objects"), &id);
	let skill = get(skill_objects, &id);
	let o = if moves_record(own) {
		own.clone()
	} else if moves_record(skill) {
		skill.clone()
	} else {
		let mut all: Vec<(String, Value)> = entries(skill_objects).to_vec();
		for (k, v) in entries(get(&spec, "objects")) {
			match all.iter_mut().find(|(n, _)| n == k) {
				Some(slot) => slot.1 = v.clone(),
				None => all.push((k.clone(), v.clone())),
			}
		}
		let names: Vec<&str> = all.iter().map(|(k, _)| k.as_str()).collect();
		let objects = Value::Obj(all.clone());
		return match mover_of(&objects, scene, &id) {
			Some(mover) => bad(format!("\"{id}\" moves with \"{mover}\" (spec.objects.{mover}); key \"{mover}\" with its root pose")),
			None => bad(format!(
				"\"{id}\" is not in this take's spec.objects ({}): the take neither carries nor hinges it, so drag it as a scene object",
				if names.is_empty() { "none".to_string() } else { names.join(", ") }
			)),
		};
	};
	let frames = to_number(spec.get("frames"));
	let frame = frame_v.as_f64().unwrap_or(f64::NAN);
	let integer = frame.is_finite() && frame == frame.trunc();
	if !(integer && frame >= 0.0 && frame < frames) {
		let shown = if args.get("frame").is_none() { "undefined".to_string() } else { text(frame_v) };
		return bad(format!("frame {shown} is outside the take (0..{})", num_text(frames - 1.0)));
	}
	if is_follow(&o) {
		return bad(format!("\"{id}\" follows {} (spec.objects.{id}); it has no keys: change its follow, offset or aim", text(get(&o, "follow"))));
	}
	if is_carried(&o) {
		let mut objects = match spec.get("objects") {
			Some(v @ Value::Obj(_)) => v.clone(),
			_ => Value::Obj(Vec::new()),
		};
		objects.set(&id, o.clone());
		spec.set("objects", objects);
	}
	let keyed = if is_carried(&o) { carry_key(&mut spec, &id, &o, args, frame)? } else { hinge_key(&mut spec, scene, &id, &o, args, frame)? };
	let mut fields = vec![("objectId".to_string(), id_v.clone())];
	fields.extend(entries(&keyed).iter().cloned());
	Ok((spec, Value::Obj(fields)))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn v(s: &str) -> Value {
		parse(s).unwrap()
	}

	#[test]
	fn a_carry_key_is_upserted_sorted_and_removed() {
		let spec = v(r#"{"frames":100,"objects":{"cup":{"prop":"cup","grab":10,"release":80,"keys":[{"f":50,"pos":[0,0,0],"rot":[0,0,0,1]}]}}}"#);
		let (s, keyed) = key_object(&spec, &Value::Null, &v(r#"{"objectId":"cup","frame":20,"pos":[0.123456,1,2],"rot":[0,0,0,1]}"#), &Value::Null).unwrap();
		assert_eq!(keyed.to_json(), r#"{"objectId":"cup","kind":"carry","f":20,"keys":[20,50]}"#);
		assert_eq!(s.path(&["objects", "cup"]).unwrap().to_json(), r#"{"prop":"cup","grab":10,"release":80,"keys":[{"f":20,"pos":[0.1235,1,2],"rot":[0,0,0,1]},{"f":50,"pos":[0,0,0],"rot":[0,0,0,1]}]}"#);
		let (s, keyed) = key_object(&spec, &Value::Null, &v(r#"{"objectId":"cup","frame":50,"remove":true}"#), &Value::Null).unwrap();
		assert_eq!(keyed.to_json(), r#"{"objectId":"cup","kind":"carry","f":50,"removed":true,"keys":[]}"#);
		assert_eq!(s.path(&["objects", "cup"]).unwrap().to_json(), r#"{"prop":"cup","grab":10,"release":80}"#);
		let e = key_object(&spec, &Value::Null, &v(r#"{"objectId":"cup","frame":5,"pos":[0,0,0],"rot":[0,0,0,1]}"#), &Value::Null).unwrap_err();
		assert_eq!(e, "MOTION_SPEC_INVALID: \"cup\" is in hand only f10..f80 (grab..release); at f5 the take does not hold it, so drag it as a scene object, or change objects.cup.grab/release first");
		let e = key_object(&spec, &Value::Null, &v(r#"{"objectId":"cup","frame":20,"pos":[0,0,0]}"#), &Value::Null).unwrap_err();
		assert!(e.starts_with("MOTION_SPEC_INVALID: keying \"cup\" (carried) needs pos"));
		let e = key_object(&spec, &Value::Null, &v(r#"{"objectId":"cup","frame":30,"remove":true}"#), &Value::Null).unwrap_err();
		assert_eq!(e, "MOTION_SPEC_INVALID: \"cup\" has no key at f30; its keys: f50");
		let (_, keyed) = key_object(&spec, &Value::Null, &v(r#"{"objectId":"cup","frame":20,"pos":[0,0,0],"aim":[0,1,0],"roll":12.345}"#), &Value::Null).unwrap();
		assert_eq!(keyed.to_json(), r#"{"objectId":"cup","kind":"carry","f":20,"keys":[20,50]}"#);
	}

	#[test]
	fn a_hinge_key_reads_the_angle_or_the_turn() {
		let spec = v(r#"{"frames":60,"keys":[{"f":0,"set":{"door":0,"yaw":0},"step":["door"]}],"objects":{"door":{"pivot":[0,0,0],"channel":"door"}}}"#);
		let scene = v(r#"{"objects":{"door":{"pos":[0,0,0],"R":[[1,0,0],[0,1,0],[0,0,1]]}}}"#);
		let (s, keyed) = key_object(&spec, &scene, &v(r#"{"objectId":"door","frame":30,"angle":45.678}"#), &Value::Null).unwrap();
		assert_eq!(keyed.to_json(), r#"{"objectId":"door","kind":"hinge","channel":"door","f":30,"angle":45.68}"#);
		assert_eq!(s.get("keys").unwrap().to_json(), r#"[{"f":0,"set":{"door":0,"yaw":0},"step":["door"]},{"f":30,"set":{"door":45.68}}]"#);
		// 90 degrees about +Y: q = [0, sin 45, 0, cos 45]
		let h = std::f64::consts::FRAC_1_SQRT_2;
		let args = Value::obj(vec![("objectId", Value::str("door")), ("frame", Value::Num(0.0)), ("rot", num_list(&[0.0, h, 0.0, h]))]);
		let (s, keyed) = key_object(&spec, &scene, &args, &Value::Null).unwrap();
		assert_eq!(get(&keyed, "angle"), &Value::Num(90.0));
		assert_eq!(s.get("keys").unwrap().to_json(), r#"[{"f":0,"set":{"door":90,"yaw":0},"step":["door"]}]"#);
		let (s, keyed) = key_object(&spec, &scene, &v(r#"{"objectId":"door","frame":0,"remove":true}"#), &Value::Null).unwrap();
		assert_eq!(keyed.to_json(), r#"{"objectId":"door","kind":"hinge","channel":"door","f":0,"removed":true}"#);
		assert_eq!(s.get("keys").unwrap().to_json(), r#"[{"f":0,"set":{"yaw":0},"step":[]}]"#);
		let e = key_object(&spec, &scene, &v(r#"{"objectId":"door","frame":10,"remove":true}"#), &Value::Null).unwrap_err();
		assert_eq!(e, "MOTION_SPEC_INVALID: \"door\" (hinge, channel \"door\") has no key at f10; door is keyed at f0");
	}

	#[test]
	fn refusals_name_the_mover_or_the_list() {
		let spec = v(r#"{"frames":10,"objects":{"g":{"prop":"g"},"s":{"visible":"v"},"f":{"follow":"g"}}}"#);
		let scene = v(r#"{"objects":{"part":{"ancestors":["g"]}}}"#);
		let e = key_object(&spec, &scene, &v(r#"{"objectId":"part","frame":1}"#), &Value::Null).unwrap_err();
		assert_eq!(e, "MOTION_SPEC_INVALID: \"part\" moves with \"g\" (spec.objects.g); key \"g\" with its root pose");
		let e = key_object(&spec, &scene, &v(r#"{"objectId":"s","frame":1}"#), &v(r#"{"d":{"channel":"d"}}"#)).unwrap_err();
		assert_eq!(e, "MOTION_SPEC_INVALID: \"s\" is not in this take's spec.objects (d, g, s, f): the take neither carries nor hinges it, so drag it as a scene object");
		let e = key_object(&spec, &scene, &v(r#"{"objectId":"g","frame":10}"#), &Value::Null).unwrap_err();
		assert_eq!(e, "MOTION_SPEC_INVALID: frame 10 is outside the take (0..9)");
		let e = key_object(&spec, &scene, &v(r#"{"objectId":"f","frame":1}"#), &Value::Null).unwrap_err();
		assert_eq!(e, "MOTION_SPEC_INVALID: \"f\" follows g (spec.objects.f); it has no keys: change its follow, offset or aim");
		// a skill's carry is copied into the spec with its key
		let (s, _) = key_object(&v(r#"{"frames":10}"#), &scene, &v(r#"{"objectId":"bag","frame":1,"pos":[0,0,0],"rot":[0,0,0,1]}"#), &v(r#"{"bag":{"prop":"bag"}}"#)).unwrap();
		assert_eq!(s.to_json(), r#"{"frames":10,"objects":{"bag":{"prop":"bag","keys":[{"f":1,"pos":[0,0,0],"rot":[0,0,0,1]}]}}}"#);
	}
}
