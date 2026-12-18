//! The cast's reads and the take timing edits the page's plain modules ask of the kernel (lane tr-cast), one synchronous
//! JSON call each over cc-pose's ports; the page's glue is `src/kernel/cast-kernel.js`:
//! - `cast.partColours` {}: part-colours.js `PART_COLOURS` (cc-gpu `part_colours`): { part, bones, hex, hue } each.
//! - `cast.promptSubjects` { characters, fallback? }: prompt-cast.js `promptSubjects` (cc-pose `prompt_cast`).
//! - `cast.readTake` { take, named }: take-read.js `readTake` (cc-pose `commands_elements_take_read`); `named` true or
//!   false.
//! - `cast.readCastTakes` { characters, named, motion? } and `cast.readStage` { stage, named }: `named` is the list
//!   of explicitly named ids. A live layer supplies the current takes before the cast is reduced for a read.
//! - `cast.withLiveTakes` { characters, motion }: `withLiveTakes`'s cast rows, or null where the JS answers the document
//!   as it is.
//! - `cast.redirect` { rows, frame, patch, hasTake }: cast-placement.js `redirect` (cc-pose `domains_cast_placement`):
//!   { key, patch } or null.
//! - `motion.timing` { action, args, take, ikKeys, frames }: commands/motion-timing.js's run (cc-pose
//!   `commands_motion_timing::run_timing`) on the layer's take descriptor and IK keys and the full take's frame count
//!   (null: no full take): { receipt, write: { take, ikKeys } | null, follow: { oldEnd, newEnd } | null }, or
//!   { refused: { code, message } }. `motion.timingDeclarations`: the five declarations, byte for byte the JS's.
//! - `lowvis.clipTrack` { clip, index }: src/lowvis/studio/take.js `clipTrack` (cc-told `studio::take`), rot and hips as
//!   number arrays (the page makes them Float32Arrays); `lowvis.middleBind` {}: take.js `MIDDLE_BIND`.
//! - `lowvis.attachOf` { clip, prop, poses }, `lowvis.eulerXYZ` { quat }, `lowvis.turnOnBone` { character, bone, quat }:
//!   src/lowvis/studio/attach.js (cc-told `studio::attach`); `poses` is poseAt(f) for every frame, [[x, y, z], [x, y, z, w]].
//!   `lowvis.attachTable` {}: attach.js `ATTACH_BONE_OF` (as [joint, bone] pairs, in its order) and `STILL`.
use cc_doc::json::Value;
use cc_pose::m::commands_elements_take_read as take_read;
use cc_pose::m::commands_motion_timing::{run_timing, timing_declarations, TimingPorts};
use cc_pose::m::motion3_compiler_skeleton::tval_of_json;
use cc_pose::m::motion3_take_edit::js;
use cc_pose::trace::{Res, TVal};

pub const METHODS: [&str; 15] = ["lowvis.attachTable", "lowvis.clipTrack", "lowvis.attachOf", "lowvis.eulerXYZ", "lowvis.turnOnBone", "lowvis.middleBind", "cast.partColours", "cast.promptSubjects", "cast.readTake", "cast.readCastTakes", "cast.readStage", "cast.withLiveTakes", "cast.redirect", "motion.timing", "motion.timingDeclarations"];

fn named_ids(params: &Value) -> Vec<Value> {
	params.get("named").and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default()
}

/// The layer a timing action reads and the writes it makes.
struct Layer {
	take: TVal,
	ik_keys: TVal,
	full: TVal,
	write: Option<(TVal, TVal)>,
	follow: Option<(f64, f64)>,
}

impl TimingPorts for Layer {
	// the page checks the character (shared.js characterOf) before it asks
	fn character_of(&mut self, _: &TVal) -> Res<()> {
		Ok(())
	}
	fn layer(&mut self, _: &TVal) -> TVal {
		js::obj(vec![("take", self.take.clone()), ("ikKeys", self.ik_keys.clone())])
	}
	fn full_motion(&mut self, _: &TVal) -> TVal {
		self.full.clone()
	}
	fn write_layer(&mut self, _: &TVal, take: TVal, ik_keys: TVal) {
		self.write = Some((take, ik_keys));
	}
	fn sync_timeline(&mut self, old_end: f64, new_end: f64) {
		self.follow = Some((old_end, new_end));
	}
}

