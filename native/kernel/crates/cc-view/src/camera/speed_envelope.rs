//! The part of `src/speed-envelope.js` (254 lines at 251d40bb) the rail dolly's schedule reads: `createTiming` and
//! `timingProgress` (a camera block's `dollyTiming`). Ported here for camera-follow.js; the editing functions
//! (`envelopeDrag`, `insertCut`, ...) are the panels'. The JS is the specification.

use cc_doc::json::Value;
use cc_doc::math;

pub const ENVELOPE_POINTS: usize = 24;

fn clamp(value: f64, min: f64, max: f64) -> f64 {
	max.min(min.max(value))
}
fn finite(value: Option<&Value>, fallback: f64) -> f64 {
	match value {
		Some(Value::Num(n)) if n.is_finite() => *n,
		_ => fallback,
	}
}

fn trapezoid_area(values: &[f64]) -> f64 {
	let mut area = 0.0;
	for i in 0..values.len().saturating_sub(1) {
		area += (values[i] + values[i + 1]) / 2.0;
	}
	area
}

fn envelope_value_at(envelope: &[f64], x: f64) -> f64 {
	let position = clamp(x, 0.0, 1.0) * (envelope.len() - 1) as f64;
	let index = ((envelope.len() - 2) as f64).min(math::floor(position));
	let fraction = position - index;
	let i = index as usize;
	envelope[i] * (1.0 - fraction) + envelope[i + 1] * fraction
}

fn resample(values: &[f64]) -> Vec<f64> {
	let n = ENVELOPE_POINTS;
	if values.is_empty() {
		return vec![1.0; n];
	}
	if values.len() == 1 {
		return vec![values[0]; n];
	}
	(0..n).map(|i| envelope_value_at(values, i as f64 / (n - 1) as f64)).collect()
}

fn normalize(values: &[f64]) -> Vec<f64> {
	let cleaned: Vec<f64> = values.iter().map(|v| 0f64.max(if v.is_finite() { *v } else { 0.0 })).collect();
	let mean = trapezoid_area(&cleaned) / (cleaned.len() - 1) as f64;
	if mean <= 1e-9 {
		return cleaned.iter().map(|_| 1.0).collect();
	}
	cleaned.iter().map(|v| v / mean).collect()
}

/// A speed curve: pinned cuts `(t, d)` and one envelope per room between them.
#[derive(Debug, Clone, PartialEq)]
pub struct Timing {
	pub cuts: Vec<(f64, f64)>,
	pub envelopes: Vec<Vec<f64>>,
}

/// JS `createTiming(value)`.
pub fn create_timing(value: &Value) -> Option<Timing> {
	if !matches!(value, Value::Obj(_)) {
		return None;
	}
	let mut cuts: Vec<(f64, f64)> = Vec::new();
	for raw in value.get("cuts").and_then(Value::as_arr).unwrap_or(&[]) {
		let t = finite(raw.get("t"), f64::NAN);
		let d = finite(raw.get("d"), f64::NAN);
		if !(t > 0.0 && t < 1.0 && d > 0.0 && d < 1.0) {
			continue;
		}
		if let Some(p) = cuts.last() {
			if t <= p.0 + 1e-6 || d <= p.1 + 1e-6 {
				continue;
			}
		}
		cuts.push((t, d));
	}
	let raw_envelopes = value.get("envelopes").and_then(Value::as_arr).unwrap_or(&[]);
	let mut envelopes = Vec::new();
	for i in 0..=cuts.len() {
		let raw: Vec<f64> = raw_envelopes.get(i).and_then(Value::as_arr).map(|a| a.iter().map(|v| finite(Some(v), 1.0)).collect()).unwrap_or_default();
		envelopes.push(normalize(&resample(if raw.len() >= 2 { &raw } else { &[1.0, 1.0] })));
	}
	Some(Timing { cuts, envelopes })
}

/// JS `timingIsFlat(timing)`.
pub fn timing_is_flat(timing: Option<&Timing>) -> bool {
	timing.is_none_or(|t| t.cuts.is_empty() && t.envelopes.iter().all(|e| e.iter().all(|v| (v - 1.0).abs() < 1e-6)))
}

fn envelope_prefix(envelope: &[f64], x: f64) -> f64 {
	let n = envelope.len();
	let total = trapezoid_area(envelope);
	if total <= 1e-9 {
		return clamp(x, 0.0, 1.0);
	}
	let position = clamp(x, 0.0, 1.0) * (n - 1) as f64;
	let index = ((n - 2) as f64).min(math::floor(position));
	let fraction = position - index;
	let index = index as usize;
	let mut area = 0.0;
	for i in 0..index {
		area += (envelope[i] + envelope[i + 1]) / 2.0;
	}
	let edge = envelope[index] * (1.0 - fraction) + envelope[index + 1] * fraction;
	area += ((envelope[index] + edge) / 2.0) * fraction;
	area / total
}

/// JS `timingProgress(timing, u)`: distance share at time share `u`; None is constant speed.
pub fn timing_progress(timing: Option<&Timing>, u: f64) -> f64 {
	let clamped = clamp(if u.is_finite() { u } else { 0.0 }, 0.0, 1.0);
	let Some(timing) = timing else { return clamped };
	let mut bounds = vec![(0.0, 0.0)];
	bounds.extend(timing.cuts.iter().copied());
	bounds.push((1.0, 1.0));
	let mut segment = 0;
	while segment < bounds.len() - 2 && clamped > bounds[segment + 1].0 {
		segment += 1;
	}
	let (a, b) = (bounds[segment], bounds[segment + 1]);
	let span = b.0 - a.0;
	let local = if span > 1e-9 { (clamped - a.0) / span } else { 1.0 };
	a.1 + (b.1 - a.1) * envelope_prefix(&timing.envelopes[segment], local)
}
