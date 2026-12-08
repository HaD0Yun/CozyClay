//! Port of `src/motion3/take-baked.js` (62 lines at 7ce50923), lane pose-take: fix keys merged into an installed take
//! v3 (Pose mode's Merge, fix-islands.js mergeFixKeys). The merge is kept as patches beside the compiled take:
//! { bones: [name], frames: [source frame], rot: [x, y, z, w per frame per bone], hips?: [x, y, z per frame] }, in SOURCE
//! frames (before the timing edit, take-edit.js) so a later cut or speed change carries them along. `apply_baked`
//! writes them over a copy of the compiled arrays, in the order they were merged.
use super::motion3_take_edit::{is_identity_edit, js, normalize_take_edit, take_edit_layout};
use crate::trace::{self, Call, Res, TVal};
use cc_doc::math;
use std::sync::Arc as Rc;

/// `Math.round(value * 1e6) / 1e6`.
fn round(v: f64) -> f64 {
	math::round(v * 1e6) / 1e6
}

fn nlerp(a: &[f64], ia: usize, b: &[f64], ib: usize, t: f64) -> [f64; 4] {
	let at = |s: &[f64], i: usize| s.get(i).copied().unwrap_or(f64::NAN);
	let sign = if at(a, ia) * at(b, ib) + at(a, ia + 1) * at(b, ib + 1) + at(a, ia + 2) * at(b, ib + 2) + at(a, ia + 3) * at(b, ib + 3) < 0.0 { -1.0 } else { 1.0 };
	let mut out = [0.0; 4];
	let mut n = 0.0;
	for k in 0..4 {
		out[k] = at(a, ia + k) * (1.0 - t) + at(b, ib + k) * sign * t;
		n += out[k] * out[k];
	}
	let n = math::sqrt(n);
	let n = if n == 0.0 || n.is_nan() { 1.0 } else { n };
	out.map(|x| x / n)
}

fn nums(v: &TVal) -> Vec<f64> {
	match v {
		TVal::Typed(_, d) => d.to_vec(),
		TVal::Arr(a) => a.iter().map(TVal::num).collect(),
		_ => Vec::new(),
	}
}

/// `sourcePatch({ bones, start, end, rot, hips }, edit, sourceFrames)`: a patch read on the timeline (`rot` / `hips`
/// hold timeline frames start..end, densely) as a patch in source frames. `edit` is the take's timing edit (null: the
/// timeline is the source); `source_frames` the compiled take's frame count.
pub fn source_patch(patch: &TVal, edit: &TVal, source_frames: f64) -> TVal {
	let bones = js::arr(patch.get("bones")).to_vec();
	let (start, end) = (patch.get("start").num(), patch.get("end").num());
	let rot = nums(patch.get("rot"));
	let hips = if patch.get("hips").is_nullish() { None } else { Some(nums(patch.get("hips"))) };
	let b = bones.len();
	let normalized = normalize_take_edit(edit, source_frames);
	let (mut frames, mut out_rot, mut out_hips) = (Vec::new(), Vec::new(), Vec::new());
	let mut sample = |source: f64, at: f64| {
		let i0 = start.max(end.min(math::floor(at)));
		let i1 = end.min(i0 + 1.0);
		let t = 0f64.max(1f64.min(at - i0));
		frames.push(TVal::Num(source));
		let (r0, r1) = ((i0 - start) as usize, (i1 - start) as usize);
		for bi in 0..b {
			out_rot.extend(nlerp(&rot, (r0 * b + bi) * 4, &rot, (r1 * b + bi) * 4, t).map(|x| TVal::Num(round(x))));
		}
		if let Some(h) = &hips {
			for k in 0..3 {
				let at = |i: usize| h.get(i).copied().unwrap_or(f64::NAN);
				out_hips.push(TVal::Num(round(at(r0 * 3 + k) * (1.0 - t) + at(r1 * 3 + k) * t)));
			}
		}
	};
	if !normalized.truthy() || is_identity_edit(&normalized, source_frames) {
		let mut fr = start;
		while fr <= end {
			sample(fr, fr);
			fr += 1.0;
		}
	} else {
		for seg in js::arr(&take_edit_layout(&normalized)) {
			let g = |k: &str| seg.get(k).num();
			let mut s = g("sourceStart");
			while s <= g("sourceEnd") {
				let at = if g("timelineFrames") <= 1.0 || g("sourceEnd") == g("sourceStart") {
					g("timelineStart")
				} else {
					g("timelineStart") + ((s - g("sourceStart")) / (g("sourceEnd") - g("sourceStart"))) * (g("timelineFrames") - 1.0)
				};
				if at >= start - 1e-6 && at <= end + 1e-6 {
					sample(s, at);
				}
				s += 1.0;
			}
		}
	}
	let mut out = js::obj(vec![("bones", TVal::Arr(bones)), ("frames", TVal::Arr(frames)), ("rot", TVal::Arr(out_rot))]);
	if hips.is_some() {
		js::set(&mut out, "hips", TVal::Arr(out_hips));
	}
	out
}

