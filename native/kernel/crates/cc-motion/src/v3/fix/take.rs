//! The take the fixes work on: the `out` object src/motion3/compiler/compile.js makes (compileMotion), with the fields
//! fix/ reads and writes. Channel values stay JSON-shaped (`Value`): a number, an [x, y, z] array, or a map (fingers), as
//! the JS holds them, so `Array.isArray(v)` is `v.as_arr()` and `typeof v === "number"` is `v.as_f64()`.
//!
//! What the solve keeps besides (the layers rebake makes, the caches the solve fills: ctx.sockets, rims, supports,
//! socketTurns, graspPlans, idle, busy, auto) is the host's, in `ext`. A Rust take owns its maps, so `Out::clone` is
//! what fix/index.js snapshot reads (the fields, the frames, the entries of the shared maps).

use std::collections::BTreeMap;
use std::rc::Rc;

use cc_doc::Value;

use super::ext::V3;

/// A solved pose: the joint positions (s.P) the fixes read; the rest of the solve's state is the host's.
#[derive(Clone)]
pub struct Solved {
	pub p: Vec<V3>,
	pub ext: Option<Rc<dyn std::any::Any>>,
}

impl std::fmt::Debug for Solved {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("Solved").field("p", &self.p).finish()
	}
}

/// One solved frame { s, diag, c }: the pose, the solve's diagnostics (leg_miss_l, arm_miss_r, arm_fold_l, reach_over_r,
/// hold_l: { w }, props: { prop: { point: [x, y, z] } }) and the channel values it was solved from. A solve makes a new
/// frame; nothing changes one in place (the fixes share frames between snapshots, as the JS shares the objects).
#[derive(Clone, Debug)]
pub struct Frame {
	pub s: Solved,
	pub diag: Value,
	pub c: Value,
}

/// One key { f, set, step?, src?, fill? }; `rest` keeps the fields fix/ does not read, in their order.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
	pub f: f64,
	pub set: Value,
	pub src: Option<String>,
	pub fill: bool,
	pub rest: Value,
}

/// The skeleton as fix/ reads it: bone index by name (sk.index), the rest pose (sk.restWorldPos) and whether the rig has
/// head radii (sk.landmarks.headRadii).
#[derive(Clone, Debug, Default)]
pub struct Sk {
	pub index: BTreeMap<String, usize>,
	pub rest_world_pos: Vec<V3>,
	pub head_radii: bool,
}

impl Sk {
	pub fn at(&self, name: &str) -> Option<usize> {
		self.index.get(name).copied()
	}
	/// sk.index[name] where the JS reads it without a check (a bone every rig has).
	pub fn i(&self, name: &str) -> usize {
		self.index[name]
	}
}

/// A scene body as out.objectsAt(i) gives it: its base, its rotation (row-major, R v), half sizes (from the base up the
/// Y axis) and the flags that leave it out.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjBox {
	pub pos: V3,
	pub r: [[f64; 3]; 3],
	pub half: Option<V3>,
	pub ignore: bool,
	pub carried: bool,
}

/// scene.people[id]: the joint names its installed take has.
#[derive(Clone, Debug, Default)]
pub struct Person {
	pub names: Vec<String>,
}

/// scene.objects[id] as fix/ reads it.
#[derive(Clone, Debug, Default)]
pub struct SceneObject {
	pub half: Option<V3>,
	pub ancestors: Vec<String>,
}

/// The scene fix/ reads: the other characters (in the order the scene lists them) and the objects.
#[derive(Clone, Debug, Default)]
pub struct Scene {
	pub people: Vec<(String, Person)>,
	pub objects: BTreeMap<String, SceneObject>,
}

/// Per-side maps frame -> value (ctx.push, ctx.swivel, ctx.skinPush, ctx.fkArm), side "l" or "r".
#[derive(Clone, Debug, Default)]
pub struct Sides<T> {
	pub l: BTreeMap<i64, T>,
	pub r: BTreeMap<i64, T>,
}

impl<T> Sides<T> {
	pub fn of(&self, k: &str) -> &BTreeMap<i64, T> {
		if k == "l" {
			&self.l
		} else {
			&self.r
		}
	}
	pub fn of_mut(&mut self, k: &str) -> &mut BTreeMap<i64, T> {
		if k == "l" {
			&mut self.l
		} else {
			&mut self.r
		}
	}
}

/// ctx.fkArm[k].get(f): the FK arm raised out and its elbow bent (deg).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FkArm {
	pub out: f64,
	pub bend: f64,
}

/// The compile context fix/ reads (ctx): skeleton, spec, scene, and the lever maps the fixes write and pose.js reads.
#[derive(Clone, Debug)]
pub struct Ctx {
	pub sk: Rc<Sk>,
	pub spec: Rc<Value>,
	pub scene: Rc<Scene>,
	pub push: Sides<V3>,
	pub swivel: Sides<f64>,
	pub skin_push: Sides<V3>,
	pub fk_arm: Sides<FkArm>,
}

/// One piece of a retime pass (fix/retime.js): the window's breakpoints and their new times.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
	pub cuts: Vec<f64>,
	pub t: Vec<f64>,
	pub stretch: f64,
}

/// out.timeMap: the passes' maps applied in order (`maps.reduce((x, m) => m(x), f)`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TimeMap {
	pub passes: Vec<Vec<Piece>>,
}

