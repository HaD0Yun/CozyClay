//! A general word of a human project's script for the frames a thing is shown on (language lane `lang`; root rules 1,
//! 5: any thing, an effect or a light too, nothing per kind):
//!
//! ```text
//! t | shown(from, to)        t | shown(from=, to=)
//! ```
//!
//! The thing is shown on the frames `from` to `to` (both included, whole frames from 0) and hidden on the others; a
//! thing given several spans is shown on each. The Studio keeps when a record is shown only in a take: a person's
//! installed take holds a `vis` track for it (src/lowvis/studio/install.js, a clip prop's `shown`; read by
//! src/object-travel.js trackShown), so the record is written into a take by crate::span_record. In the script the
//! spans ride in the thing's declared look (`look.shown`, a list of `[from, to]`), so they are kept, listed and
//! compared as its `set(...)` fields are; no record field holds them. In a box project it is no word.
//!
//! This module is a child of `run`, so it adds its word to the interpreter without opening its insides.

use std::rc::Rc;

use cc_doc::Value;

use super::{ng, pos_at, Ctx, Named};
use crate::parse::Res;
use crate::value::{describe, Rec, Thing, V};

/// The words a human project's script gains here.
pub(crate) const WORDS: [&str; 1] = ["shown"];
/// The key of the declared look that holds the spans (never a field of a record: crate::look_record reads only
/// `hidden`, `opacity` and `glow`).
pub const KEY: &str = "shown";
/// The last frame a span may name: the longest timeline (`timeline()`, 28800 frames).
pub const LAST_FRAME: f64 = 28799.0;

/// The spans a declared look holds, in the order they were said: `(from, to)` frames, both included.
pub fn spans_of(look: &Value) -> Vec<(f64, f64)> {
	look.get(KEY)
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.filter_map(|s| {
			let s = s.as_arr()?;
			Some((s.first()?.as_f64()?, s.get(1)?.as_f64()?))
		})
		.collect()
}

/// ` | shown(a, b)` for each span a declared value's look holds; empty for any other value.
pub fn shown_tail(value: &Value) -> String {
	let exact = cc_doc::json::fmt_number;
	value.get("look").map(spans_of).unwrap_or_default().iter().map(|(a, b)| format!(" | shown({}, {})", exact(*a), exact(*b))).collect()
}

impl Ctx<'_> {
	pub(super) fn shown_op(&mut self, pos: Vec<V>, named: Named) -> Res<V> {
		self.allowed(&named, &["from", "to"], "shown")?;
		let target = pos_at(&pos, 0);
		if target.person().is_some() {
			return Err(self.err("shown() gives a thing the frames it is shown on; a person is shown on every frame (hide one with its motion)"));
		}
		if pos.len() > 3 {
			return Err(self.err("shown() takes the first and the last frame the thing is shown on: shown(from, to)"));
		}
		let t = self.thing_arg(&target, "shown()")?;
		let frame = |me: &Self, v: V, what: &str| -> Res<Option<f64>> {
			if v.is_undef() {
				return Ok(None);
			}
			let n = me.num(&v, what)?;
			if n.fract() != 0.0 || !(0.0..=LAST_FRAME).contains(&n) {
				return Err(me.err(format!("shown()'s {what} is a whole frame from 0 to {}, not {}", cc_doc::json::fmt_number(LAST_FRAME), describe(&v))));
			}
			Ok(Some(n))
		};
		let from = frame(self, ng(&named, "from").or(pos_at(&pos, 1)), "from")?;
		let to = frame(self, ng(&named, "to").or(pos_at(&pos, 2)), "to")?;
		let (Some(from), Some(to)) = (from, to) else {
			return Err(self.err("shown() takes the first and the last frame the thing is shown on: shown(from, to)"));
		};
		if to < from {
			return Err(self.err(format!("shown()'s last frame {} is before its first frame {}", cc_doc::json::fmt_number(to), cc_doc::json::fmt_number(from))));
		}
		let mut spans: Vec<Value> = t.look.get(KEY).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
		spans.push(Value::Arr(vec![Value::num(from), Value::num(to)]));
		let mut look = if t.look.as_obj().is_some() { t.look.clone() } else { Value::obj(Vec::<(&str, Value)>::new()) };
		look.set(KEY, Value::Arr(spans));
		Ok(V::Rec(Rc::new(Rec::Thing(Thing { look, ..t }))))
	}
}
