//! qa/severity.js. C6. How bad a QA issue group is, one formula for the agent (qa.groups order and severity), the
//! open-parameter search (search.js cost) and repair (repair.js): the issue count weighted by how far the worst issue is
//! past its limit, at most 4x. See docs/motion-api-v3.1.md.
use super::seam_b::Group;
use crate::math as jm;

/// Kinds whose value must stay ABOVE the limit (a cosine, a drop, a clearance).
pub const LOW_IS_BAD: [&str; 3] = ["ORIENT", "BELOW", "CLEARANCE"];

pub fn low_is_bad(kind: &str) -> bool {
	LOW_IS_BAD.contains(&kind)
}

/// How far the worst issue of group g is past its limit (>= 0, in the kind's unit).
pub fn excess_of(g: &Group) -> f64 {
	jm::max(0.0, if low_is_bad(&g.kind) { g.limit - g.worst } else { g.worst - g.limit })
}

/// Unrounded severity; search.js sums these as its cost.
pub fn weight_of(g: &Group) -> f64 {
	g.count * (1.0 + jm::min(3.0, excess_of(g) / jm::max(g.limit.abs(), 0.01)))
}

/// Severity of group g, rounded to 2 decimals.
pub fn severity_of(g: &Group) -> f64 {
	jm::round(weight_of(g) * 100.0) / 100.0
}

fn is_word(c: char) -> bool {
	c.is_ascii_alphanumeric() || c == '_'
}

/// The MEASURE pattern `(?<![\w\-.[])[-+]?\d+(\.\d+)?|\bf\d+\b` with every match replaced: "f#" for a frame, "#" else.
fn replace_measures(s: &str) -> String {
	let c: Vec<char> = s.chars().collect();
	let n = c.len();
	let digits = |mut i: usize| {
		while i < n && c[i].is_ascii_digit() {
			i += 1;
		}
		i
	};
	let mut out = String::new();
	let mut i = 0;
	while i < n {
		// the first alternative: a free-standing number
		let free = i == 0 || !(is_word(c[i - 1]) || matches!(c[i - 1], '-' | '.' | '['));
		if free {
			let mut j = i;
			if matches!(c[j], '-' | '+') {
				j += 1;
			}
			let mut end = digits(j);
			if end > j {
				if end + 1 < n && c[end] == '.' && c[end + 1].is_ascii_digit() {
					end = digits(end + 1);
				}
				out.push('#');
				i = end;
				continue;
			}
		}
		// the second alternative: a frame "f150" between word boundaries
		if c[i] == 'f' && (i == 0 || !is_word(c[i - 1])) {
			let end = digits(i + 1);
			if end > i + 1 && (end == n || !is_word(c[end])) {
				out.push_str("f#");
				i = end;
				continue;
			}
		}
		out.push(c[i]);
		i += 1;
	}
	out
}

/// The grouping key of an issue (kind + subject): every measurement in the subject becomes "#", so one problem at many
/// frames and depths is one group. Digits that are part of a name stay: an id ("cube-6", "empty-2"), a bone
/// ("LeftHandIndex3"), a bracketed index ("contacts[1]", a default check name, qa/check-names.js) and the whole
/// "<name>: " prefix of a named check or goal.
pub fn group_key(kind: &str, subject: &str) -> String {
	let head = match subject.find(": ") {
		Some(cut) => &subject[..cut + 2],
		None => "",
	};
	format!("{} {}{}", kind, head, replace_measures(&subject[head.len()..]))
}

/// Adds excess (4 decimals) and severity to every group and returns them ordered: GOAL groups first, then severity,
/// then count, both descending (ties keep their order).
pub fn rank_groups(mut groups: Vec<Group>) -> Vec<Group> {
	for g in groups.iter_mut() {
		g.excess = Some(jm::round(excess_of(g) * 1e4) / 1e4);
		g.severity = Some(severity_of(g));
	}
	groups.sort_by(|a, b| {
		let goal = (b.kind == "GOAL") as i32 - (a.kind == "GOAL") as i32;
		let d = if goal != 0 {
			goal as f64
		} else {
			let s = b.severity.unwrap_or(f64::NAN) - a.severity.unwrap_or(f64::NAN);
			if s != 0.0 && !s.is_nan() { s } else { b.count - a.count }
		};
		d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
	});
	groups
}

#[cfg(test)]
mod tests {
	use super::*;
	fn g(kind: &str, worst: f64, limit: f64, count: f64) -> Group {
		Group { kind: kind.into(), subject: "s".into(), worst, limit, count, ..Group::default() }
	}
	#[test]
	fn keys() {
		assert_eq!(group_key("COLLIDE", "hand_r x cube-6"), "COLLIDE hand_r x cube-6");
		assert_eq!(group_key("REACH", "cup: 6.2 cm off its keys"), "REACH cup: # cm off its keys");
		assert_eq!(group_key("KEY", "root 12.0 cm off its key at f150"), "KEY root # cm off its key at f#");
		assert_eq!(group_key("ORIENT", "contacts[1]: cos -0.30"), "ORIENT contacts[1]: cos #");
		assert_eq!(group_key("X", "LeftHandIndex3 into box f12-f20 +3 x-5"), "X LeftHandIndex3 into box f#-f# # x-5");
		assert_eq!(group_key("X", "no foot on the ground f10-f14, hips fall at 20% of g"), "X no foot on the ground f#-f#, hips fall at #% of g");
	}
	#[test]
	fn severities() {
		let a = g("REACH", 0.05, 0.01, 2.0);
		assert_eq!(excess_of(&a), 0.04);
		assert_eq!(severity_of(&a), 8.0);
		let b = g("ORIENT", 0.5, 0.64, 1.0);
		assert!((excess_of(&b) - 0.14).abs() < 1e-12);
		assert_eq!(severity_of(&b), 1.22);
		let ranked = rank_groups(vec![a.clone(), g("GOAL", 0.0, 0.0, 1.0), g("SLIDE", 1.0, 0.0015, 1.0)]);
		assert_eq!(ranked.iter().map(|g| g.kind.as_str()).collect::<Vec<_>>(), ["GOAL", "REACH", "SLIDE"]);
		assert_eq!(ranked[1].excess, Some(0.04));
	}
}
