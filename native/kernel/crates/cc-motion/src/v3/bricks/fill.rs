//! Port of src/motion3/bricks/fill.js: fills the gaps between authored key poses with MotionBricks motion, as sparse
//! spec keys marked src "fill". Per gap (two adjacent authored key frames): compile the spec as it stands, read 4
//! context poses ending at the first key and the target poses from the second (30 fps apart) as SOMA poses, run the
//! model once with the token count that matches the gap, read the motion back as channels, bend each channel so it
//! starts and ends exactly on the compiled values at the two keys, and keep the fewest keys that reproduce it. Authored
//! keys are never touched; a re-fill (at: frame) replaces the fill keys of the gaps around that frame only. Gaps run in
//! order and the spec is compiled again after each. The compile and the model are the host's (host.rs).
use std::collections::HashMap;

use super::fill_density::{classify_spans, density_notes, spans_val};
use super::fill_rig::fill_rig;
use super::fill_spans::{floor_ankle, span_reason};
use super::fill_src::{fill_gap_of, fill_src, is_fill_key, promote, short_hash};
use super::host::{thrown, Host, R};
use super::model_io::{decode_motion, encode_poses, MAX_TOKENS, MIN_TOKENS};
use super::rekey::pick_keys;
use super::{
	finite, frame_channels, get, gv, hypot, kf, kset, lerp, m3, mat_from_quat, ntext, num, put, quat_from_mat, round_channels, row_val, sid, soma_fk, soma_pose, to_cozy_point, to_fixed, uniq_sorted, unwrap_series,
	with_keys, Baked, Ch, Channels, Compiled, Dense, Pose, Skeleton, State, M,
};
use cc_doc::math;
use cc_doc::Value;

/// One model frame in spec frames.
pub const STEP: f64 = 24.0 / 30.0;

fn nlerp_rot(a: &M, b: &M, t: f64) -> M {
	let (qa, qb) = (quat_from_mat(a), quat_from_mat(b));
	let s = if qa[0] * qb[0] + qa[1] * qb[1] + qa[2] * qb[2] + qa[3] * qb[3] < 0.0 { -1.0 } else { 1.0 };
	let q = [0, 1, 2, 3].map(|i| qa[i] + (s * qb[i] - qa[i]) * t);
	let n = m3::hypot(&q);
	mat_from_quat(q.map(|v| v / n))
}

/// The SOMA pose of one compiled frame state (reverse.js somaPose).
pub fn soma_of(sk: &Skeleton, s: &State) -> R<Pose> {
	match soma_pose(&|n: &str| sk.idx(n), &s.p, &s.r) {
		Some(p) => Ok(Pose { root: Some(p.root), p: p.p, r: p.r, contacts: None }),
		None => thrown(None, "Cannot read properties of undefined (a SOMA joint's bone is not on this skeleton)"),
	}
}

/// `poseAt(sk, frames, cache, t)`: the SOMA pose at fractional spec frame t of a compiled take (frames clamp to the
/// take). `cache` keeps each frame's pose.
pub fn pose_at(sk: &Skeleton, frames: &[State], cache: &mut HashMap<usize, Pose>, t: f64) -> R<Pose> {
	let n = frames.len() as f64;
	let t = 0f64.max((n - 1.0).min(t));
	let i = math::floor(t).min(n - 2.0);
	let u = 0f64.max(t - i);
	let mut at = |f: f64| -> R<Pose> {
		let f = f as usize;
		if let Some(p) = cache.get(&f) {
			return Ok(p.clone());
		}
		let s = match frames.get(f) {
			Some(s) => s,
			None => return thrown(None, "Cannot read properties of undefined (reading 's')"),
		};
		let p = soma_of(sk, s)?;
		cache.insert(f, p.clone());
		Ok(p)
	};
	if frames.len() < 2 || u == 0.0 {
		return at(0f64.max(i.min(n - 1.0)));
	}
	let (a, b) = (at(i)?, at(i + 1.0)?);
	let (ra, rb) = (a.root.unwrap_or(a.p[0]), b.root.unwrap_or(b.p[0]));
	let root = [0, 1, 2].map(|c| ra[c] + (rb[c] - ra[c]) * u);
	let r: Vec<M> = a.r.iter().zip(&b.r).map(|(x, y)| nlerp_rot(x, y, u)).collect();
	Ok(Pose { root: Some(root), p: soma_fk(root, &r), r, contacts: None })
}

/// The authored keys (not fill keys).
pub fn authored_of(keys: &[Value]) -> Vec<Value> {
	keys.iter().filter(|k| !is_fill_key(k)).cloned().collect()
}

/// `fillGaps(keys, at, minGap)`: authored key frames in order and the gaps between neighbours (only those with frames to
/// fill), optionally those around `at`.
pub fn fill_gaps(keys: &[Value], at: Option<f64>, min_gap: f64) -> Vec<(f64, f64)> {
	let fs = uniq_sorted(keys.iter().filter(|k| !is_fill_key(k)).map(kf));
	let gaps = fs.windows(2).map(|w| (w[0], w[1])).filter(|(fa, fb)| fb - fa >= min_gap);
	match at {
		None => gaps.collect(),
		Some(at) => gaps.filter(|(fa, fb)| *fa <= at && at <= *fb).collect(),
	}
}

