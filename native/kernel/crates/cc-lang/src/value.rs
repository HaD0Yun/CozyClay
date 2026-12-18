//! Values of the scene language (box-script.mjs "values"): numbers, texts, words, lists, functions, and the three
//! declared kinds (thing, person, shot) with their JSON form (CONTRACT.md, "Declared values"). A declared value is
//! shared by reference, as a JS object is: two names that hold the same value are the same value (`nameOfValue`).

use std::rc::Rc;

use cc_doc::json::fmt_number;
use cc_doc::math;
use cc_doc::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
	pub w: f64,
	pub h: f64,
	pub d: f64,
	pub x: f64,
	pub y: f64,
	pub z: f64,
	pub turn: f64,
	pub color: Option<String>,
	/// A part of a human project's script (`part(shape, ...)`, CONTRACT-HUMAN.md 3.2): its shape, a turn about three
	/// axes, its roundness and the shape's own keys. A plain box has none of them.
	pub part: Option<Box<PartOf>>,
}

/// What a part has beyond a plain box: its shape (a word the kernel does not check), its turn when it is about
/// more than the vertical axis (degrees, applied as an XYZ Euler turn, as a recipe part's `rotation`), its
/// roundness, and the keys the shape reads, written into the recipe part under their own names.
#[derive(Clone, Debug, PartialEq)]
pub struct PartOf {
	pub shape: String,
	pub rot: Option<[f64; 3]>,
	pub round: Option<f64>,
	pub keys: Vec<(String, Value)>,
}

impl Block {
	/// A plain box block.
	pub fn plain(w: f64, h: f64, d: f64, color: Option<String>) -> Block {
		Block { w, h, d, x: 0.0, y: 0.0, z: 0.0, turn: 0.0, color, part: None }
	}
	/// Whether the block is a box the kernel writes itself: no shape but a box, and no key beyond the plain ones.
	pub fn is_box(&self) -> bool {
		self.part.as_ref().map(|p| p.shape == "box" && p.keys.is_empty()).unwrap_or(true)
	}
	/// The block's turn as a recipe part's `rotation` [x, y, z] degrees.
	pub fn rotation(&self) -> [f64; 3] {
		match self.part.as_ref().and_then(|p| p.rot) {
			Some(r) => r,
			None => [0.0, self.turn, 0.0],
		}
	}
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
	pub at: [f64; 3],
	pub turn: f64,
	pub blocks: Vec<Block>,
	/// Places at frames (`pin` on a thing): its travel route over time (crate::moving). Empty: it stands still.
	pub pins: Vec<ThingPin>,
	/// `pin(..., face=keep)`: the thing keeps its own turn along its route instead of facing its way of travel.
	pub keep_turn: bool,
	/// `with(b)`: the name of the thing it goes with over the whole timeline.
	pub with: Option<String>,
	/// `set(...)` of a human project (crate::look_record): the look fields of its record in the page's `object.set`
	/// form (`hidden`, `opacity`, `glow`), the sets of its declaration merged in order. Null: none said.
	pub look: Value,
}

impl Thing {
	/// A thing that stands still and goes with nothing.
	pub fn still(at: [f64; 3], turn: f64, blocks: Vec<Block>) -> Thing {
		Thing { at, turn, blocks, pins: Vec::new(), keep_turn: false, with: None, look: Value::Null }
	}
}

/// A thing's place at a frame (`pin` on a thing), metres; y is the height of its underside.
#[derive(Clone, Debug, PartialEq)]
pub struct ThingPin {
	pub frame: f64,
	pub x: f64,
	pub y: f64,
	pub z: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
	pub frame: f64,
	pub x: f64,
	pub z: f64,
	pub posture: Option<String>,
	pub face: Option<f64>,
	pub y: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
	pub posture: String,
	pub at: [f64; 2],
	pub face: f64,
	pub color: Option<String>,
	pub scale: Option<f64>,
	pub pins: Vec<Pin>,
	/// A person of a human project: a rig figure row, whose posture and travel are its motion (CONTRACT-HUMAN.md 3.1).
	pub rig: bool,
	/// `with(b)`: the name of the thing the person goes with (rides) over the whole timeline.
	pub with: Option<String>,
}

