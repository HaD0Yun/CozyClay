//! Port of `src/commands/motion-timing.js` (59 lines at 7ce50923), lane pose-take: the timing actions on an
//! installed take (take-edit.js): cut it into segments, play a segment faster or slower, drop one, trim the ends, or
//! restore the full take. The compiled take stays as it is; the edit rides its descriptor. IK keys pinned to timeline
//! frames move with the poses they address. The declarations' labels and descriptions are text a model reads: they
//! are the JS's, byte for byte.
use super::motion3_take_edit::{self as take_edit, js};
use crate::trace::{self, Call, Res, Thrown, TVal};

const SEGMENTS: &str = "The receipt output lists the segments ({ id, sourceStart, sourceEnd, speed, timelineStart, timelineEnd }) and the new frame count.";

fn s(v: &str) -> TVal {
	TVal::Str(v.into())
}
fn id_schema() -> TVal {
	js::obj(vec![("type", s("string")), ("minLength", TVal::Num(1.0))])
}
fn frame_schema() -> TVal {
	js::obj(vec![("type", s("integer")), ("minimum", TVal::Num(0.0))])
}

/// `timing(actionId, label, description, properties)`: one action declaration.
fn timing(action_id: &str, label: &str, description: String, properties: Vec<(&str, TVal)>) -> TVal {
	let mut props = vec![("characterId".to_string(), id_schema())];
	props.extend(properties.iter().map(|(k, v)| (k.to_string(), v.clone())));
	let mut required = vec![s("characterId")];
	required.extend(properties.iter().map(|(k, _)| s(k)));
	js::obj(vec![
		("id", s(action_id)),
		("label", s(label)),
		("description", TVal::Str(description)),
		("kind", s("mutation")),
		("undoDomain", s("motion")),
		("input", js::obj(vec![("type", s("object")), ("properties", TVal::Obj(props)), ("required", TVal::Arr(required)), ("additionalProperties", TVal::Bool(false))])),
	])
}

/// `timingDeclarations`: motion.cut, motion.setSegmentSpeed, motion.removeSegment, motion.trim, motion.resetTiming.
pub fn timing_declarations() -> Vec<TVal> {
	vec![
		timing("motion.cut", "Cut motion segment", format!("Cut the installed take into two segments at a timeline frame, so each part can get its own speed. {SEGMENTS}"), vec![("frame", frame_schema())]),
		timing(
			"motion.setSegmentSpeed",
			"Set segment speed",
			format!("Play one segment faster or slower: 0.1-4 in 0.1 steps (0.5 = half-speed slow motion, 2 = double speed). The timeline grows or shrinks with it. {SEGMENTS}"),
			vec![("segmentId", id_schema()), ("speed", js::obj(vec![("type", s("number")), ("minimum", TVal::Num(0.1)), ("maximum", TVal::Num(4.0))]))],
		),
		timing("motion.removeSegment", "Remove motion segment", format!("Drop one segment from the take; the rest close the gap. {SEGMENTS}"), vec![("segmentId", id_schema())]),
		timing("motion.trim", "Trim motion", format!("Keep timeline frames start..end (inclusive) of the take. {SEGMENTS}"), vec![("start", frame_schema()), ("end", frame_schema())]),
		timing("motion.resetTiming", "Restore full take timing", format!("Undo every cut, speed change and trim: the take plays as compiled. {SEGMENTS}"), vec![]),
	]
}

/// commands/shared.js `fail(code, message)`: a StudioProtocolError.
fn fail(code: &str, message: String) -> Thrown {
	Thrown { name: "StudioProtocolError".into(), message, code: Some(code.into()) }
}

/// `withEdit(take, edit, frames)`: the take descriptor with this edit; an identity edit leaves no key.
fn with_edit(take: &TVal, edit: &TVal, frames: f64) -> TVal {
	let mut next = js::copy(take);
	js::del(&mut next, "edit");
	if !take_edit::is_identity_edit(edit, frames) {
		js::set(&mut next, "edit", edit.clone());
	}
	next
}

