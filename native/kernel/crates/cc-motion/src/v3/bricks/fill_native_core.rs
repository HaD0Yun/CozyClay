//! Port of src/motion3/bricks/fill-native-core.js: shared pieces of the native MotionBricks fill (fill_native,
//! fill_native_chain): the engines' endpoint correction and root filter on decoded SOMA frames, dense channels over a
//! gap, the step of a planted foot, the sole and pop passes on the compiled gap, and the gap's token count.
use super::fill::{bend, diff, lock_feet, merge, sparse_keys, unwrap_from, warp_channels, STEP};
use super::host::{thrown, Host, R};
use super::model_io::{MAX_TOKENS, MIN_TOKENS};
use super::{add, apply, get, gn, gv, hypot, lerp, mat_from_quat, mul, put, quat_from_mat, scale, soma_fk, sub, t, unwrap_series, with_keys, Baked, Ch, Channels, Dense, Pose, Skeleton, State, M, SOMA_PARENT, V};
use cc_doc::math;
use cc_doc::Value;

/// The shortest call (6 tokens, 18 frames) is 13.6 spec frames.
pub const MIN_GAP: f64 = 14.0;
const TOKEN_SPREAD: i64 = 2;
/// Model frames.
const JOINT_FADE: f64 = 0.3 * 30.0;
const ROOT_FILTER: [f64; 7] = [-0.0465, 0.0639, 0.2827, 0.3998, 0.2827, 0.0639, -0.0465];
pub const TOL_SCALE: f64 = 0.35;

pub fn fade(v: f64) -> f64 {
	let t = 0f64.max(1f64.min(v));
	let r = 1.0 - t;
	if t < 0.5 {
		1.0 - 2.0 * t * t
	} else {
		2.0 * r * r
	}
}

const I3: M = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// R raised to the power t (a partial rotation from identity).
fn partial(r: &M, tt: f64) -> M {
	let [mut x, mut y, mut z, mut w] = quat_from_mat(r);
	if w < 0.0 {
		(x, y, z, w) = (-x, -y, -z, -w);
	}
	let half = math::acos(w.min(1.0));
	let s = math::sin(half);
	if s < 1e-8 || tt == 0.0 {
		return if tt == 0.0 { I3 } else { *r };
	}
	let h = half * tt;
	let k = math::sin(h) / s;
	mat_from_quat([x * k, y * k, z * k, math::cos(h)])
}

fn local_of(r: &[M]) -> Vec<M> {
	r.iter().enumerate().map(|(j, m)| if j == 0 { *m } else { mul(&t(&r[SOMA_PARENT[j] as usize]), m) }).collect()
}
fn world_of(l: &[M]) -> Vec<M> {
	let mut r: Vec<M> = Vec::with_capacity(l.len());
	for (j, m) in l.iter().enumerate() {
		let w = if j == 0 { *m } else { mul(&r[SOMA_PARENT[j] as usize], m) };
		r.push(w);
	}
	r
}

