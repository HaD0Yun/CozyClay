//! The words for things that move over time, as the script runs them (a child of `run`, so it reads the run's own
//! helpers). General words only (root rules 1, 5): any thing may be given places at frames (`pin`, the word a
//! person already has), and any thing or person may go with any thing (`with`). No word names a kind of thing or a
//! kind of path. What the document then holds is told by `crate::moving` when the eval writes it (rule 6).

use super::{ng, pos_at, rec, Ctx, Named, Res};
use crate::value::{describe, Person, Rec, Thing, ThingPin, V};
use cc_doc::json::fmt_number;

/// The words this file adds to a script of either form.
pub const MOVING_WORDS: [&str; 1] = ["with"];

/// The two ways a thing on a route may face (`pin(..., face=)`): its way of travel, or its own turn.
const FACES: [&str; 2] = ["travel", "keep"];

impl Ctx<'_> {
	/// `thing | pin(frame, place, face=travel | keep)`: the thing is at `place` at `frame`. A place left out holds
	/// the place before; (x, z) keeps the height before, (x, y, z) sets it, a thing or a person gives its spot on
	/// the floor plan. pin(0, place) moves the thing's own spot, as it does a person's.
	pub(super) fn pin_thing(&self, thing: &Thing, pos: &[V], named: &Named) -> Res<V> {
		let mut frame = ng(named, "frame");
		let mut spot = ng(named, "at");
		for v in pos.iter().skip(1) {
			if frame.is_undef() && v.is_num() {
				frame = v.clone();
			} else if spot.is_undef() {
				spot = v.clone();
			} else {
				return Err(self.err(format!("a thing's pin takes a frame and one place, not also {}", describe(v))));
			}
		}
		let frame = self.int_of(&frame, "a pin's frame")?;
		if frame < 0.0 {
			return Err(self.err("a pin's frame is 0 or later"));
		}
		let mut t = thing.clone();
		let face = ng(named, "face");
		if !face.is_undef() {
			let Some(word) = face.text().map(str::to_string) else {
				return Err(self.err(format!("a thing on a route faces its way of travel or keeps its own turn over the whole route: face=travel or face=keep, not {}", describe(&face))));
			};
			match FACES.iter().find(|f| **f == word.to_lowercase()) {
				Some(&"keep") => t.keep_turn = true,
				Some(_) => t.keep_turn = false,
				None => return Err(self.err(format!("a thing on a route faces its way of travel or keeps its own turn over the whole route: face=travel or face=keep, not {word}"))),
			}
		}
		let before = t.pins.last().map(|p| [p.x, p.y, p.z]).unwrap_or(t.at);
		let place = if spot.is_undef() {
			before
		} else if let Some(other) = spot.thing() {
			[other.at[0], before[1], other.at[2]]
		} else if spot.person().is_some() {
			let (x, _, z) = self.spot_of(&spot, "a pin's place")?;
			[x, before[1], z]
		} else {
			let p = self.vec_of(&spot, &[2, 3], "a pin's place (x, z) or (x, y, z)")?;
			if p.len() == 2 {
				[p[0], before[1], p[1]]
			} else {
				[p[0], p[1], p[2]]
			}
		};
		if frame == 0.0 {
			if !t.pins.is_empty() {
				return Err(self.err("pin(0, ...) comes before the other pins"));
			}
			t.at = place;
			return Ok(rec(Rec::Thing(t)));
		}
		if let Some(last) = t.pins.last() {
			if frame <= last.frame {
				return Err(self.err(format!("pins go in frame order: {} comes after {}", fmt_number(frame), fmt_number(last.frame))));
			}
		}
		// a route in the document runs from its first point to its last without a stop between: it may wait before
		// it starts and stays where it ends, so a hold between two moves cannot be stored (rule 7: refused, not lost)
		let same = |a: [f64; 3], b: [f64; 3]| cc_doc::math::hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2]) < 1e-4;
		let mut seq: Vec<[f64; 3]> = vec![t.at];
		seq.extend(t.pins.iter().map(|p| [p.x, p.y, p.z]));
		let first_move = (1..seq.len()).find(|i| !same(seq[*i], seq[i - 1]));
		let stall = first_move.and_then(|m| (m + 1..seq.len()).find(|j| same(seq[*j], seq[j - 1])));
		if let (Some(j), false) = (stall, same(before, place)) {
			return Err(self.err(format!("a thing's route moves without a stop from its first move to its last: it may wait before it starts and stays where it ends, but it cannot stop at frame {} and move again (declare a second thing for the second move)", fmt_number(t.pins[j - 2].frame))));
		}
		t.pins.push(ThingPin { frame, x: place[0], y: place[1], z: place[2] });
		Ok(rec(Rec::Thing(t)))
	}

	/// `a | with(b)`: thing or person `a` goes with thing `b` over the whole timeline, as if fixed to it where it
	/// stands next to `b` as `b` is declared.
	pub(super) fn with_word(&self, pos: Vec<V>, named: Named) -> Res<V> {
		self.allowed(&named, &[], "with")?;
		let who = pos_at(&pos, 0);
		let carrier = pos_at(&pos, 1);
		if pos.len() != 2 {
			return Err(self.err("with() goes after a thing or a person and names one thing: a | with(b)"));
		}
		if carrier.thing().is_none() {
			return Err(self.err(format!("with() names a thing declared before it, not {}", describe(&carrier))));
		}
		let Some(name) = self.name_of_value(&carrier).filter(|n| self.run.decls.get(n).map(|d| d.value.kind()) == Some("thing")) else {
			return Err(self.err("with() names a thing declared before it by its name; this thing has no name yet"));
		};
		if let Some(p) = who.person() {
			if p.rig {
				// the kernel's body reader does not read a rig figure grouped under an object (CONTRACT-HUMAN.md 2.3):
				// it would be neither measured nor drawn, so the ride is asked as body motion instead (rule 7)
				return Err(self.err(format!("a rig figure that rides {name} is body motion: ask with motion(\"...\"); the kernel does not read or draw a rig figure that goes with a thing")));
			}
			return Ok(rec(Rec::Person(Person { with: Some(name), ..p.clone() })));
		}
		if who.thing().is_some() {
			if self.name_of_value(&who).as_deref() == Some(name.as_str()) || self.assigning.as_deref() == Some(name.as_str()) {
				return Err(self.err(format!("{name} cannot go with itself")));
			}
			let t = self.thing_arg(&who, "with()")?;
			return Ok(rec(Rec::Thing(Thing { with: Some(name), ..t })));
		}
		Err(self.err(format!("with() goes after a thing or a person, not {}", describe(&who))))
	}
}

impl Ctx<'_> {
	/// `del(b)` while a name that stays goes with b: refused at the del line, since that name would go with nothing.
	pub(super) fn del_leaves_no_rider(&self, pos: &[V]) -> Res<()> {
		let mut gone = Vec::new();
		for v in pos {
			gone.push(self.decl_name(v)?);
		}
		for (name, d) in &self.run.decls.items {
			let with = match &*d.value {
				Rec::Thing(t) => t.with.clone(),
				Rec::Person(p) => p.with.clone(),
				_ => None,
			};
			if let Some(carrier) = with.filter(|c| gone.contains(c) && !gone.contains(name)) {
				return Err(self.err(format!("del({carrier}): {name} goes with {carrier}; del({name}) too, or declare {name} again without with({carrier}) before this line")));
			}
		}
		Ok(())
	}
}

/// Whether a thing carries words of this file (a route or a carrier): a group may not take it in, since a group is
/// made of boxes and would drop them.
pub(super) fn moving(t: &Thing) -> bool {
	!t.pins.is_empty() || t.with.is_some() || t.keep_turn
}
