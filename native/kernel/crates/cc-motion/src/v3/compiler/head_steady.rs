//! src/motion3/compiler/head-steady.js: while a walk runs the head keeps the gaze steadier than the trunk: the trunk's
//! quick sway is taken back by the head, a part of it and no more than LIMIT degrees, faded in and out over FADE frames,
//! never on a head axis the spec's own keys move during that walk.
use super::channels::{Baked, Key};
use crate::math as jm;

fn steady(axis: &str) -> f64 {
	match axis {
		"yaw" => 0.5,
		"pitch" => 0.2,
		_ => 0.7,
	}
}
fn limit(axis: &str) -> f64 {
	match axis {
		"yaw" => 4.0,
		"pitch" => 6.0,
		_ => 10.0,
	}
}
const WINDOW: usize = 33;
const FADE: f64 = 8.0;
const AXES: [&str; 3] = ["yaw", "pitch", "roll"];

/// \bwalk(To)?$ : the text ends in the word walk or walkTo.
fn ends_in_walk(tag: &str) -> bool {
	let head = if let Some(h) = tag.strip_suffix("walkTo") { h } else if let Some(h) = tag.strip_suffix("walk") { h } else { return false };
	head.chars().last().map(|c| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(true)
}
/// " start" | " step <n>" (| " end" with `end`) at the end of src: the rest before it.
fn walk_suffix(src: &str, end: bool) -> Option<&str> {
	if let Some(h) = src.strip_suffix(" start") {
		return Some(h);
	}
	if end {
		if let Some(h) = src.strip_suffix(" end") {
			return Some(h);
		}
	}
	let digits = src.bytes().rev().take_while(u8::is_ascii_digit).count();
	if digits > 0 {
		return src[..src.len() - digits].strip_suffix(" step ");
	}
	None
}
/// /\bwalk(To)? (start|step \d+)$/ (and |end with `end`): a key a walk wrote.
pub fn walk_tagged(src: &str, end: bool) -> bool {
	walk_suffix(src, end).is_some_and(ends_in_walk)
}

/// The walk spans in the keys, start to last step: [[f0, f1], ...].
pub fn walk_spans(keys: &[Key]) -> Vec<(f64, f64)> {
	let mut spans: Vec<(String, (f64, f64))> = Vec::new();
	for k in keys {
		let src = k.src.as_deref().unwrap_or("");
		let Some(tag) = walk_suffix(src, false) else { continue };
		if !ends_in_walk(tag) {
			continue;
		}
		match spans.iter_mut().find(|(t, _)| t == tag) {
			Some((_, s)) => *s = (jm::min(s.0, k.f), jm::max(s.1, k.f)),
			None => spans.push((tag.to_string(), (jm::min(f64::INFINITY, k.f), jm::max(f64::NEG_INFINITY, k.f)))),
		}
	}
	spans.into_iter().map(|(_, s)| s).filter(|(a, b)| b > a).collect()
}

fn moving_average(xs: &[f64], w: usize) -> Vec<f64> {
	let half = (w / 2) as i64;
	let n = xs.len() as i64;
	let at = |i: i64| xs[jm::max(0.0, jm::min((n - 1) as f64, i as f64)) as usize];
	(0..n)
		.map(|f| {
			let mut s = 0.0;
			for i in f - half..=f + half {
				s += at(i);
			}
			s / (2 * half + 1) as f64
		})
		.collect()
}

/// Adds the head's share of the trunk's sway to the baked head channels inside every walk (in place).
pub fn steady_head(baked: &mut Baked, keys: &[Key], frame_count: usize) {
	let spans = walk_spans(keys);
	if spans.is_empty() {
		return;
	}
	let series = |b: &Baked, name: &str| b.nums(name).unwrap_or_else(|| vec![0.0; frame_count]);
	for axis in AXES {
		let spine = series(baked, &format!("spine_{axis}"));
		let trunk: Vec<f64> = series(baked, axis).iter().enumerate().map(|(f, v)| v + spine[f]).collect();
		let mean = moving_average(&trunk, WINDOW);
		let mut head: Option<Vec<f64>> = None;
		for &(f0, f1) in &spans {
			let ch = format!("head_{axis}");
			let keyed = keys.iter().any(|k| k.f >= f0 && k.f <= f1 && k.set.get(&ch).is_some() && !walk_tagged(k.src.as_deref().unwrap_or(""), true));
			if keyed {
				continue;
			}
			let h = head.get_or_insert_with(|| series(baked, &ch));
			let mut f = jm::max(0.0, f0);
			while f <= jm::min(frame_count as f64 - 1.0, f1) {
				// a retimed key's fractional frame names no frame of the baked arrays: the JS writes past them
				if f.fract() != 0.0 {
					f += 1.0;
					continue;
				}
				let fi = f as usize;
				let fade = jm::min_of(&[1.0, (f - f0) / FADE, (f1 - f) / FADE]);
				let sway = jm::max(-limit(axis), jm::min(limit(axis), trunk[fi] - mean[fi]));
				h[fi] -= steady(axis) * sway * fade * fade * (3.0 - 2.0 * fade);
				f += 1.0;
			}
		}
		if let Some(h) = head {
			baked.set_nums(&format!("head_{axis}"), h);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::super::pose::Chans;
	use super::*;
	#[test]
	fn spans_of_walks() {
		let k = |f: f64, src: &str| Key::new(f, Chans::default(), Some(src.into()));
		let keys = vec![k(0.0, "generators[0] walk start"), k(30.0, "generators[0] walk step 2"), k(40.0, "generators[0] walk end"), k(5.0, "sidewalk start"), k(50.0, "use[1] walkTo step 1"), k(60.0, "use[1] walkTo start")];
		assert_eq!(walk_spans(&keys), vec![(0.0, 30.0), (50.0, 60.0)]);
		assert!(walk_tagged("use[1] walkTo end", true));
		assert!(!walk_tagged("use[1] walkTo end", false));
	}
}
