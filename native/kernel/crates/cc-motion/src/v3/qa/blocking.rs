//! qa/blocking.js: which QA groups block a take and which are warnings (#1114). A motion is done at the first take with
//! 0 blocking problems, every visible criterion met and one look at its contact sheet; warnings go in the report, in
//! one line. Blocking is what a viewer sees at 960x540 or what breaks the request:
//!   always     GOAL KEY CONTACT LOAD TELEPORT FLIP, and GRAB CATCH
//!   REACH      an arm or leg short of a contact or an anchor by more than REACH_GAP: the cause names an anchor, or the
//!              limb end ends within the miss + NEAR of a surface; a target in the air is a warning
//!   FLOAT      only when no body part is within NEAR of the floor or a scene body on half the frames of one of its runs
//!   GROUND     the trunk, legs or head under the floor deeper than DEEP (palms, fingers and arms are warnings)
//!   COLLIDE BODY SELF FACE PERSON OBJECT   deeper than DEEP; fingers, thumbs and palms in a body are warnings
//!   POP        above POP_HARD m/frame^2
//! Every other kind warns. A size that cannot be read blocks: unseen is not clean. Thresholds from the 2026-11-07
//! physics bench: DEEP 5 cm, POP 0.25, REACH 3 cm, NEAR 5 cm, REST_SHARE .5.
use super::geometry::{capsules_for, leg_gap, sd_box, seg_dist, seg_points, sole_points};
use super::ground::ground_y;
use super::host::*;
use crate::math as jm;
use cc_doc::Value;

pub const DEEP: f64 = 0.05;
pub const POP_HARD: f64 = 0.25;
pub const REACH_GAP: f64 = 0.03;
pub const NEAR: f64 = 0.05;
/// A FLOAT run rests on something when this share of its frames has a body part within NEAR of a surface.
const REST_SHARE: f64 = 0.5;
const ALWAYS: [&str; 8] = ["GOAL", "KEY", "CONTACT", "LOAD", "TELEPORT", "FLIP", "GRAB", "CATCH"];
const DEPTH: [&str; 6] = ["COLLIDE", "BODY", "SELF", "FACE", "PERSON", "OBJECT"];
const TIPS: [&str; 5] = ["Thumb4", "Index4", "Middle4", "Ring4", "Pinky4"];
const HEAD_R: f64 = 0.09;
const TIP_R: f64 = 0.008;

/// HANDS /^(fingers|thumb|palm|hand|tips)(_[lr])?$/: finger-level parts.
fn hands(p: &str) -> bool {
	let base = p.strip_suffix("_l").or_else(|| p.strip_suffix("_r")).unwrap_or(p);
	["fingers", "thumb", "palm", "hand", "tips"].contains(&base) || ["fingers", "thumb", "palm", "hand", "tips"].contains(&p)
}
/// FLOOR_PARTS: parts under the floor a viewer sees: the trunk, the legs (a sole is the foot's) and the head.
fn floor_part(p: &str) -> bool {
	let sided = |base: &str| p == format!("{base}_l") || p == format!("{base}_r");
	matches!(p, "hips" | "torso_lo" | "torso_hi" | "neck" | "shoulder" | "head" | "Left sole" | "Right sole") || sided("shoulder") || sided("thigh") || sided("shin") || sided("foot")
}
/// MISS /^(arm|leg)_miss_([lr])$/: (limb, side).
fn miss(subject: &str) -> Option<(&'static str, &'static str)> {
	match subject {
		"arm_miss_l" => Some(("arm", "l")),
		"arm_miss_r" => Some(("arm", "r")),
		"leg_miss_l" => Some(("leg", "l")),
		"leg_miss_r" => Some(("leg", "r")),
		_ => None,
	}
}
/// LEGS: the SELF subjects of the legs and their segments.
fn legs(subject: &str) -> Option<(&'static str, &'static str)> {
	match subject {
		"thighs overlap" => Some(("UpLeg", "Leg")),
		"shins touch" => Some(("Leg", "Foot")),
		_ => None,
	}
}
/// /\banchor\b/.
fn says_anchor(text: &str) -> bool {
	let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
	text.match_indices("anchor").any(|(i, _)| !word(text[..i].chars().next_back()) && !word(text[i + 6..].chars().next()))
}

