//! qa/hints-object.js. Hints for object issues (C3, C6, 7.1). A hint function takes the explain context X
//! (qa/explain.js) and the group g and returns { cause, hint, fix? } (fix: see qa/patch.js).
//!   GRAB     looks within +-24 frames for the frame nearest the grab where the hand is within the limit and proposes
//!            fix { path: "/objects/<id>/grab", value: f }; failing that it moves the hand to the object (moveHint)
//!            with a fix on what drives the hand
//!   COLLIDE  for a carried object ("<part> x <id>", "<id> x <other>") moves the holding hand, so the object comes out;
//!            the other hand's arm in it while that hand is on an object anchor on it moves the anchor's local point
//!            out instead; any other COLLIDE is the body hint (hints-contact.js)
//!   REACH    for a keyed object ("<id>: 6.2 cm off its keys", key-checks.js); else the arm and leg hint
//!            (hints-motion.js)
use super::hints_motion;
use super::key_checks::key_hint;
use super::object_checks::{box_overlap, grab_gap};
use super::seam_b::{cm, fx, items, ix, js_str, mat, num, truthy, v3_of, Explain, Fix, Group, Hint, JsVal, V3};

const MARGIN: f64 = 0.003;
const SEARCH: i64 = 24;

/// A fix that moves hand k by delta at f, on whatever drives it there (hand channel, fit or world anchor).
fn hand_fix(x: &dyn Explain, k: &str, f: i64, delta: V3) -> Option<Fix> {
	let d = x.hand(k, f);
	if d.ch == format!("hand_{}", k) {
		return Some(Fix::delta(&d.ch, f as f64, delta));
	}
	if let Some(fit) = d.fit {
		let path = format!("/fits/{}/offset", fit);
		return Some(if truthy(x.spec().get("fits").get(&fit.to_string()).get("offset")) { Fix::path_delta(path, delta) } else { Fix::path_value(path, JsVal::from_v3(delta)) });
	}
	match &d.anchor {
		Some(a) if x.spec().get("anchors").get(a).get("kind").str() == Some("world") => Some(Fix::path_delta(format!("/anchors/{}/p", a), delta)),
		_ => None,
	}
}

fn move_hand(x: &dyn Explain, k: &str, f: i64, delta: V3, why: &str) -> Hint {
	let r = x.out().move_hint(x, &format!("hand_{}", k), f, delta, why);
	match hand_fix(x, k, f, delta) {
		Some(fix) => Hint { fix: Some(fix), ..r },
		None => r,
	}
}

/// True when hand k is on an object anchor (weight > 0.5) on record `id` or a body or group under it at f.
fn anchored_on(x: &dyn Explain, k: &str, f: i64, id: &str) -> bool {
	let a = x.spec().get("anchors").get(x.hand(k, f).anchor.as_deref().unwrap_or("undefined"));
	let out = x.out();
	let scene = out.scene();
	if a.get("kind").str() != Some("object") {
		return false;
	}
	let ob = js_str(a.get("object"));
	let has = |ids: &JsVal| items(ids).iter().any(|v| v.str() == Some(id));
	has(scene.get("objects").get(&ob).get("ancestors")) || has(out.groups_of(scene).get(&ob).get("ancestors")) || ob == id
}

/// Closest point of a box (base pivot) to p.
fn closest(b: &JsVal, p: V3) -> V3 {
	let r = mat(b.get("R")).unwrap_or([[f64::NAN; 3]; 3]);
	let (pos, half) = (v3_of(b.get("pos")), v3_of(b.get("half")));
	let q = cm::apply(cm::T(r), cm::sub(p, pos));
	let c = [0.0, half[1], 0.0];
	cm::add(pos, cm::apply(r, [0, 1, 2].map(|i| cm::clamp(q[i], c[i] - half[i], c[i] + half[i]))))
}

pub fn reach(x: &dyn Explain, g: &Group) -> Option<Hint> {
	key_hint(x, g).or_else(|| hints_motion::reach(x, g))
}

pub fn grab(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let id = g.subject.split(':').next().unwrap_or("").to_string();
	let grab = g.worst_frame;
	let out = x.out();
	let o = x.spec().get("objects").get(&id).clone();
	let cause = format!("objects.{}.grab", id);
	if !out.is_carried(&o) {
		return Some(Hint { cause, hint: format!("{}: move the hand to it by f{}, or set objects.{}.grab to the frame the hand arrives", id, grab, id), fix: None });
	}
	let mut best: Option<(i64, f64)> = None;
	for f in grab - SEARCH..=grab + SEARCH {
		if let Some(gap) = grab_gap(out, &id, f) {
			if gap <= g.limit && best.is_none_or(|b| (f - grab).abs() < (b.0 - grab).abs()) {
				best = Some((f, gap));
			}
		}
	}
	if let Some((bf, bg)) = best {
		return Some(Hint {
			cause,
			hint: format!("{}: set objects.{}.grab to {} (the hand is {} cm from it there, {} cm at f{})", id, id, bf, fx(bg * 100.0, 1), fx(g.worst * 100.0, 1), grab),
			fix: Some(Fix::path_value(format!("/objects/{}/grab", id), num(bf as f64))),
		});
	}
	let scene = out.scene();
	let p = out.prop_origin(&x.fr(grab).s, &o);
	let targets: Vec<V3> = out.parts_of(scene, &id).iter().map(|part| closest(scene.get("objects").get(part), p)).collect();
	let target = targets.iter().skip(1).fold(*targets.first().expect("Reduce of empty array with no initial value"), |a, b| if cm::len(cm::sub(*b, p)) < cm::len(cm::sub(a, p)) { *b } else { a });
	let gap = cm::len(cm::sub(target, p));
	let delta = cm::scale(cm::sub(target, p), if gap > 1e-9 { (gap - g.limit / 2.0) / gap } else { 0.0 });
	let hand = js_str(out.spec().get("props").get(&js_str(o.get("prop"))).get("hand"));
	let r = move_hand(x, &hand, grab, delta, &format!(" (to {} at grab)", id));
	Some(Hint { hint: format!("{}; or set objects.{}.grab to the frame the hand arrives", r.hint, id), ..r })
}

