//! Port of `src/view-ghosts.js` (97 lines at 251d40bb), lane screen-page. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Onion-skin ghosts: the viewer setting (transient like the View menu: never saved, never undone; here a value the
//! session holds instead of a module global) and the pure choices: which frames get a ghost and how each one looks.
//! `useGhostSettings` is React's subscription to the setting: the session reads `GhostStore::current` instead.
//! Not ported: `takeKeyFrames` of a take whose spec `use`s skills on a rig motion3 knows (`expandUse` is the motion3
//! skill expander, not in the kernel): it answers `Err` there.
#![allow(dead_code)]

use cc_doc::json::Value;

/// JS `GHOST_MODES`: off; step: every `step` frames; keys: the take spec's key frames nearest the playhead.
pub const GHOST_MODES: [&str; 3] = ["off", "step", "keys"];
/// JS `GHOST_COUNT` (min, max).
pub const GHOST_COUNT: (f64, f64) = (1.0, 6.0);
/// JS `GHOST_STEP` (min, max).
pub const GHOST_STEP: (f64, f64) = (1.0, 24.0);
/// JS `GHOST_COLORS`: past poses cool, future poses warm.
pub const GHOST_COLOR_BEFORE: &str = "#4d9cff";
pub const GHOST_COLOR_AFTER: &str = "#ff8a3d";
const NEAR_OPACITY: f64 = 0.46;
const FAR_OPACITY: f64 = 0.14;

/// A ghost setting (JS `{ mode, count, step }`).
#[derive(Debug, Clone, PartialEq)]
pub struct GhostSettings {
	pub mode: String,
	pub count: f64,
	pub step: f64,
}

/// JS `GHOST_DEFAULTS`.
pub fn ghost_defaults() -> GhostSettings {
	GhostSettings { mode: "off".into(), count: 3.0, step: 4.0 }
}

impl GhostSettings {
	pub fn to_value(&self) -> Value {
		Value::obj(vec![("mode", Value::str(self.mode.clone())), ("count", Value::Num(self.count)), ("step", Value::Num(self.step))])
	}
}

/// JS `Math.round` (half up, toward +infinity).
pub fn js_round(x: f64) -> f64 {
	if !x.is_finite() {
		return x;
	}
	let f = x.floor();
	if x - f >= 0.5 {
		f + 1.0
	} else {
		f
	}
}

/// JS `clampInt(value, { min, max }, fallback)`: `Number.isFinite(value)` holds only for a finite number.
fn clamp_int(value: Option<&Value>, (min, max): (f64, f64), fallback: f64) -> f64 {
	match value {
		Some(Value::Num(v)) if v.is_finite() => min.max(max.min(js_round(*v))),
		_ => fallback,
	}
}

/// JS `normalizeGhostSettings(patch, base)`: a full, valid setting from a partial one (unknown modes keep the base's).
pub fn normalize_ghost_settings(patch: &Value, base: &GhostSettings) -> GhostSettings {
	let mode = match patch.get("mode").and_then(Value::as_str) {
		Some(m) if GHOST_MODES.contains(&m) => m.to_string(),
		_ => base.mode.clone(),
	};
	GhostSettings { mode, count: clamp_int(patch.get("count"), GHOST_COUNT, base.count), step: clamp_int(patch.get("step"), GHOST_STEP, base.step) }
}

/// The viewer setting (the JS module's `current` and its setter).
#[derive(Debug, Clone)]
pub struct GhostStore {
	pub current: GhostSettings,
}

impl Default for GhostStore {
	fn default() -> Self {
		GhostStore { current: ghost_defaults() }
	}
}

impl GhostStore {
	/// JS `ghostSettings()`.
	pub fn ghost_settings(&self) -> &GhostSettings {
		&self.current
	}
	/// JS `setGhostSettings(patch)`: answers the setting now and whether it changed (the JS calls its listeners then).
	pub fn set_ghost_settings(&mut self, patch: &Value) -> (GhostSettings, bool) {
		let next = normalize_ghost_settings(patch, &self.current);
		if next == self.current {
			return (self.current.clone(), false);
		}
		self.current = next;
		(self.current.clone(), true)
	}
	/// JS `sheetGhostSettings()`: the viewport's setting while it is on, else 3 each side every 4 frames.
	pub fn sheet_ghost_settings(&self) -> GhostSettings {
		if self.current.mode == "off" {
			GhostSettings { mode: "step".into(), ..ghost_defaults() }
		} else {
			self.current.clone()
		}
	}
}

/// JS number to string as a template literal writes it.
fn js_text(n: f64) -> String {
	cc_doc::json::fmt_number(n)
}

/// JS `describeGhosts({ mode, count, step })`: one sentence for receipts and tooltips.
pub fn describe_ghosts(s: &GhostSettings) -> String {
	if s.mode == "off" {
		return "Ghosts off.".into();
	}
	let how = if s.mode == "keys" { "at the spec's key frames".to_string() } else { format!("every {} frame{}", js_text(s.step), if s.step == 1.0 { "" } else { "s" }) };
	format!("Ghosts: {} before and {} after the playhead, {}.", js_text(s.count), js_text(s.count), how)
}

/// One ghost (JS `{ f, side, rank }`).
#[derive(Debug, Clone, PartialEq)]
pub struct GhostEntry {
	pub f: f64,
	/// "before" or "after".
	pub side: &'static str,
	pub rank: f64,
}

