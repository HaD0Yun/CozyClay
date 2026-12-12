//! The shared types every lane reads and none changes: the scene (def) and the spec that go into the engine, the clip
//! and the report (aux) that come out, and the JS object with its key order. Field names are the JS's, in snake case
//! where Rust wants it; a field the JS leaves out is None. Values whose shape is the writer's own words (an action's
//! options) stay JsVal: the module that reads a word parses it, as the JS does, with the JS's refusal text.
//! The engine's working state (a body frame, a character, a key, a prop as it moves) is in `state`.
use crate::js::JsVal;
use crate::math::{Q, V3};

/// A JS object used as a map: its keys in JS order (integer-like keys first, ascending, then the others in the order
/// they were put in), as Object.keys / entries / values and JSON.stringify read it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Obj<V>(pub Vec<(String, V)>);

/// A key that JS orders as an array index: a canonical decimal integer under 2^32 - 1.
pub fn index_key(k: &str) -> Option<u32> {
	let n: u32 = k.parse().ok()?;
	(n != u32::MAX && n.to_string() == k).then_some(n)
}

impl<V> Obj<V> {
	pub fn new() -> Self {
		Obj(Vec::new())
	}
	pub fn get(&self, k: &str) -> Option<&V> {
		self.0.iter().find(|(x, _)| x == k).map(|(_, v)| v)
	}
	pub fn get_mut(&mut self, k: &str) -> Option<&mut V> {
		self.0.iter_mut().find(|(x, _)| x == k).map(|(_, v)| v)
	}
	pub fn has(&self, k: &str) -> bool {
		self.0.iter().any(|(x, _)| x == k)
	}
	/// `o[k] = v`: in place when the key is there, else at its JS place.
	pub fn set(&mut self, k: &str, v: V) {
		if let Some(slot) = self.get_mut(k) {
			*slot = v;
			return;
		}
		let at = match index_key(k) {
			Some(n) => self.0.iter().position(|(x, _)| index_key(x).is_none_or(|m| m > n)).unwrap_or(self.0.len()),
			None => self.0.len(),
		};
		self.0.insert(at, (k.to_string(), v));
	}
	pub fn keys(&self) -> impl Iterator<Item = &str> {
		self.0.iter().map(|(k, _)| k.as_str())
	}
	pub fn values(&self) -> impl Iterator<Item = &V> {
		self.0.iter().map(|(_, v)| v)
	}
}

// ---- in: the scene as the engine takes it (buildClip's def) ----

/// buildClip's def: the scene with what the motion tool set on it (moves, the bodies' world scale, assist).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Def {
	pub frames: f64,
	pub characters: Vec<DefCharacter>,
	/// Props and lines as the scene lists them (line.js splitLines moves a line to `lines`).
	pub props: Vec<DefProp>,
	pub lines: Option<Vec<DefProp>>,
	/// The look the bodies are drawn in (parts.js withFigure), when a spec names a body's part, joint or chest.
	pub figure: Option<String>,
	/// false: the reach assist is off (the scene's assist: false).
	pub assist: Option<bool>,
	/// Any other field of the scene, as written.
	pub more: Vec<(String, JsVal)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefCharacter {
	pub id: String,
	/// [x, z] on the floor.
	pub at: [f64; 2],
	/// Degrees about Y, 0 = facing +Z.
	pub heading: f64,
	/// The body's size (1: the rig's own).
	pub scale: Option<f64>,
	pub tint: Option<String>,
	pub more: Vec<(String, JsVal)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefProp {
	pub id: String,
	/// [w, h, d]; a line has none.
	pub size: Option<V3>,
	/// The box centre (a line: its middle).
	pub at: V3,
	/// Degrees about Y.
	pub turn: Option<f64>,
	pub moves: Option<bool>,
	pub hollow: Option<bool>,
	/// "sphere" draws a ball.
	pub shape: Option<String>,
	pub mass: Option<f64>,
	/// The drawn parts (parts.js): each { name, size, at, ... } as written.
	pub parts: Option<JsVal>,
	/// A line: { length, thick }.
	pub line: Option<JsVal>,
	pub kind: Option<String>,
	pub more: Vec<(String, JsVal)>,
	/// The size as the scene wrote it (a ball's [d] too): what the clip carries (clip.js addProp keeps p.size).
	pub size_given: Option<JsVal>,
}

// ---- in: the spec ----

/// The spec: { demo, <character or prop id>: [[frame, verb, options?], ...] } in its key order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spec {
	pub demo: Option<String>,
	pub tracks: Obj<Vec<Action>>,
	/// A key whose value is not a list of actions, as written.
	pub more: Vec<(String, JsVal)>,
}

