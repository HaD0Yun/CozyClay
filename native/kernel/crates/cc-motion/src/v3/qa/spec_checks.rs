//! qa/spec-checks.js. Task checks the agent declares in spec.checks (balance is style: style.js).
//!   contacts:  [{ name, point, target, tol, when }]       point on target (e.g. filter on lips)
//!   orient:    [{ name, from, to, along, minCos, when }]  direction from->to against "face" | "up" | [x,y,z]
//!   below:     [{ name, joint, ref, min, when }]          joint at least `min` m below ref (no chicken wing)
//!   clearance: [{ name, part, object, min, frames }]      body part keeps `min` m from an object
//!   appear:    [{ name, channel, joint, anchor, tol }]    a visibility switch happens with joint at anchor
//!   supports:  [{ object, part, tol }]                     frames where `part` rests on `object` skip balance (style.js)
//! point/from/to: "joint:Name" | "prop:name.point" | "anchor:name"; when: weight channel (> 0.99) or [f0, f1].
//! f below indexes out.frames (frame out.f0 + f when the compile was windowed).
use super::seam_b::{cm, entries, fx, fxn, items, ix, js_str, nn, truthy, Issue, JsVal, Out, V3};
use crate::math as jm;

/// ref.split(/:(.*)/s): the kind before the first ":" and the rest (None without one).
pub fn split_ref(r: &str) -> (&str, Option<&str>) {
	match r.split_once(':') {
		Some((k, rest)) => (k, Some(rest)),
		None => (r, None),
	}
}

/// A check point at frame index f: joint:Name, prop:name.point, anchor:name. The JS throws
/// MOTION_SPEC_INVALID on any other kind; here that is a panic with the same words.
pub fn point_of(out: &dyn Out, f: i64, r: &str) -> Option<V3> {
	let fr = &out.frames()[f as usize];
	let (kind, rest) = split_ref(r);
	match kind {
		"joint" => out.sk().index(rest.unwrap_or("undefined")).and_then(|i| fr.s.p.get(i).copied()),
		"prop" => {
			let rest = rest.unwrap_or("undefined");
			let mut parts = rest.split('.');
			let p = parts.next().unwrap_or("");
			let pt = parts.next().unwrap_or("undefined");
			fr.diag.get("props").get(p).get(pt).v3()
		}
		"anchor" => out.resolve_anchor(rest.unwrap_or("undefined"), &fr.s, &fr.diag, &fr.c),
		_ => panic!("MOTION_SPEC_INVALID: check point \"{}\"", r),
	}
}

/// The carry on the grasp path (seat.js) the hand of prop point `ref` holds at absolute frame f, or None (#816).
fn seated_in(out: &dyn Out, r: &str, f: i64) -> Option<String> {
	// /^prop:([^.]+)\./
	let prop = r.strip_prefix("prop:").and_then(|rest| rest.split_once('.')).map(|(p, _)| p).filter(|p| !p.is_empty() && !p.contains('.'));
	let spec = out.spec();
	let k = spec.get("props").get(prop.unwrap_or("undefined")).get("hand");
	if !truthy(k) {
		return None;
	}
	let k = js_str(k);
	entries(spec.get("objects")).into_iter().map(|(id, _)| id).find(|id| out.seats_in_hand(spec.get("objects").get(id), id) && out.hand_of(id, f).as_deref() == Some(k.as_str()))
}

/// The part a contact target "anchor:<name>" holds by when that anchor takes a grasp (its socket's owner, else its
/// object), else None.
fn grasp_part(out: &dyn Out, r: &str) -> Option<String> {
	let (kind, name) = split_ref(r);
	let name = name.unwrap_or("undefined");
	let a = if kind == "anchor" { out.spec().get("anchors").get(name).clone() } else { JsVal::Null };
	if a.get("kind").str() != Some("object") || !truthy(a.get("grasp")) {
		return None;
	}
	out.socket_owner(name).or_else(|| (!a.get("object").is_nullish()).then(|| js_str(a.get("object"))))
}

/// A check's `when` (a weight channel above 0.99, or [f0, f1] in absolute frames) at frame index f.
pub fn active(out: &dyn Out, f: i64, when: &JsVal) -> bool {
	let f0 = out.f0() as f64;
	match when {
		JsVal::Arr(w) => {
			let at = |i: usize| w.get(i).map(|x| nn(x, f64::NAN)).unwrap_or(f64::NAN);
			f as f64 + f0 >= at(0) && f as f64 + f0 <= at(1)
		}
		w if truthy(w) => nn(out.frames()[f as usize].c.get(&js_str(w)), 0.0) > 0.99,
		_ => true,
	}
}

fn along_dir(out: &dyn Out, f: i64, along: &JsVal) -> V3 {
	match along.str() {
		Some("up") => [0.0, 1.0, 0.0],
		Some("face") => {
			let sk = out.sk();
			out.carried(sk, &out.frames()[f as usize].s, ix(sk, "Head"), [0.0, 0.0, 1.0])
		}
		_ => cm::norm(along.v3().unwrap_or([f64::NAN; 3])),
	}
}

