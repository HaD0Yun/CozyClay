//! fix/flight-gate.js. What a flight fix may not do (#1124 Proof: no new penetration or REACH, no goal lost).
//! fix.ballistic and fix.spin run last, so nothing repairs what they cause: a hop keyed over a hurdle higher than its
//! frames can carry it comes down on the hurdle once its centre of mass rides the parabola. Each move is read against the
//! frames before the flight fixes, with QA's own checks (qa/checks.js worldChecks, object-checks.js, people-checks.js,
//! goals.js) and the spec's allowances. A frame is worse when a part goes into something deeper than it went before, by
//! more than TOL; a take is worse when a goal the frames before met is missed. The fix then gives the flight its frames
//! back and says so (fixed.ballistic.skipped, fixed.spin.left). Only the flight's own frames are read. A move is worse
//! too where it adds a POP over POP_HARD on the flight's push-off or impact frames (qa/flight-checks.js contactFrames).

use cc_doc::Value;

use super::ease::round4;
use super::ext::{limits_with, Host, POP_HARD};
use super::take::{list, n, strs, Out, Pop};
use crate::math as jm;

/// Metres: deeper than the frames before by less than this is the same depth.
const TOL: f64 = 0.001;
const KINDS: [&str; 3] = ["COLLIDE", "REACH", "PERSON"];

/// reading(out, a, b): `${frame} ${subject}` -> (msg, value m) over frame indices a..b, in the order first read.
type Reading = Vec<(String, (String, f64))>;

fn reading<H: Host>(host: &H, out: &Out<H::X>, a: i64, b: i64) -> Reading {
	let spec = out.spec();
	let empty = Value::Obj(vec![]);
	let checks = spec.get("checks").unwrap_or(&empty);
	let limits = limits_with(checks.get("limits"));
	let mut at: Reading = vec![];
	let mut push = |msg: &str, f: i64, value: f64| {
		let key = format!("{f} {msg}");
		match at.iter_mut().find(|(k, _)| *k == key) {
			Some((_, slot)) => {
				if !(slot.1 >= value) {
					*slot = (msg.to_string(), value);
				}
			}
			None => at.push((key, (msg.to_string(), value))),
		}
	};
	for f in a..=b {
		let objs = host.objects_at(out, f);
		for (_, msg, value) in host.world_checks(out, f, &objs, &limits, checks.get("allow")) {
			push(&msg, f, value);
		}
	}
	// peopleChecks reads frames, f0 and the scene alone: the window is a view (its frame i is a + i of out)
	let people = host.people_checks(out, &out.ctx, out.f0 + a, &out.frames[a as usize..=b as usize], checks);
	let mut issues = host.object_checks(out);
	issues.extend(people.into_iter().map(|mut i| {
		i.frame += a;
		i
	}));
	for i in issues {
		if KINDS.contains(&i.kind.as_str()) && i.frame >= a && i.frame <= b {
			push(&i.msg, i.frame, i.value);
		}
	}
	at
}

/// metGoals(out): the names of the spec's goals out meets now.
fn met_goals<H: Host>(host: &H, out: &Out<H::X>) -> Vec<String> {
	let goals = out.spec().get("goals");
	if list(goals).is_empty() {
		return vec![];
	}
	let mut names: Vec<String> = vec![];
	for (name, ok) in host.goal_checks(out, goals.unwrap()) {
		if ok && !names.contains(&name) {
			names.push(name);
		}
	}
	names
}

/// What a gate read after a move: the subjects it entered and how deep, the goals it lost, the POPs it added.
#[derive(Clone, Debug, PartialEq)]
pub struct GateHit {
	pub into: Vec<String>,
	pub depth: f64,
	pub lost: Vec<String>,
	pub pops: Vec<String>,
}

impl GateHit {
	/// { into, depth, lost?, pops? }: its fields, for a report.
	pub fn fields(&self) -> Vec<(&'static str, Value)> {
		let mut f = vec![("into", strs(&self.into)), ("depth", n(self.depth))];
		if !self.lost.is_empty() {
			f.push(("lost", strs(&self.lost)));
		}
		if !self.pops.is_empty() {
			f.push(("pops", strs(&self.pops)));
		}
		f
	}
}

