//! Two general words of a human project's script for what the page's object tools set and the language could not say
//! (language lane `lang-span`; root rules 1, 5: each field is the page's own, under its own name, for any record):
//!
//! ```text
//! name = light(type, at=(x, z) | (x, y, z) | thing, turn=deg | (rx, ry, rz), color=, intensity=, range=, angle=,
//!              softness=, shadow=, flicker=, aim=(x, y, z) | thing | person)
//! t | set(hidden=, opacity=, glow=None | colour | (colour, intensity, halo))
//! ```
//!
//! `light` writes the record the page's `object.add { kind: "<type>-light" }` then `object.set { light, rotation }`
//! store (crate::look_record): `type` is one of the page's three (`LIGHT_TYPES`), every option a field of the stored
//! `light`, refused at its line outside the page's wire range. Without a height it hangs where the page hangs a fresh
//! one (`placeY`). In the script it is one thing of no size, as an effect is (a light has no footprint).
//! `set` gives any thing's record the look fields of `object.set` / `patch_elements`: `hidden`, `opacity` (0.05 to 1)
//! and `glow` (a self-lit colour with a halo; None removes it). In a box project neither is a word.
//!
//! This module is a child of `run`, so it adds its words to the interpreter without opening its insides.

use std::rc::Rc;

use cc_doc::Value;

use super::{ng, pos_at, Ctx, Named};
use crate::look_record::{GLOW_LIMITS, LIGHT_LIMITS, LIGHT_TYPES, OPACITY_MIN};
use crate::parse::Res;
use crate::value::{describe, Block, PartOf, Rec, Thing, V};

/// The words a human project's script gains here.
pub(crate) const WORDS: [&str; 2] = ["light", "set"];
/// The shape of the one block that stands for a light: not a word a script can write as a shape.
pub(crate) const MARK: &str = "\u{1}light";

/// What a light thing carries: its type, the options as given (in the wire schema's key order; `aim` as a point or
/// `{ name }` of the thing or person it turns to, made an id when the records are written) and its tilt about x
/// and z (degrees; its turn about y is the thing's turn).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Source {
	pub kind: String,
	pub given: Value,
	pub tilt: [f64; 2],
	/// Whether the script gave a height; without one it hangs at the page's `placeY`.
	pub high: bool,
}

/// The light a thing stands for, or none for any other thing.
pub(crate) fn source_of(t: &Thing) -> Option<Source> {
	let [block] = t.blocks.as_slice() else { return None };
	let part = block.part.as_ref().filter(|p| p.shape == MARK)?;
	let key = |k: &str| part.keys.iter().find(|(name, _)| name == k).map(|(_, v)| v);
	let kind = key("type").and_then(Value::as_str)?.to_string();
	let given = key("light").filter(|v| v.as_obj().is_some())?.clone();
	let tilt = key("tilt").and_then(Value::as_arr).unwrap_or(&[]);
	let tilt = [0, 1].map(|i| tilt.get(i).and_then(Value::as_f64).unwrap_or(0.0));
	let high = key("high").and_then(Value::as_bool).unwrap_or(false);
	Some(Source { kind, given, tilt, high })
}

/// Whether any block of the thing stands for a light (such a block is never one block among others).
pub(crate) fn holds_light(t: &Thing) -> bool {
	t.blocks.iter().any(|k| k.part.as_ref().is_some_and(|p| p.shape == MARK))
}

fn thing(source: Source, at: [f64; 3], turn: f64) -> Thing {
	let mut block = Block::plain(0.0, 0.0, 0.0, None);
	let tilt = Value::Arr(source.tilt.iter().map(|v| Value::num(*v)).collect());
	block.part = Some(Box::new(PartOf {
		shape: MARK.to_string(),
		rot: None,
		round: None,
		keys: vec![("type".to_string(), Value::str(source.kind)), ("light".to_string(), source.given), ("tilt".to_string(), tilt), ("high".to_string(), Value::Bool(source.high))],
	}));
	Thing::still(at, turn, vec![block])
}

fn range(v: f64) -> String {
	cc_doc::json::fmt_number(v)
}

