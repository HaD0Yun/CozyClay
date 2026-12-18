//! qa/hints-self.js. What fix.self (fix/self.js, fix/self-repair.js) did about an arm in the body, for the BODY and FACE
//! hints (hints-contact.js): repaired here and this much stays, left here (with why), or off for the take. The repair
//! names its spans and what it left with absolute frames (fixed.self.spans[].at, fixed.self.left[].at "f<a>-f<b>",
//! side l/r: the first and last of a group of frames one side left for one reason, its frames counted), as QA's groups
//! do (g.first..g.last).
use super::seam_b::{items, js_str, m3s, nn, Explain, Group, JsVal};

/// The first "f<a>-f<b>" in at.
fn frames_of(at: &str) -> Option<(i64, i64)> {
	let b = at.as_bytes();
	for i in 0..b.len() {
		if b[i] != b'f' {
			continue;
		}
		let digits = |mut j: usize| {
			let s = j;
			while j < b.len() && b[j].is_ascii_digit() {
				j += 1;
			}
			(s, j)
		};
		let (s1, e1) = digits(i + 1);
		if e1 == s1 || e1 + 1 >= b.len() || b[e1] != b'-' || b[e1 + 1] != b'f' {
			continue;
		}
		let (s2, e2) = digits(e1 + 2);
		if e2 == s2 {
			continue;
		}
		return Some((at[s1..e1].parse().ok()?, at[s2..e2].parse().ok()?));
	}
	None
}

/// Whether "f<a>-f<b>" overlaps frames first..last.
fn overlaps(at: &JsVal, first: i64, last: i64) -> bool {
	let text = if at.is_nullish() { String::new() } else { js_str(at) };
	frames_of(&text).is_some_and(|(a, b)| a <= last && b >= first)
}

/// "; fix.self ..." for group g of arm part `part` ("hand_r", "farm_l", "uarm_r"), or "" when the repair has nothing to
/// say.
pub fn self_note(x: &dyn Explain, g: &Group, part: &str) -> String {
	// /_([lr])$/ and /^(hand|farm|uarm)_/
	let side = part.strip_suffix("_l").map(|_| "l").or_else(|| part.strip_suffix("_r").map(|_| "r"));
	let Some(side) = side else { return String::new() };
	if !["hand_", "farm_", "uarm_"].iter().any(|p| part.starts_with(p)) {
		return String::new();
	}
	let fix = x.spec().get("fix");
	if fix == &JsVal::Bool(false) || fix.get("self") == &JsVal::Bool(false) {
		return "; fix.self is off for this take: turn it on to move the arm out (with its IK, or its FK angles)".into();
	}
	let fixed = x.out().fixed().get("self").clone();
	if let Some(left) = items(fixed.get("left")).iter().find(|l| l.get("side").str() == Some(side) && overlaps(l.get("at"), g.first, g.last)) {
		return format!("; fix.self left {} ({})", js_str(left.get("at")), js_str(left.get("why")));
	}
	match items(fixed.get("spans")).iter().find(|s| overlaps(s.get("at"), g.first, g.last)) {
		Some(span) => format!("; fix.self moved the arm out over {} (deepest {} -> {} m) and this stays", js_str(span.get("at")), m3s(nn(span.get("depth").get("0"), f64::NAN)), m3s(nn(span.get("depth").get("1"), f64::NAN))),
		None => String::new(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn spans() {
		assert_eq!(frames_of("f12-f30"), Some((12, 30)));
		assert_eq!(frames_of("left f3-f9 (reach)"), Some((3, 9)));
		assert_eq!(frames_of("f12-30"), None);
		assert!(overlaps(&JsVal::Str("f10-f20".into()), 20, 25));
		assert!(!overlaps(&JsVal::Str("f10-f20".into()), 21, 25));
		assert!(!overlaps(&JsVal::Undef, 0, 100));
	}
}
