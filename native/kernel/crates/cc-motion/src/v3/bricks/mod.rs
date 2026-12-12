//! The data side of the MotionBricks fill (src/motion3/bricks, ported file by file; the JS is the specification).
//! The fill generates the motion between authored key poses of a motion3 spec with the MotionBricks SOMA model: it
//! compiles the spec, reads context and target poses, encodes them for the network, decodes the network's answer back
//! to channels and writes sparse keys. Two things stay with the host and are asked for through `host::Host`: the
//! motion3 compile (the JS compiler) and the network's forward pass (onnxruntime on the dev server, not a dependency
//! the kernel may take). A fill runs as a job the host steps (`host::Job`): each step answers what the fill needs next.
//!
//! Reused from cc-pose (ported there by the pose lane, not copied): soma.js (`soma`), soma-calib.js and reverse.js
//! (`soma_pose`), forward.js (`frame_channels`, `unwrap_series`, `round_channels`) and the motion3 compiler's
//! quaternion helpers.
//!
//! Files: model-io.js `model_io`, rekey.js `rekey`, fill-src.js `fill_src`, fill-spans.js `fill_spans`, fill-density.js
//! `fill_density`, fill-stance.js `fill_stance`, fill-despike.js `fill_despike`, fill-carry.js `fill_carry`, fill-rig.js
//! `fill_rig`, fill.js `fill`, fill-native-core.js `fill_native_core`, fill-native.js `fill_native`, fill-native-chain.js
//! `fill_native_chain`. The host side (the compile and the network) is `host`.
//!
//! The data of one rig pair (the SOMA calibration, the X Bot's hip midpoint, the foot rest angles) and the measured
//! limits of the fill policy are ported as they are (rule 1: per-case constants of the JS, named in the handoff).
pub mod fill;
pub mod fill_carry;
pub mod fill_density;
pub mod fill_despike;
pub mod fill_native;
pub mod fill_native_chain;
pub mod fill_native_core;
pub mod fill_rig;
pub mod fill_spans;
pub mod fill_src;
pub mod fill_stance;
pub mod host;
pub mod model_io;
pub mod rekey;

use cc_doc::Value;
pub use cc_pose::m::motion3_bricks_forward::{frame_channels, round_channels, unwrap_series, Ch, Channels};
pub use cc_pose::m::motion3_bricks_reverse::soma_pose;
pub use cc_pose::m::motion3_bricks_soma::m3::{self, add, apply, cross, dot, len, mul, norm, scale, sub, t, M, V};
pub use cc_pose::m::motion3_bricks_soma::{sid, soma_fk, to_cozy_point, to_soma_point, SOMA_JOINTS, SOMA_OFFSET, SOMA_PARENT};
pub use cc_pose::m::motion3_compiler_math::r3::{mat_from_quat, quat_from_mat};

/// A SOMA pose: root (when the pose has one: poses read off a compiled take do, decoded frames do not), 30 world
/// positions and rotations (SOMA space), and the decoded contact labels (heel and toe, left then right).
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
	pub root: Option<V>,
	pub p: Vec<V>,
	pub r: Vec<M>,
	pub contacts: Option<[f64; 4]>,
}

/// One frame state of a compiled take: world bone positions and rotations (CozyClay space), by the skeleton's index.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
	pub p: Vec<V>,
	pub r: Vec<M>,
}

/// A QA group of a compiled take, the fields the fill reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
	pub kind: String,
	pub subject: String,
	pub first: f64,
	pub last: f64,
	pub worst_frame: f64,
	pub count: Option<f64>,
}

/// What a compile answers the fill: the baked channels (`out.baked`, channel -> per frame value), the frame states
/// (`out.frames[f].s`) and the QA groups (`qa.groups`).
#[derive(Clone, Debug, PartialEq)]
pub struct Compiled {
	pub baked: Value,
	pub frames: Vec<State>,
	pub groups: Vec<Group>,
}

/// The compiler skeleton fields the fill reads: the model id, the bone index by name (`sk.index`, markers included)
/// and the bind data the sole points need (`restWorldPos`, `restWorldRot`, `landmarks.sole`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skeleton {
	pub model: Option<String>,
	pub index: Vec<(String, usize)>,
	pub rest_world_pos: Vec<V>,
	pub rest_world_rot: Vec<M>,
	/// landmarks.sole: ball and tip drops (m) and the heel [back, up] when the rig has one.
	pub sole_ball: f64,
	pub sole_tip: f64,
	pub sole_heel: Option<[f64; 2]>,
}

