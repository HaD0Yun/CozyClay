//! qa/held-drift.js: a held object that leaves the hand, as plain issues:
//!   HELD_OBJECT_DRIFT "<id>: hand 62.0 cm from it while it moves": at a frame where spec object <id> moves (its first
//!   box more than MOVE m from the frame before) and some hand holds it (a hand on an object anchor of <id> at weight
//!   >= 0.5, or the hand that carries it), the nearest such hand is more than DRIFT m from its grip point (the anchor's
//!   point, or the carried object's surface). One group per object.
//! Let-go exemption: no issue within LET_GO frames after a release key of <id>, or after a hand's anchor weight on <id>
//! leaves its hold (the last frame at >= HOLD before it falls under 0.5).
use super::explain::{gi, gs, Ctx};
use super::geometry::sd_box;
use super::host::*;
use crate::math as jm;
use cc_doc::Value;

const DRIFT: f64 = 0.25;
const MOVE: f64 = 0.002;
const LET_GO: i64 = 6;
const HOLD: f64 = 0.99;

fn side_name(k: &str) -> &'static str {
	if k == "l" {
		"Left"
	} else {
		"Right"
	}
}

/// ANCHOR_W /^w_(.+)_([lr])$/: (anchor name, hand) of a weight channel.
pub fn anchor_w(ch: &str) -> Option<(&str, &str)> {
	let rest = ch.strip_prefix("w_")?;
	if rest.len() < 3 || !(rest.ends_with("_l") || rest.ends_with("_r")) {
		return None;
	}
	Some((&rest[..rest.len() - 2], &rest[rest.len() - 1..]))
}

/// An object anchor of `id` a hand leads with: { name, k, ch }.
pub struct Hold {
	pub name: String,
	pub k: String,
	pub ch: String,
}

/// The object anchors of `id` a hand leads with at frame channels c (weight >= 0.5).
pub fn holds_of(anchors: &Value, id: &str, c: &Value) -> Vec<Hold> {
	entries(c)
		.iter()
		.filter_map(|(ch, w)| {
			let (name, k) = anchor_w(ch)?;
			let a = get(anchors, name);
			let on = num(w).is_some_and(|w| w >= 0.5) && s(get(a, "kind")) == Some("object") && s(get(a, "object")) == Some(id);
			on.then(|| Hold { name: name.into(), k: k.into(), ch: ch.clone() })
		})
		.collect()
}

/// Absolute frames where a hand lets go of `id`: its release key, and each last frame at hold weight before an anchor
/// of it falls under 0.5.
fn let_go_frames(out: &dyn Out, id: &str, anchors: &Value) -> Vec<f64> {
	let f0 = out.f0();
	let mut at: Vec<f64> = Vec::new();
	let add = |at: &mut Vec<f64>, f: f64| {
		if !at.contains(&f) {
			at.push(f);
		}
	};
	if let Some(r) = num(get(get(get(out.spec(), "objects"), id), "release")).filter(|r| r.is_finite()) {
		add(&mut at, r);
	}
	let mut chs: Vec<String> = Vec::new();
	for fr in out.frames() {
		for (ch, _) in entries(&fr.c) {
			let ours = anchor_w(ch).is_some_and(|(name, _)| {
				let a = get(anchors, name);
				s(get(a, "kind")) == Some("object") && s(get(a, "object")) == Some(id)
			});
			if ours && !chs.contains(ch) {
				chs.push(ch.clone());
			}
		}
	}
	for ch in &chs {
		let mut held: Option<i64> = None;
		for (i, fr) in out.frames().iter().enumerate() {
			let w = num(get(&fr.c, ch)).unwrap_or(0.0);
			if w >= HOLD {
				held = Some(i as i64 + f0);
			} else if w < 0.5 {
				if let Some(h) = held.take() {
					add(&mut at, h as f64);
				}
			}
		}
	}
	at
}