impl Ctx<'_> {
	pub(super) fn light_word(&mut self, pos: Vec<V>, named: Named) -> Res<V> {
		let mut keys: Vec<&str> = vec!["type", "at", "turn", "color", "colour", "shadow", "aim"];
		keys.extend(LIGHT_LIMITS.iter().map(|(k, _, _)| *k));
		self.allowed(&named, &keys, "light")?;
		if pos.len() > 1 {
			return Err(self.err("light() takes its type, then at=, turn= and its options by name"));
		}
		let kind_v = ng(&named, "type").or(pos_at(&pos, 0));
		let kind = match kind_v.text().map(|t| t.trim().to_lowercase()) {
			Some(k) if LIGHT_TYPES.contains(&k.as_str()) => k,
			_ => return Err(self.err(format!("a light's type is one of {}, not {}", LIGHT_TYPES.join(", "), describe(&kind_v)))),
		};
		let spot = ng(&named, "at");
		let (at, high) = if spot.is_undef() {
			([0.0, crate::look_record::menu_entry(&kind).1, 0.0], false)
		} else {
			let (x, y, z) = self.spot_of(&spot, "a light's at")?;
			([x, y.unwrap_or(crate::look_record::menu_entry(&kind).1), z], y.is_some())
		};
		let turn_v = ng(&named, "turn");
		let (turn, tilt) = if turn_v.is_undef() {
			(0.0, [0.0; 2])
		} else if let Some(deg) = turn_v.num() {
			(deg, [0.0; 2])
		} else {
			let r = self.vec_of(&turn_v, &[3], "a light's turn (deg, or (rx, ry, rz))")?;
			(r[1], [r[0], r[2]])
		};
		let mut given: Vec<(String, Value)> = vec![("type".into(), Value::str(kind.clone()))];
		let color = ng(&named, "color").or(ng(&named, "colour"));
		if let Some(c) = self.color_of(&color)? {
			given.push(("color".into(), Value::str(c)));
		}
		for (key, min, max) in LIGHT_LIMITS {
			let v = ng(&named, key);
			if v.is_undef() {
				continue;
			}
			let n = self.num(&v, key)?;
			if !(min..=max).contains(&n) {
				return Err(self.err(format!("a light's {key} is {} to {}, not {}", range(min), range(max), range(n))));
			}
			given.push((key.into(), Value::num(n)));
		}
		let shadow = ng(&named, "shadow");
		if !shadow.is_undef() {
			given.push(("shadow".into(), Value::Bool(self.flag(&shadow, "a light's shadow")?)));
		}
		let aim = ng(&named, "aim");
		if !aim.is_undef() && !matches!(aim, V::Null) {
			let value = if aim.thing().is_some() || aim.person().is_some() || matches!(aim, V::Word(_)) {
				Value::obj(vec![("name", Value::str(self.decl_name(&aim)?))])
			} else {
				let p = self.vec_of(&aim, &[3], "a light's aim (x, y, z), a thing or a person")?;
				Value::obj(vec![("x", Value::num(p[0])), ("y", Value::num(p[1])), ("z", Value::num(p[2]))])
			};
			given.push(("aim".into(), value));
		}
		let source = Source { kind, given: Value::Obj(given), tilt, high };
		Ok(V::Rec(Rc::new(Rec::Thing(thing(source, at, turn)))))
	}

	/// `t | set(hidden=, opacity=, glow=)`: the look fields of the thing's record, merged over what earlier sets of
	/// the same declaration said (a glow member by member, as `object.set` merges it).
	pub(super) fn set_op(&mut self, pos: Vec<V>, named: Named) -> Res<V> {
		self.allowed(&named, &["hidden", "opacity", "glow"], "set")?;
		let target = pos_at(&pos, 0);
		if target.person().is_some() {
			return Err(self.err("set() sets a thing's record; a person's look is its color= and scale="));
		}
		if pos.len() > 1 {
			return Err(self.err("set() takes its fields by name: set(hidden=true, opacity=0.4, glow=\"#ff8800\")"));
		}
		let t = self.thing_arg(&target, "set()")?;
		let mut patch: Vec<(String, Value)> = Vec::new();
		let hidden = ng(&named, "hidden");
		if !hidden.is_undef() {
			patch.push(("hidden".into(), Value::Bool(self.flag(&hidden, "hidden")?)));
		}
		let opacity = ng(&named, "opacity");
		if !opacity.is_undef() {
			let n = self.num(&opacity, "opacity")?;
			if !(OPACITY_MIN..=1.0).contains(&n) {
				return Err(self.err(format!("opacity is {} (almost clear) to 1 (solid), not {}", range(OPACITY_MIN), range(n))));
			}
			patch.push(("opacity".into(), Value::num(n)));
		}
		let glow = ng(&named, "glow");
		if !glow.is_undef() {
			patch.push(("glow".into(), self.glow_of(&glow)?));
		}
		let look = crate::stage_record::merge(Some(&t.look).filter(|l| !l.is_null()), &Value::Obj(patch));
		Ok(V::Rec(Rc::new(Rec::Thing(Thing { look, ..t }))))
	}

	fn flag(&self, v: &V, what: &str) -> Res<bool> {
		match v.num() {
			Some(n) if n == 0.0 || n == 1.0 => Ok(n == 1.0),
			_ => Err(self.err(format!("{what} is true or false, not {}", describe(v)))),
		}
	}

	/// glow=None (no glow), a colour, true (the page's default glow), or (colour, intensity, halo) with the later
	/// ones optional.
	fn glow_of(&self, v: &V) -> Res<Value> {
		if matches!(v, V::Null) || v.num() == Some(0.0) {
			return Ok(Value::Null);
		}
		if v.num() == Some(1.0) {
			return Ok(Value::obj(Vec::<(&str, Value)>::new()));
		}
		let items: Vec<V> = match v.list() {
			Some(l) => l.to_vec(),
			None => vec![v.clone()],
		};
		if items.is_empty() || items.len() > 3 {
			return Err(self.err(format!("glow is None, a colour, or (colour, intensity, halo), not {}", describe(v))));
		}
		let mut f: Vec<(String, Value)> = Vec::new();
		if let Some(c) = self.color_of(&items[0])? {
			f.push(("color".into(), Value::str(c)));
		}
		for (i, (key, min, max)) in GLOW_LIMITS.iter().enumerate() {
			let Some(item) = items.get(i + 1) else { continue };
			let n = self.num(item, key)?;
			if !(*min..=*max).contains(&n) {
				return Err(self.err(format!("a glow's {key} is {} to {}, not {}", range(*min), range(*max), range(n))));
			}
			f.push((key.to_string(), Value::num(n)));
		}
		Ok(Value::Obj(f))
	}
}

