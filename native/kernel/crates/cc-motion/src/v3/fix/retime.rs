//! fix/retime.js. Retime (spec.fix.retime): where QA reports the motion too fast, the key intervals around it get
//! longer, borrowing the frames from the neighbouring key intervals of the same window (slower or held stretches get
//! shorter). Too fast means a one-frame pop, or a speed or acceleration limit the spec named in checks.limits
//! (qa/style.js speedExcess); a fast but smooth motion is style and keeps its speed. Each interval is stretched by its own
//! peak excess. The frame count and every key outside the windows stay where they are; the time map is kept on
//! out.timeMap so frame-range checks follow. Falling air runs (qa/flight-checks.js fallingRuns) are not retimed (#1124):
//! an air frame is never too fast, and no window reaches into the key interval that holds a run.

use cc_doc::Value;

use super::ext::{limits_with, Host};
use super::take::{n, obj, s, Key, Out, Piece, TimeMap};
use crate::math as jm;

const HEADROOM: f64 = 1.1;
const MIN_RATE: f64 = 0.35;
const PASSES: usize = 3;

/// What retime tells applyFixes (fix/index.js note): whether every pass re-timed as it would holding `bare` alone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Note {
	pub same: Option<bool>,
}

/// keysOf(out): the distinct key frames, ascending.
fn keys_of(keys: &[Key]) -> Vec<f64> {
	let mut out: Vec<f64> = vec![];
	for k in keys {
		if !out.iter().any(|x| *x == k.f || (x.is_nan() && k.f.is_nan())) {
			out.push(k.f);
		}
	}
	out.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
	out
}

/// `e[f] = 0` for f = from, from + 1, ... while f <= to: a fractional f names no element of the array (the JS sets a
/// property the array's readers never see).
fn zero(e: &mut [f64], from: f64, to: f64) {
	let mut f = from;
	while f <= to {
		if f.fract() == 0.0 && f >= 0.0 && (f as usize) < e.len() {
			e[f as usize] = 0.0;
		}
		f += 1.0;
	}
}

/// held(air, keyFrames, n): the key intervals [p, q] that hold each air run: the last key at or before a - 1 to the
/// first at or after b + 1, or the take's end where it cuts the run.
pub fn held(air: &[(i64, i64)], key_frames: &[f64], nf: usize) -> Vec<(f64, f64)> {
	air.iter()
		.map(|&(a, b)| {
			let mut lo = vec![0.0];
			lo.extend(key_frames.iter().copied().filter(|f| *f <= (a - 1) as f64));
			let mut hi = vec![nf as f64 - 1.0];
			hi.extend(key_frames.iter().copied().filter(|f| *f >= (b + 1) as f64));
			(jm::max_of(&lo), jm::min_of(&hi))
		})
		.collect()
}

/// excess(out, air, keyFrames, own, raw): e[i] = how many times too fast frame i is; 0 in an air run, and 0 where the
/// acceleration reads a velocity the held interval [p, q] of a run of `own` keeps: p+1..q+1.
pub fn excess(raw: &[f64], air: &[(i64, i64)], key_frames: &[f64], own: &[(i64, i64)]) -> Vec<f64> {
	let mut e = raw.to_vec();
	let nf = e.len();
	for &(a, b) in air {
		zero(&mut e, a as f64, b as f64);
	}
	for (p, q) in held(own, key_frames, nf) {
		zero(&mut e, p + 1.0, jm::min(nf as f64 - 1.0, q + 1.0));
	}
	e
}

/// `e.slice(x, y)` with JS's integer conversion of the bounds.
fn slice(e: &[f64], x: f64, y: f64) -> &[f64] {
	let at = |v: f64| -> usize {
		let t = jm::trunc(v);
		if t < 0.0 {
			((e.len() as f64) + t).max(0.0) as usize
		} else {
			(t as usize).min(e.len())
		}
	};
	let (a, b) = (at(x), at(y));
	if a >= b {
		&[]
	} else {
		&e[a..b]
	}
}

/// outside(wins, holds, e): windows cut where they reach into a held interval: the parts outside it that still hold a
/// too-fast frame.
pub fn outside(wins: Vec<(f64, f64)>, holds: &[(f64, f64)], e: &[f64]) -> Vec<(f64, f64)> {
	let mut out = wins;
	for &(p, q) in holds {
		out = out
			.into_iter()
			.flat_map(|(a, b)| if b <= p || a >= q { vec![(a, b)] } else { vec![(a, jm::min(b, p)), (jm::max(a, q), b)] })
			.filter(|&(x, y)| y - x >= 2.0 && slice(e, x + 1.0, y + 1.0).iter().any(|v| *v > 1.0))
			.collect();
	}
	out
}

