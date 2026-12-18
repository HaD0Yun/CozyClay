//! A lowvis clip in the Studio, answered by the kernel (lane lowvis-page): cc-told's ports of src/lowvis/studio/*.js,
//! one synchronous JSON call each; the page's and the sidecar's glue is `src/kernel/lowvis-studio.js`. Values cross in
//! the kernel's tagged JSON (cc-motion js.rs `to_json` / `from_json`: typed arrays, Map, Set, undefined, NaN), so an
//! answer has the shape the JS function answered.
//! - `lowvis.install` { clip, options, answers } and `lowvis.addStandIn` { prop, motion, answers }: install.js
//!   `installClip` and `addStandIn` (cc-told `studio::install`). They run editor actions, which the host runs: each call
//!   runs the install from the start with the receipts the host gave so far (`answers`, in order; null or false: the
//!   Studio refused that step) and answers { step: { action, args } }, the next action to run, or { done: <result> }.
//! - `lowvis.standInOf` { prop }, `lowvis.placeSetLater` { before, id, known }: install.js.
//! - `lowvis.studioScene` { describe, options }: scene.js `studioScene` (`given` as a list of ids).
//! - `lowvis.studioTables` {}: scene.js POINT, parts.js MAX_PARTS.
//! - `lowvis.contacts` { fn, args }: contacts.js `frameOf`, `contactsOf`, `auxOf`, `probesOf`, `contactLine`, `gapsOf`,
//!   `gapLine` by name, args as the JS takes them.
//! - `lowvis.parts` { fn, args }: parts.js `mergeParts`, `propParts`, `atCentre`.
//! - `lowvis.lines` { fn, args }: line-objects.js `lineSegments`, `lineBoxes`; `studioLines` answers the rows it took
//!   as their indices in `rows` (`taken`), which the glue makes the Set of those rows.
//! - `lowvis.figure` { fn, args }: figure.js `lookBody`, `bodyScale`, `standingHeight` (args [character, drawn,
//!   launched]), `scaleRoom`, `scaleOf`, `takeScaleOf`, `carriedOver`, `lookClash`; the host passes its launched look.
//! - `lowvis.clipUsable` { clip }, `lowvis.clipFrame` { clip }: clip-load.js (the viewer's clip check, lowvis_viewer.rs).
use cc_doc::json::Value;
use cc_motion::js::{from_json, to_json, JsVal};
use cc_motion::types::{Res, Thrown};
use cc_told::studio::{contacts, figure, install, line_objects, parts, scene};

pub const METHODS: [&str; 12] = ["lowvis.install", "lowvis.addStandIn", "lowvis.standInOf", "lowvis.placeSetLater", "lowvis.studioScene", "lowvis.studioTables", "lowvis.contacts", "lowvis.parts", "lowvis.lines", "lowvis.figure", "lowvis.clipUsable", "lowvis.clipFrame"];

fn js_of(v: &Value) -> JsVal {
	from_json(v, &|_, _, _| Vec::new())
}

fn message(e: Thrown) -> String {
	match e {
		Thrown::Refusal(m) | Thrown::Other(m) => m,
	}
}

fn out(r: Res<JsVal>) -> Result<Value, String> {
	r.map(|v| to_json(&v)).map_err(message)
}

/// Runs `f` with an action runner that answers from `answers` in order; the first action past them is the step.
fn drive(answers: &[Value], f: impl FnOnce(&mut install::Run) -> JsVal) -> Value {
	let mut next = 0;
	let mut step: Option<(String, JsVal)> = None;
	let result = {
		let mut run = |action: &str, args: JsVal| -> Option<JsVal> {
			if step.is_some() {
				return None;
			}
			match answers.get(next) {
				Some(answer) => {
					next += 1;
					Some(js_of(answer)).filter(|a| !a.is_nullish())
				}
				None => {
					step = Some((action.to_string(), args));
					None
				}
			}
		};
		f(&mut run)
	};
	match step {
		Some((action, args)) => Value::obj(vec![("step", Value::obj(vec![("action", Value::str(action)), ("args", to_json(&args))]))]),
		None => Value::obj(vec![("done", to_json(&result))]),
	}
}

/// The JS function's arguments: `args` as a list, undefined past its end.
struct Args(Vec<JsVal>);
impl Args {
	fn of(params: &Value) -> Args {
		Args(params.get("args").map(js_of).and_then(|v| v.arr().map(<[JsVal]>::to_vec)).unwrap_or_default())
	}
	fn at(&self, i: usize) -> &JsVal {
		self.0.get(i).unwrap_or(&JsVal::Undef)
	}
}