/// `nextEdit(action, edit, args, frames)`: the edit the action makes; None where the JS hands the same edit back.
fn next_edit(action: &str, edit: &TVal, args: &TVal, frames: f64) -> Res<Option<TVal>> {
	let segment_id = args.get("segmentId");
	let known = || -> Res<()> {
		if js::arr(edit).iter().any(|seg| seg.get("id") == segment_id) {
			return Ok(());
		}
		let ids: Vec<String> = js::arr(edit).iter().map(|seg| js::text(seg.get("id"))).collect();
		Err(fail("INVALID_ARGUMENT", format!("No segment {}; segments: {}.", js::text(segment_id), ids.join(", "))))
	};
	match action {
		"motion.cut" => match take_edit::split_take_edit(edit, args.get("frame").num()) {
			Some(next) => Ok(Some(next)),
			None => Err(fail("INVALID_RANGE", format!("Frame {} is not inside a segment (0 < frame < {}, not on a segment start).", js::text(args.get("frame")), js::num_text(take_edit::take_edit_duration(edit))))),
		},
		"motion.setSegmentSpeed" => {
			known()?;
			take_edit::set_segment_speed(edit, segment_id, args.get("speed").num()).map(Some)
		}
		"motion.removeSegment" => {
			known()?;
			if js::arr(edit).len() > 1 {
				Ok(take_edit::remove_segment(edit, segment_id))
			} else {
				Err(fail("INVALID_ARGUMENT", "Use motion.clear to remove the last segment.".into()))
			}
		}
		"motion.trim" => take_edit::trim_take_edit(edit, args.get("start"), args.get("end")).map(Some).map_err(|e| fail("INVALID_RANGE", e.message)),
		_ => take_edit::create_take_edit(frames).map(Some),
	}
}

/// timeline-extent.js `shotsFollowingTake(shots, oldEnd, newEnd)`: a shot that ended with the take ends with it again.
pub fn shots_following_take(shots: &TVal, old_end: f64, new_end: f64) -> TVal {
	if old_end == new_end {
		return shots.clone();
	}
	TVal::Arr(
		js::arr(shots)
			.iter()
			.map(|shot| {
				if shot.get("endFrame") == &TVal::Num(old_end) {
					let mut s = js::copy(shot);
					js::set(&mut s, "endFrame", TVal::Num(shot.get("startFrame").num().max(new_end)));
					s
				} else {
					shot.clone()
				}
			})
			.collect(),
	)
}

/// What a timing action reads and writes of the Studio (the ports registerTiming is handed).
pub trait TimingPorts {
	/// shared.js `characterOf(ports, id)`: refuses an unknown character.
	fn character_of(&mut self, character_id: &TVal) -> Res<()>;
	/// The motion owner's layer (`layer(characterId)`): { take, ikKeys, ... }.
	fn layer(&mut self, character_id: &TVal) -> TVal;
	/// `fullMotionFor(characterId)`: the full (unedited) installed take, or Null.
	fn full_motion(&mut self, character_id: &TVal) -> TVal;
	/// `writeLayer(characterId, { take, ikKeys })`.
	fn write_layer(&mut self, character_id: &TVal, take: TVal, ik_keys: TVal);
	/// The cast's `syncTimeline(shots => shotsFollowingTake(shots, old_end, new_end))`, when the cast has one.
	fn sync_timeline(&mut self, old_end: f64, new_end: f64);
}

/// One timing action's `run(args)`: the receipt { affectedIds, summary, output: { frames, segments } }.
pub fn run_timing(ports: &mut dyn TimingPorts, action: &str, args: &TVal) -> Res<TVal> {
	let declarations = timing_declarations();
	let declaration = declarations.iter().find(|d| d.get("id") == &TVal::Str(action.into())).ok_or_else(|| fail("UNKNOWN_ACTION", format!("Unknown action {action}.")))?;
	let character_id = args.get("characterId");
	ports.character_of(character_id)?;
	let row = ports.layer(character_id);
	let full = ports.full_motion(character_id);
	if !row.get("take").truthy() || !full.truthy() {
		return Err(fail("TARGET_NOT_READY", "Load a take for this character first.".into()));
	}
	let frames = full.get("frames").num();
	let previous = if row.get("take").get("edit").is_nullish() { take_edit::create_take_edit(frames)? } else { row.get("take").get("edit").clone() };
	let next = next_edit(action, &previous, args, frames)?;
	let edit = next.clone().unwrap_or_else(|| previous.clone());
	if next.is_some() {
		let ik_keys = take_edit::remap_frame_keys(row.get("ikKeys"), &previous, &edit)?;
		ports.write_layer(character_id, with_edit(row.get("take"), &edit, frames), ik_keys);
		// a shot that ended with the take ends with it again, so the timeline length follows the take both ways
		ports.sync_timeline(take_edit::take_edit_duration(&previous) - 1.0, take_edit::take_edit_duration(&edit) - 1.0);
	}
	Ok(js::obj(vec![
		("affectedIds", TVal::Arr(vec![character_id.clone()])),
		("summary", declaration.get("label").clone()),
		("output", js::obj(vec![("frames", TVal::Num(take_edit::take_edit_duration(&edit))), ("segments", take_edit::take_edit_layout(&edit))])),
	]))
}

