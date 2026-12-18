//! Port of `src/motion/ik-key-json.js` (45 lines at 7ce50923), lane pose-rig: one IK track key in the JSON form
//! character.setIkKey takes (quaternions as {x,y,z,w}, positions as {x,y,z}) and back. Optional fields are written
//! only when the key has them, so a key without a stored `blend` stays one without it.
//!
//! No recorded run reached it (the auto-key drag end with Fix mode off); checked by unit tests written from the JS.
use crate::trace::{self, TVal};
use crate::types::*;
use cc_doc::json::Value;
use cc_view::scene::three_object as t;

fn quat_json(q: &Q) -> Value {
	Value::obj(vec![("x", Value::Num(q[0])), ("y", Value::Num(q[1])), ("z", Value::Num(q[2])), ("w", Value::Num(q[3]))])
}
fn vec_json(p: &V3) -> Value {
	Value::obj(vec![("x", Value::Num(p[0])), ("y", Value::Num(p[1])), ("z", Value::Num(p[2]))])
}

/// ikTrackKeyJson: one key as JSON, the fields in the JS's order. A physics fix's tag (`fix`) is not written: the JS
/// writes none.
pub fn ik_track_key_json(key: &TrackKey) -> Value {
	let mut out: Vec<(String, Value)> = Vec::new();
	if let Some(q) = &key.q {
		out.push(("q".into(), Value::Arr(q.iter().map(quat_json).collect())));
	}
	if let Some(p) = &key.p {
		out.push(("p".into(), vec_json(p)));
	}
	if let Some(q) = &key.base_q {
		out.push(("baseQ".into(), Value::Arr(q.iter().map(quat_json).collect())));
	}
	if let Some(p) = &key.base_pos {
		out.push(("basePos".into(), vec_json(p)));
	}
	if let Some(c) = &key.chain_p {
		out.push(("chainP".into(), Value::Arr(c.iter().map(vec_json).collect())));
	}
	if key.keep_translations {
		out.push(("keepTranslations".into(), Value::Bool(true)));
	}
	if let Some((start, end)) = key.correction_range {
		out.push(("correctionRange".into(), Value::obj(vec![("start", Value::Num(start)), ("end", Value::Num(end))])));
	}
	if let Some(b) = key.blend {
		out.push(("blend".into(), Value::Num(b)));
	}
	if let Some(p) = &key.pin {
		out.push(("pin".into(), Value::Str(p.clone())));
	}
	Value::Obj(out)
}

/// `ikKeyJson(entry)`: a baked key entry (track -> key, in order) as character.setIkKey's `tracks`.
pub fn ik_key_json_typed(entry: &[(String, TrackKey)]) -> Value {
	let mut out: Vec<(String, Value)> = Vec::new();
	for (track, key) in entry {
		// Object.fromEntries: a repeated track keeps its first place and takes the last value
		match out.iter_mut().find(|(k, _)| k == track) {
			Some(e) => e.1 = ik_track_key_json(key),
			None => out.push((track.clone(), ik_track_key_json(key))),
		}
	}
	Value::Obj(out)
}

fn num(v: Option<&Value>) -> f64 {
	v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn quat_of(q: &Value) -> Q {
	t::q_normalize([num(q.get("x")), num(q.get("y")), num(q.get("z")), num(q.get("w"))])
}
fn vec_of(p: &Value) -> V3 {
	[num(p.get("x")), num(p.get("y")), num(p.get("z"))]
}
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		_ => true,
	}
}

/// `ikTrackKeyFromJson(key)`: the IK state's key for one track of character.setIkKey's `tracks` (quaternions
/// normalised as three.js does).
pub fn ik_track_key_from_value(key: &Value) -> TrackKey {
	let quats = |k: &str| key.get(k).and_then(Value::as_arr).map(|a| a.iter().map(quat_of).collect::<Vec<_>>());
	TrackKey {
		q: quats("q"),
		p: truthy(key.get("p")).then(|| vec_of(key.get("p").unwrap())),
		base_q: if truthy(key.get("baseQ")) { quats("baseQ") } else { None },
		base_pos: truthy(key.get("basePos")).then(|| vec_of(key.get("basePos").unwrap())),
		chain_p: if truthy(key.get("chainP")) { key.get("chainP").and_then(Value::as_arr).map(|a| a.iter().map(vec_of).collect()) } else { None },
		keep_translations: truthy(key.get("keepTranslations")),
		correction_range: truthy(key.get("correctionRange")).then(|| {
			let c = key.get("correctionRange").unwrap();
			(num(c.get("start")), num(c.get("end")))
		}),
		blend: key.get("blend").filter(|v| !v.is_null()).map(|v| v.as_f64().unwrap_or(f64::NAN)),
		pin: key.get("pin").filter(|v| !v.is_null()).map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_json())),
		fix: None,
	}
}

// ---- JS values (the stubs' signatures) ----

fn track_key_of_tval(v: &TVal) -> TrackKey {
	let quats = |k: &str| match v.get(k) {
		TVal::Arr(a) => Some(a.iter().map(trace::quat).collect()),
		_ => None,
	};
	let vec3 = |k: &str| match v.get(k) {
		TVal::V3(a) => Some(*a),
		_ => None,
	};
	TrackKey {
		q: quats("q"),
		p: vec3("p"),
		base_q: quats("baseQ"),
		base_pos: vec3("basePos"),
		chain_p: match v.get("chainP") {
			TVal::Arr(a) => Some(a.iter().map(trace::v3).collect()),
			_ => None,
		},
		keep_translations: v.get("keepTranslations").truthy(),
		correction_range: v.get("correctionRange").truthy().then(|| (v.get("correctionRange").get("start").num(), v.get("correctionRange").get("end").num())),
		blend: (!v.get("blend").is_nullish()).then(|| v.get("blend").num()),
		pin: (!v.get("pin").is_nullish()).then(|| v.get("pin").str().to_string()),
		fix: None,
	}
}

