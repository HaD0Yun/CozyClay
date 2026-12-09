//! qa/motion-life.js. Measured, not judged (output.observations.life): how mechanical a take reads. Six cheap readings
//! over the baked frames and the keys the agent wrote, one linear pass each, warnings only (never a QA group, never
//! qa.ok):
//!   sync   outside walks, the frame each body part (CHAINS) starts and stops moving (its activity, below, past START
//!          of its usual level after a hold); the starts (stops) of several parts close together are one transition,
//!          synchronous where most of them go within +-1 frame. A body does not do that: the pelvis or a hand leads and
//!          the trunk, head and arms follow a few frames later. score = the share of transitions that are synchronous.
//!   keys   the gaps between the agent's key frames (per channel and all channels as one): their coefficient of
//!          variation (cv, 0 = an even grid) and the share of keys on a half second. Keys on a beat move every pose at
//!          one tempo; keys on the extremes do not.
//!   jerk   the third difference of each CHAINS joint's position (m/s^3): its 95th percentile on the frames the body
//!          moves, and spike frames, where a joint goes past SPIKE times its level (and JERK_FLOOR): the acceleration
//!          snaps there, a seam between two keys' curves (a landing too); warned past twice that.
//!   twin   outside walks (the hips over WALK_SPEED) and jumps (no foot still), in WINDOW-frame windows: the
//!          correlation of the left and right limb's bend speeds (elbow and shoulder; knee and hip). Over TWIN both
//!          sides do the same thing on the same frames. score = the share of windows that twin.
//!   dead   runs of a second or more with no joint moving over DEAD m a frame outside a still goal: a statue (idle
//!          false, or a pose held where the idle layer stays off).
//!   lead   where the pelvis turns (its heading spans LEAD_TURN degrees or more: more than a walk's sway), the lag
//!          (frames, -LAG..LAG) that best correlates the head's world yaw change with the pelvis's: positive, the head
//!          turns first (a person's leads by about 5 frames at 24 fps, flow.headLead); [lag, correlation], or null
//!          without a turn. Read only, never warned.
//! Activity is a part's own motion: the turn (deg/frame) of its local rotation, and for the hips their world turn or
//! travel (cm/frame), so a hand carried by its arm does not count as moving.
//! Why: compiled takes pass QA and still read mechanical (every part starts and stops on one frame, keys every 12
//! frames, both arms twinned), and nothing in the answer said so.
use super::seam_b::{cm, entries, ix, items, nn, ns, num, Frame, JsVal, Out, Pose, Sk};
use crate::math as jm;

const CHAINS: [&str; 16] = ["Hips", "Spine", "Spine2", "Head", "LeftArm", "RightArm", "LeftForeArm", "RightForeArm", "LeftHand", "RightHand", "LeftUpLeg", "RightUpLeg", "LeftLeg", "RightLeg", "LeftFoot", "RightFoot"];
/// A part moves above MOVE deg (cm) a frame; holds are HOLD frames or more under it; START of a part's usual level
/// starts it.
const MOVE: f64 = 0.25;
const HOLD: i64 = 3;
const START: f64 = 0.2;
/// sync: events GAP frames or less apart are one transition; synchronous when SYNC_MIN parts and SYNC_SHARE of its
/// parts go within +-1 frame.
const SYNC_MIN: usize = 4;
const SYNC_SHARE: f64 = 0.6;
const GAP: i64 = 3;
const GRID_CV: f64 = 0.15;
const GRID_KEYS: usize = 4;
const HALF_SHARE: f64 = 0.7;
const SPIKE: f64 = 4.0;
const JERK_FLOOR: f64 = 20.0;
const WALK_SPEED: f64 = 0.25;
const FOOT_STILL: f64 = 0.005;
const WINDOW: usize = 48;
const TWIN: f64 = 0.9;
const TWIN_SWEEP: f64 = 15.0;
const DEAD: f64 = 1e-4;
const LAG: i64 = 10;
const LEAD_TURN: f64 = 15.0;
fn r2(x: f64) -> f64 {
	jm::round(x * 100.0) / 100.0
}
fn deg() -> f64 {
	180.0 / std::f64::consts::PI
}
fn cmp(a: f64, b: f64) -> std::cmp::Ordering {
	(a - b).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
}

