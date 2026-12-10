//! fix/self-hits.js. What the self repair (self_repair.rs) reads on a frame: an arm part (upper arm, forearm, hand) in
//! the character's own torso, hips, neck, head or thigh deeper than QA allows, on QA's own body and measures:
//!   BODY  body.js limbDepth on the fitted skin: the deepest skin the part is in, past the larger of L.skin and
//!         checks.allow
//!   FACE  a hand's probe points in the head ellipsoid (headDepth plus the probe radius), past L.headAllow
//! A part in its own neighbours never reads. A hand the take keeps on something on purpose is the take's to keep:
//!   body      a hand on an anchor on the body (kind body, bone, segment or landmark) or on a fit: its hand is not
//!             read, and its forearm and upper arm may only turn the elbow
//!   pinned    a hand on any other anchor, holding a keyed carry, or named by an active checks.contacts entry: only
//!             the elbow may turn
//!   fk        an arm with almost no IK weight (armw): the IK levers do not reach it
//! A wrist push spread onto a frame where the take holds the hand in part is scaled by what is left free (handHold held).

use cc_doc::Value;

use super::ext::{allowance, qa_limit, side_of, turn_weight, Host, V3};
use super::self_::{fit_weight, text};
use super::take::{fields, list, num_or, truthy, v3, Frame, Out};
use crate::math as jm;

pub use super::ext::SIDES;

/// TARGET: the parts the arm must stay out of.
fn target(r: &str) -> bool {
	matches!(r, "torso_lo" | "torso_hi" | "shoulder_l" | "shoulder_r" | "hips" | "neck" | "head" | "thigh_l" | "thigh_r")
}
/// OTHER[k]: the other arm's upper arm and forearm.
fn other(k: &str, r: &str) -> bool {
	let o = if k == "l" { "r" } else { "l" };
	r == format!("uarm_{o}") || r == format!("farm_{o}")
}
/// OTHER_ARM[k]: the other arm's parts (upper arm, forearm, hand), for a clasp.
fn other_arm(k: &str, r: &str) -> bool {
	let o = if k == "l" { "r" } else { "l" };
	other(k, r) || r == format!("hand_{o}")
}
/// Hands whose keyed targets are this near (m) on a frame and on the keys around it are keyed together (claspAt).
const CLASP: f64 = 0.12;
/// The anchors that put a hand on the body itself (compiler/anchors.js).
const ON_BODY: [&str; 4] = ["body", "bone", "segment", "landmark"];
/// An anchor weight, a fit or a carry at least this much is the take's contact.
const ON: f64 = 0.05;
/// An arm turned this little onto its IK (pose.js turnWeight of armw) has no IK lever.
const IK_MIN: f64 = 0.05;
/// FACE's hand probes: 5 points wrist to middle finger, this radius (m).
const FACE_R: f64 = 0.022;
/// A hand whose wrist or middle knuckle is this near (m) the skin is on it.
const ON_SKIN: f64 = 0.04;

/// limitOf(spec, part, into): QA's BODY limit (m) for arm part `part` in body part `into`.
fn limit_of(spec: &Value, part: &str, into: &str) -> f64 {
	let skin = spec.path(&["checks", "limits", "skin"]).filter(|v| !v.is_null()).and_then(|v| v.as_f64()).unwrap_or(qa_limit("skin"));
	jm::max(allowance(spec.get("checks").and_then(|c| c.get("allow")), part, into).unwrap_or(0.0), skin)
}

/// activeAt(k, f, c): whether checks.contacts entry k is on at absolute frame f with channels c.
fn active_at(k: &Value, f: i64, c: &Value) -> bool {
	match k.get("when") {
		Some(Value::Arr(w)) => {
			let at = |x: usize| w.get(x).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
			f as f64 >= at(0) && f as f64 <= at(1)
		}
		w if truthy(w) => num_or(c, &text(w), 0.0) > 0.5,
		_ => true,
	}
}

/// How the take holds a hand: on the body, pinned, on FK, or free (None).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
	Body,
	Pinned,
	Fk,
}