fn tokens_for(fa: f64, fb: f64) -> R<f64> {
	let n = (fb - fa) / STEP + 1.0;
	let tok = math::round((n + 6.0) / 4.0);
	if tok > MAX_TOKENS as f64 {
		let most = MAX_TOKENS * 4 - 6;
		let frames = math::floor((MAX_TOKENS * 4 - 7) as f64 * STEP);
		return thrown(None, format!("FILL_GAP_TOO_LONG: f{}-f{} needs {} model frames; one call fills at most {most} ({} spec frames). Add a key pose in between.", ntext(fa), ntext(fb), ntext(math::round(n)), ntext(frames)));
	}
	Ok((MIN_TOKENS as f64).max(tok))
}

/// The channels of decoded SOMA frames (CozyClay points), time-warped onto spec frames fa..fb.
pub fn warp_channels(motion: &[Pose], fa: f64, fb: f64) -> Vec<Channels> {
	let gen: Vec<Channels> = motion.iter().map(|m| frame_channels(&m.p.iter().map(|p| to_cozy_point(*p)).collect::<Vec<_>>())).collect();
	let n = gen.len() as f64;
	let mut out = Vec::new();
	let mut f = fa;
	while f <= fb {
		let x = (f - fa) / (fb - fa) * (n - 1.0);
		let i = math::floor(x).min(n - 2.0);
		let u = x - i;
		let (a, b) = (&gen[i as usize], &gen[i as usize + 1]);
		out.push(a.iter().map(|(k, v)| (k.clone(), lerp(v, get(b, k).unwrap_or(&Ch::Num(f64::NAN)), u))).collect());
		f += 1.0;
	}
	out
}

/// The heading channels of the compiled take at frame f, as the start of an unwrap.
pub fn unwrap_from(baked: &Baked, f: f64) -> Channels {
	let mut from = Channels::new();
	for k in baked.names() {
		if let Some(Value::Num(x)) = baked.at(&k, f) {
			from.push((k, Ch::Num(*x)));
		}
	}
	from
}

/// `diff(x, y)` of the end bend: the compiled value minus the generated one.
pub fn diff(x: &Ch, y: &Ch) -> Ch {
	match (x, y) {
		(Ch::Vec(a), Ch::Vec(b)) => Ch::Vec([0, 1, 2].map(|i| a[i] - b[i])),
		(Ch::Vec(a), Ch::Num(_)) => Ch::Vec(a.map(|_| f64::NAN)),
		(Ch::Num(a), Ch::Num(b)) => Ch::Num(a - b),
		(Ch::Num(_), Ch::Vec(_)) => Ch::Num(f64::NAN),
	}
}

/// `ch + s * ws + e * we`, per component for a point.
pub fn bend(c: &Ch, s: &Ch, ws: f64, e: &Ch, we: f64) -> Ch {
	match (c, s, e) {
		(Ch::Vec(v), Ch::Vec(s), Ch::Vec(e)) => Ch::Vec([0, 1, 2].map(|i| v[i] + s[i] * ws + e[i] * we)),
		(Ch::Num(v), Ch::Num(s), Ch::Num(e)) => Ch::Num(v + s * ws + e * we),
		(Ch::Vec(v), _, _) => Ch::Vec(v.map(|_| f64::NAN)),
		(Ch::Num(_), _, _) => Ch::Num(f64::NAN),
	}
}

/// `spanChannels(motion, fa, fb, baked, footLock)`: dense channels over spec frames fa..fb from the decoded motion,
/// ends bent onto the compiled values there.
fn span_channels(motion: &[Pose], fa: f64, fb: f64, baked: &Baked, foot_lock_speed: bool) -> Dense {
	let mut out = warp_channels(motion, fa, fb);
	unwrap_series(&mut out, Some(&unwrap_from(baked, fa)));
	let last = out.len() - 1;
	let names: Vec<String> = out[0].iter().map(|(k, _)| k.clone()).collect();
	for k in &names {
		if !baked.has(k) {
			continue;
		}
		let s = diff(&baked.ch(k, fa), get(&out[0], k).unwrap());
		let e = diff(&baked.ch(k, fb), get(&out[last], k).unwrap());
		for (i, row) in out.iter_mut().enumerate() {
			let w = i as f64 / last as f64;
			let v = bend(get(row, k).unwrap(), &s, 1.0 - w, &e, w);
			put(row, k, v);
		}
	}
	let n = motion.len();
	// footLock "speed" keeps the stricter detector for experiments: heel or toe on and the ankle under 0.2 m/s
	let ankle_speed = |j: usize, side: &str| {
		let k = sid(&format!("{side}Foot"));
		let (lo, hi) = (j.saturating_sub(1), (j + 1).min(n - 1));
		let (a, b) = (motion[lo].p[k], motion[hi].p[k]);
		let dt = (hi - lo) as f64 / 30.0;
		hypot(&[b[0] - a[0], b[1] - a[1], b[2] - a[2]]) / if dt == 0.0 { 1.0 } else { dt }
	};
	let planted: Vec<[f64; 4]> = (0..=last)
		.map(|i| {
			let j = math::round(i as f64 / last as f64 * (n as f64 - 1.0)) as usize;
			let c = motion[j].contacts.unwrap_or([0.0; 4]);
			if !foot_lock_speed {
				return c;
			}
			let mut out = [0.0; 4];
			for (side, h) in [("Left", 0), ("Right", 2)] {
				let on = (c[h] > 0.5 || c[h + 1] > 0.5) && ankle_speed(j, side) < 0.2;
				out[h] = if on { 1.0 } else { 0.0 };
				out[h + 1] = out[h];
			}
			out
		})
		.collect();
	let mut dense = Dense { rows: out, holds: None };
	lock_feet(&mut dense, &planted);
	dense
}