/// `correctMotion(motion, start, end)`: the runtime's root filter (7 taps, clamped at the ends) and the engines'
/// endpoint correction, on decoded SOMA frames.
pub fn correct_motion(motion: &[Pose], start: &Pose, end: &Pose) -> Vec<Pose> {
	let n = motion.len();
	if n == 0 {
		return Vec::new();
	}
	let last = n - 1;
	let r = ROOT_FILTER.len() >> 1;
	let roots: Vec<V> = (0..n)
		.map(|f| {
			let mut p = [0.0; 3];
			for (tap, w) in ROOT_FILTER.iter().enumerate() {
				let at = (f as i64 + tap as i64 - r as i64).clamp(0, last as i64) as usize;
				let q = motion[at].p[0];
				p = [p[0] + w * q[0], p[1] + w * q[1], p[2] + w * q[2]];
			}
			p
		})
		.collect();
	if n < 2 {
		return motion.iter().zip(&roots).map(|(m, root)| Pose { p: soma_fk(*root, &m.r), ..m.clone() }).collect();
	}
	let l: Vec<Vec<M>> = motion.iter().map(|m| local_of(&m.r)).collect();
	let (ls, le) = (local_of(&start.r), local_of(&end.r));
	// deltas that take the generated end frames onto the guides (inv(gen) * guide for the root, guide * inv(gen) per joint)
	let d_root_s = mul(&t(&l[0][0]), &ls[0]);
	let d_root_e = mul(&t(&l[last][0]), &le[0]);
	let d_pos_s = sub(start.root.unwrap_or(start.p[0]), roots[0]);
	let d_pos_e = sub(end.root.unwrap_or(end.p[0]), roots[last]);
	let d_js: Vec<M> = ls.iter().enumerate().map(|(j, x)| mul(x, &t(&l[0][j]))).collect();
	let d_je: Vec<M> = le.iter().enumerate().map(|(j, x)| mul(x, &t(&l[last][j]))).collect();
	let ff = JOINT_FADE.min(0.5 * last as f64);
	motion
		.iter()
		.enumerate()
		.map(|(f, m)| {
			let ew = f as f64 / last as f64;
			let sw = 1.0 - ew;
			let (ws, we) = (fade(f as f64 / ff), fade((last - f) as f64 / ff));
			let local: Vec<M> = l[f]
				.iter()
				.enumerate()
				.map(|(j, x)| if j == 0 { mul(&mul(x, &partial(&d_root_s, sw)), &partial(&d_root_e, ew)) } else { mul(&partial(&d_je[j], we), &mul(&partial(&d_js[j], ws), x)) })
				.collect();
			let r = world_of(&local);
			let root = add(roots[f], add(scale(d_pos_s, sw), scale(d_pos_e, ew)));
			Pose { root: None, p: soma_fk(root, &r), r, contacts: m.contacts }
		})
		.collect()
}

/// compiler/vocab.js RANGES: [min, max] for numeric channels whose values have a hard range.
pub fn range_of(ch: &str) -> Option<(f64, f64)> {
	let side = |fam: &str| ch.strip_prefix(fam).and_then(|r| r.strip_prefix('_')).is_some_and(|s| s == "l" || s == "r");
	if side("armw") || ch == "arm_hang" || super::fill_density::is_weight(ch, None) {
		return Some((0.0, 1.0));
	}
	if side("wtwist") {
		return Some((-85.0, 85.0));
	}
	if side("wflex") {
		return Some((-70.0, 70.0));
	}
	if side("fpitch") {
		return Some((-60.0, 90.0));
	}
	if ch == "spine_pitch" || ch == "head_pitch" {
		return Some((-120.0, 120.0));
	}
	if ch == "spine_roll" || ch == "head_roll" {
		return Some((-90.0, 90.0));
	}
	None
}

/// `saneChannels(ch)`: a knee pole the spec refuses (pointing backward) turned to just inside the limit; the ankle floor
/// (4.5 cm) and the numeric channel ranges likewise. Changes the row.
pub fn sane_channels(ch: &mut Channels) {
	for k in ["knee_l", "knee_r"] {
		let Some(v) = gv(ch, k) else { continue };
		let l = hypot(&v);
		if l > 1e-6 && v[2] < -0.6 * l {
			let z = -0.6 * l;
			let r = hypot(&[v[0], v[1]]);
			let r = if r == 0.0 || r.is_nan() { 1e-6 } else { r };
			let s = math::sqrt(0f64.max(l * l - z * z)) / r;
			put(ch, k, Ch::Vec([v[0] * s, v[1] * s, z]));
		}
	}
	for k in ["foot_l", "foot_r"] {
		if let Some(v) = gv(ch, k) {
			if v[1] < 0.045 {
				put(ch, k, Ch::Vec([v[0], 0.045, v[2]]));
			}
		}
	}
	for (k, v) in ch.iter_mut() {
		if let (Ch::Num(x), Some((lo, hi))) = (&v, range_of(k)) {
			let c = if x.is_nan() { f64::NAN } else { lo.max(hi.min(*x)) };
			*v = Ch::Num(c);
		}
	}
}