/// `hand_<k>\b` or `<Side>Hand` anywhere in x.
fn names_hand(x: &str, k: &str) -> bool {
	if x.contains(&format!("{}Hand", side_of(k))) {
		return true;
	}
	let pat = format!("hand_{k}");
	let mut from = 0;
	while let Some(at) = x[from..].find(&pat) {
		let end = from + at + pat.len();
		let next = x[end..].chars().next();
		if next.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_')) {
			return true;
		}
		from = from + at + 1;
	}
	false
}

/// handHold(spec, { c, diag }, f, k, clasp): how the take holds hand k on frame fr at absolute frame f: the hold and how
/// much of the hand's place is the take's (0..1; 1 on a clasp).
pub fn hand_hold(spec: &Value, fr: &Frame, f: i64, k: &str, clasp: bool) -> (Option<Hold>, f64) {
	let c = &fr.c;
	let fit = fit_weight(spec, c, k);
	let (mut anchored, mut anchors, mut body) = (0.0, 0usize, fit >= ON);
	for (ch, w) in fields(Some(c)) {
		let Some(rest) = ch.strip_prefix("w_") else { continue };
		if rest.len() < 3 {
			continue;
		}
		let (name, tail) = rest.split_at(rest.len() - 2);
		if tail != format!("_{k}") || name.is_empty() {
			continue;
		}
		let Some(w) = w.as_f64() else { continue };
		if !(w > 0.0) {
			continue;
		}
		anchored += w;
		anchors += 1;
		let kind = spec.path(&["anchors", name, "kind"]).and_then(|x| x.as_str());
		if w >= ON && kind.is_some_and(|kd| ON_BODY.contains(&kd)) {
			body = true;
		}
	}
	let props: Vec<String> = fields(spec.get("props")).iter().filter(|(_, p)| p.get("hand").and_then(|h| h.as_str()) == Some(k)).map(|(n, _)| n.clone()).collect();
	let named = |x: Option<&Value>| match x.and_then(|v| v.as_str()) {
		Some(x) => names_hand(x, k) || props.iter().any(|p| x.contains(&format!("prop:{p}")) || x.starts_with(&format!("{p}."))),
		None => false,
	};
	let contact = if list(spec.get("checks").and_then(|c| c.get("contacts"))).iter().any(|e| active_at(e, f, c) && (named(e.get("point")) || named(e.get("target")))) { 1.0 } else { 0.0 };
	// A blend travels between contacts, not on either one.
	let travel = anchors > 1 && fit < 1.0;
	let hold_w = fr.diag.get(&format!("hold_{k}")).and_then(|h| h.get("w")).filter(|v| !v.is_null()).and_then(|v| v.as_f64()).unwrap_or(0.0);
	let fixed = jm::max_of(&[hold_w, contact, if clasp { 1.0 } else { 0.0 }]);
	let held = jm::min(1.0, jm::max_of(&[fit, if travel { 0.0 } else { anchored }, fixed]));
	let hold = if body && !travel {
		Some(Hold::Body)
	} else if turn_weight(num_or(c, &format!("armw_{k}"), 0.0)) < IK_MIN {
		Some(Hold::Fk)
	} else if fixed >= ON || (!travel && held >= ON) {
		Some(Hold::Pinned)
	} else {
		None
	};
	(hold, held)
}

/// handOnBody(out, body, i, k, arm): whether hand k is on or in the character's own torso, hips, neck, head or thigh on
/// frame index i, or with `arm` its other arm's upper arm or forearm.
pub fn hand_on_body<H: Host>(host: &H, out: &Out<H::X>, body: &H::Body, i: usize, k: &str, arm: bool) -> bool {
	let sk = out.sk();
	let s_ = &out.frames[i].s;
	let b = sk.i(&format!("{}Hand", side_of(k)));
	let skip = host.body_skip(body, b);
	[b, host.axis_end(out, b)].iter().any(|&j| {
		let (bone, d) = host.body_distance(body, s_, s_.p[j], &skip);
		if !(bone >= 0 && d < ON_SKIN) {
			return false;
		}
		let r = host.region_of(out, bone as usize);
		target(&r) || (arm && other(k, &r))
	})
}