/// /^(\S+) x (.+)$/
fn pair(s: &str) -> Option<(&str, &str)> {
	let (a, b) = s.split_once(" x ")?;
	(!a.is_empty() && !a.chars().any(char::is_whitespace) && !b.is_empty()).then_some((a, b))
}

/// COLLIDE for a carried object, else the body hint.
pub fn collide(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let out = x.out();
	let spec = x.spec();
	let objects = spec.get("objects");
	let (a, b) = match pair(&g.subject) {
		Some((a, b)) => (a.to_string(), b.to_string()),
		None => ("undefined".into(), "undefined".into()),
	};
	let id = if out.is_carried(objects.get(&b)) { Some(b.clone()) } else if out.is_carried(objects.get(&a)) { Some(a.clone()) } else { None };
	let Some(id) = id else { return out.contact_collide(x, g) };
	let o = objects.get(&id);
	let k = js_str(spec.get("props").get(&js_str(o.get("prop"))).get("hand"));
	let (grab, release) = out.span_of(o);
	let need = g.worst - g.limit + MARGIN;
	let f = g.worst_frame;
	let held = f as f64 >= grab && f as f64 <= release;
	let at = (f as f64).min(release);
	let boxes = out.object_boxes_at(&id, f).unwrap_or_default();
	if id == b {
		let caps = out.capsules_for(x.sk());
		let Some(cap) = caps.iter().find(|c| c.part == a) else { return None };
		if boxes.is_empty() {
			return None;
		}
		let s = &x.fr(f).s;
		let pts = out.seg_points(s.p[ix(x.sk(), &cap.a)], s.p[ix(x.sk(), &cap.b)]);
		let mut pairs = boxes.iter().flat_map(|bx| pts.iter().map(move |q| (bx, *q)));
		let first = pairs.next().expect("a box and a point");
		let (bx, p) = pairs.fold(first, |m, c| if out.sd_box(c.1, c.0) < out.sd_box(m.1, m.0) { c } else { m });
		let n = out.box_normal(p, bx);
		// /^(hand|farm|uarm)_([lr])$/
		let j = ["hand_", "farm_", "uarm_"].iter().find_map(|pre| a.strip_prefix(pre)).filter(|s| *s == "l" || *s == "r");
		// the other hand on an object anchor on what hand k carries rides with it: moving the carry cannot part them, its point moves out
		if let Some(j) = j {
			if held && j != k && anchored_on(x, j, f, &id) {
				return Some(out.move_hint(x, &format!("hand_{}", j), f, cm::scale(n, need), &format!(" (out of {})", id)));
			}
		}
		return Some(if held { move_hand(x, &k, f, cm::scale(n, -need), &format!(" ({} off {})", id, a)) } else { out.move_hint(x, &a, f, cm::scale(n, need), &format!(" (out of {})", id)) });
	}
	let all = out.objects_at(x.rel(f));
	let ob = all.get(&b);
	if !truthy(ob) || boxes.is_empty() {
		return None;
	}
	// out on the side it came from: where it was the frame before the hit (or at grab)
	let was = out.object_boxes_at(&id, (grab.max((g.first - 1) as f64)) as i64).unwrap_or_else(|| boxes.clone());
	let obp = v3_of(ob.get("pos"));
	let hits: Vec<(f64, V3)> = boxes.iter().enumerate().map(|(i, bx)| box_overlap(bx, ob, Some(cm::sub(v3_of(was.get(i).expect("the box the frame before").get("pos")), obp)))).collect();
	let hit = hits.iter().skip(1).fold(hits[0], |m, h| if h.0 > m.0 { *h } else { m });
	let why = if held { format!(" ({} out of {})", id, b) } else { format!(" ({} is put down in {}; it stays where the hand lets go at f{})", id, b, super::seam_b::ns(release)) };
	Some(move_hand(x, &k, at as i64, cm::scale(hit.1, hit.0 - g.limit + MARGIN), &why))
}

/// objectHints: the hint functions by kind.
pub fn object_hints(kind: &str) -> Option<fn(&dyn Explain, &Group) -> Option<Hint>> {
	Some(match kind {
		"REACH" => reach,
		"GRAB" => grab,
		"COLLIDE" => collide,
		_ => return None,
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use super::super::seam_b::{from_mat, obj};
	#[test]
	fn pieces() {
		assert_eq!(pair("hand_r x cup"), Some(("hand_r", "cup")));
		assert_eq!(pair("cup x table top"), Some(("cup", "table top")));
		assert_eq!(pair("no pair"), None);
		let b = obj(vec![("pos", JsVal::from_v3([0.0, 0.0, 0.0])), ("R", from_mat([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])), ("half", JsVal::from_v3([0.5, 0.5, 0.5]))]);
		assert_eq!(closest(&b, [2.0, 3.0, 0.2]), [0.5, 1.0, 0.2]);
	}
}