/// Body motion asked in words (`motion("...", who=[...], frames=n)`, CONTRACT-HUMAN.md 3.4): no record, an ask.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
	pub words: String,
	/// The people it names, in the script's order; none: every rig figure.
	pub who: Option<Vec<String>>,
	pub frames: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cam {
	pub frame: Option<f64>,
	pub position: [f64; 3],
	pub look_at: [f64; 3],
	pub focal_mm: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Intent {
	pub size: String,
	pub view: Option<String>,
	pub level: Option<String>,
	pub side: Option<String>,
	pub focal_mm: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
	pub start: f64,
	pub end: f64,
	pub subjects: Option<Vec<String>>,
	pub keys: Vec<Cam>,
	pub exact: Option<Cam>,
	pub intent: Option<Intent>,
	pub over: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Rec {
	Thing(Thing),
	Person(Person),
	Shot(Shot),
	Motion(Motion),
}

impl Rec {
	pub fn kind(&self) -> &'static str {
		match self {
			Rec::Thing(_) => "thing",
			Rec::Person(_) => "person",
			Rec::Shot(_) => "shot",
			Rec::Motion(_) => "motion",
		}
	}
}

/// The math functions a script can call by name (box-script.mjs MATH; `pi` is a number).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathFn {
	Sin,
	Cos,
	Tan,
	Atan2,
	Sqrt,
	Abs,
	Floor,
	Ceil,
	Round,
}

impl MathFn {
	pub fn parse(name: &str) -> Option<MathFn> {
		Some(match name {
			"sin" => MathFn::Sin,
			"cos" => MathFn::Cos,
			"tan" => MathFn::Tan,
			"atan2" => MathFn::Atan2,
			"sqrt" => MathFn::Sqrt,
			"abs" => MathFn::Abs,
			"floor" => MathFn::Floor,
			"ceil" => MathFn::Ceil,
			"round" => MathFn::Round,
			_ => return None,
		})
	}
	pub fn name(self) -> &'static str {
		match self {
			MathFn::Sin => "sin",
			MathFn::Cos => "cos",
			MathFn::Tan => "tan",
			MathFn::Atan2 => "atan2",
			MathFn::Sqrt => "sqrt",
			MathFn::Abs => "abs",
			MathFn::Floor => "floor",
			MathFn::Ceil => "ceil",
			MathFn::Round => "round",
		}
	}
	/// A JS function called with `args` (missing ones are `undefined`, which reads as NaN).
	pub fn call(self, args: &[f64]) -> f64 {
		let a = args.first().copied().unwrap_or(f64::NAN);
		let b = args.get(1).copied().unwrap_or(f64::NAN);
		match self {
			MathFn::Sin => math::sin(math::rad(a)),
			MathFn::Cos => math::cos(math::rad(a)),
			MathFn::Tan => math::tan(math::rad(a)),
			MathFn::Atan2 => (math::atan2(a, b) * 180.0) / math::PI,
			MathFn::Sqrt => {
				if a < 0.0 || a.is_nan() {
					f64::NAN
				} else {
					a.sqrt()
				}
			}
			MathFn::Abs => a.abs(),
			MathFn::Floor => math::floor(a),
			MathFn::Ceil => math::ceil(a),
			MathFn::Round => math::round(a),
		}
	}
}

/// A value while a script runs.
#[derive(Clone, Debug)]
pub enum V {
	/// JS `undefined`: a missing argument, an unbound loop name.
	Undef,
	/// JS `null` (`None`, `null`, what `del` and `facts` give).
	Null,
	Num(f64),
	Str(Rc<str>),
	/// A bare name nothing defines.
	Word(Rc<str>),
	/// A built-in or a def, by name.
	Fn(Rc<str>),
	Math(MathFn),
	List(Rc<Vec<V>>),
	Rec(Rc<Rec>),
}

