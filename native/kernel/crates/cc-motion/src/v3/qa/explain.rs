//! qa/explain.js: actionable QA: every issue group gets a `cause` (the spec element most responsible: a key and
//! channel, an anchor, a fit, a generator step, a skill) and a `hint` (what to change, with a direction and an amount
//! in world metres or degrees, at a frame). Hints are derived from the geometry of the worst frame and from the keys
//! that bracket it. A hint function returns { cause, hint, fix? }; fix rides with the group for qa/patch.js.
use super::host::*;
use crate::math as jm;
use cc_doc::Value;

/// A group's number field as a frame (worstFrame, first, last).
pub fn gi(g: &Value, key: &str) -> i64 {
	num(get(g, key)).unwrap_or(f64::NAN) as i64
}
/// A group's text field ("" when none).
pub fn gs<'a>(g: &'a Value, key: &str) -> &'a str {
	s(get(g, key)).unwrap_or("")
}

/// One key of a channel: { f, src, step, fill }.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyRef {
	pub f: f64,
	pub src: String,
	pub step: bool,
	pub fill: bool,
}

/// What drives a hand at a frame: { label, ch, anchor?, fit? }.
#[derive(Clone, Debug, PartialEq)]
pub struct Driver {
	pub label: String,
	pub ch: String,
	pub anchor: Option<String>,
	pub fit: Option<usize>,
}

fn key_table(out: &dyn Out) -> Vec<(String, Vec<KeyRef>)> {
	let mut by_ch: Vec<(String, Vec<KeyRef>)> = Vec::new();
	for k in out.keys() {
		let step = get(k, "step");
		for (ch, _) in entries(get(k, "set")) {
			let in_step = match step {
				Value::Arr(a) => a.iter().any(|x| s(x) == Some(ch.as_str())),
				Value::Str(t) => t.contains(ch.as_str()),
				_ => false,
			};
			let r = KeyRef { f: num(get(k, "f")).unwrap_or(f64::NAN), src: s(get(k, "src")).map_or("keys".into(), String::from), step: in_step, fill: truthy(get(k, "fill")) };
			match by_ch.iter_mut().find(|(c, _)| c == ch) {
				Some((_, list)) => list.push(r),
				None => by_ch.push((ch.clone(), vec![r])),
			}
		}
	}
	for (_, list) in by_ch.iter_mut() {
		list.sort_by(|a, b| (a.f - b.f).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	}
	by_ch
}

/// The context every hint function reads (X): frames by absolute index, keys, drivers.
pub struct Ctx<'a> {
	pub sk: &'a Skeleton,
	pub out: &'a dyn Out,
	pub spec: &'a Value,
	table: Vec<(String, Vec<KeyRef>)>,
}

