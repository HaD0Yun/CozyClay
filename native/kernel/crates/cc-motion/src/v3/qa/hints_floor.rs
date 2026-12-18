//! qa/hints-floor.js: hints for the body above the soles in the floor and the fingers in a body (#1113):
//!   GROUND "<part> below floor" (floor.js): fingers_<k>: the wrist flex (wflex_<k>, within its range) that lays them
//!          along the floor with the palm still out of it, else the hand up; hand_<k>, farm_<k>: what drives that hand
//!          up by the depth. The sunk limb moves first (#1125), each move judged on the compiler's solve of the worst
//!          frame with it keyed (bestMove): a thigh or a shin: foot_<k> up, knee_<k> turned up, foot_<k> away from the
//!          hip; an upper arm: its hand up, elbow_<k> turned up; the neck or the head: head_pitch. The root goes up
//!          only when the trunk itself is under the floor, by the trunk's depth. "<Side> sole below floor" is
//!          hints-contact.js's.
//!   COLLIDE "fingers_<k> x <id>" (finger-collide.js): the hand out of the body along its normal at the deepest
//!          phalanx; any other COLLIDE is hints-object.js's and hints-contact.js's.
use super::explain::{gi, gs, Ctx};
use super::floor::{depth_of, floor_depths};
use super::fmt::{m3, vec};
use super::geometry::{box_normal, finger_capsules, sd_box, seg_points};
use super::hints_contact::{contact_hint, fix_delta, fix_value, gn, move_hint, x_pair};
use super::host::*;
use crate::math as jm;
use cc_doc::Value;

const MARGIN: f64 = 0.003;
const FLEX_MAX: f64 = 70.0;
const FLEX_STEP: f64 = 5.0;
const PITCH_MAX: f64 = 60.0;
const PITCH_STEP: f64 = 10.0;
const GAIN: f64 = 0.005;
/// A pole turned toward world up: these shares of its length added (6-48 deg); a foot moved away from its hip: these (m).
const POLE_UP: [f64; 4] = [0.15, 0.3, 0.5, 0.75];
const AWAY: [f64; 4] = [0.02, 0.04, 0.06, 0.1];
/// pose.js's rest poles (a pole not keyed): the knee forward, the elbow down and back, in the body frame.
const KNEE_REST: V3 = [0.0, 0.0, 1.0];
const ELBOW_REST: V3 = [0.0, -1.0, -0.3];
const SIDE_NAMES: [&str; 2] = ["Left", "Right"];
const FLOOR_WORDS: &str = "a part that lies on the floor touches it, it does not sink into it";

/// TRUNK /^(hips|torso_lo|torso_hi|shoulder_[lr])$/.
fn trunk(p: &str) -> bool {
	matches!(p, "hips" | "torso_lo" | "torso_hi" | "shoulder_l" | "shoulder_r")
}

struct Flex {
	now: f64,
	value: f64,
	depth: f64,
	clear: bool,
}

/// The wflex_<k> value (deg, within its range) for hand k at f: the nearest to the frame's that keeps the fingers and
/// the palm within `limit` of the floor, else the one that leaves them least deep; None when no turn gains a centimetre.
fn best_flex(x: &Ctx, k: &str, f: i64, limit: f64, worst: f64) -> Option<Flex> {
	let side = if k == "l" { "Left" } else { "Right" };
	let fr = x.fr(f);
	let now = num(get(&fr.c, &format!("wflex_{k}"))).unwrap_or(0.0);
	let mut best: Option<Flex> = None;
	let mut v = -FLEX_MAX;
	while v <= FLEX_MAX {
		let mut t = fr.s.clone();
		x.out.wrist(&mut t, side, 0.0, v - now);
		let deep = floor_depths(x.sk, &t);
		let depth = jm::max(depth_of(&deep, &format!("fingers_{k}")).unwrap_or(-1.0), depth_of(&deep, &format!("hand_{k}")).unwrap_or(-1.0));
		let clear = depth <= limit - MARGIN;
		let better = match &best {
			None => true,
			Some(b) => (clear && (!b.clear || (v - now).abs() < (b.value - now).abs())) || (!b.clear && !clear && depth < b.depth),
		};
		if better {
			best = Some(Flex { now, value: v, depth, clear });
		}
		v += FLEX_STEP;
	}
	best.filter(|b| b.clear || b.depth < worst - 0.01)
}