pub const LIFE_UNITS: &str = "life (warnings, not QA): [share or s, worst f0, f1]; keys [gap cv, even channels, half-second share]; jerk [p95 m/s^3, joint, spikes]; lead [frames the head turns before the pelvis, correlation]";

fn p95(xs: &[f64]) -> f64 {
	let mut s = xs.to_vec();
	s.sort_by(|a, b| cmp(*a, *b));
	if s.is_empty() {
		0.0
	} else {
		s[(s.len() - 1).min((0.95 * s.len() as f64).floor() as usize)]
	}
}
fn cv_of(gaps: &[f64]) -> f64 {
	let n = gaps.len() as f64;
	let m = gaps.iter().fold(0.0, |a, b| a + b) / n;
	let v = gaps.iter().fold(0.0, |a, g| a + (g - m) * (g - m)) / n;
	if m > 0.0 {
		jm::sqrt(v) / m
	} else {
		0.0
	}
}
fn pearson(a: &[f64], b: &[f64]) -> f64 {
	let n = a.len();
	let ma = a.iter().fold(0.0, |s, x| s + x) / n as f64;
	let mb = b.iter().fold(0.0, |s, x| s + x) / n as f64;
	let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
	for i in 0..n {
		ab += (a[i] - ma) * (b[i] - mb);
		aa += (a[i] - ma) * (a[i] - ma);
		bb += (b[i] - mb) * (b[i] - mb);
	}
	if aa > 0.0 && bb > 0.0 {
		ab / jm::sqrt(aa * bb)
	} else {
		0.0
	}
}

/// Per CHAINS part, activity[f] (from f-1): its local turn in deg; the hips the larger of their world turn and travel
/// in cm.
fn activities(sk: &dyn Sk, frames: &[Frame]) -> Vec<Vec<f64>> {
	let n = frames.len();
	CHAINS.iter().map(|&j| {
		let b = ix(sk, j);
		let p = if j == "Hips" { None } else { sk.parent(b) };
		let mut act = vec![0.0; n];
		let mut l = [0.0f64; 9];
		let mut prev = [0.0f64; 9];
		for f in 0..n {
			let s = &frames[f].s;
			let bm = s.r[b];
			let am = p.map(|p| s.r[p]);
			// L = A^T B (the local rotation)
			for r in 0..3 {
				for c in 0..3 {
					l[r * 3 + c] = match am {
						Some(a) => a[0][r] * bm[0][c] + a[1][r] * bm[1][c] + a[2][r] * bm[2][c],
						None => bm[r][c],
					};
				}
			}
			if f > 0 {
				let mut tr = 0.0;
				for i in 0..9 {
					tr += l[i] * prev[i];
				}
				let turn = jm::acos(jm::max(-1.0, jm::min(1.0, (tr - 1.0) / 2.0))) * deg();
				let q = frames[f - 1].s.p[b];
				let pb = s.p[b];
				act[f] = if p.is_none() { jm::max(turn, jm::hypot3(pb[0] - q[0], pb[1] - q[1], pb[2] - q[2]) * 100.0) } else { turn };
			}
			std::mem::swap(&mut l, &mut prev);
		}
		act
	}).collect()
}

/// Moves between holds: [a, b] runs of frames where some part moves, gaps under HOLD frames joined.
fn moves(acts: &[Vec<f64>], n: usize) -> Vec<(i64, i64)> {
	let mut runs = Vec::new();
	let (mut a, mut quiet) = (-1i64, 0i64);
	for f in 1..n {
		if acts.iter().any(|act| act[f] > MOVE) {
			if a < 0 {
				a = f as i64;
			}
			quiet = 0;
		} else if a >= 0 {
			quiet += 1;
			if quiet >= HOLD {
				runs.push((a, f as i64 - quiet));
				a = -1;
				quiet = 0;
			}
		}
	}
	if a >= 0 {
		runs.push((a, n as i64 - 1 - quiet));
	}
	runs.into_iter().filter(|(x, y)| y - x >= 3).collect()
}

struct Sync {
	score: f64,
	total: usize,
	/// [share, k, of, at]
	worst: Option<(f64, usize, usize, i64)>,
}

