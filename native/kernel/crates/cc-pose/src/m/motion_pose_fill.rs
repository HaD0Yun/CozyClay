//! Port of `src/motion/pose-fill.js` (49 lines at 7ce50923), lane pose-take: Pose mode's Fill hand-over. K keys the
//! whole body plus where the character stands at the playhead; Fill turns the keyed frames into authored spec keys
//! (motion3/bricks/authored-keys.js) and hands them to motion.fill (MotionBricks between them: a model, not ported
//! here). A keyed frame is read off the live rig posed at that frame, in the character's own space; without a take its
//! placement key puts it on the floor.
use super::motion3_bricks_authored_keys::{authored_channels, authored_frames, authored_spec, place_state, AUTHORED_LABEL};
use super::motion3_bricks_forward::channels_tval;
use super::motion3_bricks_soma::m3::{apply, ry, M, V};
use super::motion3_take_edit::js;
use crate::trace::{self, Call, Res, TVal};
use crate::types::Rig;
use cc_view::scene::three_object::{decompose, invert, q_invert, q_mul, M4};

/// poses.js `normalizeBoneName(name)` (lane pose-rig): the recorded answer under a trace check.
fn normalize_bone_name(name: &str) -> String {
	trace::answer("poses.js#normalizeBoneName").unwrap_or_else(|| super::poses::normalize_bone_name(name)).str().to_string()
}

/// `rigState(rig, sk)`: the posed rig as a compiler frame state: world rotations under the hips' parent, positions in
/// the character group (m). `names` are the compiler skeleton's bone names (sk.names). None where the JS throws (a rig
/// without hips).
pub fn rig_state(rig: &Rig, names: &[String]) -> Option<(Vec<V>, Vec<M>)> {
	let mut first: Vec<(String, usize)> = Vec::new();
	for (i, n) in rig.nodes.iter().enumerate() {
		if n.kind == crate::types::NodeKind::Bone {
			let k = normalize_bone_name(&n.name);
			if !first.iter().any(|(x, _)| *x == k) {
				first.push((k, i));
			}
		}
	}
	let find = |name: &str| -> Option<usize> {
		let t = normalize_bone_name(name);
		first.iter().find(|(n, _)| *n == t || n.ends_with(&t)).map(|(_, b)| *b)
	};
	let hips = find("Hips")?;
	let world_q = |i: usize| decompose(&rig.world[i]).1;
	let parent_world: M4 = rig.world[rig.nodes[hips].parent?];
	let under = q_invert(decompose(&parent_world).1);
	// (rig.parent ?? rig).matrixWorld: the character group the rig stands in
	let to_group = invert(&rig.parent_world);
	let (mut p, mut r) = (Vec::new(), Vec::new());
	for name in names {
		let bone = find(name).unwrap_or(hips);
		let w = &rig.world[bone];
		let at = cc_view::scene::three_object::apply_m4([w[12], w[13], w[14]], &to_group);
		p.push(at);
		let e = cc_view::handles::three::rotation_from_quat(q_mul(under, world_q(bone)));
		r.push([[e[0], e[4], e[8]], [e[1], e[5], e[9]], [e[2], e[6], e[10]]]);
	}
	Some((p, r))
}

/// `placementOf(entry, ikKeys, frame)`: where the character stands at `frame` (its placement keys, else its stage
/// spot), as { x, z, rot }.
pub fn placement_of(entry: &TVal, ik_keys: &TVal, frame: f64) -> TVal {
	let rows = trace::answer("motion/placement-keys.js#placementRows").unwrap_or_else(|| super::motion_placement_keys::placement_rows(ik_keys));
	let at = trace::answer("motion/placement-keys.js#samplePlacement").unwrap_or_else(|| super::motion_placement_keys::sample_placement(&rows, frame));
	if !at.is_nullish() {
		return at;
	}
	let or0 = |v: &TVal| if v.is_nullish() { TVal::Num(0.0) } else { v.clone() };
	js::obj(vec![("x", or0(entry.get("x"))), ("z", or0(entry.get("z"))), ("rot", or0(entry.get("rot")))])
}

/// What poseKeysSpec reads of the Studio: the compiler skeleton of a model, and each keyed frame's channels.
pub trait PoseFillHost {
	/// motion3/rigs/index.js `skeletonFor(model)`: the compiler skeleton (or Null).
	fn skeleton_for(&mut self, model: &TVal) -> TVal;
	/// The authored channels of frame `f`: the rig posed there (`poseRigAt(f)`, refused when it is not loaded), read
	/// by `rig_state`, placed by `place` when there is one, through `authored_channels`.
	fn channels_at(&mut self, f: f64, sk: &TVal, place: Option<[f64; 3]>) -> Res<TVal>;
	/// `placementOf(entry, ikKeys, frame)`.
	fn placement_at(&mut self, entry: &TVal, ik_keys: &TVal, frame: f64) -> TVal {
		placement_of(entry, ik_keys, frame)
	}
}