fn ground_hint(x: &Ctx, g: &Value, part: &str) -> Option<Hint> {
	let f = gi(g, "worstFrame");
	let (worst, limit) = (gn(g, "worst"), gn(g, "limit"));
	let up = [0.0, worst + 0.001, 0.0];
	let arm = ["fingers", "hand", "farm"].into_iter().find_map(|a| part.strip_prefix(a).and_then(|r| r.strip_prefix('_')).filter(|k| *k == "l" || *k == "r").map(|k| (a, k)));
	let why = format!(" ({part} {} m under the floor)", ns(m3(worst)));
	if let Some(("fingers", k)) = arm {
		if let Some(flex) = best_flex(x, k, f, limit, worst) {
			let rest = if flex.clear {
				"they lie along it with the palm on it".to_string()
			} else {
				format!("{} m are left: raise the hand that much too ({})", ns(m3(flex.depth)), move_hint(x, &format!("hand_{k}"), f, [0.0, flex.depth + 0.001, 0.0], "").hint)
			};
			return Some(Hint {
				cause: x.cause(&format!("wflex_{k}"), f),
				hint: format!("wflex_{k}: key {} deg at f{f} (now {}): the hand points the fingers {} m into the floor; turned so, {rest}", ns(flex.value), ns(m3(flex.now)), ns(m3(worst))),
				fix: Some(fix_value(&format!("wflex_{k}"), f, Value::Num(flex.value))),
			});
		}
		let r = move_hint(x, &format!("hand_{k}"), f, up, &why);
		return Some(Hint { hint: format!("{}; or turn the hand so the fingers lie along the floor (wflex_{k}, wtwist_{k}) or curl them (a fingers_{k} preset)", r.hint), ..r });
	}
	if let Some((_, k)) = arm {
		return Some(move_hint(x, &format!("hand_{k}"), f, up, &why));
	}
	let deep = floor_depths(x.sk, &x.fr(f).s);
	let tr: (Option<String>, f64) = deep.iter().filter(|(p, _)| trunk(p)).fold((None, -1.0), |m, e| if e.1 > m.1 { (Some(e.0.clone()), e.1) } else { m });
	if trunk(part) || tr.1 > limit {
		// the trunk itself in the floor: the root up by the trunk's depth, and the limb for what it leaves
		let lift = if trunk(part) { worst } else { tr.1 };
		let who = if trunk(part) { part.to_string() } else { tr.0.clone().unwrap_or_else(|| "null".into()) };
		let r = move_hint(x, "root", f, [0.0, lift + 0.001, 0.0], &format!(" ({who} {} m under the floor)", ns(m3(lift))));
		let rest = if worst - lift > limit { format!("; {part} stays {} m in after it: then {}", ns(m3(worst - lift)), limb_move(part)) } else { String::new() };
		return Some(Hint { hint: format!("{}; {FLOOR_WORDS}{rest}", r.hint), ..r });
	}
	Some(limb_hint(x, g, part, up, &why, &tr))
}

/// What lifts a limb part on its own: a leg's foot or knee, an upper arm's hand or elbow, the head's pitch.
fn limb_move(part: &str) -> String {
	let k = &part[part.len().saturating_sub(1)..];
	if part.starts_with("thigh_") || part.starts_with("shin_") {
		format!("foot_{k} up or knee_{k} turned up")
	} else if part.starts_with("uarm_") {
		format!("hand_{k} up or elbow_{k} turned up")
	} else {
		"turn the head off the floor with head_pitch (+ looks down: lying on the back, + lifts the head)".into()
	}
}