impl V {
	pub fn is_num(&self) -> bool {
		matches!(self, V::Num(n) if n.is_finite())
	}
	pub fn num(&self) -> Option<f64> {
		match self {
			V::Num(n) if n.is_finite() => Some(*n),
			_ => None,
		}
	}
	pub fn thing(&self) -> Option<&Thing> {
		match self {
			V::Rec(r) => match &**r {
				Rec::Thing(t) => Some(t),
				_ => None,
			},
			_ => None,
		}
	}
	pub fn person(&self) -> Option<&Person> {
		match self {
			V::Rec(r) => match &**r {
				Rec::Person(p) => Some(p),
				_ => None,
			},
			_ => None,
		}
	}
	pub fn shot(&self) -> Option<&Shot> {
		match self {
			V::Rec(r) => match &**r {
				Rec::Shot(s) => Some(s),
				_ => None,
			},
			_ => None,
		}
	}
	pub fn motion(&self) -> Option<&Motion> {
		match self {
			V::Rec(r) => match &**r {
				Rec::Motion(m) => Some(m),
				_ => None,
			},
			_ => None,
		}
	}
	pub fn is_thing(&self) -> bool {
		self.thing().is_some()
	}
	pub fn list(&self) -> Option<&[V]> {
		match self {
			V::List(items) => Some(items),
			_ => None,
		}
	}
	/// A word or a text: what a vocabulary argument may be.
	pub fn text(&self) -> Option<&str> {
		match self {
			V::Word(w) => Some(w),
			V::Str(s) => Some(s),
			_ => None,
		}
	}
	pub fn is_undef(&self) -> bool {
		matches!(self, V::Undef)
	}
	/// JS `v ?? other`: undefined and null give way.
	pub fn or(self, other: V) -> V {
		match self {
			V::Undef | V::Null => other,
			v => v,
		}
	}
	/// JS truthiness of a value (a list by its length).
	pub fn truthy(&self) -> bool {
		match self {
			V::List(items) => !items.is_empty(),
			V::Undef | V::Null => false,
			V::Num(n) => *n != 0.0 && !n.is_nan(),
			V::Str(s) => !s.is_empty(),
			_ => true,
		}
	}
	/// The same object (JS `===` on objects; numbers and texts by value as JS compares them).
	pub fn same_ref(&self, other: &V) -> bool {
		match (self, other) {
			(V::Rec(a), V::Rec(b)) => Rc::ptr_eq(a, b),
			_ => false,
		}
	}
}

/// `round` of box-script.mjs: to 0.001.
pub fn round3(v: f64) -> f64 {
	math::round(v * 1000.0) / 1000.0
}

/// box-script.mjs `describe`.
pub fn describe(v: &V) -> String {
	match v {
		V::Undef | V::Null => "nothing".to_string(),
		V::Num(n) if n.is_finite() => format!("the number {}", fmt_number(round3(*n))),
		V::Str(s) => format!("the text {}", Value::Str(s.to_string()).to_json()),
		V::List(_) => "a list".to_string(),
		V::Word(w) => format!("the unknown name {w}"),
		V::Fn(_) => "a fn".to_string(),
		V::Rec(r) => format!("a {}", r.kind()),
		// a number that is not finite and a JS function have no `kind`
		V::Num(_) | V::Math(_) => "a undefined".to_string(),
	}
}

/// `JSON.stringify(v)`: `None` where a JS engine answers `undefined`.
pub fn js_json(v: &V) -> Option<String> {
	match v {
		V::Undef | V::Math(_) => None,
		_ => Some(to_json_value(v).to_json()),
	}
}

/// The JSON a JS engine writes for a value inside a list or object (undefined and functions become null).
pub fn to_json_value(v: &V) -> Value {
	match v {
		V::Undef | V::Null | V::Math(_) => Value::Null,
		V::Num(n) => {
			if n.is_finite() {
				Value::Num(*n)
			} else {
				Value::Null
			}
		}
		V::Str(s) => Value::Str(s.to_string()),
		V::Word(w) => Value::obj(vec![("kind", Value::str("word")), ("word", Value::str(w.to_string()))]),
		V::Fn(f) => Value::obj(vec![("kind", Value::str("fn")), ("name", Value::str(f.to_string()))]),
		V::List(items) => Value::Arr(items.iter().map(to_json_value).collect()),
		V::Rec(r) => rec_to_value(r),
	}
}

