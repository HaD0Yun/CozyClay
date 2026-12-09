//! Running a scene script: box-script.mjs `runScript` and its built-ins, value for value. Pure: text and the
//! declarations so far in, the declarations after it out. The same input gives the same declarations, the same
//! error text and the same line as the JavaScript.

use std::rc::Rc;

use cc_doc::json::fmt_number;
use cc_doc::math;
use cc_doc::Value;

use crate::parse::{parse, Loop, Node, Param, Res, ScriptError, StmtKind};
use crate::value::*;

#[path = "shapes.rs"]
pub mod shapes;
#[path = "effects.rs"]
pub mod effects;
#[path = "look_words.rs"]
pub mod look_words;
#[path = "stage_word.rs"]
pub mod stage_word;
#[path = "span_word.rs"]
pub mod span_word;

/// A map that keeps insertion order the way a JS `Map` does: setting a key that exists keeps its place.
#[derive(Clone, Debug)]
pub struct OrderedMap<T> {
	pub items: Vec<(String, T)>,
}

impl<T> Default for OrderedMap<T> {
	fn default() -> Self {
		OrderedMap { items: Vec::new() }
	}
}

impl<T> OrderedMap<T> {
	pub fn get(&self, key: &str) -> Option<&T> {
		self.items.iter().find(|(k, _)| k == key).map(|(_, v)| v)
	}
	pub fn has(&self, key: &str) -> bool {
		self.items.iter().any(|(k, _)| k == key)
	}
	pub fn set(&mut self, key: &str, value: T) {
		match self.items.iter_mut().find(|(k, _)| k == key) {
			Some(slot) => slot.1 = value,
			None => self.items.push((key.to_string(), value)),
		}
	}
	pub fn delete(&mut self, key: &str) {
		self.items.retain(|(k, _)| k != key);
	}
}

#[derive(Clone, Debug)]
pub struct Decl {
	pub value: Rc<Rec>,
	pub line: u32,
	pub source: String,
}

#[derive(Clone, Debug)]
pub struct Macro {
	pub params: Vec<Param>,
	pub body: Node,
	pub source: String,
}

#[derive(Clone, Debug)]
pub enum RunQuery {
	Facts { names: Vec<String>, line: u32 },
	Gap { text: String, line: u32 },
	/// `gap(a, b)` where a rig figure is one side (a human project): its box is the body's, which only the
	/// document's take holds, so the text is written when the records are (CONTRACT-HUMAN.md 3.5).
	GapBodies { names: Vec<String>, line: u32 },
}

/// What a run gives back (box-script.mjs runScript's result).
#[derive(Clone, Debug, Default)]
pub struct Run {
	pub decls: OrderedMap<Decl>,
	pub touched: Vec<String>,
	pub deletes: Vec<String>,
	pub queries: Vec<RunQuery>,
	pub vars: OrderedMap<V>,
	pub macros: OrderedMap<Macro>,
	/// `timeline(frames)` of a human project: the last one written, frames and its line.
	pub timeline: Option<(f64, u32)>,
	/// `stage(...)` lines of a human project, in the script's order (crate::stage_record).
	pub stage: Vec<crate::stage_record::StageSet>,
}

/// The state a run starts from: what earlier runs declared.
#[derive(Clone, Debug, Default)]
pub struct State {
	pub vars: OrderedMap<V>,
	pub macros: OrderedMap<Macro>,
	pub decls: OrderedMap<Decl>,
	/// A human project's script: `part`, `timeline` and `motion` are words, and a person is a rig figure
	/// (CONTRACT-HUMAN.md 3). In a box project the names are no words, so a box script runs as before.
	pub human: bool,
}

#[path = "moving_words.rs"]
mod moving_words;

const BUILTINS: [&str; 19] = ["box", "group", "at", "move", "turn", "on", "color", "colour", "person", "pin", "shot", "key", "del", "facts", "gap", "range", "len", "min", "max"];
pub fn is_builtin(name: &str) -> bool {
	BUILTINS.contains(&name)
}
/// A built-in of a box project's script, or of a human project's (which adds `crate::human::HUMAN_WORDS`).
pub fn is_word_of(name: &str, human: bool) -> bool {
	is_builtin(name) || (human && (crate::human::HUMAN_WORDS.contains(&name) || shapes::WORDS.contains(&name) || effects::WORDS.contains(&name) || look_words::WORDS.contains(&name) || stage_word::WORDS.contains(&name) || span_word::WORDS.contains(&name))) || moving_words::MOVING_WORDS.contains(&name)
}

const COLORS: [(&str, &str); 19] = [
	("red", "#d23c32"),
	("blue", "#2f6fd0"),
	("yellow", "#e8c437"),
	("green", "#3f9d4a"),
	("purple", "#7d4bc0"),
	("orange", "#e8862d"),
	("white", "#f2f2f2"),
	("black", "#202020"),
	("gray", "#8a8a8a"),
	("grey", "#8a8a8a"),
	("brown", "#7a5232"),
	("beige", "#d9c7a5"),
	("pink", "#e58fb0"),
	("cyan", "#3fb7c9"),
	("navy", "#24346b"),
	("teal", "#2b8a85"),
	("tan", "#c8a878"),
	("cream", "#efe6cf"),
	("wood", "#8a5a3c"),
];

const POSTURES: [&str; 3] = ["stand", "sit", "lie"];
const SIZES: [&str; 7] = ["extreme close-up", "close-up", "medium close-up", "medium shot", "medium-wide shot", "wide shot", "extreme wide shot"];
const VIEWS: [&str; 5] = ["front", "front three-quarter", "profile", "rear three-quarter", "back"];
const LEVELS: [&str; 6] = ["ground", "low", "hip", "eye", "high", "overhead"];
const SIDES: [&str; 2] = ["left", "right"];
const OVERS: [&str; 2] = ["shot", "travel"];
const SIZE_ALIASES: [(&str, &str); 11] = [
	("ws", "wide shot"),
	("ms", "medium shot"),
	("mws", "medium-wide shot"),
	("mcu", "medium close-up"),
	("cu", "close-up"),
	("ecu", "extreme close-up"),
	("ews", "extreme wide shot"),
	("ls", "wide shot"),
	("long", "wide shot"),
	("full", "medium-wide shot"),
	("establishing", "extreme wide shot"),
];
const VIEW_ALIASES: [(&str, &str); 5] = [("side", "profile"), ("threequarter", "front three-quarter"), ("frontquarter", "front three-quarter"), ("rear", "back"), ("over", "rear three-quarter")];

/// `String(s).toLowerCase().replace(/[^a-z]/g, "")`.
pub fn squash(s: &str) -> String {
	s.to_lowercase().chars().filter(|c| c.is_ascii_lowercase()).collect()
}
fn strip_suffix<'a>(item: &'a str, suffix: &str) -> &'a str {
	item.strip_suffix(suffix).unwrap_or(item)
}
fn vocab_has(list: &[&str], aliases: &[(&str, &str)], s: &str) -> bool {
	list.iter().any(|item| squash(item) == s || squash(strip_suffix(item, " shot")) == s || squash(strip_suffix(item, "-up")) == s) || aliases.iter().any(|(k, _)| *k == s)
}
/// The words a built-in keeps as words in its arguments (box-script.mjs WORDS).
fn vocabulary_has(func: &str, s: &str) -> bool {
	match func {
		"person" | "pin" => vocab_has(&POSTURES, &[], s),
		"shot" => vocab_has(&SIZES, &SIZE_ALIASES, s) || vocab_has(&VIEWS, &VIEW_ALIASES, s) || vocab_has(&LEVELS, &[], s) || ["left", "right", "shot", "travel"].contains(&s),
		_ => false,
	}
}
fn has_vocabulary(func: &str) -> bool {
	matches!(func, "person" | "pin" | "shot")
}

