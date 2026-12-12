//! Port of `src/draft-ghost.js` (52 lines at 251d40bb), lane screen-page. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! The agent's latest motion draft as one translucent figure: whether it shows, at what opacity and frame, and the
//! viewer's on/off setting (a value the session holds instead of a module global; `useDraftGhostShown` is React's
//! subscription to it). Not ported: `draftLabel` (the label's text goes through the page's locale and qa-label.js:
//! panel text, PORT-screen.md).
#![allow(dead_code)]

use cc_doc::json::Value;

/// JS `DRAFT_GHOST_COLOR`: teal, apart from the onion skin's blue (before) and orange (after).
pub const DRAFT_GHOST_COLOR: &str = "#2fc79a";

/// JS `DRAFT_GHOST_OPACITY`.
pub const DRAFT_GHOST_OPACITY: f64 = 0.42;

/// JS `DRAFT_GHOST_FADE_MS`.
pub const DRAFT_GHOST_FADE_MS: f64 = 1200.0;

/// JS `DRAFT_GHOST_STALE_MS`.
pub const DRAFT_GHOST_STALE_MS: f64 = 10.0 * 60_000.0;

/// JS `{ shown, opacity, frame }`.
#[derive(Debug, Clone, PartialEq)]
pub struct DraftGhostState {
	pub shown: bool,
	pub opacity: f64,
	pub frame: f64,
}

const HIDDEN: DraftGhostState = DraftGhostState { shown: false, opacity: 0.0, frame: 0.0 };

impl DraftGhostState {
	pub fn to_value(&self) -> Value {
		Value::obj(vec![("shown", Value::Bool(self.shown)), ("opacity", Value::Num(self.opacity)), ("frame", Value::Num(self.frame))])
	}
}

fn num(v: Option<&Value>) -> Option<f64> {
	v.and_then(Value::as_f64)
}

/// JS truthiness of a field.
fn truthy(v: Option<&Value>) -> bool {
	v.is_some_and(crate::page::view_ghosts::truthy)
}

/// JS `x % y` for numbers.
fn js_rem(x: f64, y: f64) -> f64 {
	x % y
}

/// JS `draftGhostState(draft, now)`: a draft whose take is a take v3 shows at DRAFT_GHOST_OPACITY while it is not
/// installed and its agent work is open; an installed one fades out over DRAFT_GHOST_FADE_MS from its arrival, an
/// ended one from its end, and one older than DRAFT_GHOST_STALE_MS is gone. frame loops over the take at its fps from
/// draft.at (ms, as now).
pub fn draft_ghost_state(draft: &Value, now: f64) -> DraftGhostState {
	let Some(take) = draft.get("take") else { return HIDDEN };
	if take.get("schema").and_then(Value::as_str) != Some("cozyclay.take.v3") {
		return HIDDEN;
	}
	let frame_count = num(take.get("frameCount"));
	if !frame_count.is_some_and(|n| n > 0.0) {
		return HIDDEN;
	}
	let frame_count = frame_count.unwrap();
	// `draft.at ?? now`: null and a missing field read as now; any other value as a number
	let at = match draft.get("at") {
		None | Some(Value::Null) => now,
		Some(v) => v.as_f64().unwrap_or(f64::NAN),
	};
	let age = 0f64.max(now - at);
	let age = if (now - at).is_nan() { f64::NAN } else { age };
	let fps = match num(take.get("fps")) {
		Some(f) if f > 0.0 => f,
		_ => 24.0,
	};
	let ended = num(draft.get("ended")).filter(|e| e.is_finite());
	let fading = if truthy(draft.get("installed")) {
		Some(age)
	} else if let Some(e) = ended {
		Some(0f64.max(now - e))
	} else if age > DRAFT_GHOST_STALE_MS {
		Some(f64::INFINITY)
	} else {
		None
	};
	let opacity = match fading {
		None => DRAFT_GHOST_OPACITY,
		Some(f) => DRAFT_GHOST_OPACITY * (1.0 - f / DRAFT_GHOST_FADE_MS),
	};
	if !(opacity > 0.01) {
		return HIDDEN;
	}
	let frame = js_rem(cc_doc::math::floor((age / 1000.0) * fps), frame_count);
	DraftGhostState { shown: true, opacity: crate::handles::object_patch::to_fixed(opacity, 3), frame }
}

/// The viewer's on/off setting (JS `shown`, default on).
#[derive(Debug, Clone)]
pub struct DraftGhostShown {
	pub shown: bool,
}

impl Default for DraftGhostShown {
	fn default() -> Self {
		DraftGhostShown { shown: true }
	}
}

impl DraftGhostShown {
	/// JS `draftGhostShown()`.
	pub fn draft_ghost_shown(&self) -> bool {
		self.shown
	}
	/// JS `setDraftGhostShown(value)`: the setting now (JS `!!value`).
	pub fn set_draft_ghost_shown(&mut self, value: &Value) -> bool {
		self.shown = crate::page::view_ghosts::truthy(value);
		self.shown
	}
}
