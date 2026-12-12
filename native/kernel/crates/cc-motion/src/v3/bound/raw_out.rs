//! A compile result for a raw track: port of `src/motion-v4/track/literal.js` rawOut and rawCompile (63 lines), with
//! the decode they read (`src/motion-v4/track/codec.js` decodeRawTrack, fromBase64, decodeFloats). A raw track (a
//! world-frame take v3 the track store sends, motion.v4.install) is used as written: no compile runs on it, so no flow,
//! auto, fixes, retime, repair or thinning touch it.
//!   rawOut       the `out` QA, measure and the views read: physics_frames take_out (its frames, skeleton and scene)
//!                with empty diag and c on every frame, the raw track's own spec, and objectsAt moving each tracked
//!                record and its parts (`RawOut`, which implements edit_lanes `CompiledOut`)
//!   rawCompile   what verify_result and frame_shot read of an installed take whose spec carries `raw`
//! The JS caches per (raw, records); here every frame's boxes are made once when the out is made.
use super::super::edit_lanes::{Body, CompiledOut, Lanes, Pose};
use super::super::edit_vals::{entries, get, plain, text, truthy};
use super::super::physics_frames::{pose_frames, track_pose, TakeIn, Track};
use super::super::scene::{groups_of, motion_scene};
use super::Ports;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::V;
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};
use cc_pose::m::motion3_rigs_index::skeleton_for_typed;
use std::collections::HashSet;
use std::sync::Arc;

const SCHEMA: &str = "cozyclay.raw-track.v1";
const TAKE_SCHEMA: &str = "cozyclay.take.v3";
const SPEC_SCHEMA: &str = "cozyclay.motion-spec.v1";
const FPS: f64 = 24.0;
const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn invalid<T>(reason: impl Into<String>) -> Result<T, String> {
	Err(format!("RAW_TRACK_INVALID: {}", reason.into()))
}

/// An object track of a raw track: pos, quat (world, Float32) and vis (one byte a frame).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawObject {
	pub pos: Option<Vec<f32>>,
	pub quat: Option<Vec<f32>>,
	pub vis: Option<Vec<u8>>,
}

/// decodeRawTrack's answer: a take v3 at the origin (placement { position: [0, 0, 0], yaw: 0 }).
#[derive(Clone, Debug, PartialEq)]
pub struct RawTrack {
	pub frame_count: usize,
	pub rig: String,
	pub bones: Vec<String>,
	pub rot: Vec<f32>,
	pub hips: Vec<f32>,
	pub objects: Vec<(String, RawObject)>,
	/// `{ schema: "cozyclay.motion-spec.v1", fps: 24, frames: F }`
	pub spec: Value,
	/// left out when 1
	pub scale: Option<f64>,
}

/// codec.js `fromBase64(text, what)`.
fn from_base64(text: &Value, what: &str) -> Result<Vec<u8>, String> {
	let Some(text) = text.as_str() else { return invalid(format!("{what} is not base64")) };
	let bytes = text.as_bytes();
	if bytes.len() % 4 != 0 {
		return invalid(format!("{what} is not base64"));
	}
	let mut code = [-1i16; 128];
	for (i, &c) in ABC.iter().enumerate() {
		code[c as usize] = i as i16;
	}
	let n = bytes.len();
	let pad = if text.ends_with("==") { 2 } else if text.ends_with('=') { 1 } else { 0 };
	let len = (n / 4 * 3).saturating_sub(pad);
	let mut out = vec![0u8; len];
	let mut j = 0;
	for i in (0..n).step_by(4) {
		let mut t: u32 = 0;
		for (k, &ch) in bytes.iter().enumerate().skip(i).take(4) {
			let v = if k >= n - pad { 0 } else if ch < 128 { code[ch as usize] } else { -1 };
			if v < 0 {
				return invalid(format!("{what} is not base64"));
			}
			t = (t << 6) | v as u32;
		}
		if j < len {
			out[j] = (t >> 16) as u8;
			j += 1;
		}
		if j < len {
			out[j] = ((t >> 8) & 255) as u8;
			j += 1;
		}
		if j < len {
			out[j] = (t & 255) as u8;
			j += 1;
		}
	}
	Ok(out)
}

