//! A whole recipe as one thing of a human project (CONTRACT-HUMAN.md 13): the recipe the Studio's object tool takes,
//! written into the scene as that tool writes it. Objects lane.
//!
//! ```text
//! name = sculpt(recipe, at=(x, z) | (x, y, z), turn=deg, scale=s | (sx, sy, sz))
//! name = sculpt(other, at=, turn=, scale=)          a copy of another sculpt, placed anew
//! name = edits(thing, edits)                        part by part, by part id
//! ```
//!
//! `recipe` is a text holding the recipe as the Studio's tool takes it (`{ version: 1, parts: [...] }` or the parts
//! list alone); `edits` a text holding `[{ set: partId, ...fields } | { add: part } | { remove: partId }]`. The kernel
//! does not read either: the host makes them with the Studio's own recipe functions (`prepare`, the shape-size ask:
//! the recipe as the Studio stores it, its footprint and height, the parts it left out and the Studio's box check),
//! and the kernel writes that answer into the record. In the script, the thing is one box: the footprint and height
//! the host answered, times its scale, standing on the object's origin (what the kernel measures it by,
//! CONTRACT-HUMAN.md 2.4); before the host has answered (`prepare`) it is a 1 m box.
//!
//! The words are general (rules 1, 2, 5): they carry any recipe and name no thing. In a box project they are no words.
//! This module is a child of `run`, so it adds its two words to the interpreter without opening its insides.

use std::cell::RefCell;
use std::rc::Rc;

use cc_doc::Value;

use super::{ng, pos_at, Ctx, Named};
use crate::parse::Res;
use crate::value::{describe, Block, PartOf, Rec, Thing, V};

/// The words a human project's script gains here.
pub(crate) const WORDS: [&str; 2] = ["sculpt", "edits"];
/// The shape of the one block that stands for a whole recipe: not a word a script can write as a shape.
pub(crate) const MARK: &str = "\u{1}sculpt";
/// The Studio's object scale limits (src/studio-elements.js object.scale, as normalizeSceneObject keeps them).
const SCALE_MIN: f64 = 0.01;
const SCALE_MAX: f64 = 100.0;

/// What a sculpt thing carries: the recipe text, the edits texts applied after it in order, and its scale.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Source {
	pub recipe: String,
	pub edits: Vec<String>,
	pub scale: [f64; 3],
}

impl Source {
	/// The text the host's answer is filed under (the same recipe and edits answer the same).
	pub(crate) fn key(&self) -> String {
		let mut key = self.recipe.clone();
		for e in &self.edits {
			key.push('\u{0}');
			key.push_str(e);
		}
		key
	}
	fn keys(&self) -> Vec<(String, Value)> {
		vec![
			("recipe".to_string(), Value::str(self.recipe.clone())),
			("edits".to_string(), Value::Arr(self.edits.iter().map(|e| Value::str(e.clone())).collect())),
			("scale".to_string(), Value::Arr(self.scale.iter().map(|v| Value::num(*v)).collect())),
		]
	}
}

/// The recipe a sculpt thing carries, or none for any other thing.
pub(crate) fn source_of(t: &Thing) -> Option<Source> {
	let [block] = t.blocks.as_slice() else { return None };
	let part = block.part.as_ref().filter(|p| p.shape == MARK)?;
	let key = |k: &str| part.keys.iter().find(|(name, _)| name == k).map(|(_, v)| v);
	let recipe = key("recipe")?.as_str()?.to_string();
	let edits = key("edits").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|e| e.as_str().map(str::to_string)).collect();
	let s = key("scale").and_then(Value::as_arr).unwrap_or(&[]);
	let scale = [0, 1, 2].map(|i| s.get(i).and_then(Value::as_f64).unwrap_or(1.0));
	Some(Source { recipe, edits, scale })
}

/// Whether any block of the thing stands for a whole recipe (such a block is never one part among others).
pub(crate) fn holds_sculpt(t: &Thing) -> bool {
	t.blocks.iter().any(|k| k.part.as_ref().is_some_and(|p| p.shape == MARK))
}