/// `denseChannels(motion, fa, fb, baked, endBaked)`: dense channels over spec frames fa..fb from corrected SOMA frames
/// (time-warped onto the gap), residual faded onto the compiled ends.
pub fn dense_channels(motion: &[Pose], fa: f64, fb: f64, baked: &Baked, end_baked: &Baked) -> Dense {
	let mut out = warp_channels(motion, fa, fb);
	unwrap_series(&mut out, Some(&unwrap_from(baked, fa)));
	let last = out.len() - 1;
	let ff = (JOINT_FADE * 24.0 / 30.0).min(0.5 * last as f64);
	let names: Vec<String> = out[0].iter().map(|(k, _)| k.clone()).collect();
	for k in &names {
		if !baked.has(k) || !end_baked.has(k) {
			continue;
		}
		let s = diff(&baked.ch(k, fa), get(&out[0], k).unwrap());
		let e = diff(&end_baked.ch(k, fb), get(&out[last], k).unwrap());
		for (i, row) in out.iter_mut().enumerate() {
			let (ws, we) = if k == "root" { (1.0 - i as f64 / last as f64, i as f64 / last as f64) } else { (fade(i as f64 / ff), fade((last - i) as f64 / ff)) };
			let v = bend(get(row, k).unwrap(), &s, ws, &e, we);
			put(row, k, v);
		}
	}
	let n = motion.len();
	let planted: Vec<[f64; 4]> = (0..=last).map(|i| motion[math::round(i as f64 / last as f64 * (n as f64 - 1.0)) as usize].contacts.unwrap_or([0.0; 4])).collect();
	let mut dense = Dense { rows: out, holds: None };
	lock_feet(&mut dense, &planted);
	step_feet(&mut dense);
	for row in dense.rows.iter_mut() {
		sane_channels(row);
	}
	dense
}

const STEP_MIN_M: f64 = 0.02;
const STEP_FROM: f64 = 0.6;
const STEP_LIFT: f64 = 0.03;

/// `stepFeet(out)`: a foot the model keeps planted over the whole gap while the authored keys move it holds its start
/// until the hips have come STEP_FROM of the way from the last height, then the feet step to the end key one after the
/// other on a low arc, the other foot holding meanwhile. Changes out (and its holds).
pub fn step_feet(out: &mut Dense) {
	if out.rows.is_empty() {
		return;
	}
	let last = out.rows.len() - 1;
	let y = |rows: &[Channels], i: usize| gv(&rows[i], "root").map(|r| r[1]);
	let Some(y0) = y(&out.rows, 0) else { return };
	if last < 6 {
		return;
	}
	let ylast = y(&out.rows, last).unwrap_or(f64::NAN);
	let drop = y0 - ylast;
	let mut from = math::round(last as f64 * 0.4) as i64;
	if drop.abs() > 0.05 {
		from = 0;
		while (from as usize) < last && (y(&out.rows, from as usize).unwrap_or(f64::NAN) - ylast) / drop > STEP_FROM {
			from += 1;
		}
	}
	let from = 1i64.max(from.min(last as i64 - 6)) as usize;
	let holds = out.holds.clone().unwrap_or_default();
	let sides: Vec<(usize, &str)> = [(0, "l"), (1, "r")]
		.into_iter()
		.filter(|(s, k)| {
			let (a, b) = (gv(&out.rows[0], &format!("foot_{k}")), gv(&out.rows[last], &format!("foot_{k}")));
			holds[*s].iter().any(|(i, j)| *i == 0 && *j == last) && matches!((a, b), (Some(a), Some(b)) if hypot(&[b[0] - a[0], b[2] - a[2]]) >= STEP_MIN_M)
		})
		.collect();
	let mid = math::round((from + last) as f64 / 2.0) as usize;
	let mut holds = holds;
	for (n, (s, k)) in sides.iter().enumerate() {
		let (s0, s1) = if sides.len() == 1 { (from, last) } else if n == 0 { (from, mid) } else { (mid, last) };
		let (a, b) = (gv(&out.rows[0], &format!("foot_{k}")).unwrap(), gv(&out.rows[last], &format!("foot_{k}")).unwrap());
		let lift = STEP_LIFT.min(0.15 * hypot(&[b[0] - a[0], b[2] - a[2]]));
		for ch in [format!("foot_{k}"), format!("fyaw_{k}"), format!("fpitch_{k}")] {
			let Some(pa) = get(&out.rows[0], &ch).cloned() else { continue };
			let pb = get(&out.rows[last], &ch).cloned().unwrap_or(Ch::Num(f64::NAN));
			for i in 1..last {
				let tt = 0f64.max(1f64.min((i as f64 - s0 as f64) / (s1 as f64 - s0 as f64)));
				let mut v = lerp(&pa, &pb, 1.0 - fade(tt));
				if ch.starts_with("foot_") && tt > 0.0 && tt < 1.0 {
					if let Ch::Vec(p) = &mut v {
						p[1] += lift * math::sin(math::PI * tt);
					}
				}
				put(&mut out.rows[i], &ch, v);
			}
		}
		holds[*s] = vec![(0, s0), (s1, last)];
	}
	out.holds = Some(holds);
}

