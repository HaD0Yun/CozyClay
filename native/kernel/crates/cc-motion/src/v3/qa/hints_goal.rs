//! qa/hints-goal.js. Hints for GOAL groups (C8, C6). The hint moves whatever drives the goal's moving side at the worst
//! frame by the shortfall (+3 mm): a hand (a hand joint, a prop point, an object in hand), else a foot or the root,
//! through moveHint (hints-contact.js, read only). The fix is { channel: "hand_l", f, delta } when the hand target
//! drives that hand (qa/patch.js turns it into a patch), { path: "/anchors/<a>/p", delta } when a world anchor does, and
//! none for an FK arm. still moves the point back toward where it should stay; speed and a goal that waits on another
//! (after/before) get a hint without a fix. Two causes come first, because moving the hand target cannot cure them:
//!   - another anchor weight of that hand is above 0 at the frame (it ramps between two keys across the goal), so the
//!     hand goes part of the way to that anchor: key it 0 there;
//!   - the arm is at full reach (the wrist target is clamped or missed): move the body (bodyMove).
use super::seam_b::{baked_at, cm, entries, items, ix, js_str, m3s, nn, ns, num, truthy, vec, Explain, Fix, Group, Hint, JsVal, V3};
use crate::math as jm;

const MARGIN: f64 = 0.003;
const LEAK: f64 = 0.02;
const BODY_MAX: f64 = 0.2;

/// bodyMove's answer: { delta, hint, fix }.
pub struct BodyMove {
	pub delta: V3,
	pub hint: String,
	pub fix: Fix,
}

/// The body move that brings shoulder k `need` m nearer its hand at f (the arm points at its target when at full
/// reach), with fix { channel: "root", f, delta, hold: true } (qa/patch.js moves what places the body: a standIdle at,
/// a walkTo's steps or the agent's root keys). None when the arm points mostly up or down, where walking closer does
/// not help.
pub fn body_move(x: &dyn Explain, k: &str, f: i64, need: f64, why: &str) -> Option<BodyMove> {
	let side = if k == "l" { "Left" } else { "Right" };
	let sk = x.sk();
	let s = &x.fr(f).s;
	let v = cm::sub(s.p[ix(sk, &format!("{}Hand", side))], s.p[ix(sk, &format!("{}Arm", side))]);
	let flat = jm::hypot2(v[0], v[2]) / jm::max(cm::len(v), 1e-9);
	if flat < 0.5 {
		return None;
	}
	let delta = cm::scale(cm::norm([v[0], 0.0, v[2]]), jm::min(BODY_MAX, need / flat));
	Some(BodyMove {
		delta,
		hint: format!("body: move {} m toward the target at f{}, {} (arm {} is at full reach){}", vec(&delta), f, x.cause("root", f), k, why),
		fix: Fix { hold: true, ..Fix::delta("root", f as f64, delta) },
	})
}

/// Arm k cannot reach its wrist target at f (soft reach clamped it, or the IK missed; not a target inside the elbow's
/// fold, arm_fold).
pub fn at_reach(x: &dyn Explain, k: &str, f: i64) -> bool {
	let d = &x.fr(f).diag;
	nn(d.get(&format!("reach_over_{}", k)), 0.0) > 1e-3 || (nn(d.get(&format!("arm_miss_{}", k)), 0.0) > 2e-3 && !truthy(d.get(&format!("arm_fold_{}", k))))
}

/// /^w_.+_<k>$/
pub fn is_weight_of(ch: &str, k: &str) -> bool {
	ch.len() >= 5 && ch.starts_with("w_") && ch.ends_with(&format!("_{}", k)) && ch.len() - 2 - 2 >= 1
}

/// The largest other anchor weight of hand k above LEAK at f while `drive` leads it, or None.
fn leak_of(x: &dyn Explain, k: &str, f: i64, drive: &str) -> Option<(String, f64)> {
	let mut best: Option<(String, f64)> = None;
	for (ch, w) in entries(&x.fr(f).c) {
		let w = nn(&w, f64::NAN);
		if ch == drive || !is_weight_of(&ch, k) || !(w > LEAK) || best.as_ref().is_some_and(|b| w <= b.1) {
			continue;
		}
		best = Some((ch, w));
	}
	best
}