impl GhostEntry {
	pub fn to_value(&self) -> Value {
		Value::obj(vec![("f", Value::Num(self.f)), ("side", Value::str(self.side)), ("rank", Value::Num(self.rank))])
	}
}

/// JS `ghostFrames({ frame, last, mode, count, step, keyFrames })`: the frames that get a ghost around `frame` within
/// 0..last; rank 1 is the nearest; the playhead's own frame never gets one.
pub fn ghost_frames(frame: f64, last: f64, mode: &str, count: f64, step: f64, key_frames: &[f64]) -> Vec<GhostEntry> {
	if mode == "off" || !(last >= 0.0) {
		return Vec::new();
	}
	let r = js_round(frame);
	let r = if r.is_nan() || r == 0.0 { 0.0 } else { r };
	let at = 0f64.max(last.min(r));
	let keys: Option<Vec<f64>> = (mode == "keys").then(|| {
		let mut seen: Vec<f64> = Vec::new();
		for k in key_frames {
			let v = js_round(*k);
			// a Set keeps one NaN and treats -0 as 0
			if !seen.iter().any(|s| *s == v || (s.is_nan() && v.is_nan())) {
				seen.push(v);
			}
		}
		let mut kept: Vec<f64> = seen.into_iter().filter(|f| *f >= 0.0 && *f <= last).collect();
		kept.sort_by(|x, y| x.partial_cmp(y).unwrap());
		kept
	});
	let before: Option<Vec<f64>> = keys.as_ref().map(|k| k.iter().copied().filter(|f| *f < at).rev().collect());
	let after: Option<Vec<f64>> = keys.as_ref().map(|k| k.iter().copied().filter(|f| *f > at).collect());
	let mut out = Vec::new();
	let mut rank = 1.0;
	while rank <= count {
		let early = match &before {
			Some(b) => b.get(rank as usize - 1).copied(),
			None => Some(at - rank * step),
		};
		let late = match &after {
			Some(a) => a.get(rank as usize - 1).copied(),
			None => Some(at + rank * step),
		};
		if let Some(e) = early.filter(|e| *e >= 0.0) {
			out.push(GhostEntry { f: e, side: "before", rank });
		}
		if let Some(l) = late.filter(|l| *l <= last) {
			out.push(GhostEntry { f: l, side: "after", rank });
		}
		rank += 1.0;
	}
	out
}

/// JS `ghostLook(side, rank, count)`: its side's hue, fading with its distance in time.
pub fn ghost_look(side: &str, rank: f64, count: f64) -> (&'static str, f64) {
	let t = if count > 1.0 { (rank - 1.0) / (count - 1.0) } else { 0.0 };
	let color = if side == "before" { GHOST_COLOR_BEFORE } else { GHOST_COLOR_AFTER };
	(color, crate::handles::object_patch::to_fixed(NEAR_OPACITY + (FAR_OPACITY - NEAR_OPACITY) * t, 3))
}

/// JS `takeKeyFrames(take, objects)`: the key frames of an installed take v3 (its spec's keys, the held-object keys
/// and each generator's start), rounded, once each, ascending; [] for anything else. A spec that `use`s skills on a
/// rig motion3 knows is expanded first in the JS (`expandUse`): not ported, answered `Err`.
pub fn take_key_frames(take: &Value) -> Result<Vec<f64>, &'static str> {
	if take.get("schema").and_then(Value::as_str) != Some("cozyclay.take.v3") {
		return Ok(Vec::new());
	}
	let Some(spec) = take.get("spec").filter(|s| truthy(s)) else { return Ok(Vec::new()) };
	if spec.get("use").and_then(Value::as_arr).is_some_and(|u| !u.is_empty()) && take.get("rig").and_then(Value::as_str).is_some_and(|r| !r.is_empty()) {
		return Err("view-ghosts.js takeKeyFrames: expandUse (motion3 skills) is not ported");
	}
	let f_of = |k: &Value, key: &str| -> Option<f64> { k.get(key).and_then(Value::as_f64).filter(|f| f.is_finite()) };
	let mut frames = Vec::new();
	for k in spec.get("keys").and_then(Value::as_arr).unwrap_or(&[]) {
		frames.extend(f_of(k, "f"));
	}
	if let Some(objects) = spec.get("objects").and_then(Value::as_obj) {
		for (_, o) in objects {
			for k in o.get("keys").and_then(Value::as_arr).unwrap_or(&[]) {
				frames.extend(f_of(k, "f"));
			}
		}
	}
	for g in spec.get("generators").and_then(Value::as_arr).unwrap_or(&[]) {
		frames.extend(f_of(g, "f0"));
	}
	let mut keys: Vec<f64> = Vec::new();
	for f in frames {
		let v = js_round(f);
		if !keys.contains(&v) {
			keys.push(v);
		}
	}
	keys.sort_by(|a, b| a.partial_cmp(b).unwrap());
	Ok(keys)
}

/// JS truthiness.
pub fn truthy(v: &Value) -> bool {
	match v {
		Value::Null => false,
		Value::Bool(b) => *b,
		Value::Num(n) => *n != 0.0 && !n.is_nan(),
		Value::Str(s) => !s.is_empty(),
		_ => true,
	}
}
