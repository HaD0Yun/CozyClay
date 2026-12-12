//! qa/hints-grasp.js. Hints for the grasp kinds (#816, qa/grasp-checks.js, skills/catch.js): { cause, hint, fix? } as
//! the other hints files.
//!   FINGER_GAP  fix.grasp false: the fingers stopped at the preset; fix /fix/grasp true. Else the hand toward the object
//!   PALM_OFF    the hand toward the object until the palm is on it (a palm hold presses the palm, not the fingertips)
//!   PALM_GAP    no move: a fit seats the bar on its fingers' point, a power grip or a hook 2 cm under the finger middles
//!               (vocab.js GRASP_POINTS), a plain fit on them, so the palm centre stays 7-8 cm off a bar whatever the
//!               anchor or the grasp; moving anchors.<name>.local turned the hand round the bar instead (bench muscle-up
//!               r1: 4 rounds of that move, 7.8 -> 9.3 cm, 2 -> 18 problems), and the v2 agents switched to hook or no
//!               grasp, the palm as far off. The hint says so, and that the palm is off, a compiler limit to report,
//!               with no patch
//!   FINGER_PEN  fix.grasp false: the same fix. Else the hand out of it along its surface normal at the phalanx
//!   THUMB_OFF   the fingers channel: a grip preset held on while the hand holds it (or the object nearer the palm)
//!   TIPS_OFF    a support hold's hand is the compiler's (sockets.js), so never a hand move: an anchor local pins the
//!               palm where it says, and the fix removes it; else the box's key nearest the frame (level, nearer the
//!               chest), with how far its bottom is over what is under it
//!   SUPPORT     the carry names the grasp its shape takes (sphere: spherical, cylinder: power, else palm); with
//!               fix.grasp false, grasp back on first
//!   CATCH       catchObject's f0 earlier by the frames the hand came late (the ball passed the catch point that much
//!               before the grab)
//! LOAD's hint is load.js's (the second hand).
use std::rc::Rc;

use super::hints_goal::{at_reach, body_move};
use super::seam_b::{cm, fx, ix, items, js_str, mat, nn, ns, num, obj, spread, truthy, v3_of, Explain, Fix, Group, Hint, JsVal, V3};
use crate::math as jm;

const MARGIN: f64 = 0.005;
const TILT: f64 = 10.0;
fn grasp_off(x: &dyn Explain) -> bool {
	x.spec().get("fix").get("grasp") == &JsVal::Bool(false)
}
fn turn_on() -> Hint {
	Hint {
		cause: "spec.fix.grasp false: the fingers stopped at the preset curl".into(),
		hint: "turn grasp physics on (fix.grasp true): the fingers close until they touch and the thing rests in the hand".into(),
		fix: Some(Fix::path_value("/fix/grasp".into(), JsVal::Bool(true))),
	}
}
/// /^(\S+)$/ on a whole token
fn token(s: &str) -> Option<&str> {
	(!s.is_empty() && !s.chars().any(char::is_whitespace)).then_some(s)
}
/// /^(left|right) <middle> (\S+)$/: (side, id)
fn side_id<'a>(subject: &'a str, middle: &str) -> Option<(&'a str, &'a str)> {
	for side in ["left", "right"] {
		if let Some(rest) = subject.strip_prefix(side).and_then(|r| r.strip_prefix(' ')).and_then(|r| r.strip_prefix(middle)).and_then(|r| r.strip_prefix(' ')) {
			return token(rest).map(|id| (side, id));
		}
	}
	None
}

/// The held object's part entries at frame f, as drawn.
fn held_at(x: &dyn Explain, id: &str, f: i64) -> Vec<JsVal> {
	let out = x.out();
	let scene = out.scene();
	let at = out.objects_at(x.rel(f));
	out.parts_of(scene, id).iter().map(|p| {
		let pose = out.ctx_object_pose(p, f).filter(|v| !v.is_nullish()).unwrap_or_else(|| {
			let a = at.get(p);
			if a.is_nullish() { obj(vec![]) } else { a.clone() }
		});
		spread(scene.get("objects").get(p), &pose)
	}).collect()
}

