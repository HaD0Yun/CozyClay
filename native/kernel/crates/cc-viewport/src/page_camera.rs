//! The page's rail schedule, rail head, screen box and made-card pose math (lane camera-rest), answered by the ports of
//! the JS modules the shot commands, the timeline, the playback sampler and the made cards called:
//! camera-rail-schedule.js (`cc_view::camera::camera_rail_schedule`), camera-rail-head.js
//! (`cc_view::camera::camera_rail_head`), camera-hold-body.js `screenBox` (`cc_view::camera::camera_hold_body`) and
//! made-pose.js (`cc_pose::made_pose`). One synchronous JSON call each, the answer in the shape the JS returned; the
//! page's glue is `src/kernel/page-camera.js`, whose exports keep the JS names.
//!
//! - `railSchedule.usable` { cameraRail }: `isRailUsable`, a boolean.
//! - `railSchedule.resolve` { railFollow, cameraRail, frameCount }: `resolveRailSchedule`, { kind, startFrame?,
//!   endFrame? }.
//! - `railSchedule.activeAt` { schedule, frame }: `activeAt`, a boolean.
//! - `railSchedule.owner` { followEnabled, railUsable, schedule, frame }: `railCameraOwner`, "none" | "rail" | "keys".
//! - `railSchedule.defaultRange` { frameCount }: `defaultRailRange`, { startFrame, endFrame } or null.
//! - `railSchedule.clampRange` { range, frameCount }: `clampRailRange`, { startFrame, endFrame } or null.
//! - `railSchedule.forNewGeometry` { existing, frameCount }: `railFollowForNewGeometry`, the kept range, the default
//!   range or null.
//! - `railHead.clone` { value }: `cloneRailHead`, a head or null.
//! - `railHead.craneMarkTurn` { point }: `craneMarkTurn`, { yawDeg?, pitchDeg? }.
//! - `railHead.turnAt` { crane, progress }: `railTurnAt`, { yawDeg, pitchDeg } or null.
//! - `railHead.handTurn` { shown, position, look, left }: `railHandTurn`, { hold, head? } or null.
//! - `railHead.shownPitchDeg` { camera, followPitchDeg }: `railShownPitchDeg`, a number.
//! - `railHead.toggleFollow` { head, shown }: `toggleRailHeadFollow`, a head or null.
//! - `holdBody.screenBox` { sample, points, tanV, aspect }: `screenBox`, { xMin, xMax, yMin, yMax } or null.
//! - `madePose.toRootFrame` { records }, `madePose.fromRootFrame` { records, position }: the poses
//!   ({ x, y, z, rotX, rot, rotZ }, one per record) that `toRootFrame` / `fromRootFrame` gave each record.
use cc_doc::json::Value;
use cc_view::camera::camera_hold_body::screen_box_of;
use cc_view::camera::camera_rail_head as head;
use cc_view::camera::camera_rail_schedule as sched;

pub const METHODS: [&str; 16] = [
	"railSchedule.usable",
	"railSchedule.resolve",
	"railSchedule.activeAt",
	"railSchedule.owner",
	"railSchedule.defaultRange",
	"railSchedule.clampRange",
	"railSchedule.forNewGeometry",
	"railHead.clone",
	"railHead.craneMarkTurn",
	"railHead.turnAt",
	"railHead.handTurn",
	"railHead.shownPitchDeg",
	"railHead.toggleFollow",
	"holdBody.screenBox",
	"madePose.toRootFrame",
	"madePose.fromRootFrame",
];

const NULL: Value = Value::Null;

