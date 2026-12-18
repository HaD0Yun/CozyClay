//! Port of src/motion3/bricks/fill-native-chain.js: the native fill's chained timings (fill_native picks them):
//! "retime" (the model picks each gap's length and the later keys move) and "playground" (one continuous chain like the
//! upstream runtime: middle keys are guides, only the last key is reached).
use std::collections::HashMap;

use super::fill::{authored_of, ends_hash, fpair, merge, pass_through, pin_hands, pose_at, safe_gap, sparse_keys, spans_and_notes, strs, unwrap_from, STEP};
use super::fill_carry::carry_hands;
use super::fill_density::{classify_spans, spans_val};
use super::fill_despike::despike_angles;
use super::fill_native_core::{correct_motion, dense_channels, sane_channels, MIN_GAP, TOL_SCALE};
use super::fill_src::{is_fill_key, short_hash};
use super::fill_stance::hold_stance;
use super::host::{Host, R};
use super::model_io::{decode_motion, encode_poses, MIN_TOKENS};
use super::{finite, frame_channels, get, kf, lerp, ntext, to_cozy_point, uniq_sorted, unwrap_series, with_keys, Baked, Ch, Channels, Dense, Pose, Skeleton};
use cc_doc::math;
use cc_doc::Value;

/// `shiftKeys(spec, keys, from, delta)`: every key at or after frame `from` moved by `delta` frames (the take's length
/// too).
fn shift_keys(spec: &Value, keys: &[Value], from: f64, delta: f64) -> (Value, Vec<Value>) {
	let moved: Vec<Value> = keys
		.iter()
		.map(|k| {
			if kf(k) >= from {
				let mut k = k.clone();
				k.set("f", Value::Num(kf(&k) + delta));
				k
			} else {
				k.clone()
			}
		})
		.collect();
	let mut spec = with_keys(spec, &moved);
	if let Some(frames) = finite(spec.get("frames")) {
		spec.set("frames", Value::Num(frames + delta));
	}
	(spec, moved)
}

/// The Smart Primitive default range (6-14 tokens, 0.6-1.6 s).
fn default_range() -> Vec<i64> {
	(MIN_TOKENS..=14).collect()
}

