//! src/motion3/compiler/vocab.js: the motion spec's channel vocabulary and sign conventions, shared by the validator
//! (exact error messages) and QA hints. Degrees for angles, metres for points.
use crate::js::JsVal;
use crate::math as jm;

const SIDED_VEC: [&str; 4] = ["foot", "knee", "hand", "elbow"];
const SIDED_NUM: [&str; 7] = ["fyaw", "fpitch", "armw", "wtwist", "wflex", "aswing", "abend"];
const PLAIN_NUM: [&str; 11] = ["yaw", "pitch", "roll", "spine_yaw", "spine_pitch", "spine_roll", "head_yaw", "head_pitch", "head_roll", "arm_rest", "arm_hang"];

fn sided(names: &[&str]) -> Vec<String> {
	names.iter().flat_map(|n| [format!("{n}_l"), format!("{n}_r")]).collect()
}
/// VEC_CHANNELS in the Set's order.
pub fn vec_channels() -> Vec<String> {
	let mut v = vec!["root".to_string()];
	v.extend(sided(&SIDED_VEC));
	v
}
pub fn pole_channels() -> Vec<String> {
	sided(&["knee", "elbow"])
}
pub fn num_channels() -> Vec<String> {
	let mut v: Vec<String> = PLAIN_NUM.iter().map(|s| s.to_string()).collect();
	v.extend(sided(&SIDED_NUM));
	v
}
pub fn map_channels() -> Vec<String> {
	sided(&["fingers"])
}
fn side_of<'a>(ch: &'a str) -> Option<&'a str> {
	ch.strip_suffix("_l").or_else(|| ch.strip_suffix("_r"))
}
pub fn is_vec_channel(ch: &str) -> bool {
	ch == "root" || side_of(ch).is_some_and(|b| SIDED_VEC.contains(&b))
}
pub fn is_pole_channel(ch: &str) -> bool {
	side_of(ch).is_some_and(|b| b == "knee" || b == "elbow")
}
pub fn is_num_channel(ch: &str) -> bool {
	PLAIN_NUM.contains(&ch) || side_of(ch).is_some_and(|b| SIDED_NUM.contains(&b))
}
pub fn is_map_channel(ch: &str) -> bool {
	side_of(ch) == Some("fingers")
}
/// Channels the skills key (standIdle, walks): valid in a spec, left out of motion.describe so a first spec need not read them.
pub const SKILL_CHANNELS: [&str; 1] = ["arm_hang"];
pub const FINGER_PRESETS: [&str; 8] = ["relaxed", "fist", "grip", "cigarette", "point", "spherical", "flat", "hook"];
/// The grasps an object anchor takes a hand by (../sockets.js), and the finger preset each closes the hand to by default.
pub const GRASPS: [&str; 6] = ["power", "pinch", "hook", "palm", "spherical", "support"];
pub fn grasp_fingers(g: &str) -> Option<&'static str> {
	Some(match g {
		"power" => "grip",
		"pinch" => "cigarette",
		"hook" => "grip",
		"palm" => "flat",
		"spherical" => "spherical",
		"support" => "hook",
		_ => return None,
	})
}
/// The grasps a carry names (one hand seats the thing); support is two hands' on object anchors.
pub const CARRY_GRASPS: [&str; 5] = ["power", "pinch", "hook", "palm", "spherical"];
/// Grasps whose palm presses a face (no axis across it).
pub fn is_palm_grasp(g: &str) -> bool {
	g == "palm" || g == "support"
}
/// Where the held thing sits in the hand, [d, l, n] on the palm axes from the finger middles (n toward the palm; m).
pub fn grasp_points(g: &str) -> Option<[f64; 3]> {
	Some(match g {
		"power" => [0.0, 0.0, 0.02],
		"hook" => [0.0, 0.0, 0.02],
		"pinch" => [0.025, 0.0, 0.01],
		"palm" => [-0.045, 0.0, 0.015],
		"spherical" => [-0.015, 0.0, 0.035],
		"support" => [-0.045, 0.0, 0.015],
		_ => return None,
	})
}

