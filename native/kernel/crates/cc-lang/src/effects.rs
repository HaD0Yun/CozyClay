//! An effect as one thing of a human project: the emitter the page's effect tools make (`object.add { kind: "effect"
//! }` and `object.set { effect }`), written into the scene as they write it (crate::effect_record). Language lane
//! `lang-effect`.
//!
//! ```text
//! name = effect(kind, at=(x, z) | (x, y, z) | thing, turn=deg | (rx, ry, rz), rate=, life=, size=, grow=, speed=,
//!               spread=, gravity=, wind=(x, y, z), area=(x, y, z), color=, opacity=, additive=, width=, seed=)
//! ```
//!
//! One general word (rules 1, 5): `kind` is one of the page's presets (src/effects/effect-record.js
//! `EFFECT_PRESET_NAMES`), and every option is a field of the stored `effect` under its own name, in the range the
//! page's wire schema takes (`EFFECT_VALUE_SCHEMA`); a value outside it is refused at its line, as the page's tool
//! refuses it. No option is made for one kind. In the script the thing is one block of no size at its place (an
//! effect is never a blocker or a support, `EFFECT_ENTRY`); `at`, `move`, `turn`, `on`, `pin` and `with` move it as
//! any thing. A group or a list does not hold it and `color()` does not colour it (its colour is `color=`).
//! In a box project it is no word.
//!
//! This module is a child of `run`, so it adds its word to the interpreter without opening its insides.

use std::rc::Rc;

use cc_doc::Value;

use super::{ng, pos_at, Ctx, Named};
use crate::effect_record::{KINDS, LIMITS, SEED_MAX, VEC_LIMITS};
use crate::parse::Res;
use crate::value::{describe, Block, PartOf, Rec, Thing, V};

/// The words a human project's script gains here.
pub(crate) const WORDS: [&str; 1] = ["effect"];
/// The shape of the one block that stands for an effect: not a word a script can write as a shape.
pub(crate) const MARK: &str = "\u{1}effect";

/// What an effect thing carries: the options as given (`{ preset, ...fields }`, in the wire schema's key order) and
/// its tilt about x and z (degrees; its turn about y is the thing's turn).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Source {
	pub given: Value,
	pub tilt: [f64; 2],
}

/// The effect a thing stands for, or none for any other thing.
pub(crate) fn source_of(t: &Thing) -> Option<Source> {
	let [block] = t.blocks.as_slice() else { return None };
	let part = block.part.as_ref().filter(|p| p.shape == MARK)?;
	let key = |k: &str| part.keys.iter().find(|(name, _)| name == k).map(|(_, v)| v);
	let given = key("effect").filter(|v| v.as_obj().is_some())?.clone();
	let tilt = key("tilt").and_then(Value::as_arr).unwrap_or(&[]);
	let tilt = [0, 1].map(|i| tilt.get(i).and_then(Value::as_f64).unwrap_or(0.0));
	Some(Source { given, tilt })
}

/// Whether any block of the thing stands for an effect (such a block is never one block among others).
pub(crate) fn holds_effect(t: &Thing) -> bool {
	t.blocks.iter().any(|k| k.part.as_ref().is_some_and(|p| p.shape == MARK))
}

fn thing(source: Source, at: [f64; 3], turn: f64) -> Thing {
	let mut block = Block::plain(0.0, 0.0, 0.0, None);
	let tilt = Value::Arr(source.tilt.iter().map(|v| Value::num(*v)).collect());
	block.part = Some(Box::new(PartOf { shape: MARK.to_string(), rot: None, round: None, keys: vec![("effect".to_string(), source.given), ("tilt".to_string(), tilt)] }));
	Thing::still(at, turn, vec![block])
}

fn range(v: f64) -> String {
	cc_doc::json::fmt_number(v)
}