/// codec.js `decodeFloats(text, count, what)`: exactly `count` finite little-endian Float32 numbers.
fn decode_floats(text: &Value, count: usize, what: &str) -> Result<Vec<f32>, String> {
	let bytes = from_base64(text, what)?;
	if bytes.len() != count * 4 {
		return invalid(format!("{what} has {} bytes; {count} floats need {}", bytes.len(), count * 4));
	}
	let mut out = Vec::with_capacity(count);
	for (i, b) in bytes.chunks(4).enumerate() {
		let v = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
		if !v.is_finite() {
			return invalid(format!("{what}[{i}] is not a finite number"));
		}
		out.push(v);
	}
	Ok(out)
}

/// codec.js `decodeRawTrack(encoded, sk)`: the encoded raw track on skeleton sk; Err("RAW_TRACK_INVALID: <reason>")
/// where it does not fit sk.
pub fn decode_raw_track(encoded: &Value, sk: &Skeleton) -> Result<RawTrack, String> {
	if !plain(encoded) || encoded.get("schema").and_then(Value::as_str) != Some(SCHEMA) {
		return invalid(format!("schema must be \"{SCHEMA}\""));
	}
	if encoded.get("rig").and_then(Value::as_str) != Some(sk.model.as_str()) {
		let rig = encoded.get("rig").map_or("undefined".to_string(), Value::to_json);
		return invalid(format!("rig is {rig}; the character's rig is {}", sk.model));
	}
	if encoded.get("fps").and_then(Value::as_f64) != Some(FPS) {
		return invalid("fps must be 24");
	}
	let b = sk.names.len();
	let f = match encoded.get("frames").and_then(Value::as_f64) {
		Some(f) if f.fract() == 0.0 && (1.0..=9007199254740991.0).contains(&f) => f as usize,
		_ => return invalid("frames must be a positive integer"),
	};
	let bones_ok = encoded.get("bones").and_then(Value::as_arr).is_some_and(|names| names.len() == b && names.iter().zip(&sk.names).all(|(n, s)| n.as_str() == Some(s.as_str())));
	if !bones_ok {
		return invalid(format!("bones must be the {b} {} bones in rig order", sk.model));
	}
	if encoded.get("objects").is_some_and(|o| !plain(o)) {
		return invalid("objects must be an object");
	}
	if let Some(s) = encoded.get("scale") {
		if !s.as_f64().is_some_and(|s| s.is_finite() && s > 0.0) {
			return invalid("scale must be a number over 0");
		}
	}
	let null = Value::Null;
	let rot = decode_floats(encoded.get("rot").unwrap_or(&null), f * b * 4, "rot")?;
	let hips = decode_floats(encoded.get("hips").unwrap_or(&null), f * 3, "hips")?;
	let mut objects = Vec::new();
	for (id, track) in entries(encoded.get("objects").unwrap_or(&null)) {
		if !plain(track) || (track.get("vis").is_none() && track.get("pos").is_none()) {
			return invalid(format!("objects.{id} must be {{ pos, quat, vis? }} or {{ vis }}"));
		}
		let vis = match track.get("vis") {
			None => None,
			Some(v) => Some(from_base64(v, &format!("objects.{id}.vis"))?),
		};
		if vis.as_ref().is_some_and(|v| v.len() != f || v.iter().any(|x| *x > 1)) {
			return invalid(format!("objects.{id}.vis must be {f} bytes of 0 or 1"));
		}
		let (pos, quat) = if track.get("pos").is_none() && vis.is_some() {
			(None, None)
		} else {
			(Some(decode_floats(track.get("pos").unwrap_or(&null), f * 3, &format!("objects.{id}.pos"))?), Some(decode_floats(track.get("quat").unwrap_or(&null), f * 4, &format!("objects.{id}.quat"))?))
		};
		objects.push((id.clone(), RawObject { pos, quat, vis }));
	}
	let spec = Value::obj(vec![("schema", Value::str(SPEC_SCHEMA)), ("fps", Value::Num(FPS)), ("frames", Value::Num(f as f64))]);
	let scale = encoded.get("scale").and_then(Value::as_f64).filter(|s| *s != 1.0);
	Ok(RawTrack { frame_count: f, rig: sk.model.clone(), bones: sk.names.clone(), rot, hips, objects, spec, scale })
}

