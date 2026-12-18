//! schema/types.js. JSON Schema 2020-12 fragments for the fields of each table in fields.rs, keyed by the field name.
//! describe walks the field lists and looks each field up here. Shared shapes are $refs into DEFS.

use cc_doc::Value;

use super::fields::{OBJECT_KEY_FIELDS, REF_KINDS};
use crate::v3::fix::ext::{capsules, carry_grasps, CONVENTION_POLE, CONVENTION_YAW, GRASPS, QA_LIMITS, SPRING};

type F = Vec<(&'static str, Value)>;

fn o(fields: F) -> Value {
	Value::obj(fields)
}
fn st(x: &str) -> Value {
	Value::str(x)
}
fn nm(x: f64) -> Value {
	Value::num(x)
}
fn strs(v: &[&str]) -> Value {
	Value::Arr(v.iter().map(|s| st(s)).collect())
}

/// def(d, extra): extra's fields, then the description.
fn def(d: Option<&str>, mut extra: F) -> Value {
	if let Some(d) = d.filter(|d| !d.is_empty()) {
		extra.push(("description", st(d)));
	}
	o(extra)
}
fn typed(t: &str, d: Option<&str>, extra: F) -> Value {
	let mut f: F = vec![("type", st(t))];
	f.extend(extra);
	def(d, f)
}
pub fn num(d: Option<&str>, extra: F) -> Value {
	typed("number", d, extra)
}
pub fn int(d: Option<&str>, extra: F) -> Value {
	typed("integer", d, extra)
}
pub fn str_(d: Option<&str>, extra: F) -> Value {
	typed("string", d, extra)
}
fn bool_(d: Option<&str>, extra: F) -> Value {
	typed("boolean", d, extra)
}
pub fn ref_(name: &str, d: Option<&str>) -> Value {
	def(d, vec![("$ref", st(&format!("#/$defs/{name}")))])
}
pub fn side(d: Option<&str>) -> Value {
	def(d, vec![("enum", strs(&["l", "r"]))])
}
fn pair(items: Value, d: Option<&str>) -> Value {
	def(d, vec![("type", st("array")), ("prefixItems", Value::Arr(vec![items.clone(), items])), ("minItems", nm(2.0)), ("maxItems", nm(2.0))])
}
fn reff(name: &str) -> Value {
	o(vec![("$ref", st(&format!("#/$defs/{name}")))])
}

pub fn defs() -> Value {
	let parts: Vec<String> = capsules().into_iter().map(|c| c.0).collect();
	o(vec![
		("vec3", o(vec![("type", st("array")), ("items", o(vec![("type", st("number"))])), ("minItems", nm(3.0)), ("maxItems", nm(3.0))])),
		("frameSpan", o(vec![("type", st("array")), ("items", o(vec![("type", st("integer")), ("minimum", nm(0.0))])), ("minItems", nm(2.0)), ("maxItems", nm(2.0)), ("description", st("[f0, f1] inclusive"))])),
		("ref", o(vec![("type", st("string")), ("pattern", st(&format!("^({}):.+$", REF_KINDS.join("|")))), ("description", st("a point ref (topic refs)"))])),
		("checkRef", o(vec![("type", st("string")), ("pattern", st("^(joint|prop|anchor):.+$")), ("description", st("joint:<Bone> | prop:<prop>.<point> | anchor:<name>"))])),
		("part", o(vec![("type", st("string")), ("description", st(&format!("a body capsule: {}; allow matches a prefix (hand = hand_l and hand_r)", parts.join(", "))))])),
		("when", o(vec![("oneOf", Value::Arr(vec![o(vec![("type", st("string")), ("description", st("a weight channel: active where it is > 0.99"))]), reff("frameSpan")]))])),
	])
}

pub fn key_types() -> Value {
	o(vec![
		("f", int(Some("frame"), vec![("minimum", nm(0.0))])),
		("set", o(vec![("type", st("object")), ("description", st("{ channel: value } (topic channels)"))])),
		("step", o(vec![("type", st("array")), ("items", o(vec![("type", st("string"))])), ("description", st("channels that jump at f instead of easing in"))])),
		("src", str_(Some("written by the skills expander; leave it out"), vec![])),
	])
}

pub fn use_types() -> Value {
	o(vec![
		("skill", str_(Some("a skill name (topic skills)"), vec![])),
		("args", o(vec![("type", st("object")), ("description", st("the skill's args (topic skills with name)"))])),
		("f0", int(Some("first frame"), vec![("minimum", nm(0.0))])),
	])
}

pub fn walk_types() -> Value {
	o(vec![
		("type", o(vec![("const", st("walk"))])),
		("f0", int(Some("first frame; needs a standing pose keyed before it"), vec![("minimum", nm(0.0))])),
		("steps", int(Some("footsteps"), vec![("minimum", nm(1.0)), ("default", nm(8.0))])),
		("step", num(Some("stride, m"), vec![("default", nm(0.5))])),
		("period", int(Some("frames per step"), vec![("default", nm(20.0))])),
		("swing", int(Some("frames a foot is in the air"), vec![("default", nm(14.0))])),
		("halfWidth", num(Some("feet half-width, m"), vec![("default", nm(0.08))])),
		("lift", num(Some("foot lift, m"), vec![("default", nm(0.08))])),
		("heading", pair(o(vec![("type", st("number"))]), Some(&format!("[h0, h1] degrees; {CONVENTION_YAW}")))),
		("turnDistance", num(Some("m walked while the heading turns h0 -> h1"), vec![("default", nm(0.4))])),
		("pelvisHigh", num(Some("hips offset over the stance foot, m"), vec![])),
		("pelvisLow", num(Some("hips offset at double support, m"), vec![])),
		("firstStep", num(Some("first stride, m"), vec![("default", nm(0.4))])),
		("armSwing", num(Some("degrees"), vec![("default", nm(14.0))])),
		(
			"vary",
			num(Some("0..2, uneven steps as people walk (build-up, slow stop, left/right, turns) around the averages above; 0 = every step period frames, step m"), vec![("default", nm(1.0)), ("minimum", nm(0.0)), ("maximum", nm(2.0))]),
		),
	])
}

pub fn spec_types() -> Value {
	let falsy_or_object = || o(vec![("oneOf", Value::Arr(vec![o(vec![("const", Value::Bool(false))]), o(vec![("type", st("object"))])]))]);
	o(vec![
		("schema", o(vec![("const", st("cozyclay.motion-spec.v1"))])),
		("fps", o(vec![("const", nm(24.0))])),
		(
			"frames",
			o(vec![(
				"oneOf",
				Value::Arr(vec![
					int(None, vec![("minimum", nm(1.0)), ("maximum", nm(20000.0))]),
					o(vec![("const", st("auto")), ("description", st("the last skill end, generator end or key f, plus 1 (open values at their upper bound); the stored spec keeps the number"))]),
				]),
			)]),
		),
		("label", str_(Some("a short name for the take"), vec![])),
		("keys", o(vec![("type", st("array")), ("items", reff("key"))])),
		("anchors", o(vec![("type", st("object")), ("description", st("name -> anchor (topic anchors)"))])),
		("props", o(vec![("type", st("object")), ("description", st("name -> held prop (topic props)"))])),
		("fits", o(vec![("type", st("array")), ("description", st("topic props"))])),
		("objects", o(vec![("type", st("object")), ("description", st("scene object id -> hinge, carry, switch, follow or free (topic objects)"))])),
		("generators", o(vec![("type", st("array")), ("items", reff("walk"))])),
		("checks", o(vec![("type", st("object")), ("description", st("topic checks"))])),
		("fix", o(vec![("oneOf", Value::Arr(vec![o(vec![("const", Value::Bool(false))]), o(vec![("type", st("object"))])])), ("description", st("topic fix"))])),
		("use", o(vec![("type", st("array")), ("items", reff("use"))])),
		("channels", o(vec![("type", st("array")), ("items", o(vec![("type", st("string"))])), ("description", st("extra numeric channels your keys set"))])),
		("detourRadius", num(Some("m; a hand moving between targets arcs around the torso this far out"), vec![("default", nm(0.25))])),
		(
			"search",
			o(vec![
				("type", st("object")),
				("properties", o(vec![("budget", int(Some("compiles at most"), vec![("minimum", nm(1.0)), ("maximum", nm(64.0)), ("default", nm(32.0))]))])),
				("additionalProperties", Value::Bool(false)),
			]),
		),
		("goals", o(vec![("type", st("array")), ("description", st("topic goals"))])),
		("flow", falsy_or_object()),
		("idle", o(vec![("const", Value::Bool(false)), ("description", st("held poses do not breathe"))])),
		("look", o(vec![("type", st("array"))])),
		("auto", falsy_or_object()),
		("fill", o(vec![("type", st("boolean")), ("description", st("true: MotionBricks generates the transition between two poses (free spans) in the safe gaps (off by default)"))])),
	])
}

pub fn anchor_types() -> Value {
	o(vec![
		("p", ref_("vec3", Some(&format!("world: a world point (m); body: root-relative, {CONVENTION_POLE}")))),
		("bone", str_(Some("bone name"), vec![])),
		("offset", ref_("vec3", Some("world offset, m"))),
		("from", str_(Some("bone"), vec![])),
		("to", str_(Some("bone"), vec![])),
		("t", num(Some("0 = from .. 1 = to"), vec![("default", nm(0.5))])),
		("tMin", num(Some("with reach: the lowest t to slide back to"), vec![("default", nm(0.15))])),
		("reach", side(Some("slide toward `from` until this arm reaches"))),
		("object", str_(Some("scene object id"), vec![])),
		("local", ref_("vec3", Some("point in the object's frame, m"))),
		("name", o(vec![("const", st("mouth"))])),
		("prop", str_(Some("a prop held by the other hand"), vec![])),
		("point", str_(Some("a point of that prop, or origin"), vec![])),
		("person", str_(Some("a character id"), vec![])),
		("socket", str_(Some("a socket of the object"), vec![])),
		("grasp", o(vec![("enum", strs(&GRASPS)), ("description", st("the hand takes it by a socket"))])),
	])
}

/// Fields an anchor of each kind must have.
pub fn anchor_required() -> Value {
	o(vec![
		("world", strs(&["p"])),
		("body", strs(&["p"])),
		("bone", strs(&["bone"])),
		("segment", strs(&["from", "to"])),
		("object", strs(&["object"])),
		("landmark", strs(&["name"])),
		("prop", strs(&["prop", "point"])),
		("person", strs(&["person", "bone"])),
	])
}

fn palm(d: &str) -> Value {
	ref_("vec3", Some(&format!("{d} [d, l, n] on the palm axes (d to the middle finger, l to the thumb side, n = d x l), m")))
}

pub fn prop_types() -> Value {
	o(vec![
		("hand", side(None)),
		("origin", o(vec![("type", st("array")), ("items", o(vec![("type", st("string"))])), ("minItems", nm(1.0)), ("description", st("bones whose mean is the prop origin"))])),
		("points", o(vec![("type", st("object")), ("additionalProperties", palm("point:")), ("description", st("name -> point"))])),
	])
}

pub fn fit_types() -> Value {
	o(vec![
		("side", side(None)),
		("anchor", str_(Some("an anchor name"), vec![])),
		(
			"effector",
			o(vec![
				(
					"oneOf",
					Value::Arr(vec![
						o(vec![("type", st("object")), ("properties", o(vec![("prop", str_(None, vec![])), ("point", str_(None, vec![]))])), ("required", strs(&["prop", "point"]))]),
						o(vec![("type", st("object")), ("properties", o(vec![("joints", o(vec![("type", st("array")), ("items", o(vec![("type", st("string"))]))]))])), ("required", strs(&["joints"]))]),
					]),
				),
				("description", st("the hand point fitted onto the anchor")),
			]),
		),
		("offset", ref_("vec3", Some("world offset, m"))),
		("orient", o(vec![("type", st("boolean")), ("description", st("false: no grip turn"))])),
	])
}

fn object_key_type(f: &str) -> Value {
	match f {
		"f" => int(None, vec![]),
		"pos" => ref_("vec3", None),
		"rot" => o(vec![("type", st("array")), ("items", o(vec![("type", st("number"))])), ("minItems", nm(4.0)), ("maxItems", nm(4.0)), ("description", st("quat xyzw"))]),
		"aim" => ref_("vec3", Some("or rot: +Y dir")),
		"roll" => num(Some("deg about aim"), vec![]),
		_ => num(Some("aim tilt"), vec![("minimum", nm(0.0)), ("maximum", nm(45.0))]),
	}
}

fn fall() -> F {
	vec![
		("type", st("object")),
		(
			"properties",
			o(vec![
				("at", int(None, vec![])),
				("onto", str_(None, vec![])),
				("bounce", num(None, vec![("default", nm(0.25)), ("minimum", nm(0.0)), ("maximum", nm(0.6))])),
				("tumble", o(vec![("type", st("boolean"))])),
				("v", o(vec![("oneOf", Value::Arr(vec![reff("vec3"), o(vec![("const", st("hand"))])])), ("description", st("m/s"))])),
			]),
		),
		("required", strs(&["at"])),
		("additionalProperties", Value::Bool(false)),
	]
}

/// A free entry's keys and fall (C17) are a carry's, at any frame: said once, not twice.
pub fn free_types() -> Value {
	let as_carry = || o(vec![("description", st("as carry, any frame"))]);
	o(vec![("keys", as_carry()), ("fall", as_carry()), ("spring", as_carry())])
}

fn spring_type() -> Value {
	let props = SPRING
		.iter()
		.map(|(k, min, max, d)| {
			let mut f: F = vec![];
			if let Some(d) = d {
				f.push(("default", nm(*d)));
			}
			f.push(("minimum", nm(*min)));
			f.push(("maximum", nm(*max)));
			(k.to_string(), num(None, f))
		})
		.collect();
	o(vec![("type", st("object")), ("properties", Value::Obj(props)), ("additionalProperties", Value::Bool(false))])
}

pub fn object_types() -> Value {
	let mut fall_f = fall();
	fall_f.push(("description", st("or a list")));
	o(vec![
		("pivot", ref_("vec3", Some("world"))),
		("axis", ref_("vec3", Some("default +Y"))),
		("channel", str_(Some("angle, deg"), vec![])),
		("prop", str_(Some("spec.props name"), vec![])),
		("at", ref_("vec3", Some("palm offset [d, l, n]"))),
		("along", ref_("vec3", Some("+Y on palm"))),
		("visible", str_(Some("channel: shown > 0.5"), vec![])),
		("level", str_(Some("channel: 0..4"), vec![])),
		("grab", int(Some("hand takes it"), vec![("default", nm(0.0))])),
		("release", int(Some("let go, else end"), vec![])),
		(
			"keys",
			o(vec![
				("type", st("array")),
				(
					"items",
					o(vec![
						("type", st("object")),
						("properties", Value::Obj(OBJECT_KEY_FIELDS.iter().map(|f| (f.to_string(), object_key_type(f))).collect())),
						("required", strs(&["f", "pos"])),
						("additionalProperties", Value::Bool(false)),
					]),
				),
				("description", st("world pose; hand follows")),
			]),
		),
		("fall", o(fall_f)),
		("grasp", o(vec![("enum", strs(&carry_grasps()))])),
		("mass", num(Some("kg"), vec![("minimum", nm(0.01)), ("maximum", nm(60.0))])),
		("spring", spring_type()),
		("follow", ref_("ref", None)),
		("offset", ref_("vec3", None)),
		("aim", o(vec![("oneOf", Value::Arr(vec![o(vec![("enum", strs(&["face", "up"]))]), reff("vec3"), reff("ref")])), ("default", st("up"))])),
	])
}

pub fn check_entry_types() -> Value {
	o(vec![
		("name", str_(Some("the QA group's name"), vec![])),
		("point", ref_("checkRef", None)),
		("target", ref_("checkRef", None)),
		("tol", num(Some("m; default contacts 0.01, appear 0.035, supports 0.04"), vec![])),
		("when", ref_("when", None)),
		("from", ref_("checkRef", None)),
		("to", ref_("checkRef", None)),
		("along", o(vec![("oneOf", Value::Arr(vec![o(vec![("enum", strs(&["face", "up"]))]), reff("vec3")]))])),
		("minCos", num(Some("default 0.64"), vec![])),
		("joint", str_(Some("bone"), vec![])),
		("ref", str_(Some("bone"), vec![])),
		("min", num(Some("m; below default 0.08"), vec![])),
		("part", ref_("part", None)),
		("object", str_(Some("scene object id"), vec![])),
		("frames", ref_("frameSpan", None)),
		("channel", str_(Some("a visibility channel"), vec![])),
		("anchor", str_(Some("an anchor name"), vec![])),
		("depth", num(Some("allowed depth, m"), vec![])),
	])
}

/// Fields each checks entry must have.
pub fn check_required() -> Value {
	o(vec![
		("contacts", strs(&["point", "target"])),
		("orient", strs(&["from", "to", "along"])),
		("below", strs(&["joint", "ref"])),
		("clearance", strs(&["part", "object", "min"])),
		("appear", strs(&["channel", "joint", "anchor"])),
		("supports", strs(&["object"])),
		("allow", strs(&["part", "object", "depth"])),
	])
}

pub fn checks_types() -> Value {
	o(vec![
		(
			"limits",
			o(vec![
				("type", st("object")),
				("properties", Value::Obj(QA_LIMITS.iter().map(|(k, v)| (k.to_string(), num(None, vec![("default", nm(*v))]))).collect())),
				("additionalProperties", Value::Bool(false)),
			]),
		),
		("mouthPoints", o(vec![("type", st("array")), ("items", str_(Some("prop.point"), vec![])), ("description", st("prop points allowed at the mouth"))])),
	])
}

pub fn goal_types() -> Value {
	o(vec![
		("name", str_(None, vec![])),
		("near", pair(reff("ref"), Some("distance <= tol"))),
		("above", pair(reff("ref"), Some("a.y - b.y >= by"))),
		(
			"moved",
			str_(Some("a ref or an object id: an object's base moves at least `by` from the scene pose; any other point (prop:, joint:, landmark:, anchor:) at least `by` from where it is at at[0] (at: [f0, f1])"), vec![]),
		),
		("still", str_(Some("a ref or an object id: stays within `tol` of where moved measures from (an object: its scene pose; a point: where it is at at[0], at: [f0, f1])"), vec![])),
		("speed", str_(Some("a point ref: its speed reaches `by` m/s (mode any by default)"), vec![])),
		("tol", num(Some("m; near default 0.05, still 0.01"), vec![])),
		("by", num(Some("above m, default 0; moved m, default 0.05; speed m/s, needed"), vec![])),
		("at", o(vec![("oneOf", Value::Arr(vec![int(None, vec![("minimum", nm(0.0))]), reff("frameSpan")])), ("description", st("absolute frame or span"))])),
		("mode", o(vec![("enum", strs(&["all", "any"])), ("description", st("every frame of `at`, or one; default all, speed any"))])),
		("after", str_(Some("a goal's name: at starts after the first frame that goal holds"), vec![])),
		("before", str_(Some("a goal's name: at ends before the first frame that goal holds"), vec![])),
	])
}

pub fn probe_types() -> Value {
	o(vec![
		("name", str_(Some("the key of the answer"), vec![])),
		("distance", pair(reff("ref"), Some("min/max/mean/first/last m"))),
		("position", ref_("ref", Some("world points"))),
		("frames", ref_("frameSpan", Some("absolute, default the whole take"))),
		("every", int(Some("position: every n frames (<= 16 rows)"), vec![("minimum", nm(1.0))])),
	])
}

pub fn fix_types() -> Value {
	let on = |d: &str| bool_(Some(d), vec![("default", Value::Bool(true))]);
	o(vec![
		("reach", on("wrist targets past reach go onto it softly; hips lower for near-miss ankles")),
		("clear", on("a swinging foot in a body lifts over it or backs out; a still foot sunk in a top comes up")),
		("slide", on("lifts sunk soles; a planted heel or ball drifting under 1 cm stays put; a heel-up foot pivots on its ball")),
		(
			"penetration",
			o(vec![
				("oneOf", Value::Arr(vec![o(vec![("type", st("boolean"))]), o(vec![("type", st("number")), ("minimum", nm(0.0)), ("maximum", nm(0.05))])])),
				("default", nm(0.0)),
				("description", st("push hands out of boxes up to this depth, m (true = 0.02)")),
			]),
		),
		("self", on("arms kept out of the body's skin (wrists, elbows)")),
		("retime", on("speed spikes borrow frames from the neighbouring keys; a flight's frames stay as keyed")),
		("stance", on("a standIdle stance in a scene body slides out of it (observations.placed)")),
		("grasp", on("fingers close on what the hand holds; it rests in the hand")),
		("person", on("arms kept out of the other characters (QA PERSON)")),
		(
			"ballistic",
			on("in a flight the whole body moves so the centre of mass rides the gravity parabola between takeoff and landing (past 0.5 m, or into what the keyed flight stayed out of: reported)"),
		),
		("spin", on("in a flight the root's turn is re-timed so the angular momentum stays constant: faster tucked, slower open, the keyed total turn kept")),
	])
}

pub fn ref_docs() -> Value {
	o(vec![
		("joint", st("joint:<Bone>")),
		("bone", st("bone:<Bone> (= joint:)")),
		("prop", st("prop:<prop>.<point> (origin exists)")),
		("anchor", st("anchor:<name>")),
		("landmark", st("landmark:mouth")),
		("object", st("object:<id>[.center|.top|.base|.rim], a body or group; bare = its surface (distance)")),
		("person", st("person:<id>.<Bone>")),
	])
}

/// The tables as the JS module exports them (the data exports, by name in the order Node lists them).
pub fn tables() -> Value {
	o(vec![
		("ANCHOR_REQUIRED", anchor_required()),
		("ANCHOR_TYPES", anchor_types()),
		("CHECKS_TYPES", checks_types()),
		("CHECK_ENTRY_TYPES", check_entry_types()),
		("CHECK_REQUIRED", check_required()),
		("DEFS", defs()),
		("FIT_TYPES", fit_types()),
		("FIX_TYPES", fix_types()),
		("FREE_TYPES", free_types()),
		("GOAL_TYPES", goal_types()),
		("KEY_TYPES", key_types()),
		("OBJECT_TYPES", object_types()),
		("PROBE_TYPES", probe_types()),
		("PROP_TYPES", prop_types()),
		("REF_DOCS", ref_docs()),
		("SPEC_TYPES", spec_types()),
		("USE_TYPES", use_types()),
		("WALK_TYPES", walk_types()),
	])
}