/// qa/geometry.js `solePoints(sk, s, side)`: the heel, ball and tip points a foot carries, on the skin's sole.
pub fn sole_points(sk: &Skeleton, s: &State, side: &str) -> Option<[V; 3]> {
	let foot = sk.idx(&format!("{side}Foot"))?;
	let toe = sk.idx(&format!("{side}ToeBase"))?;
	let toe_end = sk.idx(&format!("{side}Toe_End")).unwrap_or(toe);
	let p = &sk.rest_world_pos;
	let [back, up] = sk.sole_heel.unwrap_or([0.045, 0.005]);
	let heel_rest = [p.get(foot)?[0], up, p.get(foot)?[2] - back];
	let heel_local = apply(&t(sk.rest_world_rot.get(foot)?), sub(heel_rest, p[foot]));
	let bone_point = |b: usize, local: V| -> Option<V> { Some(add(*s.p.get(b)?, apply(s.r.get(b)?, local))) };
	let below = |b: usize, drop: f64| -> Option<V> { if drop != 0.0 && !drop.is_nan() { bone_point(b, apply(&t(sk.rest_world_rot.get(b)?), [0.0, -drop, 0.0])) } else { s.p.get(b).copied() } };
	Some([bone_point(foot, heel_local)?, below(toe, sk.sole_ball)?, below(toe_end, sk.sole_tip)?])
}

const GROUND_PASSES: usize = 2;
const GROUND_CLEAR: f64 = 0.003;

/// What the compiled-gap passes need: the spec as it stands, its keys, and the skeleton.
pub struct GapCtx<'a> {
	pub spec: &'a Value,
	pub keys: &'a [Value],
	pub sk: &'a Skeleton,
}

/// `groundSoles(dense, fa, ctx)`: compile the gap with its dense keys, read each frame's lowest sole point and raise
/// that ankle by the depth; twice, since a raised ankle turns the foot. -> how many frame-sides it raised.
pub fn ground_soles(dense: &mut Dense, fa: f64, ctx: &GapCtx, host: &mut dyn Host) -> R<usize> {
	let mut raised = 0;
	let last = dense.rows.len().saturating_sub(1);
	for _ in 0..GROUND_PASSES {
		let compiled = host.compile(&with_keys(ctx.spec, &merge(ctx.keys, &sparse_keys(dense, fa, "ground", TOL_SCALE))))?;
		let mut moved = 0;
		for (i, ch) in dense.rows.iter_mut().enumerate() {
			let f = fa + i as f64;
			let Some(s) = (if f >= 0.0 { compiled.frames.get(f as usize) } else { None }) else { continue };
			if i == 0 || i == last {
				continue;
			}
			for (k, side) in [("l", "Left"), ("r", "Right")] {
				let Some([heel, ball, tip]) = sole_points(ctx.sk, s, side) else { return thrown(None, "Cannot read properties of undefined (a sole bone is not on this skeleton)") };
				let low = heel[1].min(ball[1]).min(tip[1]);
				let key = format!("foot_{k}");
				if let (true, Some(foot)) = (low < 0.0, gv(ch, &key)) {
					put(ch, &key, Ch::Vec([foot[0], foot[1] - low + GROUND_CLEAR, foot[2]]));
					moved += 1;
				}
			}
		}
		raised += moved;
		if moved == 0 {
			break;
		}
	}
	Ok(raised)
}

const POP_LIMIT: f64 = 0.06;
const POP_ROUNDS: usize = 3;