/// `registerTiming(registry, ports, available)` in its traced form: a JS registry is not callable here; the kernel
/// registers with `register_timing_with`. Undefined, as the JS answers.
pub fn register_timing(_registry: &TVal, _ports: &TVal, _available: &TVal) -> TVal {
	TVal::Undef
}

/// `registerTiming`: each declaration handed to `register` (the action's run is `run_timing` with its id).
pub fn register_timing_with(register: &mut dyn FnMut(TVal)) {
	for declaration in timing_declarations() {
		register(declaration);
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[("registerTiming", |_c: &mut Call| -> Res<TVal> {
	let mut count = 0;
	register_timing_with(&mut |_| count += 1);
	Ok(register_timing(_c.arg(0), _c.arg(1), _c.arg(2)))
})];

#[cfg(test)]
mod tests {
	/// Prints the declarations as JSON (compared byte for byte with the JS's in the lane's notes).
	#[test]
	fn declarations_json() {
		let all = super::timing_declarations();
		println!("DECLARATIONS {}", super::js::to_value(&crate::trace::TVal::Arr(all)).to_json());
	}

	/// The actions' run on generated takes, edits, IK keys and arguments, against the JS's receipts, refusals, writes
	/// and synced shots (made by the review's timing-runs.mjs):
	///   CC_POSE_TIMING_RUNS=<timing-runs.json> cargo test -j 2 -p cc-pose --lib timing_runs -- --nocapture
	#[test]
	fn timing_runs() {
		use super::*;
		use cc_doc::json::{self, Value};
		let Some(path) = std::env::var_os("CC_POSE_TIMING_RUNS") else { return };
		let val = js::from_case;
		struct Mock {
			layer: TVal,
			full: TVal,
			probe: TVal,
			calls: Vec<TVal>,
		}
		impl TimingPorts for Mock {
			fn character_of(&mut self, id: &TVal) -> Res<()> {
				if id == &TVal::Str("c1".into()) {
					Ok(())
				} else {
					Err(fail("STALE_TARGET", format!("Character {} is not in this scene.", js::text(id))))
				}
			}
			fn layer(&mut self, _: &TVal) -> TVal {
				self.layer.clone()
			}
			fn full_motion(&mut self, _: &TVal) -> TVal {
				self.full.clone()
			}
			fn write_layer(&mut self, id: &TVal, take: TVal, ik_keys: TVal) {
				self.calls.push(TVal::Arr(vec![TVal::Str("write".into()), id.clone(), take, ik_keys]));
			}
			fn sync_timeline(&mut self, old_end: f64, new_end: f64) {
				self.calls.push(TVal::Arr(vec![TVal::Str("sync".into()), shots_following_take(&self.probe, old_end, new_end)]));
			}
		}
		let doc = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let probe = val(doc.get("probe").unwrap());
		let (mut same, mut differ) = (0, Vec::new());
		for (i, c) in doc.get("cases").and_then(Value::as_arr).unwrap().iter().enumerate() {
			let g = |k: &str| val(c.get(k).unwrap());
			let mut mock = Mock { layer: js::obj(vec![("take", g("take")), ("ikKeys", g("ikKeys"))]), full: g("full"), probe: probe.clone(), calls: Vec::new() };
			let got = run_timing(&mut mock, g("action").str(), &g("args"));
			let want = g("result");
			let ok_result = match (&got, want.get("thrown")) {
				(Err(e), TVal::Obj(_)) => {
					let t = want.get("thrown");
					e.name == t.get("name").str() && e.message == t.get("message").str() && e.code.as_deref() == if t.get("code").is_nullish() { None } else { Some(t.get("code").str()) }
				}
				(Ok(r), TVal::Undef) => crate::trace::same(want.get("ret"), r).is_none(),
				_ => false,
			};
			let ok_calls = crate::trace::same(&g("calls"), &TVal::Arr(mock.calls.clone())).map(|d| format!("{d:?}"));
			if ok_result && ok_calls.is_none() {
				same += 1;
			} else {
				differ.push(format!("case {i} {}: result ok {ok_result}, calls {ok_calls:?}, got {got:?}", g("action").str()));
			}
		}
		println!("timing runs: {same} same, {} differ", differ.len());
		for d in differ.iter().take(10) {
			println!("  {d}");
		}
		assert!(differ.is_empty());
	}
}
