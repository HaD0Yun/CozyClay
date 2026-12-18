//! Port of src/motion3/bricks/fill-native.js: the native MotionBricks fill (motion.fill's timing, or the dev server's
//! COZYCLAY_MB_MODE=native): the gaps between authored key poses are generated the way the upstream runtime drives the
//! model, instead of fill.rs's arrive-and-stop policy:
//!   - targets: 4 poses (with velocity) at a key the motion passes through, 1 pose (a stop) only at the last key or
//!     before a hold.
//!   - endpoint correction like the engines: root position and rotation spread linearly, local joint rotations only
//!     over 0.3 s at each end, plus the runtime's 7-tap root filter; dense output keys (tolerance x0.35).
//!   - timing: "exact" keeps the authored key frames (the model's own length is asked for too and reported as a hint),
//!     "free" uses the model's length time-warped, "retime" and "playground" are in fill_native_chain.rs.
//!   - gate (default true) leaves fill.rs's "unsafe" gaps to the compiler; gate false generates every gap 14+ frames.
use std::collections::HashMap;

use super::fill::{authored_of, ends_hash, fill_gaps, fpair, gap_check, gap_qa, merge, pass_through, pin_hands, pose_at, safe_gap, sparse_keys, spans_and_notes, strs, STEP};
use super::fill_carry::carry_hands;
use super::fill_despike::despike_angles;
use super::fill_native_chain::{fill_playground, fill_retime};
use super::fill_native_core::{correct_motion, dense_channels, gap_tokens, ground_soles, relax_pops, GapCtx, MIN_GAP, TOL_SCALE};
use super::fill_rig::fill_rig;
use super::fill_spans::span_reason;
use super::fill_src::{is_fill_key, promote};
use super::fill_stance::hold_stance;
use super::host::{Host, R};
use super::model_io::{decode_motion, encode_poses};
use super::{kf, ntext, to_fixed, uniq_sorted, with_keys, Baked, Skeleton};
use cc_doc::math;
use cc_doc::Value;

/// The options of `fillSpecNative`.
#[derive(Clone, Debug)]
pub struct NativeOpts {
	pub at: Option<f64>,
	/// "exact" | "free" | "retime" | "playground".
	pub timing: String,
	pub gate: bool,
}
impl Default for NativeOpts {
	fn default() -> Self {
		NativeOpts { at: None, timing: "exact".into(), gate: true }
	}
}