pub fn held_drift_issues(sk: &Skeleton, out: &dyn Out) -> Vec<Issue> {
	let spec = out.spec();
	let anchors = get(spec, "anchors");
	let f0 = out.f0();
	let mut issues = Vec::new();
	let palm = |s: &Pose, k: &str| scale(add(s.p[sk.ix(&format!("{}HandIndex2", side_name(k)))], s.p[sk.ix(&format!("{}HandMiddle2", side_name(k)))]), 0.5);
	for (id, _) in entries(get(spec, "objects")) {
		let let_go = let_go_frames(out, id, anchors);
		let excused = |f: i64| let_go.iter().any(|l| f as f64 > *l && f as f64 <= l + LET_GO as f64);
		let mut prev: Option<V3> = None;
		for (i, fr) in out.frames().iter().enumerate() {
			let f = i as i64 + f0;
			let boxes = out.object_boxes_at(id, f).unwrap_or_default();
			let now = boxes.first().map(|b| b.pos);
			let moved = matches!((prev, now), (Some(p), Some(q)) if len(sub(q, p)) > MOVE);
			prev = now;
			if !moved || excused(f) {
				continue;
			}
			let s = &fr.s;
			let carrier = out.hand_of(id, f);
			let mut best = match &carrier {
				Some(k) => jm::max(0.0, jm::min_of(&boxes.iter().map(|b| sd_box(palm(s, k), b)).collect::<Vec<_>>())),
				None => f64::INFINITY,
			};
			for h in holds_of(anchors, id, &fr.c) {
				let mut diag = fr.diag.clone();
				if !is_obj(&diag) {
					diag = Value::Obj(Vec::new());
				}
				diag.set("frame", Value::Num(f as f64));
				let Ok(p) = out.resolve_anchor(&h.name, s, &diag, &fr.c) else { continue };
				best = jm::min_of(&[best, len(sub(palm(s, &h.k), p)), len(sub(s.p[sk.ix(&format!("{}Hand", side_name(&h.k)))], p))]);
			}
			if best.is_finite() && best > DRIFT {
				issues.push(Issue::new("HELD_OBJECT_DRIFT", format!("{id}: hand {} cm from it while it moves", jm::to_fixed(best * 100.0, 1)), i as i64, best, DRIFT));
			}
		}
	}
	issues
}

/// heldDriftHints.HELD_OBJECT_DRIFT: the object left the hand; where to key.
pub fn held_drift_hint(x: &Ctx, g: &Value) -> Option<Hint> {
	let subject = gs(g, "subject");
	let id = subject.split(':').next().unwrap_or("");
	let holds = holds_of(get(x.spec, "anchors"), id, &x.fr(gi(g, "worstFrame")).c);
	let hold = holds.first();
	let (first, last) = (ns(num(get(g, "first")).unwrap_or(f64::NAN)), ns(num(get(g, "last")).unwrap_or(f64::NAN)));
	let keep = match hold {
		Some(h) => format!("keep {} and armw_{} at 1 through f{first}-f{last}", h.ch, h.k),
		None => format!("put a hand on {id} through f{first}-f{last}"),
	};
	let cause = match hold {
		Some(h) => x.cause(&format!("armw_{}", h.k), gi(g, "worstFrame")),
		None => format!("objects.{id}.keys"),
	};
	Some(Hint { cause, hint: format!("{id} left the hand while it moves (f{first}-f{last}): {keep}, or carry {id} (prop + grab/release) so it follows the hand"), fix: None })
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn weight_channels() {
		assert_eq!(anchor_w("w_cup_top_l"), Some(("cup_top", "l")));
		assert_eq!(anchor_w("w_a_r"), Some(("a", "r")));
		assert_eq!(anchor_w("w__l"), None);
		assert_eq!(anchor_w("armw_l"), None);
		let anchors = cc_doc::json::parse(r#"{"cup":{"kind":"object","object":"mug"},"wall":{"kind":"world"}}"#).unwrap();
		let c = cc_doc::json::parse(r#"{"w_cup_l":1,"w_wall_r":1,"w_cup_r":0.2}"#).unwrap();
		let h = holds_of(&anchors, "mug", &c);
		assert_eq!(h.len(), 1);
		assert_eq!((h[0].name.as_str(), h[0].k.as_str(), h[0].ch.as_str()), ("cup", "l", "w_cup_l"));
	}
}