/// How a plain value (`k = 2.5`) is kept in the kernel block between evals: JSON, with a tag where JSON has no
/// form (a math function, undefined, a number that is not finite).
pub fn var_to_value(v: &V) -> Value {
	var_to_value_with(v, &|_| None)
}

/// The same, writing a declared value that is the very value a name holds as `{ "kind": "ref", "name" }`, so the
/// next eval reads the same value again (a JS engine keeps it by reference between evals).
pub fn var_to_value_with(v: &V, name_of: &dyn Fn(&Rc<Rec>) -> Option<String>) -> Value {
	if let V::Rec(r) = v {
		if let Some(name) = name_of(r) {
			return Value::obj(vec![("kind", Value::str("ref")), ("name", Value::str(name))]);
		}
	}
	match v {
		V::Undef => Value::obj(vec![("kind", Value::str("undefined"))]),
		V::Math(m) => Value::obj(vec![("kind", Value::str("math")), ("name", Value::str(m.name()))]),
		V::Num(n) if !n.is_finite() => Value::obj(vec![("kind", Value::str("number")), ("text", Value::str(if n.is_nan() { "NaN" } else if *n > 0.0 { "Infinity" } else { "-Infinity" }))]),
		V::List(items) => Value::Arr(items.iter().map(|item| var_to_value_with(item, name_of)).collect()),
		other => to_json_value(other),
	}
}

/// The inverse of `var_to_value` (and of the JSON form of a declared value).
pub fn var_from_value(v: &Value) -> V {
	var_from_value_with(v, &|_| None)
}

/// The inverse of `var_to_value_with`: a `ref` reads the value the name holds now.
pub fn var_from_value_with(v: &Value, value_of: &dyn Fn(&str) -> Option<Rc<Rec>>) -> V {
	if v.get("kind").and_then(Value::as_str) == Some("ref") {
		return v.get("name").and_then(Value::as_str).and_then(value_of).map(V::Rec).unwrap_or(V::Undef);
	}
	match v {
		Value::Null => V::Null,
		Value::Bool(b) => V::Num(if *b { 1.0 } else { 0.0 }),
		Value::Num(n) => V::Num(*n),
		Value::Str(s) => V::Str(s.as_str().into()),
		Value::Arr(items) => V::List(Rc::new(items.iter().map(|item| var_from_value_with(item, value_of)).collect())),
		Value::Obj(_) => {
			let kind = v.get("kind").and_then(Value::as_str).unwrap_or("");
			match kind {
				"word" => V::Word(v.get("word").and_then(Value::as_str).unwrap_or("").into()),
				"fn" => V::Fn(v.get("name").and_then(Value::as_str).unwrap_or("").into()),
				"math" => v.get("name").and_then(Value::as_str).and_then(MathFn::parse).map(V::Math).unwrap_or(V::Undef),
				"undefined" => V::Undef,
				"number" => V::Num(match v.get("text").and_then(Value::as_str) {
					Some("Infinity") => f64::INFINITY,
					Some("-Infinity") => f64::NEG_INFINITY,
					_ => f64::NAN,
				}),
				_ => rec_from_value(v).map(|r| V::Rec(Rc::new(r))).unwrap_or(V::Null),
			}
		}
	}
}

fn n(v: f64) -> Value {
	Value::Num(v)
}
fn opt_str(s: &Option<String>) -> Value {
	s.clone().map(Value::Str).unwrap_or(Value::Null)
}
fn xyz(p: [f64; 3]) -> Value {
	Value::obj(vec![("x", n(p[0])), ("y", n(p[1])), ("z", n(p[2]))])
}

