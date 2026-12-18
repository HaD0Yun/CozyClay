//! Port of `src/speed-envelope.js` (254 lines at 251d40bb): `createTiming` and `timingProgress` (the rail dolly's
//! schedule, a camera block's `dollyTiming`), and since lane page-math the editing half the timeline's speed panel
//! calls (`flatTiming`, `timingIsFlat` over a stored value, `envelopeDrag`, `insertCut`, `removeCut`). The JS is the
//! specification; the page's glue is `src/kernel/page-math.js`.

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

/// A cut may not land nearer than this (normalized time) to another pin.
pub const CUT_MIN_GAP: f64 = 0.02;

fn js_max(a: f64, b: f64) -> f64 {
	super::three_math::js_max(a, b)
}

/// JS `flatTiming()`: one segment, constant speed.
pub fn flat_timing() -> Timing {
	Timing { cuts: Vec::new(), envelopes: vec![vec![1.0; ENVELOPE_POINTS]] }
}

/// A timing as the page holds it (what `createTiming` or an edit answered), read as it is: no healing. An object
/// whose parts the JS would trip on (envelopes fewer than its cuts plus one, an envelope of fewer than two values, a
/// cut without numbers) is an error, as the JS throws or answers NaN there.
pub fn timing_from_value(value: &Value) -> Result<Timing, String> {
	let cuts = value.get("cuts").and_then(Value::as_arr).ok_or("a timing needs its cuts (an array)")?;
	let envelopes = value.get("envelopes").and_then(Value::as_arr).ok_or("a timing needs its envelopes (an array)")?;
	let num = |v: Option<&Value>| v.and_then(Value::as_f64).ok_or("a timing's cut and envelope values are numbers");
	let cuts = cuts.iter().map(|c| Ok((num(c.get("t"))?, num(c.get("d"))?))).collect::<Result<Vec<_>, &str>>()?;
	let envelopes = envelopes
		.iter()
		.map(|e| {
			let values = e.as_arr().ok_or("a timing's envelope is an array")?;
			if values.len() < 2 {
				return Err("a timing's envelope has two or more values");
			}
			values.iter().map(|v| num(Some(v))).collect::<Result<Vec<_>, _>>()
		})
		.collect::<Result<Vec<_>, &str>>()?;
	if envelopes.len() < cuts.len() + 1 {
		return Err("a timing has one envelope more than it has cuts".into());
	}
	Ok(Timing { cuts, envelopes })
}

/// A timing as the JS writes it: `{ cuts: [{ t, d }], envelopes: [[...]] }`.
pub fn timing_value(timing: &Timing) -> Value {
	Value::obj(vec![
		("cuts", Value::Arr(timing.cuts.iter().map(|(t, d)| Value::obj(vec![("t", Value::Num(*t)), ("d", Value::Num(*d))])).collect())),
		("envelopes", Value::Arr(timing.envelopes.iter().map(|e| Value::Arr(e.iter().map(|v| Value::Num(*v)).collect())).collect())),
	])
}

/// JS `envelopeDrag(envelope, at, targetValue, radius)`: a cosine bump around `at` moves the touched values toward
/// `target`, the rest is rescaled so the area (the distance) is kept.
pub fn envelope_drag(envelope: &[f64], at: f64, target_value: f64, radius: f64) -> Vec<f64> {
	let n = envelope.len();
	let target = js_max(0.0, if target_value.is_finite() { target_value } else { 0.0 });
	let center = clamp(if at.is_finite() { at } else { 0.0 }, 0.0, 1.0);
	let plateau = radius / 3.0;
	let weights: Vec<f64> = (0..n)
		.map(|i| {
			let distance = (i as f64 / (n as f64 - 1.0) - center).abs();
			if distance <= plateau {
				1.0
			} else if distance >= radius {
				0.0
			} else {
				0.5 * (1.0 + math::cos(((distance - plateau) / (radius - plateau)) * math::PI))
			}
		})
		.collect();
	let mut next: Vec<f64> = envelope.iter().enumerate().map(|(i, v)| js_max(0.0, v * (1.0 - weights[i]) + target * weights[i])).collect();
	let weight_of = |i: usize| if i == 0 || i == n - 1 { 0.5 } else { 1.0 };
	let target_area = n as f64 - 1.0;
	let (mut bump_area, mut rest_area) = (0.0, 0.0);
	for i in 0..n {
		if weights[i] > 1e-9 {
			bump_area += weight_of(i) * next[i];
		} else {
			rest_area += weight_of(i) * next[i];
		}
	}
	if rest_area > 1e-9 {
		let scale = js_max(0.0, (target_area - bump_area) / rest_area);
		for i in 0..n {
			if weights[i] <= 1e-9 {
				next[i] *= scale;
			}
		}
		if target_area - bump_area < 0.0 {
			let fit = target_area / bump_area;
			for i in 0..n {
				if weights[i] > 1e-9 {
					next[i] *= fit;
				}
			}
		}
	} else if bump_area > 1e-9 {
		let fit = target_area / bump_area;
		for v in next.iter_mut() {
			*v *= fit;
		}
	} else {
		return vec![1.0; n];
	}
	next
}

fn sample_slice(envelope: &[f64], x0: f64, x1: f64) -> Vec<f64> {
	(0..ENVELOPE_POINTS).map(|i| envelope_value_at(envelope, x0 + (x1 - x0) * (i as f64 / (ENVELOPE_POINTS - 1) as f64))).collect()
}