fn drives(bone: &str) -> Vec<String> {
	let side = bone.strip_prefix("Left").map(|r| ("l", r)).or_else(|| bone.strip_prefix("Right").map(|r| ("r", r)));
	if let Some((s, rest)) = side.filter(|(_, r)| !r.is_empty()) {
		let fams: &[&str] = match rest {
			"Leg" => &["foot", "knee"],
			"Foot" => &["foot", "knee", "fpitch", "fyaw"],
			"ToeBase" => &["foot", "fpitch"],
			"Arm" | "ForeArm" | "Hand" => &["hand", "elbow"],
			_ => &[],
		};
		return fams.iter().map(|c| format!("{c}_{s}")).collect();
	}
	if bone.starts_with("Head") || bone.starts_with("Neck") {
		return vec!["head_pitch".into(), "head_yaw".into(), "spine_pitch".into()];
	}
	vec!["root".into()]
}

/// `relaxPops(dense, fa, ctx)`: a one-frame kick QA calls POP inside the gap: on the compiled gap find the frames where
/// that bone's acceleration passes POP_LIMIT and average the channels that drive it with their neighbours over +-2
/// frames; the gap's ends stay. -> how many frames it relaxed.
pub fn relax_pops(dense: &mut Dense, fa: f64, ctx: &GapCtx, host: &mut dyn Host) -> R<usize> {
	let mut relaxed = 0;
	let last = dense.rows.len().saturating_sub(1);
	for _ in 0..POP_ROUNDS {
		let r = host.compile(&with_keys(ctx.spec, &merge(ctx.keys, &sparse_keys(dense, fa, "pop", TOL_SCALE))))?;
		let pops: Vec<_> = r.groups.iter().filter(|g| g.kind == "POP" && g.last >= fa && g.first <= fa + last as f64).collect();
		if pops.is_empty() {
			break;
		}
		let mut marks: Vec<(String, Vec<usize>)> = Vec::new();
		for g in pops {
			let bone = g.subject.split(' ').next().unwrap_or("");
			let Some(j) = ctx.sk.idx(bone) else { continue };
			let point = |k: usize| -> Option<V> { r.frames.get((fa + k as f64) as usize).and_then(|s| s.p.get(j).copied()) };
			for i in 1..last {
				let (Some(a), Some(b), Some(c)) = (point(i - 1), point(i), point(i + 1)) else { continue };
				if hypot(&[a[0] - 2.0 * b[0] + c[0], a[1] - 2.0 * b[1] + c[1], a[2] - 2.0 * b[2] + c[2]]) <= POP_LIMIT {
					continue;
				}
				for ch in drives(bone) {
					let at = match marks.iter().position(|(c, _)| *c == ch) {
						Some(p) => p,
						None => {
							marks.push((ch, Vec::new()));
							marks.len() - 1
						}
					};
					for k in -2i64..=2 {
						let x = i as i64 + k;
						if x > 0 && (x as usize) < last && !marks[at].1.contains(&(x as usize)) {
							marks[at].1.push(x as usize);
						}
					}
				}
			}
		}
		if marks.is_empty() {
			break;
		}
		for (ch, set) in &marks {
			if get(&dense.rows[0], ch).is_none() {
				continue;
			}
			for _ in 0..3 {
				let prev: Vec<Ch> = dense.rows.iter().map(|d| get(d, ch).cloned().unwrap_or(Ch::Num(f64::NAN))).collect();
				for &i in set {
					let v = lerp(&prev[i], &lerp(&prev[i - 1], &prev[i + 1], 0.5), 0.6);
					put(&mut dense.rows[i], ch, v);
				}
			}
			relaxed += set.len();
		}
	}
	Ok(relaxed)
}

/// `gapTokens(fa, fb)`: the gap's own token count (its length at 30 fps) and a wider range for asking the model how
/// long it would take.
pub fn gap_tokens(fa: f64, fb: f64) -> R<(i64, Vec<i64>)> {
	let frames = (fb - fa) / STEP + 1.0;
	let tt = (MIN_TOKENS as f64).max(math::round((frames + 6.0) / 4.0));
	if tt > MAX_TOKENS as f64 {
		return thrown(None, format!("FILL_GAP_TOO_LONG: f{}-f{}", super::ntext(fa), super::ntext(fb)));
	}
	let tt = tt as i64;
	let (lo, hi) = (MIN_TOKENS.max(tt - TOKEN_SPREAD), MAX_TOKENS.min(tt + TOKEN_SPREAD));
	Ok((tt, (lo..=hi).collect()))
}