/// rawOut's answer: the `out` a reader of a raw take gets (QA's shape, as physics_frames take_out gives it).
pub struct RawOut {
	pub sk: Arc<Skeleton>,
	pub frames: Vec<State>,
	/// ctx.spec: the raw track's own spec
	pub spec: Value,
	/// ctx.scene: motionScene of the records
	pub scene: Value,
	pub fps: f64,
	pub frame_count: usize,
	/// objectsAt(f) for every frame of the take
	pub boxes: Vec<Vec<(String, Body)>>,
	fixed: Value,
}

fn track_of(o: &RawObject) -> Track<'_> {
	Track { pos: o.pos.as_deref(), quat: o.quat.as_deref() }
}

/// literal.js `movedBoxes(scene, groups, tracks, f)`: the scene boxes of frame f; a record with a track (or under a
/// group with one) stands where the track puts it. A vis-only track moves nothing.
fn moved_boxes(scene: &Value, groups: &Value, tracks: &[(String, RawObject)], f: i64) -> Vec<(String, Body)> {
	let objects = get(scene, "objects");
	let track = |k: &str| tracks.iter().find(|(id, t)| id == k && t.pos.is_some()).map(|(_, t)| t);
	let mut out = Vec::new();
	for (id, o) in entries(objects) {
		let ancestors = get(o, "ancestors").as_arr().unwrap_or(&[]).iter().map(text);
		let mover = std::iter::once(id.clone()).chain(ancestors).find(|k| track(k).is_some());
		let pose = mover.as_deref().and_then(|m| track_pose(&track_of(track(m)?), f));
		let rest = mover.as_deref().map(|m| match get(objects, m) {
			Value::Null => get(groups, m),
			r => r,
		});
		let mut b = Body::from_value(o);
		if let (Some(pose), Some(rest)) = (pose, rest.filter(|r| !r.is_null())) {
			let placed = Ports.compose(&pose, &Ports.relative(&Pose::from_value(rest), &Pose::from_value(o)));
			b.pos = placed.pos;
			b.r = placed.r;
			b.has_r = true;
		}
		out.push((id.clone(), b));
	}
	out
}

/// literal.js `rawOut(raw, records)`: take_out of the decoded track over the Studio records, its frames with empty diag
/// and c, ctx.spec the raw's own, and objectsAt moving each tracked record and its parts. None where take_out answers
/// none (a body motion3 cannot drive).
pub fn raw_out(raw: &RawTrack, records: &[Value]) -> Option<RawOut> {
	raw_out_at(raw, records, None)
}

fn raw_out_at(raw: &RawTrack, records: &[Value], samples: Option<&HashSet<i64>>) -> Option<RawOut> {
	let sk = skeleton_for_typed(&raw.rig)?;
	let last = raw.frame_count.checked_sub(1)?;
	// Subjects shorter than the timeline hold their final pose and objects.
	let wanted = |f: usize| samples.is_none_or(|set| set.contains(&(f as i64)) || f == last && set.iter().any(|&i| i > last as i64));
	let placement = Value::obj(vec![("position", Value::Arr(vec![Value::Num(0.0); 3])), ("yaw", Value::Num(0.0))]);
	let take = TakeIn {
		schema: TAKE_SCHEMA,
		rig: &raw.rig,
		frame_count: raw.frame_count,
		fps: Some(FPS),
		bones: &raw.bones,
		rot: &raw.rot,
		hips: &raw.hips,
		placement: &placement,
		scale: raw.scale,
		spec: &raw.spec,
		objects: Vec::new(),
	};
	let frames = pose_frames(&sk, &take, wanted);
	let scene = motion_scene(records);
	let groups = groups_of(&scene);
	let boxes = (0..raw.frame_count).map(|f| if wanted(f) { moved_boxes(&scene, &groups, &raw.objects, f as i64) } else { Vec::new() }).collect();
	Some(RawOut { sk, frames, spec: raw.spec.clone(), scene, fps: FPS, frame_count: raw.frame_count, boxes, fixed: Value::Null })
}

