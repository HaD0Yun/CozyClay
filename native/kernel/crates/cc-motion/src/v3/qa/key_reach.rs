//! qa/key-reach.js. Two things QA could not see, both seen in agent runs on MotionBricks fills (2026-10-30):
//!   KEY       an authored key the take never reaches: the root or an ankle more than KEY_MISS off the key at its
//!             frame. The slide fix held a planted ball over a kneel key and the knees stayed 0.4 m up while QA read
//!             clean.
//!   TELEPORT  the hips covering more than TELEPORT m in one frame (7.2 m/s at 24 fps) and three times what they cover
//!             in the frames beside it: a jump, not a fast move (a body a truck throws speeds up over frames). A take
//!             jumped 7.7 m/s at f9 and QA ranked it the best of the round.
//! Only keys the author wrote count (no src: fill keys and skill keys are generated), and a key counts as reached when
//! the take passes within KEY_MISS of it within RETIME_SLACK frames (the retime fix moves keys a few frames).
//! A free IK hand's key is read where fix.self's repair moved the hand (out.selfKeys, fix/self-guard.js keyedHands):
//! KEY "hand_r off its key (fix.self)" when the repair left the wrist more than HAND_PULL farther off its key than it
//! was before (d1 once the repair is done, the take as it is while its gate reads), one group a hand, its size the most
//! the repair added (m) and its hint the wrist off the key in the take. QA's REACH reads against the target the repair
//! pushed, so without it a hand pulled off a cup it reached for went unseen.
use super::seam_b::{baked_at, fx, fxn, items, ix, js_str, nn, Explain, Group, Hint, Issue, JsVal, Out, Sk};
use crate::math as jm;

const KEY_MISS: f64 = 0.15;
const TELEPORT: f64 = 0.3;
const RETIME_SLACK: i64 = 3;
const HAND_PULL: f64 = 0.02;
const CHANNELS: [&str; 3] = ["root", "foot_l", "foot_r"];

/// Issues (frames as out.frames indexes) for authored keys the take misses and for hips that jump.
pub fn key_reach_issues(sk: &dyn Sk, out: &dyn Out, spec: &JsVal) -> Vec<Issue> {
	let mut issues = Vec::new();
	let f0 = out.f0();
	let n = out.frames().len() as i64;
	for k in items(spec.get("keys")) {
		let Some(kf) = k.get("f").num() else { continue };
		if !matches!(k.get("src"), JsVal::Undef) || out.is_fill_key(k) || !kf.is_finite() || kf.fract() != 0.0 || kf < f0 as f64 || kf - (f0 as f64) >= n as f64 {
			continue;
		}
		let kf = kf as i64;
		for ch in CHANNELS {
			let want = k.get("set").get(ch);
			let Some(w) = want.arr() else { continue };
			if !super::seam_b::truthy(out.baked().get(ch)) {
				continue;
			}
			let wn = |i: usize| w.get(i).map(|x| nn(x, f64::NAN)).unwrap_or(f64::NAN);
			let mut d = f64::INFINITY;
			// the flight fixes move the body off its keys on purpose (fix/index.js flightFixes: fixed.ballistic, fixed.spin): the key is read before them
			for f in kf - RETIME_SLACK..=kf + RETIME_SLACK {
				let got = baked_at(out, ch, f);
				let m = out.flight_moved(ch, f).unwrap_or([0.0, 0.0, 0.0]);
				if let Some(g) = got.arr() {
					let gn = |i: usize| g.get(i).map(|x| nn(x, f64::NAN)).unwrap_or(f64::NAN);
					d = jm::min(d, jm::hypot3(wn(0) - gn(0) + m[0], wn(1) - gn(1) + m[1], wn(2) - gn(2) + m[2]));
				}
			}
			if !d.is_finite() {
				continue;
			}
			if d > KEY_MISS {
				issues.push(Issue::new("KEY", format!("{} {} cm off its key at f{}", ch, fx(d * 100.0, 1), kf), kf - f0, fxn(d, 4), KEY_MISS));
			}
		}
	}
	for x in items(out.self_keys()) {
		let j = nn(x.get("j"), f64::NAN);
		let k = js_str(x.get("k"));
		let t = super::seam_b::v3_of(x.get("t"));
		let d0 = nn(x.get("d0"), f64::NAN);
		let hand = ix(sk, if k == "l" { "LeftHand" } else { "RightHand" });
		let p = if j >= 0.0 && j.fract() == 0.0 { out.frames().get(j as usize).and_then(|fr| fr.s.p.get(hand).copied()) } else { None };
		let d = p.map(|p| jm::hypot3(p[0] - t[0], p[1] - t[1], p[2] - t[2])).unwrap_or(0.0);
		let d1 = nn(x.get("d1"), d);
		if d1 > d0 + HAND_PULL {
			let mut i = Issue::new("KEY", format!("hand_{} off its key (fix.self)", k), j as i64, fxn(d1 - d0, 4), HAND_PULL);
			i.off = Some(d);
			issues.push(i);
		}
	}
	let hips = ix(sk, "Hips");
	let step = |f: i64| -> f64 {
		let fr = out.frames();
		let get = |q: i64| if q >= 0 { fr.get(q as usize).map(|x| x.s.p[hips]) } else { None };
		match (get(f - 1), get(f)) {
			(Some(a), Some(b)) => jm::hypot3(b[0] - a[0], b[1] - a[1], b[2] - a[2]),
			_ => 0.0,
		}
	};
	for f in 1..n {
		let d = step(f);
		if d > TELEPORT && d > 3.0 * jm::max(step(f - 1), step(f + 1)) {
			issues.push(Issue::new("TELEPORT", format!("Hips {} m/s in one frame", fx(d * out.fps().unwrap_or(24.0), 1)), f, fxn(d, 4), TELEPORT));
		}
	}
	issues
}