fn flight_keyed_gap(authored: &[Value], fa: f64, fb: f64) -> bool {
	let Some(floor) = floor_ankle(authored) else { return false };
	authored.iter().any(|k| (kf(k) == fa || kf(k) == fb) && ["foot_l", "foot_r"].iter().all(|ch| kset(k, ch).and_then(|v| v.as_arr()).and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(f64::NEG_INFINITY) > floor + 0.05))
}

const SAFE_GAP: f64 = 19.0;
const HIP_CHANGE: f64 = 0.3;

/// The merged set of the authored keys at frame f (`{ ...set, ...k.set }` in key order).
fn set_at(authored: &[Value], f: f64) -> Vec<(String, Value)> {
	let mut set: Vec<(String, Value)> = Vec::new();
	for k in authored.iter().filter(|k| kf(k) == f) {
		for (ch, v) in k.get("set").and_then(Value::as_obj).unwrap_or(&[]) {
			match set.iter_mut().find(|(c, _)| c == ch) {
				Some(e) => e.1 = v.clone(),
				None => set.push((ch.clone(), v.clone())),
			}
		}
	}
	set
}

/// `safeGap(authored, baked, fa, fb)`: the gaps the model fills without hurting (19+ frames, both feet planted at both
/// ends, the hips moving less than 0.3 m up or down), never a hold. Else "unsafe_gap" or "hold".
pub fn safe_gap(authored: &[Value], baked: &Baked, fa: f64, fb: f64) -> Option<&'static str> {
	let (a, b) = (set_at(authored, fa), set_at(authored, fb));
	let names: Vec<&(String, Value)> = a.iter().filter(|(ch, _)| b.iter().any(|(c, _)| c == ch)).collect();
	let near = |x: &Value, y: &Value, ch: &str| match x {
		Value::Arr(xs) => {
			let tol = if ch.starts_with("knee_") || ch.starts_with("elbow_") { 0.05 } else { 0.01 };
			xs.iter().enumerate().all(|(i, v)| (num(v) - y.as_arr().and_then(|ys| ys.get(i)).map(num).unwrap_or(f64::NAN)).abs() <= tol)
		}
		_ => (num(x) - num(y)).abs() <= 1.0,
	};
	if !names.is_empty() && names.iter().all(|(ch, x)| near(x, &b.iter().find(|(c, _)| c == ch).unwrap().1, ch)) {
		return Some("hold");
	}
	if fb - fa < SAFE_GAP {
		return Some("unsafe_gap");
	}
	let floor = floor_ankle(authored);
	let planted = |f: f64| floor.is_some_and(|fl| ["foot_l", "foot_r"].iter().all(|ch| baked.c(ch, f, 1).unwrap_or(f64::INFINITY) <= fl + 0.05));
	if !planted(fa) || !planted(fb) {
		return Some("unsafe_gap");
	}
	if (baked.c("root", fb, 1).unwrap_or(0.0) - baked.c("root", fa, 1).unwrap_or(0.0)).abs() >= HIP_CHANGE {
		return Some("unsafe_gap");
	}
	None
}

/// `gapQa(qa, fa, fb)`: QA problems a gap owns: the groups whose worst frame lies in it, and their frame issues.
pub fn gap_qa(c: &Compiled, fa: f64, fb: f64) -> (usize, f64) {
	let own: Vec<_> = c.groups.iter().filter(|g| g.worst_frame >= fa && g.worst_frame <= fb).collect();
	(own.len(), own.iter().map(|g| g.count.unwrap_or(1.0)).sum())
}
pub fn qa_val((groups, count): (usize, f64)) -> Value {
	Value::obj(vec![("groups", Value::Num(groups as f64)), ("count", Value::Num(count))])
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
	let t = 0f64.max(1f64.min((x - a) / (b - a)));
	t * t * (3.0 - 2.0 * t)
}

fn hand_on(keys: &[Value], f: f64, k: char) -> bool {
	keys.iter().any(|key| kf(key) == f && key.get("set").and_then(Value::as_obj).unwrap_or(&[]).iter().any(|(ch, v)| super::fill_density::is_weight(ch, Some(k)) && v.as_f64().is_some_and(|x| x > 0.5)))
}

