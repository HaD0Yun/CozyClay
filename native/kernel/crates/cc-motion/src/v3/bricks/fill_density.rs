//! Port of src/motion3/bricks/fill-density.js: key density by span. Free motion is sparse and MotionBricks fills it;
//! hand/foot contact and flight are authored densely. The take's frames are classed from the compiled curve: contact (a
//! hand or foot on an anchor, or a goal / checks.contacts naming one, +-2 frames), flight (both feet more than 5 cm above
//! the lowest authored ankle for 4+ frames, +-2), else free. Notes name keys[n] like QA hints: KEYS_TOO_DENSE,
//! CONTACT_UNKEYED, FLIGHT_UNKEYED, HAND_COORDS_FREE (the words are the JS's).
use super::fill_spans::{floor_ankle, limb_contact, FLIGHT_MIN};
use super::fill_src::is_fill_key;
use super::{hypot, kf, kset, ntext, num, vec3, Baked};
use cc_doc::Value;

const PAD: f64 = 2.0;
const LIFT: f64 = 0.05;
const MOVE_MIN: f64 = 0.02;
const HELD_MAX: f64 = 12.0;
const FREE_MIN: f64 = 19.0;
const CONTACT_MAX: f64 = 8.0;
const ENTRY: f64 = 5.0;
const EXIT: f64 = 10.0;

/// A frame's class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
	Free,
	Flight,
	Contact,
}
impl Kind {
	pub fn word(self) -> &'static str {
		match self {
			Kind::Free => "free",
			Kind::Flight => "flight",
			Kind::Contact => "contact",
		}
	}
}

/// A run of frames of one class.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
	pub f0: usize,
	pub f1: usize,
	pub kind: Kind,
}

pub fn spans_val(spans: &[Span]) -> Value {
	Value::Arr(spans.iter().map(|s| Value::obj(vec![("f0", Value::Num(s.f0 as f64)), ("f1", Value::Num(s.f1 as f64)), ("kind", Value::str(s.kind.word()))])).collect())
}

fn range_of(at: Option<&Value>) -> Option<(f64, f64)> {
	match at {
		Some(Value::Arr(a)) => Some((a.first().map(num).unwrap_or(f64::NAN), a.get(1).map(num).unwrap_or(f64::NAN))),
		Some(Value::Num(n)) if n.is_finite() => Some((*n, *n)),
		_ => None,
	}
}

/// `/^w_.+_[lr]$/` (with `side`, only that side).
pub fn is_weight(ch: &str, side: Option<char>) -> bool {
	let Some(rest) = ch.strip_prefix("w_") else { return false };
	let b = rest.as_bytes();
	b.len() >= 3 && b[b.len() - 2] == b'_' && matches!(b[b.len() - 1], b'l' | b'r') && side.is_none_or(|s| b[b.len() - 1] == s as u8)
}

/// Sets every frame from a - PAD to b + PAD (inside the take) with `set`.
fn each(a: f64, b: f64, frames: usize, mut set: impl FnMut(usize)) {
	let mut f = (a - PAD).max(0.0);
	let hi = (frames as f64 - 1.0).min(b + PAD);
	while f <= hi {
		if f.fract() == 0.0 {
			set(f as usize);
		}
		f += 1.0;
	}
}