/// checks.js KNEE "bends backward" at state s on side S: the knee off the hip-ankle line against the toes (across the
/// shin once the pelvis tilts past 60 deg).
fn knee_back(sk: &Skeleton, s: &Pose, side: &str) -> bool {
	let p = |n: &str| s.p[sk.ix(n)];
	let (th, kn, an) = (p(&format!("{side}UpLeg")), p(&format!("{side}Leg")), p(&format!("{side}Foot")));
	let mut toe = sub(p(&format!("{side}ToeBase")), an);
	if norm(sub(p("Spine"), p("Hips")))[1] < 0.5 {
		let shin = norm(sub(an, kn));
		toe = sub(toe, scale(shin, dot(toe, shin)));
	} else {
		toe[1] = 0.0;
	}
	angle(sub(kn, th), sub(an, kn)) > 3.0 && dot(sub(kn, scale(add(th, an), 0.5)), toe) < -0.002
}

/// World up in the frame pose.js reads the knee and elbow poles in (the root's yaw, with its pitch and roll once the
/// body tilts: tiltFrame).
fn pole_up(x: &Ctx, c: &Value) -> V3 {
	let n = |k: &str| num(get(c, k)).filter(|v| v.is_finite()).unwrap_or(0.0);
	let r = x.out.tilt_frame(n("yaw"), n("pitch"), n("roll")).unwrap_or_else(|| ry(n("yaw")));
	apply(&t(&r), [0.0, 1.0, 0.0])
}

/// A move bestMove judges: the channels it sets and what its hint says.
#[derive(Clone, Debug)]
struct Move {
	ch: Option<String>,
	set: Value,
	delta: Option<V3>,
	now: V3,
	value: Value,
	turn: f64,
	keyed: bool,
	d: f64,
	clear: bool,
	cost: f64,
}

impl Move {
	fn plain(ch: Option<&str>, set: Value) -> Move {
		Move { ch: ch.map(String::from), set, delta: None, now: [0.0; 3], value: Value::Null, turn: 0.0, keyed: false, d: 0.0, clear: false, cost: 0.0 }
	}
}

fn one(ch: &str, v: Value) -> Value {
	Value::Obj(vec![(ch.to_string(), v)])
}

/// The move that takes `part` out of the floor at the worst frame, judged on the compiler's solve of that frame with
/// each of `moves` keyed; None when none gains GAIN.
fn best_move(x: &Ctx, g: &Value, parts: &[String], moves: Vec<Move>) -> Option<Move> {
	let f = gi(g, "worstFrame");
	let (worst, limit) = (gn(g, "worst"), gn(g, "limit"));
	let c0 = x.out.channels_at(f);
	let solve = |set: &Value| x.out.solve_frame(&spread(&c0, set), f);
	let s0 = solve(&Value::Obj(Vec::new()));
	let d0 = floor_depths(x.sk, &s0);
	let back0: Vec<bool> = SIDE_NAMES.iter().map(|side| knee_back(x.sk, &s0, side)).collect();
	let mut best: Option<Move> = None;
	for mv in moves {
		let s = solve(&mv.set);
		let d1 = floor_depths(x.sk, &s);
		let d = jm::max_of(&parts.iter().map(|p| depth_of(&d1, p).unwrap_or(-1.0)).collect::<Vec<_>>());
		if !(d < worst - GAIN) || d1.iter().any(|(p, v)| !parts.contains(p) && *v > jm::max(depth_of(&d0, p).unwrap_or(-1.0), limit) + MARGIN) {
			continue;
		}
		if SIDE_NAMES.iter().enumerate().any(|(i, side)| !back0[i] && knee_back(x.sk, &s, side)) {
			continue;
		}
		let clear = d <= limit - MARGIN;
		let cost = jm::max_of(&s.p.iter().enumerate().map(|(j, p)| dist(*p, s0.p[j])).collect::<Vec<_>>());
		let better = match &best {
			None => true,
			Some(b) => (clear && (!b.clear || cost < b.cost)) || (!clear && !b.clear && d < b.d),
		};
		if better {
			best = Some(Move { d, clear, cost, ..mv });
		}
	}
	best
}