/// Starts and stops outside walks (see the module words); a transition is synchronous when, of the m parts in it
/// (SYNC_MIN or more), max(SYNC_MIN, SYNC_SHARE * m) go within one 3-frame window.
fn sync_of(acts: &[Vec<f64>], walking: &[bool], n: usize) -> Sync {
	let mut events: [Vec<(i64, usize)>; 2] = [Vec::new(), Vec::new()];
	let ni = n as i64;
	for (j, act) in acts.iter().enumerate() {
		let mut level: Vec<f64> = act.iter().copied().filter(|v| *v > MOVE).collect();
		level.sort_by(|a, b| cmp(*a, *b));
		let at = (0.9 * level.len() as f64).floor() as usize;
		let thr = jm::max(MOVE, START * level.get(at).copied().unwrap_or(0.0));
		let on = |f: i64| act[f as usize] > thr;
		for f in 1..ni {
			if walking[f as usize] {
				continue;
			}
			if on(f) && !on(f - 1) {
				let mut q = 1;
				while q <= HOLD && f - q >= 0 && !on(f - q) {
					q += 1;
				}
				if q > HOLD || f - q < 0 {
					events[0].push((f, j));
				}
			}
			if !on(f) && on(f - 1) {
				let mut q = 0;
				while q < HOLD && f + q < ni && !on(f + q) {
					q += 1;
				}
				if q >= HOLD && f + q < ni {
					events[1].push((f - 1, j));
				}
			}
		}
	}
	let distinct = |g: &[(i64, usize)]| {
		let mut seen: Vec<usize> = Vec::new();
		for e in g {
			if !seen.contains(&e.1) {
				seen.push(e.1);
			}
		}
		seen.len()
	};
	let (mut total, mut synced) = (0usize, 0usize);
	let mut worst: Option<(f64, usize, usize, i64)> = None;
	for list in events.iter_mut() {
		list.sort_by_key(|e| e.0);
		let mut i = 0;
		while i < list.len() {
			let mut k = i + 1;
			while k < list.len() && list[k].0 - list[k - 1].0 <= GAP {
				k += 1;
			}
			let group = &list[i..k];
			let m = distinct(group);
			i = k;
			if m < SYNC_MIN {
				continue;
			}
			let (mut best, mut at) = (0usize, group[0].0);
			let mut x = 0;
			for y in 0..group.len() {
				while group[y].0 - group[x].0 > 2 {
					x += 1;
				}
				let c = distinct(&group[x..=y]);
				if c > best {
					best = c;
					at = group[x].0;
				}
			}
			total += 1;
			if best >= SYNC_MIN.max((SYNC_SHARE * m as f64).ceil() as usize) {
				synced += 1;
			}
			let share = best as f64 / m as f64;
			if worst.is_none_or(|w| share > w.0 || (share == w.0 && best > w.1)) {
				worst = Some((share, best, m, at));
			}
		}
	}
	Sync { score: if total > 0 { r2(synced as f64 / total as f64) } else { 0.0 }, total, worst }
}

struct Keys {
	cv: Option<f64>,
	grid: usize,
	eligible: usize,
	half_sec: Option<f64>,
}

/// The agent's keys: cv of all key gaps, the channels keyed on an even grid, the share on half seconds.
fn keys_of(keys: &JsVal, fps: f64) -> Keys {
	let mut per: Vec<(String, Vec<f64>)> = Vec::new();
	let mut all: Vec<f64> = Vec::new();
	let add = |set: &mut Vec<f64>, f: f64| {
		if !set.contains(&f) {
			set.push(f);
		}
	};
	for k in items(keys) {
		let Some(f) = k.get("f").num().filter(|f| f.is_finite()) else { continue };
		add(&mut all, f);
		for (ch, _) in entries(k.get("set")) {
			match per.iter_mut().find(|(c, _)| *c == ch) {
				Some((_, fs)) => add(fs, f),
				None => per.push((ch, vec![f])),
			}
		}
	}
	let gaps = |fs: &[f64]| {
		let mut s = fs.to_vec();
		s.sort_by(|a, b| cmp(*a, *b));
		s.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>()
	};
	let eligible: Vec<&(String, Vec<f64>)> = per.iter().filter(|(_, fs)| fs.len() >= GRID_KEYS).collect();
	let grid = eligible.iter().filter(|(_, fs)| cv_of(&gaps(fs)) < GRID_CV).count();
	let inner: Vec<f64> = all.iter().copied().filter(|f| *f > 0.0).collect();
	let half = jm::round(fps / 2.0);
	Keys {
		cv: (all.len() >= GRID_KEYS).then(|| r2(cv_of(&gaps(&all)))),
		grid,
		eligible: eligible.len(),
		half_sec: (inner.len() >= GRID_KEYS).then(|| r2(inner.iter().filter(|f| jm::rem(**f, half) == 0.0).count() as f64 / inner.len() as f64)),
	}
}