/// `fillSpecNative(spec, { sk, compile, run }, { at, timing, gate })`: same answer as fill.rs fill_spec, the native
/// policy.
pub fn fill_spec_native(spec: &Value, sk: &Skeleton, host: &mut dyn Host, opts: &NativeOpts) -> R<Value> {
	fill_rig(sk)?;
	let (promoted_keys, promoted) = promote(&super::keys_of(spec));
	let spec = with_keys(spec, &promoted_keys);
	if opts.timing == "playground" && opts.at.is_none() {
		return fill_playground(&spec, sk, host);
	}
	if opts.timing == "retime" && opts.at.is_none() {
		return fill_retime(&spec, sk, host);
	}
	let (spec, added) = pass_through(&spec, host)?;
	let spec_keys = super::keys_of(&spec);
	let authored = authored_of(&spec_keys);
	let authored_fs = uniq_sorted(authored.iter().map(kf));
	let gaps = fill_gaps(&spec_keys, opts.at, MIN_GAP);
	let ends: Vec<String> = gaps.iter().map(|(fa, fb)| ends_hash(&authored, *fa, *fb)).collect();
	let mut keys: Vec<Value> = spec_keys.iter().filter(|k| !(is_fill_key(k) && gaps.iter().any(|(fa, fb)| kf(k) > *fa && kf(k) < *fb))).cloned().collect();
	let (mut report, mut skipped, mut warnings) = (Vec::new(), Vec::new(), Vec::new());
	// targets come from the authored keys alone: a compile that already holds earlier fill keys can keep a foot planted
	// where the authored key moves it, and that pose would become the model's target
	let base = host.compile(&with_keys(&spec, &authored_of(&spec_keys)))?;
	let mut base_cache = HashMap::new();
	for (i, &(fa, fb)) in gaps.iter().enumerate() {
		let r = host.compile(&with_keys(&spec, &keys))?;
		let rb = Baked(&r.baked);
		let mut cache = HashMap::new();
		let safe = safe_gap(&authored, &rb, fa, fb);
		let reason = span_reason(&spec, &authored, &rb, fa, fb).or(if safe == Some("hold") || (opts.gate && safe.is_some()) { safe } else { None });
		if let Some(reason) = reason {
			skipped.push(Value::obj(vec![("f", fpair(fa, fb)), ("reason", Value::str(reason))]));
			report.push(Value::obj(vec![("f", fpair(fa, fb)), ("skipped", Value::str(reason))]));
			continue;
		}
		let check = gap_check(&rb, fa, fb, true);
		if let Some(far) = check.far {
			warnings.push(far.replacen("FILL_GAP_TOO_FAR: ", "fast leg (generated anyway): ", 1));
		}
		// a key the motion passes through gets 4 target poses (its velocity toward the next key); the last key or one
		// before a hold is a stop
		let next = authored_fs.iter().position(|f| *f == fb).map(|p| p as i64).unwrap_or(-1) + 1;
		let next = authored_fs.get(next as usize).copied();
		let hold_after = next.is_some_and(|n| safe_gap(&authored, &rb, fb, n) == Some("hold"));
		let n_target = if next.is_none() || hold_after { 1 } else { 4 };
		let mut poses = Vec::new();
		for n in [3.0, 2.0, 1.0, 0.0] {
			poses.push(pose_at(sk, &r.frames, &mut cache, fa - n * STEP)?);
		}
		for n in 0..n_target {
			poses.push(pose_at(sk, &base.frames, &mut base_cache, fb + n as f64 * STEP)?);
		}
		// timing "exact" keeps the authored key frames; a second call with a range asks how long the model would take
		let (exact, range) = gap_tokens(fa, fb)?;
		let ask = encode_poses(&poses, &range);
		let asked = host.run(&ask.0)?;
		let (res, align) = if opts.timing == "free" {
			(asked.clone(), ask.1)
		} else {
			let (feed, align) = encode_poses(&poses, &[exact]);
			(host.run(&feed)?, align)
		};
		let ms = if opts.timing == "free" { asked.ms } else { asked.ms + res.ms };
		let wants = math::round((asked.tokens * 4.0 - 6.0) * STEP);
		if (wants - (fb - fa)).abs() >= 6.0 {
			warnings.push(format!("timing f{}-f{}: {} frames, model wants ~{}{}", ntext(fa), ntext(fb), ntext(fb - fa), ntext(wants), if wants > fb - fa { " (rushed)" } else { " (drags)" }));
		}
		let motion = correct_motion(&decode_motion(&res.out, res.tokens, &align), &poses[3], &poses[4]);
		let mut dense = dense_channels(&motion, fa, fb, &rb, &Baked(&base.baked));
		despike_angles(&mut dense, Some(&rb), fa);
		hold_stance(&mut dense, fa, fb, &authored);
		pin_hands(&mut dense, fa, fb, &authored, &r.frames, sk);
		carry_hands(&mut dense, fa, fb, &spec, &authored, &rb);
		let mut ground_spec = spec.clone();
		let mut fix = match spec.get("fix") {
			Some(Value::Obj(f)) => Value::Obj(f.clone()),
			_ => Value::Obj(Vec::new()),
		};
		fix.set("slide", Value::Bool(false));
		ground_spec.set("fix", fix);
		let grounded = ground_soles(&mut dense, fa, &GapCtx { spec: &ground_spec, keys: &keys, sk }, host)?;
		let relaxed = relax_pops(&mut dense, fa, &GapCtx { spec: &spec, keys: &keys, sk }, host)?;
		let fill = sparse_keys(&dense, fa, &ends[i], TOL_SCALE);
		let qa_curve = gap_qa(&r, fa, fb);
		keys = merge(&keys, &fill);
		let qa_model = gap_qa(&*host.compile(&with_keys(&spec, &keys))?, fa, fb);
		let warp: f64 = to_fixed(((fb - fa) / STEP + 1.0) / (res.tokens * 4.0 - 6.0), 2).parse().unwrap_or(f64::NAN);
		let mut row = vec![("f", fpair(fa, fb)), ("tokens", Value::Num(res.tokens)), ("targets", Value::Num(n_target as f64)), ("modelWants", Value::Num(wants))];
		if warp != 1.0 {
			row.push(("warp", Value::Num(warp)));
		}
		row.push(("keys", Value::Num(fill.len() as f64)));
		if grounded > 0 {
			row.push(("grounded", Value::Num(grounded as f64)));
		}
		if relaxed > 0 {
			row.push(("relaxed", Value::Num(relaxed as f64)));
		}
		row.push(("qa", Value::Arr(vec![Value::Num(qa_curve.0 as f64), Value::Num(qa_model.0 as f64)])));
		row.push(("ms", Value::Num(math::round(ms))));
		report.push(Value::obj(row));
	}
	let (spans, notes) = spans_and_notes(&spec, &keys, host)?;
	let calls = report.iter().filter(|g| g.get("skipped").is_none()).count();
	let mut out = vec![("spec", with_keys(&spec, &keys)), ("mode", Value::str("native")), ("gaps", Value::Arr(report)), ("calls", Value::Num(calls as f64)), ("spans", spans)];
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