/// The pole channel ch (rest: its value unkeyed) turned toward world up by the POLE_UP steps.
fn pole_turns(x: &Ctx, c0: &Value, ch: &str, rest: V3) -> Vec<Move> {
	let own = get(c0, ch);
	let keyed = is_arr(own);
	let p = if keyed { v3(own).unwrap_or(rest) } else { rest };
	let up = scale(pole_up(x, c0), len(p));
	POLE_UP
		.iter()
		.map(|tt| {
			let q = add(p, scale(up, *tt));
			let v = [jm::round(q[0] * 100.0) / 100.0, jm::round(q[1] * 100.0) / 100.0, jm::round(q[2] * 100.0) / 100.0];
			Move { ch: Some(ch.into()), set: one(ch, vv(v)), now: p, value: vv(v), turn: jm::round(angle(v, p)), keyed, ..Move::plain(None, Value::Null) }
		})
		.collect()
}

/// The keys that hold channel ch at one value through frame f, one on each side of it: (first, last, at), else None.
fn hold_at(x: &Ctx, ch: &str, f: i64) -> Option<(Value, Value, Value)> {
	let mut keys: Vec<&Value> = x.out.keys().iter().filter(|k| is_arr(get(get(k, "set"), ch))).collect();
	keys.sort_by(|a, b| (num(get(a, "f")).unwrap_or(f64::NAN) - num(get(b, "f")).unwrap_or(f64::NAN)).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	let i = keys.iter().rposition(|k| num(get(k, "f")).is_some_and(|kf| kf <= f as f64))?;
	let val = |k: &Value| arr(get(get(k, "set"), ch)).iter().map(|v| num(v).unwrap_or(f64::NAN)).collect::<Vec<_>>();
	let base = val(keys[i]);
	let same = |k: &Value| val(k).iter().enumerate().all(|(j, v)| (v - base.get(j).copied().unwrap_or(f64::NAN)).abs() <= 1e-6);
	if i + 1 >= keys.len() || !same(keys[i + 1]) {
		return None;
	}
	let (mut a, mut b) = (i, i + 1);
	while a > 0 && same(keys[a - 1]) {
		a -= 1;
	}
	while b + 1 < keys.len() && same(keys[b + 1]) {
		b += 1;
	}
	Some((keys[a].clone(), keys[b].clone(), keys[i].clone()))
}

/// /^keys\[\d+\]$/.
fn is_spec_key(src: &str) -> bool {
	src.strip_prefix("keys[").and_then(|r| r.strip_suffix(']')).is_some_and(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()))
}

/// A pole move's hint: key the turned pole at f; a pole the agent's keys hold through f turns on those keys.
fn pole_hint(x: &Ctx, f: i64, m: &Move, joint: &str, stays: &str, why: &str) -> Hint {
	let ch = m.ch.clone().unwrap_or_default();
	let hold = if m.keyed { hold_at(x, &ch, f) } else { None };
	let kf = |k: &Value| jm::round(num(get(k, "f")).unwrap_or(f64::NAN));
	let on = match &hold {
		Some((_, _, at_)) if is_spec_key(s(get(at_, "src")).unwrap_or("")) => kf(at_) as i64,
		_ => f,
	};
	let held = match &hold {
		Some((first, last, _)) => format!(", held f{}-{}{}", ns(kf(first)), ns(kf(last)), if on != f { ": turn that hold" } else { "" }),
		None => String::new(),
	};
	let value = v3(&m.value).unwrap_or([f64::NAN; 3]);
	Hint {
		cause: x.cause(&ch, f),
		hint: format!("{ch}: key {} at f{f} (now {}{held}){why}: the {joint} turns {} deg up off the floor, the {stays} stay", vec(&value), vec(&m.now), ns(m.turn)),
		fix: Some(if m.keyed { fix_delta(&ch, on, sub(value, m.now)) } else { fix_value(&ch, f, m.value.clone()) }),
	}
}