/// Box QA 2026-11-04 (a cup in the middle of a table): the arm was at full reach on the reach to the grab, so the hand
/// stopped at the cup's rim and the fingers closed on air; the grip hints (nearer the palm, another point on the cup)
/// sent the agent through six compiles. When hand k is at full reach on the frames before the grab of carry `id`, the
/// fix is the body (bodyMove, `need` m nearer), else the object nearer the body: None when the arm reached.
fn out_of_reach(x: &dyn Explain, k: &str, id: &str, need: f64) -> Option<Hint> {
	let grab = x.spec().get("objects").get(id).get("grab").num().filter(|g| g.is_finite() && g.fract() == 0.0)? as i64;
	let f = [grab, grab - 1, grab - 2].into_iter().find(|g| *g >= 0 && at_reach(x, k, *g))?;
	let why = format!(" ({} is out of reach: the hand stops at its rim and the fingers cannot close round it; or move {} nearer the body first)", id, id);
	let cause = format!("{} out of reach at f{}", id, f);
	Some(match body_move(x, k, f, jm::max(need, 0.03), &why) {
		Some(body) => Hint { cause, hint: body.hint, fix: Some(body.fix) },
		None => Hint { cause, hint: format!("{}: arm {} is at full reach at f{}; move {} nearer the body, or the body nearer it", id, k, f, id), fix: None },
	})
}

/// The hand of a "<side> ... <id>" group moved toward the held object until its palm centre is `keep` m from it;
/// first(k, id, need), when given, answers instead when it has a hint (need: the m the hand is short).
fn hand_toward(x: &dyn Explain, g: &Group, middle: &str, keep: f64, why: &dyn Fn(&str) -> String, first: Option<&dyn Fn(&str, &str, f64) -> Option<Hint>>) -> Option<Hint> {
	let (side, id) = side_id(&g.subject, middle)?;
	let k = if side == "left" { "l" } else { "r" };
	let s_name = if side == "left" { "Left" } else { "Right" };
	let f = g.worst_frame;
	let sk = x.sk();
	let s = &x.fr(f).s;
	let palm = cm::scale(cm::add(s.p[ix(sk, &format!("{}Hand", s_name))], s.p[ix(sk, &format!("{}HandMiddle1", s_name))]), 0.5);
	let parts = held_at(x, id, f);
	if parts.is_empty() {
		return None;
	}
	let out = x.out();
	let near = parts.iter().skip(1).fold(&parts[0], |m, e| if out.signed_distance(e, palm) < out.signed_distance(m, palm) { e } else { m });
	let gap = out.signed_distance(near, palm);
	if let Some(first) = first {
		if let Some(instead) = first(k, id, jm::max(0.0, gap - keep)) {
			return Some(instead);
		}
	}
	Some(out.move_hint(x, &format!("hand_{}", k), f, cm::scale(out.normal_at(near, palm), -jm::max(0.0, gap - keep)), &why(id)))
}

fn remove(path: String) -> JsVal {
	obj(vec![("op", JsVal::Str("remove".into())), ("path", JsVal::Str(path))])
}

/// The ops that remove anchor `name`'s local from the spec as sent (its anchors entry, or the reachGrip define that
/// makes it), or None.
fn drop_local(user: &JsVal, name: &str) -> Option<Vec<JsVal>> {
	if !matches!(user.get("anchors").get(name).get("local"), JsVal::Undef) {
		return Some(vec![remove(format!("/anchors/{}/local", name))]);
	}
	let i = items(user.get("use")).iter().position(|u| u.get("args").get("anchor").str() == Some(name) && !matches!(u.get("args").get("define").get("local"), JsVal::Undef))?;
	Some(vec![remove(format!("/use/{}/args/define/local", i))])
}

pub fn finger_gap(x: &dyn Explain, g: &Group) -> Option<Hint> {
	if grasp_off(x) {
		return Some(turn_on());
	}
	hand_toward(x, g, "fingers off", 0.03, &|id| format!(" (onto {}: the fingers reach it from nearer)", id), Some(&|k, id, need| out_of_reach(x, k, id, need)))
}

// the palm's bones sit about 2 cm under its skin: the palm centre that far from the face presses it
pub fn palm_off(x: &dyn Explain, g: &Group) -> Option<Hint> {
	hand_toward(x, g, "palm off", 0.02, &|id| format!(" (the palm onto {}: a palm hold presses the palm, not only the fingertips)", id), None)
}

pub fn palm_gap(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let (side, id) = side_id(&g.subject, "palm centre off")?;
	let d = x.hand(if side == "left" { "l" } else { "r" }, g.worst_frame);
	let name = d.anchor.clone().unwrap_or_else(|| "its anchor".into());
	let grasp = x.spec().get("anchors").get(d.anchor.as_deref().unwrap_or("undefined")).get("grasp");
	Some(Hint {
		cause: format!("anchors.{}{} (the fit holds {} on the fingers' point)", name, if truthy(grasp) { format!(".grasp {}", js_str(grasp)) } else { " (no grasp)".into() }, id),
		hint: format!("{} sits on the {} fingers, the palm centre {} cm off it at f{} (a hand on a bar has it within {} cm): where a fit holds a bar is the compiler's; another grasp (power, hook or none) leaves the palm as far off, and moving anchors.{}.local turns the hand round {} and does not seat it in the palm, so report the palm off {} (a compiler limit)",
			id, side, fx(g.worst * 100.0, 1), g.worst_frame, fx(g.limit * 100.0, 0), name, id, id),
		fix: None,
	})
}