/// windows(e, keyFrames, n): windows [a, b] (key frames) around each run of too-fast frames, merged where they overlap.
pub fn windows(e: &[f64], key_frames: &[f64], nf: usize) -> Vec<(f64, f64)> {
	let mut out: Vec<(f64, f64)> = vec![];
	let mut i = 1;
	while i < nf {
		if e[i] <= 1.0 {
			i += 1;
			continue;
		}
		let mut j = i;
		while j + 1 < nf && e[j + 1] > 1.0 {
			j += 1;
		}
		let w = jm::max(6.0, 2.0 * (j - i + 1) as f64);
		let mut lo = vec![0.0];
		lo.extend(key_frames.iter().copied().filter(|f| *f <= i as f64 - 1.0 - w));
		let mut hi = vec![nf as f64 - 1.0];
		hi.extend(key_frames.iter().copied().filter(|f| *f >= j as f64 + w));
		let (a, b) = (jm::max_of(&lo), jm::min_of(&hi));
		match out.last_mut() {
			Some(last) if a <= last.1 => last.1 = jm::max(last.1, b),
			_ => out.push((a, b)),
		}
		i = j + 1;
	}
	out
}

/// spread(e, cuts): new times for the breakpoints of a window, each interval scaled by max(peak excess, alpha).
pub fn spread(e: &[f64], cuts: &[f64]) -> (Vec<f64>, f64) {
	let total = cuts[cuts.len() - 1] - cuts[0];
	let segs: Vec<(f64, f64)> = (1..cuts.len())
		.map(|i| {
			let k = cuts[i];
			let mut m: f64 = 0.0;
			let mut f = jm::floor(cuts[i - 1]) + 1.0;
			while f <= jm::ceil(k) {
				let v = if f >= 0.0 && (f as usize) < e.len() { e[f as usize] } else { 0.0 };
				m = jm::max(m, v);
				f += 1.0;
			}
			(k - cuts[i - 1], HEADROOM * m)
		})
		.collect();
	let sum = |alpha: f64| segs.iter().fold(0.0, |acc, (l, need)| acc + l * jm::max(*need, alpha));
	let (mut lo, mut hi) = (MIN_RATE, 1.0);
	for _ in 0..40 {
		let mid = (lo + hi) / 2.0;
		if sum(mid) > total {
			hi = mid;
		} else {
			lo = mid;
		}
	}
	let dur: Vec<f64> = segs.iter().map(|(l, need)| l * jm::max(*need, lo)).collect();
	let scale = total / dur.iter().fold(0.0, |acc, d| acc + d);
	let mut t = vec![cuts[0]];
	for (i, d) in dur.iter().enumerate() {
		t.push(t[i] + d * scale);
	}
	let last = t.len() - 1;
	t[last] = cuts[cuts.len() - 1];
	let stretch = jm::max_of(&dur.iter().enumerate().map(|(i, d)| (d * scale) / segs[i].0).collect::<Vec<_>>());
	(t, stretch)
}

/// piecesOf(e, air, keyFrames, n): the windows' breakpoints and their new times, no window reaching into a held
/// interval of air.
pub fn pieces_of(e: &[f64], air: &[(i64, i64)], key_frames: &[f64], nf: usize) -> Vec<Piece> {
	let wins = if air.is_empty() { windows(e, key_frames, nf) } else { outside(windows(e, key_frames, nf), &held(air, key_frames, nf), e) };
	wins.into_iter()
		.map(|(a, b)| {
			let mut cuts = vec![a];
			cuts.extend(key_frames.iter().copied().filter(|f| *f > a && *f < b));
			cuts.push(b);
			let mut uniq: Vec<f64> = vec![];
			for c in cuts {
				if !uniq.contains(&c) {
					uniq.push(c);
				}
			}
			uniq.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
			let (t, stretch) = spread(e, &uniq);
			Piece { cuts: uniq, t, stretch }
		})
		.collect()
}

/// JSON.stringify(a) === JSON.stringify(b) for two piece lists (NaN reads null, as the JSON does).
fn same_pieces(a: &[Piece], b: &[Piece]) -> bool {
	let eq = |x: &[f64], y: &[f64]| x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p == q || (!p.is_finite() && !q.is_finite() && !(p.is_infinite() ^ q.is_infinite()) || (p.is_nan() && q.is_nan())));
	a.len() == b.len() && a.iter().zip(b).all(|(p, q)| eq(&p.cuts, &q.cuts) && eq(&p.t, &q.t) && eq(&[p.stretch], &[q.stretch]))
}