/// JS `\s` for the colour name cleaner.
fn js_space(c: char) -> bool {
	matches!(c, '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}
/// JS `String.prototype.trim`.
pub fn js_trim(s: &str) -> &str {
	s.trim_matches(js_space)
}

fn list_join(list: &[&str]) -> String {
	list.join(", ")
}

struct Ctx<'a> {
	run: &'a mut Run,
	scope: Vec<Vec<(Rc<str>, V)>>,
	line: u32,
	human: bool,
	/// The name the statement being run assigns, for refusals that name it.
	assigning: Option<Rc<str>>,
}

/// What a human project's person may not be: its posture and travel are its motion (CONTRACT-HUMAN.md 3.1).
const RIG_MOTION: &str = "a rig figure's posture and travel are body motion: ask with motion(\"...\")";

type Named = Vec<(Rc<str>, V)>;

fn named_get<'a>(named: &'a Named, key: &str) -> Option<&'a V> {
	named.iter().find(|(k, _)| &**k == key).map(|(_, v)| v)
}
/// `named.key` with JS's undefined for a missing key.
fn ng(named: &Named, key: &str) -> V {
	named_get(named, key).cloned().unwrap_or(V::Undef)
}
fn pos_at(pos: &[V], i: usize) -> V {
	pos.get(i).cloned().unwrap_or(V::Undef)
}

