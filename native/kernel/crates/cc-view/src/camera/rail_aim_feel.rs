//! Port of `src/rail-aim-feel.js` (46 lines at 251d40bb), lane screen-camera: how a rail recording turns the head
//! (sensitivity in hundredths of a degree per pixel, smoothing in seconds). The JS is the specification. The stored
//! feel is the viewer's (`localStorage`): here it is read from the stored JSON value the caller passes.

use cc_doc::json::Value;
use cc_doc::math;

/// One bounded setting of the feel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bound {
	pub initial: f64,
	pub min: f64,
	pub max: f64,
	pub step: f64,
}

/// JS `RAIL_AIM_FEEL`.
pub const SENSITIVITY: Bound = Bound { initial: 7.0, min: 1.0, max: 40.0, step: 0.5 };
pub const SMOOTHING: Bound = Bound { initial: 0.2, min: 0.0, max: 1.0, step: 0.05 };

fn bounded(value: f64, b: Bound) -> f64 {
	if value.is_finite() {
		b.min.max(b.max.min(value))
	} else {
		b.initial
	}
}

/// JS `readRailAimFeel(storage)` over the stored value (`JSON.parse` of `cozyclay.railAimFeel`, Null when none):
/// `(sensitivity, smoothing)`.
pub fn read_rail_aim_feel(stored: &Value) -> (f64, f64) {
	let part = |k: &str, b: Bound| bounded(stored.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN), b);
	(part("sensitivity", SENSITIVITY), part("smoothing", SMOOTHING))
}

/// JS `aimRadiansPerPixel(feel)`.
pub fn aim_radians_per_pixel(sensitivity: f64) -> f64 {
	(bounded(sensitivity, SENSITIVITY) / 100.0) * (math::PI / 180.0)
}

/// JS `smoothAim(shown, target, seconds, smoothing)` on `(yaw, pitch)`.
pub fn smooth_aim(shown: (f64, f64), target: (f64, f64), seconds: f64, smoothing: f64) -> (f64, f64) {
	let weight = if smoothing > 0.0 { 1.0 - super::camera_follow::exp(-(0f64.max(seconds)) / smoothing) } else { 1.0 };
	(shown.0 + (target.0 - shown.0) * weight, shown.1 + (target.1 - shown.1) * weight)
}
