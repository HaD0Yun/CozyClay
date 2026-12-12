//! Port of `src/motion3/skills/book.js`. Skill plumbing: a key book that tracks the channel state while a skill writes
//! keys, and the placement of choreography written in a template frame (e.g. a car's own frame, driver side on +X) into
//! the scene: translate, turn by a yaw, and mirror left/right for the other side.
use super::host::Ctx;
use crate::v3::val::{arr, text, vec3};
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, ry, M3, V};

/// /^(yaw|roll|spine_yaw|spine_roll|head_yaw|head_roll|fyaw_[lr]|wtwist_[lr]|wflex_[lr])$/
fn negate_on_mirror(ch: &str) -> bool {
	matches!(ch, "yaw" | "roll" | "spine_yaw" | "spine_roll" | "head_yaw" | "head_roll") || ["fyaw_", "wtwist_", "wflex_"].iter().any(|p| side_of(ch, p))
}
/// `<prefix>l` or `<prefix>r`.
fn side_of(ch: &str, prefix: &str) -> bool {
	ch.strip_prefix(prefix).is_some_and(|s| s == "l" || s == "r")
}
/// /^(root|foot_[lr]|hand_[lr])$/
fn point(ch: &str) -> bool {
	ch == "root" || side_of(ch, "foot_") || side_of(ch, "hand_")
}
/// /^(knee|elbow)_[lr]$/
fn pole(ch: &str) -> bool {
	side_of(ch, "knee_") || side_of(ch, "elbow_")
}
/// /^(yaw|fyaw_[lr])$/
fn yaw(ch: &str) -> bool {
	ch == "yaw" || side_of(ch, "fyaw_")
}

/// `swapSide(name)`: _l <-> _r at the end, Left <-> Right at the start.
pub fn swap_side(name: &str) -> String {
	let mut s = if let Some(base) = name.strip_suffix("_l") {
		format!("{base}_r")
	} else if let Some(base) = name.strip_suffix("_r") {
		format!("{base}_l")
	} else {
		name.to_string()
	};
	if let Some(rest) = s.strip_prefix("Left") {
		s = format!("Right{rest}");
	} else if let Some(rest) = s.strip_prefix("Right") {
		s = format!("Left{rest}");
	}
	s
}

/// A frame: origin [x, y, z], yaw (deg), mirror, negate: extra channels (hinge angles) to negate, names: { anchor:
/// mirroredAnchor }. Template points p map to origin + ry(yaw)(mirror ? [-x, y, z] : p).
#[derive(Clone, Debug)]
pub struct Frame {
	pub origin: V,
	pub yaw: f64,
	pub mirror: bool,
	pub negate: Vec<String>,
	pub names: Vec<(String, String)>,
}

/// `identityFrame()`.
pub fn identity_frame() -> Frame {
	Frame { origin: [0.0; 3], yaw: 0.0, mirror: false, negate: Vec::new(), names: Vec::new() }
}

fn place_point(fr: &Frame, p: V) -> V {
	add(fr.origin, apply(&ry(fr.yaw), if fr.mirror { [-p[0], p[1], p[2]] } else { p }))
}
/// `placeDir(fr, v)`.
pub fn place_dir(fr: &Frame, v: V) -> V {
	if fr.mirror {
		[-v[0], v[1], v[2]]
	} else {
		v
	}
}

/// `placeChannel(fr, ch)`: a channel name in the placed frame (sides swap and anchor names rename when mirrored).
pub fn place_channel(fr: &Frame, ch: &str) -> String {
	if !fr.mirror {
		return ch.to_string();
	}
	// /^w_(.+)_([lr])$/
	if let Some(rest) = ch.strip_prefix("w_") {
		if rest.len() >= 3 && (rest.ends_with("_l") || rest.ends_with("_r")) {
			let (name, side) = rest.split_at(rest.len() - 2);
			let name = fr.names.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str()).unwrap_or(name);
			return format!("w_{name}_{}", if side == "_l" { "r" } else { "l" });
		}
	}
	if ch.ends_with("_l") || ch.ends_with("_r") {
		swap_side(ch)
	} else {
		ch.to_string()
	}
}

fn place_set(fr: &Frame, set: &Value) -> Value {
	let mut out = Value::Obj(Vec::new());
	for (ch, v0) in set.as_obj().unwrap_or(&[]) {
		let mut v = v0.clone();
		if point(ch) {
			v = arr(&place_point(fr, vec3(Some(v0)).unwrap_or([f64::NAN; 3])));
		} else if pole(ch) {
			v = arr(&place_dir(fr, vec3(Some(v0)).unwrap_or([f64::NAN; 3])));
		} else if let Value::Num(mut n) = v {
			if fr.mirror && (negate_on_mirror(ch) || fr.negate.iter().any(|x| x == ch)) {
				n = -n;
			}
			if yaw(ch) {
				n += fr.yaw;
			}
			v = Value::Num(n);
		}
		out.set(&place_channel(fr, ch), v);
	}
	out
}

/// `keyBook(state, f0, fr)`: keys relative to f0 (at(12, ...) writes frame f0 + 12). `at` and `step` take template
/// values and place them; `hold` re-keys the current (already placed) values. `pace` (smoke.js's paced book) scales the
/// frame of every at, hold and step by it, rounded.
pub struct KeyBook<'s> {
	pub state: &'s mut Value,
	pub keys: Vec<Value>,
	pub frame: Frame,
	pub f0: f64,
	pub pace: Option<f64>,
}