fn timing(params: &Value) -> Value {
	let get = |k: &str| tval_of_json(params.get(k).unwrap_or(&Value::Null));
	let full = match params.get("frames") {
		Some(Value::Num(n)) => js::obj(vec![("frames", TVal::Num(*n))]),
		_ => TVal::Null,
	};
	let mut layer = Layer { take: get("take"), ik_keys: get("ikKeys"), full, write: None, follow: None };
	let action = params.get("action").and_then(Value::as_str).unwrap_or("");
	match run_timing(&mut layer, action, &get("args")) {
		Ok(receipt) => Value::obj(vec![
			("receipt", js::to_value(&receipt)),
			("write", layer.write.map(|(t, k)| Value::obj(vec![("take", js::to_value(&t)), ("ikKeys", js::to_value(&k))])).unwrap_or(Value::Null)),
			("follow", layer.follow.map(|(a, b)| Value::obj(vec![("oldEnd", Value::Num(a)), ("newEnd", Value::Num(b))])).unwrap_or(Value::Null)),
		]),
		Err(thrown) => Value::obj(vec![("refused", Value::obj(vec![("code", thrown.code.map(Value::Str).unwrap_or(Value::Null)), ("message", Value::Str(thrown.message))]))]),
	}
}

/// A cc-told value as JSON.stringify writes it: a typed array as its numbers, -0 as 0, a number that is not finite as
/// null, undefined fields left out.
fn plain(v: &cc_motion::js::JsVal) -> Value {
	use cc_motion::js::JsVal;
	let num = |n: f64| if n.is_finite() { Value::Num(if n == 0.0 { 0.0 } else { n }) } else { Value::Null };
	match v {
		JsVal::Num(n) => num(*n),
		JsVal::Bool(b) => Value::Bool(*b),
		JsVal::Str(s) => Value::Str(s.clone()),
		JsVal::Typed(_, x) => Value::Arr(x.iter().map(|n| num(*n)).collect()),
		JsVal::Arr(items) => Value::Arr(items.iter().map(plain).collect()),
		JsVal::Obj(fields) => Value::Obj(fields.iter().filter(|(_, x)| *x != JsVal::Undef).map(|(k, x)| (k.clone(), plain(x))).collect()),
		_ => Value::Null,
	}
}

fn js_of(v: &Value) -> cc_motion::js::JsVal {
	cc_motion::js::from_json(v, &|_, _, _| Vec::new())
}

fn floats(v: Option<&Value>) -> Vec<f64> {
	v.and_then(Value::as_arr).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default()
}

fn lowvis(method: &str, params: &Value) -> Result<Value, String> {
	use cc_told::studio::{attach, take};
	let null = Value::Null;
	let arg = |k: &str| params.get(k).unwrap_or(&null);
	let thrown = |e: cc_motion::types::Thrown| match e { cc_motion::types::Thrown::Refusal(m) | cc_motion::types::Thrown::Other(m) => m };
	match method {
		"lowvis.clipTrack" => Ok(plain(&take::clip_track(&js_of(arg("clip")), &js_of(arg("index"))).map_err(thrown)?)),
		"lowvis.attachTable" => Ok(Value::obj(vec![
			("bones", Value::Arr(attach::ATTACH_BONE_OF.iter().map(|(j, b)| Value::Arr(vec![Value::str(*j), Value::str(*b)])).collect())),
			("still", Value::obj(vec![("place", Value::Num(attach::STILL_PLACE)), ("turn", Value::Num(attach::STILL_TURN))])),
		])),
		"lowvis.middleBind" => {
			let side = |s: &str| take::xbot().iter().find(|b| b.name == format!("{s}HandMiddle1")).map(|b| Value::Arr(b.local.iter().map(|x| Value::Num(*x)).collect())).unwrap_or(Value::Null);
			Ok(Value::obj(vec![("Left", side("Left")), ("Right", side("Right"))]))
		}
		"lowvis.attachOf" => {
			let poses: Vec<([f64; 3], [f64; 4])> = arg("poses")
				.as_arr()
				.unwrap_or(&[])
				.iter()
				.map(|p| {
					let (a, b) = (floats(p.as_arr().and_then(|x| x.first())), floats(p.as_arr().and_then(|x| x.get(1))));
					let g = |x: &Vec<f64>, k: usize| x.get(k).copied().unwrap_or(f64::NAN);
					([g(&a, 0), g(&a, 1), g(&a, 2)], [g(&b, 0), g(&b, 1), g(&b, 2), g(&b, 3)])
				})
				.collect();
			let mut pose_at = |f: usize| poses.get(f).copied().unwrap_or(([f64::NAN; 3], [f64::NAN; 4]));
			Ok(plain(&attach::attach_of_with(&js_of(arg("clip")), &js_of(arg("prop")), &mut pose_at)))
		}
		"lowvis.eulerXYZ" => Ok(plain(&attach::euler_xyz(&js_of(arg("quat"))).map_err(thrown)?)),
		"lowvis.turnOnBone" => Ok(plain(&attach::turn_on_bone(&js_of(arg("character")), &js_of(arg("bone")), &js_of(arg("quat"))).map_err(thrown)?)),
		other => Err(format!("unknown method {other}")),
	}
}