fn gstr<'a>(g: &'a Value, key: &str) -> &'a str {
	s(get(g, key)).unwrap_or("")
}

/// /accel ([\d.]+) cm\/f\^2/ on a POP subject: the number.
fn pop_accel(subject: &str) -> Option<f64> {
	for (i, _) in subject.match_indices("accel ") {
		let rest = &subject[i + 6..];
		let n = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').count();
		if n > 0 && rest[n..].starts_with(" cm/f^2") {
			return Some(rest[..n].parse::<f64>().unwrap_or(f64::NAN));
		}
	}
	None
}

/// The worst value of g, from the subject when the group carries none (a POP subject names its acceleration).
fn worst_of(g: &Value) -> Option<f64> {
	if let Some(w) = num(get(g, "worst")).filter(|w| w.is_finite()) {
		return Some(w);
	}
	if gstr(g, "kind") == "POP" {
		return pop_accel(gstr(g, "subject")).map(|v| v / 100.0);
	}
	None
}

/// What the take measured for a group (measureGroup): { rests } for FLOAT, { onSurface } for REACH, { depth } for
/// SELF's legs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
	pub rests: Option<bool>,
	pub on_surface: Option<bool>,
	pub depth: Option<f64>,
}

/// isBlocking(group, seen?) -> true when the group blocks the take; without a measure those that need one block.
pub fn is_blocking(g: &Value, seen: &Seen) -> bool {
	let kind = gstr(g, "kind");
	let subject = gstr(g, "subject");
	let worst = worst_of(g);
	if ALWAYS.contains(&kind) {
		return true;
	}
	match kind {
		"POP" => return worst.is_none_or(|w| w > POP_HARD),
		"FLOAT" => return seen.rests != Some(true),
		"REACH" => {
			if miss(subject).is_none() {
				return false;
			}
			if worst.is_some_and(|w| w <= REACH_GAP) {
				return false;
			}
			return says_anchor(gstr(g, "cause")) || seen.on_surface != Some(false);
		}
		"GROUND" => {
			let part = subject.find(" below floor").filter(|i| *i > 0).map(|i| &subject[..i]).unwrap_or("");
			return floor_part(part) && worst.is_none_or(|w| w > DEEP);
		}
		_ => {}
	}
	if !DEPTH.contains(&kind) {
		return false;
	}
	if kind == "COLLIDE" {
		let part = subject.find(" x ").filter(|i| *i > 0 && !subject[..*i].contains(char::is_whitespace)).map(|i| &subject[..i]).unwrap_or("");
		if hands(part) {
			return false;
		}
	}
	let depth = if legs(subject).is_some() { seen.depth } else { worst };
	depth.is_none_or(|d| d > DEEP)
}

/// Body points and their skin radius for a surface test: the capsules, the head, the soles and the fingertips.
fn body_points(sk: &Skeleton, s: &Pose) -> Vec<(V3, f64)> {
	let p = &s.p;
	let mut pts = Vec::new();
	for (_, a, b, r) in capsules_for(sk) {
		for q in seg_points(p[sk.ix(&a)], p[sk.ix(&b)], 3) {
			pts.push((q, r));
		}
	}
	if let Some(top) = sk.i("HeadTop_End") {
		for q in seg_points(p[sk.ix("Head")], p[top], 3) {
			pts.push((q, HEAD_R));
		}
	}
	for side in ["Left", "Right"] {
		pts.extend(limb_points(sk, s, "arm", side));
		pts.extend(limb_points(sk, s, "leg", side));
	}
	pts
}

