//! src/motion3/compiler/head-lead.js: when the trunk turns the head turns first, by the turn the trunk makes over the
//! next LEAD frames (no more than MAX degrees), inside every walk and around every fast turn of the trunk, faded in and
//! out, never where the spec's own keys move head_yaw during that span.
use super::channels::{Baked, Key};
use super::head_steady::{walk_spans, walk_tagged};
use super::vocab::stringify;
use crate::math as jm;

const MAX: f64 = 30.0;
const TURN: f64 = 0.3;
const FADE: f64 = 8.0;
const STRIDE: usize = 33;

/// NOT_A_LOOK: /\bwalk(To)? (start|step \d+|end)$|^use\[\d+\] exitCar$/
fn not_a_look(src: &str) -> bool {
	if walk_tagged(src, true) {
		return true;
	}
	if let Some(rest) = src.strip_prefix("use[") {
		let d = rest.bytes().take_while(u8::is_ascii_digit).count();
		return d > 0 && &rest[d..] == "] exitCar";
	}
	false
}

/// Inside a walk the trunk's heading, its sway each step taken out (the median over about a stride).
fn heading(trunk: &[f64], walks: &[(f64, f64)]) -> Vec<f64> {
	let mut out = trunk.to_vec();
	let half = (STRIDE / 2) as f64;
	let n = trunk.len() as f64;
	for &(f0, f1) in walks {
		let mut f = jm::max(0.0, f0);
		while f <= jm::min(n - 1.0, f1) {
			let a = jm::max(0.0, f - half) as usize;
			let b = jm::min(n, f + half + 1.0) as usize;
			let mut w: Vec<f64> = trunk[a..b].to_vec();
			// Array.prototype.sort with (a, b) => a - b
			w.sort_by(|x, y| (x - y).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
			let l = w.len();
			out[f as usize] = if l % 2 == 1 { w[(l - 1) / 2] } else { (w[l / 2 - 1] + w[l / 2]) / 2.0 };
			f += 1.0;
		}
	}
	out
}

/// Frame runs [f0, f1] where the trunk turns faster than TURN, widened by `before` and `after` frames.
fn turn_spans(trunk: &[f64], frame_count: usize, before: f64, after: f64) -> Vec<(f64, f64)> {
	let mut spans: Vec<(f64, f64)> = Vec::new();
	for f in 0..frame_count.saturating_sub(1) {
		if (trunk[f + 1] - trunk[f]).abs() <= TURN {
			continue;
		}
		let a = jm::max(0.0, f as f64 - before);
		let b = jm::min(frame_count as f64 - 1.0, f as f64 + 1.0 + after);
		match spans.last_mut() {
			Some(last) if a <= last.1 + 1.0 => last.1 = jm::max(last.1, b),
			_ => spans.push((a, b)),
		}
	}
	spans
}

/// Overlapping or touching spans joined.
fn merged(spans: &[(f64, f64)]) -> Vec<(f64, f64)> {
	let mut sorted = spans.to_vec();
	sorted.sort_by(|x, y| (x.0 - y.0).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	let mut out: Vec<(f64, f64)> = Vec::new();
	for (a, b) in sorted {
		match out.last_mut() {
			Some(last) if a <= last.1 + 1.0 => last.1 = jm::max(last.1, b),
			_ => out.push((a, b)),
		}
	}
	out
}

/// The keys outside walks that move head_yaw during [f0, f1]: those in it and the nearest on either side differ.
fn looked(keys: &[Key], f0: f64, f1: f64) -> bool {
	let mut looks: Vec<&Key> = keys.iter().filter(|k| k.set.get("head_yaw").is_some() && !not_a_look(k.src.as_deref().unwrap_or(""))).collect();
	looks.sort_by(|a, b| (a.f - b.f).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	let mut near: Vec<&Key> = Vec::new();
	if let Some(k) = looks.iter().filter(|k| k.f < f0).last() {
		near.push(k);
	}
	near.extend(looks.iter().filter(|k| k.f >= f0 && k.f <= f1));
	if let Some(k) = looks.iter().find(|k| k.f > f1) {
		near.push(k);
	}
	let json = |k: &Key| stringify(&k.set.get("head_yaw").unwrap().to_js());
	near.iter().any(|k| json(k) != json(near[0]))
}

/// Adds the turn the trunk makes over the next `lead` frames to the baked head yaw (in place); lead 0 is off.
pub fn lead_head(baked: &mut Baked, keys: &[Key], frame_count: usize, lead: f64) {
	if !(lead > 0.0) {
		return;
	}
	let zero = vec![0.0; frame_count];
	let yaw = baked.nums("yaw").unwrap_or_else(|| zero.clone());
	let spine = baked.nums("spine_yaw").unwrap_or_else(|| zero.clone());
	// a retime keeps its keys on fractional frames (fix/retime.js): the spans are frame indices
	let walks: Vec<(f64, f64)> = walk_spans(keys).into_iter().map(|(a, b)| (jm::ceil(a), jm::floor(b))).collect();
	let trunk = heading(&yaw.iter().enumerate().map(|(f, v)| v + spine[f]).collect::<Vec<_>>(), &walks);
	let at = |f: f64| trunk[jm::min(frame_count as f64 - 1.0, f) as usize];
	let mut all = walks.clone();
	all.extend(turn_spans(&trunk, frame_count, lead + FADE, FADE));
	let spans = merged(&all);
	let mut head: Option<Vec<f64>> = None;
	for (f0, f1) in spans {
		if looked(keys, f0, f1) {
			continue;
		}
		let h = head.get_or_insert_with(|| baked.nums("head_yaw").unwrap_or_else(|| zero.clone()));
		let mut f = jm::max(0.0, f0);
		while f <= jm::min(frame_count as f64 - 1.0, f1) {
			let fade = jm::min_of(&[1.0, (f - f0) / FADE, (f1 - f) / FADE]);
			let d = jm::max(-MAX, jm::min(MAX, at(f + lead) - trunk[f as usize]));
			h[f as usize] += d * fade * fade * (3.0 - 2.0 * fade);
			f += 1.0;
		}
	}
	if let Some(h) = head {
		baked.set_nums("head_yaw", h);
	}
}

#[cfg(test)]
mod tests {
	use super::super::channels::Key;
	use super::super::pose::{Ch, Chans};
	use super::*;
	#[test]
	fn the_head_leads_a_turn() {
		let mut b = Baked::default();
		let yaw: Vec<f64> = (0..60).map(|f| if f < 20 { 0.0 } else if f < 30 { (f - 20) as f64 * 9.0 } else { 90.0 }).collect();
		b.set_nums("yaw", yaw);
		let keys = vec![Key::new(0.0, Chans(vec![("yaw".into(), Ch::Num(0.0))]), Some("keys[0]".into()))];
		lead_head(&mut b, &keys, 60, 5.0);
		let h = b.nums("head_yaw").unwrap();
		assert!(h[20] > 10.0 && h[59].abs() < 1e-12);
		assert!(not_a_look("use[3] exitCar") && !not_a_look("use[3] exitCarX"));
	}
}