/// The line `inspect` writes for a name bound to a light: the word with its type, place, turn and every option as
/// given, then its `set`, so the listing writes the same record again. None for any other value.
pub fn source_line(name: &str, value: &Value) -> Option<String> {
	let t = match crate::value::rec_from_value(value)? {
		Rec::Thing(t) => t,
		_ => return None,
	};
	let s = source_of(&t)?;
	let num = |v: f64| cc_doc::json::fmt_number(crate::value::round3(v));
	let exact = cc_doc::json::fmt_number;
	let mut line = format!("{name} = light(\"{}\", at=({}, {}, {})", s.kind, num(t.at[0]), num(t.at[1]), num(t.at[2]));
	if s.tilt != [0.0; 2] {
		line.push_str(&format!(", turn=({}, {}, {})", num(s.tilt[0]), num(t.turn), num(s.tilt[1])));
	} else if t.turn != 0.0 {
		line.push_str(&format!(", turn={}", num(t.turn)));
	}
	for (key, v) in s.given.as_obj().unwrap_or(&[]) {
		let text = match (key.as_str(), v) {
			("type", _) => continue,
			("aim", v) if v.get("name").is_some() => v.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
			("aim", v) => format!("({}, {}, {})", exact(v.get("x").and_then(Value::as_f64).unwrap_or(0.0)), exact(v.get("y").and_then(Value::as_f64).unwrap_or(0.0)), exact(v.get("z").and_then(Value::as_f64).unwrap_or(0.0))),
			(_, Value::Num(n)) => exact(*n),
			(_, Value::Bool(b)) => if *b { "true".to_string() } else { "false".to_string() },
			(_, Value::Str(c)) => format!("\"{c}\""),
			_ => continue,
		};
		line.push_str(&format!(", {key}={text}"));
	}
	line.push(')');
	Some(line)
}

/// ` | set(...)` for a thing whose declaration said one, as it was merged; empty for any other value.
pub fn set_tail(value: &Value) -> String {
	let Some(look) = value.get("look").filter(|l| l.as_obj().is_some_and(|o| !o.is_empty())) else { return String::new() };
	let exact = cc_doc::json::fmt_number;
	let mut args: Vec<String> = Vec::new();
	for (key, v) in look.as_obj().unwrap_or(&[]) {
		args.push(match (key.as_str(), v) {
			(_, Value::Bool(b)) => format!("{key}={}", if *b { "true" } else { "false" }),
			(_, Value::Num(n)) => format!("{key}={}", exact(*n)),
			("glow", Value::Null) => "glow=None".to_string(),
			("glow", g) => {
				let c = g.get("color").and_then(Value::as_str).map(|c| format!("\"{c}\"")).unwrap_or_else(|| "None".to_string());
				match (g.get("intensity").and_then(Value::as_f64), g.get("halo").and_then(Value::as_f64)) {
					(None, None) if g.get("color").is_none() => "glow=true".to_string(),
					(None, None) => format!("glow={c}"),
					(i, None) => format!("glow=({c}, {})", exact(i.unwrap_or(4.0))),
					(i, Some(h)) => format!("glow=({c}, {}, {})", exact(i.unwrap_or(4.0)), exact(h)),
				}
			}
			_ => continue,
		});
	}
	if args.is_empty() {
		return String::new();
	}
	format!(" | set({})", args.join(", "))
}
