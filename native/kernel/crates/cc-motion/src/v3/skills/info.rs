//! Port of `src/motion3/skills/info.js`. What each skill takes and does, for motion.describe { topic: "skills" } and the
//! expander (an arg not listed here is refused; a lenient reload ignores it): args (JSON Schema fragments), required
//! args, what must come before it (needs), how many frames it runs from f0 and what it adds to the spec. A test keeps the
//! names equal to SKILL_NAMES (index.rs). `tune` names the numeric args repair may nudge (arg -> one step) when a
//! near-limit QA group names the skill as its cause (repair-tune.js); the start value is the arg as sent, else its schema
//! default. `place` names the args that set where the body stands (arg -> one step, m): repair-tune.js steps them when
//! a GOAL group misses and this skill placed the body last. Every text here is model-read: the JS's words, as they are.
use super::host::Host;
use crate::v3::val::{num, strs};
use cc_doc::json::Value;
use std::sync::OnceLock;

/// `walkEnd(gen)`: the last frame of a walk (generator or walkTo): feet together 18 frames after the last step.
pub fn walk_end(gen: &Value) -> f64 {
	let f0 = num(gen.get("f0")).unwrap_or(f64::NAN);
	let steps = gen.get("steps").filter(|v| !v.is_null()).map(|v| v.as_f64().unwrap_or(f64::NAN)).unwrap_or(8.0);
	let period = gen.get("period").filter(|v| !v.is_null()).map(|v| v.as_f64().unwrap_or(f64::NAN)).unwrap_or(20.0);
	f0 + 16.0 + steps * period + 18.0
}