/// hitSays(hit): "enter <subjects> by <depth> m" and/or "lose goal <names>" and/or the POPs.
pub fn hit_says(hit: &GateHit) -> String {
	let mut parts = vec![];
	if !hit.into.is_empty() {
		parts.push(format!("enter {} by {} m", hit.into.join(", "), super::take::js(hit.depth)));
	}
	if !hit.lost.is_empty() {
		parts.push(format!("lose goal {}", hit.lost.join(", ")));
	}
	if !hit.pops.is_empty() {
		parts.push(format!("add a POP over {} cm/f^2 ({})", super::take::js(jm::round(POP_HARD * 100.0)), hit.pops.join(", ")));
	}
	parts.join(" and ")
}

/// contactFrames(a, b) (qa/flight-checks.js): the push-off and impact frames of flight [a, b].
fn contact_frames(a: i64, b: i64) -> [i64; 6] {
	[a - 1, a, a + 1, b + 1, b + 2, b + 3]
}

/// addedPops(out, a, b, was): the POPs over POP_HARD on run [a, b]'s contact frames that `was` did not read.
fn added_pops<H: Host>(host: &H, out: &Out<H::X>, a: i64, b: i64, was: &[(String, Pop)]) -> Vec<String> {
	let at = contact_frames(a, b);
	host.pops_of(out)
		.into_iter()
		.filter(|(key, i)| at.contains(&i.frame) && i.value > POP_HARD && !was.iter().any(|(k, _)| k == key))
		.map(|(key, i)| format!("{} f{}", key.split(' ').next().unwrap_or(""), i.frame + out.f0))
		.collect()
}

/// flightGate(out, runs, pops): the flights as they are before any flight fix; `hit(a, b)` reads run [a, b] after a move.
pub struct Gate {
	keyed: Vec<(i64, Reading)>,
	met: Vec<String>,
	pops: Vec<(String, Pop)>,
}

impl Gate {
	pub fn new<H: Host>(host: &H, out: &Out<H::X>, runs: &[(i64, i64)], pops: Vec<(String, Pop)>) -> Gate {
		let mut keyed: Vec<(i64, Reading)> = vec![];
		for &(a, b) in runs {
			let r = reading(host, out, a, b);
			match keyed.iter_mut().find(|(k, _)| *k == a) {
				Some(slot) => slot.1 = r,
				None => keyed.push((a, r)),
			}
		}
		Gate { keyed, met: met_goals(host, out), pops }
	}

	/// gate(a, b): None, or what the move entered, the goals it lost and the POPs it added.
	pub fn hit<H: Host>(&self, host: &H, out: &Out<H::X>, a: i64, b: i64) -> Option<GateHit> {
		let was = &self.keyed.iter().find(|(k, _)| *k == a).expect("a run the gate read").1;
		let mut into: Vec<String> = vec![];
		let mut depth: f64 = 0.0;
		for (key, (msg, value)) in reading(host, out, a, b) {
			let before = was.iter().find(|(k, _)| *k == key).map(|(_, v)| v.1).unwrap_or(0.0);
			if value <= before + TOL {
				continue;
			}
			if !into.contains(&msg) {
				into.push(msg);
			}
			depth = jm::max(depth, value);
		}
		let now = if self.met.is_empty() { vec![] } else { met_goals(host, out) };
		let lost: Vec<String> = self.met.iter().filter(|nm| !now.contains(nm)).cloned().collect();
		let added = added_pops(host, out, a, b, &self.pops);
		if into.is_empty() && lost.is_empty() && added.is_empty() {
			return None;
		}
		Some(GateHit { into, depth: round4(depth), lost, pops: added })
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn hit_says_joins_what_the_move_did() {
		let h = GateHit { into: vec!["COLLIDE shin_l x hurdle".into()], depth: 0.048, lost: vec![], pops: vec![] };
		assert_eq!(hit_says(&h), "enter COLLIDE shin_l x hurdle by 0.048 m");
		let h = GateHit { into: vec![], depth: 0.0, lost: vec!["apex".into()], pops: vec!["RightHand f12".into()] };
		assert_eq!(hit_says(&h), "lose goal apex and add a POP over 25 cm/f^2 (RightHand f12)");
	}
}
