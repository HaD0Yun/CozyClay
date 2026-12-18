//! Port of `src/motion3/repair-watch.js` (141 lines). The stop rule of the compile-repair loop (motion.compile): a short
//! note in the answer when more compiles stopped paying. It never refuses a compile.
//!   polish  an earlier compile of this character in this turn had 0 blocking problems: say so and state the done rule
//!   cap     REPAIR_CAP compiles after the first: report what still fails on the best take
//!   stuck   the same failing groups (or more) for STUCK_AFTER compiles in a row, neither fewer nor DELTA_STEP less
//!           severe: stop patching them, start over, take another approach, or report what the best take still fails
//! Every rule reads the blocking groups only (qa/blocking.js). History is per character and agent turn; in a turn the
//! cap counts agent steps (the compiles of one tool call are one step). A note never leaves the take empty: the line
//! keeps its best compile per placement (`at`, the last PLACES of them) with its take, and a note on a compile that did
//! not install itself answers `install`: the best take here, when the character carries no take or one the watch put
//! on that this one beats. The texts are the JS's, byte for byte (a model reads them).
use super::edit_lanes::Lanes;
use super::edit_vals::{arr, get};
use cc_doc::json::Value;
use std::collections::HashMap;

const STUCK_AFTER: usize = 3;
const REPAIR_CAP: i64 = 10;
const DELTA_STEP: f64 = 0.05;
const KEPT: usize = 32;
// lines whose best takes are kept (the newest)
const TAKES: usize = 4;
// placements per line whose best take is kept
const PLACES: usize = 3;
const SAY_CODES: usize = 2;
// a take plays in the character's placement frame: one the watch put on says so (a move misaligns it)
const POS: &str = "bound to this position (recompile after a move)";

/// One compile as the watch keeps it.
#[derive(Clone, Debug)]
struct Seen<T: Clone> {
	spec_id: String,
	at: String,
	ok: bool,
	fails: Vec<String>,
	n: f64,
	sev: f64,
	all: usize,
	streak: usize,
	core: Vec<String>,
	take: Option<T>,
}

fn severity(groups: &[Value]) -> f64 {
	groups.iter().map(|g| super::edit_vals::finite(get(g, "severity")).unwrap_or(0.0)).sum()
}
fn superset(a: &[String], b: &[String]) -> bool {
	b.iter().all(|k| a.contains(k))
}
fn better<T: Clone>(a: &Seen<T>, b: &Seen<T>) -> bool {
	if a.ok != b.ok {
		a.ok
	} else if a.n != b.n {
		a.n < b.n
	} else if a.sev != b.sev {
		a.sev < b.sev
	} else {
		a.all < b.all
	}
}
fn problems(n: f64) -> String {
	format!("{} blocking problem{}", crate::math::num_str(n), if n == 1.0 { "" } else { "s" })
}
/// `cut(s)`: at most 40 UTF-16 units, the 40th a "~".
fn cut(s: &str) -> String {
	if s.encode_utf16().count() <= 40 {
		return s.to_string();
	}
	let mut out = String::new();
	let mut units = 0;
	for c in s.chars() {
		if units + c.len_utf16() > 39 {
			break;
		}
		units += c.len_utf16();
		out.push(c);
	}
	out + "~"
}
fn named<T: Clone>(c: &Seen<T>) -> String {
	format!("{} ({})", c.spec_id, problems(c.n))
}

/// A watch line: one character in one turn.
#[derive(Clone)]
struct Line<T: Clone> {
	compiles: usize,
	steps: usize,
	call: Option<String>,
	last: Option<Seen<T>>,
	before: Option<Seen<T>>,
	passed: Option<String>,
	best: Option<Seen<T>>,
	picks: Vec<(String, Seen<T>)>,
	held: Option<Seen<T>>,
	mine: Option<Seen<T>>,
	noted: bool,
	depth: HashMap<String, i64>,
}

