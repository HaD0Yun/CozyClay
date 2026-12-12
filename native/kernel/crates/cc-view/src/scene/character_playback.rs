//! Port of `src/character-playback.js` (71 lines at 251d40bb), lane screen-scene: a take v3 played on a character's
//! bones. With it the take a saved scene carries, as the Studio installs it: `src/motion-v4/track/codec.js`
//! (decodeRawTrack), `src/motion-v4/track/literal.js` (placedTake, compileRawSource) over
//! `src/motion3/compiler/math.js` (ry, mul, apply, matFromQuat, quatFromMat), and `src/motion3/playback.js`
//! (applyTakeFrame) that writes a frame onto the rig's control bones.
//!
//! cc-motion compiles saved specs and retargets takes onto imported skeletons on the drawing thread.

use super::rig_model::RigModel;
use cc_doc::json::Value;
use cc_doc::math;
use std::{cell::{Cell, RefCell}, collections::VecDeque, rc::Rc};

/// An installed take v3: per frame per bone a local quaternion (the Hips one in the placement's frame) and the hips.
#[derive(Debug, Clone)]
pub struct Take {
	pub frame_count: usize,
	pub rig: String,
	pub bones: Vec<String>,
	pub rot: Vec<f32>,
	pub hips: Vec<f32>,
	/// Object tracks by record id: pos, quat (world) and vis, as placedTake keeps them.
	pub objects: Vec<(String, ObjectTrack)>,
	pub scale: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct ObjectTrack {
	pub pos: Option<Vec<f32>>,
	pub quat: Option<Vec<f32>>,
	pub vis: Option<Vec<u8>>,
	pub hold: Option<Vec<u8>>,
	pub world: Option<Vec<u8>>,
	pub lvl: Option<Vec<f32>>,
}

const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// codec.js fromBase64.
fn from_base64(text: &str) -> Option<Vec<u8>> {
	let bytes = text.as_bytes();
	if bytes.len() % 4 != 0 {
		return None;
	}
	let mut code = [255u8; 128];
	for (i, &c) in ABC.iter().enumerate() {
		code[c as usize] = i as u8;
	}
	let n = bytes.len();
	let pad = if text.ends_with("==") { 2 } else if text.ends_with('=') { 1 } else { 0 };
	let len = n / 4 * 3 - pad;
	let mut out = vec![0u8; len];
	let mut j = 0;
	for i in (0..n).step_by(4) {
		let mut tt: u32 = 0;
		for k in i..i + 4 {
			let ch = bytes[k];
			let v = if k >= n - pad { 0 } else if ch < 128 && code[ch as usize] != 255 { code[ch as usize] as u32 } else { return None };
			tt = (tt << 6) | v;
		}
		out[j] = (tt >> 16) as u8;
		j += 1;
		if j < len {
			out[j] = ((tt >> 8) & 255) as u8;
			j += 1;
		}
		if j < len {
			out[j] = (tt & 255) as u8;
			j += 1;
		}
	}
	Some(out)
}

fn decode_floats(text: &Value, count: usize) -> Option<Vec<f32>> {
	let bytes = from_base64(text.as_str()?)?;
	if bytes.len() != count.checked_mul(4)? {
		return None;
	}
	let out: Vec<f32> = bytes.chunks(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
	out.iter().all(|v| v.is_finite()).then_some(out)
}

/// codec.js `decodeRawTrack(encoded, sk)` on the rig of `model`; None where the JS throws RAW_TRACK_INVALID.
pub fn decode_raw_track(encoded: &Value, model: &str) -> Option<Take> {
	let expected = super::rig_model::rig_data(model).map(|d| d.names.clone()).or_else(|| super::character_rig::names(model))?;
	if encoded.get("schema").and_then(Value::as_str) != Some("cozyclay.raw-track.v1") || encoded.get("rig").and_then(Value::as_str) != Some(model) {
		return None;
	}
	if encoded.get("fps").and_then(Value::as_f64) != Some(24.0) {
		return None;
	}
	let f = encoded.get("frames").and_then(Value::as_f64).filter(|f| *f >= 1.0 && f.fract() == 0.0)? as usize;
	let names: Vec<&str> = encoded.get("bones").and_then(Value::as_arr)?.iter().map(|b| b.as_str().unwrap_or("")).collect();
	if names.len() != expected.len() || names.iter().zip(&expected).any(|(a, b)| a != b) {
		return None;
	}
	let b = names.len();
	let rot = decode_floats(encoded.get("rot")?, f.checked_mul(b)?.checked_mul(4)?)?;
	let hips = decode_floats(encoded.get("hips")?, f.checked_mul(3)?)?;
	let mut objects = Vec::new();
	if let Some(Value::Obj(tracks)) = encoded.get("objects") {
		for (id, track) in tracks {
			let vis = match track.get("vis") {
				Some(v) => {
					let bytes = from_base64(v.as_str()?)?;
					if bytes.len() != f || bytes.iter().any(|&x| x > 1) {
						return None;
					}
					Some(bytes)
				}
				None => None,
			};
			let (pos, quat) = if track.get("pos").is_none() && vis.is_some() { (None, None) } else { (Some(decode_floats(track.get("pos")?, f * 3)?), Some(decode_floats(track.get("quat")?, f * 4)?)) };
			objects.push((id.clone(), ObjectTrack { pos, quat, vis, ..Default::default() }));
		}
	}
	let scale = encoded.get("scale").and_then(Value::as_f64).filter(|s| *s != 1.0);
	Some(Take { frame_count: f, rig: model.to_string(), bones: expected, rot, hips, objects, scale })
}

type M3 = [[f64; 3]; 3];

fn ry(d: f64) -> M3 {
	let tt = d * math::PI / 180.0;
	let (c, s) = (math::cos(tt), math::sin(tt));
	[[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
fn mul3(a: &M3, b: &M3) -> M3 {
	let mut c = [[0.0; 3]; 3];
	for i in 0..3 {
		for j in 0..3 {
			c[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
		}
	}
	c
}
fn apply3(r: &M3, v: [f64; 3]) -> [f64; 3] {
	[r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2], r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2], r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2]]
}
fn mat_from_quat([x, y, z, w]: [f64; 4]) -> M3 {
	[
		[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
		[2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
		[2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
	]
}
/// `Math.hypot` as V8 computes it: scaled by the largest magnitude, Kahan-summed squares.
pub fn js_hypot(values: &[f64]) -> f64 {
	let mut max = 0.0f64;
	for v in values {
		let a = v.abs();
		if a.is_infinite() {
			return f64::INFINITY;
		}
		if a.is_nan() {
			return f64::NAN;
		}
		if a > max {
			max = a;
		}
	}
	if max == 0.0 {
		return 0.0;
	}
	let (mut sum, mut compensation) = (0.0f64, 0.0f64);
	for v in values {
		let n = v.abs() / max;
		let summand = n * n - compensation;
		let preliminary = sum + summand;
		compensation = (preliminary - sum) - summand;
		sum = preliminary;
	}
	math::sqrt(sum) * max
}
pub(crate) fn quat_from_mat(r: &M3) -> [f64; 4] {
	let (m00, m11, m22) = (r[0][0], r[1][1], r[2][2]);
	let tr = m00 + m11 + m22;
	let (x, y, z, w);
	if tr > 0.0 {
		let s = 0.5 / math::sqrt(tr + 1.0);
		w = 0.25 / s;
		x = (r[2][1] - r[1][2]) * s;
		y = (r[0][2] - r[2][0]) * s;
		z = (r[1][0] - r[0][1]) * s;
	} else if m00 > m11 && m00 > m22 {
		let s = 2.0 * math::sqrt(1.0 + m00 - m11 - m22);
		w = (r[2][1] - r[1][2]) / s;
		x = 0.25 * s;
		y = (r[0][1] + r[1][0]) / s;
		z = (r[0][2] + r[2][0]) / s;
	} else if m11 > m22 {
		let s = 2.0 * math::sqrt(1.0 + m11 - m00 - m22);
		w = (r[0][2] - r[2][0]) / s;
		x = (r[0][1] + r[1][0]) / s;
		y = 0.25 * s;
		z = (r[1][2] + r[2][1]) / s;
	} else {
		let s = 2.0 * math::sqrt(1.0 + m22 - m00 - m11);
		w = (r[1][0] - r[0][1]) / s;
		x = (r[0][2] + r[2][0]) / s;
		y = (r[1][2] + r[2][1]) / s;
		z = 0.25 * s;
	}
	let l = js_hypot(&[x, y, z, w]);
	[x / l, y / l, z / l, w / l]
}

/// literal.js `placedTake(raw, placement)`: the Hips local quaternion turned into ry(-yaw) x its world rotation and
/// the hips ry(-yaw) x (p - position); object tracks kept as world tracks.
pub fn placed_take(mut raw: Take, position: [f64; 3], yaw: f64) -> Take {
	let f = raw.frame_count;
	let b = raw.bones.len();
	for (_, object) in &mut raw.objects {
		if object.pos.is_some() { object.world = Some(vec![1; f]); }
	}
	let Some(h) = raw.bones.iter().position(|n| n == "Hips") else { return raw };
	let s = raw.scale.unwrap_or(1.0);
	let origin = if s == 1.0 { position } else { [position[0] / s, position[1] / s, position[2] / s] };
	let un_yaw = ry(-yaw);
	let mut hips = vec![0f32; f * 3];
	for fr in 0..f {
		let i = (fr * b + h) * 4;
		let p = [raw.hips[fr * 3] as f64, raw.hips[fr * 3 + 1] as f64, raw.hips[fr * 3 + 2] as f64];
		if yaw != 0.0 {
			let q = quat_from_mat(&mul3(&un_yaw, &mat_from_quat([raw.rot[i] as f64, raw.rot[i + 1] as f64, raw.rot[i + 2] as f64, raw.rot[i + 3] as f64])));
			for k in 0..4 {
				raw.rot[i + k] = q[k] as f32;
			}
		}
		let v = apply3(&un_yaw, [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]]);
		for k in 0..3 {
			hips[fr * 3 + k] = v[k] as f32;
		}
	}
	raw.hips = hips;
	raw
}

type Compiler = fn(&Value) -> Option<Take>;

thread_local! {
	static COMPILER: Cell<Option<Compiler>> = const { Cell::new(None) };
	// A take can be read by the cast, attached props, gizmos and overlays on every frame.
	// Keep the complete source as the key so that placement, scene and spec edits invalidate it.
	static RECENT: RefCell<VecDeque<(Value, Option<Rc<Take>>)>> = const { RefCell::new(VecDeque::new()) };
}

pub fn bind_compiler(compiler: Compiler) {
	COMPILER.with(|slot| slot.set(Some(compiler)));
}

/// A model registered for the first time may have a cached failed compile.
pub fn invalidate_rig(model: &str) {
	RECENT.with(|cache| cache.borrow_mut().retain(|(source, _)| source.get("rig").and_then(Value::as_str) != Some(model)));
}

/// Decode a raw recording or compile a saved spec once on this rendering thread.
pub fn shared_take(source: &Value) -> Option<Rc<Take>> {
	let raw = source.get("spec")?.get("raw").is_some_and(|v| !v.is_null());
	let compile = if raw { compile_raw as Compiler } else { COMPILER.with(Cell::get)? };
	if let Some(hit) = RECENT.with(|cache| {
		let mut cache = cache.borrow_mut();
		let i = cache.iter().position(|(key, _)| key == source)?;
		let entry = cache.remove(i)?;
		let value = entry.1.clone();
		cache.push_front(entry);
		Some(value)
	}) { return hit; }
	// Drop the cache borrow before entering the compiler, which reads scene geometry.
	let clip = compile(source).map(Rc::new);
	RECENT.with(|cache| {
		let mut cache = cache.borrow_mut();
		cache.push_front((source.clone(), clip.clone()));
		cache.truncate(12);
	});
	clip
}

pub fn compile_take_source(source: &Value) -> Option<Take> {
	shared_take(source).map(|clip| (*clip).clone())
}

fn compile_raw(source: &Value) -> Option<Take> {
	let rig = source.get("rig").and_then(Value::as_str)?;
	let raw = source.get("spec").and_then(|s| s.get("raw")).filter(|r| !r.is_null())?;
	let take = decode_raw_track(raw, rig)?;
	let placement = source.get("placement").filter(|p| !p.is_null());
	let position = placement.and_then(|p| p.get("position")).and_then(Value::as_arr).map(|a| [0, 1, 2].map(|k| a.get(k).and_then(Value::as_f64).unwrap_or(0.0))).unwrap_or([0.0; 3]);
	let yaw = placement.and_then(|p| p.get("yaw")).and_then(Value::as_f64).unwrap_or(0.0);
	Some(placed_take(take, position, yaw))
}

/// motion3/playback.js `applyTakeFrame(rig, take, frame)` (playTakeFrame of a built-in body): each take bone's local
/// quaternion onto its control bone, the hips position in centimetres, every other bone back to its bind position.
pub fn apply_take_frame(rig: &mut RigModel, take: &Take, frame: f64) {
	let b = take.bones.len();
	let f = {
		let r = math::round(frame);
		let r = if r.is_nan() { 0.0 } else { r };
		(r.min(take.frame_count as f64 - 1.0)).max(0.0) as usize
	};
	let hips = take.bones.iter().position(|n| n == "Hips");
	for (bi, name) in take.bones.iter().enumerate() {
		let Some(bone) = rig.find(name) else { continue };
		let i = (f * b + bi) * 4;
		rig.quaternion[bone] = [take.rot[i] as f64, take.rot[i + 1] as f64, take.rot[i + 2] as f64, take.rot[i + 3] as f64];
		if Some(bi) == hips {
			rig.position[bone] = [take.hips[f * 3] as f64 * 100.0, take.hips[f * 3 + 1] as f64 * 100.0, take.hips[f * 3 + 2] as f64 * 100.0];
		} else {
			rig.position[bone] = rig.data.local_pos[bone];
		}
	}
}

#[cfg(test)]
mod tests {
	#[test]
	fn hypot_as_v8() {
		assert_eq!(super::js_hypot(&[3.0, 4.0]), 5.0);
		assert_eq!(super::js_hypot(&[0.0, 0.0, 0.0, 0.0]), 0.0);
	}
}