/// `pinHands(dense, fa, fb, authored, frames, sk)`: a hand an authored key plants on an anchor is pinned: at a planted
/// end the hand target eases onto where the compiled take puts the hand there over the second half of the gap; planted
/// at both ends it holds that spot for the whole gap.
pub fn pin_hands(dense: &mut Dense, fa: f64, fb: f64, authored: &[Value], frames: &[State], sk: &Skeleton) {
	let last = dense.rows.len().saturating_sub(1) as f64;
	for (k, bone) in [('l', "LeftHand"), ('r', "RightHand")] {
		let (start, end) = (hand_on(authored, fa, k), hand_on(authored, fb, k));
		let at = |f: f64| -> Option<super::V> {
			if !(f >= 0.0) || f.fract() != 0.0 {
				return None;
			}
			frames.get(f as usize)?.p.get(sk.idx(bone)?).copied()
		};
		if !start && !end {
			continue;
		}
		let ch = format!("hand_{k}");
		let Some(target) = (if end { at(fb) } else { at(fa) }) else { continue };
		for (i, row) in dense.rows.iter_mut().enumerate() {
			let x = i as f64 / last;
			let w = if start && end { 1.0 } else { smoothstep(0.5, 1.0, if end { x } else { 1.0 - x }) };
			let from = get(row, &ch).cloned().unwrap_or(Ch::Vec(target));
			put(row, &ch, lerp(&from, &Ch::Vec(target), w));
		}
	}
}

/// `lockFeet(out, planted)`: a foot the model plants (heel and toe contact) stays put: over each planted run its ankle
/// and angles hold the value where the run starts, or where it ends when the run reaches the gap's end, or slide
/// straight between the two keys when the run spans the whole gap.
pub fn lock_feet(out: &mut Dense, planted: &[[f64; 4]]) {
	let last = out.rows.len() - 1;
	let mut holds: [Vec<(usize, usize)>; 2] = [Vec::new(), Vec::new()];
	for (side, (k, h)) in [("l", 0), ("r", 2)].into_iter().enumerate() {
		let on: Vec<bool> = planted.iter().map(|c| c[h] > 0.5 && c[h + 1] > 0.5).collect();
		let mut i = 0;
		while i <= last {
			if !on[i] {
				i += 1;
				continue;
			}
			let mut j = i;
			while j < last && on[j + 1] {
				j += 1;
			}
			if j > i {
				holds[side].push((i, j));
			}
			for ch in [format!("foot_{k}"), format!("fyaw_{k}"), format!("fpitch_{k}")] {
				let a = get(&out.rows[i], &ch).cloned().unwrap_or(Ch::Num(f64::NAN));
				let b = get(&out.rows[j], &ch).cloned().unwrap_or(Ch::Num(f64::NAN));
				for f in i..=j {
					let w = if i == 0 && j == last { f as f64 / last as f64 } else if j == last && i > 0 { 1.0 } else { 0.0 };
					put(&mut out.rows[f], &ch, lerp(&a, &b, w));
				}
			}
			i = j + 1;
		}
	}
	out.holds = Some(holds);
}

/// `sparseKeys(dense, fa, gap, tolScale)`: the dense rows as the fewest keys per channel, marked src fill#<set>.<gap>.
pub fn sparse_keys(dense: &Dense, fa: f64, gap: &str, tol_scale: f64) -> Vec<Value> {
	let mut by_f: Vec<(usize, Channels)> = Vec::new();
	let Some(first) = dense.rows.first() else { return Vec::new() };
	for (ch, _) in first {
		// a held sole is keyed at both ends of its contact episode, so the curve between them stays flat
		let side = ["foot_", "fyaw_", "fpitch_"].iter().find_map(|p| ch.strip_prefix(p)).filter(|s| *s == "l" || *s == "r");
		let forced: Vec<usize> = match (side, &dense.holds) {
			(Some(s), Some(h)) => h[if s == "l" { 0 } else { 1 }].iter().flat_map(|(a, b)| [*a, *b]).collect(),
			_ => Vec::new(),
		};
		let values: Vec<Ch> = dense.rows.iter().map(|d| get(d, ch).cloned().unwrap_or(Ch::Num(f64::NAN))).collect();
		for i in pick_keys(ch, &values, &forced, tol_scale) {
			let at = match by_f.iter().position(|(f, _)| *f == i) {
				Some(p) => p,
				None => {
					by_f.push((i, Channels::new()));
					by_f.len() - 1
				}
			};
			by_f[at].1.push((ch.clone(), values[i].clone()));
		}
	}
	by_f.sort_by_key(|(i, _)| *i);
	by_f.into_iter()
		.map(|(i, set)| {
			let rounded = row_val(&round_channels(&set));
			let src = fill_src(&rounded, gap);
			Value::obj(vec![("f", Value::Num(fa + i as f64)), ("set", rounded), ("src", Value::str(src))])
		})
		.collect()
}

/// `merge(keys, add)`: the two lists in frame order, stable.
pub fn merge(keys: &[Value], add: &[Value]) -> Vec<Value> {
	let mut all: Vec<Value> = keys.iter().chain(add).cloned().collect();
	all.sort_by(|a, b| {
		let d = kf(a) - kf(b);
		if d < 0.0 {
			std::cmp::Ordering::Less
		} else if d > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	});
	all
}

/// The shortest call is 6 tokens = 18 model frames = 13.6 spec frames.
const MIN_AUTO_GAP: f64 = 14.0;
const MAX_GAP: f64 = 46.0;