/// rawExcess(out): QA's too-fast reading of each frame (qa/style.js speedExcess, the spec's limits over QA's).
fn raw_excess<H: Host>(host: &H, out: &Out<H::X>) -> Vec<f64> {
	let lim = out.spec().get("checks").and_then(|c| c.get("limits"));
	host.speed_excess(out, lim, &limits_with(lim))
}

/// retime(out, engine, air, own, bare, note). air: the take's falling air runs, whose key intervals stay as keyed; own:
/// those of them excess reads as held. With `bare`, note.same says whether every pass re-timed as it would holding bare
/// alone.
pub fn retime<H: Host>(out: &mut Out<H::X>, engine: &mut H, air: &[(i64, i64)], own: &[(i64, i64)], bare: Option<&[(i64, i64)]>, note: &mut Note) -> Option<Value> {
	let nf = out.n();
	let mut maps: Vec<Vec<Piece>> = vec![];
	let mut segments = 0usize;
	let mut stretch: f64 = 1.0;
	note.same = Some(true);
	for _ in 0..PASSES {
		let key_frames = keys_of(&out.keys);
		let raw = raw_excess(engine, out);
		let e = excess(&raw, air, &key_frames, own);
		let pieces = pieces_of(&e, air, &key_frames, nf);
		if let Some(bare) = bare {
			if note.same == Some(true) {
				note.same = Some(same_pieces(&pieces_of(&excess(&raw, bare, &key_frames, &[]), bare, &key_frames, nf), &pieces));
			}
		}
		if pieces.is_empty() {
			break;
		}
		for r in &pieces {
			stretch = jm::max(stretch, r.stretch);
		}
		segments += pieces.len();
		let keys: Vec<Key> = out.keys.iter().map(|k| Key { f: super::take::map_pass(&pieces, k.f), ..k.clone() }).collect();
		maps.push(pieces);
		super::index::rebake(out, engine, keys);
		let all = engine.all(out);
		engine.solve(out, &all);
	}
	if maps.is_empty() {
		return None;
	}
	out.time_map = Some(TimeMap { passes: maps });
	let raw = raw_excess(engine, out);
	let left = excess(&raw, air, &keys_of(&out.keys), own).iter().filter(|x| **x > 1.0).count();
	Some(obj(vec![
		("windows", n(segments as f64)),
		("maxStretch", n(jm::round(stretch * 100.0) / 100.0)),
		("stillFast", n(left as f64)),
		("how", s("key intervals around speed spikes stretched")),
	]))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn windows_reach_the_keys_around_a_spike() {
		// a spike at f10 (e 2): w = 6, keys at 0, 3, 20, 30 -> [3, 20]
		let mut e = vec![0.0; 40];
		e[10] = 2.0;
		assert_eq!(windows(&e, &[0.0, 3.0, 20.0, 30.0], 40), vec![(3.0, 20.0)]);
		// two spikes whose windows overlap merge
		e[22] = 1.5;
		assert_eq!(windows(&e, &[0.0, 3.0, 20.0, 30.0], 40), vec![(3.0, 30.0)]);
	}

	#[test]
	fn spread_keeps_the_window_and_stretches_the_fast_interval() {
		let mut e = vec![0.0; 21];
		e[5] = 2.0;
		let (t, stretch) = spread(&e, &[0.0, 10.0, 20.0]);
		assert_eq!(t[0], 0.0);
		assert_eq!(t[2], 20.0);
		// the fast interval takes more frames than the slow one, the total stays
		assert!(t[1] > 10.0 && t[1] < 20.0, "{t:?}");
		assert!(stretch > 1.0);
	}

	#[test]
	fn held_and_excess_keep_air_runs_as_keyed() {
		let keys = [0.0, 4.0, 12.0, 20.0];
		assert_eq!(held(&[(6, 9)], &keys, 21), vec![(4.0, 12.0)]);
		let raw = vec![3.0; 21];
		let e = excess(&raw, &[(6, 9)], &keys, &[(6, 9)]);
		// the air frames and the held interval's p+1..q+1 read 0
		for f in 5..=13 {
			assert_eq!(e[f], 0.0, "f{f}");
		}
		assert_eq!(e[4], 3.0);
		assert_eq!(e[14], 3.0);
	}

	#[test]
	fn fractional_key_frames_zero_no_element() {
		let mut e = vec![1.0; 6];
		zero(&mut e, 1.5, 3.5);
		assert_eq!(e, vec![1.0; 6]);
	}
}