fn name(params: &Value) -> &str {
	params.get("fn").and_then(Value::as_str).unwrap_or("")
}

fn contacts_call(params: &Value) -> Result<Value, String> {
	let a = Args::of(params);
	out(match name(params) {
		"frameOf" => contacts::frame_of(a.at(0), a.at(1)),
		"contactsOf" => contacts::contacts_of(a.at(0), a.at(1), a.at(2)),
		"auxOf" => contacts::aux_of(a.at(0), a.at(1), a.at(2)),
		"probesOf" => contacts::probes_of(a.at(0), a.at(1), a.at(2), a.at(3)),
		"contactLine" => contacts::contact_line(a.at(0), a.at(1)),
		"gapsOf" => contacts::gaps_of(a.at(0), a.at(1), a.at(2)),
		"gapLine" => contacts::gap_line(a.at(0), a.at(1)),
		other => return Err(format!("contacts.js has no function {other}")),
	})
}

fn parts_call(params: &Value) -> Result<Value, String> {
	let a = Args::of(params);
	out(match name(params) {
		"mergeParts" => parts::merge_parts(a.at(0), a.at(1)),
		"propParts" => parts::prop_parts(a.at(0), a.at(1)),
		"atCentre" => parts::at_centre(a.at(0), a.at(1)),
		other => return Err(format!("parts.js has no function {other}")),
	})
}

fn lines_call(params: &Value) -> Result<Value, String> {
	let a = Args::of(params);
	out(match name(params) {
		"lineSegments" => line_objects::line_segments(a.at(0), a.at(1)),
		"lineBoxes" => line_objects::line_boxes(a.at(0), a.at(1), a.at(2)),
		"studioLines" => {
			let rows = a.at(0).arr().map(<[JsVal]>::to_vec).unwrap_or_default();
			let lines = a.at(1);
			let find = |id: &str| -> Option<JsVal> {
				match lines {
					JsVal::Map(m) => m.iter().find(|(k, _)| k.str() == Some(id)).map(|(_, v)| v.clone()),
					_ => None,
				}
			};
			let (props, ids, taken) = line_objects::studio_lines_of(&rows, &find);
			Ok(JsVal::object(vec![("props".into(), JsVal::array(props)), ("ids".into(), ids), ("taken".into(), JsVal::array(taken.iter().map(|&i| JsVal::Num(i as f64)).collect()))]))
		}
		other => return Err(format!("line-objects.js has no function {other}")),
	})
}

fn figure_call(params: &Value) -> Result<Value, String> {
	let a = Args::of(params);
	out(match name(params) {
		"lookBody" => figure::look_body(a.at(0)),
		"bodyScale" => figure::body_scale(a.at(0), a.at(1)),
		"standingHeight" => figure::standing_height_in(a.at(0), a.at(1), a.at(2)),
		"scaleRoom" => figure::scale_room(a.at(0), a.at(1), a.at(2)),
		"scaleOf" => figure::scale_of(a.at(0), a.at(1)),
		"takeScaleOf" => figure::take_scale_of(a.at(0), a.at(1), a.at(2)),
		"carriedOver" => figure::carried_over(a.at(0), a.at(1), a.at(2)),
		"lookClash" => figure::look_clash(a.at(0), a.at(1)),
		other => return Err(format!("figure.js has no function {other}")),
	})
}

/// Math.min / Math.max as the JS takes them: NaN when either is NaN.
fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}
fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

fn floats(v: Option<&Value>) -> Vec<f64> {
	v.and_then(Value::as_arr).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default()
}

/// clip-load.js `clipFrame(clip)`: { target: { x, y, z }, radius }, the box round every joint of every frame and each
/// prop's sphere (not below the floor).
pub fn clip_frame(clip: &Value) -> Value {
	let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	let mut expand = |p: [f64; 3]| {
		for k in 0..3 {
			min[k] = js_min(min[k], p[k]);
			max[k] = js_max(max[k], p[k]);
		}
	};
	let none: &[Value] = &[];
	for c in clip.get("characters").and_then(Value::as_arr).unwrap_or(none) {
		for p in floats(c.get("pos")).chunks_exact(3) {
			expand([p[0], p[1], p[2]]);
		}
	}
	for p in clip.get("props").and_then(Value::as_arr).unwrap_or(none) {
		let size = floats(p.get("size"));
		let r = size.iter().map(|v| v * v).sum::<f64>().sqrt() / 2.0;
		for q in floats(p.get("pos")).chunks_exact(3) {
			expand([q[0] - r, js_max(0.0, q[1] - r), q[2] - r]);
			expand([q[0] + r, q[1] + r, q[2] + r]);
		}
	}
	let empty = (0..3).any(|k| max[k] < min[k]);
	let centre: [f64; 3] = if empty { [0.0; 3] } else { [0, 1, 2].map(|k| (min[k] + max[k]) * 0.5) };
	let size: [f64; 3] = if empty { [0.0; 3] } else { [0, 1, 2].map(|k| max[k] - min[k]) };
	let length = (size[0] * size[0] + size[1] * size[1] + size[2] * size[2]).sqrt();
	let num = |n: f64| if n.is_finite() { Value::Num(n) } else { Value::Null };
	Value::obj(vec![("target", Value::obj(vec![("x", num(centre[0])), ("y", num(centre[1])), ("z", num(centre[2]))])), ("radius", num(js_max(1.0, length / 2.0)))])
}