/// `passThrough(spec, compile)`: a gap longer than one call (46 frames) gets the compiler's own pose at its middle as an
/// authored pass-through key (src "pass"), again until every gap fits; the channels are the ones the authored keys set.
pub fn pass_through(spec: &Value, host: &mut dyn Host) -> R<(Value, usize)> {
	let mut keys = super::keys_of(spec);
	let mut added = 0;
	for _ in 0..64 {
		let fs = uniq_sorted(keys.iter().filter(|k| !is_fill_key(k)).map(kf));
		let Some(i) = (1..fs.len()).find(|n| fs[*n] - fs[n - 1] > MAX_GAP) else { break };
		let mid = math::round((fs[i - 1] + fs[i]) / 2.0);
		let compiled = host.compile(&with_keys(spec, &keys))?;
		let baked = Baked(&compiled.baked);
		let mut names: Vec<String> = Vec::new();
		for k in keys.iter().filter(|k| !is_fill_key(k)) {
			for (ch, _) in k.get("set").and_then(Value::as_obj).unwrap_or(&[]) {
				if !names.contains(ch) && baked.has(ch) {
					names.push(ch.clone());
				}
			}
		}
		let mut set: Vec<(String, Value)> = Vec::new();
		for ch in names {
			let v = match baked.at(&ch, mid) {
				Some(Value::Arr(a)) => Value::Arr(a.iter().map(|x| Value::Num(math::round(num(x) * 1e5) / 1e5)).collect()),
				Some(Value::Num(x)) => Value::Num(math::round(x * 1e4) / 1e4),
				Some(v) => v.clone(),
				None => continue,
			};
			set.push((ch, v));
		}
		keys = merge(&keys, &[Value::obj(vec![("f", Value::Num(mid)), ("set", Value::Obj(set)), ("src", Value::str("pass"))])]);
		added += 1;
	}
	Ok((with_keys(spec, &keys), added))
}

const WALK: f64 = 1.1;
const STAND_ANKLE: f64 = 0.11;

/// What gapCheck answers: the floor travel, the seconds, the far note and the warnings.
pub struct GapCheck {
	pub far: Option<String>,
	pub warnings: Vec<String>,
}

/// `gapCheck(baked, fa, fb, flightKeyed)`: the fill policy from the measured limits.
pub fn gap_check(baked: &Baked, fa: f64, fb: f64, flight_keyed: bool) -> GapCheck {
	let (a, b) = (baked.v("root", fa), baked.v("root", fb));
	let seconds = (fb - fa) / 24.0;
	let mut warnings = Vec::new();
	let travel = match (a, b) {
		(Some(a), Some(b)) => hypot(&[b[0] - a[0], b[2] - a[2]]),
		_ => 0.0,
	};
	if let (Some(a), Some(b)) = (a, b) {
		if (b[1] - a[1]).abs() >= 0.4 {
			warnings.push(format!("f{}-f{}: the hips move {} m up or down; write the mid pose yourself if the fill looks wrong", ntext(fa), ntext(fb), to_fixed((b[1] - a[1]).abs(), 2)));
		}
	}
	if baked.n("pitch", fb).unwrap_or(0.0).abs() > 60.0 {
		warnings.push(format!("f{}: the body lies down; the model fills lying poorly, write the mid pose", ntext(fb)));
	}
	let y = |k: &str, f: f64| baked.c(&format!("foot_{k}"), f, 1).unwrap_or(0.0);
	let planted = |k: &str| y(k, fa) <= STAND_ANKLE;
	let up = |k: &str| y(k, fb) > y(k, fa) + 0.05;
	// a jump the author keyed (an end key with both feet up: its Apex) needs no warning
	if !flight_keyed && ["l", "r"].iter().any(|k| planted(k) && up(k)) {
		warnings.push(format!("f{}: a foot leaves the floor (a jump?); write the mid pose (knees bending, feet rising)", ntext(fb)));
	}
	let far = (travel > seconds * WALK).then(|| {
		format!("FILL_GAP_TOO_FAR: f{}-f{} travels {} m in {} s (over {} m/s, the model would sprint); add a pass-through pose every ~1 m with more frames, or use the walkTo skill for this leg", ntext(fa), ntext(fb), to_fixed(travel, 2), to_fixed(seconds, 2), ntext(WALK))
	});
	GapCheck { far, warnings }
}

/// The options of `fillSpec`.
#[derive(Clone, Debug, Default)]
pub struct FillOpts {
	pub at: Option<f64>,
	pub auto: bool,
	/// Target poses per gap (1, or 4).
	pub targets: usize,
	/// footLock "speed" (else "channel").
	pub foot_lock_speed: bool,
}

/// The fixed part of a fill's answer: spans and notes of the filled spec as stored.
pub fn spans_and_notes(spec: &Value, keys: &[Value], host: &mut dyn Host) -> R<(Value, Vec<String>)> {
	let filled = with_keys(spec, keys);
	let compiled = host.compile(&filled)?;
	let baked = Baked(&compiled.baked);
	let frames = baked.root_len().unwrap_or_else(|| finite(spec.get("frames")).map(|f| f.max(0.0) as usize).unwrap_or(0));
	let (kind, spans) = classify_spans(&filled, &baked, frames);
	Ok((spans_val(&spans), density_notes(keys, &kind, &spans, &baked)))
}