// schema/types.js's fragment makers: def(d, extra) = { ...extra, description: d }
fn def(d: Option<&str>, mut extra: Vec<(&str, Value)>) -> Value {
	if let Some(d) = d {
		extra.retain(|(k, _)| *k != "description");
		extra.push(("description", Value::str(d)));
	}
	Value::obj(extra)
}
fn with(base: Vec<(&'static str, Value)>, extra: Vec<(&'static str, Value)>) -> Vec<(&'static str, Value)> {
	let mut out = base;
	for (k, v) in extra {
		match out.iter_mut().find(|(n, _)| *n == k) {
			Some(e) => e.1 = v,
			None => out.push((k, v)),
		}
	}
	out
}
fn numt(d: Option<&str>, extra: Vec<(&'static str, Value)>) -> Value {
	def(d, with(vec![("type", Value::str("number"))], extra))
}
fn int(d: Option<&str>, extra: Vec<(&'static str, Value)>) -> Value {
	def(d, with(vec![("type", Value::str("integer"))], extra))
}
fn st(d: Option<&str>, extra: Vec<(&'static str, Value)>) -> Value {
	def(d, with(vec![("type", Value::str("string"))], extra))
}
fn side(d: &str) -> Value {
	def(Some(d), vec![("enum", strs(&["l", "r"]))])
}
fn rf(name: &str, d: &str) -> Value {
	def(Some(d), vec![("$ref", Value::str(format!("#/$defs/{name}")))])
}
fn xz(d: &str) -> Value {
	Value::obj(vec![("type", Value::str("array")), ("items", Value::obj(vec![("type", Value::str("number"))])), ("minItems", Value::Num(2.0)), ("maxItems", Value::Num(2.0)), ("description", Value::str(d))])
}
fn car_args(names: &[&str]) -> Vec<(String, Value)> {
	names
		.iter()
		.map(|n| (n.to_string(), st(Some(if *n == "car" { "car prefix: fills <car>_Seat_Driver, _Seat_Driver_Back, _Door_L/R, _Door_Handle, _Steering_Wheel" } else { "scene object id (overrides the car default)" }), vec![])))
		.collect()
}
fn o(fields: Vec<(&str, Value)>) -> Value {
	Value::obj(fields)
}
fn n(x: f64) -> Value {
	Value::Num(x)
}
fn s(x: &str) -> Value {
	Value::str(x)
}
fn args(list: Vec<(String, Value)>) -> Value {
	Value::Obj(list)
}
fn a(list: Vec<(&str, Value)>) -> Vec<(String, Value)> {
	list.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

/// `SKILL_INFO`, built once from the schema tables the host answers (WALK_FIELDS, WALK_TYPES, FINGER_PRESETS).
pub fn skill_info(host: &dyn Host) -> &'static Value {
	static INFO: OnceLock<Value> = OnceLock::new();
	INFO.get_or_init(|| build(host))
}

fn build(host: &dyn Host) -> Value {
	let walk_args: Vec<(String, Value)> = host.walk_fields().into_iter().filter(|f| f != "type" && f != "f0").map(|f| (f.clone(), host.walk_type(&f))).collect();
	let mut walk_to_args = a(vec![("to", xz("[x, z] world m: the heading turns toward it and the steps cover the distance (given steps, the stride or the step count and cadence is fitted to it in a natural gait, or the walk is refused)"))]);
	walk_to_args.extend(walk_args);
	let heading = o(vec![("oneOf", Value::Arr(vec![numt(None, vec![]), host.walk_type("heading")])), ("description", s("degrees: h1, or [h0, h1]"))]);
	match walk_to_args.iter_mut().find(|(k, _)| k == "heading") {
		Some(e) => e.1 = heading,
		None => walk_to_args.push(("heading".into(), heading)),
	}
	walk_to_args.push(("arrive".into(), int(Some("with to and no steps/period/step/swing: the frame to end by (feet together); the engine picks the cadence (observations.planned)"), vec![])));
	let mut sit_args = car_args(&["car", "seat", "seatBack", "wheel"]);
	sit_args.push(("offset".into(), {
		let mut r = rf("vec3", "hips from the seat top, seat frame");
		r.set("default", crate::v3::val::arr(&[0.0, 0.17, 0.02]));
		r
	}));
	sit_args.push(("floor".into(), numt(Some("floor y under the feet, m"), vec![])));
	let mut exit_args = car_args(&["car", "seat", "door", "handle"]);
	exit_args.push(("side".into(), side("driver door side, default l")));
	exit_args.push(("channel".into(), st(Some("the door hinge channel"), vec![("default", s("door"))])));
	let fingers = o(vec![("enum", strs(&host.finger_presets())), ("default", s("grip"))]);
	o(vec![
		(
			"standIdle",
			o(vec![
				("args", args(a(vec![("at", xz("[x, z] world m; default the root keyed before f0, else within reach of the next reachGrip's anchor (output.observations.placed); a stance in a body slides out of it")), ("heading", numt(Some("degrees (yaw); default the keyed yaw"), vec![])), ("until", int(Some("hold the pose to this frame"), vec![]))]))),
				("needs", s("args.at, or a root keyed before f0")),
				("frames", s("1 (to args.until when given)")),
				("adds", strs(&["keys: a standing pose, FK arms down"])),
				("example", o(vec![("f0", n(0.0)), ("args", o(vec![("at", crate::v3::val::arr(&[0.0, 0.0])), ("heading", n(0.0))]))])),
				("place", o(vec![("at", n(0.03))])),
			]),
		),
		(
			"walkTo",
			o(vec![
				("args", args(walk_to_args)),
				("needs", s("a standing pose keyed before f0")),
				("frames", s("16 + steps * period + 18")),
				("adds", strs(&["keys: a walk ending feet together"])),
				("example", o(vec![("f0", n(10.0)), ("args", o(vec![("to", crate::v3::val::arr(&[0.5, 1.5]))]))])),
				("tune", o(vec![("lift", n(0.01)), ("halfWidth", n(0.01)), ("firstStep", n(0.01)), ("step", n(0.01))])),
				("place", o(vec![("firstStep", n(0.03)), ("step", n(0.03))])),
			]),
		),
		(
			"reachGrip",
			o(vec![
				(
					"args",
					args(a(vec![
						("anchor", st(Some("not ending in _l/_r"), vec![])),
						("side", side("the hand")),
						("reach", int(Some("frames to reach"), vec![("default", n(20.0))])),
						("hold", int(Some("frames held"), vec![("default", n(22.0))])),
						("release", int(Some("frames to let go"), vec![("default", n(12.0))])),
						("elbow", rf("vec3", "pole")),
						("fingers", fingers),
						("define", o(vec![("type", s("object")), ("description", s("an inline anchor"))])),
						("orient", o(vec![("type", s("boolean")), ("description", s("false: no grip turn"))])),
					])),
				),
				("required", strs(&["anchor", "side"])),
				("needs", s("args.anchor in anchors or define")),
				("frames", s("reach + hold + release (54)")),
				("adds", strs(&["props.<anchor>Grip", "fits, checks.contacts: fingers on <anchor>", "checks.allow hand on its object", "keys: w_<anchor>_<side>, fingers_<side>, armw_<side>"])),
				("example", o(vec![("f0", n(10.0)), ("args", o(vec![("anchor", s("bar")), ("side", s("r")), ("define", o(vec![("kind", s("world")), ("p", crate::v3::val::arr(&[-0.2, 1.2, 0.33]))]))]))])),
				("tune", o(vec![("reach", n(2.0)), ("release", n(2.0))])),
			]),
		),
		(
			"sitInSeat",
			o(vec![
				("args", args(sit_args)),
				("needs", s("args.car or args.seat (a scene box)")),
				("frames", s("1")),
				("adds", strs(&["keys: seated, hands at the wheel", "checks.supports seat", "checks.allow seat, back, wheel"])),
				("example", o(vec![("f0", n(0.0)), ("args", o(vec![("car", s("Car"))]))])),
			]),
		),
		(
			"exitCar",
			o(vec![
				("args", args(exit_args)),
				("needs", s("seated in the car before f0 (sitInSeat); a car on the ground (seat base y 0.4)")),
				("frames", s("246")),
				("adds", strs(&["objects: door and handle hinges", "anchors handle, lthigh, rthigh", "props.grip", "fits, checks.contacts, checks.allow"])),
				("example", o(vec![("f0", n(0.0)), ("args", o(vec![("car", s("Car"))]))])),
			]),
		),
		(
			"flip",
			o(vec![
				(
					"args",
					args(a(vec![
						("kind", o(vec![("enum", strs(&["back", "front", "cartwheel"])), ("default", s("back")), ("description", s("a standing back or front tuck, or a cartwheel"))])),
						("travel", numt(Some("back/front: m along the heading at landing (default back -0.25, front 0.4)"), vec![])),
						("side", side("cartwheel: toward the character's l (default) or r")),
						("heading", numt(Some("degrees (yaw); default the keyed yaw"), vec![])),
					])),
				),
				("needs", s("a standing pose keyed before f0")),
				("frames", s("back/front 58 (one turn, the hips 0.5 m up); cartwheel 68")),
				(
					"adds",
					strs(&[
						"keys every frame: back/front crouch, push-off, a ballistic tucked flight turning the whole body (pitch to -360 back, +360 front) and a landing that stands up",
						"cartwheel: a side step, then the whole body rolls 360 like a wheel on the straddled legs and the arms overhead, the hands planted in turn",
						"whole-body pitch and roll take full turns in any key (no range); past 60 deg the knee and elbow poles and the feet turn with the body",
					]),
				),
				("example", o(vec![("f0", n(10.0)), ("args", o(vec![("kind", s("back"))]))])),
			]),
		),
		(
			"smokeCigarette",
			o(vec![
				(
					"args",
					args(a(vec![
						("until", int(Some("hold to this frame; default the last frame; under f0+264 the beats are paced to fit"), vec![])),
						(
							"kit",
							o(vec![
								("type", s("object")),
								(
									"properties",
									o(vec![
										("cig", st(Some("the cigarette kit's rootId (object.createKit)"), vec![])),
										("lighter", st(Some("the lighter kit's rootId"), vec![])),
										("exhale", st(Some("the exhale kit's rootId (or an effect): it follows the mouth"), vec![])),
									]),
								),
								("required", strs(&["cig", "lighter"])),
								("additionalProperties", Value::Bool(false)),
								("description", s("kits the skill carries and lights: it adds their spec.objects entries itself")),
							]),
						),
					])),
				),
				("needs", s("a stand or squat keyed before f0")),
				("frames", s("265 nominal; fits 199..264 by pacing")),
				("adds", strs(&["anchors lpocket, rpocket, hold, mouth, flame", "props cig, lighter", "channels cig_vis, lit_vis, flame_vis, ember_vis, exhale, ember", "checks contacts, orient, below, appear, mouthPoints"])),
				("example", o(vec![("f0", n(0.0)), ("args", o(vec![]))])),
			]),
		),
		(
			"hitReaction",
			o(vec![
				(
					"args",
					args(a(vec![
						("dir", xz("[x, z] the way the body is thrown")),
						("from", st(Some("or what hits it: object:<id> | person:<id> (thrown away from it)"), vec![])),
						("speed", numt(Some("launch speed, m/s (a shove 2, a car at 30 km/h about 8)"), vec![("default", n(4.0)), ("exclusiveMinimum", n(0.0))])),
						("land", o(vec![("enum", strs(&["back", "front"])), ("description", s("default: back when hit from the front"))])),
					])),
				),
				("needs", s("a pose; dir or from")),
				("frames", s("~40")),
				("adds", strs(&["keys: thrown to rest"])),
				("example", o(vec![("f0", n(10.0)), ("args", o(vec![("dir", crate::v3::val::arr(&[0.0, -1.0])), ("speed", n(3.0))]))])),
			]),
		),
		(
			"throwObject",
			o(vec![
				(
					"args",
					args(a(vec![
						("object", st(Some("the carried object's id (objects.<id>.prop on the hand's prop)"), vec![])),
						("side", side("the throwing hand (default r)")),
						("to", o(vec![("type", s("array")), ("items", o(vec![("type", s("number"))])), ("minItems", n(3.0)), ("maxItems", n(3.0)), ("description", s("[x, y, z] world m: where it lands"))])),
						("arc", o(vec![("enum", strs(&["low", "high"])), ("description", s("launch angle: low 20 deg, high 50 deg (default low)"))])),
					])),
				),
				("required", strs(&["object", "to"])),
				("needs", s("the object in that hand (its objects entry on the hand's prop)")),
				("frames", s("24 (wind-up, swing, release at f0+18, follow-through)")),
				("adds", strs(&["keys: wind-up, swing, follow-through", "objects.<id>: release and fall { v: \"hand\" } when the entry leaves them out", "goals: <id> lands at the target"])),
				("example", o(vec![("f0", n(40.0)), ("args", o(vec![("object", s("ball")), ("to", crate::v3::val::arr(&[0.0, 0.0, 5.0]))]))])),
			]),
		),
		(
			"catchObject",
			o(vec![
				(
					"args",
					args(a(vec![
						("object", st(Some("the flying object's id (objects.<id>.fall { at, v })"), vec![])),
						("side", o(vec![("enum", strs(&["r", "both"])), ("description", s("the right hand, or both (a thing over 1 kg takes both)"))])),
					])),
				),
				("required", strs(&["object"])),
				("needs", s("the object flying: objects.<id>.fall { at, v }")),
				("frames", s("to the catch (the first frame in reach, at least 10 from f0) + 14")),
				("adds", strs(&["keys: reach, close, give with it", "objects.<id>: prop, grab, grasp when the entry leaves them out", "props.<id>Catch"])),
				("example", o(vec![("f0", n(0.0)), ("args", o(vec![("object", s("ball"))]))])),
			]),
		),
	])
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn walk_ends_feet_together() {
		assert_eq!(walk_end(&cc_doc::json::parse(r#"{"f0":10}"#).unwrap()), 10.0 + 16.0 + 160.0 + 18.0);
		assert_eq!(walk_end(&cc_doc::json::parse(r#"{"f0":0,"steps":3,"period":12}"#).unwrap()), 70.0);
	}

	#[test]
	fn fragments_as_types_js_makes_them() {
		assert_eq!(int(Some("frames to reach"), vec![("default", n(20.0))]).to_json(), r#"{"type":"integer","default":20,"description":"frames to reach"}"#);
		assert_eq!(rf("vec3", "pole").to_json(), r##"{"$ref":"#/$defs/vec3","description":"pole"}"##);
		assert_eq!(side("the hand").to_json(), r#"{"enum":["l","r"],"description":"the hand"}"#);
	}
}