/// One RANGES row: [min, max, convention].
pub type Range = (f64, f64, &'static str);
/// rangeOf(ch): the hard range of a numeric channel, or None (RANGES, matched in order).
pub fn range_of(ch: &str) -> Option<Range> {
	let sided = |base: &str| side_of(ch) == Some(base);
	if sided("armw") {
		return Some((0.0, 1.0, "0 FK, 1 IK to the hand target"));
	}
	if ch == "arm_hang" {
		return Some((0.0, 1.0, "1 = a free FK forearm hangs plumb"));
	}
	// /^w_.+_[lr]$/
	if ch.starts_with("w_") && ch.len() > 4 && side_of(ch).is_some_and(|b| b.len() > 2) {
		return Some((0.0, 1.0, "hand-target weight; a hand's sum <= 1"));
	}
	if sided("wtwist") {
		return Some((-85.0, 85.0, "twist about the forearm, deg"));
	}
	if sided("wflex") {
		return Some((-70.0, 70.0, "flex about the knuckle line, deg"));
	}
	if sided("fpitch") {
		return Some((-60.0, 90.0, "toe-down pitch, deg: + lifts the heel (toes flat), - lifts the toes"));
	}
	if ch == "spine_pitch" || ch == "head_pitch" {
		return Some((-120.0, 120.0, "deg, + bends forward"));
	}
	if ch == "spine_roll" || ch == "head_roll" {
		return Some((-90.0, 90.0, "degrees"));
	}
	None
}

pub mod conventions {
	pub const YAW: &str = "yaw 0 faces +Z and + turns toward +X";
	pub const FYAW: &str = "foot heading, as yaw";
	pub const POLE: &str = "body-frame direction (root yaw): +z forward, +x its left, +y up";
	pub const FOOT: &str = "ANKLE target, world m (standing 0.087 X Bot, 0.105 Y Bot)";
	pub const HAND: &str = "WRIST target, world m";
	pub const ROOT: &str = "hips joint, world m (standing 1.03 X Bot, 0.99 Y Bot)";
}

/// What each channel family means (a family drops the _l/_r side), for motion.describe "channels", in CHANNEL_DOCS' order.
pub fn channel_docs() -> Vec<(&'static str, String)> {
	use conventions::*;
	vec![
		("root", ROOT.into()),
		("yaw", format!("deg; {YAW}")),
		("pitch", "degrees".into()),
		("roll", "degrees".into()),
		("spine_yaw", "degrees".into()),
		("spine_pitch", "deg, + bends forward".into()),
		("spine_roll", "degrees".into()),
		("head_yaw", "degrees".into()),
		("head_pitch", "degrees, + looks down".into()),
		("head_roll", "degrees".into()),
		("arm_rest", "FK arms down, deg, default 72".into()),
		("arm_hang", "1 = a free FK forearm hangs plumb (standIdle and walks key it)".into()),
		("foot", FOOT.into()),
		("fyaw", FYAW.into()),
		("fpitch", "toe-down pitch, degrees, + heel up".into()),
		("knee", format!("knee pole, {POLE}")),
		("armw", "0 = FK arm, 1 = IK to hand_* / the anchors".into()),
		("hand", HAND.into()),
		("elbow", format!("elbow pole, {POLE}")),
		("wtwist", "wrist twist, degrees".into()),
		("wflex", "wrist flex, degrees".into()),
		("aswing", "FK arm swing, deg, + forward".into()),
		("abend", "FK elbow bend, deg".into()),
		("fingers", "{ preset: weight 0..1 }".into()),
	]
}
pub fn channel_family(ch: &str) -> &str {
	side_of(ch).unwrap_or(ch)
}

/// "; did you mean ..." for an unknown field: frame words point at the field that takes frames, distance words at the tolerance.
const FIELD_ALIASES: [(&[&str], &[&str]); 2] = [
	(&["frames", "when", "range", "f", "from", "within", "during", "at"], &["when", "frames", "at", "f"]),
	(&["max", "maxDist", "distance", "tolerance", "limit"], &["tol", "min"]),
];
pub fn suggest_field(name: &str, fields: &[&str]) -> String {
	for (words, targets) in FIELD_ALIASES {
		if words.contains(&name) {
			if let Some(to) = targets.iter().find(|t| fields.contains(t) && **t != name) {
				return format!("; did you mean \"{to}\"?");
			}
		}
	}
	did_you_mean_max(name, fields, jm::max(2.0, jm::floor(utf16_len(name) as f64 / 3.0)))
}

/// isVec3: an array of 3 finite numbers.
pub fn is_vec3(v: &JsVal) -> bool {
	matches!(v, JsVal::Arr(a) if a.len() == 3 && a.iter().all(|x| x.num().is_some_and(f64::is_finite)))
}

/// fmt(v) = JSON.stringify(v)?.slice(0, 60): None where JSON.stringify gives undefined.
pub fn fmt(v: &JsVal) -> String {
	match stringify(v) {
		Some(s) => String::from_utf16_lossy(&s.encode_utf16().take(60).collect::<Vec<u16>>()),
		None => "undefined".into(),
	}
}

/// A JS string's length in UTF-16 code units.
pub fn utf16_len(s: &str) -> usize {
	s.encode_utf16().count()
}

/// JSON.stringify(v): None for undefined (and a function or symbol at the top).
pub fn stringify(v: &JsVal) -> Option<String> {
	let mut out = String::new();
	if write_json(v, &mut out) {
		Some(out)
	} else {
		None
	}
}
fn quote(s: &str, out: &mut String) {
	out.push('"');
	for c in s.chars() {
		match c {
			'"' => out.push_str("\\\""),
			'\\' => out.push_str("\\\\"),
			'\n' => out.push_str("\\n"),
			'\r' => out.push_str("\\r"),
			'\t' => out.push_str("\\t"),
			'\u{8}' => out.push_str("\\b"),
			'\u{c}' => out.push_str("\\f"),
			c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
			c => out.push(c),
		}
	}
	out.push('"');
}
fn num_json(x: f64) -> String {
	if x.is_finite() {
		if x == 0.0 {
			"0".into()
		} else {
			jm::num_str(x)
		}
	} else {
		"null".into()
	}
}
/// Writes v; false where v writes nothing (undefined, a function, a symbol).
fn write_json(v: &JsVal, out: &mut String) -> bool {
	match v {
		JsVal::Undef | JsVal::Fn(..) | JsVal::Sym(_) => return false,
		JsVal::Null => out.push_str("null"),
		JsVal::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
		JsVal::Num(x) => out.push_str(&num_json(*x)),
		JsVal::Str(s) => quote(s, out),
		JsVal::Arr(items) => {
			out.push('[');
			for (i, x) in items.iter().enumerate() {
				if i > 0 {
					out.push(',');
				}
				if !write_json(x, out) {
					out.push_str("null");
				}
			}
			out.push(']');
		}
		JsVal::Obj(fields) => {
			out.push('{');
			let mut first = true;
			for (k, x) in fields.iter() {
				let mut part = String::new();
				if !write_json(x, &mut part) {
					continue;
				}
				if !first {
					out.push(',');
				}
				first = false;
				quote(k, out);
				out.push(':');
				out.push_str(&part);
			}
			out.push('}');
		}
		JsVal::Typed(_, vals) => {
			out.push('{');
			for (i, x) in vals.iter().enumerate() {
				if i > 0 {
					out.push(',');
				}
				quote(&i.to_string(), out);
				out.push(':');
				out.push_str(&num_json(*x));
			}
			out.push('}');
		}
		JsVal::Map(_) | JsVal::Set(_) => out.push_str("{}"),
	}
	true
}

/// Levenshtein distance over UTF-16 code units, for "did you mean" suggestions.
fn edit_distance(a: &str, b: &str) -> usize {
	let a: Vec<u16> = a.encode_utf16().collect();
	let b: Vec<u16> = b.encode_utf16().collect();
	let mut d: Vec<Vec<usize>> = (0..=a.len()).map(|i| { let mut r = vec![0; b.len() + 1]; r[0] = i; r }).collect();
	for j in 1..=b.len() {
		d[0][j] = j;
	}
	for i in 1..=a.len() {
		for j in 1..=b.len() {
			d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + if a[i - 1] == b[j - 1] { 0 } else { 1 });
		}
	}
	d[a.len()][b.len()]
}