/// font.js `paintLabel` over cc-told font.rs: `options` as the JS takes them ({ scale = 2, pad = 2, color = [255, 255,
/// 255], background = [16, 16, 16], alpha = 0.72, bottomUp = true }); answers the strip { x, y, width, height }.
pub fn paint_label(data: &mut [u8], width: usize, height: usize, x: f64, y: f64, text: &str, options: &Value) -> Value {
	use cc_told::font::Style;
	let base = Style::default();
	let num = |k: &str| options.get(k).and_then(Value::as_f64);
	let rgb = |k: &str, d: [f64; 3]| {
		let v = floats(options.get(k));
		if v.len() >= 3 { [v[0], v[1], v[2]] } else { d }
	};
	let style = Style {
		scale: num("scale").map(|v| v as i64).unwrap_or(base.scale),
		pad: num("pad").map(|v| v as i64).unwrap_or(base.pad),
		color: rgb("color", base.color),
		background: rgb("background", base.background),
		alpha: num("alpha").unwrap_or(base.alpha),
		bottom_up: options.get("bottomUp").map(|v| *v != Value::Bool(false) && *v != Value::Null).unwrap_or(base.bottom_up),
	};
	let strip = cc_told::font::paint_label(data, width, height, x as i64, y as i64, text, &style);
	Value::obj(vec![("x", Value::Num(strip.x as f64)), ("y", Value::Num(strip.y as f64)), ("width", Value::Num(strip.width as f64)), ("height", Value::Num(strip.height as f64))])
}