/// One written action. The frame and verb as written (a frame the engine refuses is refused where the JS does);
/// options: the object of words, as written (Undef when the action has none).
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
	pub f: JsVal,
	pub verb: JsVal,
	pub o: JsVal,
	/// Items past the third, as written.
	pub rest: Vec<JsVal>,
}

// ---- out: the clip (clip.js lowvis.clip.v1, as built: float32 tracks) ----

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clip {
	pub schema: String,
	pub demo: String,
	pub engine: String,
	pub fps: f64,
	pub frame_count: usize,
	pub joints: Vec<String>,
	pub characters: Vec<ClipCharacter>,
	pub props: Vec<ClipProp>,
	pub lines: Option<Vec<ClipLine>>,
	/// Free form ({ joined? } from the engine).
	pub stats: JsVal,
	pub notes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipCharacter {
	pub id: String,
	pub scale: Option<f64>,
	pub tint: Option<String>,
	/// F * 17 * 3 world positions (float32).
	pub pos: Vec<f32>,
	/// F * 17 * 4 world rotations from rest (float32).
	pub quat: Vec<f32>,
	/// Per frame: 1 the left hand holds, 2 the right, 3 both, 0 neither (a Uint8Array).
	pub holds: Option<Vec<u8>>,
	/// Per hold of a prop: { hand, from, prop, off }.
	pub turns: Option<JsVal>,
	/// Per key that put a point of a hand on a surface: { hand, from, on, with, off }.
	pub touches: Option<JsVal>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipProp {
	pub id: String,
	pub size: V3,
	pub shape: Option<String>,
	/// N * 3 box centres (N = 1 static, F moving), float32.
	pub pos: Vec<f32>,
	pub quat: Vec<f32>,
	/// Per frame of a moving prop: the ids of what carries it as the frame ends.
	pub by: Option<Vec<Vec<String>>>,
	/// Per frame (a prop with hide / show keys): 1 drawn, 0 hidden.
	pub shown: Option<Vec<u8>>,
	/// The size as the scene wrote it (DefProp size_given), written in its place when there is one.
	pub size_given: Option<JsVal>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipLine {
	pub id: String,
	pub length: f64,
	pub thick: f64,
	pub segments: usize,
	/// F * (segments + 1) * 3 world points, float32.
	pub points: Vec<f32>,
	pub by: Vec<Vec<String>>,
	pub shown: Option<Vec<u8>>,
}

// ---- out: the report (buildClip's aux) ----

/// buildClip's aux: per-frame flags and the events the checks and the motion tool's rows read. A field the JS writes
/// only in some builds is None when absent. The entries' shapes vary with the words used: JsVal where they do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aux {
	/// Per character, per frame: [left planted, right planted].
	pub contacts: Obj<Vec<[bool; 2]>>,
	/// Per prop, per frame: the holder id or null.
	pub holders: Obj<Vec<JsVal>>,
	pub placed: Vec<JsVal>,
	pub grips: Obj<Vec<JsVal>>,
	pub keyed: Obj<Vec<bool>>,
	pub slid: Obj<bool>,
	pub rolling: Obj<Vec<bool>>,
	pub releases: Vec<JsVal>,
	pub launches: Vec<JsVal>,
	pub key_starts: Vec<JsVal>,
	/// Per character, per frame: [L hand, R hand, L foot, R foot] reach entries (null or { key, d, ... }).
	pub reach: Obj<Vec<JsVal>>,
	/// Per character, per frame: the reach assist's [bend, drop] or [bend, drop, back, low].
	pub assist: Obj<Vec<JsVal>>,
	/// Per character, per frame: each hand's aim weight.
	pub aimed: Obj<Vec<[f64; 2]>>,
	/// { added, dropped }.
	pub repeat: JsVal,
	pub seats: Vec<JsVal>,
	pub walks: Vec<JsVal>,
	pub rides: Option<Vec<JsVal>>,
	pub mass: Option<Obj<f64>>,
	pub load: Option<JsVal>,
	pub flights: Option<Vec<JsVal>>,
	pub legs: Option<Vec<JsVal>>,
	pub raised: Option<Vec<JsVal>>,
	pub touch: Option<JsVal>,
	pub carried: Option<Obj<f64>>,
	pub lines: Option<JsVal>,
	pub line_solids: Option<JsVal>,
	/// Any other field, as the JS wrote it (a port that writes one names it here at the join).
	pub more: Vec<(String, JsVal)>,
}

/// What a whole build gives: buildClip's { clip, aux }.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Built {
	pub clip: Clip,
	pub aux: Aux,
}

/// A thrown engine refusal: the JS's message, word for word (text the writer reads), or another failure (a JS
/// TypeError has no Rust twin: a port reports one as Other with its own words).
#[derive(Clone, Debug, PartialEq)]
pub enum Thrown {
	Refusal(String),
	Other(String),
}
pub type Res<T> = Result<T, Thrown>;

/// A pose as solve.js gives it: 17 world positions and rotations, and what the solve adds (lead, slow, assist, ...).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PoseCore {
	pub pos: Vec<V3>,
	pub quat: Vec<Q>,
}