/// `classifySpans(spec, baked, frames)`: per-frame kinds (contact > flight > free) and their runs.
pub fn classify_spans(spec: &Value, baked: &Baked, frames: usize) -> (Vec<Kind>, Vec<Span>) {
	let mut kind = vec![Kind::Free; frames];
	let keys: Vec<Value> = super::keys_of(spec).into_iter().filter(|k| !is_fill_key(k)).collect();
	let floor = floor_ankle(&keys);
	if let Some(floor) = floor {
		let mut start: i64 = -1;
		for f in 0..=frames {
			let up = f < frames && baked.c("foot_l", f as f64, 1).is_some_and(|y| y > floor + LIFT) && baked.c("foot_r", f as f64, 1).is_some_and(|y| y > floor + LIFT);
			if up && start < 0 {
				start = f as i64;
			}
			if !up && start >= 0 {
				if (f as i64 - start) as f64 >= FLIGHT_MIN {
					each(start as f64, f as f64 - 1.0, frames, |i| {
						if kind[i] != Kind::Contact {
							kind[i] = Kind::Flight;
						}
					});
				}
				start = -1;
			}
		}
	}
	let mut contact: Vec<(f64, f64)> = Vec::new();
	for ch in baked.names() {
		if !is_weight(&ch, None) {
			continue;
		}
		for (f, v) in baked.0.get(&ch).and_then(Value::as_arr).unwrap_or(&[]).iter().enumerate() {
			if v.as_f64().is_some_and(|x| x > 0.5) {
				contact.push((f as f64, f as f64));
			}
		}
	}
	for goal in spec.get("goals").and_then(Value::as_arr).unwrap_or(&[]) {
		if let Some(r) = range_of(goal.get("at")) {
			let refs = Value::Arr(["near", "above", "still"].iter().map(|k| goal.get(k).cloned().unwrap_or(Value::Null)).collect());
			if limb_contact(Some(&refs), r.0, r.1, baked, floor) {
				contact.push(r);
			}
		}
	}
	for check in spec.get("checks").and_then(|c| c.get("contacts")).and_then(Value::as_arr).unwrap_or(&[]) {
		if let Some(r) = range_of(check.get("when")) {
			if limb_contact(check.get("point"), r.0, r.1, baked, floor) {
				contact.push(r);
			}
		}
	}
	for (a, b) in contact {
		each(a, b, frames, |i| kind[i] = Kind::Contact);
	}
	let mut spans: Vec<Span> = Vec::new();
	for (f, k) in kind.iter().enumerate() {
		match spans.last_mut() {
			Some(s) if s.kind == *k => s.f1 = f,
			_ => spans.push(Span { f0: f, f1: f, kind: *k }),
		}
	}
	(kind, spans)
}

/// How far a hand or foot target travels between frames a and b (m); a hand on an anchor the whole time counts as still.
fn effector_moves(baked: &Baked, a: f64, b: f64) -> f64 {
	let mut most = 0.0f64;
	for (ch, side) in [("hand_l", 'l'), ("hand_r", 'r'), ("foot_l", 'l'), ("foot_r", 'r')] {
		let Some(start) = baked.at(ch, a).filter(|v| !matches!(v, Value::Null)) else { continue };
		let held = ch.starts_with("hand")
			&& baked.names().iter().any(|w| {
				is_weight(w, Some(side)) && {
					let v = baked.0.get(w).and_then(Value::as_arr).unwrap_or(&[]);
					let (lo, hi) = (a.max(0.0) as usize, ((b + 1.0).max(0.0) as usize).min(v.len()));
					v.get(lo.min(hi)..hi).unwrap_or(&[]).iter().all(|x| num(x) > 0.5)
				}
			});
		if held {
			continue;
		}
		let s = vec3(start);
		let mut f = a;
		while f <= b {
			if let Some(p) = baked.at(ch, f) {
				let p = vec3(p);
				let d = hypot(&[p[0] - s[0], p[1] - s[1], p[2] - s[2]]);
				most = if d.is_nan() || most.is_nan() { f64::NAN } else { most.max(d) };
			}
			f += 1.0;
		}
	}
	most
}