/// The JSON form of a declared value, fields in the order the JavaScript writes them.
pub fn rec_to_value(r: &Rec) -> Value {
	match r {
		Rec::Thing(t) => {
			let mut f = vec![("kind", Value::str("thing")), ("at", xyz(t.at)), ("turn", n(t.turn)), ("blocks", Value::Arr(t.blocks.iter().map(block_to_value).collect()))];
			// the words of things that move are written only when said, so a still thing's value is round 1's
			if !t.pins.is_empty() {
				f.push(("pins", Value::Arr(t.pins.iter().map(|p| Value::obj(vec![("frame", n(p.frame)), ("x", n(p.x)), ("y", n(p.y)), ("z", n(p.z))])).collect())));
			}
			if t.keep_turn {
				f.push(("face", Value::str("keep")));
			}
			if let Some(w) = &t.with {
				f.push(("with", Value::str(w.clone())));
			}
			if !t.look.is_null() {
				f.push(("look", t.look.clone()));
			}
			Value::obj(f)
		}
		Rec::Person(p) if p.rig => Value::obj(vec![
			("kind", Value::str("person")),
			("figure", Value::str("rig")),
			("at", Value::obj(vec![("x", n(p.at[0])), ("z", n(p.at[1]))])),
			("face", n(p.face)),
			("color", opt_str(&p.color)),
			("scale", p.scale.map(n).unwrap_or(Value::Null)),
		])
		.with_field("with", p.with.as_ref().map(|w| Value::str(w.clone()))),
		Rec::Motion(m) => Value::obj(vec![
			("kind", Value::str("motion")),
			("words", Value::str(m.words.clone())),
			("who", m.who.as_ref().map(|l| Value::Arr(l.iter().map(|x| Value::str(x.clone())).collect())).unwrap_or(Value::Null)),
			("frames", m.frames.map(n).unwrap_or(Value::Null)),
		]),
		Rec::Person(p) => Value::obj(vec![
			("kind", Value::str("person")),
			("posture", Value::str(p.posture.clone())),
			("at", Value::obj(vec![("x", n(p.at[0])), ("z", n(p.at[1]))])),
			("face", n(p.face)),
			("color", opt_str(&p.color)),
			("scale", p.scale.map(n).unwrap_or(Value::Null)),
			(
				"pins",
				Value::Arr(
					p.pins
						.iter()
						.map(|pin| {
							let mut f = vec![("frame", n(pin.frame)), ("x", n(pin.x)), ("z", n(pin.z))];
							if let Some(posture) = &pin.posture {
								f.push(("posture", Value::str(posture.clone())));
							}
							if let Some(face) = pin.face {
								f.push(("face", n(face)));
							}
							if let Some(y) = pin.y {
								f.push(("y", n(y)));
							}
							Value::obj(f)
						})
						.collect(),
				),
			),
		])
		.with_field("with", p.with.as_ref().map(|w| Value::str(w.clone()))),
		Rec::Shot(s) => {
			let cam = |c: &Cam| {
				let mut f = Vec::new();
				if let Some(frame) = c.frame {
					f.push(("frame", n(frame)));
				}
				f.push(("position", xyz(c.position)));
				f.push(("lookAt", xyz(c.look_at)));
				f.push(("focalMm", n(c.focal_mm)));
				Value::obj(f)
			};
			let mut f = vec![
				("kind", Value::str("shot")),
				("start", n(s.start)),
				("end", n(s.end)),
				("subjects", s.subjects.as_ref().map(|l| Value::Arr(l.iter().map(|x| Value::str(x.clone())).collect())).unwrap_or(Value::Null)),
				("keys", Value::Arr(s.keys.iter().map(cam).collect())),
			];
			if let Some(exact) = &s.exact {
				f.push(("exact", cam(exact)));
			}
			if let Some(i) = &s.intent {
				let mut g = vec![("size", Value::str(i.size.clone()))];
				if let Some(v) = &i.view {
					g.push(("view", Value::str(v.clone())));
				}
				if let Some(v) = &i.level {
					g.push(("level", Value::str(v.clone())));
				}
				if let Some(v) = &i.side {
					g.push(("side", Value::str(v.clone())));
				}
				if let Some(v) = i.focal_mm {
					g.push(("focalMm", n(v)));
				}
				f.push(("intent", Value::obj(g)));
			}
			if let Some(o) = &s.over {
				f.push(("over", Value::str(o.clone())));
			}
			Value::obj(f)
		}
	}
}