/// The end of a limb: a hand's wrist, knuckles and fingertips, or a foot's sole.
fn limb_points(sk: &Skeleton, s: &Pose, limb: &str, side: &str) -> Vec<(V3, f64)> {
	if limb == "leg" {
		let sp = sole_points(sk, s, side);
		return vec![(sp.heel, 0.0), (sp.ball, 0.0), (sp.tip, 0.0)];
	}
	let mut names = vec![format!("{side}Hand"), format!("{side}HandMiddle1")];
	names.extend(TIPS.iter().map(|t| format!("{side}Hand{t}")));
	names.iter().filter_map(|j| sk.i(j)).map(|j| (s.p[j], TIP_R)).collect()
}

/// How far (m) the nearest skin of these points is from the floor, a top under it or a scene body at frame index i.
fn gap_at(out: &dyn Out, i: usize, pts: &[(V3, f64)]) -> f64 {
	let boxes: Vec<ObjBox> = out.objects_at(i).into_iter().map(|(_, b)| b).filter(|b| b.half.is_some() && !b.ignore).collect();
	let mut gap = f64::INFINITY;
	for (p, r) in pts {
		gap = jm::min(gap, p[1] - ground_y(out, i, *p) - r);
		for b in &boxes {
			gap = jm::min(gap, sd_box(*p, b) - r);
		}
	}
	gap
}

/// At most n frame indexes spread over the list.
fn spread_list(list: &[usize], n: usize) -> Vec<usize> {
	if list.len() <= n {
		return list.to_vec();
	}
	(0..n).map(|k| list[jm::round((k * (list.len() - 1)) as f64 / (n - 1) as f64) as usize]).collect()
}

/// What the take shows for group g, or None when its kind needs nothing (group frames are absolute).
pub fn measure_group(out: Option<&dyn Out>, g: &Value) -> Option<Seen> {
	let out = out?;
	let n = out.frames().len();
	if n == 0 {
		return None;
	}
	let sk = out.sk();
	let f0 = out.f0() as f64;
	let at_ = |f: f64| jm::max(0.0, jm::min(n as f64 - 1.0, jm::round(f - f0))) as usize;
	let gn = |k: &str| num(get(g, k));
	let first = gn("first").unwrap_or(0.0);
	let range = || {
		let a = at_(first);
		let b = at_(gn("last").or(gn("first")).unwrap_or(0.0));
		let len = jm::max(1.0, b as f64 - a as f64 + 1.0) as usize;
		(0..len).map(|k| a + k).collect::<Vec<_>>()
	};
	let kind = gstr(g, "kind");
	let subject = gstr(g, "subject");
	if kind == "FLOAT" {
		// one group holds every float run of the take: each run must rest on something
		let mut air: Vec<usize> = Vec::new();
		for i in out.float_checks(get(out.spec(), "checks")) {
			if i.frame >= 0 && (i.frame as usize) < n && !air.contains(&(i.frame as usize)) {
				air.push(i.frame as usize);
			}
		}
		air.sort();
		let mut runs: Vec<Vec<usize>> = Vec::new();
		for i in if air.is_empty() { range() } else { air } {
			match runs.last_mut() {
				Some(last) if last.last().is_some_and(|l| i == l + 1) => last.push(i),
				_ => runs.push(vec![i]),
			}
		}
		let rests = runs.iter().all(|run| {
			let frames = spread_list(run, 24);
			frames.iter().filter(|i| gap_at(out, **i, &body_points(sk, &out.frames()[**i].s)) <= NEAR).count() as f64 >= REST_SHARE * frames.len() as f64
		});
		return Some(Seen { rests: Some(rests), ..Default::default() });
	}
	if kind == "REACH" {
		if let Some((limb, k)) = miss(subject) {
			let i = at_(gn("worstFrame").or(gn("first")).unwrap_or(0.0));
			let side = if k == "l" { "Left" } else { "Right" };
			let on = gap_at(out, i, &limb_points(sk, &out.frames()[i].s, limb, side)) <= worst_of(g).unwrap_or(0.0) + NEAR;
			return Some(Seen { on_surface: Some(on), ..Default::default() });
		}
	}
	if kind == "SELF" {
		if let Some((a, b)) = legs(subject) {
			let touch = gn("limit").filter(|l| l.is_finite()).unwrap_or_else(|| leg_gap(sk, subject));
			let depths: Vec<f64> = spread_list(&range(), 48)
				.iter()
				.map(|i| {
					let p = &out.frames()[*i].s.p;
					touch - seg_dist(p[sk.ix(&format!("Left{a}"))], p[sk.ix(&format!("Left{b}"))], p[sk.ix(&format!("Right{a}"))], p[sk.ix(&format!("Right{b}"))])
				})
				.collect();
			return Some(Seen { depth: Some(jm::max_of(&depths)), ..Default::default() });
		}
	}
	None
}