/// JS `insertCut(timing, u)`: the timing with a pin at time `u` where the motion already is, or None where the JS
/// hands the timing back unchanged (within CUT_MIN_GAP of a pin or an end, or no distance to pin there).
pub fn insert_cut(timing: Option<&Timing>, u: f64) -> Option<Timing> {
	let flat = flat_timing();
	let base = timing.unwrap_or(&flat);
	let t = u;
	if !(t > CUT_MIN_GAP && t < 1.0 - CUT_MIN_GAP) {
		return None;
	}
	if base.cuts.iter().any(|c| (c.0 - t).abs() < CUT_MIN_GAP) {
		return None;
	}
	let d = timing_progress(Some(base), t);
	if !(d > 1e-6 && d < 1.0 - 1e-6) {
		return None;
	}
	let mut segment = 0;
	while segment < base.cuts.len() && t > base.cuts[segment].0 {
		segment += 1;
	}
	let a = if segment == 0 { 0.0 } else { base.cuts[segment - 1].0 };
	let b = if segment == base.cuts.len() { 1.0 } else { base.cuts[segment].0 };
	let local = (t - a) / (b - a);
	let envelope = &base.envelopes[segment];
	let mut cuts = base.cuts.clone();
	cuts.insert(segment, (t, d));
	let mut envelopes: Vec<Vec<f64>> = base.envelopes[..segment].to_vec();
	envelopes.push(normalize(&sample_slice(envelope, 0.0, local)));
	envelopes.push(normalize(&sample_slice(envelope, local, 1.0)));
	envelopes.extend(base.envelopes[segment + 1..].iter().cloned());
	Some(Timing { cuts, envelopes })
}

/// JS `removeCut(timing, index)`: the two rooms around cut `index` merged, or None where the JS hands the timing
/// back (no such cut).
pub fn remove_cut(timing: &Timing, index: usize) -> Option<Timing> {
	if index >= timing.cuts.len() {
		return None;
	}
	let mut bounds = vec![(0.0, 0.0)];
	bounds.extend(timing.cuts.iter().copied());
	bounds.push((1.0, 1.0));
	let (a, cut, b) = (bounds[index], bounds[index + 1], bounds[index + 2]);
	let left_duration = (cut.0 - a.0) / (b.0 - a.0);
	let left_share = (cut.1 - a.1) / (b.1 - a.1);
	let right_duration = 1.0 - left_duration;
	let right_share = 1.0 - left_share;
	let (left, right) = (&timing.envelopes[index], &timing.envelopes[index + 1]);
	let merged: Vec<f64> = (0..ENVELOPE_POINTS)
		.map(|i| {
			let x = i as f64 / (ENVELOPE_POINTS - 1) as f64;
			if x <= left_duration {
				envelope_value_at(left, if left_duration > 1e-9 { x / left_duration } else { 0.0 }) * (left_share / js_max(1e-9, left_duration))
			} else {
				envelope_value_at(right, if right_duration > 1e-9 { (x - left_duration) / right_duration } else { 0.0 }) * (right_share / js_max(1e-9, right_duration))
			}
		})
		.collect();
	let mut cuts = timing.cuts.clone();
	cuts.remove(index);
	let mut envelopes: Vec<Vec<f64>> = timing.envelopes[..index].to_vec();
	envelopes.push(normalize(&merged));
	envelopes.extend(timing.envelopes[index + 2..].iter().cloned());
	Some(Timing { cuts, envelopes })
}

#[cfg(test)]
mod edit_tests {
	use super::*;

	fn area(e: &[f64]) -> f64 {
		trapezoid_area(e)
	}

	#[test]
	fn drag_keeps_the_area_and_sets_the_grabbed_value() {
		let flat = vec![1.0; ENVELOPE_POINTS];
		let next = envelope_drag(&flat, 0.5, 2.0, 0.18);
		assert!((area(&next) - 23.0).abs() < 1e-9);
		// the value under the pointer (inside the plateau) is the dragged one
		let i = (0.5f64 * 23.0).round() as usize;
		assert!((next[i] - 2.0).abs() < 1e-9);
		// a drag to zero everywhere heals flat
		assert_eq!(envelope_drag(&[0.0, 0.0, 0.0], 0.5, 0.0, 2.0), vec![1.0; 3]);
	}

	#[test]
	fn cut_pins_where_the_motion_is_and_remove_merges() {
		let flat = flat_timing();
		let cut = insert_cut(None, 0.25).unwrap();
		assert_eq!(cut.cuts.len(), 1);
		assert!((cut.cuts[0].1 - 0.25).abs() < 1e-12);
		assert_eq!(cut.envelopes.len(), 2);
		// a cut changes nothing: progress is the same everywhere
		for k in 0..=20 {
			let u = k as f64 / 20.0;
			assert!((timing_progress(Some(&cut), u) - timing_progress(Some(&flat), u)).abs() < 1e-9);
		}
		// refused near an end or another cut
		assert!(insert_cut(None, 0.01).is_none());
		assert!(insert_cut(Some(&cut), 0.26).is_none());
		let merged = remove_cut(&cut, 0).unwrap();
		assert!(merged.cuts.is_empty());
		assert!(timing_is_flat(Some(&merged)));
		assert!(remove_cut(&cut, 1).is_none());
	}

	#[test]
	fn reads_a_held_timing_as_it_is() {
		let v = timing_value(&flat_timing());
		assert_eq!(timing_from_value(&v).unwrap(), flat_timing());
		let bad = cc_doc::json::parse(r#"{"cuts":[{"t":0.5,"d":0.5}],"envelopes":[[1,1]]}"#).unwrap();
		assert!(timing_from_value(&bad).is_err());
	}
}