/// `fillRetime(spec, ctx)`: the model picks each gap's length (any 6-14 tokens) and the authored keys after the gap move
/// to where the model arrives. Poses stay as authored; only their frames change.
pub fn fill_retime(spec: &Value, sk: &Skeleton, host: &mut dyn Host) -> R<Value> {
	let keys = authored_of(&super::keys_of(spec));
	let (mut report, mut skipped, mut warnings) = (Vec::new(), Vec::new(), Vec::new());
	let all = default_range();
	// a gap over one call gets a pass-through pose first (fill.rs)
	let (mut spec, _) = pass_through(&with_keys(spec, &keys), host)?;
	let mut keys = super::keys_of(&spec);
	let mut i = 1;
	loop {
		let afs = uniq_sorted(keys.iter().filter(|k| !is_fill_key(k)).map(kf));
		if i >= afs.len() {
			break;
		}
		let fa = afs[i - 1];
		let authored = authored_of(&keys);
		let mut fb = afs[i];
		let mut r = host.compile(&with_keys(&spec, &keys))?;
		let mut base = host.compile(&with_keys(&spec, &authored))?;
		// a gap under one shortest call (14 frames) is dense keying: it stays the compiler's and keeps its frames
		if fb - fa < MIN_GAP {
			skipped.push(Value::obj(vec![("f", fpair(fa, fb)), ("reason", Value::str("short"))]));
			i += 1;
			continue;
		}
		if safe_gap(&authored, &Baked(&r.baked), fa, fb) == Some("hold") {
			skipped.push(Value::obj(vec![("f", fpair(fa, fb)), ("reason", Value::str("hold"))]));
			report.push(Value::obj(vec![("f", fpair(fa, fb)), ("skipped", Value::str("hold"))]));
			i += 1;
			continue;
		}
		let next = afs.get(i + 1).copied();
		let hold_after = next.is_some_and(|n| safe_gap(&authored, &Baked(&base.baked), fb, n) == Some("hold"));
		let n_target = if next.is_none() || hold_after { 1 } else { 4 };
		let (mut cache, mut base_cache) = (HashMap::new(), HashMap::new());
		let mut poses = Vec::new();
		for n in [3.0, 2.0, 1.0, 0.0] {
			poses.push(pose_at(sk, &r.frames, &mut cache, fa - n * STEP)?);
		}
		for n in 0..n_target {
			poses.push(pose_at(sk, &base.frames, &mut base_cache, fb + n as f64 * STEP)?);
		}
		let (feed, align) = encode_poses(&poses, &all);
		let res = host.run(&feed)?;
		let len = 2f64.max(math::round((res.tokens * 4.0 - 6.0) * STEP));
		let delta = len - (fb - fa);
		if delta != 0.0 {
			let (s, k) = shift_keys(&spec, &keys, fb, delta);
			spec = s;
			keys = k;
			fb += delta;
			r = host.compile(&with_keys(&spec, &keys))?;
			base = host.compile(&with_keys(&spec, &authored_of(&keys)))?;
			warnings.push(format!("gap f{}-f{}: {} -> {} frames (model's length); later keys moved {}{}", ntext(fa), ntext(fb), ntext(fb - fa - delta), ntext(fb - fa), if delta > 0.0 { "+" } else { "" }, ntext(delta)));
		}
		let motion = correct_motion(&decode_motion(&res.out, res.tokens, &align), &poses[3], &poses[4]);
		let auth = authored_of(&keys);
		let end = ends_hash(&auth, fa, fb);
		let rb = Baked(&r.baked);
		let mut dense = dense_channels(&motion, fa, fb, &rb, &Baked(&base.baked));
		despike_angles(&mut dense, Some(&rb), fa);
		hold_stance(&mut dense, fa, fb, &auth);
		pin_hands(&mut dense, fa, fb, &auth, &r.frames, sk);
		carry_hands(&mut dense, fa, fb, &spec, &auth, &rb);
		let fill = sparse_keys(&dense, fa, &end, TOL_SCALE);
		keys = merge(&keys, &fill);
		report.push(Value::obj(vec![
			("f", fpair(fa, fb)),
			("frames", Value::Num(fb - fa)),
			("authoredFrames", Value::Num(fb - fa - delta)),
			("tokens", Value::Num(res.tokens)),
			("targets", Value::Num(n_target as f64)),
			("keys", Value::Num(fill.len() as f64)),
			("ms", Value::Num(math::round(res.ms))),
		]));
		i += 1;
	}
	let last = keys.iter().map(kf).fold(f64::NEG_INFINITY, f64::max);
	if let Some(frames) = finite(spec.get("frames")) {
		if frames < last + 1.0 {
			spec.set("frames", Value::Num(last + 1.0));
		}
	}
	let (spans, notes) = spans_and_notes(&spec, &keys, host)?;
	let calls = report.iter().filter(|g| g.get("skipped").is_none()).count();
	let retimed: Vec<Value> = report
		.iter()
		.filter(|g| g.get("authoredFrames").is_some() && g.get("authoredFrames") != g.get("frames"))
		.map(|g| Value::obj(vec![("gap", g.get("f").cloned().unwrap_or(Value::Null)), ("authored", g.get("authoredFrames").cloned().unwrap_or(Value::Null)), ("model", g.get("frames").cloned().unwrap_or(Value::Null))]))
		.collect();
	let mut out = vec![("spec", with_keys(&spec, &keys)), ("mode", Value::str("native-retime")), ("gaps", Value::Arr(report)), ("calls", Value::Num(calls as f64)), ("spans", spans), ("retimed", Value::Arr(retimed))];
	if !notes.is_empty() {
		out.push(("notes", strs(&notes)));
	}
	if !skipped.is_empty() {
		out.push(("skipped", Value::Arr(skipped)));
	}
	if !warnings.is_empty() {
		out.push(("warnings", strs(&warnings)));
	}
	Ok(Value::obj(out))
}

/// The Smart Primitives' Entry/Exit "transition early by" (frames at 30 fps).
const EARLY: usize = 8;