fn measured(g: &Value) -> bool {
	let (kind, subject) = (gstr(g, "kind"), gstr(g, "subject"));
	kind == "FLOAT" || (kind == "REACH" && miss(subject).is_some() && !says_anchor(gstr(g, "cause"))) || (kind == "SELF" && legs(subject).is_some())
}

/// markBlocking(groups, out?) -> flagged copies { ...group, blocking }, the blocking ones first (each part keeps its
/// rank). take: what makes the compile's frames, called once, only when a group needs the take; None: no take.
pub fn mark_blocking<'a>(groups: &[Value], take: Option<&mut dyn FnMut() -> Option<&'a dyn Out>>) -> Vec<Value> {
	let mut made: Option<Option<&'a dyn Out>> = None;
	let mut take = take;
	let flagged: Vec<Value> = groups
		.iter()
		.map(|g| {
			let seen = match take.as_mut() {
				Some(make) if measured(g) => {
					let frames = *made.get_or_insert_with(|| (*make)());
					measure_group(frames, g).unwrap_or_default()
				}
				_ => Seen::default(),
			};
			let mut f = g.clone();
			f.set("blocking", Value::Bool(is_blocking(g, &seen)));
			f
		})
		.collect();
	let flag = |g: &Value| matches!(get(g, "blocking"), Value::Bool(true));
	flagged.iter().filter(|g| flag(g)).chain(flagged.iter().filter(|g| !flag(g))).cloned().collect()
}

/// The blocking groups: by their flag (markBlocking), else as isBlocking reads them without a take.
pub fn blocking_of(groups: &[Value]) -> Vec<Value> {
	groups
		.iter()
		.filter(|g| match get(g, "blocking") {
			Value::Bool(b) => *b,
			_ => is_blocking(g, &Seen::default()),
		})
		.cloned()
		.collect()
}

/// Blocking problems in a QA result: 0 for a clean one; a failed one without groups counts its problems (never clean).
pub fn blocking_count(qa: &Value) -> usize {
	if truthy(get(qa, "ok")) {
		return 0;
	}
	let groups = arr(get(qa, "groups"));
	if !groups.is_empty() {
		return blocking_of(groups).len();
	}
	let n = [get(qa, "problems"), get(qa, "total")].into_iter().find(|v| !v.is_null()).and_then(num).unwrap_or(1.0);
	jm::max(1.0, n) as usize
}

/// "1 blocking, 2 warnings" for a flagged QA result.
pub fn blocking_say(qa: &Value) -> String {
	let b = blocking_count(qa);
	let w = arr(get(qa, "groups")).len().saturating_sub(b);
	format!("{b} blocking, {w} warning{}", if w == 1 { "" } else { "s" })
}

fn bytes(v: &Value) -> usize {
	v.to_json().len()
}