impl<T: Clone> Default for Line<T> {
	fn default() -> Self {
		Line { compiles: 0, steps: 0, call: None, last: None, before: None, passed: None, best: None, picks: Vec::new(), held: None, mine: None, noted: false, depth: HashMap::new() }
	}
}

/// One compile's facts for `note`.
pub struct Compile<'a, T> {
	pub character_id: &'a str,
	pub turn_id: Option<&'a str>,
	pub call_id: Option<&'a str>,
	pub spec_id: &'a str,
	/// the specId it patched; None for a whole spec
	pub base: Option<&'a str>,
	/// the full QA { ok, groups }
	pub qa: &'a Value,
	/// the placement key of the compile
	pub at: &'a str,
	/// its baked take (kept while it is the best at `at`)
	pub take: Option<T>,
	/// whether this compile put its own take on the character
	pub installed: bool,
	/// the specId of the take the character carries now (after this compile)
	pub current: Option<&'a str>,
}

/// `note`'s answer: { say?, polish?, install?: { specId, take } }.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Note<T> {
	pub say: Option<String>,
	pub polish: bool,
	pub install: Option<(String, T)>,
}

/// `createRepairWatch()`.
pub struct RepairWatch<T: Clone> {
	lines: Vec<(String, Line<T>)>,
}

impl<T: Clone> Default for RepairWatch<T> {
	fn default() -> Self {
		RepairWatch { lines: Vec::new() }
	}
}

impl<T: Clone> RepairWatch<T> {
	pub fn new() -> Self {
		Self::default()
	}

	/// The line of a key, moved to the newest; a new one drops the oldest past KEPT.
	fn line_of(&mut self, key: &str) -> usize {
		if let Some(i) = self.lines.iter().position(|(k, _)| k == key) {
			let l = self.lines.remove(i);
			self.lines.push(l);
			return self.lines.len() - 1;
		}
		self.lines.push((key.to_string(), Line::default()));
		if self.lines.len() > KEPT {
			self.lines.remove(0);
		}
		self.lines.len() - 1
	}

	/// Every take the watch still keeps (a caller that holds the takes by a token drops the others).
	pub fn takes(&self) -> Vec<T> {
		let mut out = Vec::new();
		for (_, l) in &self.lines {
			let seen = [&l.last, &l.before, &l.best, &l.held, &l.mine].into_iter().flatten().chain(l.picks.iter().map(|(_, s)| s));
			out.extend(seen.filter_map(|s| s.take.clone()));
		}
		out
	}

