//! src/motion3/compiler/overlap.js: overlap (spec.flow.overlap, on by default). A change breaks along the chains one
//! link after another, one side of the body trails the other, and the arm's swing and bend overshoot and settle where
//! they stop; only the body's own swing moves, the channels that place it are untouched.
use super::channels::Pt;
use super::head_steady::walk_tagged;
use super::vocab::stringify;
use crate::js::JsVal;
use crate::math as jm;

fn link_delay(link: &str) -> f64 {
	match link {
		"spine" => 1.0,
		"chest" => 2.5,
		"head" => 3.5,
		"aswing" => 3.0,
		"abend" => 5.0,
		"wrist" => 9.5,
		_ => 0.0,
	}
}
/// A hand keeps its keyed time within CONTACT frames of a contact.
const CONTACT: f64 = 6.0;
const SNAP: f64 = 6.0;
const FULL: f64 = 24.0;
const SIDE: [f64; 2] = [1.5, 3.0];
/// How fast a delay may change, frames a frame.
pub const OVERLAP_SLOPE: f64 = 0.5;
const MOVE_SLOPE: f64 = 0.2;
const TRAIL_SLOPE: f64 = 0.15;
const SETTLE_FRAMES: f64 = 8.0;
const SETTLE_MIN: f64 = 6.0;
const SETTLE_FRAC: f64 = 0.08;
const SETTLE_MAX: f64 = 3.0;

fn sided<'a>(ch: &'a str) -> Option<&'a str> {
	ch.strip_suffix("_l").or_else(|| ch.strip_suffix("_r"))
}
/// /^(aswing|abend|wflex)_[lr]$/
fn settles(ch: &str) -> bool {
	matches!(sided(ch), Some("aswing" | "abend" | "wflex"))
}

/// OWN_TIMING: /^use\[\d+\] (?!standIdle$)|\bwalk(To)? (start|step \d+|end)$/ — a skill times its own motion.
pub fn own_timing_src(src: &str) -> bool {
	if let Some(rest) = src.strip_prefix("use[") {
		let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
		if digits > 0 {
			if let Some(after) = rest[digits..].strip_prefix("] ") {
				if after != "standIdle" {
					return true;
				}
			}
		}
	}
	walk_tagged(src, true)
}
pub fn own_timing(p: Option<&Pt>) -> bool {
	p.is_some_and(|p| own_timing_src(p.src.as_deref().unwrap_or("")))
}

/// The chain link a channel moves, or None (a placement channel, or one overlap leaves alone).
fn link_of(ch: &str) -> Option<&'static str> {
	for base in ["spine", "chest", "head"] {
		if let Some(rest) = ch.strip_prefix(base).and_then(|r| r.strip_prefix('_')) {
			if matches!(rest, "yaw" | "pitch" | "roll") {
				return Some(match base {
					"spine" => "spine",
					"chest" => "chest",
					_ => "head",
				});
			}
		}
	}
	match sided(ch)? {
		"aswing" => Some("aswing"),
		"abend" => Some("abend"),
		"wflex" | "wtwist" => Some("wrist"),
		"hand" | "armw" | "elbow" => Some("hand"),
		_ => None,
	}
}

/// FNV-1a of a text's UTF-16 units, as Math.imul computes it.
pub fn fnv(text: &str) -> u32 {
	let mut h: u32 = 2166136261;
	for u in text.encode_utf16() {
		h = (h ^ u as u32).wrapping_mul(16777619);
	}
	h
}
/// One mulberry32 step on state a (already advanced): a number in [0, 1).
pub fn mulberry(a: u32) -> f64 {
	let mut t = (a ^ (a >> 15)).wrapping_mul(a | 1);
	t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
	(t ^ (t >> 14)) as f64 / 4294967296.0
}

/// text -> a number in [-1, 1) (FNV-1a hash, then one mulberry32 step).
fn unit(text: &str) -> f64 {
	mulberry(fnv(text)) * 2.0 - 1.0
}

/// A delay a key at a time, eased between keys: { max, at(q) }.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
	x: Vec<f64>,
	lam: Vec<f64>,
	pub max: f64,
}
impl Curve {
	pub fn at(&self, q: f64) -> f64 {
		let (x, lam, n) = (&self.x, &self.lam, self.x.len());
		if q <= x[0] {
			return lam[0];
		}
		if q >= x[n - 1] {
			return lam[n - 1];
		}
		let mut i = 0;
		while q > x[i + 1] {
			i += 1;
		}
		lam[i] + ((lam[i + 1] - lam[i]) * (q - x[i])) / (x[i + 1] - x[i])
	}
}