/// `l.replace(/ qa \d+ problems \(/, ` qa ${say} (`)`.
fn replace_head(l: &str, say: &str) -> String {
	for (i, _) in l.match_indices(" qa ") {
		let rest = &l[i + 4..];
		let n = rest.chars().take_while(|c| c.is_ascii_digit()).count();
		if n > 0 && rest[n..].starts_with(" problems (") {
			return format!("{} qa {say} ({}", &l[..i], &rest[n + 11..]);
		}
	}
	l.to_string()
}

/// fitOutput (report.js) for an answer whose qa is flagged: a group cut to a one-liner keeps its blocking flag, the
/// brief's head says "<b> blocking, <w> warnings" where it said "<n> problems", and a warning's group line ends
/// "(warning)". While the flags push the answer past the budget it is fitted again with the room they took.
/// fit_output: report.js fitOutput(answer, budget).
pub fn fit_flagged(fit_output: &dyn Fn(&Value, f64) -> Value, answer: &Value, budget: usize) -> Value {
	let qa = get(answer, "qa");
	let groups = arr(get(qa, "groups"));
	let lines: Vec<&Value> = groups.iter().filter(|g| gstr(g, "kind") != "GOAL").collect();
	let say = blocking_say(qa);
	let flag_of = |g: &Value, i: usize| -> Value {
		let same = groups.get(i).is_some_and(|o| get(o, "kind") == get(g, "kind"));
		if matches!(get(g, "blocking"), Value::Bool(_)) || !same {
			return g.clone();
		}
		let mut v = Value::obj(vec![("kind", get(g, "kind").clone()), ("blocking", Value::Bool(truthy(get(&groups[i], "blocking"))))]);
		for (k, x) in entries(g) {
			v.set(k, x.clone());
		}
		v
	};
	let mark = |o: &Value| -> Value {
		let brief = get(o, "brief");
		let at_ = if s(at(brief, 1)).is_some_and(|l| l.starts_with("goals ")) { 2 } else { 1 };
		let mut res = o.clone();
		if let Some(b) = brief.as_arr() {
			let nb: Vec<Value> = b
				.iter()
				.enumerate()
				.map(|(k, l)| {
					let text = s(l).unwrap_or("");
					if k == 0 {
						Value::str(replace_head(text, &say))
					} else if k >= at_ && lines.get(k - at_).is_some_and(|g| matches!(get(g, "blocking"), Value::Bool(false))) {
						Value::str(format!("{text} (warning)"))
					} else {
						l.clone()
					}
				})
				.collect();
			res.set("brief", Value::Arr(nb));
		}
		if let Some(gs) = get(get(o, "qa"), "groups").as_arr() {
			let mut q = get(o, "qa").clone();
			q.set("groups", Value::Arr(gs.iter().enumerate().map(|(i, g)| flag_of(g, i)).collect()));
			res.set("qa", q);
		}
		res
	};
	let mut room = budget as f64;
	let mut plain = fit_output(answer, room);
	let mut out = mark(&plain);
	let mut k = 0;
	while k < 4 && bytes(&out) > budget {
		room -= bytes(&out) as f64 - jm::min(budget as f64, bytes(&plain) as f64);
		plain = fit_output(answer, room);
		out = mark(&plain);
		k += 1;
	}
	// a head fitOutput cannot fit: one-liners go from the end, warnings first
	while bytes(&out) > budget {
		let gs = arr(get(get(&out, "qa"), "groups"));
		if gs.is_empty() || gs.last().is_some_and(|g| g.get("worst").is_some()) {
			break;
		}
		let mut q = get(&out, "qa").clone();
		q.set("groups", Value::Arr(gs[..gs.len() - 1].to_vec()));
		out.set("qa", q);
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	fn g(text: &str) -> Value {
		cc_doc::json::parse(text).unwrap()
	}
	#[test]
	fn blocking_rules() {
		let none = Seen::default();
		assert!(is_blocking(&g(r#"{"kind":"GOAL"}"#), &none));
		assert!(!is_blocking(&g(r#"{"kind":"POP","subject":"LeftHand accel 12.5 cm/f^2"}"#), &none));
		assert!(is_blocking(&g(r#"{"kind":"POP","subject":"LeftHand accel 30 cm/f^2"}"#), &none));
		assert!(is_blocking(&g(r#"{"kind":"POP","subject":"x"}"#), &none));
		assert!(is_blocking(&g(r#"{"kind":"FLOAT"}"#), &none));
		assert!(!is_blocking(&g(r#"{"kind":"FLOAT"}"#), &Seen { rests: Some(true), ..Default::default() }));
		assert!(!is_blocking(&g(r#"{"kind":"REACH","subject":"arm_miss_l","worst":0.02}"#), &none));
		assert!(is_blocking(&g(r#"{"kind":"REACH","subject":"arm_miss_l","worst":0.2}"#), &none));
		assert!(!is_blocking(&g(r#"{"kind":"REACH","subject":"arm_miss_l","worst":0.2}"#), &Seen { on_surface: Some(false), ..Default::default() }));
		assert!(is_blocking(&g(r#"{"kind":"REACH","subject":"arm_miss_l","worst":0.2,"cause":"anchor cup via keys"}"#), &Seen { on_surface: Some(false), ..Default::default() }));
		assert!(!is_blocking(&g(r#"{"kind":"REACH","subject":"anchors","worst":0.2}"#), &none));
		assert!(is_blocking(&g(r#"{"kind":"GROUND","subject":"thigh_l below floor","worst":0.06}"#), &none));
		assert!(!is_blocking(&g(r#"{"kind":"GROUND","subject":"hand_l below floor","worst":0.06}"#), &none));
		assert!(!is_blocking(&g(r#"{"kind":"COLLIDE","subject":"fingers_l x table","worst":0.2}"#), &none));
		assert!(is_blocking(&g(r#"{"kind":"COLLIDE","subject":"shin_l x table","worst":0.2}"#), &none));
		assert!(is_blocking(&g(r#"{"kind":"SELF","subject":"shins touch","worst":0.01}"#), &none));
		assert!(!is_blocking(&g(r#"{"kind":"SELF","subject":"shins touch"}"#), &Seen { depth: Some(0.01), ..Default::default() }));
		assert!(!is_blocking(&g(r#"{"kind":"SLIDE"}"#), &none));
		assert!(!says_anchor("anchors"));
		assert!(says_anchor("via anchor cup"));
	}
	#[test]
	fn counts_and_words() {
		let qa = g(r#"{"ok":false,"groups":[{"kind":"GOAL","blocking":true},{"kind":"SLIDE"},{"kind":"FLIP"}]}"#);
		assert_eq!(blocking_count(&qa), 2);
		assert_eq!(blocking_say(&qa), "2 blocking, 1 warning");
		assert_eq!(blocking_count(&g(r#"{"ok":true}"#)), 0);
		assert_eq!(blocking_count(&g(r#"{"ok":false,"problems":3}"#)), 3);
		assert_eq!(blocking_count(&g(r#"{"ok":false}"#)), 1);
		let marked = mark_blocking(&[g(r#"{"kind":"SLIDE"}"#), g(r#"{"kind":"GOAL"}"#)], None);
		assert_eq!(marked[0].to_json(), r#"{"kind":"GOAL","blocking":true}"#);
		assert_eq!(marked[1].to_json(), r#"{"kind":"SLIDE","blocking":false}"#);
		assert_eq!(replace_head("walk: qa 3 problems (SLIDE x2)", "1 blocking, 2 warnings"), "walk: qa 1 blocking, 2 warnings (SLIDE x2)");
		assert_eq!(pop_accel("Hand accel 1.5 cm/f^2"), Some(1.5));
	}
}