	/// One compile's note.
	pub fn note<L: Lanes>(&mut self, l: &L, c: Compile<T>) -> Note<T> {
		let idx = self.line_of(&format!("{}\u{0}{}", c.character_id, c.turn_id.unwrap_or("")));
		let groups = l.blocking_of(arr(get(c.qa, "groups")));
		let n = l.blocking_count(c.qa);
		let fails: Vec<String> = {
			let mut v: Vec<String> = Vec::new();
			for g in &groups {
				let k = l.group_key(g);
				if !v.contains(&k) {
					v.push(k);
				}
			}
			v
		};
		let mut now = Seen { spec_id: c.spec_id.to_string(), at: c.at.to_string(), ok: n == 0.0, fails: fails.clone(), n, sev: severity(&groups), all: arr(get(c.qa, "groups")).len(), streak: 1, core: fails, take: None };
		let lines_len = self.lines.len();
		let line = &mut self.lines[idx].1;
		// a step: one agent call (its compiles share callId) or one compile
		let step = c.call_id.is_none() || c.call_id.map(str::to_string) != line.call;
		if step {
			line.before = line.last.clone();
		}
		let fresh = c.base.is_none() && line.noted;
		if let Some(prev) = line.before.as_ref() {
			if !fresh && !now.fails.is_empty() && !prev.fails.is_empty() && superset(&now.fails, &prev.fails) && now.n >= prev.n && now.sev > prev.sev * (1.0 - DELTA_STEP) {
				now.streak = prev.streak + 1;
				now.core = prev.core.clone();
			}
		}
		line.compiles += 1;
		if step {
			line.steps += 1;
		}
		line.call = c.call_id.map(str::to_string);
		let depth = match c.base {
			None => 0,
			Some(b) => line.depth.get(b).copied().unwrap_or(0) + 1,
		};
		line.depth.insert(c.spec_id.to_string(), depth);
		let repairs = if c.turn_id.is_some() { line.steps as i64 - 1 } else { depth };
		let passed = line.passed.clone();
		let best = line.best.clone();
		line.last = Some(now.clone());
		if now.ok && line.passed.is_none() {
			line.passed = Some(c.spec_id.to_string());
		}
		if best.as_ref().is_none_or(|b| better(&now, b)) {
			line.best = Some(now.clone());
		}
		// the best take at this placement (each of the last PLACES keeps its own), and the agent's own install
		let mut pick = line.picks.iter().find(|(k, _)| *k == c.at).map(|(_, p)| p.clone());
		let mut drop_old_takes = false;
		if pick.as_ref().is_none_or(|p| better(&now, p)) {
			let mut p = now.clone();
			p.take = c.take.clone();
			pick = Some(p);
			drop_old_takes = true;
		}
		let pick = pick.unwrap();
		line.picks.retain(|(k, _)| *k != c.at);
		line.picks.push((c.at.to_string(), pick.clone()));
		if line.picks.len() > PLACES {
			line.picks.remove(0);
		}
		if c.installed {
			line.mine = Some(now.clone());
		}
		let held = line.held.clone();
		let mine_seen = line.mine.clone();
		if drop_old_takes {
			// lines past the newest TAKES keep their notes but no take
			let older = lines_len.saturating_sub(TAKES);
			for (_, other) in self.lines.iter_mut().take(older) {
				for (_, p) in other.picks.iter_mut() {
					p.take = None;
				}
			}
		}
		let line = &mut self.lines[idx].1;
		let past = |x: &Seen<T>| match &best {
			Some(b) if b.spec_id != x.spec_id && better(b, x) => format!("; best so far {}", named(b)),
			_ => String::new(),
		};
		let kind = if passed.as_ref().is_some_and(|p| p != c.spec_id) {
			Some("polish")
		} else if repairs >= REPAIR_CAP && !now.ok {
			Some("cap")
		} else if now.streak >= STUCK_AFTER {
			Some("stuck")
		} else {
			None
		};
		line.noted = kind.is_some() && passed.is_none();
		let Some(kind) = kind else { return Note { say: None, polish: false, install: None } };
		// the take to leave on the character: this compile's, or the agent's own, when it carries it; else fill an
		// empty take, or upgrade the one the watch put on, with the best here; a take from before this line stays
		let mine = mine_seen.as_ref().is_some_and(|m| Some(m.spec_id.as_str()) == c.current);
		let watched = held.as_ref().is_some_and(|h| Some(h.spec_id.as_str()) == c.current);
		let keeps = !c.installed && !mine && watched && held.as_ref().is_some_and(|h| h.at == c.at && !better(&pick, h));
		let fills = !c.installed && !mine && !keeps && (c.current.is_none() || watched) && pick.take.is_some();
		let install = if fills { Some((pick.spec_id.clone(), pick.take.clone().unwrap())) } else { None };
		if install.is_some() {
			line.held = Some(pick.clone());
		}
		let status = if c.installed {
			format!("This take is installed{}.", past(&now))
		} else if install.is_some() {
			format!("Installed the best take here, {}, {POS}.", named(&pick))
		} else if mine {
			let m = mine_seen.as_ref().unwrap();
			format!("Your installed take {} stays{}.", named(m), past(m))
		} else if keeps {
			format!("{} stays installed, {POS}.", named(held.as_ref().unwrap()))
		} else if c.current.is_some() && pick.take.is_some() {
			format!("The earlier take stays; to replace it, install the best take here, {}.", named(&pick))
		} else {
			format!("Install the best take here, {}.", named(&pick))
		};
		// the done rule (#1114) in the words of the system prompt and the task header
		let asked = "done is that take with every visible criterion met and ONE look: verify_result { visual: \"contact_sheet\", frames: \"beats\" } once, checking only that the action reads at a glance (the defining move is there, held poses are locked, contacts look like contacts, effort matches the load). If it does not read, fix that; else stop at once: install that take and report its warnings in one line. Warnings and verify_result physics findings are reported, never a reason to go on; after done, no variants or comparison scripts";
		let unit = if c.turn_id.is_some() && c.call_id.is_some() { "calls" } else { "compiles" };
		let say = match kind {
			"polish" => {
				let passed = passed.unwrap();
				match &install {
					None => format!("{passed} has 0 blocking problems: {asked}."),
					Some((id, _)) if *id == passed => format!("{passed} has 0 blocking problems and is now installed, {POS}: {asked}."),
					Some(_) => format!("{passed} has 0 blocking problems at another position; the best take here, {}, is installed, {POS}. Report its problems; {asked}.", named(&pick)),
				}
			}
			"cap" => format!("{repairs} repair {unit}. {status} Report its problems; stop unless asked for more."),
			_ => {
				let codes = &now.core;
				let mut names = codes.iter().take(SAY_CODES).map(|x| cut(x)).collect::<Vec<_>>().join(", ");
				if codes.len() > SAY_CODES {
					names += &format!(" +{}", codes.len() - SAY_CODES);
				}
				format!("{names} unchanged over {} {unit}. Stop patching it or re-applying its hint: start afresh or try another approach. {status} If neither helps, report its problems.", now.streak)
			}
		};
		Note { say: Some(say), polish: kind == "polish", install }
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::edit_lanes::tests::Fake;
	use cc_doc::json::parse;

	fn qa(groups: &str) -> Value {
		parse(&format!(r#"{{"ok":false,"groups":{groups}}}"#)).unwrap()
	}

	#[test]
	fn three_same_failures_are_stuck() {
		let l = Fake::default();
		let mut w: RepairWatch<u32> = RepairWatch::new();
		let q = qa(r#"[{"kind":"POP","subject":"hips","severity":2}]"#);
		let mk = |id: &'static str, take: u32| Compile { character_id: "c1", turn_id: None, call_id: None, spec_id: id, base: None, qa: &q, at: "p", take: Some(take), installed: false, current: None };
		assert_eq!(w.note(&l, mk("spec-a", 1)).say, None);
		assert_eq!(w.note(&l, mk("spec-b", 2)).say, None);
		let n = w.note(&l, mk("spec-c", 3));
		assert_eq!(n.say.unwrap(), "POP hips unchanged over 3 compiles. Stop patching it or re-applying its hint: start afresh or try another approach. Installed the best take here, spec-a (1 blocking problem), bound to this position (recompile after a move). If neither helps, report its problems.");
		assert_eq!(n.install, Some(("spec-a".to_string(), 1)));
	}

	#[test]
	fn a_clean_take_then_another_compile_is_polish() {
		let l = Fake::default();
		let mut w: RepairWatch<u32> = RepairWatch::new();
		let clean = parse(r#"{"ok":true,"groups":[]}"#).unwrap();
		let q = qa(r#"[{"kind":"POP","subject":"hips","severity":2}]"#);
		let n = w.note(&l, Compile { character_id: "c", turn_id: Some("t"), call_id: None, spec_id: "spec-ok", base: None, qa: &clean, at: "p", take: Some(7), installed: true, current: Some("spec-ok") });
		assert!(n.say.is_none());
		let n = w.note(&l, Compile { character_id: "c", turn_id: Some("t"), call_id: None, spec_id: "spec-2", base: Some("spec-ok"), qa: &q, at: "p", take: Some(8), installed: false, current: Some("spec-ok") });
		assert!(n.polish);
		assert!(n.say.unwrap().starts_with("spec-ok has 0 blocking problems: done is that take"));
		assert_eq!(cut(&"x".repeat(41)), format!("{}~", "x".repeat(39)));
	}
}