/// Leak hint: key the stray weight 0 at the goal's last frame when it rises from 0 there, else at f.
fn leak_hint(x: &dyn Explain, goal: &JsVal, part: &str, f: i64, why: &str) -> Option<Hint> {
	let k = &part[part.len() - 1..];
	let d = x.hand(k, f);
	let (lch, lw) = if d.anchor.is_some() { leak_of(x, k, f, &d.ch)? } else { return None };
	let end = match goal.get("at") {
		JsVal::Arr(a) => a.get(1).cloned().unwrap_or(JsVal::Undef),
		v => v.clone(),
	};
	let end_n = nn(&end, f64::NAN);
	let (prev, next) = x.bracket(&lch, f as f64);
	let rises = prev.as_ref().is_some_and(|p| nn(baked_at(x.out(), &lch, jm::round(p.f) as i64), 1.0).abs() <= LEAK);
	let next_in = next.as_ref().is_some_and(|n| n.f <= end_n);
	let at = if rises && end_n >= f as f64 && !next_in { js_str(&end) } else { f.to_string() };
	let at_f = if rises && end_n >= f as f64 && !next_in { end_n } else { f as f64 };
	let share = lw / jm::max(1.0, nn(x.fr(f).c.get(&d.ch), 1.0) + lw);
	let other = lch.strip_prefix("w_").unwrap_or(&lch);
	let other = other.strip_suffix("_l").or_else(|| other.strip_suffix("_r")).unwrap_or(other);
	Some(Hint {
		cause: x.cause(&lch, f),
		hint: format!("{} is {} at f{}, so anchor {} takes {}% of the hand target from {}: key {} 0 at f{}{}", lch, m3s(lw), f, other, ns(jm::round(share * 100.0)), d.label, lch, at, why),
		fix: Some(Fix::value(&lch, at_f, num(0.0))),
	})
}

/// The goal a GOAL group reports: the longest name its subject starts with.
fn goal_of(x: &dyn Explain, g: &Group) -> Option<(JsVal, String, usize)> {
	let out = x.out();
	let mut best: Option<(JsVal, String, usize)> = None;
	for (i, goal) in items(x.spec().get("goals")).iter().enumerate() {
		let name = out.goal_name(goal, i);
		if g.subject.starts_with(&format!("{}:", name)) && best.as_ref().is_none_or(|b| name.encode_utf16().count() > b.1.encode_utf16().count()) {
			best = Some((goal.clone(), name, i));
		}
	}
	best
}

/// The record that carries object `id` at frame f (the id itself or a group above it), or None.
fn carrier_of(x: &dyn Explain, id: &str, f: i64) -> Option<JsVal> {
	let out = x.out();
	let mut ids = vec![id.to_string()];
	ids.extend(items(out.scene().get("objects").get(id).get("ancestors")).iter().map(js_str));
	let objects = x.spec().get("objects");
	ids.iter().find(|k| out.in_hand_at(objects.get(k), f)).map(|k| objects.get(k).clone())
}

/// ref.replace(/\.(center|top|base|rim)$/, "")
pub fn bare_ref(r: &str) -> &str {
	for s in [".center", ".top", ".base", ".rim"] {
		if let Some(b) = r.strip_suffix(s) {
			return b;
		}
	}
	r
}

/// /^([a-z]+):(.+)$/s
fn kind_rest(r: &str) -> Option<(&str, &str)> {
	let (k, rest) = r.split_once(':')?;
	(!k.is_empty() && k.chars().all(|c| c.is_ascii_lowercase()) && !rest.is_empty()).then_some((k, rest))
}