fn delay_curve(x: Vec<f64>, mut lam: Vec<f64>, slope: impl Fn(usize) -> f64) -> Option<Curve> {
	let n = x.len();
	for i in 1..n {
		lam[i] = jm::min(lam[i], lam[i - 1] + slope(i - 1));
	}
	for i in (0..n.saturating_sub(1)).rev() {
		lam[i] = jm::min(lam[i], lam[i + 1] + slope(i));
	}
	if !lam.iter().any(|v| *v > 0.0) {
		return None;
	}
	let max = jm::max_of(&lam);
	Some(Curve { x, lam, max })
}

/// gap[g] < 2 for a frame g the gap covers (a fractional or outside frame reads undefined: false).
fn near_ik(gap: &[f64], g: Option<f64>) -> bool {
	match g {
		Some(g) if g >= 0.0 && g.fract() == 0.0 && (g as usize) < gap.len() => gap[g as usize] < 2.0,
		_ => false,
	}
}

/// The delay (frames) of a link at each frame, on top of its side's trail, or None (overlap.js overlapDelay).
pub fn overlap_delay(ch: &str, pts: &[Pt], scale: f64, _seed: &str, gap: Option<&[f64]>) -> Option<Curve> {
	let link = link_of(ch)?;
	if link_delay(link) == 0.0 || !(scale > 0.0) || pts.len() < 2 {
		return None;
	}
	let x: Vec<f64> = pts.iter().map(|p| p.f).collect();
	let n = x.len();
	let lam: Vec<f64> = (0..n)
		.map(|i| {
			let f = x[i];
			let near = gap.is_some_and(|g| [if i > 0 { Some(x[i - 1]) } else { None }, Some(f), x.get(i + 1).copied()].iter().any(|v| near_ik(g, *v)));
			if own_timing(pts.get(i)) || own_timing(pts.get(i + 1)) || near {
				return 0.0;
			}
			link_delay(link) * jm::min(1.0, (if i < n - 1 { x[i + 1] - f } else { FULL }) / FULL) * scale
		})
		.collect();
	// `===`: equal numbers (NaN never), and an array or object only as the same one (never, between two keys)
	let same = |i: usize| matches!((&pts[i].value, &pts[i + 1].value), (super::pose::Ch::Num(a), super::pose::Ch::Num(b)) if a == b);
	delay_curve(x.clone(), lam, |i| (if same(i) { OVERLAP_SLOPE } else { MOVE_SLOPE }) * (x[i + 1] - x[i]))
}

/// One arm channel's keys for sideTrail, its IK weight's list marked `weight`.
pub struct TrailList<'a> {
	pub pts: &'a [Pt],
	pub weight: bool,
}

fn json_of(v: &super::pose::Ch) -> Option<String> {
	stringify(&v.to_js())
}