/// A block's JSON form: `{ w, h, d, x, y, z, turn, color }` for a plain box (as round 1 writes it); a part adds its
/// shape first, its turn as three numbers when it turns about more than the vertical, `round` and `keys`
/// (CONTRACT-HUMAN.md 3.2).
fn block_to_value(b: &Block) -> Value {
	let Some(p) = &b.part else {
		return Value::obj(vec![("w", n(b.w)), ("h", n(b.h)), ("d", n(b.d)), ("x", n(b.x)), ("y", n(b.y)), ("z", n(b.z)), ("turn", n(b.turn)), ("color", opt_str(&b.color))]);
	};
	let turn = match p.rot {
		Some(r) => Value::Arr(r.iter().map(|v| n(*v)).collect()),
		None => n(b.turn),
	};
	let mut f = vec![("shape", Value::str(p.shape.clone())), ("w", n(b.w)), ("h", n(b.h)), ("d", n(b.d)), ("x", n(b.x)), ("y", n(b.y)), ("z", n(b.z)), ("turn", turn), ("color", opt_str(&b.color))];
	if let Some(r) = p.round {
		f.push(("round", n(r)));
	}
	if !p.keys.is_empty() {
		f.push(("keys", Value::Obj(p.keys.clone())));
	}
	Value::obj(f)
}

fn block_of(b: &Value) -> Block {
	let mut block = Block { w: num_of(b.get("w")), h: num_of(b.get("h")), d: num_of(b.get("d")), x: num_of(b.get("x")), y: num_of(b.get("y")), z: num_of(b.get("z")), turn: num_of(b.get("turn")), color: str_of(b.get("color")), part: None };
	if let Some(shape) = str_of(b.get("shape")) {
		let rot = b.get("turn").and_then(Value::as_arr).map(|a| [0, 1, 2].map(|i| a.get(i).and_then(Value::as_f64).unwrap_or(0.0)));
		block.part = Some(Box::new(PartOf { shape, rot, round: b.get("round").and_then(Value::as_f64), keys: b.get("keys").and_then(Value::as_obj).map(|k| k.to_vec()).unwrap_or_default() }));
	}
	block
}

fn num_of(v: Option<&Value>) -> f64 {
	v.and_then(Value::as_f64).unwrap_or(0.0)
}
fn str_of(v: Option<&Value>) -> Option<String> {
	v.and_then(Value::as_str).map(str::to_string)
}
fn xyz_of(v: Option<&Value>) -> [f64; 3] {
	let v = v.unwrap_or(&Value::Null);
	[num_of(v.get("x")), num_of(v.get("y")), num_of(v.get("z"))]
}
fn cam_of(v: &Value) -> Cam {
	Cam { frame: v.get("frame").and_then(Value::as_f64), position: xyz_of(v.get("position")), look_at: xyz_of(v.get("lookAt")), focal_mm: num_of(v.get("focalMm")) }
}