/// claspAt(out, i): whether frame index i is a clasp: both IK hands keyed together, their targets within CLASP of each
/// other on the frame and on the nearest keys either side that set a hand. Read once per bake (a retime's fresh bake
/// reads again).
pub fn clasp_at<X: Clone>(out: &Out<X>, i: usize) -> bool {
	if out.bake == 0 {
		// a take nobody numbered: read it now
		return clasps(out)[i];
	}
	let fresh = out.clasps.borrow().as_ref().is_some_and(|(b, _)| *b == out.bake);
	if !fresh {
		let at = clasps(out);
		*out.clasps.borrow_mut() = Some((out.bake, at));
	}
	out.clasps.borrow().as_ref().unwrap().1[i]
}

fn clasps<X: Clone>(out: &Out<X>) -> Vec<bool> {
	let nf = out.n();
	let near = |j: usize| {
		let Some(fr) = out.frames.get(j) else { return false };
		let c = &fr.c;
		match (c.get("hand_l").and_then(v3), c.get("hand_r").and_then(v3)) {
			(Some(a), Some(b)) => num_or(c, "armw_l", 0.0) >= 0.5 && num_or(c, "armw_r", 0.0) >= 0.5 && jm::hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2]) <= CLASP,
			_ => false,
		}
	};
	let mut keys: Vec<f64> = vec![];
	for x in &out.keys {
		if x.set.get("hand_l").is_some() || x.set.get("hand_r").is_some() {
			let v = x.f - out.f0 as f64;
			if !keys.contains(&v) {
				keys.push(v);
			}
		}
	}
	keys.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
	let idx = |v: f64| -> Option<usize> { if v.fract() == 0.0 && v >= 0.0 { Some(v as usize) } else { None } };
	(0..nf)
		.map(|j| {
			let a = keys.iter().rev().find(|x| **x <= j as f64).copied().unwrap_or(j as f64);
			let b = keys.iter().find(|x| **x >= j as f64).copied().unwrap_or(j as f64);
			near(j) && idx(jm::max(0.0, a)).is_some_and(near) && idx(jm::min(nf as f64 - 1.0, b)).is_some_and(near)
		})
		.collect()
}

/// faceHit(sk, spec, s, k): FACE's reading of hand k in the head: (depth, past, p) at its deepest probe.
fn face_hit<H: Host>(host: &H, out: &Out<H::X>, s_: &super::take::Solved, k: &str) -> Option<(f64, f64, V3)> {
	let sk = out.sk();
	let end = sk.at(&format!("{}HandMiddle3", side_of(k)))?;
	if !sk.head_radii {
		return None;
	}
	let mut best: Option<(f64, V3)> = None;
	for p in host.seg_points(s_.p[sk.i(&format!("{}Hand", side_of(k)))], s_.p[end], 5) {
		let depth = host.head_depth(out, s_, p) + FACE_R;
		if best.is_none_or(|b| depth > b.0) {
			best = Some((depth, p));
		}
	}
	let (depth, p) = best?;
	let allow = out.spec().path(&["checks", "limits", "headAllow"]).filter(|v| !v.is_null()).and_then(|v| v.as_f64()).unwrap_or(qa_limit("headAllow"));
	Some((depth, depth - allow, p))
}

/// armHit's reading: the deepest hit of an arm on a frame, or only the subjects QA reports there (past -Infinity).
#[derive(Clone, Debug, PartialEq)]
pub struct ArmHit {
	pub b: Option<usize>,
	pub part: Option<String>,
	pub into: Option<String>,
	pub depth: f64,
	pub past: f64,
	pub p: Option<V3>,
	pub hold: Option<Hold>,
	pub face: bool,
	pub seen: Vec<String>,
}