/// One side's trail: the whole arm of that side runs this many frames late (overlap.js sideTrail).
pub fn side_trail(channels: &[TrailList], side: &str, scale: f64, seed: &str, gap: Option<&[f64]>) -> Option<Curve> {
	let mut by_frame: Vec<(f64, &Pt)> = Vec::new();
	let mut moves: Vec<(f64, f64, bool)> = Vec::new();
	for list in channels {
		for p in list.pts {
			match by_frame.iter_mut().find(|(f, _)| *f == p.f) {
				Some(slot) => {
					if own_timing(Some(p)) {
						slot.1 = p;
					}
				}
				None => by_frame.push((p.f, p)),
			}
		}
		for i in 1..list.pts.len() {
			if json_of(&list.pts[i - 1].value) != json_of(&list.pts[i].value) {
				moves.push((list.pts[i - 1].f, list.pts[i].f, list.weight));
			}
		}
	}
	let mut key_frames: Vec<&Pt> = by_frame.into_iter().map(|(_, p)| p).collect();
	key_frames.sort_by(|a, b| a.f.partial_cmp(&b.f).unwrap_or(std::cmp::Ordering::Equal));
	if !(scale > 0.0) || key_frames.len() < 2 {
		return None;
	}
	let x: Vec<f64> = key_frames.iter().map(|p| p.f).collect();
	let n = x.len();
	let lam: Vec<f64> = (0..n)
		.map(|i| {
			let f = x[i];
			let near = gap.is_some_and(|g| [if i > 0 { Some(x[i - 1]) } else { None }, Some(f), x.get(i + 1).copied()].iter().any(|v| near_ik(g, *v)));
			// the take starts on its keys
			if f == 0.0 || own_timing(key_frames.get(i).copied()) || own_timing(key_frames.get(i + 1).copied()) || near {
				return 0.0;
			}
			let u = unit(&format!("{seed}|{}", jm::num_str(f)));
			let short = jm::min(if i < n - 1 { x[i + 1] - f } else { FULL }, if i > 0 { f - x[i - 1] } else { FULL });
			if (if u < 0.0 { "l" } else { "r" }) != side || short < SNAP {
				return 0.0;
			}
			jm::min(SIDE[0] + (SIDE[1] - SIDE[0]) * u.abs(), short / 3.0) * jm::min(1.0, scale)
		})
		.collect();
	let across = |i: usize| moves.iter().filter(|m| m.0 < x[i + 1] && m.1 > x[i]).cloned().collect::<Vec<_>>();
	delay_curve(x.clone(), lam, |i| {
		let a = across(i);
		(if a.is_empty() { OVERLAP_SLOPE } else if a.iter().any(|m| m.2) { 0.0 } else { TRAIL_SLOPE }) * (x[i + 1] - x[i])
	})
}

fn hump(u: f64) -> f64 {
	if u <= 0.0 || u >= 1.0 {
		0.0
	} else {
		64.0 * jm::pow(u * (1.0 - u), 3.0)
	}
}

/// The distal swing's follow-through bumps: (start, span, amplitude) each.
#[derive(Clone, Debug, PartialEq)]
pub struct Bump(Vec<(f64, f64, f64)>);
impl Bump {
	pub fn at(&self, t: f64) -> f64 {
		let mut v = 0.0;
		for (a, s, amp) in &self.0 {
			v += amp * hump((t - a) / s);
		}
		v
	}
}

/// The distal swing's follow-through (overlap.js settleBump), or None.
pub fn settle_bump(ch: &str, pts: &[Pt], y: &[f64], scale: f64, end: f64, clear: &dyn Fn(f64, f64) -> bool) -> Option<Bump> {
	if !settles(ch) || !(scale > 0.0) {
		return None;
	}
	let x: Vec<f64> = pts.iter().map(|p| p.f).collect();
	let mut bumps = Vec::new();
	for i in 1..x.len() {
		let d = y[i] - y[i - 1];
		let next = x.get(i + 1).copied();
		if d.abs() < 1.0 || own_timing(pts.get(i)) || own_timing(pts.get(i - 1)) || (next.is_some() && y[i + 1] != y[i]) {
			continue;
		}
		let s = jm::min_of(&[SETTLE_FRAMES, 0.5 * (x[i] - x[i - 1]), next.map(|n| 0.5 * (n - x[i])).unwrap_or(f64::INFINITY)]);
		// a shorter settle is a smaller one
		let mut a = jm::sign(d) * jm::min(SETTLE_MAX * jm::pow(s / SETTLE_FRAMES, 2.0), SETTLE_FRAC * d.abs()) * jm::min(1.0, scale);
		if ch.starts_with("abend") && y[i] + a < 0.0 {
			a = jm::min(0.0, -y[i]);
		}
		// the take ends on its last value: a bump that would run past the end is left out
		if s >= SETTLE_MIN && a.abs() > 1e-3 && x[i] + 0.75 * s <= end && clear(x[i] - s / 4.0, x[i] + 0.75 * s) {
			bumps.push((x[i] - s / 4.0, s, a));
		}
	}
	if bumps.is_empty() {
		None
	} else {
		Some(Bump(bumps))
	}
}