/// The Studio's own `channels_at`: `rig` is poseRigAt(f).
pub fn channels_of_rig(rig: Option<&Rig>, sk: &TVal, place: Option<[f64; 3]>) -> Res<TVal> {
	let rig = rig.ok_or_else(|| js::error("The character rig is not loaded."))?;
	let names: Vec<String> = js::arr(sk.get("names")).iter().map(|n| n.str().to_string()).collect();
	let (mut p, mut r) = rig_state(rig, &names).ok_or_else(|| js::type_error("Cannot read properties of null (reading 'parent')"))?;
	if let Some([x, z, rot]) = place {
		(p, r) = place_state(&p, &r, x, z, rot);
	}
	let index = super::motion3_bricks_reverse::index_of(sk);
	authored_channels(&index, &p, &r).map(|ch| channels_tval(&ch)).ok_or_else(|| js::type_error("Cannot read properties of undefined"))
}

/// `poseKeysSpec({ entry, ikKeys, take, frameCount, poseRigAt })`: the authored spec of a character's keyed frames:
/// { spec, frames (authored), keyed }.
pub fn pose_keys_spec(host: &mut dyn PoseFillHost, entry: &TVal, ik_keys: &TVal, take: &TVal, frame_count: f64) -> Res<TVal> {
	let mut keyed: Vec<TVal> = Vec::new();
	for row in js::arr(ik_keys) {
		let f = row.get("frame");
		if !keyed.iter().any(|k| k == f || (k.num().is_nan() && f.num().is_nan())) {
			keyed.push(f.clone());
		}
	}
	let frames = authored_frames(&keyed.iter().map(TVal::num).collect::<Vec<_>>());
	let sk = host.skeleton_for(entry.get("model"));
	if !sk.truthy() {
		return Err(js::error(format!("{} is not a rig the fill can drive", js::text(entry.get("model")))));
	}
	let mut keys = Vec::new();
	for &f in &frames {
		// without a take the body stands at its placement key; a take already carries its root travel in the hips
		let place = if take.truthy() {
			None
		} else {
			let at = host.placement_at(entry, ik_keys, f);
			let num = |v: &TVal| if v.is_nullish() { 0.0 } else { v.num() };
			let (ex, ez, erot) = (num(entry.get("x")), num(entry.get("z")), num(entry.get("rot")));
			let d = apply(&ry(-erot), [at.get("x").num() - ex, 0.0, at.get("z").num() - ez]);
			Some([d[0], d[2], at.get("rot").num() - erot])
		};
		keys.push((TVal::Num(f), host.channels_at(f, &sk, place)?));
	}
	let last = frames.last().copied().unwrap_or(f64::NAN);
	let spec = authored_spec(frame_count.max(last + 1.0), &keys, AUTHORED_LABEL);
	let mut sorted = keyed;
	sorted.sort_by(|a, b| (a.num() - b.num()).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	Ok(js::obj(vec![("spec", spec), ("frames", TVal::Arr(frames.into_iter().map(TVal::Num).collect())), ("keyed", TVal::Arr(sorted))]))
}

/// The trace check's host: the skeleton, the placements and each frame's channels as the recording has them (the rig
/// poseRigAt gave is not recorded, so rig_state is not checked here).
struct Recorded;
impl PoseFillHost for Recorded {
	fn skeleton_for(&mut self, model: &TVal) -> TVal {
		trace::answer("motion3/rigs/index.js#skeletonFor").unwrap_or_else(|| super::motion3_rigs_index::skeleton_for(model.str()))
	}
	fn placement_at(&mut self, entry: &TVal, ik_keys: &TVal, frame: f64) -> TVal {
		trace::answer("motion/pose-fill.js#placementOf").unwrap_or_else(|| placement_of(entry, ik_keys, frame))
	}
	fn channels_at(&mut self, _f: f64, _sk: &TVal, _place: Option<[f64; 3]>) -> Res<TVal> {
		// past the recorded calls (the hook keeps 2,000 sub-calls a sample) the channels are unknown: compared as cut
		Ok(trace::answer("motion3/bricks/authored-keys.js#authoredChannels").unwrap_or(TVal::Cut))
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("poseKeysSpec", |c: &mut Call| -> Res<TVal> {
		let a = c.arg(0).clone();
		pose_keys_spec(&mut Recorded, a.get("entry"), a.get("ikKeys"), a.get("take"), a.get("frameCount").num())
	}),
	("placementOf", |c: &mut Call| -> Res<TVal> { Ok(placement_of(c.arg(0), c.arg(1), trace::num(c.arg(2)))) }),
];