/// didYouMean(name, options) with the default maxD = max(3, floor(name.length / 3)).
pub fn did_you_mean<S: AsRef<str>>(name: &str, options: &[S]) -> String {
	did_you_mean_max(name, options, jm::max(3.0, jm::floor(utf16_len(name) as f64 / 3.0)))
}
pub fn did_you_mean_max<S: AsRef<str>>(name: &str, options: &[S], max_d: f64) -> String {
	let mut best: Option<&str> = None;
	let mut best_d = f64::INFINITY;
	for o in options {
		let d = edit_distance(name, o.as_ref()) as f64;
		if d < best_d {
			best = Some(o.as_ref());
			best_d = d;
		}
	}
	match best {
		Some(b) if best_d <= max_d => format!("; did you mean \"{b}\"?"),
		_ => String::new(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn words() {
		assert_eq!(did_you_mean("fots", &["foot", "frames"]), "; did you mean \"foot\"?");
		assert_eq!(did_you_mean("zzzzzzzz", &["foot"]), "");
		assert_eq!(suggest_field("during", &["when", "point"]), "; did you mean \"when\"?");
		assert_eq!(range_of("w_cup_r").unwrap().1, 1.0);
		assert!(range_of("w__r").is_none());
		assert_eq!(range_of("wflex_l").unwrap().0, -70.0);
		let v = crate::js::parse(r#"[1,-0,null,{"a":1.5,"b":"x"}]"#).unwrap();
		assert_eq!(fmt(&v), r#"[1,0,null,{"a":1.5,"b":"x"}]"#);
		assert_eq!(fmt(&JsVal::Undef), "undefined");
		assert!(is_vec3(&crate::js::parse("[1,2,3]").unwrap()));
		assert!(is_vec_channel("foot_l") && is_num_channel("abend_r") && is_map_channel("fingers_l") && !is_num_channel("foot_l"));
	}
}
