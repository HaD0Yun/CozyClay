//! The held framing's reads of installed takes and a raw take's compile result (cc-motion v3 bound `subjects`,
//! `raw_out`). `motion.v3.<name>` methods (motion_v3.rs passes these names here):
//!
//!   heldCamera { ...heldSubjects, sampleFrames, opts, cam? } -> { result, span? }, or null without subjects.
//!                                         Fit if cam is omitted, otherwise check it. Keep poses in the kernel.
//!   heldSubjects { subjects: [{ character, take }], records, frameCount, requireAll?, fps?, sampleFrames? }
//!                                          -> shot-held.js compiledSubjects' merged out as data: { characters: [ids],
//!                                             model, f0, frames: [[P]...], boxes: [{ id: box | null }...] }, or null.
//!                                             character: the row (x, y, z, rot, scale, model, bodyScale: figure.js);
//!                                             take: its installed take (null: none; its rot and hips are not read)
//!   rawCompile { take, records }           -> literal.js rawCompile: { out: { f0, frames, boxes, spec, fps, frameCount },
//!                                             timeline: [], qa: { groups: [] }, expanded } for a take whose spec carries
//!                                             raw, else null; a raw track that does not fit its rig is refused with the
//!                                             JS's words (RAW_TRACK_INVALID: ...)
//!   fitHeld { subjects, frames, opts, records?, solids? }
//!                                          -> shot-framing.js fitHeld over heldSubjects' data: { eye, lookAt, chosen,
//!                                             lensFactor, hidden, outOfFrame } | null | { $needs: [[id, box, eye, p]...] }
//!   heldIssues { subjects, cam: { eye, lookAt }, frames, opts: { tanV, aspect }, records?, solids? }
//!                                          -> shot-framing.js heldIssues: { hidden, outOfFrame } | { $needs }
//! Studio sends records. Callers with custom solids can answer `$needs` with { ids, hits } as before.
use std::rc::Rc;

use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_motion::v3;
use cc_view::camera::{camera_travel::travel_span_value, sightline::Subjects};
use crate::motion_solids::RecordSolids;
use cc_motion::v3::bound::subjects::{self, compiled_subjects_at, Subject};
use cc_motion::v3::bound::Ports;
use cc_motion::v3::edit_vals::{get, truthy};

fn invalid(message: impl Into<String>, path: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, message).at_path(path)
}

fn list<'a>(params: &'a Value, key: &str) -> &'a [Value] {
	params.get(key).and_then(Value::as_arr).unwrap_or(&[])
}

/// A method of this module by its name, or None when the name is not one of them.
pub fn call(name: &str, params: &Value) -> Option<KernelResult<Value>> {
	Some(match name {
		"heldSubjects" => compile(params).map(|out| out.map_or(Value::Null, |o| o.to_value())),
		"heldCamera" => frame_installed(params),
		"rawCompile" => raw_compile(params),
		"fitHeld" | "heldIssues" => held_camera(name, params),
		_ => return None,
	})
}

fn held_camera(name: &str, params: &Value) -> KernelResult<Value> {
	let out = get(params, "subjects");
	let frames = get(params, "frames");
	let opts = get(params, "opts");
	let cam = get(params, "cam");
	if let Some(records) = params.get("records").and_then(Value::as_arr) {
		let solids = RecordSolids::of(records)?;
		let list = solids.list();
		return Ok(if name == "fitHeld" {
			subjects::fit_held_with_solids(out, frames, opts, &list)
		} else {
			subjects::held_issues_with_solids(out, cam, frames, opts, &list)
		});
	}
	let answers = get(params, "solids");
	Ok(if name == "fitHeld" { subjects::fit_held_value(out, frames, opts, answers) } else { subjects::held_issues_value(out, cam, frames, opts, answers) })
}

fn compile(params: &Value) -> KernelResult<Option<subjects::SubjectsOut>> {
	compile_rows(params, list(params, "subjects"))
}