/// GROUND on a limb above the elbow or the hands (a thigh, a shin, an upper arm, the neck, the head) with the trunk out
/// of the floor: that limb's own moves only, never the root (#1125). None that takes it out: no fix.
fn limb_hint(x: &Ctx, g: &Value, part: &str, up: V3, why: &str, tr: &(Option<String>, f64)) -> Hint {
	let f = gi(g, "worstFrame");
	let (worst, limit) = (gn(g, "worst"), gn(g, "limit"));
	let k = &part[part.len().saturating_sub(1)..];
	let c0 = x.out.channels_at(f);
	let left = |m: &Move| if m.d > limit { format!("; it leaves {} m in", ns(m3(m.d))) } else { String::new() };
	let tried;
	let ch;
	if part == format!("thigh_{k}") || part == format!("shin_{k}") {
		let foot = get(&c0, &format!("foot_{k}"));
		ch = format!("foot_{k}");
		match v3(foot) {
			None => tried = format!("the leg has no foot_{k} target to move"),
			Some(foot) => {
				let hip = x.fr(f).s.p[x.i(&format!("{}UpLeg", if k == "l" { "Left" } else { "Right" }))];
				let away = norm([foot[0] - hip[0], 0.0, foot[2] - hip[2]]);
				let turns = pole_turns(x, &c0, &format!("knee_{k}"), KNEE_REST);
				let last_turn = turns.last().map_or(f64::NAN, |m| m.turn);
				let mut moves = vec![Move::plain(Some("up"), one(&ch, vv(add(foot, up))))];
				moves.extend(turns);
				for s_ in AWAY {
					moves.push(Move { delta: Some(scale(away, s_)), ..Move::plain(Some("away"), one(&ch, vv(add(foot, scale(away, s_))))) });
				}
				let m = best_move(x, g, &[format!("thigh_{k}"), format!("shin_{k}")], moves);
				if let Some(m) = &m {
					let mch = m.ch.as_deref();
					if mch == Some("up") || mch == Some("away") {
						let r = move_hint(x, &format!("shin_{k}"), f, if mch == Some("up") { up } else { m.delta.unwrap_or(up) }, why);
						return Hint { hint: format!("{}: the knee {}, the hips stay{}", r.hint, if mch == Some("up") { "rides the foot" } else { "opens off the floor" }, left(m)), ..r };
					}
					let r = pole_hint(x, f, m, "knee", "hips", why);
					return Hint { hint: r.hint.clone() + &left(m), ..r };
				}
				tried = format!("foot_{k} up, knee_{k} turned up to {} deg, foot_{k} up to {} m away from the hip", ns(last_turn), ns(AWAY[AWAY.len() - 1]));
			}
		}
	} else if part == format!("uarm_{k}") {
		// an IK hand on its own target is solved with it raised; one on an anchor or a fit moves as moveHint says
		let hand = v3(get(&c0, &format!("hand_{k}")));
		let Some(hand) = hand.filter(|_| x.hand(k, f).ch == format!("hand_{k}")) else {
			let r = move_hint(x, part, f, up, why);
			return Hint { hint: format!("{}: the elbow rides the hand, the shoulders stay", r.hint), ..r };
		};
		let turns = pole_turns(x, &c0, &format!("elbow_{k}"), ELBOW_REST);
		let last_turn = turns.last().map_or(f64::NAN, |m| m.turn);
		let mut moves = vec![Move::plain(Some("up"), one(&format!("hand_{k}"), vv(add(hand, up))))];
		moves.extend(turns);
		let m = best_move(x, g, &[part.to_string()], moves);
		if let Some(m) = &m {
			if m.ch.as_deref() == Some("up") {
				let r = move_hint(x, part, f, up, why);
				return Hint { hint: format!("{}: the elbow rides the hand, the shoulders stay{}", r.hint, left(m)), ..r };
			}
			let r = pole_hint(x, f, m, "elbow", "shoulders", why);
			return Hint { hint: r.hint.clone() + &left(m), ..r };
		}
		ch = format!("elbow_{k}");
		tried = format!("hand_{k} up, elbow_{k} turned up to {} deg", ns(last_turn));
	} else {
		// the neck or the head on the floor: turned off it at the neck (head_pitch, + looks down), the turn that clears it
		let now = num(get(&c0, "head_pitch")).unwrap_or(0.0);
		let mut turns = Vec::new();
		let mut tt = PITCH_STEP;
		while tt <= PITCH_MAX {
			turns.push(now + tt);
			turns.push(now - tt);
			tt += PITCH_STEP;
		}
		let moves: Vec<Move> = turns.into_iter().filter(|v| v.abs() <= 120.0).map(|v| Move { value: Value::Num(v), ..Move::plain(None, one("head_pitch", Value::Num(v))) }).collect();
		if let Some(m) = best_move(x, g, &["head".to_string(), "neck".to_string()], moves) {
			let v = num(&m.value).unwrap_or(f64::NAN);
			return Hint {
				cause: x.cause("head_pitch", f),
				hint: format!("head_pitch: key {} deg at f{f} (now {}){why}: the head turns off the floor, the body stays{}", ns(m3(v)), ns(m3(now)), left(&m)),
				fix: Some(fix_value("head_pitch", f, Value::Num(v))),
			};
		}
		ch = "head_pitch".to_string();
		tried = format!("head_pitch within {} deg", ns(PITCH_MAX));
	}
	// nothing of the limb's own takes it out: the trunk is out of the floor, so the root stays and there is no fix
	let over = match &tr.0 {
		Some(p) => format!(", {p} {} m over it", ns(m3(-tr.1))),
		None => String::new(),
	};
	Hint {
		cause: x.cause(&ch, f),
		hint: format!("{part}: {} m under the floor at f{f} and no move of its own takes it out ({tried}); the trunk is out of the floor{over}, so the root stays: re-pose that limb at f{f}; {FLOOR_WORDS}", ns(m3(worst))),
		fix: None,
	}
}