/// `normalizeBaked(value)`: saved patches checked; Null when there are none (or they are not patches).
pub fn normalize_baked(value: &TVal) -> TVal {
	let TVal::Arr(list) = value else { return TVal::Null };
	if list.is_empty() {
		return TVal::Null;
	}
	let ok = list.iter().all(|p| {
		let (TVal::Arr(bones), TVal::Arr(frames), TVal::Arr(rot)) = (p.get("bones"), p.get("frames"), p.get("rot")) else { return false };
		p.truthy()
			&& bones.iter().all(js::is_str)
			&& frames.iter().all(js::is_int)
			&& rot.len() == frames.len() * bones.len() * 4
			&& rot.iter().all(js::finite)
			&& match p.get("hips") {
				TVal::Undef => true,
				TVal::Arr(h) => h.len() == frames.len() * 3 && h.iter().all(js::finite),
				_ => false,
			}
	});
	if !ok {
		return TVal::Null;
	}
	TVal::Arr(
		list.iter()
			.map(|p| {
				let mut o = js::obj(vec![("bones", p.get("bones").clone()), ("frames", p.get("frames").clone()), ("rot", p.get("rot").clone())]);
				if p.get("hips").truthy() {
					js::set(&mut o, "hips", p.get("hips").clone());
				}
				o
			})
			.collect(),
	)
}

/// `applyBaked(take)`: the compiled take with its `baked` patches written in; the same take when there are none.
pub fn apply_baked(take: &TVal) -> TVal {
	let baked = if take.truthy() { normalize_baked(take.get("baked")) } else { TVal::Null };
	if !baked.truthy() || !take.get("rot").truthy() {
		return take.clone();
	}
	let names: Vec<&str> = js::arr(take.get("bones")).iter().map(TVal::str).collect();
	let b = names.len();
	let frame_count = take.get("frameCount").num();
	let mut rot = nums(take.get("rot"));
	// `new Float32Array(take.hips)`: an array that is not one gives an empty copy
	let mut hips = nums(take.get("hips"));
	for patch in js::arr(&baked) {
		let pb = js::arr(patch.get("bones"));
		let index: Vec<Option<usize>> = pb.iter().map(|n| names.iter().position(|x| *x == n.str())).collect();
		let prot = js::arr(patch.get("rot"));
		let phips = js::arr(patch.get("hips"));
		for (i, frame) in js::arr(patch.get("frames")).iter().enumerate() {
			let frame = frame.num();
			if frame < 0.0 || frame >= frame_count {
				continue;
			}
			let fr = frame as usize;
			for (j, bi) in index.iter().enumerate() {
				let Some(bi) = bi else { continue };
				for k in 0..4 {
					let at = (fr * b + bi) * 4 + k;
					if at < rot.len() {
						rot[at] = prot[(i * pb.len() + j) * 4 + k].num() as f32 as f64;
					}
				}
			}
			if !phips.is_empty() {
				for k in 0..3 {
					let at = fr * 3 + k;
					if at < hips.len() {
						hips[at] = phips[i * 3 + k].num() as f32 as f64;
					}
				}
			}
		}
	}
	let mut out = js::copy(take);
	js::set(&mut out, "rot", TVal::Typed("Float32Array".into(), Rc::new(rot)));
	js::set(&mut out, "hips", TVal::Typed("Float32Array".into(), Rc::new(hips)));
	out
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("normalizeBaked", |c: &mut Call| -> Res<TVal> { Ok(normalize_baked(c.arg(0))) }),
	("applyBaked", |c: &mut Call| -> Res<TVal> { Ok(apply_baked(c.arg(0))) }),
];
