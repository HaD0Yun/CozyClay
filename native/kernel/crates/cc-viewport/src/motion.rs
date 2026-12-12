//! The motion reads the page's panels and plain modules make of a character's keys and take, answered by cc-pose's
//! ports (one synchronous JSON call each; the page's glue is `src/kernel/motion-kernel.js`). They replace the page's
//! JS modules motion/fix-weight.js, motion/fix-keys.js, motion/placement-keys.js, motion/pose-breakdown.js,
//! motion/fingers.js (its presets), domains/motion/motion-range-pin-rules.js and the pure half of
//! domains/motion/take-source.js (tr-ik).
//!
//! - `motion.fixParts`: fix-weight.js FIX_PARTS, the body parts a fix row is opened for, in order.
//! - `motion.islands` { rows, frameCount? }: fix-weight.js islandsOf(rows, frameCount) (frameCount null: Infinity).
//! - `motion.partKeyFrames` { rows }: fix-weight.js partKeyFrames(rows) as [[part, frames]].
//! - `motion.partKeys` { rows }: fix-keys.js partKeysOf(rows) as [[part, [{ frame, rest, tracks }]]].
//! - `motion.convertBandKeys` { rows, last? }: fix-keys.js convertBandKeys(rows, last) (last null: Infinity).
//! - `motion.placementRows` { ikKeys }: placement-keys.js placementRows(ikKeys).
//! - `motion.samplePlacement` { rows, frame }: placement-keys.js samplePlacement(rows, frame), or null.
//! - `motion.breakdownNeighbors` { frames, frame }: pose-breakdown.js breakdownNeighbors, or null.
//! - `motion.fingerPresets`: fingers.js FINGER_PRESETS.
//! - `motion.keyframes` { ikKeys }: ik.js ikKeyframes over the decoded keys (motion-intent-codec.js decodeMotionKeys):
//!   the frames of the readable rows, once each, sorted.
//! - `motion.sameRangePinPreview` { a, b }: motion-range-pin-rules.js sameRangePinPreview (the draft by value, not by
//!   identity: the kernel's previews are new objects each time).
//! - `motion.takeSource.normalize` { value }, `motion.takeSource.saved` { descriptor }: take-source.js
//!   normalizeTakeSource, savedTakeSource.
//! - `motion.takeSource.compileRaw` { source }: take-source.js compileTakeSource for a source with a raw track
//!   (motion-v4/track/literal.js compileRawSource, cc-view's port): the take with its arrays as plain number lists, null
//!   where the JS answers null, and `{ notRaw: true }` for a source the compileSpec branch compiles (not here).
//! - `motion.placedTake` { raw, placement?, meta? }: motion-v4/track/literal.js placedTake(raw, placement, meta) over
//!   cc-view's port: raw is a decoded track { frameCount, rig, bones, rot, hips, objects, scale?, fps? } with its arrays
//!   as number lists; the take comes back with its arrays as number lists (Float32 values), meta's fields last.
//! - `motion.codec` { op, value } (lane pose-app): motion-intent-codec.js over the page's live key map, which holds
//!   plain { x, y, z(, w) } now (no three.js): `decodeKeys` (rows -> [[frame, [[track, key]]]], decodeMotionKeys),
//!   `encodeKeys` ([[frame, [[track, key]]]] -> rows, encodeMotionKeys), `stamp` (the same pairs -> motionKeyStamp's
//!   text), `encodeRangePins` (pins -> rows), `decodeRangePins` (rows -> [[id, pin]]), `decodeRangePinResiduals` (rows
//!   -> [[id, entries]]). A value the JS throws on comes back as the error.
//! - `motion.ikTracks` (lane pose-app): ik.js IK_TRACKS and FK_TRACKS ids, { ik, fk }.
//! - `motion.fixDeltas` { rows, frame } (lane pose-app): fix-send.js deltasOf over the decoded keys at `frame`: how far
//!   each bone a fix key moved turned from the take, in degrees, by bone name (cc-pose m/fix_send.rs).
use cc_doc::json::Value;
use cc_pose::m::domains_motion::js;
use cc_pose::m::domains_motion_motion_range_pin_rules::same_range_pin_preview;
use cc_pose::m::domains_motion_take_source::{compile_raw_take_source, normalize_take_source, saved_take_source};
use cc_pose::m::motion_fix_keys::{convert_band_keys, part_keys_of};
use cc_pose::m::motion_fix_weight::{island_tval, islands_of, part_key_frames, FIX_PARTS};
use cc_pose::m::motion_fingers::FINGER_PRESETS;
use cc_pose::m::motion_placement_keys::{placement_rows_json, sample_placement_typed, Placement, PlacementRow};
use cc_pose::m::motion_pose_breakdown::breakdown_neighbors;
use cc_pose::trace::TVal;