fn fingers_hint(x: &Ctx, g: &Value, k: &str, id: &str) -> Option<Hint> {
	let f = gi(g, "worstFrame");
	let b = x.out.objects_at(x.rel(f)).into_iter().find(|(n, _)| n == id).map(|(_, b)| b)?;
	let mut deepest: Option<(f64, V3)> = None;
	for (_, a, bb, r) in finger_capsules(x.sk, &x.fr(f).s, if k == "l" { "Left" } else { "Right" }) {
		for p in seg_points(a, bb, 4) {
			let d = r - sd_box(p, &b);
			if deepest.is_none_or(|(dd, _)| d > dd) {
				deepest = Some((d, p));
			}
		}
	}
	let (_, p) = deepest?;
	let mut r = move_hint(x, &format!("hand_{k}"), f, scale(box_normal(p, &b), gn(g, "worst") - gn(g, "limit") + MARGIN), &format!(" (the fingers out of {id})"));
	// fix.penetration pushes the hand and forearm capsules only, so it is not offered here
	r.hint += &format!("; or a fingers_{k} preset that keeps them on its face (flat on a face, grip round a bar)");
	Some(r)
}

/// floorHints: the hint of a GROUND or COLLIDE group.
pub fn floor_hint(kind: &str, x: &Ctx, g: &Value) -> Option<Hint> {
	let subject = gs(g, "subject");
	if kind == "GROUND" {
		let part = subject.strip_suffix(" below floor").filter(|p| !p.is_empty() && !p.contains(char::is_whitespace));
		return match part {
			Some(p) => ground_hint(x, g, p),
			None => contact_hint("GROUND", x, g),
		};
	}
	let fingers = x_pair(subject).and_then(|(p, id)| p.strip_prefix("fingers_").filter(|k| *k == "l" || *k == "r").map(|k| (k, id)));
	match fingers {
		Some((k, id)) => fingers_hint(x, g, k, id),
		None => x.out.sibling_hint("COLLIDE", x, g).flatten(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn words() {
		assert!(trunk("shoulder_l"));
		assert!(!trunk("shoulder"));
		assert_eq!(limb_move("thigh_l"), "foot_l up or knee_l turned up");
		assert_eq!(limb_move("uarm_r"), "hand_r up or elbow_r turned up");
		assert!(is_spec_key("keys[12]"));
		assert!(!is_spec_key("keys[]"));
		assert!(!is_spec_key("walk step"));
	}
}