pub fn strs(list: &[String]) -> Value {
	Value::Arr(list.iter().map(|s| Value::str(s.clone())).collect())
}
pub fn fpair(fa: f64, fb: f64) -> Value {
	Value::Arr(vec![Value::Num(fa), Value::Num(fb)])
}

/// The hash of the authored keys at both ends of a gap (`shortHash(keys.filter(...).map(k => [k.f, k.set]))`).
pub fn ends_hash(authored: &[Value], fa: f64, fb: f64) -> String {
	short_hash(&Value::Arr(authored.iter().filter(|k| kf(k) == fa || kf(k) == fb).map(|k| Value::Arr(vec![k.get("f").cloned().unwrap_or(Value::Null), k.get("set").cloned().unwrap_or(Value::Null)])).collect()))
}

/// `fillSpec(spec, { sk, compile, run }, { at, auto, targets, footLock })`.
pub fn fill_spec(spec: &Value, sk: &Skeleton, host: &mut dyn Host, opts: &FillOpts) -> R<Value> {
	fill_rig(sk)?;
	// a fill key someone edited is the author's from now on: it stays, and the gaps beside it fill again around it
	let (keys0, promoted) = promote(&super::keys_of(spec));
	let mut spec = with_keys(spec, &keys0);
	// auto (motion.compile): a gap under 14 frames stays the compiler's; one over 46 gets pass-through poses first
	let added = if opts.auto {
		let (s, added) = pass_through(&spec, host)?;
		spec = s;
		added
	} else {
		0
	};
	let spec_keys = super::keys_of(&spec);
	let gaps = fill_gaps(&spec_keys, opts.at, if opts.auto { MIN_AUTO_GAP } else { 2.0 });
	// a gap whose two authored ends did not change keeps its fill (unless at names it)
	let authored0 = authored_of(&spec_keys);
	let ends: Vec<String> = gaps.iter().map(|(fa, fb)| ends_hash(&authored0, *fa, *fb)).collect();
	let keep: Vec<bool> = gaps
		.iter()
		.enumerate()
		.map(|(i, (fa, fb))| {
			let inside: Vec<&Value> = spec_keys.iter().filter(|k| is_fill_key(k) && kf(k) > *fa && kf(k) < *fb).collect();
			opts.at.is_none() && !inside.is_empty() && inside.iter().all(|k| fill_gap_of(k).as_deref() == Some(ends[i].as_str()))
		})
		.collect();
	let mut keys: Vec<Value> = spec_keys.iter().filter(|k| !(is_fill_key(k) && gaps.iter().enumerate().any(|(i, (fa, fb))| !keep[i] && kf(k) > *fa && kf(k) < *fb))).cloned().collect();
	let (mut report, mut warnings, mut skipped, mut dropped) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
	for (i, &(fa, fb)) in gaps.iter().enumerate() {
		if keep[i] {
			report.push(Value::obj(vec![("f", fpair(fa, fb)), ("kept", Value::Bool(true))]));
			continue;
		}
		// one token count, the gap's own: the output is as long as the gap, never a sprint stretched to fit
		let tokens = tokens_for(fa, fb)?;
		let r = host.compile(&with_keys(&spec, &keys))?;
		let rb = Baked(&r.baked);
		let authored = authored_of(&keys);
		let check = gap_check(&rb, fa, fb, flight_keyed_gap(&authored, fa, fb));
		// hand plants, flights and checked spans stay the author's (fill-spans.js)
		let reason = span_reason(&spec, &authored, &rb, fa, fb).or_else(|| safe_gap(&authored, &rb, fa, fb));
		if let Some(reason) = reason {
			skipped.push(Value::obj(vec![("f", fpair(fa, fb)), ("reason", Value::str(reason))]));
			report.push(Value::obj(vec![("f", fpair(fa, fb)), ("skipped", Value::str(reason))]));
			continue;
		}
		warnings.extend(check.warnings);
		if let Some(far) = check.far {
			if !opts.auto {
				return thrown(None, far);
			}
			skipped.push(Value::obj(vec![("f", fpair(fa, fb)), ("reason", Value::str("too_far"))]));
			report.push(Value::obj(vec![("f", fpair(fa, fb)), ("skipped", Value::str(far.replacen("FILL_GAP_TOO_FAR: ", "compiler interpolation kept: ", 1)))]));
			continue;
		}
		// one target pose by default (arrive and stop)
		let mut cache = HashMap::new();
		let mut times: Vec<f64> = [3.0, 2.0, 1.0, 0.0].iter().map(|n| fa - n * STEP).collect();
		times.extend((0..opts.targets.max(1)).map(|n| fb + n as f64 * STEP));
		let poses = times.iter().map(|t| pose_at(sk, &r.frames, &mut cache, *t)).collect::<R<Vec<_>>>()?;
		let (feed, align) = encode_poses(&poses, &[tokens as i64]);
		let res = host.run(&feed)?;
		let mut dense = span_channels(&decode_motion(&res.out, res.tokens, &align), fa, fb, &rb, opts.foot_lock_speed);
		pin_hands(&mut dense, fa, fb, &authored, &r.frames, sk);
		let fill = sparse_keys(&dense, fa, &ends[i], 1.0);
		// QA gate: the model's keys stay only if the gap's QA does not get worse than the compiler's own curve there
		let with_fill = merge(&keys, &fill);
		let qa_model = gap_qa(&*host.compile(&with_keys(&spec, &with_fill))?, fa, fb);
		let qa_curve = gap_qa(&r, fa, fb);
		let ms = Value::Num(math::round(res.ms));
		if qa_model.0 > qa_curve.0 || (qa_model.0 == qa_curve.0 && qa_model.1 > qa_curve.1) {
			dropped.push(Value::obj(vec![("f0", Value::Num(fa)), ("f1", Value::Num(fb)), ("qaModel", Value::Num(qa_model.0 as f64)), ("qaCurve", Value::Num(qa_curve.0 as f64))]));
			report.push(Value::obj(vec![("f", fpair(fa, fb)), ("tokens", Value::Num(res.tokens)), ("dropped", Value::Bool(true)), ("qaModel", qa_val(qa_model)), ("qaCurve", qa_val(qa_curve)), ("ms", ms)]));
			continue;
		}
		keys = with_fill;
		report.push(Value::obj(vec![("f", fpair(fa, fb)), ("tokens", Value::Num(res.tokens)), ("frames", Value::Num(res.tokens * 4.0 - 6.0)), ("keys", Value::Num(fill.len() as f64)), ("ms", ms)]));
	}
	// the take's spans (free / contact / flight) and the density notes, on the filled spec as stored
	let (spans, notes) = spans_and_notes(&spec, &keys, host)?;
	let calls = report.iter().filter(|g| g.get("skipped").is_none() && g.get("kept").is_none()).count();
	let mut out = vec![("spec", with_keys(&spec, &keys)), ("gaps", Value::Arr(report)), ("calls", Value::Num(calls as f64)), ("spans", spans)];
	if !dropped.is_empty() {
		out.push(("dropped", Value::Arr(dropped)));
	}
	if !notes.is_empty() {
		out.push(("notes", strs(&notes)));
	}
	if !skipped.is_empty() {
		out.push(("skipped", Value::Arr(skipped)));
	}
	if promoted > 0 {
		out.push(("promoted", Value::Num(promoted as f64)));
	}
	if added > 0 {
		out.push(("passThrough", Value::Num(added as f64)));
	}
	if !warnings.is_empty() {
		out.push(("warnings", strs(&warnings)));
	}
	Ok(Value::obj(out))
}