/// literal.js `rawCompile(take, records)`: for an installed take whose spec carries `raw`, the track itself over the
/// Studio records (that spec holds no keys to compile); Ok(None) for any other take or a rig motion3 cannot drive. A
/// raw track that does not fit its rig is the decode's Err.
pub fn raw_compile(take: &Value, records: &[Value]) -> Result<Option<RawOut>, String> {
	raw_compile_at(take, records, None)
}

/// Validate the entire encoded track even when only some poses will be read.
pub(super) fn raw_compile_at(take: &Value, records: &[Value], samples: Option<&HashSet<i64>>) -> Result<Option<RawOut>, String> {
	let encoded = get(get(take, "spec"), "raw");
	if !truthy(encoded) {
		return Ok(None);
	}
	let Some(sk) = get(take, "rig").as_str().and_then(skeleton_for_typed) else { return Ok(None) };
	Ok(raw_out_at(&decode_raw_track(encoded, &sk)?, records, samples))
}

impl RawOut {
	/// `objectsAt(f)`: f clamped to the take.
	pub fn boxes_at(&self, f: i64) -> &[(String, Body)] {
		let last = self.frame_count as i64 - 1;
		&self.boxes[f.clamp(0, last.max(0)) as usize]
	}

	/// The out as plain data, the shape the camera calls read (kernel/bind/camera.js compileOf) with the rest of what a
	/// reader of `out` takes: `{ model, f0, frames: [[P]...], turns: [[R]...], boxes: [{ id: box }...], spec, scene, fps,
	/// frameCount }`.
	pub fn to_value(&self) -> Value {
		let frames = self.frames.iter().map(|s| points_value(&s.p)).collect();
		let turns = self.frames.iter().map(|s| Value::Arr(s.r.iter().map(|r| r.map_or(Value::Null, |r| Value::Arr(r.iter().map(|row| v3v(*row)).collect()))).collect())).collect();
		let boxes = self.boxes.iter().map(|b| boxes_value(b.iter().map(|(id, b)| (id, Some(b))))).collect();
		Value::obj(vec![
			("model", Value::str(self.sk.model.clone())),
			("f0", Value::Num(0.0)),
			("frames", Value::Arr(frames)),
			("turns", Value::Arr(turns)),
			("boxes", Value::Arr(boxes)),
			("spec", self.spec.clone()),
			("scene", self.scene.clone()),
			("fps", Value::Num(self.fps)),
			("frameCount", Value::Num(self.frame_count as f64)),
		])
	}
}

fn v3v(v: V) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}

/// A frame's joints as `[[x, y, z] | null...]`.
pub(super) fn points_value(p: &[Option<V>]) -> Value {
	Value::Arr(p.iter().map(|p| p.map_or(Value::Null, v3v)).collect())
}

/// A box as the camera calls and a solid read it: `{ pos, R, half, ignore?, carried? }`.
pub(super) fn box_value(b: &Body) -> Value {
	let mut fields = vec![("pos", v3v(b.pos))];
	if b.has_r {
		fields.push(("R", Value::Arr(b.r.iter().map(|row| v3v(*row)).collect())));
	}
	if b.has_half {
		fields.push(("half", v3v(b.half)));
	}
	if b.ignore {
		fields.push(("ignore", Value::Bool(true)));
	}
	if b.carried {
		fields.push(("carried", Value::Bool(true)));
	}
	Value::obj(fields)
}

/// A frame's boxes as `{ id: box | null }`.
pub(super) fn boxes_value<'a>(boxes: impl Iterator<Item = (&'a String, Option<&'a Body>)>) -> Value {
	Value::Obj(boxes.map(|(id, b)| (id.clone(), b.map_or(Value::Null, box_value))).collect())
}

