//! Port of `src/domains/motion/motion-range-pin-rules.js` (28 lines at 7ce50923), lane pose-take: a range pin's
//! state on the IK state, the frames a draft pin would overwrite, an overlapping pin, and the overlap message. With it
//! the page's locale choice `ko(english, korean, chinese)` (src/locale.js) the lane's texts are picked by.
use super::motion3_take_edit::js;
use crate::trace::{self, Call, Res, TVal};
use std::sync::atomic::{AtomicU8, Ordering};

static LOCALE: AtomicU8 = AtomicU8::new(0);

/// The page's locale ("en", "ko" or "zh"; locale.js LOCALE): the language `ko` picks.
pub fn set_locale(locale: &str) {
	LOCALE.store(
		match locale {
			"ko" => 1,
			"zh" => 2,
			_ => 0,
		},
		Ordering::Relaxed,
	);
}

/// locale.js `ko(en, koText, zhText)`: the text of the page's locale (English unless Korean or Chinese was chosen).
pub fn ko(en: &str, ko_text: &str, zh_text: &str) -> String {
	match LOCALE.load(Ordering::Relaxed) {
		1 => ko_text,
		2 => zh_text,
		_ => en,
	}
	.to_string()
}

/// motion/range-pin.js `rangePinTracks(pin)` (lane pose-drag): the recorded answer under a trace check.
fn range_pin_tracks(pin: &TVal) -> Vec<TVal> {
	let tracks = trace::answer("motion/range-pin.js#rangePinTracks").unwrap_or_else(|| super::motion_range_pin::range_pin_tracks(pin));
	js::arr(&tracks).to_vec()
}

fn map_get<'a>(map: &'a TVal, key: &TVal) -> Option<&'a TVal> {
	match map {
		TVal::Map(e) => e.iter().find(|(k, _)| k == key).map(|(_, v)| v),
		_ => None,
	}
}

/// `ensureRangePinState(state)`: the state with `pins` and `pinResiduals` made Maps when they are not.
pub fn ensure_range_pin_state(state: &TVal) -> TVal {
	let mut out = state.clone();
	ensure_range_pin_state_in(&mut out);
	out
}

/// `ensureRangePinState(state)` in place.
pub fn ensure_range_pin_state_in(state: &mut TVal) {
	if !state.truthy() {
		return;
	}
	if !matches!(state.get("pins"), TVal::Map(_)) {
		js::set(state, "pins", TVal::Map(Vec::new()));
	}
	if !matches!(state.get("pinResiduals"), TVal::Map(_)) {
		js::set(state, "pinResiduals", TVal::Map(Vec::new()));
	}
}

/// `rangePinConflictFrames(draft, state)`: the frames inside the draft's range where one of its tracks holds a key of
/// another pin or none.
pub fn range_pin_conflict_frames(draft: &TVal, state: &TVal) -> TVal {
	TVal::Arr(conflict_frames(draft, state).into_iter().map(TVal::Num).collect())
}
fn conflict_frames(draft: &TVal, state: &TVal) -> Vec<f64> {
	let (start, end) = (draft.get("startFrame"), draft.get("endFrame"));
	if !js::is_int(start) || !js::is_int(end) || end.num() < start.num() {
		return Vec::new();
	}
	let tracks = range_pin_tracks(draft);
	let mut conflicts = Vec::new();
	let mut frame = start.num();
	while frame <= end.num() {
		let entry = map_get(state.get("keys"), &TVal::Num(frame));
		if tracks.iter().any(|track| entry.and_then(|e| map_get(e, track)).is_some_and(|key| key.truthy() && key.get("pin") != draft.get("id"))) {
			conflicts.push(frame);
		}
		frame += 1.0;
	}
	conflicts
}

/// `overlappingRangePin(draft, state)`: another pin on one of the draft's tracks whose range meets the draft's
/// (undefined without one).
pub fn overlapping_range_pin(draft: &TVal, state: &TVal) -> TVal {
	let mut state = state.clone();
	ensure_range_pin_state_in(&mut state);
	overlapping(draft, &state).unwrap_or(TVal::Undef)
}
fn overlapping(draft: &TVal, state: &TVal) -> Option<TVal> {
	let pins: Vec<TVal> = match state.get("pins") {
		TVal::Map(e) => e.iter().map(|(_, p)| p.clone()).collect(),
		_ => Vec::new(),
	};
	pins.into_iter().find(|pin| {
		pin.get("id") != draft.get("id") && {
			let mine = range_pin_tracks(pin);
			mine.iter().any(|t| range_pin_tracks(draft).contains(t))
		} && {
			// Math.max / Math.min: a NaN (a frame not set) gives NaN, which meets nothing
			let (a, b) = (pin.get("startFrame").num(), draft.get("startFrame").num());
			let (c, d) = (pin.get("endFrame").num(), draft.get("endFrame").num());
			let start = if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) };
			let end = if c.is_nan() || d.is_nan() { f64::NAN } else { c.min(d) };
			start <= end
		}
	})
}

/// `sameValues(a, b)`: the same value, or arrays of the same values (Object.is).
fn same_values(a: &TVal, b: &TVal) -> bool {
	let is = |x: &TVal, y: &TVal| match (x, y) {
		(TVal::Num(p), TVal::Num(q)) => (p == q && p.is_sign_negative() == q.is_sign_negative()) || (p.is_nan() && q.is_nan()),
		_ => x == y,
	};
	a == b || matches!((a, b), (TVal::Arr(x), TVal::Arr(y)) if x.len() == y.len() && x.iter().zip(y).all(|(p, q)| is(p, q)))
}

/// `sameRangePinPreview(a, b)`: two Pin previews show the same thing (the panel re-previews after every frame commit,
/// and an unchanged one must not re-render). The JS compares the draft by identity; here by value.
pub fn same_range_pin_preview(a: &TVal, b: &TVal) -> TVal {
	TVal::Bool(a.truthy() && b.truthy() && a.get("draft") == b.get("draft") && a.get("track") == b.get("track") && a.get("overlapError") == b.get("overlapError") && same_values(a.get("target"), b.get("target")) && same_values(a.get("conflictFrames"), b.get("conflictFrames")))
}

/// `rangePinOverlapMessage(pin)`: the refusal text an overlapping pin gives ("" without one).
pub fn range_pin_overlap_message(pin: &TVal) -> TVal {
	TVal::Str(overlap_message(pin))
}
fn overlap_message(pin: &TVal) -> String {
	if !pin.truthy() {
		return String::new();
	}
	let (s, e) = (js::text(pin.get("startFrame")), js::text(pin.get("endFrame")));
	ko(
		&format!("A required body or limb track already has an overlapping pin ({s}–{e})."),
		&format!("필요한 몸통 또는 팔다리 파츠에 겹치는 고정이 있어요 ({s}–{e})."),
		&format!("所需的身体或肢体轨道已有重叠的固定（{s}–{e}）。"),
	)
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[("ensureRangePinState", |c: &mut Call| -> Res<TVal> {
	if let Some(state) = c.args.get_mut(0) {
		ensure_range_pin_state_in(state);
	}
	Ok(c.arg(0).clone())
})];