/// The body part (moveHint name) that moves ref at frame f: hand_<k>, foot_<k>, root, or None for a still point.
fn part_of(x: &dyn Explain, r: &str, f: i64) -> Option<String> {
	let (kind, rest) = kind_rest(r).unwrap_or(("", ""));
	let spec = x.spec();
	match kind {
		"prop" => {
			let hand = spec.get("props").get(rest.split('.').next().unwrap_or("")).get("hand");
			truthy(hand).then(|| format!("hand_{}", js_str(hand)))
		}
		"object" => {
			let o = carrier_of(x, bare_ref(rest), f)?;
			let k = spec.get("props").get(&js_str(o.get("prop"))).get("hand");
			truthy(k).then(|| format!("hand_{}", js_str(k)))
		}
		"landmark" => Some("root".into()),
		"joint" | "bone" => {
			let bone = x.out().resolve_bone(x.sk(), rest).unwrap_or_default();
			let side = if bone.starts_with("Left") { Some("l") } else if bone.starts_with("Right") { Some("r") } else { None };
			let rest_of = bone.strip_prefix("Left").or_else(|| bone.strip_prefix("Right")).unwrap_or("");
			if let Some(s) = side {
				if rest_of.starts_with("Hand") || rest_of.starts_with("ForeArm") {
					return Some(format!("hand_{}", s));
				}
				if rest_of.starts_with("Foot") || rest_of.starts_with("Toe") || rest_of.starts_with("Leg") {
					return Some(format!("foot_{}", s));
				}
			}
			Some("root".into())
		}
		_ => None,
	}
}

/// fix for moving `part` by delta at f, when it applies to a channel or a world anchor.
fn fix_for(x: &dyn Explain, part: &str, f: i64, delta: V3) -> Option<Fix> {
	let k = &part[part.len() - 1..];
	if !part.starts_with("hand_") {
		return Some(Fix::delta(part, f as f64, delta));
	}
	let d = x.hand(k, f);
	if d.ch == format!("hand_{}", k) {
		return Some(Fix::delta(&d.ch, f as f64, delta));
	}
	match &d.anchor {
		Some(a) if x.spec().get("anchors").get(a).get("kind").str() == Some("world") => Some(Fix::path_delta(format!("/anchors/{}/p", a), delta)),
		_ => None,
	}
}

/// The side to move and its delta: (part, delta), hands first, then a body part, a to b (still: back toward its home,
/// from `from`).
fn plan(x: &dyn Explain, goal: &JsVal, kind: &str, f: i64, amount: f64, from: &JsVal) -> Option<(String, V3)> {
	let out = x.out();
	if kind == "moved" || kind == "still" {
		let r = js_str(goal.get(kind));
		let part = part_of(x, &r, f);
		let home = out.moved_home(goal, from);
		let p = out.ref_point(f, &out.moved_ref(&r));
		let away = match (p, home) {
			(Some(p), Some(h)) if cm::len(cm::sub(p, h)) > 1e-3 => cm::norm(cm::sub(p, h)),
			_ => [0.0, 1.0, 0.0],
		};
		return part.map(|part| (part, cm::scale(away, if kind == "still" { -amount } else { amount })));
	}
	// a near goal measures what goals.js nearRefs reads (a cup's rim at the mouth)
	let (a, b) = if kind == "near" { out.near_refs(goal) } else { (js_str(goal.get(kind).get("0")), js_str(goal.get(kind).get("1"))) };
	let (pa, pb) = (part_of(x, &a, f), part_of(x, &b, f));
	let rank = |p: &Option<String>| match p {
		Some(p) if p.starts_with("hand_") => 2,
		Some(_) => 1,
		None => 0,
	};
	let move_a = rank(&pa) >= rank(&pb);
	let part = if move_a { pa } else { pb }?;
	let sign = if move_a { 1.0 } else { -1.0 };
	if kind == "above" {
		return Some((part, [0.0, sign * amount, 0.0]));
	}
	let (qa, qb) = (out.ref_point(f, &a)?, out.ref_point(f, &b)?);
	Some((part, cm::scale(cm::norm(cm::sub(qb, qa)), sign * amount)))
}