impl Ctx<'_> {
	pub(super) fn effect_word(&mut self, pos: Vec<V>, named: Named) -> Res<V> {
		let mut keys: Vec<&str> = vec!["kind", "at", "turn"];
		keys.extend(LIMITS.iter().map(|(k, _, _)| *k));
		keys.extend(VEC_LIMITS.iter().map(|(k, _, _)| *k));
		keys.extend(["color", "colour", "additive", "seed"]);
		self.allowed(&named, &keys, "effect")?;
		if pos.len() > 1 {
			return Err(self.err("effect() takes its kind, then at=, turn= and its options by name"));
		}
		let kind_v = ng(&named, "kind").or(pos_at(&pos, 0));
		let kind = match kind_v.text().map(|t| t.trim().to_lowercase()) {
			Some(k) if KINDS.contains(&k.as_str()) => k,
			_ => return Err(self.err(format!("an effect's kind is one of {}, not {}", KINDS.join(", "), describe(&kind_v)))),
		};
		let spot = ng(&named, "at");
		let at = if spot.is_undef() {
			[0.0; 3]
		} else {
			let (x, y, z) = self.spot_of(&spot, "an effect's at")?;
			[x, y.unwrap_or(0.0), z]
		};
		let turn_v = ng(&named, "turn");
		let (turn, tilt) = if turn_v.is_undef() {
			(0.0, [0.0; 2])
		} else if let Some(deg) = turn_v.num() {
			(deg, [0.0; 2])
		} else {
			let r = self.vec_of(&turn_v, &[3], "an effect's turn (deg, or (rx, ry, rz))")?;
			(r[1], [r[0], r[2]])
		};
		let mut given: Vec<(String, Value)> = vec![("preset".into(), Value::str(kind))];
		for (key, min, max) in LIMITS {
			let v = ng(&named, key);
			if v.is_undef() {
				continue;
			}
			let n = self.num(&v, key)?;
			if !(min..=max).contains(&n) {
				return Err(self.err(format!("an effect's {key} is {} to {}, not {}", range(min), range(max), range(n))));
			}
			given.push((key.into(), Value::num(n)));
		}
		for (key, min, max) in VEC_LIMITS {
			let v = ng(&named, key);
			if v.is_undef() {
				continue;
			}
			let xyz = self.vec_of(&v, &[3], key)?;
			if let Some(bad) = xyz.iter().find(|n| !(min..=max).contains(*n)) {
				return Err(self.err(format!("each of an effect's {key} (x, y, z) is {} to {}, not {}", range(min), range(max), range(*bad))));
			}
			given.push((key.into(), Value::obj(vec![("x", Value::num(xyz[0])), ("y", Value::num(xyz[1])), ("z", Value::num(xyz[2]))])));
		}
		let color = ng(&named, "color").or(ng(&named, "colour"));
		if let Some(c) = self.color_of(&color)? {
			given.push(("color".into(), Value::str(c)));
		}
		let additive = ng(&named, "additive");
		if !additive.is_undef() {
			let b = match additive.num() {
				Some(n) if n == 0.0 || n == 1.0 => n == 1.0,
				_ => return Err(self.err(format!("an effect's additive is true or false, not {}", describe(&additive)))),
			};
			given.push(("additive".into(), Value::Bool(b)));
		}
		let seed = ng(&named, "seed");
		if !seed.is_undef() {
			let n = self.num(&seed, "seed")?;
			if n.fract() != 0.0 || !(0.0..=SEED_MAX).contains(&n) {
				return Err(self.err(format!("an effect's seed is a whole number 0 to {}, not {}", range(SEED_MAX), range(n))));
			}
			given.push(("seed".into(), Value::num(n)));
		}
		Ok(V::Rec(Rc::new(Rec::Thing(thing(Source { given: Value::Obj(given), tilt }, at, turn)))))
	}
}

/// The line `inspect` writes for a name bound to an effect: the word with its kind, place, turn and every option as
/// given, so the listing holds the whole effect however many statements made it. None for any other value.
pub fn source_line(name: &str, value: &Value) -> Option<String> {
	let t = match crate::value::rec_from_value(value)? {
		Rec::Thing(t) => t,
		_ => return None,
	};
	let s = source_of(&t)?;
	let num = |v: f64| cc_doc::json::fmt_number(crate::value::round3(v));
	let exact = cc_doc::json::fmt_number;
	let kind = s.given.get("preset").and_then(Value::as_str).unwrap_or("smoke");
	let mut line = format!("{name} = effect(\"{kind}\", at=({}, {}, {})", num(t.at[0]), num(t.at[1]), num(t.at[2]));
	if s.tilt != [0.0; 2] {
		line.push_str(&format!(", turn=({}, {}, {})", num(s.tilt[0]), num(t.turn), num(s.tilt[1])));
	} else if t.turn != 0.0 {
		line.push_str(&format!(", turn={}", num(t.turn)));
	}
	for (key, v) in s.given.as_obj().unwrap_or(&[]) {
		let text = match v {
			Value::Num(n) => exact(*n),
			Value::Bool(b) => if *b { "true".to_string() } else { "false".to_string() },
			Value::Str(c) => format!("\"{c}\""),
			Value::Obj(_) => format!("({}, {}, {})", exact(v.get("x").and_then(Value::as_f64).unwrap_or(0.0)), exact(v.get("y").and_then(Value::as_f64).unwrap_or(0.0)), exact(v.get("z").and_then(Value::as_f64).unwrap_or(0.0))),
			_ => continue,
		};
		if key != "preset" {
			line.push_str(&format!(", {key}={text}"));
		}
	}
	line.push(')');
	for p in &t.pins {
		line.push_str(&format!(" | pin({}, ({}, {}, {}){})", exact(p.frame), num(p.x), num(p.y), num(p.z), if t.keep_turn { ", face=keep" } else { "" }));
	}
	if let Some(w) = &t.with {
		line.push_str(&format!(" | with({w})"));
	}
	Some(line)
}