impl Ctx<'_> {
	fn err(&self, message: impl Into<String>) -> ScriptError {
		ScriptError::new(message, self.line)
	}

	fn lookup(&self, name: &str) -> V {
		if let Some(v) = self.run.vars.get(name) {
			return v.clone();
		}
		if let Some(d) = self.run.decls.get(name) {
			return V::Rec(d.value.clone());
		}
		if self.run.macros.has(name) || is_word_of(name, self.human) {
			return V::Fn(name.into());
		}
		if name == "pi" {
			return V::Num(math::PI);
		}
		if let Some(m) = MathFn::parse(name) {
			return V::Math(m);
		}
		V::Word(name.into())
	}
	fn read(&self, name: &str) -> V {
		for frame in self.scope.iter().rev() {
			if let Some((_, v)) = frame.iter().find(|(k, _)| &**k == name) {
				return v.clone();
			}
		}
		self.lookup(name)
	}
	fn in_scope(&self, name: &str) -> bool {
		self.scope.iter().any(|f| f.iter().any(|(k, _)| &**k == name))
	}

	fn num(&self, v: &V, what: &str) -> Res<f64> {
		v.num().ok_or_else(|| self.err(format!("{what} is a number, not {}", describe(v))))
	}
	fn int_of(&self, v: &V, what: &str) -> Res<f64> {
		v.num().map(math::round).ok_or_else(|| self.err(format!("{what} is a frame number, not {}", describe(v))))
	}
	fn vec_of(&self, v: &V, lens: &[usize], what: &str) -> Res<Vec<f64>> {
		let ok = match v.list() {
			Some(items) => items.iter().all(V::is_num) && lens.contains(&items.len()),
			None => false,
		};
		if !ok {
			let n = lens.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" or ");
			return Err(self.err(format!("{what} is a list of {n} numbers, not {}", describe(v))));
		}
		Ok(v.list().unwrap_or(&[]).iter().filter_map(V::num).collect())
	}

	fn ev(&mut self, node: &Node) -> Res<V> {
		match node {
			Node::Num(n) => Ok(V::Num(*n)),
			Node::Str(s) => Ok(V::Str(s.clone())),
			Node::None_ => Ok(V::Null),
			Node::Name(name) => Ok(self.read(name)),
			Node::Neg(inner) => {
				let v = self.ev(inner)?;
				Ok(V::Num(-self.num(&v, "a minus sign's value")?))
			}
			Node::List(items) => {
				let mut out = Vec::with_capacity(items.len());
				for item in items {
					out.push(self.ev(item)?);
				}
				Ok(V::List(Rc::new(out)))
			}
			Node::Comp { body, loops } => {
				let mut out = Vec::new();
				self.comp(body, loops, 0, &mut out)?;
				Ok(V::List(Rc::new(out)))
			}
			Node::Bin { op, left, right } => {
				let a = self.ev(left)?;
				let b = self.ev(right)?;
				self.binary(op, a, b)
			}
			Node::Attr { of, name } => {
				let v = self.ev(of)?;
				self.attr(&v, name)
			}
			Node::Index { of, index } => {
				let of = self.ev(of)?;
				let i = self.ev(index)?;
				let Some(items) = of.list() else { return Err(self.err(format!("[ ] reads a list, not {}", describe(&of)))) };
				let k = math::round(self.num(&i, "an index")?);
				let at = if k < 0.0 { items.len() as f64 + k } else { k };
				if at < 0.0 || at >= items.len() as f64 {
					return Err(self.err(format!("index {} is outside a list of {}", fmt_number(k), items.len())));
				}
				Ok(items[at as usize].clone())
			}
			Node::Call { func, pos, named } => {
				let (pos, named) = self.args(func, pos, named)?;
				self.call(func, pos, named)
			}
			Node::Pipe { left, right } => {
				let l = self.ev(left)?;
				if let Node::Call { func, pos, named } = &**right {
					let (mut p, named) = self.args(func, pos, named)?;
					p.insert(0, l);
					return self.call(func, p, named);
				}
				self.call(right, vec![l], vec![])
			}
		}
	}

	fn comp(&mut self, body: &Node, loops: &[Loop], k: usize, out: &mut Vec<V>) -> Res<()> {
		if k == loops.len() {
			let v = self.ev(body)?;
			out.push(v);
			return Ok(());
		}
		let lp = &loops[k];
		let items = self.ev(&lp.over)?;
		let Some(items) = items.list().map(|l| l.to_vec()) else { return Err(self.err(format!("for ... in needs a list, not {}", describe(&items)))) };
		for item in items {
			let mut frame: Vec<(Rc<str>, V)> = Vec::new();
			let mut bind = |name: &Rc<str>, v: V| match frame.iter_mut().find(|(k, _)| k == name) {
				Some(slot) => slot.1 = v,
				None => frame.push((name.clone(), v)),
			};
			if lp.names.len() == 1 {
				if let Some(name) = &lp.names[0] {
					bind(name, item.clone());
				}
			} else {
				for (i, name) in lp.names.iter().enumerate() {
					let v = match &item {
						V::List(l) => l.get(i).cloned().unwrap_or(V::Undef),
						V::Str(s) => {
							let units: Vec<u16> = s.encode_utf16().collect();
							units.get(i).map(|u| V::Str(String::from_utf16_lossy(&[*u]).into())).unwrap_or(V::Undef)
						}
						_ => V::Undef,
					};
					if let Some(name) = name {
						bind(name, v);
					}
				}
			}
			self.scope.push(frame);
			let result = (|| -> Res<()> {
				let go = match &lp.cond {
					None => true,
					Some(cond) => self.ev(cond)?.truthy(),
				};
				if go {
					self.comp(body, loops, k + 1, out)?;
				}
				Ok(())
			})();
			self.scope.pop();
			result?;
			if out.len() > 2000 {
				return Err(self.err("a list past 2000 items"));
			}
		}
		Ok(())
	}

	/// Evaluate a call's arguments; a vocabulary word a built-in takes stays a word (box-script.mjs argOf).
	fn args(&mut self, func: &Node, pos: &[Node], named: &[(Rc<str>, Node)]) -> Res<(Vec<V>, Named)> {
		let vocab = match func {
			Node::Name(f) if !self.run.macros.has(f) && has_vocabulary(f) => Some(f.clone()),
			_ => None,
		};
		// a part's shape is a word, also where the word is a built-in's name (`part(box, ...)`)
		let shape_word = self.human && matches!(func, Node::Name(f) if (&**f == "part" || &**f == "effect") && !self.run.macros.has(f));
		let arg = |this: &mut Self, node: &Node| -> Res<V> {
			if let (Some(f), Node::Name(n)) = (&vocab, node) {
				if vocabulary_has(f, &squash(n)) && !this.in_scope(n) {
					return Ok(V::Word(n.clone()));
				}
			}
			this.ev(node)
		};
		let mut p = Vec::with_capacity(pos.len());
		for (i, node) in pos.iter().enumerate() {
			if let (true, 0, Node::Name(n)) = (shape_word, i, node) {
				if !self.in_scope(n) && !self.run.vars.has(n) {
					p.push(V::Word(n.clone()));
					continue;
				}
			}
			p.push(arg(self, node)?);
		}
		let mut n: Named = Vec::new();
		for (key, node) in named {
			let v = arg(self, node)?;
			match n.iter_mut().find(|(k, _)| k == key) {
				Some(slot) => slot.1 = v,
				None => n.push((key.clone(), v)),
			}
		}
		Ok((p, n))
	}

	fn binary(&self, op: &str, a: V, b: V) -> Res<V> {
		let nums = |l: &[V]| l.iter().all(V::is_num);
		if let (V::List(x), V::List(y)) = (&a, &b) {
			if op == "+" {
				if x.len() == y.len() && nums(x) && nums(y) {
					return Ok(V::List(Rc::new(x.iter().zip(y.iter()).map(|(p, q)| V::Num(p.num().unwrap_or(0.0) + q.num().unwrap_or(0.0))).collect())));
				}
				let mut all = x.to_vec();
				all.extend(y.iter().cloned());
				return Ok(V::List(Rc::new(all)));
			}
		}
		if op == "*" || op == "/" {
			if let (V::List(x), Some(k)) = (&a, b.num()) {
				if nums(x) {
					return Ok(V::List(Rc::new(x.iter().map(|v| V::Num(if op == "*" { v.num().unwrap_or(0.0) * k } else { v.num().unwrap_or(0.0) / k })).collect())));
				}
			}
		}
		if op == "-" {
			if let (V::List(x), V::List(y)) = (&a, &b) {
				if x.len() == y.len() && nums(x) && nums(y) {
					return Ok(V::List(Rc::new(x.iter().zip(y.iter()).map(|(p, q)| V::Num(p.num().unwrap_or(0.0) - q.num().unwrap_or(0.0))).collect())));
				}
			}
		}
		if op == "==" {
			return Ok(V::Num(if js_json(&a) == js_json(&b) { 1.0 } else { 0.0 }));
		}
		if op == "!=" {
			return Ok(V::Num(if js_json(&a) != js_json(&b) { 1.0 } else { 0.0 }));
		}
		let x = self.num(&a, &format!("the left side of {op}"))?;
		let y = self.num(&b, &format!("the right side of {op}"))?;
		let bool_num = |t: bool| V::Num(if t { 1.0 } else { 0.0 });
		Ok(match op {
			"+" => V::Num(x + y),
			"-" => V::Num(x - y),
			"*" => V::Num(x * y),
			"/" => {
				if y == 0.0 {
					return Err(self.err("division by zero"));
				}
				V::Num(x / y)
			}
			"%" => V::Num(math::modulo(x, y)),
			"**" => V::Num(js_pow(x, y)),
			"<" => bool_num(x < y),
			">" => bool_num(x > y),
			"<=" => bool_num(x <= y),
			">=" => bool_num(x >= y),
			_ => return Err(self.err(format!("unknown operator {op}"))),
		})
	}

	fn attr(&self, v: &V, name: &str) -> Res<V> {
		if let Some(t) = v.thing() {
			let b = thing_bounds(t);
			let field = match name {
				"x" => Some(V::Num(t.at[0])),
				"y" => Some(V::Num(t.at[1])),
				"z" => Some(V::Num(t.at[2])),
				"bottom" => Some(V::Num(b.miny)),
				"top" => Some(V::Num(b.maxy)),
				"w" => Some(V::Num(b.maxx - b.minx)),
				"h" => Some(V::Num(b.maxy - b.miny)),
				"d" => Some(V::Num(b.maxz - b.minz)),
				"minx" => Some(V::Num(b.minx)),
				"maxx" => Some(V::Num(b.maxx)),
				"minz" => Some(V::Num(b.minz)),
				"maxz" => Some(V::Num(b.maxz)),
				"turn" => Some(V::Num(t.turn)),
				"spot" => Some(V::List(Rc::new(vec![V::Num(t.at[0]), V::Num(t.at[2])]))),
				_ => None,
			};
			return field.ok_or_else(|| self.err(format!("a thing has x, y, z, top, w, h, d, minx, maxx, minz, maxz, turn and spot, not .{name}")));
		}
		if let Some(p) = v.person() {
			let spot = |x: f64, z: f64| V::List(Rc::new(vec![V::Num(x), V::Num(z)]));
			let field = match name {
				"x" => Some(V::Num(p.at[0])),
				"z" => Some(V::Num(p.at[1])),
				"face" => Some(V::Num(p.face)),
				"spot" => Some(spot(p.at[0], p.at[1])),
				"end" => Some(match p.pins.last() {
					Some(last) => spot(last.x, last.z),
					None => spot(p.at[0], p.at[1]),
				}),
				_ => None,
			};
			return field.ok_or_else(|| self.err(format!("a person has x, z, face, spot and end (the last pin's spot), not .{name}")));
		}
		if let Some(s) = v.shot() {
			if name == "start" {
				return Ok(V::Num(s.start));
			}
			if name == "end" {
				return Ok(V::Num(s.end));
			}
		}
		if let Some(items) = v.list() {
			let i = if items.len() == 2 {
				match name {
					"x" => Some(0),
					"z" => Some(1),
					_ => None,
				}
			} else {
				match name {
					"x" => Some(0),
					"y" => Some(1),
					"z" => Some(2),
					_ => None,
				}
			};
			if let Some(i) = i {
				if let Some(n) = items.get(i).and_then(V::num) {
					return Ok(V::Num(n));
				}
			}
		}
		Err(self.err(format!("{} has no .{name}", describe(v))))
	}

	fn call(&mut self, func: &Node, pos: Vec<V>, named: Named) -> Res<V> {
		let f = self.ev(func)?;
		let name: Option<Rc<str>> = match &f {
			V::Fn(n) => Some(n.clone()),
			V::Word(w) => Some(w.clone()),
			_ => None,
		};
		if let Some(name) = &name {
			if let Some(m) = self.run.macros.get(name).cloned() {
				let mut frame: Vec<(Rc<str>, V)> = Vec::new();
				for (i, param) in m.params.iter().enumerate() {
					let v = if i < pos.len() {
						pos[i].clone()
					} else if let Some(v) = named_get(&named, &param.name) {
						v.clone()
					} else if let Some(fallback) = &param.fallback {
						self.ev(fallback)?
					} else {
						V::Undef
					};
					if v.is_undef() {
						return Err(self.err(format!("{name}() needs {}", param.name)));
					}
					match frame.iter_mut().find(|(k, _)| *k == param.name) {
						Some(slot) => slot.1 = v,
						None => frame.push((param.name.clone(), v)),
					}
				}
				if self.scope.len() > 64 {
					return Err(self.err(format!("{name}() calls itself too deep")));
				}
				self.scope.push(frame);
				let out = self.ev(&m.body);
				self.scope.pop();
				return out;
			}
			if is_word_of(name, self.human) {
				return self.builtin(name, pos, named);
			}
		}
		if let V::Math(m) = &f {
			let mut args = Vec::with_capacity(pos.len());
			for v in &pos {
				args.push(self.num(v, "a math argument")?);
			}
			return Ok(V::Num(m.call(&args)));
		}
		let head = match &name {
			Some(n) => format!("{n} is no function here"),
			None => format!("{} cannot be called", describe(&f)),
		};
		if self.human {
			return Err(self.err(format!("{head}: the script's functions are box, part, group, person, shot, key, at, move, turn, on, color, timeline, motion, sculpt, edits, effect, light, set, shown, stage, del, facts, gap and your own defs")));
		}
		Err(self.err(format!("{head}: the script's functions are box, group, person, pin, shot, key, at, move, turn, on, color, del, facts, gap and your own defs")))
	}

	// ---------- built-ins ----------

	fn allowed(&self, named: &Named, keys: &[&str], func: &str) -> Res<()> {
		for (k, _) in named {
			if !keys.contains(&&**k) {
				let list = if keys.is_empty() { "no named values".to_string() } else { keys.iter().map(|x| format!("{x}=")).collect::<Vec<_>>().join(", ") };
				return Err(self.err(format!("{func}() takes {list}, not {k}=")));
			}
		}
		Ok(())
	}

	fn color_of(&self, v: &V) -> Res<Option<String>> {
		if matches!(v, V::Undef | V::Null) {
			return Ok(None);
		}
		let Some(text) = v.text() else { return Err(self.err(format!("a colour is \"#rrggbb\" or a colour name, not {}", describe(v)))) };
		let hex = |s: &str| s.chars().all(|c| c.is_ascii_hexdigit());
		if text.len() == 7 && text.starts_with('#') && hex(&text[1..]) {
			return Ok(Some(text.to_lowercase()));
		}
		if text.len() == 4 && text.starts_with('#') && hex(&text[1..]) {
			let doubled: String = text[1..].chars().flat_map(|c| [c, c]).collect();
			return Ok(Some(format!("#{doubled}").to_lowercase()));
		}
		let key: String = text.to_lowercase().chars().filter(|c| !js_space(*c) && *c != '_' && *c != '-').collect();
		if let Some((_, hex)) = COLORS.iter().find(|(k, _)| *k == key) {
			return Ok(Some(hex.to_string()));
		}
		Err(self.err(format!("unknown colour {}: write \"#rrggbb\"", Value::Str(text.to_string()).to_json())))
	}

	fn pick_word(&self, v: &V, list: &[&str], what: &str, aliases: &[(&str, &str)]) -> Res<String> {
		let Some(text) = v.text() else { return Err(self.err(format!("{what} is one of {}, not {}", list_join(list), describe(v)))) };
		let s = squash(text);
		let hit = list.iter().find(|item| squash(item) == s || squash(strip_suffix(item, " shot")) == s || squash(strip_suffix(item, "-up")) == s).map(|x| x.to_string()).or_else(|| aliases.iter().find(|(k, _)| *k == s).map(|(_, v)| v.to_string()));
		hit.ok_or_else(|| self.err(format!("{what} is one of {}; got {text}", list_join(list))))
	}

	fn group_of(&self, parts: &[V]) -> Res<Thing> {
		let mut blocks = Vec::new();
		for p in parts {
			let Some(t) = p.thing() else { return Err(self.err(format!("a group holds boxes, not {}", describe(p)))) };
			if effects::holds_effect(t) {
				return Err(self.err("an effect is a whole thing: a group or a list does not hold it; give each effect its own name"));
			}
			if look_words::holds_light(t) {
				return Err(self.err("a light is a whole thing: a group or a list does not hold it; give each light its own name"));
			}
			if !t.look.is_null() {
				return Err(self.err("set() is of a whole thing's record, and so is shown(): a group or a list does not keep a member's set or shown; group first, then set or show the group"));
			}
			if shapes::holds_sculpt(t) {
				return Err(self.err("a sculpt is a whole thing: a group or a list does not hold it; give each sculpt or copy its own name (name = sculpt(source, at=...)), or add parts to its recipe"));
			}
			blocks.extend(world_blocks(t));
		}
		if blocks.is_empty() {
			return Err(self.err("a group needs at least one box"));
		}
		let probe = Thing::still([0.0; 3], 0.0, blocks);
		let b = thing_bounds(&probe);
		let at = [(b.minx + b.maxx) / 2.0, b.miny, (b.minz + b.maxz) / 2.0];
		Ok(Thing::still(at, 0.0, probe.blocks.into_iter().map(|k| Block { x: k.x - at[0], y: k.y - at[1], z: k.z - at[2], ..k }).collect()))
	}

	fn thing_arg(&self, v: &V, what: &str) -> Res<Thing> {
		if let Some(t) = v.thing() {
			return Ok(t.clone());
		}
		if let Some(items) = v.list() {
			if !items.is_empty() && items.iter().all(V::is_thing) {
				return self.group_of(items);
			}
		}
		Err(self.err(format!("{what} needs a thing (a box or a group), not {}", describe(v))))
	}

	/// at=(x, z) or (x, y, z), or a thing's spot (its top), or a person's last spot: (x, y?, z).
	fn spot_of(&self, v: &V, what: &str) -> Res<(f64, Option<f64>, f64)> {
		if let Some(t) = v.thing() {
			return Ok((t.at[0], Some(thing_bounds(t).maxy), t.at[2]));
		}
		if let Some(p) = v.person() {
			return Ok(match p.pins.last() {
				Some(last) => (last.x, None, last.z),
				None => (p.at[0], None, p.at[1]),
			});
		}
		let p = self.vec_of(v, &[2, 3], what)?;
		Ok(if p.len() == 2 { (p[0], None, p[1]) } else { (p[0], Some(p[1]), p[2]) })
	}

	fn place_at(&self, target: &V, spot: &V) -> Res<V> {
		let (x, y, z) = self.spot_of(spot, "at's place")?;
		if let Some(p) = target.person() {
			return Ok(rec(Rec::Person(Person { at: [x, z], ..p.clone() })));
		}
		let t = self.thing_arg(target, "at()")?;
		let y = y.unwrap_or(t.at[1]);
		Ok(rec(Rec::Thing(Thing { at: [x, y, z], ..t })))
	}

	fn decl_name(&self, v: &V) -> Res<String> {
		match v {
			V::Word(w) => return Ok(w.to_string()),
			V::Str(s) => return Ok(s.to_string()),
			_ => {}
		}
		self.name_of_value(v).ok_or_else(|| self.err(format!("this needs a name of the scene, not {}", describe(v))))
	}
	fn name_of_value(&self, v: &V) -> Option<String> {
		if let V::Word(w) = v {
			return Some(w.to_string());
		}
		self.run.decls.items.iter().find(|(_, d)| V::Rec(d.value.clone()).same_ref(v)).map(|(n, _)| n.clone())
	}
	fn subject_name(&self, v: &V) -> Res<String> {
		let name = self.decl_name(v)?;
		let d = self.run.decls.get(&name);
		match d.map(|d| d.value.kind()) {
			Some("person") | Some("thing") => Ok(name),
			Some(kind) => Err(self.err(format!("a shot's subjects are people (or things) declared before it; {name} is a {kind}"))),
			None => Err(self.err(format!("a shot's subjects are people (or things) declared before it; {name} is not declared"))),
		}
	}

	/// The refusal of a rig figure's posture or pin, naming the person when the statement names it.
	fn rig_refusal(&self, name: Option<String>) -> ScriptError {
		match name.or_else(|| self.assigning.as_ref().map(|n| n.to_string())) {
			Some(n) => self.err(format!("{n}: {RIG_MOTION}")),
			None => self.err(RIG_MOTION),
		}
	}

	/// A shape's own key as the recipe part stores it: a number, a word or a text, or a list of them.
	fn key_value(&self, key: &str, v: &V) -> Res<Value> {
		Ok(match v {
			V::Null => Value::Null,
			V::Num(n) if n.is_finite() => Value::Num(*n),
			V::Str(s) | V::Word(s) => Value::Str(s.to_string()),
			// a key's word may be the name of a function of the script (item=box): it is that word
			V::Fn(s) => Value::Str(s.to_string()),
			V::Math(m) => Value::Str(m.name().to_string()),
			V::List(items) => {
				let mut out = Vec::with_capacity(items.len());
				for item in items.iter() {
					out.push(self.key_value(key, item)?);
				}
				Value::Arr(out)
			}
			other => return Err(self.err(format!("part()'s {key}= is a number, a word, a text or a list of them, not {}", describe(other)))),
		})
	}

	/// `part(shape, size=(w, h, d), at=, turn=, color=, round=, <key>=...)` (CONTRACT-HUMAN.md 3.2): one part of a
	/// thing. A box with nothing beyond a box's own values is exactly `box(w, h, d, ...)`.
	fn part(&mut self, pos: Vec<V>, named: Named) -> Res<V> {
		const OWN: [&str; 7] = ["shape", "size", "at", "turn", "color", "colour", "round"];
		const WRITTEN: [&str; 4] = ["id", "position", "rotation", "roundness"];
		if pos.len() > 1 {
			return Err(self.err("part() takes the shape, then size=(w, h, d), at=, turn=, color=, round= and the shape's own keys by name"));
		}
		let shape = ng(&named, "shape").or(pos_at(&pos, 0));
		let shape = match shape.text() {
			Some(s) if !js_trim(s).is_empty() => js_trim(s).to_string(),
			_ => return Err(self.err(format!("part() needs a shape first, part(cylinder, size=(w, h, d)), not {}", describe(&shape)))),
		};
		let size = ng(&named, "size");
		if size.is_undef() {
			return Err(self.err("part() needs size=(w, h, d)"));
		}
		let v = self.vec_of(&size, &[3], "size")?;
		let (w, h, d) = (v[0], v[1], v[2]);
		if !(w > 0.0 && h > 0.0 && d > 0.0) {
			return Err(self.err("a part's width, height and depth are above 0"));
		}
		if w > 60.0 || h > 30.0 || d > 60.0 {
			return Err(self.err("a part is at most 60 m wide or deep and 30 m tall"));
		}
		let spot = ng(&named, "at");
		let at = if spot.is_undef() {
			[0.0, 0.0, 0.0]
		} else {
			let (x, y, z) = self.spot_of(&spot, "a part's at")?;
			[x, y.unwrap_or(0.0), z]
		};
		let turn_v = ng(&named, "turn");
		let (turn, rot) = if turn_v.is_undef() {
			(0.0, None)
		} else if turn_v.list().is_some() {
			let r = self.vec_of(&turn_v, &[3], "turn")?;
			(0.0, Some([r[0], r[1], r[2]]))
		} else {
			(self.num(&turn_v, "turn")?, None)
		};
		let color = self.color_of(&ng(&named, "color").or(ng(&named, "colour")))?;
		let round_v = ng(&named, "round");
		let round = if round_v.is_undef() {
			None
		} else {
			let r = self.num(&round_v, "round")?;
			if !(0.0..=1.0).contains(&r) {
				return Err(self.err("a part's round is 0 to 1"));
			}
			Some(r)
		};
		let mut keys: Vec<(String, Value)> = Vec::new();
		for (k, v) in &named {
			if OWN.contains(&&**k) {
				continue;
			}
			if WRITTEN.contains(&&**k) {
				return Err(self.err(format!("part() writes id, position, rotation and roundness itself: give at=, turn= and round=, not {k}=")));
			}
			keys.push((k.to_string(), self.key_value(k, v)?));
		}
		let mut block = Block::plain(w, h, d, color);
		if shape != "box" || rot.is_some() || round.is_some() || !keys.is_empty() {
			block.part = Some(Box::new(PartOf { shape, rot, round, keys }));
		}
		Ok(rec(Rec::Thing(Thing::still(at, turn, vec![block]))))
	}

	fn builtin(&mut self, name: &str, pos: Vec<V>, named: Named) -> Res<V> {
		match name {
			"box" => {
				self.allowed(&named, &["at", "turn", "color", "colour", "w", "h", "d", "size"], "box")?;
				let size = ng(&named, "size");
				let sized = size.truthy();
				let (w, h, d) = if sized {
					let v = self.vec_of(&size, &[3], "size")?;
					(V::Num(v[0]), V::Num(v[1]), V::Num(v[2]))
				} else {
					(pos_at(&pos, 0).or(ng(&named, "w")), pos_at(&pos, 1).or(ng(&named, "h")), pos_at(&pos, 2).or(ng(&named, "d")))
				};
				let w = self.num(&w, "a box's width")?;
				let h = self.num(&h, "a box's height")?;
				let d = self.num(&d, "a box's depth")?;
				if !(w > 0.0 && h > 0.0 && d > 0.0) {
					return Err(self.err("a box's width, height and depth are above 0"));
				}
				if w > 60.0 || h > 30.0 || d > 60.0 {
					return Err(self.err("a box is at most 60 m wide or deep and 30 m tall"));
				}
				let spot = ng(&named, "at").or(pos_at(&pos, if sized { 0 } else { 3 }));
				let at = if spot.is_undef() {
					[0.0, 0.0, 0.0]
				} else {
					let (x, y, z) = self.spot_of(&spot, "a box's at")?;
					[x, y.unwrap_or(0.0), z]
				};
				let turn = ng(&named, "turn");
				let turn = if turn.is_undef() { 0.0 } else { self.num(&turn, "turn")? };
				let color = self.color_of(&ng(&named, "color").or(ng(&named, "colour")))?;
				Ok(rec(Rec::Thing(Thing::still(at, turn, vec![Block::plain(w, h, d, color)]))))
			}
			"with" => self.with_word(pos, named),
			"part" => self.part(pos, named),
			"sculpt" | "edits" => self.shape_word(name, pos, named),
			"effect" => self.effect_word(pos, named),
			"light" => self.light_word(pos, named),
			"set" => self.set_op(pos, named),
			"shown" => self.shown_op(pos, named),
			"stage" => self.stage_word(pos, named),
			"timeline" => {
				self.allowed(&named, &["frames", "seconds"], "timeline")?;
				let (frames, seconds) = (ng(&named, "frames").or(pos_at(&pos, 0)), ng(&named, "seconds"));
				let frames = match (frames.is_undef(), seconds.is_undef()) {
					(false, true) => frames.num().filter(|n| n.fract() == 0.0),
					(true, false) => seconds.num().map(|s| math::round(s * 24.0)),
					_ => return Err(self.err("timeline() takes the length in frames, timeline(240), or in seconds, timeline(seconds=10)")),
				};
				let frames = frames.filter(|n| (24.0..=28800.0).contains(n)).ok_or_else(|| self.err("the timeline is a whole number of frames from 24 to 28800 (24 a second)"))?;
				self.run.timeline = Some((frames, self.line));
				Ok(V::Null)
			}
			"motion" => {
				self.allowed(&named, &["words", "who", "frames"], "motion")?;
				let words = ng(&named, "words").or(pos_at(&pos, 0));
				let words = match &words {
					V::Str(s) if !js_trim(s).is_empty() => s.to_string(),
					other => return Err(self.err(format!("motion() takes the request in words as a text, motion(\"...\"), not {}", describe(other)))),
				};
				let who = ng(&named, "who");
				let who = if who.is_undef() || matches!(who, V::Null) {
					None
				} else {
					let list = match &who {
						V::List(l) => l.to_vec(),
						other => vec![other.clone()],
					};
					let mut names: Vec<String> = Vec::new();
					for v in &list {
						let name = self.decl_name(v)?;
						match self.run.decls.get(&name).map(|d| d.value.kind()) {
							Some("person") => {}
							Some(kind) => return Err(self.err(format!("motion()'s who= names people declared before it; {name} is a {kind}"))),
							None => return Err(self.err(format!("motion()'s who= names people declared before it; {name} is not declared"))),
						}
						if !names.contains(&name) {
							names.push(name);
						}
					}
					if names.is_empty() {
						return Err(self.err("motion()'s who= names at least one person"));
					}
					Some(names)
				};
				let frames = ng(&named, "frames");
				let frames = if frames.is_undef() || matches!(frames, V::Null) {
					None
				} else {
					Some(frames.num().filter(|n| n.fract() == 0.0 && (1.0..=28800.0).contains(n)).ok_or_else(|| self.err(format!("motion()'s frames= is the clip's length, a whole number of frames from 1 to 28800, not {}", describe(&frames))))?)
				};
				Ok(rec(Rec::Motion(Motion { words, who, frames })))
			}
			"group" => {
				self.allowed(&named, &["at", "turn"], "group")?;
				let items: Vec<V> = if pos.len() == 1 && pos[0].list().is_some() { pos[0].list().unwrap_or(&[]).to_vec() } else { pos.clone() };
				let flat: Vec<V> = items.into_iter().flat_map(|v| match v {
					V::List(l) => l.to_vec(),
					other => vec![other],
				}).collect();
				if flat.iter().any(|v| v.thing().is_some_and(moving_words::moving)) {
					return Err(self.err("a group is made of boxes and does not keep a member's pins or with(): group first, then pin or with the group"));
				}
				let mut g = rec(Rec::Thing(self.group_of(&flat)?));
				let at = ng(&named, "at");
				if !at.is_undef() {
					g = self.place_at(&g, &at)?;
				}
				let turn = ng(&named, "turn");
				if !turn.is_undef() {
					let deg = self.num(&turn, "turn")?;
					let t = g.thing().cloned().unwrap_or(Thing::still([0.0; 3], 0.0, vec![]));
					g = rec(Rec::Thing(Thing { turn: t.turn + deg, ..t }));
				}
				Ok(g)
			}
			"at" => {
				self.allowed(&named, &[], "at")?;
				let target = pos_at(&pos, 0);
				let rest = if pos.len() > 1 { pos[1..].to_vec() } else { vec![] };
				let spot = if rest.len() == 1 { rest[0].clone() } else { V::List(Rc::new(rest)) };
				self.place_at(&target, &spot)
			}
			"move" => {
				self.allowed(&named, &[], "move")?;
				let target = pos_at(&pos, 0);
				let rest = if pos.len() > 1 { pos[1..].to_vec() } else { vec![] };
				let off = if rest.len() == 1 { rest[0].clone() } else { V::List(Rc::new(rest)) };
				let d = self.vec_of(&off, &[2, 3], "move's offset (dx, dz) or (dx, dy, dz)")?;
				let (dx, dy, dz) = if d.len() == 2 { (d[0], 0.0, d[1]) } else { (d[0], d[1], d[2]) };
				if let Some(p) = target.person() {
					return Ok(rec(Rec::Person(Person { at: [p.at[0] + dx, p.at[1] + dz], ..p.clone() })));
				}
				let t = self.thing_arg(&target, "move()")?;
				Ok(rec(Rec::Thing(Thing { at: [t.at[0] + dx, t.at[1] + dy, t.at[2] + dz], ..t })))
			}
			"turn" => {
				self.allowed(&named, &[], "turn")?;
				let target = pos_at(&pos, 0);
				let deg = self.num(&pos_at(&pos, 1), "turn's degrees")?;
				if let Some(p) = target.person() {
					return Ok(rec(Rec::Person(Person { face: p.face + deg, ..p.clone() })));
				}
				let t = self.thing_arg(&target, "turn()")?;
				Ok(rec(Rec::Thing(Thing { turn: t.turn + deg, ..t })))
			}
			"on" => {
				self.allowed(&named, &["gap", "at"], "on")?;
				let t = self.thing_arg(&pos_at(&pos, 0), "on()")?;
				let base = pos_at(&pos, 1);
				let b = match base.thing() {
					Some(b) => b.clone(),
					None => self.thing_arg(&base, "on()'s base")?,
				};
				let at = ng(&named, "at");
				let placed = if at.is_undef() { t } else { self.place_at(&rec(Rec::Thing(t)), &at)?.thing().cloned().unwrap_or(Thing::still([0.0; 3], 0.0, vec![])) };
				let lowest = thing_bounds(&Thing { at: [placed.at[0], 0.0, placed.at[2]], ..placed.clone() }).miny;
				let gap = ng(&named, "gap");
				let gap = if gap.is_undef() { 0.0 } else { self.num(&gap, "gap")? };
				let y = thing_bounds(&b).maxy - lowest + gap;
				Ok(rec(Rec::Thing(Thing { at: [placed.at[0], y, placed.at[2]], ..placed })))
			}
			"color" | "colour" => {
				self.allowed(&named, &[], "color")?;
				let t = pos_at(&pos, 0);
				if let Some(p) = t.person() {
					let c = self.color_of(&pos_at(&pos, 1))?;
					return Ok(rec(Rec::Person(Person { color: c, ..p.clone() })));
				}
				let thing = self.thing_arg(&t, "color()")?;
				if effects::holds_effect(&thing) {
					return Err(self.err("an effect's colour is its color= (effect(kind, color=...))"));
				}
				if look_words::holds_light(&thing) {
					return Err(self.err("a light's colour is its color= (light(type, color=...))"));
				}
				if shapes::holds_sculpt(&thing) {
					return Err(self.err("a sculpt's colours are its parts' colours: give them in its recipe or with edits()"));
				}
				let c = self.color_of(&pos_at(&pos, 1))?;
				Ok(rec(Rec::Thing(Thing { blocks: thing.blocks.iter().map(|k| Block { color: c.clone(), ..k.clone() }).collect(), ..thing })))
			}
			"person" => {
				self.allowed(&named, &["at", "face", "posture", "color", "colour", "scale"], "person")?;
				let mut posture = ng(&named, "posture");
				let mut spot = ng(&named, "at");
				for v in &pos {
					if v.text().is_some() {
						posture = v.clone();
					} else if spot.is_undef() {
						spot = v.clone();
					}
				}
				let p = if posture.is_undef() { "stand".to_string() } else { self.pick_word(&posture, &POSTURES, "a posture", &[])? };
				if spot.is_undef() {
					return Err(self.err("person() needs at=(x, z)"));
				}
				let (x, _, z) = self.spot_of(&spot, "a person's at")?;
				let scale = ng(&named, "scale");
				let scale = if scale.is_undef() { None } else { Some(self.num(&scale, "scale")?) };
				if let Some(s) = scale {
					if !(0.2..=3.0).contains(&s) {
						return Err(self.err("a person's scale is 0.2 to 3"));
					}
				}
				let face = ng(&named, "face");
				let face = if face.is_undef() { 0.0 } else { self.num(&face, "face")? };
				let color = self.color_of(&ng(&named, "color").or(ng(&named, "colour")))?;
				if self.human && p != "stand" {
					return Err(self.rig_refusal(None));
				}
				Ok(rec(Rec::Person(Person { posture: p, at: [x, z], face, color, scale, pins: vec![], rig: self.human, with: None })))
			}
			"pin" => {
				self.allowed(&named, &["face", "y", "posture", "at", "frame"], "pin")?;
				let who = pos_at(&pos, 0);
				if who.person().map(|p| p.rig).unwrap_or(false) {
					return Err(self.rig_refusal(self.name_of_value(&who)));
				}
				if let Some(thing) = who.thing() {
					self.allowed(&named, &["face", "at", "frame"], "a thing's pin")?;
					return self.pin_thing(thing, &pos, &named);
				}
				let Some(who) = who.person().cloned() else { return Err(self.err(format!("pin() goes on a person (person(...) | pin(frame, ...)), not {}", describe(&who)))) };
				let mut frame = ng(&named, "frame");
				let mut spot = ng(&named, "at");
				let mut posture = ng(&named, "posture");
				for v in pos.iter().skip(1) {
					if frame.is_undef() && v.is_num() {
						frame = v.clone();
					} else if v.text().is_some() {
						posture = v.clone();
					} else {
						spot = v.clone();
					}
				}
				let frame = self.int_of(&frame, "a pin's frame")?;
				if frame < 0.0 {
					return Err(self.err("a pin's frame is 0 or later"));
				}
				let face = ng(&named, "face");
				if frame == 0.0 {
					if !who.pins.is_empty() {
						return Err(self.err("pin(0, ...) comes before the other pins"));
					}
					let (x, z) = if spot.is_undef() {
						(who.at[0], who.at[1])
					} else {
						let (x, _, z) = self.spot_of(&spot, "a pin's place")?;
						(x, z)
					};
					let posture = if posture.is_undef() { who.posture.clone() } else { self.pick_word(&posture, &POSTURES, "a posture", &[])? };
					let face = if face.is_undef() { who.face } else { self.num(&face, "face")? };
					return Ok(rec(Rec::Person(Person { at: [x, z], posture, face, ..who })));
				}
				if let Some(last) = who.pins.last() {
					if frame <= last.frame {
						return Err(self.err(format!("pins go in frame order: {} comes after {}", fmt_number(frame), fmt_number(last.frame))));
					}
				}
				let from = who.pins.last().map(|l| (l.x, l.z)).unwrap_or((who.at[0], who.at[1]));
				let (x, z) = if spot.is_undef() {
					from
				} else {
					let (x, _, z) = self.spot_of(&spot, "a pin's place")?;
					(x, z)
				};
				let mut pin = Pin { frame, x, z, posture: None, face: None, y: None };
				if !posture.is_undef() {
					pin.posture = Some(self.pick_word(&posture, &POSTURES, "a posture", &[])?);
				}
				if !face.is_undef() {
					pin.face = Some(self.num(&face, "face")?);
				}
				let y = ng(&named, "y");
				if !y.is_undef() {
					pin.y = Some(self.num(&y, "y")?);
				}
				let mut pins = who.pins.clone();
				pins.push(pin);
				Ok(rec(Rec::Person(Person { pins, ..who })))
			}
			"shot" => {
				self.allowed(&named, &["start", "end", "subjects", "eye", "look", "lens", "size", "view", "level", "side", "over"], "shot")?;
				let start = self.int_of(&ng(&named, "start").or(pos_at(&pos, 0)), "a shot's start frame")?;
				let end = self.int_of(&ng(&named, "end").or(pos_at(&pos, 1)), "a shot's end frame")?;
				if start < 0.0 || end <= start {
					return Err(self.err(format!("a shot runs from start to a later end (end not included): got {} to {}", fmt_number(start), fmt_number(end))));
				}
				let subjects_v = ng(&named, "subjects");
				let subjects = if subjects_v.is_undef() {
					None
				} else {
					let list = match &subjects_v {
						V::List(l) => l.to_vec(),
						other => vec![other.clone()],
					};
					let mut names = Vec::new();
					for s in &list {
						names.push(self.subject_name(s)?);
					}
					Some(names)
				};
				let lens = ng(&named, "lens");
				let lens = if lens.is_undef() { None } else { Some(self.num(&lens, "lens")?) };
				let mut shot = Shot { start, end, subjects, keys: vec![], exact: None, intent: None, over: None };
				let (eye, look) = (ng(&named, "eye"), ng(&named, "look"));
				if !eye.is_undef() || !look.is_undef() {
					if eye.is_undef() || look.is_undef() {
						return Err(self.err("a fixed camera needs both eye=(x, y, z) and look=(x, y, z)"));
					}
					let e = self.vec_of(&eye, &[3], "eye")?;
					let l = self.vec_of(&look, &[3], "look")?;
					shot.exact = Some(Cam { frame: None, position: [e[0], e[1], e[2]], look_at: [l[0], l[1], l[2]], focal_mm: lens.unwrap_or(35.0) });
				} else {
					let size = ng(&named, "size");
					if size.is_undef() {
						return Err(self.err("a shot needs eye= and look= (a fixed camera) or size= (framed from its subjects)"));
					}
					let mut intent = Intent { size: self.pick_word(&size, &SIZES, "size", &SIZE_ALIASES)?, view: None, level: None, side: None, focal_mm: None };
					let v = ng(&named, "view");
					if !v.is_undef() {
						intent.view = Some(self.pick_word(&v, &VIEWS, "view", &VIEW_ALIASES)?);
					}
					let v = ng(&named, "level");
					if !v.is_undef() {
						intent.level = Some(self.pick_word(&v, &LEVELS, "level", &[])?);
					}
					let v = ng(&named, "side");
					if !v.is_undef() {
						intent.side = Some(self.pick_word(&v, &SIDES, "side", &[])?);
					}
					intent.focal_mm = lens;
					shot.intent = Some(intent);
					let v = ng(&named, "over");
					if !v.is_undef() {
						shot.over = Some(self.pick_word(&v, &OVERS, "over", &[])?);
					}
				}
				Ok(rec(Rec::Shot(shot)))
			}
			"key" => {
				self.allowed(&named, &["frame", "eye", "look", "lens"], "key")?;
				let s = pos_at(&pos, 0);
				let s = match s.shot() {
					Some(s) if s.exact.is_some() => s.clone(),
					_ => return Err(self.err("key() goes on a shot with a fixed camera (eye=, look=)")),
				};
				let frame = self.int_of(&ng(&named, "frame").or(pos_at(&pos, 1)), "a key's frame")?;
				if frame <= s.start || frame >= s.end {
					return Err(self.err(format!("a key's frame lies inside its shot, after its start: {} to {}", fmt_number(s.start + 1.0), fmt_number(s.end - 1.0))));
				}
				let prev = s.keys.last().cloned().or_else(|| s.exact.clone()).unwrap_or(Cam { frame: None, position: [0.0; 3], look_at: [0.0; 3], focal_mm: 35.0 });
				let eye = ng(&named, "eye");
				let position = if eye.is_undef() {
					prev.position
				} else {
					let e = self.vec_of(&eye, &[3], "eye")?;
					[e[0], e[1], e[2]]
				};
				let look = ng(&named, "look");
				let look_at = if look.is_undef() {
					prev.look_at
				} else {
					let l = self.vec_of(&look, &[3], "look")?;
					[l[0], l[1], l[2]]
				};
				let lens = ng(&named, "lens");
				let focal_mm = if lens.is_undef() { prev.focal_mm } else { self.num(&lens, "lens")? };
				let mut keys = s.keys.clone();
				keys.push(Cam { frame: Some(frame), position, look_at, focal_mm });
				keys.sort_by(|a, b| a.frame.unwrap_or(0.0).partial_cmp(&b.frame.unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
				Ok(rec(Rec::Shot(Shot { keys, ..s })))
			}
			"del" => {
				self.del_leaves_no_rider(&pos)?;
				for v in &pos {
					let name = self.decl_name(v)?;
					if !self.run.decls.has(&name) {
						return Err(self.err(format!("del({name}): no thing, person or shot of that name")));
					}
					self.run.decls.delete(&name);
					if !self.run.deletes.contains(&name) {
						self.run.deletes.push(name);
					}
				}
				Ok(V::Null)
			}
			"facts" => {
				let mut names = Vec::new();
				for v in &pos {
					names.push(self.decl_name(v)?);
				}
				self.run.queries.push(RunQuery::Facts { names, line: self.line });
				Ok(V::Null)
			}
			"gap" if self.human && pos.iter().any(|v| v.person().is_some()) => {
				// a rig figure's box is its body's at frame 0, which the document's take holds: the eval writes the text
				let mut names = Vec::new();
				for v in &pos {
					if v.person().is_none() {
						self.thing_arg(v, "gap()")?;
					}
					names.push(self.name_of_value(v).ok_or_else(|| self.err(format!("gap() reads things and people of the scene by their names, not {}", describe(v))))?);
				}
				if names.len() != 2 {
					return Err(self.err("gap() reads two names"));
				}
				self.run.queries.push(RunQuery::GapBodies { names, line: self.line });
				Ok(V::Null)
			}
			"gap" => {
				let mut things = Vec::new();
				for v in &pos {
					things.push(self.thing_arg(v, "gap()")?);
				}
				if things.len() < 2 {
					// a JS engine reads the missing thing's boxes and throws this TypeError, which the run reports
					return Err(self.err("Cannot read properties of undefined (reading 'blocks')"));
				}
				let (a, b) = (thing_bounds(&things[0]), thing_bounds(&things[1]));
				let dx = js_math_max(&[0.0, a.minx - b.maxx, b.minx - a.maxx]);
				let dy = js_math_max(&[0.0, a.miny - b.maxy, b.miny - a.maxy]);
				let dz = js_math_max(&[0.0, a.minz - b.maxz, b.minz - a.maxz]);
				let value = math::hypot3(dx, dy, dz);
				let names: Vec<String> = pos.iter().map(|v| self.name_of_value(v).unwrap_or_else(|| "?".into())).collect();
				let text = format!("gap({}) = {} m{}", names.join(", "), fmt_number(round3(value)), if value == 0.0 { " (their boxes touch or overlap)" } else { "" });
				self.run.queries.push(RunQuery::Gap { text, line: self.line });
				Ok(V::Num(value))
			}
			"range" => {
				let mut b = Vec::new();
				for v in &pos {
					b.push(self.num(v, "range's bounds")?);
				}
				let (start, stop, step) = if pos.len() == 1 {
					(0.0, b[0], 1.0)
				} else if b.is_empty() {
					return Ok(V::List(Rc::new(vec![])));
				} else {
					(b[0], b.get(1).copied().unwrap_or(f64::NAN), b.get(2).copied().unwrap_or(1.0))
				};
				if step == 0.0 {
					return Err(self.err("range's step is not 0"));
				}
				let mut out = Vec::new();
				let mut v = start;
				while if step > 0.0 { v < stop } else { v > stop } {
					out.push(V::Num(v));
					if out.len() > 2000 {
						return Err(self.err("a range past 2000 items"));
					}
					v += step;
				}
				Ok(V::List(Rc::new(out)))
			}
			"len" => match pos.first().and_then(V::list) {
				Some(items) => Ok(V::Num(items.len() as f64)),
				None => Err(self.err("len() reads a list")),
			},
			"min" | "max" => {
				let items: Vec<V> = if pos.len() == 1 && pos[0].list().is_some() { pos[0].list().unwrap_or(&[]).to_vec() } else { pos.clone() };
				let mut values = Vec::new();
				for v in &items {
					values.push(self.num(v, &format!("{name}'s values"))?);
				}
				Ok(V::Num(if name == "min" { js_math_min(&values) } else { js_math_max(&values) }))
			}
			_ => Err(self.err(format!("{name} is no function here"))),
		}
	}
}

/// `a ** b` as a JS engine computes it for finite operands.
fn js_pow(a: f64, b: f64) -> f64 {
	if b.is_nan() || (a.abs() == 1.0 && b.is_infinite()) {
		return f64::NAN;
	}
	math::pow(a, b)
}

fn rec(r: Rec) -> V {
	V::Rec(Rc::new(r))
}

/// box-script.mjs runScript: run `source` from `state`. The state is not changed; a failed run answers the error.
pub fn run_script(source: &str, state: &State) -> Res<Run> {
	let lines: Vec<&str> = source.split('\n').collect();
	let statements = parse(source)?;
	let mut run = Run { decls: state.decls.clone(), touched: vec![], deletes: vec![], queries: vec![], vars: state.vars.clone(), macros: state.macros.clone(), timeline: None, stage: vec![] };
	let human = state.human;
	{
		let mut ctx = Ctx { run: &mut run, scope: Vec::new(), line: 1, human, assigning: None };
		for st in &statements {
			ctx.line = st.line;
			ctx.assigning = None;
			let text = || js_trim(&lines[(st.line as usize - 1).min(lines.len())..(st.end_line as usize).min(lines.len()).max((st.line as usize - 1).min(lines.len()))].join("\n")).to_string();
			match &st.kind {
				StmtKind::Def { name, params, body } => {
					if is_word_of(name, human) {
						return Err(ScriptError::new(format!("{name} is a built-in name"), st.line));
					}
					ctx.run.macros.set(name, Macro { params: params.clone(), body: body.clone(), source: text() });
				}
				StmtKind::Expr { value } => {
					ctx.scope.clear();
					ctx.ev(value)?;
				}
				StmtKind::Assign { name, value } => {
					ctx.scope.clear();
					ctx.assigning = Some(name.clone());
					let mut v = ctx.ev(value)?;
					if let Some(items) = v.list() {
						if !items.is_empty() && items.iter().all(V::is_thing) {
							v = rec(Rec::Thing(ctx.group_of(items)?));
						}
					}
					if let V::Rec(r) = &v {
						if is_word_of(name, human) {
							return Err(ScriptError::new(format!("{name} is a built-in name: pick another"), st.line));
						}
						if let Rec::Person(p) = &**r {
							if p.rig && (p.posture != "stand" || !p.pins.is_empty()) {
								return Err(ScriptError::new(format!("{name}: {RIG_MOTION}"), st.line));
							}
						}
						ctx.run.vars.delete(name);
						if let Some(before) = ctx.run.decls.get(name) {
							if before.value.kind() != r.kind() {
								return Err(ScriptError::new(format!("{name} is already a {}: del({name}) first or pick another name", before.value.kind()), st.line));
							}
						}
						ctx.run.decls.set(name, Decl { value: r.clone(), line: st.line, source: text() });
						ctx.run.deletes.retain(|d| d != &**name);
						if !ctx.run.touched.iter().any(|t| t == &**name) {
							ctx.run.touched.push(name.to_string());
						}
					} else {
						if let Some(d) = ctx.run.decls.get(name) {
							return Err(ScriptError::new(format!("{name} is a {} in the scene: a plain value needs another name", d.value.kind()), st.line));
						}
						ctx.run.vars.set(name, v);
					}
				}
			}
		}
	}
	let deletes = run.deletes.clone();
	for name in &deletes {
		run.decls.delete(name);
	}
	Ok(run)
}

/// A macro read back from its stored source (the statement as written): the first `def` of that name in it.
pub fn macro_from_source(name: &str, source: &str) -> Option<Macro> {
	let statements = parse(source).ok()?;
	statements.into_iter().find_map(|st| match st.kind {
		StmtKind::Def { name: n, params, body } if &*n == name => Some(Macro { params, body, source: source.to_string() }),
		_ => None,
	})
}