// ---- to and from JS values (the oracle's corpus lines and output files) ----
use crate::js::{FromJs, ToJs};

fn more_of(fields: &[(String, JsVal)], known: &[&str]) -> Vec<(String, JsVal)> {
	fields.iter().filter(|(k, _)| !known.contains(&k.as_str())).cloned().collect()
}
fn opt<T: FromJs>(v: &JsVal) -> Option<T> {
	if matches!(v, JsVal::Undef) {
		None
	} else {
		Some(T::from_js(v))
	}
}
fn fields(v: &JsVal) -> &[(String, JsVal)] {
	match v {
		JsVal::Obj(f) => f,
		_ => &[],
	}
}

impl FromJs for DefCharacter {
	fn from_js(v: &JsVal) -> Self {
		let at = v.get("at").arr().unwrap_or(&[]);
		DefCharacter {
			id: String::from_js(v.get("id")),
			at: [at.first().and_then(|x| x.num()).unwrap_or(f64::NAN), at.get(1).and_then(|x| x.num()).unwrap_or(f64::NAN)],
			heading: v.get("heading").num().unwrap_or(f64::NAN),
			scale: opt(v.get("scale")),
			tint: opt(v.get("tint")),
			more: more_of(fields(v), &["id", "at", "heading", "scale", "tint"]),
		}
	}
}
impl FromJs for DefProp {
	fn from_js(v: &JsVal) -> Self {
		DefProp {
			id: String::from_js(v.get("id")),
			size: opt(v.get("size")),
			at: <[f64; 3]>::from_js(v.get("at")),
			turn: opt(v.get("turn")),
			moves: opt(v.get("moves")),
			hollow: opt(v.get("hollow")),
			shape: opt(v.get("shape")),
			mass: opt(v.get("mass")),
			parts: opt(v.get("parts")),
			line: opt(v.get("line")),
			kind: opt(v.get("kind")),
			more: more_of(fields(v), &["id", "size", "at", "turn", "moves", "hollow", "shape", "mass", "parts", "line", "kind"]),
			size_given: if matches!(v.get("size"), JsVal::Undef) { None } else { Some(v.get("size").clone()) },
		}
	}
}
impl FromJs for Def {
	fn from_js(v: &JsVal) -> Self {
		Def {
			frames: v.get("frames").num().unwrap_or(f64::NAN),
			characters: Vec::from_js(v.get("characters")),
			props: Vec::from_js(v.get("props")),
			lines: opt(v.get("lines")),
			figure: opt(v.get("figure")),
			assist: opt(v.get("assist")),
			more: more_of(fields(v), &["frames", "characters", "props", "lines", "figure", "assist"]),
		}
	}
}
impl FromJs for Action {
	fn from_js(v: &JsVal) -> Self {
		let a = v.arr().unwrap_or(&[]);
		Action { f: a.first().cloned().unwrap_or_default(), verb: a.get(1).cloned().unwrap_or_default(), o: a.get(2).cloned().unwrap_or_default(), rest: a.iter().skip(3).cloned().collect() }
	}
}
impl FromJs for Spec {
	fn from_js(v: &JsVal) -> Self {
		let mut s = Spec::default();
		for (k, x) in fields(v) {
			match (k.as_str(), x) {
				("demo", JsVal::Str(d)) => s.demo = Some(d.clone()),
				(_, JsVal::Arr(items)) => s.tracks.set(k, items.iter().map(Action::from_js).collect()),
				_ => s.more.push((k.clone(), x.clone())),
			}
		}
		s
	}
}

