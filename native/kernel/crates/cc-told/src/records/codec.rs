//! src/motion-v4/track/codec.js (100 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_codec
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only decodeRawTrack, the paths an install of a motion reaches.
#![allow(unused_variables, clippy::all)]
use crate::studio::scene::jsx::*;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::{Res, Thrown};

const SCHEMA: &str = "cozyclay.raw-track.v1";
const TAKE_SCHEMA: &str = "cozyclay.take.v3";
const SPEC_SCHEMA: &str = "cozyclay.motion-spec.v1";
const FPS: f64 = 24.0;
const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn invalid(reason: impl Into<String>) -> Thrown {
	thrown(format!("RAW_TRACK_INVALID: {}", reason.into()))
}
pub fn to_base64(bytes: &[u8]) -> String {
	let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
	let mut i = 0;
	while i < bytes.len() {
		let b1 = bytes.get(i + 1).copied();
		let b2 = bytes.get(i + 2).copied();
		let t = ((bytes[i] as u32) << 16) | ((b1.unwrap_or(0) as u32) << 8) | b2.unwrap_or(0) as u32;
		out.push(ABC[(t >> 18) as usize] as char);
		out.push(ABC[((t >> 12) & 63) as usize] as char);
		out.push(if b1.is_some() { ABC[((t >> 6) & 63) as usize] as char } else { '=' });
		out.push(if b2.is_some() { ABC[(t & 63) as usize] as char } else { '=' });
		i += 3;
	}
	out
}
fn from_base64(text: &JsVal, what: &str) -> Result<Vec<u8>, Thrown> {
	let Some(t) = text.str() else { return Err(invalid(format!("{what} is not base64"))) };
	let c: Vec<u16> = t.encode_utf16().collect();
	if c.len() % 4 != 0 {
		return Err(invalid(format!("{what} is not base64")));
	}
	let n = c.len();
	let pad = if t.ends_with("==") { 2 } else if t.ends_with('=') { 1 } else { 0 };
	let len = (n / 4 * 3).checked_sub(pad).unwrap_or(0);
	let mut bytes = vec![0u8; len];
	let mut j = 0;
	let code = |ch: u16| -> i32 { ABC.iter().position(|x| *x as u16 == ch).map(|p| p as i32).unwrap_or(-1) };
	let mut i = 0;
	while i < n {
		let mut tv: i32 = 0;
		for k in i..i + 4 {
			let ch = c[k];
			let v = if k >= n - pad { 0 } else if ch < 128 { code(ch) } else { -1 };
			if v < 0 {
				return Err(invalid(format!("{what} is not base64")));
			}
			tv = (tv << 6) | v;
		}
		if j < len {
			bytes[j] = (tv >> 16) as u8;
			j += 1;
		}
		if j < len {
			bytes[j] = ((tv >> 8) & 255) as u8;
			j += 1;
		}
		if j < len {
			bytes[j] = (tv & 255) as u8;
			j += 1;
		}
		i += 4;
	}
	Ok(bytes)
}
pub fn encode_floats(values: &[f64]) -> String {
	let mut bytes = Vec::with_capacity(values.len() * 4);
	for v in values {
		bytes.extend_from_slice(&(*v as f32).to_le_bytes());
	}
	to_base64(&bytes)
}
fn decode_floats(text: &JsVal, count: usize, what: &str) -> Result<Vec<f64>, Thrown> {
	let bytes = from_base64(text, what)?;
	if bytes.len() != count * 4 {
		return Err(invalid(format!("{what} has {} bytes; {count} floats need {}", bytes.len(), count * 4)));
	}
	let mut out = Vec::with_capacity(count);
	for i in 0..count {
		let v = f32::from_le_bytes([bytes[i * 4], bytes[i * 4 + 1], bytes[i * 4 + 2], bytes[i * 4 + 3]]);
		if !v.is_finite() {
			return Err(invalid(format!("{what}[{i}] is not a finite number")));
		}
		out.push(v as f64);
	}
	Ok(out)
}
fn f32s(v: Vec<f64>) -> JsVal {
	JsVal::Typed("f32".into(), v)
}
/// encodeRawTrack(raw).
pub fn encode_raw_track(raw: &JsVal) -> JsVal {
	let mut objects = Ob::new();
	for (id, track) in entries(raw.get("objects")) {
		let mut t = Ob::new();
		if truthy(track.get("pos")) {
			t.set("pos", s(encode_floats(&fl(track.get("pos")))));
			t.set("quat", s(encode_floats(&fl(track.get("quat")))));
		}
		if truthy(track.get("vis")) {
			t.set("vis", s(to_base64(&fl(track.get("vis")).iter().map(|v| (*v as i64 & 255) as u8).collect::<Vec<_>>())));
		}
		objects.set(&id, t.done());
	}
	let mut ob = Ob::new()
		.with("schema", s(SCHEMA))
		.with("rig", raw.get("rig").clone())
		.with("fps", n(FPS))
		.with("frames", raw.get("frameCount").clone())
		.with("bones", a(arr(raw.get("bones")).to_vec()))
		.with("rot", s(encode_floats(&fl(raw.get("rot")))))
		.with("hips", s(encode_floats(&fl(raw.get("hips")))))
		.with("objects", objects.done());
	if or_n(raw.get("scale"), 1.0) != 1.0 {
		ob.set("scale", raw.get("scale").clone());
	}
	ob.done()
}
/// decodeRawTrack(encoded, sk) on a skeleton { model, names }.
pub fn decode_raw_track_v(encoded: &JsVal, sk: &JsVal) -> Result<JsVal, Thrown> {
	if !plain(encoded) || encoded.get("schema").str() != Some(SCHEMA) {
		return Err(invalid(format!("schema must be \"{SCHEMA}\"")));
	}
	if !super::super::studio::attach::same_key(encoded.get("rig"), sk.get("model")) {
		return Err(invalid(format!("rig is {}; the character's rig is {}", if matches!(encoded.get("rig"), JsVal::Undef) { "undefined".to_string() } else { stringify(encoded.get("rig")) }, js_string(sk.get("model")))));
	}
	if encoded.get("fps").num() != Some(FPS) {
		return Err(invalid(format!("fps must be {}", ns(FPS))));
	}
	let names = arr(sk.get("names"));
	let bn = names.len();
	let frames = encoded.get("frames").num().filter(|f| f.fract() == 0.0 && f.abs() <= 9007199254740991.0 && *f >= 1.0);
	let Some(fr) = frames else { return Err(invalid("frames must be a positive integer")) };
	let fu = fr as usize;
	let bones = encoded.get("bones");
	if !is_arr(bones) || arr(bones).len() != bn || arr(bones).iter().enumerate().any(|(i, x)| !super::super::studio::attach::same_key(x, &names[i])) {
		return Err(invalid(format!("bones must be the {bn} {} bones in rig order", js_string(sk.get("model")))));
	}
	if !matches!(encoded.get("objects"), JsVal::Undef) && !plain(encoded.get("objects")) {
		return Err(invalid("objects must be an object"));
	}
	let sc = encoded.get("scale");
	if !matches!(sc, JsVal::Undef) && !(is_fin(sc) && sc.num().unwrap() > 0.0) {
		return Err(invalid("scale must be a number over 0"));
	}
	let rot = decode_floats(encoded.get("rot"), fu * bn * 4, "rot")?;
	let hips = decode_floats(encoded.get("hips"), fu * 3, "hips")?;
	let mut objects = Ob::new();
	for (id, track) in entries(encoded.get("objects")) {
		if !plain(&track) || (matches!(track.get("vis"), JsVal::Undef) && matches!(track.get("pos"), JsVal::Undef)) {
			return Err(invalid(format!("objects.{id} must be {{ pos, quat, vis? }} or {{ vis }}")));
		}
		let vis = if matches!(track.get("vis"), JsVal::Undef) { None } else { Some(from_base64(track.get("vis"), &format!("objects.{id}.vis"))?) };
		if let Some(v) = &vis {
			if v.len() != fu || v.iter().any(|x| *x > 1) {
				return Err(invalid(format!("objects.{id}.vis must be {fu} bytes of 0 or 1")));
			}
		}
		let mut t = Ob::new();
		if !(matches!(track.get("pos"), JsVal::Undef) && vis.is_some()) {
			t.set("pos", f32s(decode_floats(track.get("pos"), fu * 3, &format!("objects.{id}.pos"))?));
			t.set("quat", f32s(decode_floats(track.get("quat"), fu * 4, &format!("objects.{id}.quat"))?));
		}
		if let Some(v) = vis {
			t.set("vis", JsVal::Typed("u8".into(), v.iter().map(|x| *x as f64).collect()));
		}
		objects.set(&id, t.done());
	}
	let mut ob = Ob::new()
		.with("schema", s(TAKE_SCHEMA))
		.with("fps", n(FPS))
		.with("frameCount", n(fr))
		.with("rig", sk.get("model").clone())
		.with("bones", a(names.to_vec()))
		.with("rot", f32s(rot))
		.with("hips", f32s(hips))
		.with("objects", objects.done())
		.with("placement", o(vec![("position", nums(&[0.0, 0.0, 0.0])), ("yaw", n(0.0))]))
		.with("spec", o(vec![("schema", s(SPEC_SCHEMA)), ("fps", n(FPS)), ("frames", n(fr))]));
	if or_n(sc, 1.0) != 1.0 {
		ob.set("scale", sc.clone());
	}
	Ok(ob.done())
}
/// `decodeRawTrack(encoded, sk)`.
pub fn decode_raw_track(encoded: &JsVal, sk: &JsVal) -> Res<JsVal> {
	decode_raw_track_v(encoded, sk)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("decodeRawTrack", |call: &mut Call| {
		let encoded: JsVal = call.arg(0);
		let sk: JsVal = call.arg(1);
		let result_ = decode_raw_track(&encoded, &sk);
		call.done(result_)
	})]
}
