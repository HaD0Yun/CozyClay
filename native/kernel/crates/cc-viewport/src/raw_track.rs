//! The raw track of the page (cozyclay.raw-track.v1: a world-frame take v3 as JSON, its numbers as little-endian Float32
//! bytes in base64): the ports of `src/motion-v4/track/codec.js` (100 lines) and of the run of the editor action
//! `motion.v4.install` (`src/motion-v4/editor/install-action.js`, 46 lines). The page's glue is
//! `src/kernel/raw-track.js`; the action's declaration and its registry stay in `src/commands/motion-v4-install.js`.
//!
//! - `motion.rawTrack.encode` { raw }: codec.js encodeRawTrack (cc-told records/codec.rs): raw is a RawTrack with its
//!   arrays as number lists.
//! - `motion.rawTrack.decode` { encoded, model }: codec.js decodeRawTrack on the skeleton of `model` (cc-motion
//!   v3/bound/raw_out.rs): the RawTrack with its arrays as number lists; a track that does not fit the rig is the error
//!   `RAW_TRACK_INVALID: <reason>`.
//! - `motion.v4.install` { raw, model, name, placement, bodyScale, lookBody, scale, label?, lowvis? }: install-action.js
//!   run(): the checks, the decode, the spec and the take placed at the character's placement (literal.js placedTake,
//!   motion.rs). raw is the encoded track as the action got it; name is the character's display name, bodyScale its
//!   body scale (figure.js bodyScale(character)), lookBody the body of its model at scale 1 (bodyScale({ model })),
//!   scale its own scale (`character.scale ?? 1`). Answers `{ take }` (the take with `frames`, its arrays as number
//!   lists) or `{ refused: { code, message } }`.
use cc_doc::json::Value;
use cc_motion::v3::bound::raw_out::{decode_raw_track, RawTrack};
use cc_pose::m::motion3_rigs_index::skeleton_for_typed;
use cc_told::studio::scene::jsx::ns;

pub const METHODS: [&str; 3] = ["motion.rawTrack.encode", "motion.rawTrack.decode", "motion.v4.install"];

const SPEC_SCHEMA: &str = "cozyclay.motion-spec.v1";
const NULL: Value = Value::Null;

/// One request of this file, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	match method {
		"motion.rawTrack.encode" => Ok(encode(params.get("raw").unwrap_or(&NULL))),
		"motion.rawTrack.decode" => {
			let model = params.get("model").and_then(Value::as_str).unwrap_or("");
			let sk = skeleton_for_typed(model).ok_or_else(|| format!("{model} is not a rig a raw track can drive"))?;
			Ok(decoded_value(&decode_raw_track(params.get("encoded").unwrap_or(&NULL), &sk)?))
		}
		"motion.v4.install" => install(params),
		_ => Err(format!("unknown method {method}")),
	}
}

/// codec.js `encodeRawTrack(raw)`: cc-told's port over the JSON value.
pub fn encode(raw: &Value) -> Value {
	let js = cc_motion::js::from_json(raw, &|_, _, _| Vec::new());
	cc_motion::js::to_json(&cc_told::records::codec::encode_raw_track(&js))
}

fn nums<T: Copy + Into<f64>>(v: &[T]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num((*x).into())).collect())
}

/// decodeRawTrack's answer as JSON, in the JS's key order: `{ schema, fps, frameCount, rig, bones, rot, hips, objects,
/// placement, spec, scale? }`.
pub fn decoded_value(raw: &RawTrack) -> Value {
	let objects = raw
		.objects
		.iter()
		.map(|(id, t)| {
			let mut o: Vec<(&str, Value)> = Vec::new();
			if let (Some(pos), Some(quat)) = (&t.pos, &t.quat) {
				o.push(("pos", nums(pos)));
				o.push(("quat", nums(quat)));
			}
			if let Some(vis) = &t.vis {
				o.push(("vis", nums(vis)));
			}
			(id.clone(), Value::obj(o))
		})
		.collect();
	let mut fields = vec![
		("schema", Value::str("cozyclay.take.v3")),
		("fps", Value::Num(24.0)),
		("frameCount", Value::Num(raw.frame_count as f64)),
		("rig", Value::str(raw.rig.clone())),
		("bones", Value::Arr(raw.bones.iter().map(|b| Value::str(b.clone())).collect())),
		("rot", nums(&raw.rot)),
		("hips", nums(&raw.hips)),
		("objects", Value::Obj(objects)),
		("placement", Value::obj(vec![("position", nums(&[0.0, 0.0, 0.0])), ("yaw", Value::Num(0.0))])),
		("spec", raw.spec.clone()),
	];
	if let Some(s) = raw.scale {
		fields.push(("scale", Value::Num(s)));
	}
	Value::obj(fields)
}