/// `densityNotes(keys, kind, spans, baked)`: the density notes for the spec's keys (indices as stored: QA's keys[n]).
pub fn density_notes(keys: &[Value], kind: &[Kind], spans: &[Span], baked: &Baked) -> Vec<String> {
	let authored: Vec<(usize, &Value)> = keys.iter().enumerate().filter(|(_, k)| !is_fill_key(k)).collect();
	let mut notes = Vec::new();
	let name = |(i, k): &(usize, &Value)| format!("keys[{i}] f{}", ntext(kf(k)));
	let kind_at = |f: f64| if f >= 0.0 && f.fract() == 0.0 { kind.get(f as usize).copied() } else { None };
	for n in 1..authored.len() {
		let (a, b) = (authored[n - 1], authored[n]);
		let gap = kf(b.1) - kf(a.1);
		if !(gap > 0.0) {
			continue;
		}
		let (lo, hi) = (kf(a.1).max(0.0) as usize, ((kf(b.1) + 1.0).max(0.0) as usize).min(kind.len()));
		let inside: &[Kind] = kind.get(lo.min(hi)..hi).unwrap_or(&[]);
		if gap < FREE_MIN && inside.iter().all(|k| *k == Kind::Free) {
			notes.push(format!("KEYS_TOO_DENSE no room for the fill between {} and {} ({} frames; free motion keys every 19-24 frames, remove one)", name(&a), name(&b), ntext(gap)));
		}
		// across a plant (not only its +-2 padding), and only while a hand or foot MOVES there (> 2 cm)
		let across = inside.iter().filter(|k| **k == Kind::Contact).count() as f64 > 2.0 * PAD + 1.0;
		let moves = across && gap > CONTACT_MAX && effector_moves(baked, kf(a.1), kf(b.1)) > MOVE_MIN;
		if moves {
			notes.push(format!("CONTACT_UNKEYED {} and {} are {} frames apart while a hand or foot moves in a contact; key it at least every {} frames", name(&a), name(&b), ntext(gap), ntext(CONTACT_MAX)));
		} else if across && gap > HELD_MAX {
			notes.push(format!("CONTACT_UNKEYED {} and {} are {} frames apart across a held contact; repeat the held coordinates every 8-12 frames", name(&a), name(&b), ntext(gap)));
		}
	}
	let near = |f: f64| authored.iter().any(|(_, k)| (kf(k) - f).abs() <= PAD);
	let within = |lo: f64, hi: f64| authored.iter().any(|(_, k)| kf(k) >= lo && kf(k) <= hi);
	for span in spans.iter().filter(|s| s.kind == Kind::Flight) {
		let takeoff = span.f0 as f64 + PAD;
		let land = takeoff.max(span.f1 as f64 - PAD);
		let mut apex = takeoff;
		let y = |f: f64| baked.c("root", f, 1).unwrap_or(0.0);
		let mut f = takeoff;
		while f <= land {
			if y(f) > y(apex) {
				apex = f;
			}
			f += 1.0;
		}
		let mut missing = Vec::new();
		if !near(apex) {
			missing.push(format!("Apex (about f{})", ntext(apex)));
		}
		if !within(takeoff - ENTRY - 3.0, takeoff - 2.0) {
			missing.push(format!("Entry (about f{}, ~0.2 s before takeoff)", ntext(takeoff - ENTRY)));
		}
		if !within(land + EXIT - 4.0, land + EXIT + 4.0) {
			missing.push(format!("Exit (about f{}, ~0.4 s after landing)", ntext(land + EXIT)));
		}
		if !missing.is_empty() {
			notes.push(format!("FLIGHT_UNKEYED the jump f{}-f{} needs Entry, Apex and Exit keys; missing {}; write those poses", ntext(takeoff), ntext(land), missing.join(", ")));
		}
	}
	let free: Vec<String> = authored
		.iter()
		.filter(|(_, k)| kind_at(kf(k)) == Some(Kind::Free) && ["l", "r"].iter().any(|q| kset(k, &format!("hand_{q}")).is_some() && baked.n(&format!("armw_{q}"), kf(k)).is_some_and(|w| w > 0.5)))
		.map(|e| name(e))
		.collect();
	if !free.is_empty() {
		notes.push(format!("HAND_COORDS_FREE {}: hand coordinates in free motion; prefer FK (aswing/abend), or an anchor for a plant", free.join(", ")));
	}
	notes
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn classes_runs_and_notes() {
		// both feet 0.3 m up over frames 10..15: a flight padded by 2 frames
		let feet: Vec<String> = (0..30).map(|f| if (10..16).contains(&f) { "[0,0.4,0]".to_string() } else { "[0,0.087,0]".to_string() }).collect();
		let w: Vec<&str> = (0..30).map(|f| if f == 25 { "1" } else { "0" }).collect();
		let baked = parse(&format!(r#"{{"foot_l":[{0}],"foot_r":[{0}],"w_table_l":[{1}],"root":[{2}]}}"#, feet.join(","), w.join(","), (0..30).map(|f| format!("[0,{},0]", if f == 13 { 1.5 } else { 1.0 })).collect::<Vec<_>>().join(","))).unwrap();
		let spec = parse(r#"{"keys":[{"f":0,"set":{"foot_l":[0,0.087,0],"foot_r":[0,0.087,0]}},{"f":5,"set":{"yaw":0}},{"f":29,"set":{"yaw":0}}]}"#).unwrap();
		let b = Baked(&baked);
		let (kind, spans) = classify_spans(&spec, &b, 30);
		assert_eq!(kind[7], Kind::Free);
		assert_eq!(kind[8], Kind::Flight);
		assert_eq!(kind[17], Kind::Flight);
		assert_eq!(kind[23], Kind::Contact);
		assert_eq!(kind[27], Kind::Contact);
		assert_eq!(spans[1], Span { f0: 8, f1: 17, kind: Kind::Flight });
		let notes = density_notes(spec.get("keys").unwrap().as_arr().unwrap(), &kind, &spans, &b);
		assert!(notes[0].starts_with("KEYS_TOO_DENSE no room for the fill between keys[0] f0 and keys[1] f5 (5 frames;"), "{notes:?}");
		assert!(notes.iter().any(|n| n == "FLIGHT_UNKEYED the jump f10-f15 needs Entry, Apex and Exit keys; missing Apex (about f13); write those poses"), "{notes:?}");
		assert!(is_weight("w_table_l", Some('l')) && !is_weight("w_table_l", Some('r')) && !is_weight("w__l", None));
	}

	fn keys_at(fs: &[f64]) -> Vec<Value> {
		fs.iter().map(|f| parse(&format!(r#"{{"f":{f},"set":{{}}}}"#)).unwrap()).collect()
	}

	#[test]
	fn density_thresholds_as_the_js_test_had_them() {
		let empty = parse("{}").unwrap();
		let free = vec![Kind::Free; 40];
		let notes = density_notes(&keys_at(&[0.0, 10.0]), &free, &[], &Baked(&empty));
		assert!(notes[0].starts_with("KEYS_TOO_DENSE no room for the fill between keys[0] f0 and keys[1] f10"), "{notes:?}");
		assert_eq!(density_notes(&keys_at(&[0.0, 16.0]), &free, &[], &Baked(&empty)).len(), 1);
		assert_eq!(density_notes(&keys_at(&[0.0, 20.0]), &free, &[], &Baked(&empty)).len(), 0);
		// CONTACT_UNKEYED only while a hand or foot moves (> 2 cm) in a contact gap over 8 frames; an anchored hand is held
		let contact = vec![Kind::Contact; 40];
		let pts = |f: &dyn Fn(usize) -> String| (0..40).map(f).collect::<Vec<_>>().join(",");
		let still = format!(r#""hand_l":[{}],"hand_r":[{}]"#, pts(&|_| "[0.2,1,0.5]".into()), pts(&|_| "[-0.2,1,0.5]".into()));
		let moving_r = pts(&|f| format!("[-0.2,1,{}]", 0.5 + f as f64 * 0.01));
		let still_v = parse(&format!("{{{still}}}")).unwrap();
		let moving_v = parse(&format!(r#"{{"hand_l":[{}],"hand_r":[{moving_r}]}}"#, pts(&|_| "[0.2,1,0.5]".into()))).unwrap();
		let anchored_v = parse(&format!(r#"{{"hand_l":[{}],"hand_r":[{moving_r}],"w_bar_r":[{}]}}"#, pts(&|_| "[0.2,1,0.5]".into()), pts(&|_| "1".into()))).unwrap();
		let unkeyed = |b: &Value, gap: f64| density_notes(&keys_at(&[0.0, gap]), &contact, &[], &Baked(b)).iter().filter(|n| n.starts_with("CONTACT_UNKEYED")).count();
		assert_eq!([unkeyed(&still_v, 12.0), unkeyed(&still_v, 30.0), unkeyed(&moving_v, 10.0), unkeyed(&anchored_v, 12.0), unkeyed(&anchored_v, 30.0)], [0, 1, 1, 0, 1]);
		// HAND_COORDS_FREE names the free IK hand key only
		let mut kind = vec![Kind::Free; 20];
		kind.extend(vec![Kind::Contact; 20]);
		let ik = parse(&format!(r#"{{"armw_r":[{}],"armw_l":[{}]}}"#, pts(&|_| "1".into()), pts(&|_| "0".into()))).unwrap();
		let keys = parse(r#"[{"f":0,"set":{"hand_r":[-0.2,1,0.4]}},{"f":10,"set":{"hand_l":[0.2,1,0.4]}},{"f":24,"set":{"root":[0,0.9,0]}},{"f":30,"set":{"hand_r":[-0.2,1,0.4]}},{"f":39,"set":{"root":[0,0.9,0]}}]"#).unwrap();
		let free: Vec<String> = density_notes(keys.as_arr().unwrap(), &kind, &[], &Baked(&ik)).into_iter().filter(|n| n.starts_with("HAND_COORDS_FREE")).collect();
		assert_eq!(free.len(), 1);
		assert!(free[0].starts_with("HAND_COORDS_FREE keys[0] f0: hand coordinates in free motion; prefer FK"), "{free:?}");
	}
}
