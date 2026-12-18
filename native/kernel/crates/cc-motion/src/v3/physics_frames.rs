//! Port of `src/motion3/physics-frames.js` (73 lines). The frames QA measured, rebuilt from an installed take v3
//! (take.rs bake_take): world joint positions per frame, the skeleton and the obstacle boxes per frame, so QA's own
//! functions read the pose the viewport plays.
//!   frames[f].s   { P, R }: fk of the take's frame f, turned by the placement yaw and moved to its position; a take of a
//!                 body of another scale (take.scale) has its joints times that scale
//!   objectsAt(f)  the authored records as motion boxes (scene.rs), the way compile.js objectTracks lays them out: a
//!                 record a carry or a follow moves is not an obstacle; one a free or hinge entry moves stands where the
//!                 take's track puts its mover
//! The viewport's copy of the same reading (the physics overlay) is cc-viewport `physics_view.rs` take_out; this one is
//! the session's (motion.compile's blocking marks, commands/motion3.js).
use super::edit_lanes::{Body, Ctx, Lanes, Pose};
use super::edit_vals::{entries, get, v3_of};
use super::scene::{groups_of, motion_scene};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, mat_from_quat, mul, ry, scale, M3, V};
use cc_pose::m::motion3_compiler_skeleton::{fk_typed, Skeleton, State};
use cc_pose::m::motion3_rigs_index::skeleton_for_typed;
use std::sync::Arc;

/// A take's track: pos (3 a frame), quat (4 a frame).
pub struct Track<'a> {
	pub pos: Option<&'a [f32]>,
	pub quat: Option<&'a [f32]>,
}

/// `trackPose(track, f)`: the world pose of a track at frame f, or None when it has none there.
pub fn track_pose(track: &Track, f: i64) -> Option<Pose> {
	let (p, q) = (track.pos?, track.quat?);
	if f < 0 || ((f + 1) * 3) as usize > p.len() {
		return None;
	}
	let f = f as usize;
	let at = |s: &[f32], i: usize| s.get(i).map(|x| *x as f64).unwrap_or(f64::NAN);
	Some(Pose { pos: [at(p, f * 3), at(p, f * 3 + 1), at(p, f * 3 + 2)], r: mat_from_quat([at(q, f * 4), at(q, f * 4 + 1), at(q, f * 4 + 2), at(q, f * 4 + 3)]) })
}

/// The take as takeOut reads it.
pub struct TakeIn<'a> {
	pub schema: &'a str,
	pub rig: &'a str,
	pub frame_count: usize,
	pub fps: Option<f64>,
	pub bones: &'a [String],
	pub rot: &'a [f32],
	pub hips: &'a [f32],
	/// placement { position, yaw }
	pub placement: &'a Value,
	pub scale: Option<f64>,
	pub spec: &'a Value,
	/// object id -> its track
	pub objects: Vec<(String, Track<'a>)>,
}

/// `takeOut`'s answer: the `out` QA reads.
pub struct TakeOut {
	pub sk: Arc<Skeleton>,
	pub frames: Vec<State>,
	pub spec: Value,
	pub scene: Value,
	pub fps: f64,
	pub frame_count: usize,
	/// objectsAt(f) for every frame of the take (the JS builds them on first use).
	pub boxes: Vec<Vec<(String, Body)>>,
}

/// The obstacle boxes of frame f (compile.js objectTracks obstacles, the movers read from the take's tracks).
fn obstacles_at<L: Lanes>(l: &L, take: &TakeIn, spec: &Value, scene: &Value, groups: &Value, f: i64) -> Vec<(String, Body)> {
	let mut out = Vec::new();
	let objects = get(spec, "objects");
	for (id, o) in entries(get(scene, "objects")) {
		let ancestors: Vec<String> = super::edit_vals::arr(get(o, "ancestors")).iter().map(super::edit_vals::text).collect();
		let mover = std::iter::once(id.clone()).chain(ancestors).find(|k| l.moves_record(get(objects, k)));
		let entry = mover.as_ref().map(|m| get(objects, m)).filter(|e| !e.is_null());
		let Some(entry) = entry else {
			out.push((id.clone(), Body::from_value(o)));
			continue;
		};
		if l.is_carried(entry) || l.is_follow(entry) {
			continue;
		}
		let mover = mover.unwrap();
		let pose = take.objects.iter().find(|(k, _)| *k == mover).and_then(|(_, t)| track_pose(t, f));
		let rest = match get(get(scene, "objects"), &mover) {
			Value::Null => get(groups, &mover),
			r => r,
		};
		let rest = (!rest.is_null()).then(|| Pose::from_value(rest));
		match (pose, rest) {
			(Some(pose), Some(rest)) => {
				let placed = l.compose(&pose, &l.relative(&rest, &Pose::from_value(o)));
				let mut b = Body::from_value(o);
				b.pos = placed.pos;
				b.r = placed.r;
				b.has_r = true;
				out.push((id.clone(), b));
			}
			_ => out.push((id.clone(), Body::from_value(o))),
		}
	}
	out
}