/// Per frame, how many frames away the nearest frame is on which any of these IK weights is on (Infinity: none).
pub fn ik_gap(weights: &[Vec<f64>], frame_count: usize) -> Vec<f64> {
	let on = |f: usize| weights.iter().any(|w| w.get(f).is_some_and(|v| *v > 1e-3));
	let mut gap = vec![f64::INFINITY; frame_count];
	let mut last = f64::NEG_INFINITY;
	for (f, g) in gap.iter_mut().enumerate() {
		if on(f) {
			last = f as f64;
		}
		*g = f as f64 - last;
	}
	let mut next = f64::INFINITY;
	for f in (0..frame_count).rev() {
		if on(f) {
			next = f as f64;
		}
		gap[f] = jm::min(gap[f], next - f as f64);
	}
	gap
}

/// Per side, the frames its hand works on something, from the spec (overlap.js handBusy): [l, r] spans.
pub fn hand_busy(spec: &JsVal) -> [Vec<(f64, f64)>; 2] {
	let mut out: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
	let end = jm::round(spec.get("frames").num().unwrap_or(if spec.get("frames").is_nullish() { 0.0 } else { f64::NAN }));
	let finite = |v: &JsVal| v.num().filter(|x| x.is_finite());
	if let JsVal::Obj(objs) = spec.get("objects") {
		for (_, o) in objs.iter() {
			let k = spec.get("props").get(&prop_key(o.get("prop"))).get("hand");
			let slot = match k.str() {
				Some("l") => 0,
				Some("r") => 1,
				_ => continue,
			};
			if let Some(grab) = finite(o.get("grab")) {
				out[slot].push((grab, finite(o.get("release")).unwrap_or(end)));
			}
		}
	}
	if let Some(goals) = spec.get("goals").arr() {
		for g in goals {
			let Some(at) = g.get("at").arr() else { continue };
			if at.is_empty() {
				continue;
			}
			let puts = ["near", "above", "still"].iter().any(|k| !matches!(g.get(k), JsVal::Undef));
			let hand = stringify(g).is_some_and(|s| s.to_lowercase().contains("hand"));
			if puts && hand {
				let a = at[0].num().unwrap_or(f64::NAN);
				let b = at[at.len() - 1].num().unwrap_or(f64::NAN);
				out[0].push((a, b));
				out[1].push((a, b));
			}
		}
	}
	out
}

/// A property key as JS makes one of a value (`obj[v]`).
pub fn prop_key(v: &JsVal) -> String {
	match v {
		JsVal::Str(s) => s.clone(),
		JsVal::Num(x) => jm::num_str(*x),
		JsVal::Undef => "undefined".into(),
		JsVal::Null => "null".into(),
		JsVal::Bool(b) => b.to_string(),
		_ => "[object Object]".into(),
	}
}

/// Per frame, how far a hand is from its contacts (handBusy spans and its own anchor weights), less CONTACT.
pub fn contact_gap(spans: &[(f64, f64)], weights: &[Vec<f64>], frame_count: usize) -> Vec<f64> {
	let mut busy = vec![0.0; frame_count];
	for &(a, b) in spans {
		let lo = jm::max(0.0, jm::floor(a));
		let hi = jm::min(frame_count as f64 - 1.0, jm::ceil(b));
		let mut f = lo;
		while f <= hi {
			busy[f as usize] = 1.0;
			f += 1.0;
		}
	}
	for w in weights {
		for f in 0..frame_count {
			if w.get(f).is_some_and(|v| *v > 1e-3) {
				busy[f] = 1.0;
			}
		}
	}
	ik_gap(&[busy], frame_count).into_iter().map(|g| jm::max(0.0, g - CONTACT)).collect()
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn hashes_and_tags() {
		// values from the JS: unit("a|10") and FNV-1a of "abc"
		assert_eq!(fnv("abc"), 0x1a47e90b);
		assert!(own_timing_src("use[2] flip"));
		assert!(!own_timing_src("use[2] standIdle"));
		assert!(own_timing_src("generators[0] walk step 3"));
		assert!(own_timing_src("use[1] walkTo end"));
		assert!(!own_timing_src("keys[3]"));
		assert!(!own_timing_src("sidewalk step 3"));
		let g = ik_gap(&[vec![0.0, 0.0, 1.0, 0.0]], 4);
		assert_eq!(g, vec![2.0, 1.0, 0.0, 1.0]);
		assert_eq!(link_of("chest_yaw"), Some("chest"));
		assert_eq!(link_of("wtwist_l"), Some("wrist"));
		assert_eq!(link_of("foot_l"), None);
		assert_eq!(hump(0.5), 1.0);
	}
}