/// /^(\w+) [\d.]+ cm off its key at f(\d+)$/: [channel, frame]
fn key_subject(s: &str) -> Option<(String, String)> {
	let (head, f) = s.rsplit_once(" cm off its key at f")?;
	if f.is_empty() || !f.chars().all(|c| c.is_ascii_digit()) {
		return None;
	}
	let (ch, d) = head.split_once(' ')?;
	if ch.is_empty() || !ch.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || d.is_empty() || !d.chars().all(|c| c.is_ascii_digit() || c == '.') {
		return None;
	}
	Some((ch.to_string(), f.to_string()))
}

/// explain.js hints KEY: what to change for a missed key.
pub fn key_hint(x: &dyn Explain, g: &Group) -> Option<Hint> {
	// /^(hand_[lr]) off its key \(fix\.self\)$/
	let hand = g.subject.strip_suffix(" off its key (fix.self)").filter(|h| *h == "hand_l" || *h == "hand_r");
	if let Some(hand) = hand {
		let out = x.out();
		let f0 = out.f0();
		let sk = items(out.self_keys()).iter().find(|y| format!("hand_{}", js_str(y.get("k"))) == hand && nn(y.get("j"), f64::NAN) == g.worst_frame as f64).cloned();
		let off = match sk {
			Some(y) => {
				let d0 = nn(y.get("d0"), f64::NAN);
				format!(" (the wrist {} cm off it before the repair, {} after)", fx(d0 * 100.0, 1), fx(nn(y.get("d1"), d0) * 100.0, 1))
			}
			None => String::new(),
		};
		return Some(Hint {
			cause: x.cause(hand, g.worst_frame + f0),
			hint: format!("fix.self moved this arm out of the body and with it the hand up to {} cm farther off its keys, most at f{}{}: key the hand where the arm reaches it without going through the body, turn the elbow ({}), or turn fix.self off for the take", fx(g.worst * 100.0, 1), g.worst_frame + f0, off, hand.replacen("hand", "elbow", 1)),
			fix: None,
		});
	}
	let (ch, f) = match key_subject(&g.subject) {
		Some((c, f)) => (Some(c), Some(f)),
		None => (None, None),
	};
	let at = f.as_deref().map(|f| f.parse::<f64>().unwrap_or(f64::NAN)).unwrap_or(g.worst_frame as f64);
	Some(Hint {
		cause: x.cause(ch.as_deref().unwrap_or("root"), at as i64),
		hint: format!("the take never reaches this key: a planted foot held through it (the slide fix) or the limb cannot reach it. Give the move more frames before f{}, move the key nearer the pose before it, or key the foot lifting on its way", f.unwrap_or_else(|| "undefined".into())),
		fix: None,
	})
}

/// explain.js hints TELEPORT: what to change for a hips jump.
pub fn teleport_hint(x: &dyn Explain, g: &Group) -> Option<Hint> {
	Some(Hint {
		cause: x.cause("root", g.worst_frame),
		hint: format!("the hips jump in one frame at f{}: two keys around it disagree about the root, or a fill key does; remove or move the key at f{}, or re-fill the gap around it (motion.fill with base and at)", g.worst_frame, g.worst_frame),
		fix: None,
	})
}

/// keyReachHints: the hint functions by kind.
pub fn key_reach_hints(kind: &str) -> Option<fn(&dyn Explain, &Group) -> Option<Hint>> {
	match kind {
		"KEY" => Some(key_hint),
		"TELEPORT" => Some(teleport_hint),
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn subjects() {
		assert_eq!(key_subject("root 16.0 cm off its key at f40"), Some(("root".into(), "40".into())));
		assert_eq!(key_subject("foot_l 1.5 cm off its key at f"), None);
		assert_eq!(key_subject("hand_r off its key (fix.self)"), None);
	}
}