fn compile_rows(params: &Value, rows: &[Value]) -> KernelResult<Option<subjects::SubjectsOut>> {
	// the compiler's neighbouring modules for this thread (motion_compile.rs installs the same)
	v3::compiler::seam::install(Rc::new(Ports));
	let subjects: Vec<Subject> = rows.iter().map(|s| Subject { character: get(s, "character"), take: get(s, "take") }).collect();
	let frame_count = params.get("frameCount").and_then(Value::as_f64).filter(|f| *f >= 0.0).unwrap_or(0.0) as usize;
	let fps = params.get("fps").and_then(Value::as_f64).unwrap_or(24.0);
	compiled_subjects_at(&subjects, list(params, "records"), frame_count, truthy(get(params, "requireAll")), fps, params.get("sampleFrames")).map_err(|e| invalid(e, "$.params.subjects"))
}

/// A held shot only needs the answer and, on a miss, the travel extent.
fn frame_installed(params: &Value) -> KernelResult<Value> {
	let frames = get(params, "sampleFrames");
	let opts = get(params, "opts");
	let rows = list(params, "subjects");
	let (focus, foreground) = if let Some(side) = opts.get("shoulderSide") {
		if rows.len() != 2 || params.get("cam").is_some() || !matches!(side.as_f64(), Some(1.0 | -1.0)) {
			return Err(invalid("A shoulder shot needs a subject, a foreground and a side (+1 or -1).", "$.params.opts.shoulderSide"));
		}
		rows.split_at(1)
	} else {
		rows.split_at(rows.len())
	};
	let Some(out) = compile_rows(params, focus)? else { return Ok(Value::Null) };
	let solids = RecordSolids::of(list(params, "records"))?;
	let result = match params.get("cam") {
		Some(cam) => subjects::check_compiled(&out, cam, frames, opts, &solids.list()),
		None if !foreground.is_empty() => {
			let Some(near) = compile_rows(params, foreground)? else { return Ok(Value::Null) };
			subjects::fit_over_shoulder(&out, &near, frames, opts, &solids.list())
		}
		None => subjects::fit_compiled(&out, frames, opts, &solids.list()),
	};
	let missed = !list(&result, "hidden").is_empty() || !list(&result, "outOfFrame").is_empty();
	let mut answer = Value::obj(vec![("result", result)]);
	if missed {
		let path = Subjects {
			frames: out.frames.iter().map(|s| s.p.iter().map(|p| p.unwrap_or([f64::NAN; 3])).collect()).collect(),
			..Default::default()
		};
		let samples = list(params, "sampleFrames").iter().filter_map(Value::as_f64).collect::<Vec<_>>();
		answer.set("span", travel_span_value(&path, &samples));
	}
	Ok(answer)
}