/// A declared value from its JSON form; `None` for anything else.
pub fn rec_from_value(v: &Value) -> Option<Rec> {
	match v.get("kind").and_then(Value::as_str)? {
		"thing" => Some(Rec::Thing(Thing {
			at: xyz_of(v.get("at")),
			turn: num_of(v.get("turn")),
			blocks: v.get("blocks").and_then(Value::as_arr).unwrap_or(&[]).iter().map(block_of).collect(),
			pins: v.get("pins").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|p| ThingPin { frame: num_of(p.get("frame")), x: num_of(p.get("x")), y: num_of(p.get("y")), z: num_of(p.get("z")) }).collect(),
			keep_turn: v.get("face").and_then(Value::as_str) == Some("keep"),
			with: str_of(v.get("with")),
			look: v.get("look").cloned().unwrap_or(Value::Null),
		})),
		"motion" => Some(Rec::Motion(Motion {
			words: str_of(v.get("words")).unwrap_or_default(),
			who: v.get("who").and_then(Value::as_arr).map(|l| l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()),
			frames: v.get("frames").and_then(Value::as_f64),
		})),
		"person" if v.get("figure").and_then(Value::as_str) == Some("rig") => {
			let at = v.get("at").unwrap_or(&Value::Null);
			Some(Rec::Person(Person { posture: "stand".into(), at: [num_of(at.get("x")), num_of(at.get("z"))], face: num_of(v.get("face")), color: str_of(v.get("color")), scale: v.get("scale").and_then(Value::as_f64), pins: vec![], rig: true, with: str_of(v.get("with")) }))
		}
		"person" => {
			let at = v.get("at").unwrap_or(&Value::Null);
			Some(Rec::Person(Person {
				posture: str_of(v.get("posture")).unwrap_or_else(|| "stand".into()),
				at: [num_of(at.get("x")), num_of(at.get("z"))],
				face: num_of(v.get("face")),
				color: str_of(v.get("color")),
				scale: v.get("scale").and_then(Value::as_f64),
				pins: v
					.get("pins")
					.and_then(Value::as_arr)
					.unwrap_or(&[])
					.iter()
					.map(|p| Pin { frame: num_of(p.get("frame")), x: num_of(p.get("x")), z: num_of(p.get("z")), posture: str_of(p.get("posture")), face: p.get("face").and_then(Value::as_f64), y: p.get("y").and_then(Value::as_f64) })
					.collect(),
				rig: false,
				with: str_of(v.get("with")),
			}))
		}
		"shot" => Some(Rec::Shot(Shot {
			start: num_of(v.get("start")),
			end: num_of(v.get("end")),
			subjects: v.get("subjects").and_then(Value::as_arr).map(|l| l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()),
			keys: v.get("keys").and_then(Value::as_arr).unwrap_or(&[]).iter().map(cam_of).collect(),
			exact: v.get("exact").filter(|e| !e.is_null()).map(cam_of),
			intent: v.get("intent").filter(|e| !e.is_null()).map(|i| Intent {
				size: str_of(i.get("size")).unwrap_or_default(),
				view: str_of(i.get("view")),
				level: str_of(i.get("level")),
				side: str_of(i.get("side")),
				focal_mm: i.get("focalMm").and_then(Value::as_f64),
			}),
			over: str_of(v.get("over")),
		})),
		_ => None,
	}
}

/// The world box of a thing's corners (box-script.mjs thingBounds): [minx, maxx, miny, maxy, minz, maxz].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
	pub minx: f64,
	pub maxx: f64,
	pub miny: f64,
	pub maxy: f64,
	pub minz: f64,
	pub maxz: f64,
}

/// local (x, z) turned by yaw deg: local +z goes to (sin, cos), local +x to (cos, -sin)
pub fn yaw(x: f64, z: f64, deg: f64) -> (f64, f64) {
	let c = math::cos(math::rad(deg));
	let s = math::sin(math::rad(deg));
	(x * c + z * s, -x * s + z * c)
}

fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a < b {
		a
	} else {
		b
	}
}
fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a > b {
		a
	} else {
		b
	}
}

/// The rotation matrix of an XYZ Euler turn in degrees (a recipe part's `rotation`, as the Studio applies it), rows.
pub fn euler_matrix(r: [f64; 3]) -> [[f64; 3]; 3] {
	let (a, b) = (math::cos(math::rad(r[0])), math::sin(math::rad(r[0])));
	let (c, d) = (math::cos(math::rad(r[1])), math::sin(math::rad(r[1])));
	let (e, f) = (math::cos(math::rad(r[2])), math::sin(math::rad(r[2])));
	let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
	[[c * e, -c * f, d], [af + be * d, ae - bf * d, -b * c], [bf - ae * d, be + af * d, a * c]]
}

/// The XYZ Euler turn in degrees of a rotation matrix (the inverse of `euler_matrix` the Studio uses).
pub fn euler_of(m: [[f64; 3]; 3]) -> [f64; 3] {
	let m13 = m[0][2].clamp(-1.0, 1.0);
	let y = math::atan2(m13, math::sqrt(1.0 - m13 * m13));
	let (x, z) = if m13.abs() < 0.9999999 { (math::atan2(-m[1][2], m[2][2]), math::atan2(-m[0][1], m[0][0])) } else { (math::atan2(m[2][1], m[1][1]), 0.0) };
	[x, y, z].map(math::deg)
}

fn mat_mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
	let mut out = [[0.0; 3]; 3];
	for (i, row) in out.iter_mut().enumerate() {
		for (j, cell) in row.iter_mut().enumerate() {
			*cell = (0..3).map(|k| a[i][k] * b[k][j]).sum();
		}
	}
	out
}