/// What the host is asked to make for a sculpt thing (`prepare`): `{ sculpt, edits, key }`.
pub(crate) fn need(t: &Thing) -> Option<Value> {
	let s = source_of(t)?;
	Some(Value::obj(vec![
		("sculpt", Value::str(s.recipe.clone())),
		("edits", Value::Arr(s.edits.iter().map(|e| Value::str(e.clone())).collect())),
		("key", Value::str(s.key())),
	]))
}

thread_local! {
	/// The host's answers of the eval that runs now, by `Source::key` (empty outside `with_answers`).
	static ANSWERS: RefCell<Vec<(String, Value)>> = const { RefCell::new(Vec::new()) };
}

/// Runs `f` with the host's answers of this eval at hand, so a sculpt thing has its size while the script runs.
pub(crate) fn with_answers<R>(prepared: &[crate::human::Prepared], f: impl FnOnce() -> R) -> R {
	let held: Vec<(String, Value)> = prepared.iter().filter_map(|p| Some((p.answer.get("key")?.as_str()?.to_string(), p.answer.clone()))).collect();
	ANSWERS.with(|a| *a.borrow_mut() = held);
	let out = f();
	ANSWERS.with(|a| a.borrow_mut().clear());
	out
}

/// The footprint (width, depth) and height the host answered for this source, unscaled.
fn answered(key: &str) -> Option<(f64, f64, f64)> {
	ANSWERS.with(|a| {
		let a = a.borrow();
		let answer = &a.iter().find(|(k, _)| k == key)?.1;
		let f = answer.get("footprint")?;
		Some((f.get("width")?.as_finite()?, f.get("depth")?.as_finite()?, answer.get("height")?.as_finite()?))
	})
}

/// The thing a source stands as in the script: one box of the answered size times the scale, its underside's
/// middle on the object's origin.
fn thing(source: Source, at: [f64; 3], turn: f64) -> Thing {
	let (w, d, h) = answered(&source.key()).unwrap_or((1.0, 1.0, 1.0));
	let mut block = Block::plain(w * source.scale[0], h * source.scale[1], d * source.scale[2], None);
	block.part = Some(Box::new(PartOf { shape: MARK.to_string(), rot: None, round: None, keys: source.keys() }));
	Thing::still(at, turn, vec![block])
}

/// The scale a record of this thing stores, when it is a sculpt.
pub(crate) fn scale_of(t: &Thing) -> Option<[f64; 3]> {
	source_of(t).map(|s| s.scale)
}

impl Ctx<'_> {
	pub(super) fn shape_word(&mut self, name: &str, pos: Vec<V>, named: Named) -> Res<V> {
		match name {
			"sculpt" => self.sculpt(pos, named),
			_ => self.edits(pos, named),
		}
	}

	fn sculpt(&mut self, pos: Vec<V>, named: Named) -> Res<V> {
		self.allowed(&named, &["recipe", "at", "turn", "scale"], "sculpt")?;
		if pos.len() > 1 {
			return Err(self.err("sculpt() takes the recipe (a text) or a sculpt to copy, then at=, turn= and scale= by name"));
		}
		let first = ng(&named, "recipe").or(pos_at(&pos, 0));
		let (mut source, base) = match &first {
			V::Str(text) if !text.trim().is_empty() => (Source { recipe: text.to_string(), edits: Vec::new(), scale: [1.0; 3] }, None),
			v => match v.thing().and_then(|t| source_of(t).map(|s| (s, t.clone()))) {
				Some((s, t)) => (s, Some(t)),
				None => return Err(self.err(format!("sculpt() takes the recipe as a text, sculpt('{{\"parts\": [...]}}'), or a sculpt to copy, not {}", describe(v)))),
			},
		};
		let spot = ng(&named, "at");
		let at = if spot.is_undef() {
			base.as_ref().map(|t| t.at).unwrap_or([0.0; 3])
		} else {
			let (x, y, z) = self.spot_of(&spot, "sculpt's at")?;
			[x, y.unwrap_or(0.0), z]
		};
		let turn_v = ng(&named, "turn");
		let turn = if turn_v.is_undef() { base.as_ref().map(|t| t.turn).unwrap_or(0.0) } else { self.num(&turn_v, "turn")? };
		let scale_v = ng(&named, "scale");
		if !scale_v.is_undef() {
			let by = match scale_v.num() {
				Some(s) => [s; 3],
				None => {
					let v = self.vec_of(&scale_v, &[3], "scale")?;
					[v[0], v[1], v[2]]
				}
			};
			// the copy's size is the source's times the factor, as a copy of the Studio's object is
			source.scale = [0, 1, 2].map(|i| source.scale[i] * by[i]);
			if source.scale.iter().any(|s| !(SCALE_MIN..=SCALE_MAX).contains(s)) {
				return Err(self.err(format!("a sculpt's scale is {SCALE_MIN} to {SCALE_MAX} on each axis")));
			}
		}
		Ok(V::Rec(Rc::new(Rec::Thing(thing(source, at, turn)))))
	}

	fn edits(&mut self, pos: Vec<V>, named: Named) -> Res<V> {
		self.allowed(&named, &["edits"], "edits")?;
		let target = pos_at(&pos, 0);
		let Some((mut source, t)) = target.thing().and_then(|t| source_of(t).map(|s| (s, t.clone()))) else {
			return Err(self.err(format!("edits() goes on a sculpt (name | edits('[...]')), not {}", describe(&target))));
		};
		let list = ng(&named, "edits").or(pos_at(&pos, 1));
		let text = match &list {
			V::Str(s) if !s.trim().is_empty() => s.to_string(),
			other => return Err(self.err(format!("edits() takes the edits as a text, edits('[{{\"set\": \"partId\", ...}}]'), not {}", describe(other)))),
		};
		source.edits.push(text);
		Ok(V::Rec(Rc::new(Rec::Thing(thing(source, t.at, t.turn)))))
	}
}