fn arg<'a>(params: &'a Value, key: &str) -> &'a Value {
	params.get(key).unwrap_or(&NULL)
}
/// A number argument; NaN when missing or not a number (JSON has no NaN: a JS NaN arrives as null).
fn num(params: &Value, key: &str) -> f64 {
	params.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn yaw_pitch(v: &Value) -> (f64, f64) {
	(num(v, "yaw"), num(v, "pitch"))
}
fn records(params: &Value) -> Result<&[Value], String> {
	arg(params, "records").as_arr().ok_or_else(|| "madePose needs records (an array)".to_string())
}

pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	Ok(match method {
		"railSchedule.usable" => Value::Bool(sched::is_rail_usable(arg(params, "cameraRail"))),
		"railSchedule.resolve" => sched::schedule_value(sched::resolve_rail_schedule(arg(params, "railFollow"), arg(params, "cameraRail"), num(params, "frameCount"))),
		"railSchedule.activeAt" => Value::Bool(sched::active_at(sched::schedule_from_value(arg(params, "schedule")), num(params, "frame"))),
		"railSchedule.owner" => {
			// `followEnabled !== true`; `!railUsable` (the page passes a boolean)
			let follow = arg(params, "followEnabled") == &Value::Bool(true);
			let usable = arg(params, "railUsable") == &Value::Bool(true);
			Value::str(sched::owner_name(sched::rail_camera_owner(follow, usable, sched::schedule_from_value(arg(params, "schedule")), num(params, "frame"))))
		}
		"railSchedule.defaultRange" => sched::range_value(sched::default_rail_range(num(params, "frameCount"))),
		"railSchedule.clampRange" => sched::range_value(sched::clamp_rail_range(arg(params, "range"), num(params, "frameCount"))),
		"railSchedule.forNewGeometry" => sched::rail_follow_for_new_geometry(arg(params, "existing"), num(params, "frameCount")),
		"railHead.clone" => head::head_value(head::clone_rail_head(arg(params, "value"))),
		"railHead.craneMarkTurn" => head::crane_mark_turn_value(arg(params, "point")),
		"railHead.turnAt" => head::rail_turn_at_value(arg(params, "crane"), num(params, "progress")),
		"railHead.handTurn" => head::rail_hand_turn(arg(params, "shown"), arg(params, "position"), arg(params, "look"), arg(params, "left")),
		"railHead.shownPitchDeg" => {
			// the JS's default (0) for a missing follow pitch, and `+ null` reads as 0
			let follow = match params.get("followPitchDeg") {
				None | Some(Value::Null) => 0.0,
				Some(v) => v.as_f64().unwrap_or(f64::NAN),
			};
			head::rail_shown_pitch_deg(arg(params, "camera"), follow)
		}
		"railHead.toggleFollow" => head::head_value(head::toggle_rail_head_follow(arg(params, "head"), yaw_pitch(arg(params, "shown")))),
		"holdBody.screenBox" => {
			let sample = arg(params, "sample");
			let pos = arg(sample, "pos");
			let points: Vec<[f64; 3]> = arg(params, "points")
				.as_arr()
				.unwrap_or(&[])
				.iter()
				.map(|p| {
					let at = |i: usize| p.as_arr().and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(f64::NAN);
					[at(0), at(1), at(2)]
				})
				.collect();
			let (yaw, pitch) = yaw_pitch(sample);
			match screen_box_of([num(pos, "x"), num(pos, "y"), num(pos, "z")], yaw, pitch, &points, num(params, "tanV"), num(params, "aspect")) {
				Some([x_min, x_max, y_min, y_max]) => Value::obj(vec![("xMin", Value::Num(x_min)), ("xMax", Value::Num(x_max)), ("yMin", Value::Num(y_min)), ("yMax", Value::Num(y_max))]),
				None => Value::Null,
			}
		}
		"madePose.toRootFrame" => Value::Arr(cc_pose::made_pose::to_root_frame(records(params)?)?),
		"madePose.fromRootFrame" => Value::Arr(cc_pose::made_pose::from_root_frame(records(params)?, arg(params, "position"))?),
		_ => return Err(format!("unknown method {method}")),
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn ask(method: &str, params: &str) -> Value {
		call(method, &parse(params).unwrap()).unwrap()
	}

	#[test]
	fn answers_in_the_shapes_the_js_returned() {
		let rail = r#"[{"x":0,"z":0},{"x":2,"z":0}]"#;
		assert_eq!(ask("railSchedule.usable", &format!(r#"{{"cameraRail":{rail}}}"#)), Value::Bool(true));
		let schedule = ask("railSchedule.resolve", &format!(r#"{{"railFollow":null,"cameraRail":{rail},"frameCount":48}}"#));
		assert_eq!(schedule, parse(r#"{"kind":"legacy","startFrame":0,"endFrame":47}"#).unwrap());
		let owner = call("railSchedule.owner", &Value::obj(vec![("followEnabled", Value::Bool(true)), ("railUsable", Value::Bool(true)), ("schedule", schedule.clone()), ("frame", Value::Num(3.0))])).unwrap();
		assert_eq!(owner, Value::str("rail"));
		assert_eq!(call("railSchedule.activeAt", &Value::obj(vec![("schedule", schedule), ("frame", Value::Num(48.0))])).unwrap(), Value::Bool(false));
		assert_eq!(ask("railSchedule.activeAt", r#"{"schedule":{"kind":"none"}}"#), Value::Bool(false));
		assert_eq!(ask("railSchedule.defaultRange", r#"{"frameCount":20}"#), parse(r#"{"startFrame":0,"endFrame":19}"#).unwrap());
		assert_eq!(ask("railSchedule.clampRange", r#"{"range":{"startFrame":0,"endFrame":99},"frameCount":20}"#), parse(r#"{"startFrame":0,"endFrame":19}"#).unwrap());
		assert_eq!(ask("railSchedule.forNewGeometry", r#"{"existing":{"mode":"off"},"frameCount":5}"#), Value::Null);
		assert_eq!(ask("railHead.clone", r#"{"value":{"yawDeg":5}}"#), parse(r#"{"yawDeg":5,"pitchDeg":0}"#).unwrap());
		assert_eq!(ask("railHead.craneMarkTurn", r#"{"point":{"pitchDeg":-90}}"#), parse(r#"{"pitchDeg":-85}"#).unwrap());
		assert_eq!(ask("railHead.turnAt", r#"{"crane":null,"progress":0.5}"#), Value::Null);
		assert_eq!(ask("railHead.shownPitchDeg", r#"{"camera":{"head":{"yawDeg":0,"pitchDeg":2}}}"#), Value::Num(2.0));
		assert_eq!(ask("railHead.toggleFollow", r#"{"head":{"follow":false,"yawDeg":0,"pitchDeg":1},"shown":{"yaw":0,"pitch":0}}"#), Value::Null);
		// a camera at the origin looking down -z: a point straight ahead lands in the middle
		let b = ask("holdBody.screenBox", r#"{"sample":{"pos":{"x":0,"y":0,"z":0},"yaw":0,"pitch":0},"points":[[0,0,-2],[1,0,-2]],"tanV":0.5,"aspect":2}"#);
		assert_eq!(b, parse(r#"{"xMin":0,"xMax":0.5,"yMin":0,"yMax":0}"#).unwrap());
		assert_eq!(ask("holdBody.screenBox", r#"{"sample":{"pos":{"x":0,"y":0,"z":0},"yaw":0,"pitch":0},"points":[[0,0,2]],"tanV":0.5,"aspect":2}"#), Value::Null);
		let poses = ask("madePose.toRootFrame", r#"{"records":[{"x":1,"y":0,"z":1,"rot":0,"name":"a"}]}"#);
		assert_eq!(poses, parse(r#"[{"x":0,"y":0,"z":0,"rotX":0,"rot":0,"rotZ":0}]"#).unwrap());
		assert!(call("madePose.toRootFrame", &parse(r#"{"records":[]}"#).unwrap()).is_err());
	}
}
