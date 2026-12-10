//! schema/fields.js. C1. The motion spec's field tables, the one source the validator (compiler/validate*.js), the
//! skills expander and motion.describe (describe.js) read. Channels, ranges and presets stay in compiler/vocab.js,
//! FIX_KEYS in fix/index.js, QA_LIMITS in qa/checks.js and the skill names in skills/index.js.

/// Top-level spec fields.
pub const SPEC_FIELDS: [&str; 22] = [
	"schema", "fps", "frames", "label", "keys", "anchors", "props", "fits", "objects", "generators", "checks", "fix", "use", "channels", "detourRadius", "search", "goals", "flow", "idle", "fill", "look", "auto",
];

/// specRefusalPath(message): the spec field a MOTION_SPEC_INVALID message is about, as a schema path for telemetry
/// (#1042): its first line opens with spec.<field> or <field>[i]; the field must be one of SPEC_FIELDS. Else
/// "$.args.spec". (`^(?:MOTION_SPEC_INVALID:\s*)?(?:spec\.)?([A-Za-z]+)`, its optional parts tried first, as the
/// regular expression backtracks.)
pub fn spec_refusal_path(message: &str) -> String {
	let letters = |t: &str| -> Option<String> {
		let n = t.bytes().take_while(|c| c.is_ascii_alphabetic()).count();
		if n > 0 {
			Some(t[..n].to_string())
		} else {
			None
		}
	};
	let after_prefix = message.strip_prefix("MOTION_SPEC_INVALID:").map(|t| t.trim_start_matches(char::is_whitespace));
	let mut tries: Vec<&str> = vec![];
	for t in after_prefix.into_iter().chain([message]) {
		if let Some(r) = t.strip_prefix("spec.") {
			tries.push(r);
		}
		tries.push(t);
	}
	let head = tries.into_iter().find_map(letters);
	match head {
		Some(h) if SPEC_FIELDS.contains(&h.as_str()) => format!("$.args.spec.{h}"),
		_ => "$.args.spec".to_string(),
	}
}

/// One key: { f, set, step?, src? } (src is written by the skills expander).
pub const KEY_FIELDS: [&str; 4] = ["f", "set", "step", "src"];
/// One spec.use entry.
pub const USE_FIELDS: [&str; 3] = ["skill", "args", "f0"];
/// Anchor fields by anchor kind (besides `kind`).
pub const ANCHOR_FIELDS: [(&str, &[&str]); 8] = [
	("world", &["p"]),
	("body", &["p"]),
	("bone", &["bone", "offset"]),
	("segment", &["from", "to", "t", "tMin", "offset", "reach"]),
	("object", &["object", "local", "socket", "grasp"]),
	("landmark", &["name"]),
	("prop", &["prop", "point", "offset"]),
	("person", &["person", "bone", "offset"]),
];
pub const PROP_FIELDS: [&str; 3] = ["hand", "origin", "points"];
pub const FIT_FIELDS: [&str; 5] = ["side", "anchor", "effector", "offset", "orient"];
/// spec.objects[id]: a hinge, a carry, a switch, a follow or a free entry.
pub const OBJECT_FIELDS: [(&str, &[&str]); 5] = [
	("hinge", &["pivot", "axis", "channel"]),
	("carry", &["prop", "at", "along", "visible", "level", "grab", "release", "keys", "fall", "grasp", "mass", "spring"]),
	("switch", &["visible", "level"]),
	("follow", &["follow", "offset", "aim", "visible", "level"]),
	("free", &["keys", "fall", "visible", "level", "spring"]),
];
/// spec.objects[id].spring: a damped swing behind its anchor's acceleration, compiler/spring.js.
pub const SPRING_FIELDS: [&str; 3] = ["length", "stiffness", "damping"];
/// One spec.objects[id].fall entry (C17).
pub const FALL_FIELDS: [&str; 5] = ["at", "onto", "bounce", "tumble", "v"];
/// One spec.objects[id].keys entry (C14).
pub const OBJECT_KEY_FIELDS: [&str; 6] = ["f", "pos", "rot", "aim", "roll", "lean"];
pub const WALK_FIELDS: [&str; 15] = ["type", "f0", "steps", "step", "period", "swing", "halfWidth", "lift", "heading", "turnDistance", "pelvisHigh", "pelvisLow", "firstStep", "armSwing", "vary"];
/// spec.checks keys.
pub const CHECK_FIELDS: [&str; 9] = ["contacts", "orient", "below", "clearance", "appear", "supports", "allow", "limits", "mouthPoints"];
/// Fields of one entry of each spec.checks list.
pub const CHECK_ENTRY_FIELDS: [(&str, &[&str]); 7] = [
	("contacts", &["name", "point", "target", "tol", "when"]),
	("orient", &["name", "from", "to", "along", "minCos", "when"]),
	("below", &["name", "joint", "ref", "min", "when"]),
	("clearance", &["name", "part", "object", "min", "frames"]),
	("appear", &["name", "channel", "joint", "anchor", "tol"]),
	("supports", &["object", "part", "tol"]),
	("allow", &["part", "object", "depth"]),
];
/// One spec.goals entry (C8): exactly one of near | above | moved | still | speed.
pub const GOAL_FIELDS: [&str; 12] = ["name", "near", "above", "moved", "still", "speed", "tol", "by", "at", "mode", "after", "before"];
/// One motion.compile probes entry (C5): exactly one of distance | position.
pub const PROBE_FIELDS: [&str; 5] = ["name", "distance", "position", "frames", "every"];
/// Point reference kinds (C2, refs.js).
pub const REF_KINDS: [&str; 7] = ["joint", "bone", "prop", "anchor", "landmark", "object", "person"];
/// motion.describe topics (C9).
pub const DESCRIBE_TOPICS: [&str; 14] = ["essentials", "spec", "skills", "anchors", "props", "objects", "checks", "goals", "probes", "channels", "refs", "fix", "examples", "fill"];

/// The tables as the JS module exports them, by export name (in the order Node lists a module's exports), as JSON.
pub fn tables() -> cc_doc::Value {
	use cc_doc::Value;
	let list = |v: &[&str]| Value::Arr(v.iter().map(|s| Value::str(*s)).collect());
	let map = |v: &[(&str, &[&str])]| Value::Obj(v.iter().map(|(k, f)| (k.to_string(), list(f))).collect());
	Value::obj(vec![
		("ANCHOR_FIELDS", map(&ANCHOR_FIELDS)),
		("CHECK_ENTRY_FIELDS", map(&CHECK_ENTRY_FIELDS)),
		("CHECK_FIELDS", list(&CHECK_FIELDS)),
		("DESCRIBE_TOPICS", list(&DESCRIBE_TOPICS)),
		("FALL_FIELDS", list(&FALL_FIELDS)),
		("FIT_FIELDS", list(&FIT_FIELDS)),
		("GOAL_FIELDS", list(&GOAL_FIELDS)),
		("KEY_FIELDS", list(&KEY_FIELDS)),
		("OBJECT_FIELDS", map(&OBJECT_FIELDS)),
		("OBJECT_KEY_FIELDS", list(&OBJECT_KEY_FIELDS)),
		("PROBE_FIELDS", list(&PROBE_FIELDS)),
		("PROP_FIELDS", list(&PROP_FIELDS)),
		("REF_KINDS", list(&REF_KINDS)),
		("SPEC_FIELDS", list(&SPEC_FIELDS)),
		("SPRING_FIELDS", list(&SPRING_FIELDS)),
		("USE_FIELDS", list(&USE_FIELDS)),
		("WALK_FIELDS", list(&WALK_FIELDS)),
	])
}
