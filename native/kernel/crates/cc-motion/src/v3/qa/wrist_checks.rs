//! qa/wrist-checks.js. QA WRIST (lane wristqa): a holding wrist at its anatomical limit is broken whatever the motion is
//! for (C13 keeps style measured, not judged; a wrist the arm had to clamp is neither). On the frames a hand holds
//! (wrist-obs.js holding: a fit, a keyed carry, a grip or a carry), the wrist's turn on its forearm is read where the
//! arm asked for it: a keyed carry's need before hold.js clamped it (diag.hold_<k>), else the turn the solved pose shows
//! at the joint, against the whole limits: the wtwist channel turns the hand alone (limbs.js wrist, the forearm bone
//! takes no share), and a grip stays inside the comfortable twist. An axis more than AT deg past its limit (arm-orient.js
//! WRIST_LIMITS: the clamp engaged, or a turn no wrist makes) is an issue:
//!   WRIST  "hand_r flex 72deg (limit 70)", value the degrees asked, limit the limit
//! Past the comfortable range only is not judged: output.observations.wrist counts it.
//! The hint moves the body, not the wrist. Which move frees it depends on the elbow's path the hold plans over the whole
//! carry (hold-plan.js), so no single frame predicts it (a 10 cm hip drop computed to free the wrist at f90 of bench S6
//! kept it at its limit once compiled; a 20 deg lean freed 3 of its 4 frames): repair compiles the leans instead
//! (repair-tune.js WRIST) and keeps one that lowers the summed severity with every goal held.
use super::seam_b::{entries, fxn, js_str, nn, ns, Explain, Group, Hint, Issue, Out, Sk, WristNeed};
use super::wrist_obs::{holding, joint_need};
use crate::math as jm;

const AT: f64 = 0.5;
const HELD: f64 = 0.5;
const AXES: [&str; 3] = ["flex", "dev", "twist"];
fn words(axis: &str, v: f64) -> &'static str {
	match axis {
		"flex" => if v >= 0.0 { "flex" } else { "extension" },
		"dev" => if v >= 0.0 { "radial deviation" } else { "ulnar deviation" },
		_ => "twist",
	}
}

struct Worst {
	axis: &'static str,
	value: f64,
	edge: f64,
	past: f64,
}

/// The worst axis of a wrist need against its limits (past > AT is an issue).
fn worst_axis(out: &dyn Out, need: &WristNeed) -> Worst {
	let limits = out.wrist_limits();
	let mut best: Option<Worst> = None;
	for n in AXES {
		let (lo, hi) = limits.iter().find(|(m, _, _)| m == n).map(|(_, lo, hi)| (*lo, *hi)).unwrap_or((f64::NAN, f64::NAN));
		let v = need.axis(n);
		let edge = if v >= 0.0 { hi } else { lo };
		let past = if v >= 0.0 { v - hi } else { lo - v };
		if best.as_ref().is_none_or(|b| past > b.past) {
			best = Some(Worst { axis: n, value: v, edge, past });
		}
	}
	best.expect("three axes")
}

/// The wrist need of hand k on frame i: the hold's (before its clamp) when a keyed carry leads it, else the joint's on
/// the solved pose.
fn need_at(sk: &dyn Sk, out: &dyn Out, k: &str, i: i64) -> WristNeed {
	let fr = &out.frames()[i as usize];
	let h = fr.diag.get(&format!("hold_{}", k));
	if nn(h.get("w"), 0.0) > HELD {
		return WristNeed { flex: nn(h.get("flex"), f64::NAN), dev: nn(h.get("dev"), f64::NAN), twist: nn(h.get("twist"), f64::NAN) };
	}
	joint_need(out, sk, &fr.s, if k == "l" { "Left" } else { "Right" })
}

/// WRIST issues of every holding hand (frame an out.frames index).
pub fn wrist_issues(sk: &dyn Sk, out: &dyn Out) -> Vec<Issue> {
	let mut issues = Vec::new();
	let f0 = out.f0();
	for k in ["l", "r"] {
		for i in 0..out.frames().len() as i64 {
			if !holding(out, k, i, i + f0) {
				continue;
			}
			let w = worst_axis(out, &need_at(sk, out, k, i));
			if w.past <= AT {
				continue;
			}
			let lim = w.edge.abs();
			issues.push(Issue::new("WRIST", format!("hand_{} {} {}deg (limit {})", k, words(w.axis, w.value), ns(jm::round(w.value.abs())), ns(jm::round(lim))), i, fxn(w.value.abs(), 2), lim));
		}
	}
	issues
}

/// WRIST group -> { cause, hint }: what bends the wrist (fix.self's elbow turn, or where the body stands), and the body
/// moves repair tries (repair-tune.js WRIST).
pub fn wrist_hint(x: &dyn Explain, g: &Group) -> Option<Hint> {
	// /^hand_([lr]) /
	let k = g.subject.strip_prefix("hand_").and_then(|r| r.get(..2)).filter(|r| *r == "l " || *r == "r ").map(|r| &r[..1])?;
	let f = g.worst_frame;
	let where_ = format!("at f{}{}", f, if g.count > 1.0 { format!(" (f{}-f{}, {} frames)", g.first, g.last, ns(g.count)) } else { String::new() });
	let out = x.out();
	// fix.self turned the elbow about the shoulder-wrist line and the hand kept its turn: the wrist took the turn
	let turn = jm::round(out.swivel(k, f).unwrap_or(0.0));
	if turn.abs() >= 1.0 {
		return Some(Hint {
			cause: format!("fix.self elbow turn {}deg at f{}", ns(turn), f),
			hint: format!("{} {}: fix.self turned the elbow {} deg to keep the arm out of the body and the hand kept its turn, so the wrist took it; key elbow_{} (the elbow pole) or the hand's target so the arm clears the body without the turn", g.subject, where_, ns(turn), k),
			fix: None,
		});
	}
	let spec = x.spec();
	let rel = x.rel(f);
	let w = if rel >= 0 { out.frames().get(rel as usize).map(|fr| nn(fr.diag.get(&format!("hold_{}", k)).get("w"), 0.0)).unwrap_or(0.0) } else { 0.0 };
	let held = if w > HELD {
		entries(spec.get("objects")).into_iter().map(|(id, _)| id).find(|id| spec.get("props").get(&js_str(spec.get("objects").get(id).get("prop"))).get("hand").str() == Some(k))
	} else {
		None
	};
	let lean = nn(x.fr(f).c.get("spine_pitch"), 0.0);
	Some(Hint {
		cause: match &held {
			Some(h) => format!("objects.{}.keys near f{}", h, f),
			None => x.cause(&format!("armw_{}", k), f),
		},
		hint: format!("{} {}: the arm cannot turn the hand that far from where the body stands; lean the upper body over the hand (spine_pitch {} at f{}: try {}) or bring the body to it (root), {}; repair: {{ rounds }} tries leans of 10-30 deg here and keeps one that helps",
			g.subject, where_, ns(jm::round(lean)), f, ns(jm::round(lean + 20.0)),
			match &held { Some(h) => format!("or key {} so the hand need not bend that far (its aim or pos)", h), None => "or move what the hand reaches".into() }),
		fix: None,
	})
}

/// wristHints: the hint functions by kind.
pub fn wrist_hints(kind: &str) -> Option<fn(&dyn Explain, &Group) -> Option<Hint>> {
	(kind == "WRIST").then_some(wrist_hint as fn(&dyn Explain, &Group) -> Option<Hint>)
}
