//! qa/verdict.js. C6. Is one compile's QA better than another's: the one rule repair (repair.js) keeps a change by and
//! the hint check (hint-check.js) offers a patch by. Better means all of
//!   less       the summed severity (severity.js) drops
//!   goals      no more goals fail, and every goal that held still holds
//!   problems   no more issue groups than before, unless a HARD group is gone and every new group is SMALL: a second
//!              hand that ends a LOAD may leave a forearm grazing the box, which the next repair round can finish
//!   trade      what got worse (a new group, or a group whose severity rose) costs at most half of what got better
//! Logs: a hint patch applied as sent made the take worse 49% of the time, and repair moved the root and broke the arms;
//! a lower sum alone let a change through that traded one failure for several new ones.
use super::index::QaResult;
use super::seam_b::{items, js_str, ns, truthy, Group, JsVal};
use super::severity::group_key;
use crate::math as jm;

fn groups_of(qa: Option<&QaResult>) -> &[Group] {
	qa.map(|q| q.groups.as_slice()).unwrap_or(&[])
}
fn sev_of(qa: Option<&QaResult>) -> f64 {
	groups_of(qa).iter().fold(0.0, |sum, g| sum + g.severity.unwrap_or(0.0))
}
fn goals_of(qa: Option<&QaResult>) -> &[JsVal] {
	qa.and_then(|q| q.goals.as_ref()).map(items).unwrap_or(&[])
}
fn held_of(qa: Option<&QaResult>) -> Vec<String> {
	goals_of(qa).iter().filter(|g| truthy(g.get("ok"))).map(|g| js_str(g.get("name"))).collect()
}
fn failed_of(qa: Option<&QaResult>) -> usize {
	goals_of(qa).iter().filter(|g| !truthy(g.get("ok"))).count()
}
const TRADE: f64 = 0.5;
// failures the take cannot keep (a hand that cannot hold its load), and the severity (severity.js) a new group may have
// for a change that ends one to pass with more groups: 5 is a few frames just past a limit, never a held failure
const HARD: [&str; 1] = ["LOAD"];
const SMALL: f64 = 5.0;
fn r2(x: f64) -> f64 {
	jm::round(x * 100.0) / 100.0
}

/// The group severities by key (severity.js groupKey), in the order the keys first come.
fn by_key(qa: Option<&QaResult>) -> Vec<(String, f64)> {
	let mut m: Vec<(String, f64)> = Vec::new();
	for g in groups_of(qa) {
		let k = group_key(&g.kind, &g.subject);
		let add = g.severity.unwrap_or(0.0);
		match m.iter_mut().find(|(n, _)| *n == k) {
			Some(slot) => slot.1 += add,
			None => m.push((k, 0.0 + add)),
		}
	}
	m
}

/// A group that got worse: { key, severity: [a, b] }.
#[derive(Clone, Debug, PartialEq)]
pub struct Worse {
	pub key: String,
	pub severity: [f64; 2],
}

/// compareQa's answer: { better, why, sev: [base, next], problems: [base, next], worse }.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
	pub better: bool,
	pub why: String,
	pub sev: [f64; 2],
	pub problems: [usize; 2],
	pub worse: Vec<Worse>,
}
impl Verdict {
	pub fn to_js(&self) -> JsVal {
		use super::seam_b::{num, obj};
		obj(vec![
			("better", JsVal::Bool(self.better)),
			("why", JsVal::Str(self.why.clone())),
			("sev", JsVal::array(vec![num(self.sev[0]), num(self.sev[1])])),
			("problems", JsVal::array(vec![num(self.problems[0] as f64), num(self.problems[1] as f64)])),
			("worse", JsVal::array(self.worse.iter().map(|w| obj(vec![("key", JsVal::Str(w.key.clone())), ("severity", JsVal::array(vec![num(w.severity[0]), num(w.severity[1])]))])).collect())),
		])
	}
}