/// One `cast.*`, `motion.timing*` or `lowvis.*` request, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	let null = Value::Null;
	let arg = |k: &str| params.get(k).unwrap_or(&null);
	if method.starts_with("lowvis.") {
		return lowvis(method, params);
	}
	match method {
		"cast.partColours" => Ok(Value::Arr(
			cc_gpu::part_colours::PART_COLOURS
				.iter()
				.map(|p| Value::obj(vec![("part", Value::str(p.part)), ("bones", Value::Arr(p.bones.iter().map(|b| Value::str(*b)).collect())), ("hex", Value::str(p.hex)), ("hue", p.hue.map(Value::Num).unwrap_or(Value::Null))]))
				.collect(),
		)),
		"cast.promptSubjects" => Ok(cc_pose::m::prompt_cast::prompt_subjects(arg("characters").as_arr().unwrap_or(&[]), params.get("fallback"))),
		"cast.readTake" => Ok(take_read::read_take(arg("take"), arg("named").as_bool() == Some(true))),
		"cast.readCastTakes" => {
			let ids = named_ids(params);
			let live = take_read::with_live_takes(params.get("characters"), params.get("motion"));
			Ok(take_read::read_cast_takes(live.as_ref().unwrap_or_else(|| arg("characters")), &|id| id.is_some_and(|id| ids.contains(id))))
		}
		"cast.readStage" => {
			let ids = named_ids(params);
			Ok(take_read::read_stage(arg("stage"), &|id| id.is_some_and(|id| ids.contains(id))))
		}
		"cast.withLiveTakes" => Ok(take_read::with_live_takes(params.get("characters"), params.get("motion")).unwrap_or(Value::Null)),
		"cast.redirect" => {
			let frame = arg("frame").as_f64().ok_or("frame must be a number")?;
			Ok(cc_pose::m::domains_cast_placement::redirect(arg("rows"), frame, arg("patch"), arg("hasTake").as_bool() == Some(true))
				.map(|r| Value::obj(vec![("key", r.key), ("patch", r.patch)]))
				.unwrap_or(Value::Null))
		}
		"motion.timing" => Ok(timing(params)),
		"motion.timingDeclarations" => Ok(Value::Arr(timing_declarations().iter().map(js::to_value).collect())),
		other => Err(format!("unknown method {other}")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn timing_cuts_and_refuses() {
		let take = parse(r#"{"studioTakeId":"t","source":{"spec":{"frames":20}}}"#).unwrap();
		let ask = |action: &str, args: &str| {
			let p = Value::obj(vec![("action", Value::str(action)), ("args", parse(args).unwrap()), ("take", take.clone()), ("ikKeys", parse(r#"[{"frame":15,"tracks":{}}]"#).unwrap()), ("frames", Value::Num(20.0))]);
			call("motion.timing", &p).unwrap()
		};
		let cut = ask("motion.cut", r#"{"characterId":"a","frame":10}"#);
		assert_eq!(cut.path(&["receipt", "summary"]).and_then(Value::as_str), Some("Cut motion segment"));
		assert_eq!(cut.path(&["receipt", "output", "frames"]).and_then(Value::as_f64), Some(20.0));
		assert_eq!(cut.path(&["receipt", "output", "segments"]).and_then(Value::as_arr).map(<[Value]>::len), Some(2));
		assert!(cut.path(&["write", "take", "edit"]).is_some());
		assert_eq!(cut.path(&["follow", "oldEnd"]).and_then(Value::as_f64), Some(19.0));
		let refused = ask("motion.cut", r#"{"characterId":"a","frame":0}"#);
		assert_eq!(refused.path(&["refused", "code"]).and_then(Value::as_str), Some("INVALID_RANGE"));
		let none = call("motion.timing", &parse(r#"{"action":"motion.cut","args":{"characterId":"a","frame":3},"take":null,"ikKeys":[],"frames":null}"#).unwrap()).unwrap();
		assert_eq!(none.path(&["refused", "message"]).and_then(Value::as_str), Some("Load a take for this character first."));
	}

	// expected values: src/lowvis/studio/attach.js and take.js run once in Node on the same inputs
	#[test]
	fn lowvis_clip_reads_as_the_js() {
		// JSON writes -0 as 0
		assert_eq!(call("lowvis.eulerXYZ", &parse(r#"{"quat":[0,0,0,1]}"#).unwrap()).unwrap().to_json(), r#"{"rotX":0,"rot":0,"rotZ":0}"#);
		let e = call("lowvis.eulerXYZ", &parse(r#"{"quat":[0.1,0.2,0.3,0.9273618495495703]}"#).unwrap()).unwrap();
		assert_eq!(e.to_json(), r#"{"rotX":4.160771,"rot":25.527531,"rotZ":34.909684}"#);
		let m = call("lowvis.middleBind", &Value::Null).unwrap();
		assert_eq!(m.get("Left").unwrap().to_json(), "[4.084735851900896e-7,-1.2926721325528698e-11,-0.00003164640698382836,0.9999999994991691]");
		// a clip of three frames: 17 joints in a row, the hips rising 1 cm a frame
		let (mut pos, mut quat) = (Vec::new(), Vec::new());
		for f in 0..3 {
			for j in 0..17 {
				pos.extend([0.01 * j as f64, 1.0 + 0.01 * f as f64, 0.0].map(Value::Num));
				quat.extend([0.0, 0.0, 0.0, 1.0].map(Value::Num));
			}
		}
		let character = Value::obj(vec![("id", Value::str("a")), ("pos", Value::Arr(pos)), ("quat", Value::Arr(quat))]);
		let clip = Value::obj(vec![("schema", Value::str("lowvis.clip.v1")), ("frameCount", Value::Num(3.0)), ("characters", Value::Arr(vec![character.clone()]))]);
		let t = call("lowvis.clipTrack", &Value::obj(vec![("clip", clip), ("index", Value::Num(0.0))])).unwrap();
		assert_eq!(t.get("bones").and_then(Value::as_arr).map(<[Value]>::len), Some(65));
		assert_eq!(t.get("rot").and_then(Value::as_arr).map(<[Value]>::len), Some(780));
		assert_eq!(t.get("hips").unwrap().to_json(), "[0,1,0,0,1.0099999904632568,0,0,1.0199999809265137,0]");
		let rot: Vec<f64> = t.get("rot").and_then(Value::as_arr).unwrap()[..8].iter().filter_map(Value::as_f64).collect();
		let want = [0.006458546034991741, 0.0, 0.0, 0.9999791383743286, -0.08015572279691696, -2.895132143935597e-24, -2.480680905136978e-7, 0.9967823624610901];
		assert!(rot.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-7), "{rot:?}");
		let turn = call("lowvis.turnOnBone", &Value::obj(vec![("character", character), ("bone", Value::str("rightHand")), ("quat", parse("[0,0,0,1]").unwrap())])).unwrap();
		let want = [0.49999991230703383, -0.5000002750229359, 0.4999997978778855, 0.5000000147920204];
		assert!(turn.as_arr().unwrap().iter().zip(want).all(|(a, b)| (a.as_f64().unwrap() - b).abs() < 1e-12), "{}", turn.to_json());
	}

	#[test]
	fn part_colours_are_the_table() {
		let p = call("cast.partColours", &Value::Null).unwrap();
		assert_eq!(p.as_arr().map(<[Value]>::len), Some(14));
		assert_eq!(p.as_arr().unwrap()[2].to_json(), r##"{"part":"leftUpperArm","bones":["LeftArm"],"hex":"#FFBB00","hue":44}"##);
		assert_eq!(p.as_arr().unwrap()[0].get("hue"), Some(&Value::Null));
	}

	#[test]
	fn declarations_are_five() {
		let d = call("motion.timingDeclarations", &Value::Null).unwrap();
		assert_eq!(d.as_arr().map(<[Value]>::len), Some(5));
		assert_eq!(d.as_arr().unwrap()[4].get("id").and_then(Value::as_str), Some("motion.resetTiming"));
	}
}