/// Reconstruct only requested poses while retaining the original timeline indices.
/// Raw tracks share this step but supply their own object tracks and unexpanded spec.
pub(super) fn pose_frames(sk: &Skeleton, take: &TakeIn, wanted: impl Fn(usize) -> bool) -> Vec<State> {
	let b = take.bones.len();
	let slot: Vec<Option<usize>> = take.bones.iter().map(|n| sk.idx(n)).collect();
	let yaw: M3 = ry(get(take.placement, "yaw").as_f64().unwrap_or(0.0));
	let at: V = v3_of(get(take.placement, "position")).unwrap_or([0.0; 3]);
	let size = take.scale.unwrap_or(1.0);
	let rd = |i: usize| take.rot.get(i).map(|x| *x as f64).unwrap_or(f64::NAN);
	let hd = |i: usize| take.hips.get(i).map(|x| *x as f64).unwrap_or(f64::NAN);
	let mut frames = Vec::with_capacity(take.frame_count);
	for f in 0..take.frame_count {
		if !wanted(f) {
			frames.push(State { p: Vec::new(), r: Vec::new() });
			continue;
		}
		let mut quats: Vec<Option<[f64; 4]>> = vec![Some([0.0, 0.0, 0.0, 1.0]); sk.names.len()];
		for (bi, s) in slot.iter().enumerate() {
			if let Some(s) = s {
				let i = (f * b + bi) * 4;
				quats[*s] = Some([rd(i), rd(i + 1), rd(i + 2), rd(i + 3)]);
			}
		}
		let local = fk_typed(sk, &quats, [hd(f * 3), hd(f * 3 + 1), hd(f * 3 + 2)]);
		frames.push(State {
			p: local.p.iter().map(|p| p.map(|p| add(at, apply(&yaw, if size == 1.0 { p } else { scale(p, size) })))).collect(),
			r: local.r.iter().map(|r| r.map(|r| mul(&yaw, &r))).collect(),
		});
	}
	frames
}

/// `takeOut(take, objects)`: the `out` QA reads, from take v3 `take` over the authored records `objects`; None for
/// another take or a body motion3 cannot drive. spec is the take's spec with its skills expanded (as stored when it
/// cannot expand).
pub fn take_out<L: Lanes>(l: &L, take: &TakeIn, objects: &[Value]) -> Option<TakeOut> {
	if take.schema != "cozyclay.take.v3" || take.frame_count == 0 {
		return None;
	}
	let sk = skeleton_for_typed(take.rig)?;
	let frames = pose_frames(&sk, take, |_| true);
	let scene = motion_scene(objects);
	let spec = l.expand_use(take.spec, &mut Ctx::new(&sk, &scene, true)).map(|(s, _)| s).unwrap_or_else(|_| if take.spec.is_null() { Value::Obj(Vec::new()) } else { take.spec.clone() });
	let groups = groups_of(&scene);
	let boxes = (0..take.frame_count).map(|f| obstacles_at(l, take, &spec, &scene, &groups, f as i64)).collect();
	Some(TakeOut { sk, frames, spec, scene, fps: take.fps.unwrap_or(24.0), frame_count: take.frame_count, boxes })
}

impl TakeOut {
	/// `objectsAt(f)`: f clamped to the take.
	pub fn objects_at(&self, f: i64) -> &[(String, Body)] {
		let i = f.clamp(0, self.frame_count as i64 - 1) as usize;
		&self.boxes[i]
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn track_pose_reads_a_frame() {
		let pos = [0.0f32, 0.0, 0.0, 1.0, 2.0, 3.0];
		let quat = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
		let t = Track { pos: Some(&pos), quat: Some(&quat) };
		let p = track_pose(&t, 1).unwrap();
		assert_eq!(p.pos, [1.0, 2.0, 3.0]);
		assert_eq!(p.r, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
		assert!(track_pose(&t, 2).is_none());
		assert!(track_pose(&t, -1).is_none());
		assert!(track_pose(&Track { pos: None, quat: Some(&quat) }, 0).is_none());
	}
}