impl Skeleton {
	/// `sk.index[name]`.
	pub fn idx(&self, name: &str) -> Option<usize> {
		self.index.iter().find(|(n, _)| n == name).map(|(_, i)| *i)
	}
	/// The skeleton from its JSON (`{ model, index, restWorldPos, restWorldRot, landmarks }`).
	pub fn from_value(v: &Value) -> Skeleton {
		let index = v.get("index").and_then(Value::as_obj).map(|f| f.iter().filter_map(|(k, x)| x.as_f64().filter(|n| *n >= 0.0).map(|n| (k.clone(), n as usize))).collect()).unwrap_or_default();
		let list = |k: &str| v.get(k).and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
		let sole = v.get("landmarks").and_then(|l| l.get("sole"));
		Skeleton {
			model: v.get("model").and_then(Value::as_str).map(str::to_string),
			index,
			rest_world_pos: list("restWorldPos").iter().map(vec3).collect(),
			rest_world_rot: list("restWorldRot").iter().map(mat3).collect(),
			sole_ball: sole.and_then(|s| s.get("ball")).and_then(Value::as_f64).unwrap_or(0.0),
			sole_tip: sole.and_then(|s| s.get("tip")).and_then(Value::as_f64).unwrap_or(0.0),
			sole_heel: sole.and_then(|s| s.get("heel")).and_then(Value::as_arr).filter(|a| a.len() >= 2).map(|a| [num(&a[0]), num(&a[1])]),
		}
	}
}

// ---- JSON helpers (the JS reads these values with `?.` and `??`) ----

/// A number, NaN for anything else (what arithmetic on a JS non-number gives).
pub fn num(v: &Value) -> f64 {
	v.as_f64().unwrap_or(f64::NAN)
}
/// A number field, NaN when missing or no number.
pub fn numf(v: &Value, k: &str) -> f64 {
	v.get(k).map(num).unwrap_or(f64::NAN)
}
/// `[x, y, z]` of a JSON array (NaN for missing parts).
pub fn vec3(v: &Value) -> V {
	let a = v.as_arr().unwrap_or(&[]);
	[0, 1, 2].map(|i| a.get(i).map(num).unwrap_or(f64::NAN))
}
pub fn mat3(v: &Value) -> M {
	let a = v.as_arr().unwrap_or(&[]);
	[0, 1, 2].map(|i| a.get(i).map(vec3).unwrap_or([f64::NAN; 3]))
}
pub fn v_val(v: V) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}
pub fn m_val(m: &M) -> Value {
	Value::Arr(m.iter().map(|r| v_val(*r)).collect())
}
/// A JS number as `String(n)` writes it (a message's numbers).
pub fn ntext(n: f64) -> String {
	cc_pose::m::motion3_take_edit::js::num_text(n)
}
/// JS `x.toFixed(d)`.
pub fn to_fixed(x: f64, d: usize) -> String {
	if !x.is_finite() {
		return ntext(x);
	}
	cc_view::handles::object_patch::to_fixed_text(x, d)
}
/// JS `Number.isFinite(v)`.
pub fn finite(v: Option<&Value>) -> Option<f64> {
	v.and_then(Value::as_finite)
}
/// The keys array of a spec (`spec.keys ?? []`).
pub fn keys_of(spec: &Value) -> Vec<Value> {
	spec.get("keys").and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default()
}
/// `{ ...spec, keys }`: the spec with its keys replaced (a key list keeps its place among the fields).
pub fn with_keys(spec: &Value, keys: &[Value]) -> Value {
	let mut s = spec.clone();
	s.set("keys", Value::Arr(keys.to_vec()));
	s
}
/// A key's frame `k.f` (NaN when it has none).
pub fn kf(k: &Value) -> f64 {
	numf(k, "f")
}
/// `k.set?.[ch]`.
pub fn kset<'a>(k: &'a Value, ch: &str) -> Option<&'a Value> {
	k.get("set").and_then(|s| s.get(ch))
}
/// The distinct values in first-seen order, sorted ascending (`[...new Set(list)].sort((a, b) => a - b)`).
pub fn uniq_sorted(list: impl IntoIterator<Item = f64>) -> Vec<f64> {
	let mut out: Vec<f64> = Vec::new();
	for x in list {
		if !out.iter().any(|y| *y == x || (y.is_nan() && x.is_nan())) {
			out.push(x);
		}
	}
	cc_pose::m::motion3_take_edit::js::sort_by(&mut out, |a, b| a - b);
	out
}