/// gv re-exported for the siblings.
pub fn point(row: &Channels, k: &str) -> Option<super::V> {
	gv(row, k)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn gaps_merge_and_the_gap_check() {
		let keys = parse(r#"[{"f":0,"set":{}},{"f":30,"set":{}},{"f":10,"set":{},"src":"fill#00000000.00000000"},{"f":31,"set":{}},{"f":90,"set":{}}]"#).unwrap();
		let keys = keys.as_arr().unwrap();
		assert_eq!(fill_gaps(keys, None, 2.0), vec![(0.0, 30.0), (31.0, 90.0)]);
		assert_eq!(fill_gaps(keys, Some(40.0), 2.0), vec![(31.0, 90.0)]);
		let merged = merge(&keys[..2], &[parse(r#"{"f":0,"set":{"a":1}}"#).unwrap()]);
		assert_eq!(merged[1].get("set").unwrap().to_json(), r#"{"a":1}"#);
		assert!(tokens_for(0.0, 60.0).is_err());
		assert_eq!(tokens_for(0.0, 20.0).unwrap(), 8.0);
		let baked = parse(r#"{"root":[[0,1,0],[2,1.5,0]],"foot_l":[[0,0.087,0],[0,0.3,0]],"foot_r":[[0,0.087,0],[0,0.087,0]],"pitch":[0,70]}"#).unwrap();
		let check = gap_check(&Baked(&baked), 0.0, 1.0, false);
		assert_eq!(check.warnings[0], "f0-f1: the hips move 0.50 m up or down; write the mid pose yourself if the fill looks wrong");
		assert_eq!(check.warnings[1], "f1: the body lies down; the model fills lying poorly, write the mid pose");
		assert_eq!(check.warnings[2], "f1: a foot leaves the floor (a jump?); write the mid pose (knees bending, feet rising)");
		assert_eq!(check.far.as_deref(), Some("FILL_GAP_TOO_FAR: f0-f1 travels 2.00 m in 0.04 s (over 1.1 m/s, the model would sprint); add a pass-through pose every ~1 m with more frames, or use the walkTo skill for this leg"));
	}

	#[test]
	fn a_hold_and_an_unsafe_gap() {
		let authored = parse(r#"[{"f":0,"set":{"yaw":10,"foot_l":[0,0.087,0],"foot_r":[0,0.087,0]}},{"f":30,"set":{"yaw":10.5,"foot_l":[0,0.087,0.005],"foot_r":[0,0.087,0]}},{"f":60,"set":{"yaw":90}}]"#).unwrap();
		let a = authored.as_arr().unwrap();
		let baked = parse(r#"{"foot_l":[],"foot_r":[]}"#).unwrap();
		assert_eq!(safe_gap(a, &Baked(&baked), 0.0, 30.0), Some("hold"));
		assert_eq!(safe_gap(a, &Baked(&baked), 30.0, 40.0), Some("unsafe_gap"));
	}

	#[test]
	fn feet_lock_and_hands_pin() {
		let rows: Vec<Channels> = (0..5).map(|i| vec![("foot_l".to_string(), Ch::Vec([i as f64, 0.1, 0.0])), ("fyaw_l".to_string(), Ch::Num(i as f64)), ("fpitch_l".to_string(), Ch::Num(0.0)), ("hand_l".to_string(), Ch::Vec([0.0; 3]))]).collect();
		let mut dense = Dense { rows, holds: None };
		lock_feet(&mut dense, &[[1.0, 1.0, 0.0, 0.0], [1.0, 1.0, 0.0, 0.0], [0.0; 4], [1.0, 1.0, 0.0, 0.0], [1.0, 1.0, 0.0, 0.0]]);
		assert_eq!(dense.holds.as_ref().unwrap()[0], vec![(0, 1), (3, 4)]);
		assert_eq!(gv(&dense.rows[1], "foot_l"), Some([0.0, 0.1, 0.0]));
		assert_eq!(gv(&dense.rows[3], "foot_l"), Some([4.0, 0.1, 0.0]));
		let keys = sparse_keys(&dense, 10.0, "gap", 1.0);
		assert!(keys.iter().all(|k| k.get("src").and_then(Value::as_str).unwrap().ends_with(".gap")));
		assert_eq!(keys.iter().map(kf).collect::<Vec<_>>(), vec![11.0, 13.0]);
		let authored = parse(r#"[{"f":10,"set":{"w_rail_l":1}},{"f":14,"set":{"w_rail_l":1}}]"#).unwrap();
		let sk = Skeleton { index: vec![("LeftHand".into(), 0)], ..Default::default() };
		let frames: Vec<State> = (0..15).map(|_| State { p: vec![[0.5, 1.0, 0.2]], r: vec![] }).collect();
		pin_hands(&mut dense, 10.0, 14.0, authored.as_arr().unwrap(), &frames, &sk);
		assert_eq!(gv(&dense.rows[2], "hand_l"), Some([0.5, 1.0, 0.2]));
	}

	#[test]
	fn the_pin_and_the_policy_as_the_js_test_had_them() {
		let sk = Skeleton { index: vec![("LeftHand".into(), 0), ("RightHand".into(), 1)], ..Default::default() };
		let frames: Vec<State> = (0..31).map(|f| State { p: vec![if f == 30 { [0.3, 1.0, 1.2] } else { [0.2, 0.9, 0.5] }, [-0.2, 0.9, 0.5]], r: vec![] }).collect();
		let row = || vec![("hand_l".to_string(), Ch::Vec([0.0, 0.8, 0.0])), ("hand_r".to_string(), Ch::Vec([0.0, 0.8, 0.0]))];
		let mut dense = Dense { rows: (0..31).map(|_| row()).collect(), holds: None };
		pin_hands(&mut dense, 0.0, 30.0, parse(r#"[{"f":0,"set":{}},{"f":30,"set":{"w_plant_l":1}}]"#).unwrap().as_arr().unwrap(), &frames, &sk);
		assert_eq!(gv(&dense.rows[30], "hand_l"), Some([0.3, 1.0, 1.2]));
		assert_eq!(gv(&dense.rows[10], "hand_l"), Some([0.0, 0.8, 0.0]));
		let t = (23.0 / 30.0 - 0.5) / 0.5;
		assert!((gv(&dense.rows[23], "hand_l").unwrap()[2] - 1.2 * (t * t * (3.0 - 2.0 * t))).abs() < 1e-9);
		assert_eq!(gv(&dense.rows[30], "hand_r"), Some([0.0, 0.8, 0.0]));
		let mut both = Dense { rows: (0..31).map(|_| row()).collect(), holds: None };
		pin_hands(&mut both, 0.0, 30.0, parse(r#"[{"f":0,"set":{"w_plant_l":1}},{"f":30,"set":{"w_plant_l":1}}]"#).unwrap().as_arr().unwrap(), &frames, &sk);
		assert!(both.rows.iter().all(|r| gv(r, "hand_l") == Some([0.3, 1.0, 1.2])));
		let bake = |a: &str, b: &str| parse(&format!(r#"{{"root":[{a}{},{b}],"pitch":[{}0],"foot_l":[[0,0.087,0]{},[0,0.087,0]],"foot_r":[[0,0.087,0]{},[0,0.087,0]]}}"#, ",null".repeat(23), "null,".repeat(24), ",null".repeat(23), ",null".repeat(23))).unwrap();
		assert_eq!(gap_check(&Baked(&bake("[0,1,0]", "[0,1,1]")), 0.0, 24.0, false).far, None);
		assert!(gap_check(&Baked(&bake("[0,1,0]", "[0,1,3]")), 0.0, 24.0, false).far.unwrap().starts_with("FILL_GAP_TOO_FAR: f0-f24 travels 3.00 m in 1.00 s"));
		assert_eq!(gap_check(&Baked(&bake("[0,1,0]", "[0,0.55,0.2]")), 0.0, 24.0, false).warnings.len(), 1);
	}
}