/// How far a checks.contacts entry k's point is from its target at frame f (indexes out.frames), m; None when a point
/// is unknown there.
pub fn contact_gap(out: &dyn Out, f: i64, k: &JsVal) -> Option<f64> {
	let point = js_str(k.get("point"));
	let target = js_str(k.get("target"));
	let a = point_of(out, f, &point)?;
	let b = point_of(out, f, &target)?;
	// on a grasp's anchor the fingers close on the held part wherever the grasp turned them round it: they are on it
	// when they are on its surface (as goals' near on an object), not on one point of it (session 7f15b4ae: 0.4 cm
	// on the cup, read as 5.3 cm from the anchor)
	// and a hand that holds a thing resting in its palm (seat.js) has its fingers on that thing's surface
	let held = grasp_part(out, &target).or_else(|| seated_in(out, &point, f + out.f0()));
	Some(match held {
		Some(h) => out.ref_distance(f, &point, &format!("object:{}", h)).unwrap_or_else(|| cm::len(cm::sub(a, b))),
		None => cm::len(cm::sub(a, b)),
	})
}

pub fn spec_checks(out: &dyn Out, checks: &JsVal) -> Vec<Issue> {
	let mut issues = Vec::new();
	let n = out.frames().len() as i64;
	let sk = out.sk();
	let mut push = |kind: &str, msg: String, f: i64, value: f64, limit: f64| issues.push(Issue::new(kind, msg, f, fxn(value, 4), limit));
	for f in 0..n {
		for k in items(checks.get("contacts")) {
			if !active(out, f, k.get("when")) {
				continue;
			}
			if let Some(e) = contact_gap(out, f, k) {
				let tol = nn(k.get("tol"), 0.01);
				if e > tol {
					push("CONTACT", format!("{}: {} cm apart", js_str(k.get("name")), fx(e * 100.0, 1)), f, e, tol);
				}
			}
		}
		for k in items(checks.get("orient")) {
			if !active(out, f, k.get("when")) {
				continue;
			}
			let (Some(a), Some(b)) = (point_of(out, f, &js_str(k.get("from"))), point_of(out, f, &js_str(k.get("to")))) else { continue };
			let cosv = cm::dot(cm::norm(cm::sub(b, a)), along_dir(out, f, k.get("along")));
			let min_cos = nn(k.get("minCos"), 0.64);
			if cosv < min_cos {
				push("ORIENT", format!("{}: cos {}", js_str(k.get("name")), fx(cosv, 2)), f, cosv, min_cos);
			}
		}
		for k in items(checks.get("below")) {
			if !active(out, f, k.get("when")) {
				continue;
			}
			let p = &out.frames()[f as usize].s.p;
			let (joint, rf) = (js_str(k.get("joint")), js_str(k.get("ref")));
			let drop = p[ix(sk, &rf)][1] - p[ix(sk, &joint)][1];
			let min = nn(k.get("min"), 0.08);
			if drop < min {
				push("BELOW", format!("{}: {} only {} cm below {}", js_str(k.get("name")), joint, fx(drop * 100.0, 1), rf), f, drop, min);
			}
		}
		for k in items(checks.get("clearance")) {
			if !active(out, f, k.get("frames")) {
				continue;
			}
			let all = out.objects_at(f);
			let bx = all.get(&js_str(k.get("object")));
			let caps = out.capsules_for(sk);
			let part = js_str(k.get("part"));
			let Some(cap) = caps.iter().find(|c| c.part == part) else { continue };
			if !truthy(bx) {
				continue;
			}
			let p = &out.frames()[f as usize].s.p;
			let d = jm::min_of(&out.seg_points(p[ix(sk, &cap.a)], p[ix(sk, &cap.b)]).into_iter().map(|q| out.sd_box(q, bx)).collect::<Vec<_>>()) - cap.r;
			let min = nn(k.get("min"), f64::NAN);
			if d < min {
				push("CLEARANCE", format!("{}: {} cm", js_str(k.get("name")), fx(d * 100.0, 1)), f, d, min);
			}
		}
	}
	for k in items(checks.get("appear")) {
		let ch = js_str(k.get("channel"));
		for f in 1..n {
			let fr = out.frames();
			let was = nn(fr[(f - 1) as usize].c.get(&ch), 0.0) > 0.5;
			let is = nn(fr[f as usize].c.get(&ch), 0.0) > 0.5;
			if was == is {
				continue;
			}
			let (joint, anchor) = (js_str(k.get("joint")), js_str(k.get("anchor")));
			let a = point_of(out, f, &format!("joint:{}", joint)).expect("APPEAR: the joint");
			let b = point_of(out, f, &format!("anchor:{}", anchor)).expect("APPEAR: the anchor");
			let e = cm::len(cm::sub(a, b));
			let tol = nn(k.get("tol"), 0.035);
			if e > tol {
				push("APPEAR", format!("{}: switches with the hand {} cm from {}", js_str(k.get("name")), fx(e * 100.0, 1), anchor), f, e, tol);
			}
		}
	}
	issues
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn refs() {
		assert_eq!(split_ref("joint:Head"), ("joint", Some("Head")));
		assert_eq!(split_ref("anchor:a:b"), ("anchor", Some("a:b")));
		assert_eq!(split_ref("Head"), ("Head", None));
	}
}