/// A part's turn about three axes after its thing turns `yaw` degrees about the vertical.
pub fn turned_rot(rot: [f64; 3], yaw: f64) -> [f64; 3] {
	if rot[0] == 0.0 && rot[2] == 0.0 {
		return [0.0, rot[1] + yaw, 0.0];
	}
	euler_of(mat_mul(euler_matrix([0.0, yaw, 0.0]), euler_matrix(rot)))
}

pub fn thing_bounds(t: &Thing) -> Bounds {
	let mut b = Bounds { minx: f64::INFINITY, maxx: f64::NEG_INFINITY, miny: f64::INFINITY, maxy: f64::NEG_INFINITY, minz: f64::INFINITY, maxz: f64::NEG_INFINITY };
	for k in &t.blocks {
		if let Some(rot) = k.part.as_ref().and_then(|p| p.rot).filter(|r| r[0] != 0.0 || r[2] != 0.0) {
			// a part turned about more than the vertical: the corners of its box, turned about its middle
			let m = euler_matrix(rot);
			for cx in [-1.0, 1.0] {
				for cy in [-1.0, 1.0] {
					for cz in [-1.0, 1.0] {
						let l = [cx * k.w / 2.0, cy * k.h / 2.0, cz * k.d / 2.0];
						let p = [0, 1, 2].map(|i| m[i][0] * l[0] + m[i][1] * l[1] + m[i][2] * l[2]);
						let (wx, wz) = yaw(k.x + p[0], k.z + p[2], t.turn);
						let wy = t.at[1] + k.y + k.h / 2.0 + p[1];
						b.minx = js_min(b.minx, t.at[0] + wx);
						b.maxx = js_max(b.maxx, t.at[0] + wx);
						b.minz = js_min(b.minz, t.at[2] + wz);
						b.maxz = js_max(b.maxz, t.at[2] + wz);
						b.miny = js_min(b.miny, wy);
						b.maxy = js_max(b.maxy, wy);
					}
				}
			}
			continue;
		}
		// a part whose turn is written as three angles turns about the vertical by the middle one here
		let turn = k.part.as_ref().and_then(|p| p.rot).map(|r| r[1]).unwrap_or(k.turn);
		for (cx, cz) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
			let (lx, lz) = yaw((cx * k.w) / 2.0, (cz * k.d) / 2.0, turn);
			let (wx, wz) = yaw(k.x + lx, k.z + lz, t.turn);
			b.minx = js_min(b.minx, t.at[0] + wx);
			b.maxx = js_max(b.maxx, t.at[0] + wx);
			b.minz = js_min(b.minz, t.at[2] + wz);
			b.maxz = js_max(b.maxz, t.at[2] + wz);
		}
		b.miny = js_min(b.miny, t.at[1] + k.y);
		b.maxy = js_max(b.maxy, t.at[1] + k.y + k.h);
	}
	b
}

/// A thing's boxes in world terms: each with its underside middle and its turn.
pub fn world_blocks(t: &Thing) -> Vec<Block> {
	t.blocks
		.iter()
		.map(|k| {
			let (wx, wz) = yaw(k.x, k.z, t.turn);
			let mut part = k.part.clone();
			if let Some(p) = part.as_mut() {
				p.rot = p.rot.map(|r| turned_rot(r, t.turn));
			}
			Block { x: t.at[0] + wx, y: t.at[1] + k.y, z: t.at[2] + wz, turn: t.turn + k.turn, part, ..k.clone() }
		})
		.collect()
}

pub fn js_math_min(values: &[f64]) -> f64 {
	values.iter().fold(f64::INFINITY, |a, b| js_min(a, *b))
}
pub fn js_math_max(values: &[f64]) -> f64 {
	values.iter().fold(f64::NEG_INFINITY, |a, b| js_max(a, *b))
}

/// A JSON object with one more field at its end when there is a value for it.
trait WithField {
	fn with_field(self, key: &str, value: Option<Value>) -> Value;
}
impl WithField for Value {
	fn with_field(mut self, key: &str, value: Option<Value>) -> Value {
		if let Some(v) = value {
			self.set(key, v);
		}
		self
	}
}