/// One pass's map: inside a window the piecewise line through its cuts, else f.
pub fn map_pass(pieces: &[Piece], f: f64) -> f64 {
	for p in pieces {
		let (cuts, t) = (&p.cuts, &p.t);
		if f < cuts[0] || f > cuts[cuts.len() - 1] {
			continue;
		}
		let mut i = 0;
		while i + 2 < cuts.len() && f > cuts[i + 1] {
			i += 1;
		}
		return t[i] + (t[i + 1] - t[i]) * (f - cuts[i]) / (cuts[i + 1] - cuts[i]);
	}
	f
}

impl TimeMap {
	pub fn at(&self, f: f64) -> f64 {
		self.passes.iter().fold(f, |x, m| map_pass(m, x))
	}
}

/// One QA POP as qa/flight-checks.js popsOf keeps it, by "<joint> <frame>".
#[derive(Clone, Debug, PartialEq)]
pub struct Pop {
	pub kind: String,
	pub msg: String,
	pub frame: i64,
	pub value: f64,
	pub limit: f64,
}

/// out.selfKeys (fix/self-repair.js): a keyed free hand the repair may pull off its key.
#[derive(Clone, Debug, PartialEq)]
pub struct SelfKey {
	pub j: usize,
	pub k: String,
	pub t: V3,
	pub d0: f64,
	pub d1: Option<f64>,
}

/// The take (`out`). Frames are indexed from f0 (out.frames[i] is frame f0 + i); a baked channel is indexed by the
/// absolute frame.
#[derive(Clone, Debug)]
pub struct Out<X: Clone> {
	pub ctx: Ctx,
	pub fps: Option<f64>,
	pub frame_count: usize,
	pub f0: i64,
	pub frames: Vec<Rc<Frame>>,
	pub baked: BTreeMap<String, Vec<Value>>,
	pub keys: Vec<Key>,
	pub time_map: Option<TimeMap>,
	pub flight_pops: Option<Vec<(String, Pop)>>,
	pub flight_moved: Option<Vec<(String, Vec<(i64, V3)>)>>,
	pub flight_runs: Option<Vec<(i64, i64)>>,
	pub self_keys: Option<Vec<SelfKey>>,
	/// Which bake the channels are (a new number each rebake; a snapshot keeps its own): self_hits.rs claspAt reads its
	/// clasps once per bake, as the JS caches them per (out.keys, out.baked) object.
	pub bake: u64,
	/// claspAt's reading: the bake it read and each frame index's clasp.
	pub clasps: std::cell::RefCell<Option<(u64, Vec<bool>)>>,
	pub ext: X,
}

thread_local! {
	static BAKES: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

/// A bake number no other bake of this thread has.
pub fn next_bake() -> u64 {
	BAKES.with(|b| {
		let n = b.get() + 1;
		b.set(n);
		n
	})
}

impl<X: Clone> Out<X> {
	/// out.frames[i] by a frame index that may be out of the take (JS undefined).
	pub fn fr(&self, i: i64) -> Option<&Frame> {
		if i < 0 {
			return None;
		}
		self.frames.get(i as usize).map(|f| &**f)
	}
	pub fn n(&self) -> usize {
		self.frames.len()
	}
	pub fn sk(&self) -> &Sk {
		&self.ctx.sk
	}
	pub fn spec(&self) -> &Value {
		&self.ctx.spec
	}
}

// ---- JSON-shaped reads, as the JS reads them ----

/// `Array.isArray(v)` for a vector: its first three numbers (a missing or non-number one reads NaN, as `undefined` does
/// in arithmetic).
pub fn v3(v: &Value) -> Option<V3> {
	let a = v.as_arr()?;
	let at = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
	Some([at(0), at(1), at(2)])
}

/// A vector as a JSON array.
pub fn vv(p: V3) -> Value {
	Value::Arr(p.iter().map(|x| Value::Num(*x)).collect())
}

/// `x?.[key]` as a number, else None (undefined, or not a number).
pub fn num(v: &Value, key: &str) -> Option<f64> {
	v.get(key).and_then(|x| x.as_f64())
}

/// `x?.[key] ?? d` for a number field.
pub fn num_or(v: &Value, key: &str, d: f64) -> f64 {
	match v.get(key) {
		None | Some(Value::Null) => d,
		Some(Value::Num(n)) => *n,
		// a field that is there but no number reads NaN in arithmetic
		Some(_) => f64::NAN,
	}
}

/// JS truthiness of a JSON value (`undefined` is None).
pub fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

/// `obj?.[a]?.[b]...`.
pub fn at<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a Value> {
	v.path(keys)
}

/// The entries of a list field (`x ?? []`), empty where it is no array.
pub fn list<'a>(v: Option<&'a Value>) -> &'a [Value] {
	v.and_then(|x| x.as_arr()).unwrap_or(&[])
}

/// The fields of an object field (`Object.entries(x ?? {})`), empty where it is no object.
pub fn fields(v: Option<&Value>) -> &[(String, Value)] {
	v.and_then(|x| x.as_obj()).unwrap_or(&[])
}

/// A report value: `{ ... }` with fields in the JS's order.
pub fn obj(fields: Vec<(&str, Value)>) -> Value {
	Value::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub fn n(x: f64) -> Value {
	Value::Num(x)
}

pub fn s(x: impl Into<String>) -> Value {
	Value::Str(x.into())
}

pub fn strs(v: &[String]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Str(x.clone())).collect())
}

/// A JS number in a template literal (`${x}`).
pub fn js(x: f64) -> String {
	crate::math::num_str(x)
}

/// `f${a}-f${b}`.
pub fn span(a: i64, b: i64) -> String {
	format!("f{a}-f{b}")
}