impl CompiledOut for RawOut {
	fn f0(&self) -> i64 {
		0
	}
	fn frames_len(&self) -> usize {
		self.frames.len()
	}
	fn frame_count(&self) -> usize {
		self.frame_count
	}
	fn fps(&self) -> f64 {
		self.fps
	}
	fn state(&self, i: usize) -> Option<&State> {
		self.frames.get(i)
	}
	/// `frames[i].c` is `{}`
	fn channels(&self, _: usize) -> Vec<(String, f64)> {
		Vec::new()
	}
	/// `frames[i].diag` is `{}`
	fn prop_point(&self, _: usize, _: &str, _: &str) -> Option<V> {
		None
	}
	fn sk(&self) -> &Skeleton {
		&self.sk
	}
	fn spec(&self) -> &Value {
		&self.spec
	}
	fn scene(&self) -> &Value {
		&self.scene
	}
	fn objects_at(&self, f: i64) -> Option<Vec<(String, Body)>> {
		Some(self.boxes_at(f).to_vec())
	}
	fn time_map(&self, _: f64) -> Option<f64> {
		None
	}
	fn has_time_map(&self) -> bool {
		false
	}
	fn baked(&self, _: &str) -> Option<Vec<f64>> {
		None
	}
	fn baked_channels(&self) -> Vec<String> {
		Vec::new()
	}
	fn baked_value(&self) -> Option<Value> {
		None
	}
	fn fixed(&self) -> Value {
		self.fixed.clone()
	}
	fn set_fixed(&mut self, fixed: Value) {
		self.fixed = fixed;
	}
	fn keys(&self) -> Value {
		Value::Null
	}
}

#[cfg(test)]
pub(super) mod tests {
	use super::*;
	use cc_doc::json::parse;

	/// codec.js toBase64 of little-endian Float32 numbers.
	pub fn floats_b64(values: &[f32]) -> String {
		let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
		bytes_b64(&bytes)
	}
	pub fn bytes_b64(bytes: &[u8]) -> String {
		let mut out = String::new();
		for c in bytes.chunks(3) {
			let t = ((c[0] as u32) << 16) | ((*c.get(1).unwrap_or(&0) as u32) << 8) | *c.get(2).unwrap_or(&0) as u32;
			out.push(ABC[(t >> 18) as usize] as char);
			out.push(ABC[((t >> 12) & 63) as usize] as char);
			out.push(if c.len() > 1 { ABC[((t >> 6) & 63) as usize] as char } else { '=' });
			out.push(if c.len() > 2 { ABC[(t & 63) as usize] as char } else { '=' });
		}
		out
	}

	/// An encoded raw track of the X Bot at rest standing at hips (0, h, 0), `frames` long, with the objects given.
	pub fn encoded(frames: usize, objects: Value) -> (Value, Arc<Skeleton>) {
		let sk = skeleton_for_typed("x-bot-tpose").unwrap();
		let b = sk.names.len();
		let rot: Vec<f32> = (0..frames * b).flat_map(|_| [0.0f32, 0.0, 0.0, 1.0]).collect();
		let h = sk.rest_world_pos[sk.idx("Hips").unwrap()][1] as f32;
		let hips: Vec<f32> = (0..frames).flat_map(|_| [0.0f32, h, 0.0]).collect();
		let names = Value::Arr(sk.names.iter().map(|n| Value::str(n.clone())).collect());
		let v = Value::obj(vec![
			("schema", Value::str(SCHEMA)),
			("rig", Value::str("x-bot-tpose")),
			("fps", Value::Num(24.0)),
			("frames", Value::Num(frames as f64)),
			("bones", names),
			("rot", Value::str(floats_b64(&rot))),
			("hips", Value::str(floats_b64(&hips))),
			("objects", objects),
		]);
		(v, sk)
	}