fn raw_compile(params: &Value) -> KernelResult<Value> {
	let out = v3::bound::raw_out::raw_compile(get(params, "take"), list(params, "records")).map_err(|e| invalid(e, "$.params.take.spec.raw"))?;
	Ok(out.map_or(Value::Null, |o| {
		let out = o.to_value();
		let expanded = get(&out, "spec").clone();
		Value::obj(vec![("out", out), ("timeline", Value::Arr(Vec::new())), ("qa", Value::obj(vec![("groups", Value::Arr(Vec::new()))])), ("expanded", expanded)])
	}))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn the_methods_answer_by_name() {
		assert!(call("noSuchMethod", &Value::Null).is_none());
		let none = call("heldSubjects", &parse(r#"{"subjects":[],"records":[],"frameCount":4}"#).unwrap()).unwrap().unwrap();
		assert!(none.is_null());
		let take = parse(r#"{"take":{"rig":"x-bot-tpose","spec":{"keys":[]}},"records":[]}"#).unwrap();
		assert!(call("rawCompile", &take).unwrap().unwrap().is_null());
		let bad = parse(r#"{"take":{"rig":"x-bot-tpose","spec":{"raw":{"schema":"x"}}},"records":[]}"#).unwrap();
		let e = call("rawCompile", &bad).unwrap().unwrap_err();
		assert!(e.message.starts_with("RAW_TRACK_INVALID: schema must be"), "{}", e.message);
		let issues = call("heldIssues", &parse(r#"{"subjects":{"frames":[[[0,1,0]]],"boxes":[{}]},"cam":{"eye":[0,1,5],"lookAt":[0,1,0]},"frames":[0],"opts":{"tanV":0.4,"aspect":1.5}}"#).unwrap()).unwrap().unwrap();
		assert_eq!(issues.to_json(), r#"{"hidden":[],"outOfFrame":[]}"#);
	}

	#[test]
	fn held_checks_use_the_drawn_solid_without_page_round_trips() {
		let mut p = parse(r#"{
			"subjects":{"frames":[[[0,1,0]]],"boxes":[{"ball":{"pos":[0,0,2],"R":[[1,0,0],[0,1,0],[0,0,1]],"half":[1,1,1]}}]},
			"frames":[0],"cam":{"eye":[0,1,5],"lookAt":[0,1,0]},"opts":{"tanV":0.4,"aspect":1.5}
		}"#).unwrap();
		let mut ball = parse(r#"{"id":"ball","renderer":"sphere","footprint":{"width":2,"depth":2},"height":2}"#).unwrap();
		p.set("records", Value::Arr(vec![ball.clone()]));
		let issues = |p: &Value| call("heldIssues", p).unwrap().unwrap().to_json();
		assert_eq!(issues(&p), r#"{"hidden":[0],"outOfFrame":[]}"#);
		ball.set("material", Value::str("glass"));
		p.set("records", Value::Arr(vec![ball]));
		assert_eq!(issues(&p), r#"{"hidden":[],"outOfFrame":[]}"#);
	}

	#[test]
	fn held_subjects_compiles_an_installed_take() {
		let spec = r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":8,"flow":false,"keys":[{"f":0,"set":{"root":[0,1,0]}}]}"#;
		let p = parse(&format!(
			r#"{{"subjects":[{{"character":{{"id":"a","model":"x-bot-tpose","x":1,"y":0,"z":0,"rot":0,"bodyScale":1}},"take":{{"schema":"cozyclay.take.v3","rig":"x-bot-tpose","spec":{spec},"placement":{{"position":[0,0,0],"yaw":0}}}}}}],"records":[],"frameCount":12,"requireAll":true}}"#
		))
		.unwrap();
		let out = call("heldSubjects", &p).unwrap().unwrap();
		assert_eq!(get(&out, "characters").to_json(), r#"["a"]"#);
		assert_eq!(get(&out, "frames").as_arr().map(<[Value]>::len), Some(12));
		assert_eq!(get(&out, "boxes").as_arr().map(<[Value]>::len), Some(12));
		let mut sampled = p;
		sampled.set("sampleFrames", parse("[2,7,11]").unwrap());
		let sparse = call("heldSubjects", &sampled).unwrap().unwrap();
		let opts = parse(r#"{"asked":0,"fraction":0.41,"tanV":0.42,"levelShare":0.9,"aspect":1.78,"fixedLens":true}"#).unwrap();
		sampled.set("opts", opts.clone());
		let fitted = call("heldCamera", &sampled).unwrap().unwrap();
		assert_eq!(get(&fitted, "result"), &subjects::fit_held_with_solids(&sparse, get(&sampled, "sampleFrames"), &opts, &[]));
		assert!(fitted.get("span").is_none());
		let away = parse(r#"{"eye":[0,1,3],"lookAt":[0,1,4]}"#).unwrap();
		sampled.set("cam", away.clone());
		let checked = call("heldCamera", &sampled).unwrap().unwrap();
		assert_eq!(get(&checked, "result"), &subjects::held_issues_with_solids(&sparse, &away, get(&sampled, "sampleFrames"), &opts, &[]));
		assert_eq!(get(&checked, "span"), &travel_span_value(&Subjects::from_value(&sparse), &[2.0, 7.0, 11.0]));
		let frames = get(&sparse, "frames").as_arr().unwrap();
		assert_eq!(frames.len(), 12);
		for (i, row) in frames.iter().enumerate() {
			if [2, 7, 11].contains(&i) {
				assert_eq!(row, &get(&out, "frames").as_arr().unwrap()[i]);
			} else {
				assert_eq!(row.as_arr().unwrap().len(), 0);
			}
		}
	}
}