fn tval_of_json(v: &Value) -> TVal {
	super::motion3_compiler_skeleton::tval_of_json(v)
}

fn json_of_tval(v: &TVal) -> Value {
	match v {
		TVal::Bool(b) => Value::Bool(*b),
		TVal::Num(n) => Value::Num(*n),
		TVal::Str(s) => Value::Str(s.clone()),
		TVal::Arr(a) => Value::Arr(a.iter().map(json_of_tval).collect()),
		TVal::Obj(f) => Value::Obj(f.iter().filter(|(_, x)| !matches!(x, TVal::Undef)).map(|(k, x)| (k.clone(), json_of_tval(x))).collect()),
		_ => Value::Null,
	}
}

/// `ikKeyJson` (motion/ik-key-json.js): a Map of track -> key (three.js quaternions and vectors) as JSON.
pub fn ik_key_json(entry: &TVal) -> TVal {
	let list: Vec<(String, TrackKey)> = match entry {
		TVal::Map(e) => e.iter().map(|(k, v)| (k.str().to_string(), track_key_of_tval(v))).collect(),
		_ => Vec::new(),
	};
	tval_of_json(&ik_key_json_typed(&list))
}

/// `ikTrackKeyFromJson` (motion/ik-key-json.js).
pub fn ik_track_key_from_json(key: &TVal) -> TVal {
	let k = ik_track_key_from_value(&json_of_tval(key));
	let quats = |q: &Vec<Q>| TVal::Arr(q.iter().map(|x| TVal::Quat(*x)).collect());
	let mut out = vec![("q".to_string(), k.q.as_ref().map(quats).unwrap_or(TVal::Null)), ("p".to_string(), k.p.map(TVal::V3).unwrap_or(TVal::Null))];
	if let Some(q) = &k.base_q {
		out.push(("baseQ".into(), quats(q)));
	}
	if let Some(p) = k.base_pos {
		out.push(("basePos".into(), TVal::V3(p)));
	}
	if let Some(c) = &k.chain_p {
		out.push(("chainP".into(), TVal::Arr(c.iter().map(|p| TVal::V3(*p)).collect())));
	}
	if k.keep_translations {
		out.push(("keepTranslations".into(), TVal::Bool(true)));
	}
	if let Some((s, e)) = k.correction_range {
		out.push(("correctionRange".into(), TVal::Obj(vec![("start".into(), TVal::Num(s)), ("end".into(), TVal::Num(e))])));
	}
	if let Some(b) = k.blend {
		out.push(("blend".into(), TVal::Num(b)));
	}
	if let Some(p) = k.pin {
		out.push(("pin".into(), TVal::Str(p)));
	}
	TVal::Obj(out)
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs). No recorded run reached this module;
/// the generated corpus does.
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("ikKeyJson", |c: &mut trace::Call| -> trace::Res<TVal> { Ok(ik_key_json(c.arg(0))) }),
	("ikTrackKeyFromJson", |c: &mut trace::Call| -> trace::Res<TVal> { Ok(ik_track_key_from_json(c.arg(0))) }),
];

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json;

	/// From the JS: optional fields only when present, in the JS's order; back from JSON with the quaternions
	/// normalised and q and p always present (null when absent).
	#[test]
	fn round_trip_as_the_js() {
		let key = TrackKey { q: Some(vec![[0.0, 0.0, 0.0, 2.0]]), p: Some([1.0, 2.0, 3.0]), correction_range: Some((4.0, 9.0)), blend: Some(0.5), pin: Some("pin-1".into()), ..TrackKey::default() };
		let j = ik_key_json_typed(&[("leftHand".into(), key.clone()), ("hips".into(), TrackKey { p: Some([0.0, 1.0, 0.0]), keep_translations: true, ..TrackKey::default() })]);
		assert_eq!(j.to_json(), r#"{"leftHand":{"q":[{"x":0,"y":0,"z":0,"w":2}],"p":{"x":1,"y":2,"z":3},"correctionRange":{"start":4,"end":9},"blend":0.5,"pin":"pin-1"},"hips":{"p":{"x":0,"y":1,"z":0},"keepTranslations":true}}"#);
		let back = ik_track_key_from_value(j.get("leftHand").unwrap());
		assert_eq!(back.q, Some(vec![[0.0, 0.0, 0.0, 1.0]]));
		assert_eq!(back.p, Some([1.0, 2.0, 3.0]));
		assert_eq!((back.correction_range, back.blend, back.pin.as_deref()), (Some((4.0, 9.0)), Some(0.5), Some("pin-1")));
		let bare = ik_track_key_from_json(&tval_of_json(&json::parse(r#"{"blend":null}"#).unwrap()));
		assert_eq!(bare, TVal::Obj(vec![("q".into(), TVal::Null), ("p".into(), TVal::Null)]));
		// a blend of 0 is kept (blend != null)
		assert_eq!(ik_track_key_json(&TrackKey { blend: Some(0.0), ..TrackKey::default() }).to_json(), r#"{"blend":0}"#);
	}
}