	#[test]
	fn base64_reads_what_the_js_writes() {
		// btoa("\x00\x01\x02\x03") === "AAECAw=="
		assert_eq!(from_base64(&Value::str("AAECAw=="), "x").unwrap(), vec![0, 1, 2, 3]);
		assert_eq!(from_base64(&Value::str("AAEC"), "x").unwrap(), vec![0, 1, 2]);
		assert_eq!(from_base64(&Value::str("AAE"), "rot").unwrap_err(), "RAW_TRACK_INVALID: rot is not base64");
		assert_eq!(from_base64(&Value::str("AA*C"), "rot").unwrap_err(), "RAW_TRACK_INVALID: rot is not base64");
		assert_eq!(decode_floats(&Value::str(floats_b64(&[1.5, -2.0])), 2, "hips").unwrap(), vec![1.5, -2.0]);
		assert_eq!(decode_floats(&Value::str(floats_b64(&[1.5])), 2, "hips").unwrap_err(), "RAW_TRACK_INVALID: hips has 4 bytes; 2 floats need 8");
		assert_eq!(decode_floats(&Value::str(floats_b64(&[f32::NAN])), 1, "hips").unwrap_err(), "RAW_TRACK_INVALID: hips[0] is not a finite number");
	}

	#[test]
	fn decode_refuses_as_the_js_does() {
		let (good, sk) = encoded(2, Value::Obj(Vec::new()));
		let t = decode_raw_track(&good, &sk).unwrap();
		assert_eq!((t.frame_count, t.rot.len(), t.hips.len(), t.scale), (2, sk.names.len() * 8, 6, None));
		assert_eq!(t.spec.to_json(), r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":2}"#);
		let with = |k: &str, v: Value| {
			let mut e = good.clone();
			e.set(k, v);
			decode_raw_track(&e, &sk).unwrap_err()
		};
		assert_eq!(with("schema", Value::str("x")), "RAW_TRACK_INVALID: schema must be \"cozyclay.raw-track.v1\"");
		assert_eq!(with("rig", Value::str("y-bot-tpose")), "RAW_TRACK_INVALID: rig is \"y-bot-tpose\"; the character's rig is x-bot-tpose");
		assert_eq!(with("fps", Value::Num(30.0)), "RAW_TRACK_INVALID: fps must be 24");
		assert_eq!(with("frames", Value::Num(1.5)), "RAW_TRACK_INVALID: frames must be a positive integer");
		assert_eq!(with("scale", Value::Num(0.0)), "RAW_TRACK_INVALID: scale must be a number over 0");
		assert_eq!(with("objects", Value::Arr(Vec::new())), "RAW_TRACK_INVALID: objects must be an object");
		assert!(with("bones", Value::Arr(Vec::new())).starts_with("RAW_TRACK_INVALID: bones must be the "));
		assert_eq!(with("objects", parse(r#"{"cup":{}}"#).unwrap()), "RAW_TRACK_INVALID: objects.cup must be { pos, quat, vis? } or { vis }");
		assert_eq!(with("objects", parse(r#"{"cup":{"vis":"AAI="}}"#).unwrap()), "RAW_TRACK_INVALID: objects.cup.vis must be 2 bytes of 0 or 1");
		let mut scaled = good.clone();
		scaled.set("scale", Value::Num(1.0));
		assert_eq!(decode_raw_track(&scaled, &sk).unwrap().scale, None);
	}

	#[test]
	fn raw_out_moves_tracked_records_and_their_parts() {
		// a cup tracked 1 m up then 2 m up; a lid under group "g" whose root is tracked: the lid rides it
		let pos = floats_b64(&[0.0, 1.0, 0.0, 0.0, 2.0, 0.0]);
		let quat = floats_b64(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
		let objects = parse(&format!(r#"{{"cup":{{"pos":"{pos}","quat":"{quat}"}},"g":{{"pos":"{pos}","quat":"{quat}"}},"lamp":{{"vis":"{}"}}}}"#, bytes_b64(&[1, 0]))).unwrap();
		let (enc, sk) = encoded(2, objects);
		let records = parse(
			r#"[{"id":"cup","renderer":"cube","x":0,"y":0,"z":0,"width":0.1,"height":0.1,"depth":0.1},
			{"id":"g","renderer":"empty","x":1,"y":0,"z":0},
			{"id":"lid","renderer":"cube","parent":"g","x":1.5,"y":0,"z":0,"width":0.2,"height":0.2,"depth":0.2},
			{"id":"lamp","renderer":"cube","x":3,"y":0,"z":0,"width":0.2,"height":0.2,"depth":0.2}]"#,
		)
		.unwrap();
		let records = records.as_arr().unwrap().to_vec();
		let track = decode_raw_track(&enc, &sk).unwrap();
		let out = raw_out(&track, &records).unwrap();
		let sample = raw_out_at(&track, &records, Some(&HashSet::from([9]))).unwrap();
		assert!(sample.frames[0].p.is_empty() && sample.frames[0].r.is_empty() && sample.boxes[0].is_empty());
		assert_eq!(sample.frames[1].p, out.frames[1].p);
		assert_eq!(sample.frames[1].r, out.frames[1].r);
		assert_eq!(sample.to_value().get("boxes").unwrap().as_arr().unwrap()[1], out.to_value().get("boxes").unwrap().as_arr().unwrap()[1]);
		let at = |f: i64, id: &str| out.boxes_at(f).iter().find(|(k, _)| k == id).unwrap().1.pos;
		assert_eq!(at(0, "cup"), [0.0, 1.0, 0.0]);
		assert_eq!(at(1, "cup"), [0.0, 2.0, 0.0]);
		assert_eq!(at(9, "cup"), [0.0, 2.0, 0.0], "a frame past the take reads its last");
		// the lid stands 0.5 m from its group's root; the root's track puts it at the origin, 1 m up
		let lid = at(0, "lid");
		assert!((lid[0] - 0.5).abs() < 1e-12 && (lid[1] - 1.0).abs() < 1e-12 && lid[2].abs() < 1e-12, "{lid:?}");
		// a vis-only track moves nothing
		assert_eq!(at(1, "lamp"), [3.0, 0.0, 0.0]);
		assert_eq!(out.spec.to_json(), r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":2}"#);
		// the joints are the rig at rest (the hips where the track has them)
		let hips = out.frames[0].p[sk.idx("Hips").unwrap()].unwrap();
		assert!((hips[1] - sk.rest_world_pos[sk.idx("Hips").unwrap()][1]).abs() < 1e-6);
		assert!(out.channels(0).is_empty() && out.prop_point(0, "p", "q").is_none() && out.keys().is_null());
	}

	#[test]
	fn sparse_queries_validate_unsampled_frames() {
		let (mut enc, _) = encoded(2, Value::Obj(Vec::new()));
		enc.set("hips", Value::str(floats_b64(&[0.0, 1.0, 0.0, 0.0, f32::NAN, 0.0])));
		let take = Value::obj(vec![("rig", Value::str("x-bot-tpose")), ("spec", Value::obj(vec![("raw", enc)]))]);
		let result = raw_compile_at(&take, &[], Some(&HashSet::from([0])));
		assert!(result.err().unwrap().contains("hips[4] is not a finite number"));
	}

	#[test]
	fn raw_compile_reads_only_a_raw_take() {
		let (enc, _) = encoded(3, Value::Obj(Vec::new()));
		let take = Value::obj(vec![("rig", Value::str("x-bot-tpose")), ("spec", Value::obj(vec![("raw", enc.clone())]))]);
		let out = raw_compile(&take, &[]).unwrap().unwrap();
		assert_eq!((out.frames_len(), out.f0()), (3, 0));
		let plain_take = Value::obj(vec![("rig", Value::str("x-bot-tpose")), ("spec", Value::obj(vec![("keys", Value::Arr(Vec::new()))]))]);
		assert!(raw_compile(&plain_take, &[]).unwrap().is_none());
		let other = Value::obj(vec![("rig", Value::str("no-such-rig")), ("spec", Value::obj(vec![("raw", enc)]))]);
		assert!(raw_compile(&other, &[]).unwrap().is_none());
		let v = out.to_value();
		assert_eq!(v.get("frames").and_then(Value::as_arr).map(<[Value]>::len), Some(3));
		assert_eq!(v.get("turns").and_then(Value::as_arr).map(<[Value]>::len), Some(3));
		assert_eq!(v.get("model").and_then(Value::as_str), Some("x-bot-tpose"));
	}
}