pub fn finger_pen(x: &dyn Explain, g: &Group) -> Option<Hint> {
	if grasp_off(x) {
		return Some(turn_on());
	}
	// /^(\S+) into (\S+)$/
	let (bone, id) = g.subject.split_once(" into ").and_then(|(b, i)| Some((token(b)?, token(i)?)))?;
	let bi = x.sk().index(bone)?;
	let k = if bone.starts_with("Left") { "l" } else { "r" };
	let f = g.worst_frame;
	let p = x.fr(f).s.p[bi];
	let parts = held_at(x, id, f);
	if parts.is_empty() {
		return None;
	}
	let out = x.out();
	let into = parts.iter().skip(1).fold(&parts[0], |m, e| if out.signed_distance(e, p) < out.signed_distance(m, p) { e } else { m });
	Some(out.move_hint(x, &format!("hand_{}", k), f, cm::scale(out.normal_at(into, p), g.worst - g.limit + MARGIN), &format!(" (out of {})", id)))
}

pub fn thumb_off(x: &dyn Explain, g: &Group) -> Option<Hint> {
	if grasp_off(x) {
		return Some(turn_on());
	}
	let (side, id) = side_id(&g.subject, "thumb off")?;
	let k = if side == "left" { "l" } else { "r" };
	Some(Hint {
		cause: x.cause(&format!("fingers_{}", k), g.worst_frame),
		hint: format!("{}: the thumb is {} cm off it; key fingers_{} with the grip (or spherical) preset at 1 while the hand holds it, or set the hand so {} sits in the palm", id, fx(g.worst * 100.0, 1), k, id),
		fix: None,
	})
}

pub fn tips_off(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let (side, id) = side_id(&g.subject, "fingertips not under")?;
	let f = g.worst_frame;
	let name = x.hand(if side == "left" { "l" } else { "r" }, f).anchor;
	let spec = x.spec();
	let a = spec.get("anchors").get(name.as_deref().unwrap_or("undefined"));
	let name_s = name.clone().unwrap_or_else(|| "undefined".into());
	let head = format!("{} at f{}: {} of 4 {} fingertips under its bottom", id, f, ns(4.0 - g.worst), side);
	if a.get("grasp").str() == Some("support") && truthy(a.get("local")) {
		let n = name_s.clone();
		return Some(Hint {
			cause: format!("anchors.{}.local", name_s),
			hint: format!("{}; anchors.{}.local holds the palm {} cm above the bottom: remove it and the compiler puts the hand low on the face, the fingers round the bottom edge", head, name_s, fx(nn(a.get("local").get("1"), f64::NAN) * 100.0, 0)),
			fix: Some(Fix { ops: Some(Rc::new(move |user: &JsVal| drop_local(user, &n))), ..Fix::default() }),
		});
	}
	let out = x.out();
	let (gap, on) = out.clearance_at(id, f);
	let tilt = match out.object_pose_at(id, f).and_then(|p| mat(p.get("R"))) {
		Some(r) => (jm::acos(jm::min(1.0, r[1][1].abs())) * 180.0) / std::f64::consts::PI,
		None => 0.0,
	};
	let keys = items(spec.get("objects").get(id).get("keys"));
	let kf = |j: usize| nn(keys[j].get("f"), f64::NAN);
	let i = (0..keys.len()).fold(0, |b, j| if (kf(j) - f as f64).abs() < (kf(b) - f as f64).abs() { j } else { b });
	let under = on.unwrap_or_else(|| "the floor".into());
	Some(Hint {
		cause: if keys.is_empty() { format!("objects.{}", id) } else { format!("objects.{}.keys[{}] f{}", id, i, js_str(keys[i].get("f"))) },
		hint: format!("{}, which is {} cm over {}{}; a support hold's hand is the compiler's: key {} level and nearer the chest there, where the arms reach under it", head, fx(gap * 100.0, 1), under, if tilt >= TILT { format!(" and tilted {} deg", ns(jm::round(tilt))) } else { String::new() }, id),
		fix: None,
	})
}