impl<'a> Ctx<'a> {
	pub fn new(sk: &'a Skeleton, out: &'a dyn Out, spec: &'a Value) -> Ctx<'a> {
		Ctx { sk, out, spec, table: key_table(out) }
	}
	/// X.I[name].
	pub fn i(&self, name: &str) -> usize {
		self.sk.ix(name)
	}
	/// X.rel(f): the frame index of absolute frame f, clamped to the take.
	pub fn rel(&self, f: i64) -> usize {
		let n = self.out.frames().len() as i64;
		(f - self.out.f0()).min(n - 1).max(0) as usize
	}
	/// X.fr(f): the frame at absolute f, clamped to the take.
	pub fn fr(&self, f: i64) -> &'a Frame {
		&self.out.frames()[self.rel(f)]
	}
	/// X.keys(ch): the keys of channel ch by frame.
	pub fn keys(&self, ch: &str) -> &[KeyRef] {
		self.table.iter().find(|(c, _)| c == ch).map_or(&[], |(_, l)| l.as_slice())
	}
	/// X.bracket(ch, f): the key at or before f and the one after it.
	pub fn bracket(&self, ch: &str, f: f64) -> (Option<&KeyRef>, Option<&KeyRef>) {
		let (mut prev, mut next) = (None, None);
		for k in self.keys(ch) {
			if k.f <= f {
				prev = Some(k);
			} else {
				next = Some(k);
				break;
			}
		}
		(prev, next)
	}
	/// X.cause(ch, f): "keys[12] f200 hand_r" when a key sits within 2 frames, else the two keys around f.
	pub fn cause(&self, ch: &str, f: i64) -> String {
		let fl = f as f64;
		let (prev, next) = self.bracket(ch, fl);
		let rf = |k: &KeyRef| ns(jm::round(k.f));
		match (prev, next) {
			(None, None) => format!("{ch} (not keyed)"),
			_ => {
				let near = prev.filter(|p| fl - p.f <= 2.0).or_else(|| next.filter(|n| n.f - fl <= 2.0));
				if let Some(k) = near {
					let fill = if k.fill { " (a MotionBricks fill key: patch the authored key at either end of this gap, or set fill: false; do not nudge fill keys by millimetres)" } else { "" };
					return format!("{} f{} {ch}{fill}", k.src, rf(k));
				}
				match (prev, next) {
					(Some(p), None) => format!("{ch} held since {} f{}", p.src, rf(p)),
					(None, Some(n)) => format!("{ch} before {} f{}", n.src, rf(n)),
					(Some(p), Some(n)) => format!("{ch} between {} f{} and {}f{}", p.src, rf(p), if n.src == p.src { String::new() } else { format!("{} ", n.src) }, rf(n)),
					_ => unreachable!(),
				}
			}
		}
	}
	/// X.hand(k, f): what drives hand k at frame f: an anchor weight, the hand target, or the FK arm.
	pub fn hand(&self, k: &str, f: i64) -> Driver {
		let c = &self.fr(f).c;
		if !num(get(c, &format!("armw_{k}"))).is_some_and(|w| w > 0.5) {
			return Driver { label: format!("arm {k} (FK: aswing_{k}/abend_{k}, or armw_{k} 1 and hand_{k})"), ch: format!("aswing_{k}"), anchor: None, fit: None };
		}
		let mut best: Option<(f64, String, String)> = None;
		for (ch, w) in entries(c) {
			let Some((anchor, side)) = super::held_drift::anchor_w(ch) else { continue };
			let Some(w) = num(w) else { continue };
			if side == k && w > 0.5 && best.as_ref().is_none_or(|b| w > b.0) {
				best = Some((w, anchor.to_string(), ch.clone()));
			}
		}
		let Some((_, anchor, ch)) = best else { return Driver { label: format!("hand_{k}"), ch: format!("hand_{k}"), anchor: None, fit: None } };
		let fit = arr(get(self.spec, "fits")).iter().position(|ft| s(get(ft, "anchor")) == Some(anchor.as_str()) && s(get(ft, "side")) == Some(k));
		Driver { label: format!("anchor {anchor}"), ch, anchor: Some(anchor), fit }
	}
}

/// The hint table: this half's hint functions, the rest the other tables answer (explain.js HINTS, later ones win).
fn hint_for(kind: &str, x: &Ctx, g: &Value) -> Option<Option<Hint>> {
	match kind {
		"COLLIDE" | "GROUND" => Some(super::hints_floor::floor_hint(kind, x, g)),
		"PERSON" | "CLEARANCE" | "FACE" | "BODY" | "SELF" | "OBJECT" | "BALANCE" => Some(super::hints_contact::contact_hint(kind, x, g)),
		"FINGER_ROM" | "FINGER_SELF" => Some(super::finger_checks::finger_hint(kind, x, g)),
		"HELD_OBJECT_DRIFT" => Some(super::held_drift::held_drift_hint(x, g)),
		"DROP" | "SPIN" => Some(super::flight_checks::flight_hint(kind, x, g)),
		_ => x.out.sibling_hint(kind, x, g),
	}
}

fn panic_text(e: &(dyn std::any::Any + Send)) -> String {
	e.downcast_ref::<&str>().map(|t| t.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown error".into())
}

/// Adds cause + hint (+ patch) to the first `limit` groups (default 16); user_spec is what patches address.
pub fn explain_groups(sk: &Skeleton, out: &dyn Out, spec: &Value, groups: Vec<Value>, limit: usize, user_spec: Option<&Value>) -> Vec<Value> {
	if groups.is_empty() {
		return groups;
	}
	let x = Ctx::new(sk, out, spec);
	let mut groups = groups;
	let mut fixes: Vec<Option<Value>> = vec![None; groups.len()];
	for (i, g) in groups.iter_mut().enumerate().take(limit) {
		let kind = gs(g, "kind").to_string();
		let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| hint_for(&kind, &x, g)));
		match got {
			Ok(Some(Some(r))) => {
				g.set("cause", Value::str(r.cause));
				g.set("hint", Value::str(r.hint));
				fixes[i] = r.fix;
			}
			Ok(_) => {}
			Err(e) => {
				g.set("cause", Value::str("unknown"));
				g.set("hint", Value::str(format!("no hint ({})", panic_text(&*e))));
			}
		}
	}
	out.attach_patches(groups, fixes, &x, user_spec)
}