/// A row's number, for the chain.
pub fn row_num(row: &Channels, k: &str) -> Option<f64> {
	gn(row, k)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn fades_tokens_and_ranges() {
		assert_eq!(fade(0.0), 1.0);
		assert_eq!(fade(1.0), 0.0);
		assert_eq!(fade(0.5), 0.5);
		assert_eq!(gap_tokens(0.0, 20.0).unwrap(), (8, vec![6, 7, 8, 9, 10]));
		assert!(gap_tokens(0.0, 60.0).is_err());
		assert_eq!(range_of("fpitch_l"), Some((-60.0, 90.0)));
		assert_eq!(range_of("w_box_r"), Some((0.0, 1.0)));
		assert_eq!(range_of("yaw"), None);
		let mut row: Channels = vec![("knee_l".into(), Ch::Vec([0.3, 0.0, -1.0])), ("foot_l".into(), Ch::Vec([0.1, 0.01, 0.2])), ("fpitch_l".into(), Ch::Num(120.0))];
		sane_channels(&mut row);
		let knee = gv(&row, "knee_l").unwrap();
		let l = hypot(&[0.3, 0.0, -1.0]);
		assert!((knee[2] + 0.6 * l).abs() < 1e-12 && (hypot(&knee) - l).abs() < 1e-9, "{knee:?}");
		assert_eq!(gv(&row, "foot_l"), Some([0.1, 0.045, 0.2]));
		assert_eq!(gn(&row, "fpitch_l"), Some(90.0));
		assert_eq!(drives("LeftFoot"), ["foot_l", "knee_l", "fpitch_l", "fyaw_l"]);
		assert_eq!(drives("Neck1"), ["head_pitch", "head_yaw", "spine_pitch"]);
		assert_eq!(drives("Hips"), ["root"]);
		assert!(drives("LeftUpLeg").is_empty());
	}

	#[test]
	fn the_correction_lands_both_ends_on_the_guides() {
		let rest = vec![I3; 30];
		let turned: Vec<M> = (0..30).map(|_| super::super::m3::ry(30.0)).collect();
		let gen: Vec<Pose> = (0..20).map(|i| Pose { root: None, p: soma_fk([i as f64 * 0.01, 1.0, 0.0], &rest), r: rest.clone(), contacts: Some([1.0; 4]) }).collect();
		let start = Pose { root: Some([0.0, 1.0, 0.0]), p: soma_fk([0.0, 1.0, 0.0], &rest), r: rest.clone(), contacts: None };
		let end = Pose { root: Some([0.5, 1.0, 0.0]), p: soma_fk([0.5, 1.0, 0.0], &turned), r: turned.clone(), contacts: None };
		let out = correct_motion(&gen, &start, &end);
		let near = |a: &M, b: &M| (0..3).all(|i| (0..3).all(|j| (a[i][j] - b[i][j]).abs() < 1e-9));
		assert!(near(&out[0].r[0], &I3) && near(&out[19].r[0], &turned[0]));
		assert!(near(&out[19].r[12], &turned[12]));
		let root = out[19].p[0];
		assert!((root[0] - 0.5).abs() < 1e-9, "{root:?}");
	}

	#[test]
	fn a_planted_foot_steps_to_its_end_key() {
		let rows: Vec<Channels> = (0..13).map(|i| vec![("root".into(), Ch::Vec([0.0, 1.0, 0.0])), ("foot_l".into(), Ch::Vec([if i == 12 { 0.4 } else { 0.0 }, 0.087, 0.0])), ("fyaw_l".into(), Ch::Num(0.0)), ("fpitch_l".into(), Ch::Num(0.0))]).collect();
		let mut dense = Dense { rows, holds: Some([vec![(0, 12)], vec![]]) };
		step_feet(&mut dense);
		// no hip drop: the step starts at 40% (frame 5, held at 1..6) and lands at the end
		assert_eq!(dense.holds.as_ref().unwrap()[0], vec![(0, 5), (12, 12)]);
		assert_eq!(gv(&dense.rows[3], "foot_l"), Some([0.0, 0.087, 0.0]));
		let mid = gv(&dense.rows[8], "foot_l").unwrap();
		assert!(mid[0] > 0.0 && mid[0] < 0.4 && mid[1] > 0.087, "{mid:?}");
	}
}