/// One key { f, set }.
pub fn key(f: f64, set: Value) -> Value {
	Value::obj(vec![("f", Value::Num(f)), ("set", set)])
}

impl<'s> KeyBook<'s> {
	pub fn new(state: &'s mut Value, f0: f64, frame: Frame) -> Self {
		KeyBook { state, keys: Vec::new(), frame, f0, pace: None }
	}
	fn t(&self, f: f64) -> f64 {
		match self.pace {
			Some(p) => m::round(f * p),
			None => f,
		}
	}
	fn name(&self, ch: &str) -> String {
		place_channel(&self.frame, ch)
	}
	pub fn at(&mut self, f: f64, set: Value) {
		let f = self.t(f);
		let placed = place_set(&self.frame, &set);
		for (k, v) in placed.as_obj().unwrap_or(&[]) {
			self.state.set(k, v.clone());
		}
		self.keys.push(key(self.f0 + f, placed));
	}
	pub fn hold(&mut self, f: f64, names: &[&str]) {
		let f = self.t(f);
		self.hold_raw(f, names);
	}
	/// `book.hold` past the pace (smoke.js's last hold).
	pub fn hold_raw(&mut self, f: f64, names: &[&str]) {
		let mut set = Value::Obj(Vec::new());
		for n in names {
			let nn = self.name(n);
			if let Some(v) = self.state.get(&nn) {
				set.set(&nn, v.clone());
			}
		}
		self.keys.push(key(self.f0 + f, set));
	}
	pub fn step(&mut self, f: f64, ch: &str, value: Value) {
		let f = self.t(f);
		let n = self.name(ch);
		let mut before = Value::Obj(Vec::new());
		if let Some(v) = self.state.get(&n) {
			before.set(&n, v.clone());
		}
		self.keys.push(key(self.f0 + f - 1.0, before));
		self.state.set(&n, value.clone());
		let mut k = key(self.f0 + f, Value::obj(vec![(n.as_str(), value)]));
		k.set("step", Value::Arr(vec![Value::str(&n)]));
		self.keys.push(k);
	}
}

/// `skillError(tag, msg)`: the skill's own MOTION_SPEC_INVALID message.
pub fn skill_error(tag: &str, msg: &str) -> String {
	format!("MOTION_SPEC_INVALID: {tag}: {msg}")
}

/// `sceneBox(ctx, arg, id)`: the scene box by id, or a skill error naming the arg.
pub fn scene_box<'c>(ctx: &'c Ctx, arg: &str, id: Option<&str>) -> Result<&'c Value, String> {
	id.and_then(|id| ctx.object(id)).ok_or_else(|| skill_error(&ctx.tag, &format!("args.{arg} \"{}\" is not a scene object", text(id.map(Value::str).as_ref()))))
}

/// `yawOf(R)`: the yaw (deg) of a box's rotation matrix about +Y.
pub fn yaw_of(r: &M3) -> f64 {
	m::atan2(r[0][2], r[2][2]) * 180.0 / m::PI
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn mirrored_channels() {
		let mut fr = identity_frame();
		fr.mirror = true;
		fr.names = vec![("lthigh".into(), "rthigh".into())];
		assert_eq!(place_channel(&fr, "w_lthigh_l"), "w_rthigh_r");
		assert_eq!(place_channel(&fr, "w_handle_l"), "w_handle_r");
		assert_eq!(place_channel(&fr, "foot_l"), "foot_r");
		assert_eq!(place_channel(&fr, "door"), "door");
		assert_eq!(swap_side("LeftHandIndex2"), "RightHandIndex2");
		fr.yaw = 90.0;
		let placed = place_set(&fr, &cc_doc::json::parse(r#"{"yaw":30,"foot_l":[1,0,0],"knee_r":[0.1,0,1],"spine_pitch":5}"#).unwrap());
		assert_eq!(placed.get("yaw").and_then(Value::as_f64), Some(60.0));
		let f = vec3(placed.get("foot_r")).unwrap();
		assert!((f[2] - 1.0).abs() < 1e-12 && f[0].abs() < 1e-12);
		assert_eq!(placed.get("knee_l"), Some(&arr(&[-0.1, 0.0, 1.0])));
		assert_eq!(placed.get("spine_pitch").and_then(Value::as_f64), Some(5.0));
	}

	#[test]
	fn a_book_holds_and_steps() {
		let mut state = cc_doc::json::parse(r#"{"a":1}"#).unwrap();
		let mut b = KeyBook::new(&mut state, 10.0, identity_frame());
		b.hold(0.0, &["a", "b"]);
		b.step(5.0, "a", Value::Num(2.0));
		b.at(8.0, cc_doc::json::parse(r#"{"b":3}"#).unwrap());
		let keys: Vec<String> = b.keys.iter().map(Value::to_json).collect();
		assert_eq!(keys, [r#"{"f":10,"set":{"a":1}}"#, r#"{"f":14,"set":{"a":1}}"#, r#"{"f":15,"set":{"a":2},"step":["a"]}"#, r#"{"f":18,"set":{"b":3}}"#]);
		assert_eq!(state.to_json(), r#"{"a":2,"b":3}"#);
	}
}