/// armHit(out, body, i, k, known): the deepest hit of side k's arm on frame index i, or None when no part of that arm is
/// in a target part. With `known`, a part QA would report under a subject not in it is read in any body part too.
pub fn arm_hit<H: Host>(host: &H, out: &Out<H::X>, body: &H::Body, i: usize, k: &str, known: Option<&Vec<String>>) -> Option<ArmHit> {
	let spec = out.spec();
	let fr = &out.frames[i];
	let clasp = clasp_at(out, i);
	let (hold, _) = hand_hold(spec, fr, out.f0 + i as i64, k, clasp);
	let sk = out.sk();
	let mut seen: Vec<String> = vec![];
	let mut best: Option<ArmHit> = None;
	for nm in ["Arm", "ForeArm", "Hand"] {
		let b = sk.i(&format!("{}{nm}", side_of(k)));
		let h = host.limb_depth(body, out, &fr.s, b);
		let part = host.region_of(out, b);
		let into = if h.into < 0 { None } else { Some(host.region_of(out, h.into as usize)) };
		let past = match &into {
			Some(into) => h.depth - limit_of(spec, &part, into),
			None => f64::NEG_INFINITY,
		};
		let face = if nm == "Hand" { face_hit(host, out, &fr.s, k) } else { None };
		let into_s = into.clone().unwrap_or_default();
		if past > 0.0 {
			seen.push(format!("BODY {part} into {}", into.as_deref().unwrap_or("null")));
		}
		if face.is_some_and(|f| f.1 > 0.0) {
			seen.push(format!("FACE {part} into head"));
		}
		if (hold == Some(Hold::Body) && nm == "Hand") || (clasp && other_arm(k, &into_s)) {
			continue;
		}
		let unknown = known.is_some_and(|kn| past > 0.0 && !kn.contains(&format!("BODY {part} into {}", into.as_deref().unwrap_or("null"))));
		if (target(&into_s) || other(k, &into_s) || unknown) && best.as_ref().is_none_or(|bb| past > bb.past) {
			best = Some(ArmHit { b: Some(b), part: Some(part.clone()), into: into.clone(), depth: h.depth, past, p: Some(h.p), hold, face: false, seen: vec![] });
		}
		if let Some((depth, fpast, p)) = face {
			if depth > 0.0 && best.as_ref().is_none_or(|bb| fpast > bb.past) {
				best = Some(ArmHit { b: Some(b), part: Some(part.clone()), into: Some("head".into()), depth, past: fpast, p: Some(p), hold, face: true, seen: vec![] });
			}
		}
	}
	match best {
		Some(mut b) => {
			b.seen = seen;
			Some(b)
		}
		None if !seen.is_empty() => Some(ArmHit { b: None, part: None, into: None, depth: 0.0, past: f64::NEG_INFINITY, p: None, hold, face: false, seen }),
		None => None,
	}
}

/// handsPast(out, i): how far (m) the two hands go into each other on frame index i past QA's SELF "hands overlap" limit.
pub fn hands_past<H: Host>(host: &H, out: &Out<H::X>, i: usize) -> f64 {
	let sk = out.sk();
	let spec = out.spec();
	let p = &out.frames[i].s.p;
	let r = host.capsules_for(out).into_iter().find(|c| c.0 == "hand_l").map(|c| c.3).unwrap_or(f64::NAN);
	let hands = spec.path(&["checks", "limits", "hands"]).filter(|v| !v.is_null()).and_then(|v| v.as_f64()).unwrap_or(qa_limit("hands"));
	let lim = jm::max(allowance(spec.get("checks").and_then(|c| c.get("allow")), "hand_l", "hand_r").unwrap_or(0.0), hands);
	2.0 * r - host.seg_dist(p[sk.i("LeftHand")], p[sk.i("LeftHandMiddle3")], p[sk.i("RightHand")], p[sk.i("RightHandMiddle3")]) - lim
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn names_hand_reads_the_bone_or_the_part() {
		assert!(names_hand("joint:RightHand", "r"));
		assert!(names_hand("hand_r", "r"));
		assert!(names_hand("hand_r.tip", "r"));
		assert!(!names_hand("hand_rest", "r"));
		assert!(!names_hand("joint:LeftHand", "r"));
	}
}