/// figure.js `scaleOf(size, body)`: a body scale as a character scale of a look whose body is `body`.
fn scale_of(size: f64, body: f64) -> f64 {
	if body == 1.0 {
		size
	} else {
		cc_motion::math::round(size / body * 1e6) / 1e6
	}
}

/// `${value}` of a number the caller gave (the character's scale).
fn text_of(v: &Value) -> String {
	match v {
		Value::Num(n) => ns(*n),
		Value::Str(s) => s.clone(),
		other => other.to_json(),
	}
}

fn refused(code: &str, message: String) -> Value {
	Value::obj(vec![("refused", Value::obj(vec![("code", Value::str(code)), ("message", Value::Str(message))]))])
}

/// `value ?? 0` of a placement coordinate.
fn or_zero(v: Option<&Value>) -> f64 {
	v.and_then(Value::as_f64).unwrap_or(0.0)
}

/// install-action.js `run({ characterId, raw, label, lowvis })` after characterOf (see the head of this file).
fn install(params: &Value) -> Result<Value, String> {
	let model = params.get("model").and_then(Value::as_str).unwrap_or("");
	let name = params.get("name").and_then(Value::as_str).unwrap_or("");
	let Some(sk) = skeleton_for_typed(model) else {
		return Ok(refused("TARGET_NOT_READY", format!("{name} is a {model} body, which a raw take cannot drive; use an X Bot or Y Bot character.")));
	};
	let encoded = params.get("raw").unwrap_or(&NULL);
	// the take's size and the character's, both as the character's scale (its look's body at scale 1)
	let of = encoded.get("scale").and_then(Value::as_f64).filter(|s| s.is_finite()).unwrap_or(1.0);
	let scale = params.get("scale").filter(|s| !s.is_null()).cloned().unwrap_or(Value::Num(1.0));
	let wants = scale_of(of, params.get("lookBody").and_then(Value::as_f64).unwrap_or(1.0));
	let body = params.get("bodyScale").and_then(Value::as_f64).unwrap_or(f64::NAN);
	// `Math.abs(bodyScale - of) > 1e-6`: false for NaN, as the JS reads it
	if (body - of).abs() > 1e-6 {
		let message = if wants == 1.0 {
			"Set the character's scale back to 1 before installing motion.".to_string()
		} else {
			format!("This take is of a body of scale {} and the character's scale is {}: set the character's scale to {} first.", ns(wants), text_of(&scale), ns(wants))
		};
		return Ok(refused("TARGET_NOT_READY", message));
	}
	let raw = match decode_raw_track(encoded, &sk) {
		Ok(raw) => raw,
		Err(message) => return Ok(refused("INVALID_ARGUMENT", message)),
	};
	let frames = Value::Num(raw.frame_count as f64);
	let place = params.get("placement").unwrap_or(&NULL);
	let at = place.get("position").and_then(Value::as_arr).unwrap_or(&[]);
	let placement = Value::obj(vec![("position", Value::Arr((0..3).map(|k| Value::Num(or_zero(at.get(k)))).collect())), ("yaw", Value::Num(or_zero(place.get("yaw"))))]);
	let label = params.get("label").filter(|l| !l.is_null());
	let label_truthy = label.is_some_and(|l| cc_motion::v3::val::truthy(Some(l)));
	let mut spec: Vec<(&str, Value)> = vec![("schema", Value::str(SPEC_SCHEMA)), ("fps", Value::Num(24.0)), ("frames", frames.clone())];
	if label_truthy {
		spec.push(("label", label.cloned().unwrap_or(NULL)));
	}
	spec.push(("raw", encoded.clone()));
	if let Some(lowvis) = params.get("lowvis").filter(|l| cc_motion::v3::val::truthy(Some(l))) {
		spec.push(("lowvis", lowvis.clone()));
	}
	let prompt = label.cloned().unwrap_or(Value::str("v4 raw take"));
	let meta = Value::obj(vec![("spec", Value::obj(spec)), ("prompt", prompt)]);
	let take = crate::motion::placed_take_json(&Value::obj(vec![("raw", decoded_value(&raw)), ("placement", placement), ("meta", meta)]))?;
	let Value::Obj(mut fields) = take else { return Err("placedTake answered no take".into()) };
	match fields.iter_mut().find(|(k, _)| k == "frames") {
		Some(slot) => slot.1 = frames,
		None => fields.push(("frames".into(), frames)),
	}
	Ok(Value::obj(vec![("take", Value::Obj(fields))]))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn v(s: &str) -> Value {
		cc_doc::json::parse(s).unwrap()
	}

	/// A one-frame X Bot track at rest: identity turns, hips at (0.1, 1, -0.2), one object track and one vis-only track.
	fn raw_json(scale: Option<f64>) -> Value {
		let sk = skeleton_for_typed("x-bot-tpose").unwrap();
		let b = sk.names.len();
		let rot: Vec<f64> = (0..b).flat_map(|_| [0.0, 0.0, 0.0, 1.0]).collect();
		let mut f = vec![
			("frameCount", Value::Num(1.0)),
			("rig", Value::str("x-bot-tpose")),
			("bones", Value::Arr(sk.names.iter().map(|n| Value::str(n.clone())).collect())),
			("rot", nums(&rot)),
			("hips", v("[0.1,1,-0.2]")),
			("objects", v(r#"{"cup":{"pos":[1,2,3],"quat":[0,0,0,1]},"lamp":{"vis":[1]}}"#)),
		];
		if let Some(s) = scale {
			f.push(("scale", Value::Num(s)));
		}
		Value::obj(f)
	}

	// Expected values from codec.js's own lines: the base64 of Float32 [1, 2, 3] little-endian is AACAPwAAAEAAAEBA.
	#[test]
	fn encode_and_decode_round_trip() {
		let encoded = encode(&raw_json(None));
		assert_eq!(encoded.get("schema").and_then(Value::as_str), Some("cozyclay.raw-track.v1"));
		assert_eq!(encoded.get("fps").and_then(Value::as_f64), Some(24.0));
		assert_eq!(encoded.get("frames").and_then(Value::as_f64), Some(1.0));
		assert_eq!(encoded.get("objects").and_then(|o| o.get("cup")).and_then(|c| c.get("pos")).and_then(Value::as_str), Some("AACAPwAAAEAAAEBA"));
		assert_eq!(encoded.get("objects").and_then(|o| o.get("lamp")), Some(&v(r#"{"vis":"AQ=="}"#)));
		assert!(encoded.get("scale").is_none());
		let back = call("motion.rawTrack.decode", &Value::obj(vec![("encoded", encoded.clone()), ("model", Value::str("x-bot-tpose"))])).unwrap();
		// 0.1 and -0.2 come back as their Float32 values
		assert_eq!(back.get("hips"), Some(&nums(&[0.1f32, 1.0, -0.2])));
		assert_eq!(back.get("objects").and_then(|o| o.get("lamp")), Some(&v(r#"{"vis":[1]}"#)));
		assert_eq!(back.get("placement"), Some(&v(r#"{"position":[0,0,0],"yaw":0}"#)));
		assert_eq!(back.get("spec"), Some(&v(r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":1}"#)));
		// encode(decode(x)) is x
		assert_eq!(encode(&back), encoded);
		let scaled = encode(&raw_json(Some(1.5)));
		assert_eq!(scaled.get("scale").and_then(Value::as_f64), Some(1.5));
		let bad = Value::obj(vec![("encoded", v(r#"{"schema":"cozyclay.raw-track.v1","rig":"y-bot-tpose","fps":24}"#)), ("model", Value::str("x-bot-tpose"))]);
		assert_eq!(call("motion.rawTrack.decode", &bad).unwrap_err(), "RAW_TRACK_INVALID: rig is \"y-bot-tpose\"; the character's rig is x-bot-tpose");
	}

	fn ask_install(extra: Vec<(&str, Value)>) -> Value {
		let mut f = vec![
			("raw", encode(&raw_json(None))),
			("model", Value::str("x-bot-tpose")),
			("name", Value::str("Block figure a")),
			("placement", v(r#"{"position":[1,0,2],"yaw":90}"#)),
			("bodyScale", Value::Num(1.0)),
			("lookBody", Value::Num(1.0)),
			("scale", Value::Num(1.0)),
		];
		for (k, x) in extra {
			match f.iter_mut().find(|(n, _)| *n == k) {
				Some(slot) => slot.1 = x,
				None => f.push((k, x)),
			}
		}
		call("motion.v4.install", &Value::obj(f)).unwrap()
	}

	// Expected values from install-action.js's own lines (the spec, the prompt, the refusals and their words).
	#[test]
	fn install_places_the_take_and_refuses_as_the_action_does() {
		let out = ask_install(vec![("label", Value::str("squat")), ("lowvis", v(r#"{"name":"n"}"#))]);
		let take = out.get("take").unwrap();
		assert_eq!(take.get("frames").and_then(Value::as_f64), Some(1.0));
		assert_eq!(take.get("prompt").and_then(Value::as_str), Some("squat"));
		assert_eq!(take.get("placement"), Some(&v(r#"{"position":[1,0,2],"yaw":90}"#)));
		let spec = take.get("spec").unwrap();
		let keys: Vec<&str> = spec.as_obj().unwrap().iter().map(|(k, _)| k.as_str()).collect();
		assert_eq!(keys, ["schema", "fps", "frames", "label", "raw", "lowvis"]);
		assert_eq!(spec.get("raw"), Some(&encode(&raw_json(None))));
		// the object track became a world track
		assert_eq!(take.get("objects").and_then(|o| o.get("cup")).and_then(|c| c.get("world")), Some(&v("[1]")));
		// without a label: no spec label, the default prompt
		let plain = ask_install(vec![]);
		assert_eq!(plain.get("take").and_then(|t| t.get("prompt")).and_then(Value::as_str), Some("v4 raw take"));
		assert!(plain.get("take").and_then(|t| t.get("spec")).and_then(|s| s.get("label")).is_none());
		let words = |out: &Value| (out.get("refused").and_then(|r| r.get("code")).and_then(Value::as_str).map(str::to_string), out.get("refused").and_then(|r| r.get("message")).and_then(Value::as_str).map(str::to_string));
		assert_eq!(
			words(&ask_install(vec![("model", Value::str("proxy-figure")), ("name", Value::str("Capsule figure 2"))])),
			(Some("TARGET_NOT_READY".into()), Some("Capsule figure 2 is a proxy-figure body, which a raw take cannot drive; use an X Bot or Y Bot character.".into()))
		);
		assert_eq!(words(&ask_install(vec![("bodyScale", Value::Num(2.0)), ("scale", Value::Num(2.0))])), (Some("TARGET_NOT_READY".into()), Some("Set the character's scale back to 1 before installing motion.".into())));
		// a take of a 1.5 body on a look whose body is 1.2: wants 1.25
		let big = ask_install(vec![("raw", encode(&raw_json(Some(1.5)))), ("lookBody", Value::Num(1.2)), ("bodyScale", Value::Num(1.2))]);
		assert_eq!(words(&big).1.as_deref(), Some("This take is of a body of scale 1.25 and the character's scale is 1: set the character's scale to 1.25 first."));
		let mut bad = encode(&raw_json(None));
		if let Value::Obj(f) = &mut bad {
			f.retain(|(k, _)| k != "hips");
		}
		assert_eq!(words(&ask_install(vec![("raw", bad)])), (Some("INVALID_ARGUMENT".into()), Some("RAW_TRACK_INVALID: hips is not base64".into())));
	}
}