pub fn support(x: &dyn Explain, g: &Group) -> Option<Hint> {
	if grasp_off(x) {
		return Some(turn_on());
	}
	let id = g.subject.strip_suffix(" not supported").and_then(token)?;
	let spec = x.spec();
	let o = spec.get("objects").get(id);
	if !truthy(o) {
		return None;
	}
	let out = x.out();
	let scene = out.scene();
	let first = out.parts_of(scene, id).into_iter().next().unwrap_or_else(|| "undefined".into());
	let part = scene.get("objects").get(&first);
	let kind = if truthy(part) { out.shape_kind(part) } else { "box".into() };
	let grasp = match kind.as_str() {
		"sphere" => "spherical",
		"cylinder" => "power",
		_ => "palm",
	};
	let k = spec.get("props").get(&js_str(o.get("prop"))).get("hand");
	if truthy(k) {
		if let Some(short) = out_of_reach(x, &js_str(k), id, 0.03) {
			return Some(short);
		}
	}
	if o.get("grasp").str() == Some(grasp) {
		return Some(Hint { cause: format!("objects.{}.grasp {}", id, grasp), hint: format!("{} rests on the fingers only: hold it nearer the palm (the hand lower under it) or with both hands", id), fix: None });
	}
	Some(Hint {
		cause: format!("objects.{} (no grasp for a {})", id, kind),
		hint: format!("{}: set objects.{}.grasp to \"{}\" (how a {} is held)", id, id, grasp, kind),
		fix: Some(Fix::path_value(format!("/objects/{}/grasp", id), JsVal::Str(grasp.into()))),
	})
}

pub fn catch(x: &dyn Explain, g: &Group) -> Option<Hint> {
	// /^(\S+) missed by/
	let id = g.subject.split_once(" missed by").and_then(|(i, _)| token(i))?;
	let spec = x.spec();
	if !truthy(spec.get("objects").get(id)) {
		return None;
	}
	let grab = g.worst_frame;
	let target = spec.get("anchors").get(&format!("{}Catch0", id)).get("p");
	if !truthy(target) {
		return Some(Hint { cause: format!("objects.{}.grab", id), hint: format!("{}: the hand is {} cm from it at f{}; reach it earlier", id, fx(g.worst * 100.0, 1), grab), fix: None });
	}
	let target: V3 = v3_of(target);
	// the frame the flight was at the catch point: the hand came that many frames after it
	let out = x.out();
	let mut best: Option<(i64, f64)> = None;
	for f in 0i64.max(grab - 30)..grab {
		let Some(at) = out.resting_at(id, f).and_then(|r| r.get("pos").v3()) else { continue };
		let d = cm::len(cm::sub(at, target));
		if best.is_none_or(|b| d < b.1) {
			best = Some((f, d));
		}
	}
	let lead = best.map(|b| grab - b.0).unwrap_or(0);
	let hint = format!("{}: the hand gets there {} frame(s) after it passed ({} cm off at f{}); start catchObject {} frame(s) earlier", id, lead, fx(g.worst * 100.0, 1), grab, lead);
	if lead <= 0 {
		return Some(Hint { cause: format!("use catchObject {}", id), hint, fix: None });
	}
	let oid = id.to_string();
	Some(Hint {
		cause: format!("use catchObject {} f0", id),
		hint,
		fix: Some(Fix {
			ops: Some(Rc::new(move |user: &JsVal| {
				let uses = items(user.get("use"));
				let i = uses.iter().position(|u| u.get("skill").str() == Some("catchObject") && u.get("args").get("object").str() == Some(oid.as_str()))?;
				Some(vec![obj(vec![("op", JsVal::Str("replace".into())), ("path", JsVal::Str(format!("/use/{}/f0", i))), ("value", num(jm::max(0.0, nn(uses[i].get("f0"), f64::NAN) - lead as f64)))])])
			})),
			..Fix::default()
		}),
	})
}

/// graspHints: the hint functions by kind.
pub fn grasp_hints(kind: &str) -> Option<fn(&dyn Explain, &Group) -> Option<Hint>> {
	Some(match kind {
		"FINGER_GAP" => finger_gap,
		"PALM_OFF" => palm_off,
		"PALM_GAP" => palm_gap,
		"FINGER_PEN" => finger_pen,
		"THUMB_OFF" => thumb_off,
		"TIPS_OFF" => tips_off,
		"SUPPORT" => support,
		"CATCH" => catch,
		_ => return None,
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn subjects() {
		assert_eq!(side_id("left fingers off cup", "fingers off"), Some(("left", "cup")));
		assert_eq!(side_id("right palm centre off bar-2", "palm centre off"), Some(("right", "bar-2")));
		assert_eq!(side_id("right palm off two words", "palm off"), None);
		let user = obj(vec![("use", JsVal::array(vec![obj(vec![("args", obj(vec![("anchor", JsVal::Str("grip".into())), ("define", obj(vec![("local", JsVal::array(vec![]))]))]))])]))]);
		assert_eq!(drop_local(&user, "grip"), Some(vec![remove("/use/0/args/define/local".into())]));
		assert_eq!(drop_local(&user, "other"), None);
	}
}