/// A tagged value as plain JSON: a typed array as its numbers, a number that is not finite as null, undefined fields
/// left out (the viewer's clip readers take plain arrays).
fn plain(v: &JsVal) -> Value {
	let num = |n: f64| if n.is_finite() { Value::Num(n) } else { Value::Null };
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

/// One `lowvis.*` studio request, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	let null = Value::Null;
	let arg = |k: &str| js_of(params.get(k).unwrap_or(&null));
	let answers = params.get("answers").and_then(Value::as_arr).unwrap_or(&[]);
	match method {
		"lowvis.install" => {
			let (clip, options) = (arg("clip"), arg("options"));
			Ok(drive(answers, |run| install::install_clip_v(&clip, run, &options)))
		}
		"lowvis.addStandIn" => {
			let (prop, motion) = (arg("prop"), arg("motion"));
			let motion = if motion.is_nullish() { None } else { Some(cc_told::studio::scene::jsx::js_string(&motion)) };
			Ok(drive(answers, |run| install::add_stand_in_v(&prop, run, motion.as_deref()).unwrap_or(JsVal::Null)))
		}
		"lowvis.standInOf" => out(install::stand_in_of(&arg("prop"))),
		"lowvis.placeSetLater" => out(install::place_set_later(&arg("before"), &arg("id"), &arg("known"))),
		"lowvis.studioScene" => out(scene::studio_scene(&arg("describe"), &arg("options"))),
		"lowvis.studioTables" => Ok(Value::obj(vec![("point", Value::Num(scene::POINT)), ("maxParts", Value::Num(parts::MAX_PARTS as f64))])),
		"lowvis.contacts" => contacts_call(params),
		"lowvis.parts" => parts_call(params),
		"lowvis.lines" => lines_call(params),
		"lowvis.figure" => figure_call(params),
		"lowvis.clipUsable" => Ok(Value::Bool(crate::lowvis_viewer::clip_usable(&plain(&arg("clip"))))),
		"lowvis.clipFrame" => Ok(clip_frame(&plain(&arg("clip")))),
		other => Err(format!("unknown method {other}")),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn parse(text: &str) -> Value {
		cc_doc::json::parse(text).unwrap()
	}

	/// A clip of one character standing still at [1, 0, 2] for 2 frames, and one moving box carried by nobody.
	fn clip() -> String {
		let frames = 2;
		let pos: Vec<String> = (0..frames * 17).flat_map(|_| ["1".to_string(), "0.9".to_string(), "2".to_string()]).collect();
		let quat: Vec<String> = (0..frames * 17).flat_map(|_| ["0", "0", "0", "1"].map(String::from)).collect();
		format!(
			r#"{{"schema":"lowvis.clip.v1","fps":24,"frameCount":{frames},"characters":[{{"id":"a","pos":[{}],"quat":[{}]}}],"props":[{{"id":"box","size":[0.4,0.4,0.4],"pos":[0,0.2,0,0.5,0.2,0],"quat":[0,0,0,1,0,0,0,1]}}]}}"#,
			pos.join(","),
			quat.join(",")
		)
	}

	#[test]
	fn the_install_asks_for_each_step_and_ends_with_the_result() {
		let clip = clip();
		// the box is made first (a sculpt, as its box is 0.4 m tall), then the character, then its take
		let first = call("lowvis.install", &parse(&format!(r#"{{"clip":{clip},"options":{{}},"answers":[]}}"#))).unwrap();
		let step = first.get("step").unwrap();
		assert_eq!(step.get("action").and_then(Value::as_str), Some("object.sculpt"));
		assert_eq!(step.get("args").and_then(|a| a.get("name")).and_then(Value::as_str), Some("box"));
		let second = call("lowvis.install", &parse(&format!(r#"{{"clip":{clip},"options":{{}},"answers":[{{"affectedIds":["obj-1"]}}]}}"#))).unwrap();
		let step = second.get("step").unwrap();
		assert_eq!(step.get("action").and_then(Value::as_str), Some("character.add"));
		assert_eq!(step.get("args").and_then(|a| a.get("character")).and_then(|c| c.get("id")).and_then(Value::as_str), Some("lowvis-a"));
		let third = call("lowvis.install", &parse(&format!(r#"{{"clip":{clip},"options":{{}},"answers":[{{"affectedIds":["obj-1"]}},{{"ok":true}}]}}"#))).unwrap();
		assert_eq!(third.get("step").and_then(|s| s.get("action")).and_then(Value::as_str), Some("motion.v4.install"));
		let done = call("lowvis.install", &parse(&format!(r#"{{"clip":{clip},"options":{{}},"answers":[{{"affectedIds":["obj-1"]}},{{"ok":true}},{{"ok":true}}]}}"#))).unwrap();
		let result = done.get("done").unwrap();
		assert_eq!(result.get("ok"), Some(&Value::Bool(true)));
		assert_eq!(result.get("placed").and_then(|p| p.get("box")).and_then(Value::as_str), Some("obj-1"));
		assert_eq!(result.get("moving").and_then(Value::as_arr).map(<[Value]>::len), Some(1));
	}

	#[test]
	fn a_refused_step_stops_the_install() {
		let clip = clip();
		let done = call("lowvis.install", &parse(&format!(r#"{{"clip":{clip},"options":{{}},"answers":[null]}}"#))).unwrap();
		let result = done.get("done").unwrap();
		assert_eq!(result.get("ok"), Some(&Value::Bool(false)));
		assert_eq!(result.get("objectIds").and_then(Value::as_arr).map(<[Value]>::len), Some(0));
	}

	#[test]
	fn a_stand_in_under_5_cm_is_a_scaled_cube() {
		let prop = r#"{"id":"plate","size":[0.3,0.02,0.3],"pos":[0,0.01,0],"quat":[0,0,0,1]}"#;
		let first = call("lowvis.addStandIn", &parse(&format!(r#"{{"prop":{prop},"answers":[]}}"#))).unwrap();
		assert_eq!(first.get("step").and_then(|s| s.get("action")).and_then(Value::as_str), Some("object.add"));
		let second = call("lowvis.addStandIn", &parse(&format!(r#"{{"prop":{prop},"answers":[{{"affectedIds":["c1"]}}]}}"#))).unwrap();
		let patch = second.get("step").and_then(|s| s.get("args")).and_then(|a| a.get("patch")).unwrap();
		assert_eq!(patch.get("scaleY").and_then(Value::as_f64), Some(0.02));
		let done = call("lowvis.addStandIn", &parse(&format!(r#"{{"prop":{prop},"answers":[{{"affectedIds":["c1"]}},true]}}"#))).unwrap();
		assert_eq!(done.get("done").and_then(Value::as_str), Some("c1"));
	}

	#[test]
	fn the_clip_frame_holds_every_joint_and_prop() {
		let frame = call("lowvis.clipFrame", &parse(&clip())).unwrap_or(Value::Null);
		// the call reads params.clip: the whole clip as params has none
		assert_eq!(frame.get("radius").and_then(Value::as_f64), Some(1.0));
		let frame = call("lowvis.clipFrame", &parse(&format!(r#"{{"clip":{}}}"#, clip()))).unwrap();
		// the box's sphere has radius r: x from -r to 1 (the joints), y from 0 to 0.9, z from -r to 2
		let r = 0.48f64.sqrt() / 2.0;
		let target = frame.get("target").unwrap();
		assert!((target.get("x").and_then(Value::as_f64).unwrap() - (1.0 - r) / 2.0).abs() < 1e-9);
		assert!((target.get("y").and_then(Value::as_f64).unwrap() - 0.45).abs() < 1e-9);
		assert!((target.get("z").and_then(Value::as_f64).unwrap() - (2.0 - r) / 2.0).abs() < 1e-9);
		let half = ((1.0 + r).powi(2) + 0.81 + (2.0 + r).powi(2)).sqrt() / 2.0;
		assert!((frame.get("radius").and_then(Value::as_f64).unwrap() - half).abs() < 1e-9);
		assert_eq!(call("lowvis.clipUsable", &parse(&format!(r#"{{"clip":{}}}"#, clip()))).unwrap(), Value::Bool(true));
	}

	#[test]
	fn figure_reads_take_the_launched_look() {
		let rig = r#"{"model":"x-bot-tpose","scale":1}"#;
		let scale = call("lowvis.figure", &parse(&format!(r#"{{"fn":"bodyScale","args":[{rig},"cube"]}}"#))).unwrap();
		assert_eq!(scale.as_f64(), Some(0.943));
		let block = call("lowvis.figure", &parse(&format!(r#"{{"fn":"bodyScale","args":[{rig},null]}}"#))).unwrap();
		assert_eq!(block.as_f64(), Some(1.0));
		// drawn in the box look, of the block look's body: 1.8104 m
		let tall = call("lowvis.figure", &parse(&format!(r#"{{"fn":"standingHeight","args":[{rig},"box",null]}}"#))).unwrap();
		assert_eq!(tall.as_f64(), Some(1.81));
		let of = call("lowvis.figure", &parse(r#"{"fn":"scaleOf","args":[0.9,0.943]}"#)).unwrap();
		assert_eq!(of.as_f64(), Some(0.954401));
	}

	#[test]
	fn a_label_paints_its_strip_and_nothing_else() {
		// "1" at (1, 1), scale 1, pad 1 on a 12 x 12 image, rows top first: a strip 7 x 9 (a glyph 5 wide and 7 high, 1 pad round it)
		let (w, h) = (12usize, 12usize);
		let mut data = vec![0u8; w * h * 4];
		let strip = paint_label(&mut data, w, h, 1.0, 1.0, "1", &parse(r#"{"scale":1,"pad":1,"bottomUp":false}"#));
		assert_eq!(strip.get("width").and_then(Value::as_f64), Some(7.0));
		assert_eq!(strip.get("height").and_then(Value::as_f64), Some(9.0));
		assert_eq!(data[3], 0, "the corner outside the strip stays");
		assert_eq!(data[(w + 1) * 4 + 3], 255, "the strip is opaque");
		// the glyph "1" has its top row 0b00100: pixel (2 + 2, 2) is white
		assert_eq!(data[(2 * w + 4) * 4], 255);
	}

	#[test]
	fn studio_lines_answers_the_rows_it_took() {
		let rows: Vec<String> = (0..4).map(|k| format!(r#"{{"id":"o{k}","name":"rope~0{k}","x":{k},"y":0,"z":0,"height":0.02,"scaleY":1,"scaleX":1,"footprint":{{"width":0.27}}}}"#)).collect();
		let r = call("lowvis.lines", &parse(&format!(r#"{{"fn":"studioLines","args":[[{}],{{"$":"map","v":[]}}]}}"#, rows.join(",")))).unwrap();
		assert_eq!(r.get("taken").and_then(Value::as_arr).map(<[Value]>::len), Some(4));
		assert_eq!(r.get("props").and_then(Value::as_arr).and_then(|p| p.first()).and_then(|p| p.get("id")).and_then(Value::as_str), Some("rope"));
	}
}