struct Jerk {
	/// [p95, joint]
	p95: (f64, Option<&'static str>),
	spikes: usize,
	/// [ratio, f, joint]
	worst: Option<(f64, i64, &'static str)>,
}

fn jerk_of(sk: &dyn Sk, frames: &[Frame], moving: &[bool], fps: f64) -> Jerk {
	let k3 = jm::pow(fps, 3.0);
	let mut top: (f64, Option<&'static str>) = (0.0, None);
	let mut worst: Option<(f64, i64, &'static str)> = None;
	let mut spikes: Vec<usize> = Vec::new();
	let n = frames.len();
	for &j in CHAINS.iter() {
		let b = ix(sk, j);
		let x: Vec<[f64; 3]> = frames.iter().map(|fr| fr.s.p[b]).collect();
		let mut jj = vec![0.0; n];
		let mut on = Vec::new();
		for f in 3..n {
			let d = |i: usize| x[f][i] - 3.0 * x[f - 1][i] + 3.0 * x[f - 2][i] - x[f - 3][i];
			jj[f] = jm::hypot3(d(0), d(1), d(2)) * k3;
			if moving[f] {
				on.push(jj[f]);
			}
		}
		let level = p95(&on);
		if level > top.0 {
			top = (r2(level), Some(j));
		}
		for f in 3..n {
			if jj[f] <= jm::max(JERK_FLOOR, SPIKE * level) {
				continue;
			}
			if !spikes.contains(&f) {
				spikes.push(f);
			}
			let ratio = jj[f] / jm::max(level, 1e-9);
			if worst.is_none_or(|w| ratio > w.0) {
				worst = Some((ratio, f as i64, j));
			}
		}
	}
	Jerk { p95: top, spikes: spikes.len(), worst }
}

/// Bend angles (deg) per frame of one side's limb: [elbow, shoulder] or [knee, hip].
fn bends(sk: &dyn Sk, s: &Pose, side: &str, arm: bool) -> [f64; 2] {
	let p = |j: &str| s.p[ix(sk, j)];
	let up = cm::sub(p("Spine2"), p("Hips"));
	let ang = |a: [f64; 3], b: [f64; 3]| jm::acos(jm::max(-1.0, jm::min(1.0, (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / jm::max(1e-9, cm::len(a) * cm::len(b))))) * 180.0 / std::f64::consts::PI;
	let (r, m, e) = if arm { ("Arm", "ForeArm", "Hand") } else { ("UpLeg", "Leg", "Foot") };
	let (r, m, e) = (format!("{}{}", side, r), format!("{}{}", side, m), format!("{}{}", side, e));
	let u = cm::sub(p(&m), p(&r));
	[ang(u, cm::sub(p(&e), p(&m))), ang(u, if arm { up } else { [-up[0], -up[1], -up[2]] })]
}

struct Twin {
	score: f64,
	windows: usize,
	worst: Option<(f64, [i64; 2])>,
}

fn twin_of(sk: &dyn Sk, frames: &[Frame], walking: &[bool]) -> [(&'static str, Twin); 2] {
	[("arms", true), ("legs", false)].map(|(name, arm)| {
		let l: Vec<[f64; 2]> = frames.iter().map(|fr| bends(sk, &fr.s, "Left", arm)).collect();
		let r: Vec<[f64; 2]> = frames.iter().map(|fr| bends(sk, &fr.s, "Right", arm)).collect();
		let (mut windows, mut twins) = (0usize, 0usize);
		let mut worst: Option<(f64, [i64; 2])> = None;
		let mut a = 1;
		while a + WINDOW <= frames.len() {
			if walking[a..a + WINDOW].iter().any(|w| *w) {
				a += WINDOW / 4;
				continue;
			}
			let (mut dl, mut dr) = (Vec::new(), Vec::new());
			for f in a..a + WINDOW {
				for i in 0..2 {
					dl.push(l[f][i] - l[f - 1][i]);
					dr.push(r[f][i] - r[f - 1][i]);
				}
			}
			let sweep = |d: &[f64]| d.iter().fold(0.0, |x, v| x + v.abs());
			if sweep(&dl) < TWIN_SWEEP || sweep(&dr) < TWIN_SWEEP {
				a += WINDOW / 4;
				continue;
			}
			let c = pearson(&dl, &dr);
			windows += 1;
			if c > TWIN {
				twins += 1;
			}
			if worst.is_none_or(|w| c > w.0) {
				worst = Some((c, [a as i64, (a + WINDOW - 1) as i64]));
			}
			a += WINDOW / 4;
		}
		(name, Twin { score: if windows > 0 { r2(twins as f64 / windows as f64) } else { 0.0 }, windows, worst })
	})
}

fn dead_of(sk: &dyn Sk, frames: &[Frame], spec: &JsVal, fps: f64) -> (i64, Option<[i64; 2]>) {
	let n = frames.len() as i64;
	let mut still = vec![false; frames.len()];
	for g in items(spec.get("goals")) {
		let at = g.get("at").arr();
		if !matches!(g.get("still"), JsVal::Undef) {
			if let Some(at) = at.filter(|a| !a.is_empty()) {
				let a = jm::max(0.0, jm::round(nn(&at[0], f64::NAN)));
				let b = jm::min((n - 1) as f64, jm::round(nn(&at[at.len() - 1], f64::NAN)));
				let mut f = a;
				while f <= b {
					still[f as usize] = true;
					f += 1.0;
				}
			}
		}
	}
	let mut best: Option<[i64; 2]> = None;
	let mut count = 0;
	let mut a = -1i64;
	for f in 1..=n {
		let dead = f < n && !still[f as usize] && (0..sk.names_len()).all(|j| cm::len(cm::sub(frames[f as usize].s.p[j], frames[(f - 1) as usize].s.p[j])) < DEAD);
		if dead {
			if a < 0 {
				a = f;
			}
			continue;
		}
		if a >= 0 && (f - a) as f64 >= fps {
			count += f - a;
			if best.is_none_or(|b| f - a > b[1] - b[0] + 1) {
				best = Some([a, f - 1]);
			}
		}
		a = -1;
	}
	(count, best)
}

/// [lag, correlation] of the head's world yaw change against the pelvis's (lag > 0: the head first), None without a
/// turn.
fn lead_of(sk: &dyn Sk, frames: &[Frame]) -> Option<(i64, f64)> {
	let n = frames.len() as i64;
	let wrap = |d: f64| d - 360.0 * jm::round(d / 360.0);
	let (lu, ru, head) = (ix(sk, "LeftUpLeg"), ix(sk, "RightUpLeg"), ix(sk, "Head"));
	let pelvis: Vec<f64> = frames.iter().map(|fr| {
		let (a, b) = (fr.s.p[lu], fr.s.p[ru]);
		jm::atan2(b[0] - a[0], b[2] - a[2]) * deg()
	}).collect();
	let hd: Vec<f64> = frames.iter().map(|fr| {
		let r = fr.s.r[head];
		jm::atan2(r[0][2], r[2][2]) * deg()
	}).collect();
	let dp: Vec<f64> = pelvis.iter().enumerate().map(|(f, v)| if f > 0 { wrap(v - pelvis[f - 1]) } else { 0.0 }).collect();
	let dh: Vec<f64> = hd.iter().enumerate().map(|(f, v)| if f > 0 { wrap(v - hd[f - 1]) } else { 0.0 }).collect();
	let (mut heading, mut lo, mut hi) = (0.0, 0.0, 0.0);
	for d in &dp {
		heading += d;
		lo = jm::min(lo, heading);
		hi = jm::max(hi, heading);
	}
	if n <= 4 * LAG || hi - lo < LEAD_TURN {
		return None;
	}
	let mut best: Option<(i64, f64)> = None;
	for lag in -LAG..=LAG {
		let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
		for f in (LAG + 2)..(n - LAG - 2) {
			let (p, h) = (dp[f as usize], dh[(f - lag) as usize]);
			ab += p * h;
			aa += p * p;
			bb += h * h;
		}
		let c = if aa > 0.0 && bb > 0.0 { ab / jm::sqrt(aa * bb) } else { 0.0 };
		if best.is_none_or(|b| c > b.1) {
			best = Some((lag, c));
		}
	}
	best.map(|(lag, c)| (lag, r2(c)))
}

/// observeLife(sk, out, keys) -> observations.life; keys are the spec keys as the agent wrote them (a skill's keys are
/// the compiler's). Frames are absolute (out.f0 added). flags names the metrics past their mark, worst first; warn is
/// what to change for the worst (one line: the receipt budget, report.js).
pub fn observe_life(sk: &dyn Sk, out: &dyn Out, keys: &JsVal) -> JsVal {
	let frames = out.frames();
	let n = frames.len();
	let fps = out.fps().unwrap_or(24.0);
	let f0 = out.f0();
	let spec = out.spec();
	let acts = activities(sk, frames);
	let runs = moves(&acts, n);
	let mut moving = vec![false; n];
	for (a, b) in &runs {
		for f in *a..=*b {
			moving[f as usize] = true;
		}
	}
	// a walk: the hips travel over WALK_SPEED, widened by half a window so its first and last steps count
	let pad = WINDOW / 2;
	let mut walking = vec![false; n];
	let hips = ix(sk, "Hips");
	let fill = |v: &mut Vec<bool>, f: usize| {
		for x in v.iter_mut().take((f + pad).min(n)).skip(f.saturating_sub(pad)) {
			*x = true;
		}
	};
	for f in 1..n {
		let (p, q) = (frames[f].s.p[hips], frames[f - 1].s.p[hips]);
		if jm::hypot2(p[0] - q[0], p[2] - q[2]) * fps > WALK_SPEED {
			fill(&mut walking, f);
		}
	}
	// twins leave out walks and jumps too: no foot still (a flip, a hop takes both legs together)
	let mut free = walking.clone();
	let feet = [ix(sk, "LeftFoot"), ix(sk, "RightFoot")];
	for f in 1..n {
		if feet.iter().all(|j| cm::len(cm::sub(frames[f].s.p[*j], frames[f - 1].s.p[*j])) > FOOT_STILL) {
			fill(&mut free, f);
		}
	}
	let sync = sync_of(&acts, &walking, n);
	let k = keys_of(keys, fps);
	let jerk = jerk_of(sk, frames, &moving, fps);
	let twin = twin_of(sk, frames, &free);
	let dead = dead_of(sk, frames, spec, fps);
	let span = |a: i64, b: i64| format!("f{}-{}", a + f0, b + f0);
	// [weight, metric, advice]: the answer keeps the worst advice and names every metric it flags
	let mut warnings: Vec<(f64, String, String)> = Vec::new();
	if sync.total >= 2 && sync.score >= 0.5 {
		let w = sync.worst.expect("a transition");
		warnings.push((sync.score, "sync".into(), format!("{} of {} parts start or stop together {}: lead with pelvis or a hand, spine/head/arms 2-4 frames later", w.1, w.2, span(w.3, w.3 + 2))));
	}
	let grid_keys = k.cv.is_some_and(|cv| cv < GRID_CV) || (k.eligible > 0 && k.grid as f64 / k.eligible as f64 >= 0.5) || k.half_sec.unwrap_or(0.0) >= HALF_SHARE;
	if grid_keys {
		warnings.push((0.9, "keys".into(), "keys on a grid: key the extremes (contact, peak, turn), vary the gaps".into()));
	}
	if let Some((ratio, f, j)) = jerk.worst.filter(|w| w.0 > 2.0 * SPIKE) {
		warnings.push((0.6, "jerk".into(), format!("{} jerks {}x at f{}: a key snaps; ease or move it", j, ns(jm::round(ratio)), f + f0)));
	}
	for (name, t) in &twin {
		if t.windows >= 2 && t.score >= 0.4 {
			let at = t.worst.expect("a window").1;
			warnings.push((t.score, name.to_string(), format!("{} mirror {}: {}", name, span(at[0], at[1]), if *name == "legs" { "weight onto one foot, not straight down" } else { "offset one side 2-4 frames or pose it apart" })));
		}
	}
	if let Some(b) = dead.1 {
		warnings.push((0.7, "dead".into(), format!("dead still {}{}: let idle run or key a settle", span(b[0], b[1]), if spec.get("idle") == &JsVal::Bool(false) { " (idle false)" } else { "" })));
	}
	warnings.sort_by(|a, b| cmp(b.0, a.0));
	let at = |score: f64, w: Option<[i64; 2]>| match w {
		Some([a, b]) => JsVal::array(vec![num(score), num((a + f0) as f64), num((b + f0) as f64)]),
		None => JsVal::array(vec![num(score)]),
	};
	let opt = |x: Option<f64>| x.map(num).unwrap_or(JsVal::Null);
	let mut o: Vec<(String, JsVal)> = vec![
		("sync".into(), at(sync.score, sync.worst.map(|w| [w.3, w.3 + 2]))),
		("keys".into(), JsVal::array(vec![opt(k.cv), num(k.grid as f64), opt(k.half_sec)])),
		("jerk".into(), JsVal::array(vec![num(jerk.p95.0), jerk.p95.1.map(|j| JsVal::Str(j.into())).unwrap_or(JsVal::Null), num(jerk.spikes as f64)])),
		("arms".into(), at(twin[0].1.score, twin[0].1.worst.map(|w| w.1))),
		("legs".into(), at(twin[1].1.score, twin[1].1.worst.map(|w| w.1))),
		("dead".into(), at(r2(dead.0 as f64 / fps), dead.1)),
		("lead".into(), lead_of(sk, frames).map(|(l, c)| JsVal::array(vec![num(l as f64), num(c)])).unwrap_or(JsVal::Null)),
	];
	if !warnings.is_empty() {
		o.push(("flags".into(), JsVal::array(warnings.iter().map(|w| JsVal::Str(w.1.clone())).collect())));
		o.push(("warn".into(), JsVal::Str(warnings[0].2.clone())));
	}
	JsVal::object(o)
}

#[cfg(test)]
mod tests {
	use super::*;
	use super::super::seam_b::{obj, st};
	#[test]
	fn statistics() {
		assert_eq!(p95(&[]), 0.0);
		assert_eq!(p95(&[3.0, 1.0, 2.0]), 3.0);
		assert_eq!(cv_of(&[12.0, 12.0, 12.0]), 0.0);
		assert!((pearson(&[1.0, 2.0, 3.0], &[2.0, 4.0, 6.0]) - 1.0).abs() < 1e-12);
		assert_eq!(pearson(&[1.0, 1.0], &[1.0, 2.0]), 0.0);
	}
	#[test]
	fn key_grid() {
		let key = |f: f64| obj(vec![("f", num(f)), ("set", obj(vec![("root", st("x"))]))]);
		let keys = JsVal::array([0.0, 12.0, 24.0, 36.0, 48.0].iter().map(|f| key(*f)).collect());
		let k = keys_of(&keys, 24.0);
		assert_eq!(k.cv, Some(0.0));
		assert_eq!((k.grid, k.eligible), (1, 1));
		assert_eq!(k.half_sec, Some(1.0));
		let uneven = JsVal::array([0.0, 5.0, 17.0, 20.0, 41.0].iter().map(|f| key(*f)).collect());
		let u = keys_of(&uneven, 24.0);
		assert_eq!(u.grid, 0);
		assert_eq!(u.half_sec, Some(0.0));
	}
	#[test]
	fn move_runs() {
		let mut act = vec![0.0; 20];
		for f in 3..10 {
			act[f] = 1.0;
		}
		assert_eq!(moves(&[act], 20), vec![(3, 9)]);
	}
}