/// goalHints.GOAL(X, g) -> { cause, hint, fix? } | None
pub fn goal_hint(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let f = g.worst_frame;
	let found = if truthy(x.spec()) { goal_of(x, g) } else { None };
	let Some((goal, name, i)) = found else {
		return Some(Hint { cause: format!("goal {}", g.subject.split(':').next().unwrap_or("")), hint: format!("change the keys around f{} until the goal holds", f), fix: None });
	};
	let out = x.out();
	let kind = out.goal_kinds(&goal).into_iter().next().unwrap_or_else(|| "undefined".into());
	let amount = g.worst + MARGIN;
	let w = out.goal_window(x.spec().get("goals"), i);
	if truthy(w.get("wait")) {
		let other = if goal.get("after").is_nullish() { goal.get("before") } else { goal.get("after") };
		let both = !matches!(goal.get("after"), JsVal::Undef) && !matches!(goal.get("before"), JsVal::Undef);
		return Some(Hint {
			cause: format!("goal {}", name),
			hint: format!("{} {}: make goal \"{}\" hold{} where this one needs it, or move at", name, js_str(w.get("wait")), js_str(other), if both { format!(" and \"{}\"", js_str(goal.get("before"))) } else { String::new() }),
			fix: None,
		});
	}
	let unit = if kind == "speed" { "m/s" } else { "m" };
	let at = if kind == "near" || kind == "still" { "<=" } else { ">=" };
	let why = format!(" (goal \"{}\" is {} {} {}; needs {} {})", name, m3s(g.worst), unit, if kind == "still" { "off" } else { "short" }, at, out.goal_need(&goal, &kind));
	if kind == "speed" {
		let sp = js_str(goal.get("speed"));
		let part = part_of(x, &sp, f);
		return Some(Hint {
			cause: match &part { Some(p) => x.cause(p, f), None => format!("goal {}", name) },
			hint: format!("{} is too slow at f{}: put its keys around f{} closer in time, or farther apart in space{}", sp, f, f, why),
			fix: None,
		});
	}
	let Some((part, delta)) = plan(x, &goal, &kind, f, amount, w.get("a")) else {
		let plain = |cause: String, hint: String| Some(Hint { cause, hint, fix: None });
		if kind == "still" && js_str(goal.get("still")).starts_with("object:") {
			let s = js_str(goal.get("still"));
			let id = bare_ref(&s[7..]);
			return plain(format!("objects.{}", id), format!("{} moves at f{}, where it should stay: hold its hinge channel or keys until then, or start them later{}", id, f, why));
		}
		if kind == "still" {
			return plain(format!("goal {}", name), format!("{} moves at f{} and nothing that follows the body moves it; name a joint, prop point or held object{}", js_str(goal.get("still")), f, why));
		}
		if kind == "moved" && !js_str(goal.get("moved")).starts_with("object:") {
			return plain(format!("goal {}", name), format!("{} does not move with the body at f{}; name a joint, prop point or held object", js_str(goal.get("moved")), f));
		}
		if kind == "moved" {
			let s = js_str(goal.get("moved"));
			let id = bare_ref(&s[7..]);
			return plain(format!("objects.{}", id), format!("{} is not in a hand at f{}, so nothing moves it: carry it (objects.{} = {{ prop, grab }}) or hinge it", id, f, id));
		}
		return plain(format!("goal {}", name), format!("neither {} nor {} moves with the body at f{}; name a joint, prop point or held object", js_str(goal.get(&kind).get("0")), js_str(goal.get(&kind).get("1")), f));
	};
	if part.starts_with("hand_") {
		if let Some(leak) = leak_hint(x, &goal, &part, f, &why) {
			return Some(leak);
		}
		let k = &part[part.len() - 1..];
		if at_reach(x, k, f) {
			if let Some(body) = body_move(x, k, f, amount, &why) {
				return Some(Hint { cause: x.cause("root", f), hint: body.hint, fix: Some(body.fix) });
			}
		}
	}
	let r = out.move_hint(x, &part, f, delta, &why);
	Some(Hint { cause: r.cause, hint: r.hint, fix: fix_for(x, &part, f, delta) })
}

/// goalHints: the hint functions by kind.
pub fn goal_hints(kind: &str) -> Option<fn(&dyn Explain, &Group) -> Option<Hint>> {
	(kind == "GOAL").then_some(goal_hint as fn(&dyn Explain, &Group) -> Option<Hint>)
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn names() {
		assert!(is_weight_of("w_cup_l", "l") && !is_weight_of("w_cup_l", "r") && !is_weight_of("w__l", "l") && is_weight_of("w_a_l", "l"));
		assert_eq!(bare_ref("cup.rim"), "cup");
		assert_eq!(bare_ref("cup.handle"), "cup.handle");
		assert_eq!(kind_rest("object:cup.rim"), Some(("object", "cup.rim")));
		assert_eq!(kind_rest("Joint:x"), None);
	}
}