pub const METHODS: [&str; 18] = [
	"motion.fixParts",
	"motion.islands",
	"motion.partKeyFrames",
	"motion.partKeys",
	"motion.convertBandKeys",
	"motion.placementRows",
	"motion.samplePlacement",
	"motion.breakdownNeighbors",
	"motion.fingerPresets",
	"motion.keyframes",
	"motion.sameRangePinPreview",
	"motion.takeSource.normalize",
	"motion.takeSource.saved",
	"motion.takeSource.compileRaw",
	"motion.placedTake",
	"motion.codec",
	"motion.ikTracks",
	"motion.fixDeltas",
];

/// literal.js `placedTake(raw, placement, meta)` on JSON values (see the head of this file).
pub(crate) fn placed_take_json(params: &Value) -> Result<Value, String> {
	use cc_view::scene::character_playback::{placed_take, ObjectTrack, Take};
	let raw = params.get("raw").filter(|r| matches!(r, Value::Obj(_))).ok_or("raw must be a decoded track")?;
	let f32s = |v: Option<&Value>| -> Vec<f32> { v.and_then(Value::as_arr).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN) as f32).collect()).unwrap_or_default() };
	let frame_count = raw.get("frameCount").and_then(Value::as_f64).ok_or("raw.frameCount must be a number")? as usize;
	let bones: Vec<String> = raw.get("bones").and_then(Value::as_arr).map(|a| a.iter().map(|b| b.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
	let tracks: Vec<(String, ObjectTrack)> = raw
		.get("objects")
		.and_then(Value::as_obj)
		.unwrap_or(&[])
		.iter()
		.map(|(id, t)| {
			let pos = t.get("pos").filter(|v| !v.is_null()).map(|v| f32s(Some(v)));
			let quat = pos.as_ref().map(|_| f32s(t.get("quat")));
			let vis = t.get("vis").filter(|v| !v.is_null()).map(|v| f32s(Some(v)).into_iter().map(|x| x as u8).collect());
			(id.clone(), ObjectTrack { pos, quat, vis, ..Default::default() })
		})
		.collect();
	let scale = raw.get("scale").filter(|v| !v.is_null()).and_then(Value::as_f64);
	let take = Take { frame_count, rig: raw.get("rig").and_then(Value::as_str).unwrap_or("").to_string(), bones, rot: f32s(raw.get("rot")), hips: f32s(raw.get("hips")), objects: tracks, scale };
	let placement = params.get("placement").filter(|p| !p.is_null());
	let at = placement.and_then(|p| p.get("position")).filter(|p| !p.is_null());
	let coord = |k: usize| at.and_then(|a| a.as_arr()).and_then(|a| a.get(k)).filter(|v| !v.is_null()).and_then(Value::as_f64).unwrap_or(0.0);
	let yaw = placement.and_then(|p| p.get("yaw")).filter(|v| !v.is_null()).and_then(Value::as_f64).unwrap_or(0.0);
	let out = placed_take(take, [coord(0), coord(1), coord(2)], yaw);
	let nums = |v: &[f32]| Value::Arr(v.iter().map(|x| Value::Num(*x as f64)).collect());
	let n = out.frame_count;
	let objects = Value::Obj(
		out.objects
			.iter()
			.map(|(id, t)| {
				let mut o: Vec<(&str, Value)> = Vec::new();
				if let Some(pos) = &t.pos {
					o.push(("pos", nums(pos)));
					o.push(("quat", nums(t.quat.as_deref().unwrap_or(&[]))));
					o.push(("world", Value::Arr(vec![Value::Num(1.0); n])));
				}
				if let Some(vis) = &t.vis {
					o.push(("vis", Value::Arr(vis.iter().map(|x| Value::Num(*x as f64)).collect())));
				}
				(id.clone(), Value::obj(o))
			})
			.collect(),
	);
	let fps = raw.get("fps").filter(|v| !v.is_null()).cloned().unwrap_or(Value::Num(24.0));
	let mut fields: Vec<(String, Value)> = vec![
		("schema".into(), Value::Str("cozyclay.take.v3".into())),
		("fps".into(), fps),
		("frameCount".into(), Value::Num(n as f64)),
		("rig".into(), raw.get("rig").cloned().unwrap_or(Value::Null)),
		("bones".into(), Value::Arr(out.bones.iter().map(|b| Value::Str(b.clone())).collect())),
		("rot".into(), nums(&out.rot)),
		("hips".into(), nums(&out.hips)),
		("objects".into(), objects),
		("placement".into(), Value::obj(vec![("position", Value::Arr(vec![Value::Num(coord(0)), Value::Num(coord(1)), Value::Num(coord(2))])), ("yaw", Value::Num(yaw))])),
	];
	if let Some(s) = out.scale.filter(|s| *s != 1.0) {
		fields.push(("scale".into(), Value::Num(s)));
	}
	for (k, v) in params.get("meta").and_then(Value::as_obj).unwrap_or(&[]) {
		match fields.iter_mut().find(|(f, _)| f == k) {
			Some(slot) => slot.1 = v.clone(),
			None => fields.push((k.clone(), v.clone())),
		}
	}
	Ok(Value::Obj(fields))
}

/// A JS value as JSON: typed arrays as number lists, undefined fields left out, Maps as their entries.
fn json(v: &TVal) -> Value {
	match v {
		TVal::Undef | TVal::Null => Value::Null,
		TVal::Bool(b) => Value::Bool(*b),
		TVal::Num(n) => Value::Num(*n),
		TVal::Str(s) => Value::Str(s.clone()),
		TVal::Arr(a) | TVal::Set(a) => Value::Arr(a.iter().map(json).collect()),
		TVal::Obj(f) => Value::Obj(f.iter().filter(|(_, x)| !matches!(x, TVal::Undef)).map(|(k, x)| (k.clone(), json(x))).collect()),
		TVal::Typed(_, d) => Value::Arr(d.iter().map(|x| Value::Num(*x)).collect()),
		TVal::Map(e) => Value::Arr(e.iter().map(|(k, x)| Value::Arr(vec![json(k), json(x)])).collect()),
		other => js::to_json(other),
	}
}

fn param(params: &Value, key: &str) -> TVal {
	params.get(key).map(js::from_json).unwrap_or(TVal::Undef)
}

/// A count a caller may leave out (null or absent): Infinity, as the JS's default.
fn count_or_infinity(params: &Value, key: &str) -> f64 {
	params.get(key).and_then(Value::as_f64).unwrap_or(f64::INFINITY)
}

fn num(params: &Value, key: &str) -> Result<f64, String> {
	params.get(key).and_then(Value::as_f64).ok_or_else(|| format!("{key} must be a number"))
}

fn placement_value(p: Placement) -> Value {
	Value::obj(vec![("x", Value::Num(p.x)), ("z", Value::Num(p.z)), ("rot", Value::Num(p.rot))])
}

/// `[{ frame, x, z, rot }]` as placementRows answers them.
fn rows_of(v: Option<&Value>) -> Vec<PlacementRow> {
	let n = |r: &Value, k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
	v.and_then(Value::as_arr).map(|a| a.iter().map(|r| PlacementRow { frame: n(r, "frame"), at: Placement { x: n(r, "x"), z: n(r, "z"), rot: n(r, "rot") } }).collect()).unwrap_or_default()
}

/// ikKeyframes(decodeMotionKeys(rows)): a readable row has a finite frame and an object of tracks; a frame is one key.
pub fn keyframes(rows: &Value) -> Vec<f64> {
	let mut out: Vec<f64> = Vec::new();
	for row in rows.as_arr().unwrap_or(&[]) {
		let frame = row.get("frame").and_then(Value::as_f64).filter(|f| f.is_finite());
		if let (Some(f), Some(Value::Obj(_))) = (frame, row.get("tracks")) {
			if !out.contains(&f) {
				out.push(f);
			}
		}
	}
	out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
	out
}

/// One `motion.*` request, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	let nums = |v: &[f64]| Value::Arr(v.iter().map(|x| Value::Num(*x)).collect());
	match method {
		"motion.fixParts" => Ok(Value::Arr(FIX_PARTS.iter().map(|p| Value::str(*p)).collect())),
		"motion.islands" => Ok(Value::Arr(islands_of(&param(params, "rows"), count_or_infinity(params, "frameCount")).iter().map(|i| json(&island_tval(i))).collect())),
		"motion.partKeyFrames" => Ok(Value::Arr(part_key_frames(&param(params, "rows")).into_iter().map(|(p, f)| Value::Arr(vec![Value::Str(p), nums(&f)])).collect())),
		"motion.partKeys" => Ok(Value::Arr(
			part_keys_of(&param(params, "rows"))
				.into_iter()
				.map(|(p, dots)| {
					let dots = dots.iter().map(|d| Value::obj(vec![("frame", json(&d.frame)), ("rest", Value::Bool(d.rest)), ("tracks", Value::Arr(d.tracks.iter().map(|t| Value::str(t)).collect()))])).collect();
					Value::Arr(vec![Value::Str(p), Value::Arr(dots)])
				})
				.collect(),
		)),
		"motion.convertBandKeys" => Ok(json(&convert_band_keys(&param(params, "rows"), count_or_infinity(params, "last")))),
		"motion.placementRows" => {
			let keys = params.get("ikKeys").cloned().unwrap_or(Value::Arr(Vec::new()));
			Ok(Value::Arr(placement_rows_json(&keys).into_iter().map(|r| {
				let Value::Obj(mut f) = placement_value(r.at) else { unreachable!() };
				f.insert(0, ("frame".to_string(), Value::Num(r.frame)));
				Value::Obj(f)
			}).collect()))
		}
		"motion.samplePlacement" => Ok(sample_placement_typed(&rows_of(params.get("rows")), num(params, "frame")?).map(placement_value).unwrap_or(Value::Null)),
		"motion.breakdownNeighbors" => {
			let frames: Vec<f64> = params.get("frames").and_then(Value::as_arr).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
			Ok(breakdown_neighbors(&frames, num(params, "frame")?)
				.map(|(before, after, weight)| Value::obj(vec![("before", Value::Num(before)), ("after", Value::Num(after)), ("weight", Value::Num(weight))]))
				.unwrap_or(Value::Null))
		}
		"motion.fingerPresets" => Ok(Value::Obj(FINGER_PRESETS.iter().map(|(name, fingers)| (name.to_string(), Value::Obj(fingers.iter().map(|(f, c)| (f.to_string(), Value::Num(*c))).collect()))).collect())),
		"motion.keyframes" => Ok(nums(&keyframes(params.get("ikKeys").unwrap_or(&Value::Null)))),
		"motion.sameRangePinPreview" => Ok(json(&same_range_pin_preview(&param(params, "a"), &param(params, "b")))),
		"motion.takeSource.normalize" => Ok(json(&normalize_take_source(&param(params, "value")))),
		"motion.takeSource.saved" => Ok(json(&saved_take_source(&param(params, "descriptor")))),
		"motion.takeSource.compileRaw" => Ok(match compile_raw_take_source(&param(params, "source")) {
			Some(take) => json(&take),
			None => Value::obj(vec![("notRaw", Value::Bool(true))]),
		}),
		"motion.placedTake" => placed_take_json(params),
		"motion.codec" => codec(params),
		"motion.ikTracks" => Ok(Value::obj(vec![
			("ik", Value::Arr(cc_pose::m::motion_ik::IK_TRACKS.iter().map(|t| Value::str(t.0)).collect())),
			("fk", Value::Arr(cc_pose::m::motion_ik::FK_TRACKS.iter().map(|t| Value::str(t.0)).collect())),
		])),
		"motion.fixDeltas" => {
			let out = cc_pose::m::fix_send::fix_deltas(&param(params, "rows"), num(params, "frame")?).map_err(|e| format!("{}: {}", e.name, e.message))?;
			Ok(Value::Obj(out.into_iter().map(|(bone, deg)| (bone, Value::Num(deg))).collect()))
		}
		_ => Err(format!("unknown method {method}")),
	}
}