/// compareQa(next, base) -> { better, why, sev: [base, next], problems: [base, next], worse: [{ key, severity: [a, b] }] }
/// why: the first rule that failed ("" when better); worse: the groups that got worse, worst first (at most 3).
pub fn compare_qa(next: Option<&QaResult>, base: Option<&QaResult>) -> Verdict {
	let a = by_key(base);
	let b = by_key(next);
	let get = |m: &[(String, f64)], k: &str| m.iter().find(|(n, _)| n == k).map(|(_, v)| *v);
	let (mut rise, mut drop) = (0.0, 0.0);
	let mut worse: Vec<Worse> = Vec::new();
	for (k, v) in &b {
		let was = get(&a, k).unwrap_or(0.0);
		if *v > was + 1e-9 {
			rise += v - was;
			worse.push(Worse { key: k.clone(), severity: [r2(was), r2(*v)] });
		} else {
			drop += was - v;
		}
	}
	for (k, v) in &a {
		if get(&b, k).is_none() {
			drop += v;
		}
	}
	worse.sort_by(|x, y| {
		let d = y.severity[1] - y.severity[0] - (x.severity[1] - x.severity[0]);
		d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
	});
	let sev = [r2(sev_of(base)), r2(sev_of(next))];
	let problems = [groups_of(base).len(), groups_of(next).len()];
	let held_next = held_of(next);
	let lost: Vec<String> = held_of(base).into_iter().filter(|n| !held_next.contains(n)).collect();
	let ends = groups_of(base).iter().any(|g| HARD.contains(&g.kind.as_str()) && get(&b, &group_key(&g.kind, &g.subject)).is_none())
		&& b.iter().all(|(k, v)| get(&a, k).is_some() || *v <= SMALL);
	let why = if !(sev_of(next) < sev_of(base) - 1e-9) {
		format!("summed severity {} -> {}", ns(sev[0]), ns(sev[1]))
	} else if failed_of(next) > failed_of(base) || !lost.is_empty() {
		format!("goal {}", if !lost.is_empty() { format!("\"{}\" no longer holds", lost[0]) } else { "failures rose".into() })
	} else if problems[1] > problems[0] && !ends {
		format!("problems {} -> {}", problems[0], problems[1])
	} else if rise > TRADE * drop + 1e-9 {
		match worse.first() {
			Some(w) => format!("{} got worse ({} -> {})", w.key, ns(w.severity[0]), ns(w.severity[1])),
			None => "undefined got worse (undefined)".into(),
		}
	} else {
		String::new()
	};
	Verdict { better: why.is_empty(), why, sev, problems, worse: worse.into_iter().take(3).collect() }
}

/// next is no worse than base: no more problems (at as many, the summed severity does not rise), no more goals fail,
/// none that held is lost.
pub fn no_worse(next: Option<&QaResult>, base: Option<&QaResult>) -> bool {
	let (gn, gb) = (groups_of(next).len(), groups_of(base).len());
	let held_next = held_of(next);
	(gn < gb || (gn == gb && sev_of(next) <= sev_of(base) + 1e-9)) && failed_of(next) <= failed_of(base) && held_of(base).iter().all(|n| held_next.contains(n))
}

/// Severity of the group with key `key` in qa (0 when it is gone).
pub fn severity_in(qa: Option<&QaResult>, key: &str) -> f64 {
	groups_of(qa).iter().filter(|g| group_key(&g.kind, &g.subject) == key).fold(0.0, |s, g| s + g.severity.unwrap_or(0.0))
}

#[cfg(test)]
mod tests {
	use super::*;
	use super::super::seam_b::{obj, st};
	fn grp(kind: &str, subject: &str, severity: f64) -> Group {
		Group { kind: kind.into(), subject: subject.into(), severity: Some(severity), ..Group::default() }
	}
	fn qa(groups: Vec<Group>, goals: Option<Vec<(&str, bool)>>) -> QaResult {
		QaResult { groups, goals: goals.map(|g| JsVal::array(g.into_iter().map(|(n, ok)| obj(vec![("name", st(n)), ("ok", JsVal::Bool(ok))])).collect())), ..QaResult::default() }
	}
	#[test]
	fn compare() {
		let base = qa(vec![grp("REACH", "arm_miss_r", 6.0), grp("SLIDE", "Left heel slides 1.2 cm", 2.0)], Some(vec![("sip", true)]));
		let next = qa(vec![grp("REACH", "arm_miss_r", 1.0)], Some(vec![("sip", true)]));
		let v = compare_qa(Some(&next), Some(&base));
		assert!(v.better, "{}", v.why);
		assert_eq!(v.sev, [8.0, 1.0]);
		assert_eq!(v.problems, [2, 1]);
		let lost = qa(vec![grp("REACH", "arm_miss_r", 1.0)], Some(vec![("sip", false)]));
		assert_eq!(compare_qa(Some(&lost), Some(&base)).why, "goal \"sip\" no longer holds");
		let more = qa(vec![grp("REACH", "arm_miss_r", 1.0), grp("POP", "Hips accel 2.00 cm/f^2 in one frame", 1.0), grp("POP", "Head x", 1.0)], Some(vec![("sip", true)]));
		assert_eq!(compare_qa(Some(&more), Some(&base)).why, "problems 2 -> 3");
		let same = compare_qa(Some(&base), Some(&base));
		assert_eq!(same.why, "summed severity 8 -> 8");
		let traded = qa(vec![grp("REACH", "arm_miss_r", 7.5)], Some(vec![("sip", true)]));
		let t = compare_qa(Some(&traded), Some(&base));
		assert_eq!(t.why, "REACH arm_miss_r got worse (6 -> 7.5)");
		assert!(no_worse(Some(&next), Some(&base)));
		assert!(!no_worse(Some(&more), Some(&next)));
		assert_eq!(severity_in(Some(&base), "SLIDE Left heel slides # cm"), 2.0);
	}
}