/// `fillPlayground(spec, ctx)`: the upstream runtime's way. One continuous chain from the first authored key: every
/// middle key is a guide (4 target poses with its velocity, the step hands over EARLY frames before it arrives), only
/// the last key is reached exactly (1 pose: a stop). The model picks each step's length (6-14 tokens), the next context
/// is the last 4 poses actually played, and the played motion is kept densely as it came out. Middle authored keys are
/// not keys of the result: they come back in `guides`. The compile that installs it runs without repair, thinning or
/// retime (fix: false).
pub fn fill_playground(spec: &Value, sk: &Skeleton, host: &mut dyn Host) -> R<Value> {
	let authored = authored_of(&super::keys_of(spec));
	let afs = uniq_sorted(authored.iter().map(kf));
	if afs.len() < 2 {
		return Ok(Value::obj(vec![("spec", spec.clone()), ("mode", Value::str("native-playground")), ("gaps", Value::Arr(vec![])), ("calls", Value::Num(0.0)), ("spans", Value::Arr(vec![]))]));
	}
	let base = host.compile(&with_keys(spec, &authored))?;
	let mut cache = HashMap::new();
	let range = default_range();
	let mut ctx: Vec<Pose> = Vec::new();
	for n in [3.0, 2.0, 1.0, 0.0] {
		ctx.push(pose_at(sk, &base.frames, &mut cache, afs[0] - n * STEP)?);
	}
	let mut played: Vec<Pose> = vec![Pose { contacts: Some([1.0; 4]), ..ctx[3].clone() }];
	let (mut report, mut guides) = (Vec::new(), Vec::new());
	for i in 1..afs.len() {
		let fb = afs[i];
		let last = i == afs.len() - 1;
		let hold = !last && safe_gap(&authored, &Baked(&base.baked), fb, afs[i + 1]) == Some("hold");
		let n_target = if last || hold { 1 } else { 4 };
		let mut targets = Vec::new();
		for n in 0..n_target {
			targets.push(pose_at(sk, &base.frames, &mut cache, fb + n as f64 * STEP)?);
		}
		let mut request = ctx.clone();
		request.extend(targets.iter().cloned());
		let (feed, align) = encode_poses(&request, &range);
		let res = host.run(&feed)?;
		// the engines always correct both ends; a guide is a guide because playback hands over early
		let motion = correct_motion(&decode_motion(&res.out, res.tokens, &align), &ctx[3], &targets[0]);
		let early = if last { 0 } else { EARLY.min(motion.len().saturating_sub(4)) };
		let seg: Vec<Pose> = motion.get(1..motion.len().saturating_sub(early).max(1)).unwrap_or(&[]).to_vec();
		let played_n = seg.len();
		played.extend(seg);
		ctx = played[played.len().saturating_sub(4)..].to_vec();
		while ctx.len() < 4 {
			ctx.insert(0, ctx[0].clone());
		}
		report.push(Value::obj(vec![("key", Value::Num(fb)), ("tokens", Value::Num(res.tokens)), ("targets", Value::Num(n_target as f64)), ("played", Value::Num(played_n as f64)), ("early", Value::Num(early as f64)), ("ms", Value::Num(math::round(res.ms)))]));
		guides.push((fb, played.len() - 1));
	}
	// 30 fps played frames -> spec frames from the first key, channels per spec frame, kept densely
	let f0 = afs[0];
	let m = played.len() as f64;
	let big_f = math::round((m - 1.0) * STEP);
	let gen: Vec<Channels> = played.iter().map(|p| frame_channels(&p.p.iter().map(|q| to_cozy_point(*q)).collect::<Vec<_>>())).collect();
	let mut rows: Vec<Channels> = Vec::new();
	let mut f = 0.0;
	while f <= big_f {
		let x = (m - 1.0).min(f / STEP);
		let i = math::floor(x).min(m - 2.0);
		let u = x - i;
		let (a, b) = (&gen[i as usize], &gen[i as usize + 1]);
		rows.push(a.iter().map(|(k, v)| (k.clone(), lerp(v, get(b, k).unwrap_or(&Ch::Num(f64::NAN)), u))).collect());
		f += 1.0;
	}
	unwrap_series(&mut rows, Some(&unwrap_from(&Baked(&base.baked), f0)));
	for row in rows.iter_mut() {
		sane_channels(row);
	}
	let last_f = f0 + big_f;
	let last_frame = *afs.last().unwrap();
	let mut last_set: Vec<(String, Value)> = Vec::new();
	for k in authored.iter().filter(|k| kf(k) == last_frame) {
		for (ch, v) in k.get("set").and_then(Value::as_obj).unwrap_or(&[]) {
			match last_set.iter_mut().find(|(c, _)| c == ch) {
				Some(e) => e.1 = v.clone(),
				None => last_set.push((ch.clone(), v.clone())),
			}
		}
	}
	let dense = Dense { rows, holds: None };
	let fill = sparse_keys(&dense, f0, &short_hash(&Value::Arr(vec![Value::Num(f0), Value::Num(last_f)])), 0.15);
	let mut kept: Vec<Value> = authored.iter().filter(|k| kf(k) == f0).cloned().collect();
	kept.push(Value::obj(vec![("f", Value::Num(last_f)), ("set", Value::Obj(last_set))]));
	let keys = merge(&kept, &fill);
	let reached: Vec<(f64, f64)> = guides.iter().map(|(a, mf)| (*a, f0 + math::round(*mf as f64 * STEP))).collect();
	let mut out_spec = with_keys(spec, &keys);
	out_spec.set("fix", Value::Bool(false));
	if let Some(frames) = finite(spec.get("frames")) {
		out_spec.set("frames", Value::Num(frames.max(last_f + 1.0)));
	}
	let compiled = host.compile(&out_spec)?;
	let baked = Baked(&compiled.baked);
	let frames = baked.root_len().unwrap_or((last_f + 1.0).max(0.0) as usize);
	let (_, spans) = classify_spans(&out_spec, &baked, frames);
	let mut warnings: Vec<String> = reached[..reached.len() - 1].iter().map(|(a, at)| format!("guide f{} passed at ~f{} (not a key in the result)", ntext(*a), ntext(*at))).collect();
	warnings.push(format!("last key f{} -> f{}", ntext(last_frame), ntext(last_f)));
	let calls = report.len();
	Ok(Value::obj(vec![
		("spec", out_spec),
		("mode", Value::str("native-playground")),
		("gaps", Value::Arr(report)),
		("calls", Value::Num(calls as f64)),
		("spans", spans_val(&spans)),
		("guides", Value::Arr(reached.iter().map(|(a, at)| Value::obj(vec![("authored", Value::Num(*a)), ("at", Value::Num(*at))])).collect())),
		("warnings", strs(&warnings)),
	]))
}