/// The line `inspect` writes for a name bound to a sculpt: the recipe as written, then each edits as written, and
/// where it stands, so the listing holds the whole recipe however many statements made it (`chair = chair | edits(...)`
/// alone would not). None for any other value.
pub fn source_line(name: &str, value: &Value) -> Option<String> {
	source_line_after(name, value, &[])
}

/// The line `inspect` writes for a name bound to a sculpt in a listing whose earlier names are `earlier` (name, value):
/// a sculpt of the same recipe and edits as an earlier one of scale 1 is written as a copy of it,
/// `name = sculpt(earlier, at=, turn=, scale=)`, which makes the same thing, so a listing of many copies does not hold
/// the recipe once per copy. Otherwise as `source_line`.
pub fn source_line_after(name: &str, value: &Value, earlier: &[(String, Value)]) -> Option<String> {
	if let Some(line) = super::effects::source_line(name, value) {
		return Some(line);
	}
	let t = match crate::value::rec_from_value(value)? {
		Rec::Thing(t) => t,
		_ => return None,
	};
	let s = source_of(&t)?;
	let quote = |text: &str| format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"));
	let num = |v: f64| cc_doc::json::fmt_number(crate::value::round3(v));
	let same = earlier.iter().find(|(other, v)| {
		other != name
			&& match crate::value::rec_from_value(v) {
				Some(Rec::Thing(o)) => source_of(&o).is_some_and(|o| o.recipe == s.recipe && o.edits == s.edits && o.scale == [1.0; 3]),
				_ => false,
			}
	});
	if let Some((other, _)) = same {
		// a copy's at and turn default to its source's, so both are written
		let mut line = format!("{name} = sculpt({other}, at=({}, {}, {}), turn={}", num(t.at[0]), num(t.at[1]), num(t.at[2]), num(t.turn));
		if s.scale != [1.0; 3] {
			line.push_str(&format!(", scale=({}, {}, {})", num(s.scale[0]), num(s.scale[1]), num(s.scale[2])));
		}
		line.push(')');
		return Some(line);
	}
	let mut line = format!("{name} = sculpt({}, at=({}, {}, {})", quote(&s.recipe), num(t.at[0]), num(t.at[1]), num(t.at[2]));
	if t.turn != 0.0 {
		line.push_str(&format!(", turn={}", num(t.turn)));
	}
	if s.scale != [1.0; 3] {
		line.push_str(&format!(", scale=({}, {}, {})", num(s.scale[0]), num(s.scale[1]), num(s.scale[2])));
	}
	line.push(')');
	for e in &s.edits {
		line.push_str(&format!(" | edits({})", quote(e)));
	}
	Some(line)
}