/// `motion.codec`: one motion-intent-codec.js function (see the module notes).
fn codec(params: &Value) -> Result<Value, String> {
	use cc_pose::m::domains_motion_motion_intent_codec as c;
	let value = param(params, "value");
	let thrown = |e: cc_pose::trace::Thrown| format!("{}: {}", e.name, e.message);
	match params.get("op").and_then(Value::as_str).unwrap_or("") {
		"decodeKeys" => Ok(json(&c::try_decode_motion_keys(&value).map_err(thrown)?)),
		"encodeKeys" => Ok(json(&c::try_encode_motion_keys(&value).map_err(thrown)?)),
		"stamp" => Ok(Value::Str(c::motion_key_stamp(&value))),
		"encodeRangePins" => Ok(json(&c::encode_range_pins(&value))),
		"decodeRangePins" => Ok(json(&c::decode_range_pins(&value))),
		"decodeRangePinResiduals" => Ok(json(&c::decode_range_pin_residuals(&value))),
		op => Err(format!("\"{op}\" is not a motion.codec op")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn v(s: &str) -> Value {
		cc_doc::json::parse(s).unwrap()
	}
	fn ask(method: &str, params: &str) -> Value {
		call(method, &v(params)).unwrap()
	}

	// Expected values from the JS modules' own lines (fix-weight.js, placement-keys.js, pose-breakdown.js, ik.js).
	#[test]
	fn fix_rows_read_as_the_js_reads_them() {
		assert_eq!(ask("motion.fixParts", "{}"), v(r#"["head","torso","leftArm","rightArm","leftLeg","rightLeg","other"]"#));
		// a pose fix key at 10 between rest keys at 4 and 16: reach 6 each side; frameCount clamps the end
		let rows = r#"[{"frame":4,"tracks":{"leftHand":{"fix":{"id":"fix-a","kf":true,"rest":true}}}},
			{"frame":10,"tracks":{"leftHand":{"q":[{"x":0,"y":0,"z":0,"w":1}],"fix":{"id":"fix-a","takeId":"t1","kf":true}},"head":{"q":[{"x":0,"y":0,"z":0,"w":1}]}}},
			{"frame":16,"tracks":{"leftHand":{"fix":{"id":"fix-a","kf":true,"rest":true}}}}]"#;
		let islands = ask("motion.islands", &format!(r#"{{"rows":{rows},"frameCount":14}}"#));
		assert_eq!(islands, v(r#"[{"id":"fix-a","takeId":"t1","frame":10,"before":6,"after":6,"start":4,"end":13,"tracks":["leftHand"]}]"#));
		let open = ask("motion.islands", &format!(r#"{{"rows":{rows},"frameCount":null}}"#));
		assert_eq!(open.as_arr().unwrap()[0].get("end").and_then(Value::as_f64), Some(16.0));
		assert_eq!(ask("motion.partKeyFrames", &format!(r#"{{"rows":{rows}}}"#)), v(r#"[["head",[10]]]"#));
		assert_eq!(
			ask("motion.partKeys", &format!(r#"{{"rows":{rows}}}"#)),
			v(r#"[["leftArm",[{"frame":4,"rest":true,"tracks":["leftHand"]},{"frame":10,"rest":false,"tracks":["leftHand"]},{"frame":16,"rest":true,"tracks":["leftHand"]}]]]"#)
		);
		// rows without band keys come back as they are
		assert_eq!(ask("motion.convertBandKeys", &format!(r#"{{"rows":{rows}}}"#)), v(rows));
	}

	#[test]
	fn placement_breakdown_and_keyframes() {
		let keys = r#"[{"frame":20,"tracks":{"placement":{"p":{"x":2,"y":170,"z":0}}}},{"frame":0,"tracks":{"placement":{"p":{"x":0,"y":-170,"z":4}}}}]"#;
		let rows = ask("motion.placementRows", &format!(r#"{{"ikKeys":{keys}}}"#));
		assert_eq!(rows, v(r#"[{"frame":0,"x":0,"z":4,"rot":-170},{"frame":20,"x":2,"z":0,"rot":170}]"#));
		// half way: the short way round, -170 -> -180
		let at = ask("motion.samplePlacement", &format!(r#"{{"rows":{},"frame":10}}"#, rows.to_json()));
		assert_eq!(at, v(r#"{"x":1,"z":2,"rot":-180}"#));
		assert_eq!(ask("motion.samplePlacement", r#"{"rows":[],"frame":3}"#), Value::Null);
		assert_eq!(ask("motion.breakdownNeighbors", r#"{"frames":[0,10,30],"frame":15}"#), v(r#"{"before":10,"after":30,"weight":0.25}"#));
		assert_eq!(ask("motion.breakdownNeighbors", r#"{"frames":[0,10],"frame":10}"#), Value::Null);
		assert_eq!(ask("motion.keyframes", r#"{"ikKeys":[{"frame":9,"tracks":{}},{"frame":2,"tracks":{}},{"frame":9,"tracks":{}},{"frame":"x","tracks":{}},{"frame":5}]}"#), v("[2,9]"));
		assert_eq!(ask("motion.fingerPresets", "{}").get("point").and_then(|p| p.get("Middle")).and_then(Value::as_f64), Some(1.0));
	}

	#[test]
	fn take_sources_and_previews() {
		let bad = ask("motion.takeSource.normalize", r#"{"value":{"schema":"other"}}"#);
		assert_eq!(bad, Value::Null);
		let src = r#"{"schema":"cozyclay.take.v3","rig":"x-bot-tpose","spec":{"schema":"cozyclay.motion-spec.v1","frames":24},"placement":{"position":[0,0,0],"yaw":0},"takeId":"t9"}"#;
		let out = ask("motion.takeSource.normalize", &format!(r#"{{"value":{src}}}"#));
		assert_eq!(out.get("takeId").and_then(Value::as_str), Some("t9"));
		assert_eq!(out.get("scene"), Some(&v(r#"{"objects":{}}"#)));
		assert_eq!(ask("motion.takeSource.saved", r#"{"descriptor":{"studioTakeId":"t1"}}"#), Value::Null);
		assert_eq!(ask("motion.takeSource.compileRaw", &format!(r#"{{"source":{src}}}"#)), v(r#"{"notRaw":true}"#));
		let p = r#"{"draft":{"id":"p"},"track":"leftFoot","overlapError":"","target":[1,2,3],"conflictFrames":[]}"#;
		assert_eq!(ask("motion.sameRangePinPreview", &format!(r#"{{"a":{p},"b":{p}}}"#)), Value::Bool(true));
		assert_eq!(ask("motion.sameRangePinPreview", &format!(r#"{{"a":{p},"b":null}}"#)), Value::Bool(false));
	}

	/// placedTake at a quarter turn: the hips and the Hips turn by ry(-yaw), object tracks become world tracks, meta last.
	#[test]
	fn placed_take() {
		let out = ask("motion.placedTake", r#"{"raw":{"frameCount":1,"rig":"x-bot-tpose","bones":["Hips","Spine"],"rot":[0,0,0,1,0,0,0,1],"hips":[1,0,0],"objects":{"cup":{"pos":[1,2,3],"quat":[0,0,0,1]},"lamp":{"vis":[1]}}},"placement":{"position":[0,0,0],"yaw":90},"meta":{"prompt":"p","fps":30}}"#);
		let n = |v: &Value| v.as_arr().unwrap().iter().map(|x| x.as_f64().unwrap()).collect::<Vec<_>>();
		let hips = n(out.get("hips").unwrap());
		assert!((hips[0] - 0.0).abs() < 1e-6 && (hips[1] - 0.0).abs() < 1e-6 && (hips[2] - 1.0).abs() < 1e-6, "{hips:?}");
		let rot = n(out.get("rot").unwrap());
		let h = std::f64::consts::FRAC_1_SQRT_2;
		assert!((rot[1] + h).abs() < 1e-6 && (rot[3] - h).abs() < 1e-6 && rot[0].abs() < 1e-6 && rot[2].abs() < 1e-6, "{rot:?}");
		assert_eq!(&rot[4..], &[0.0, 0.0, 0.0, 1.0]);
		assert_eq!(out.get("objects"), Some(&v(r#"{"cup":{"pos":[1,2,3],"quat":[0,0,0,1],"world":[1]},"lamp":{"vis":[1]}}"#)));
		assert_eq!(out.get("placement"), Some(&v(r#"{"position":[0,0,0],"yaw":90}"#)));
		assert_eq!(out.get("fps"), Some(&v("30")));
		assert_eq!(out.get("prompt"), Some(&v(r#""p""#)));
		assert_eq!(out.get("schema"), Some(&v(r#""cozyclay.take.v3""#)));
		assert!(out.get("scale").is_none());
	}

	// Expected values from motion-intent-codec.js and fix-send.js (their own lines), with plain keys as the page holds them.
	#[test]
	fn codec_ik_tracks_and_fix_deltas() {
		let rows = r#"[{"frame":3,"tracks":{"hips":{"p":{"x":0,"y":1,"z":0},"q":[{"x":0,"y":0,"z":0,"w":2}]},"bad":null}},{"frame":"x","tracks":{}},{"frame":1,"tracks":{"leftHand":{"q":[{"x":0,"y":0,"z":0,"w":1},null,{"x":0,"y":0,"z":0,"w":1}],"blend":4}}}]"#;
		let decoded = ask("motion.codec", &format!(r#"{{"op":"decodeKeys","value":{rows}}}"#));
		// rows in saved order; a quaternion normalized; a list with an unreadable item reads as null; a null key left out
		assert_eq!(decoded, v(r#"[[3,[["hips",{"q":[{"x":0,"y":0,"z":0,"w":1}],"p":{"x":0,"y":1,"z":0}}]]],[1,[["leftHand",{"q":null,"p":null,"blend":4}]]]]"#));
		let encoded = ask("motion.codec", &format!(r#"{{"op":"encodeKeys","value":{}}}"#, decoded.to_json()));
		assert_eq!(encoded, v(r#"[{"frame":1,"tracks":{"leftHand":{"blend":4}}},{"frame":3,"tracks":{"hips":{"q":[{"x":0,"y":0,"z":0,"w":1}],"p":{"x":0,"y":1,"z":0}}}}]"#));
		assert!(call("motion.codec", &v(r#"{"op":"decodeKeys","value":"x"}"#)).is_err());
		let stamp = ask("motion.codec", &format!(r#"{{"op":"stamp","value":{}}}"#, decoded.to_json()));
		assert_eq!(stamp, Value::str("[[1,[[\"leftHand\",null,null,null,null,null,null,null]]],[3,[[\"hips\",[0,1,0],[[0,0,0,1]],null,null,null,null,null]]]]"));
		let pins = r#"[{"id":"p","target":{"space":"world","position":[1,2,3]}},{"id":"q","target":{"space":"world","position":[1]}}]"#;
		assert_eq!(ask("motion.codec", &format!(r#"{{"op":"decodeRangePins","value":{pins}}}"#)), v(r#"[["p",{"id":"p","target":{"space":"world","position":[1,2,3]}}]]"#));
		assert_eq!(ask("motion.codec", &format!(r#"{{"op":"encodeRangePins","value":{pins}}}"#)), v(r#"[{"id":"p","target":{"space":"world","position":[1,2,3]}}]"#));
		assert_eq!(ask("motion.codec", r#"{"op":"decodeRangePinResiduals","value":[["p",[{"frame":2}]],[3,[]]]}"#), v(r#"[["p",[{"frame":2}]]]"#));
		assert_eq!(ask("motion.ikTracks", "{}"), v(r#"{"ik":["leftHand","rightHand","leftFoot","rightFoot"],"fk":["hips","spine","chest","neck","head","leftShoulder","rightShoulder"]}"#));
		let fix = r#"[{"frame":5,"tracks":{"head":{"q":[{"x":0,"y":0.7071067811865476,"z":0,"w":0.7071067811865476}],"baseQ":[{"x":0,"y":0,"z":0,"w":1}],"fix":{"id":"a"}}}}]"#;
		assert_eq!(ask("motion.fixDeltas", &format!(r#"{{"rows":{fix},"frame":5}}"#)), v(r#"{"Head":90}"#));
	}
}