/// The compiled channels `baked` (channel -> per frame value), read as the JS reads `baked[ch]?.[f]`.
pub struct Baked<'a>(pub &'a Value);
impl<'a> Baked<'a> {
	pub fn has(&self, ch: &str) -> bool {
		self.0.get(ch).is_some_and(|v| !matches!(v, Value::Null | Value::Bool(false)))
	}
	pub fn at(&self, ch: &str, f: f64) -> Option<&'a Value> {
		if !(f >= 0.0) || f.fract() != 0.0 {
			return None;
		}
		self.0.get(ch)?.as_arr()?.get(f as usize)
	}
	/// `baked[ch]?.[f]` as a number.
	pub fn n(&self, ch: &str, f: f64) -> Option<f64> {
		self.at(ch, f)?.as_f64()
	}
	/// `baked[ch]?.[f]` as a point.
	pub fn v(&self, ch: &str, f: f64) -> Option<V> {
		self.at(ch, f).filter(|v| v.as_arr().is_some()).map(vec3)
	}
	/// `baked[ch]?.[f]?.[i]` as a number.
	pub fn c(&self, ch: &str, f: f64, i: usize) -> Option<f64> {
		self.at(ch, f)?.as_arr()?.get(i)?.as_f64()
	}
	/// `baked[ch][f]` as a channel value (NaN where the JS would read undefined).
	pub fn ch(&self, ch: &str, f: f64) -> Ch {
		match self.at(ch, f) {
			Some(Value::Arr(_)) => Ch::Vec(vec3(self.at(ch, f).unwrap())),
			Some(v) => Ch::Num(num(v)),
			None => Ch::Num(f64::NAN),
		}
	}
	/// `baked.root?.length`.
	pub fn root_len(&self) -> Option<usize> {
		self.0.get("root").and_then(Value::as_arr).map(|a| a.len())
	}
	/// The channel names in written order.
	pub fn names(&self) -> Vec<String> {
		self.0.as_obj().map(|f| f.iter().map(|(k, _)| k.clone()).collect()).unwrap_or_default()
	}
}

// ---- channel rows (one frame's channels, in written order) ----

pub fn get<'a>(row: &'a Channels, k: &str) -> Option<&'a Ch> {
	row.iter().find(|(n, _)| n == k).map(|(_, v)| v)
}
pub fn put(row: &mut Channels, k: &str, v: Ch) {
	match row.iter_mut().find(|(n, _)| n == k) {
		Some(e) => e.1 = v,
		None => row.push((k.to_string(), v)),
	}
}
/// A row's number channel (None: not there or a point).
pub fn gn(row: &Channels, k: &str) -> Option<f64> {
	match get(row, k)? {
		Ch::Num(x) => Some(*x),
		Ch::Vec(_) => None,
	}
}
/// A row's point channel.
pub fn gv(row: &Channels, k: &str) -> Option<V> {
	match get(row, k)? {
		Ch::Vec(v) => Some(*v),
		Ch::Num(_) => None,
	}
}
/// `lerp(a, b, t)` of the bricks (a point lerps per component; a number against a point reads NaN).
pub fn lerp(a: &Ch, b: &Ch, t: f64) -> Ch {
	match (a, b) {
		(Ch::Vec(x), Ch::Vec(y)) => Ch::Vec([0, 1, 2].map(|i| x[i] + (y[i] - x[i]) * t)),
		(Ch::Vec(x), Ch::Num(_)) => Ch::Vec(x.map(|v| v + (f64::NAN - v) * t)),
		(Ch::Num(x), Ch::Num(y)) => Ch::Num(x + (y - x) * t),
		(Ch::Num(_), Ch::Vec(_)) => Ch::Num(f64::NAN),
	}
}
/// A channel value as JSON.
pub fn ch_val(c: &Ch) -> Value {
	match c {
		Ch::Num(x) => Value::Num(*x),
		Ch::Vec(v) => v_val(*v),
	}
}
pub fn row_val(row: &Channels) -> Value {
	Value::Obj(row.iter().map(|(k, v)| (k.clone(), ch_val(v))).collect())
}
/// A JSON channel object as a row (an array is a point, anything else a number).
pub fn row_of(v: &Value) -> Channels {
	v.as_obj().map(|f| f.iter().map(|(k, x)| (k.clone(), if x.as_arr().is_some() { Ch::Vec(vec3(x)) } else { Ch::Num(num(x)) })).collect()).unwrap_or_default()
}

/// Dense channel rows over a gap, with the held sole runs lockFeet found (`out.holds`: left, right).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dense {
	pub rows: Vec<Channels>,
	pub holds: Option<[Vec<(usize, usize)>; 2]>,
}

/// The JS `Math.hypot` of the bricks.
pub fn hypot(v: &[f64]) -> f64 {
	m3::hypot(v)
}