fn f32s(v: &[f32]) -> JsVal {
	JsVal::Typed("f32".into(), v.iter().map(|x| *x as f64).collect())
}
fn u8s(v: &[u8]) -> JsVal {
	JsVal::Typed("u8".into(), v.iter().map(|x| *x as f64).collect())
}
fn push(f: &mut Vec<(String, JsVal)>, k: &str, v: JsVal) {
	f.push((k.to_string(), v));
}
impl ToJs for ClipCharacter {
	fn to_js(&self) -> JsVal {
		let mut f = Vec::new();
		push(&mut f, "id", self.id.to_js());
		push(&mut f, "pos", f32s(&self.pos));
		push(&mut f, "quat", f32s(&self.quat));
		if let Some(s) = self.scale {
			push(&mut f, "scale", s.to_js());
		}
		if let Some(t) = &self.tint {
			push(&mut f, "tint", t.to_js());
		}
		if let Some(h) = &self.holds {
			push(&mut f, "holds", u8s(h));
		}
		if let Some(t) = &self.turns {
			push(&mut f, "turns", t.clone());
		}
		if let Some(t) = &self.touches {
			push(&mut f, "touches", t.clone());
		}
		JsVal::object(f)
	}
}
impl ToJs for ClipProp {
	fn to_js(&self) -> JsVal {
		let mut f = Vec::new();
		push(&mut f, "id", self.id.to_js());
		push(&mut f, "size", self.size_given.clone().unwrap_or_else(|| self.size.to_js()));
		push(&mut f, "pos", f32s(&self.pos));
		push(&mut f, "quat", f32s(&self.quat));
		if let Some(s) = &self.shape {
			push(&mut f, "shape", s.to_js());
		}
		if let Some(b) = &self.by {
			push(&mut f, "by", b.to_js());
		}
		if let Some(s) = &self.shown {
			push(&mut f, "shown", s.iter().map(|x| *x as f64).collect::<Vec<f64>>().to_js());
		}
		JsVal::object(f)
	}
}
impl ToJs for ClipLine {
	fn to_js(&self) -> JsVal {
		let mut f = Vec::new();
		push(&mut f, "id", self.id.to_js());
		push(&mut f, "length", self.length.to_js());
		push(&mut f, "thick", self.thick.to_js());
		push(&mut f, "segments", (self.segments as f64).to_js());
		push(&mut f, "points", f32s(&self.points));
		push(&mut f, "by", self.by.to_js());
		if let Some(s) = &self.shown {
			push(&mut f, "shown", s.iter().map(|x| *x as f64).collect::<Vec<f64>>().to_js());
		}
		JsVal::object(f)
	}
}
impl ToJs for Clip {
	fn to_js(&self) -> JsVal {
		let mut f = Vec::new();
		push(&mut f, "schema", self.schema.to_js());
		push(&mut f, "demo", self.demo.to_js());
		push(&mut f, "engine", self.engine.to_js());
		push(&mut f, "fps", self.fps.to_js());
		push(&mut f, "frameCount", (self.frame_count as f64).to_js());
		push(&mut f, "joints", self.joints.to_js());
		push(&mut f, "characters", self.characters.to_js());
		push(&mut f, "props", self.props.to_js());
		push(&mut f, "stats", self.stats.clone());
		push(&mut f, "notes", self.notes.to_js());
		if let Some(l) = &self.lines {
			push(&mut f, "lines", l.to_js());
		}
		JsVal::object(f)
	}
}
impl ToJs for Aux {
	fn to_js(&self) -> JsVal {
		let mut f = Vec::new();
		let pairs = |o: &Obj<Vec<[bool; 2]>>| JsVal::object(o.0.iter().map(|(k, v)| (k.clone(), JsVal::array(v.iter().map(|p| JsVal::array(vec![JsVal::Bool(p[0]), JsVal::Bool(p[1])])).collect()))).collect());
		push(&mut f, "contacts", pairs(&self.contacts));
		push(&mut f, "holders", self.holders.to_js());
		push(&mut f, "placed", self.placed.to_js());
		push(&mut f, "grips", self.grips.to_js());
		push(&mut f, "keyed", self.keyed.to_js());
		push(&mut f, "slid", self.slid.to_js());
		push(&mut f, "rolling", self.rolling.to_js());
		push(&mut f, "releases", self.releases.to_js());
		push(&mut f, "launches", self.launches.to_js());
		push(&mut f, "keyStarts", self.key_starts.to_js());
		push(&mut f, "reach", self.reach.to_js());
		push(&mut f, "assist", self.assist.to_js());
		push(&mut f, "aimed", JsVal::object(self.aimed.0.iter().map(|(k, v)| (k.clone(), JsVal::array(v.iter().map(|p| JsVal::array(vec![JsVal::Num(p[0]), JsVal::Num(p[1])])).collect()))).collect()));
		push(&mut f, "repeat", self.repeat.clone());
		push(&mut f, "seats", self.seats.to_js());
		push(&mut f, "walks", self.walks.to_js());
		let mut some = |k: &str, v: Option<JsVal>| {
			if let Some(v) = v {
				f.push((k.to_string(), v));
			}
		};
		some("rides", self.rides.as_ref().map(|x| x.to_js()));
		some("mass", self.mass.as_ref().map(|x| x.to_js()));
		some("load", self.load.clone());
		some("flights", self.flights.as_ref().map(|x| x.to_js()));
		some("legs", self.legs.as_ref().map(|x| x.to_js()));
		some("raised", self.raised.as_ref().map(|x| x.to_js()));
		some("touch", self.touch.clone());
		some("carried", self.carried.as_ref().map(|x| x.to_js()));
		some("lines", self.lines.clone());
		some("lineSolids", self.line_solids.clone());
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}

impl FromJs for Aux {
	fn from_js(v: &JsVal) -> Self {
		let pairs = |x: &JsVal| Obj(fields(x).iter().map(|(k, list)| (k.clone(), list.arr().unwrap_or(&[]).iter().map(|p| [p.get("0").bool().unwrap_or(false), p.get("1").bool().unwrap_or(false)]).collect())).collect());
		let nums2 = |x: &JsVal| Obj(fields(x).iter().map(|(k, list)| (k.clone(), list.arr().unwrap_or(&[]).iter().map(|p| [p.get("0").num().unwrap_or(f64::NAN), p.get("1").num().unwrap_or(f64::NAN)]).collect())).collect());
		Aux {
			contacts: pairs(v.get("contacts")),
			holders: FromJs::from_js(v.get("holders")),
			placed: FromJs::from_js(v.get("placed")),
			grips: FromJs::from_js(v.get("grips")),
			keyed: FromJs::from_js(v.get("keyed")),
			slid: FromJs::from_js(v.get("slid")),
			rolling: FromJs::from_js(v.get("rolling")),
			releases: FromJs::from_js(v.get("releases")),
			launches: FromJs::from_js(v.get("launches")),
			key_starts: FromJs::from_js(v.get("keyStarts")),
			reach: FromJs::from_js(v.get("reach")),
			assist: FromJs::from_js(v.get("assist")),
			aimed: nums2(v.get("aimed")),
			repeat: v.get("repeat").clone(),
			seats: FromJs::from_js(v.get("seats")),
			walks: FromJs::from_js(v.get("walks")),
			rides: opt(v.get("rides")),
			mass: opt(v.get("mass")),
			load: opt(v.get("load")),
			flights: opt(v.get("flights")),
			legs: opt(v.get("legs")),
			raised: opt(v.get("raised")),
			touch: opt(v.get("touch")),
			carried: opt(v.get("carried")),
			lines: opt(v.get("lines")),
			line_solids: opt(v.get("lineSolids")),
			more: more_of(fields(v), &["contacts", "holders", "placed", "grips", "keyed", "slid", "rolling", "releases", "launches", "keyStarts", "reach", "assist", "aimed", "repeat", "seats", "walks", "rides", "mass", "load", "flights", "legs", "raised", "touch", "carried", "lines", "lineSolids"]),
		}
	}
}
impl ToJs for DefCharacter {
	fn to_js(&self) -> JsVal {
		let mut f = vec![("id".to_string(), self.id.to_js()), ("at".into(), JsVal::array(vec![JsVal::Num(self.at[0]), JsVal::Num(self.at[1])])), ("heading".into(), self.heading.to_js())];
		if let Some(s) = self.scale {
			f.push(("scale".into(), s.to_js()));
		}
		if let Some(t) = &self.tint {
			f.push(("tint".into(), t.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}
impl ToJs for DefProp {
	fn to_js(&self) -> JsVal {
		let mut f = vec![("id".to_string(), self.id.to_js())];
		let mut some = |k: &str, v: Option<JsVal>| {
			if let Some(v) = v {
				f.push((k.to_string(), v));
			}
		};
		some("size", self.size.map(|x| x.to_js()));
		some("at", Some(self.at.to_js()));
		some("turn", self.turn.map(|x| x.to_js()));
		some("moves", self.moves.map(|x| x.to_js()));
		some("hollow", self.hollow.map(|x| x.to_js()));
		some("shape", self.shape.as_ref().map(|x| x.to_js()));
		some("mass", self.mass.map(|x| x.to_js()));
		some("parts", self.parts.clone());
		some("line", self.line.clone());
		some("kind", self.kind.as_ref().map(|x| x.to_js()));
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}
impl ToJs for Def {
	fn to_js(&self) -> JsVal {
		let mut f = vec![("frames".to_string(), self.frames.to_js()), ("characters".into(), self.characters.to_js()), ("props".into(), self.props.to_js())];
		if let Some(l) = &self.lines {
			f.push(("lines".into(), l.to_js()));
		}
		if let Some(x) = &self.figure {
			f.push(("figure".into(), x.to_js()));
		}
		if let Some(x) = self.assist {
			f.push(("assist".into(), x.to_js()));
		}
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}
impl ToJs for Action {
	fn to_js(&self) -> JsVal {
		let mut a = vec![self.f.clone(), self.verb.clone()];
		if self.o != JsVal::Undef || !self.rest.is_empty() {
			a.push(self.o.clone());
		}
		a.extend(self.rest.iter().cloned());
		JsVal::array(a)
	}
}
impl ToJs for Spec {
	fn to_js(&self) -> JsVal {
		let mut f = Vec::new();
		if let Some(d) = &self.demo {
			f.push(("demo".to_string(), d.to_js()));
		}
		f.extend(self.tracks.0.iter().map(|(k, v)| (k.clone(), v.to_js())));
		f.extend(self.more.iter().cloned());
		JsVal::object(f)
	}
}
