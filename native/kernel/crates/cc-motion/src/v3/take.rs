//! Port of `src/motion3/take.js` (59 lines). Take v3: what the compiler bakes and the player reads. Bone rotations are
//! LOCAL quaternions on the Mixamo control bones, so playback writes them straight onto the rig; the hips also carry a
//! position. Everything is in the character's placement frame (its base position and yaw), in metres. Scene objects
//! the motion animates ride along in world space: one track per spec.objects key (a group: its root only). A switch
//! entry (C15) bakes only vis and lvl; a follow entry (C16) bakes pos/quat with hold on every frame; a free entry (C17)
//! bakes pos/quat (and vis/lvl when it names them); a carry that rides a moving body after its release marks those
//! frames `world`.
use super::edit_lanes::{CompiledOut, Lanes};
use super::edit_vals::{entries, get, nums, text, truthy, v3_of};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{apply, mul, quat_from_mat, ry, sub};
use cc_pose::m::motion3_compiler_skeleton::{to_local, Skeleton, State};

pub const TAKE_SCHEMA: &str = "cozyclay.take.v3";

/// One object track of a take.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjectTrack {
	pub pos: Option<Vec<f32>>,
	pub quat: Option<Vec<f32>>,
	pub vis: Option<Vec<u8>>,
	pub hold: Option<Vec<u8>>,
	pub world: Option<Vec<u8>>,
	pub lvl: Option<Vec<f32>>,
}

/// A take v3 (`bakeTake`'s answer); `meta` holds the caller's fields (spec, prompt, ...) in written order.
#[derive(Clone, Debug, PartialEq)]
pub struct TakeV3 {
	pub fps: f64,
	pub frame_count: usize,
	pub rig: String,
	pub bones: Vec<String>,
	pub rot: Vec<f32>,
	pub hips: Vec<f32>,
	pub objects: Vec<(String, ObjectTrack)>,
	pub placement: Value,
	pub meta: Vec<(String, Value)>,
}

fn f32s(v: &[f32]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x as f64)).collect())
}
fn u8s(v: &[u8]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x as f64)).collect())
}

impl TakeV3 {
	/// The take as a JSON value (typed arrays as number arrays), the JS's key order.
	pub fn to_value(&self) -> Value {
		let objects = self
			.objects
			.iter()
			.map(|(id, t)| {
				let mut f: Vec<(&str, Value)> = Vec::new();
				if let (Some(p), Some(q)) = (&t.pos, &t.quat) {
					f.push(("pos", f32s(p)));
					f.push(("quat", f32s(q)));
				}
				for (k, v) in [("vis", &t.vis), ("hold", &t.hold), ("world", &t.world)] {
					if let Some(v) = v {
						f.push((k, u8s(v)));
					}
				}
				if let Some(l) = &t.lvl {
					f.push(("lvl", f32s(l)));
				}
				(id.clone(), Value::obj(f))
			})
			.collect();
		let mut out = Value::obj(vec![
			("schema", Value::str(TAKE_SCHEMA)),
			("fps", Value::Num(self.fps)),
			("frameCount", Value::Num(self.frame_count as f64)),
			("rig", Value::str(self.rig.clone())),
			("bones", Value::Arr(self.bones.iter().map(|b| Value::str(b.clone())).collect())),
			("rot", f32s(&self.rot)),
			("hips", f32s(&self.hips)),
			("objects", Value::Obj(objects)),
			("placement", self.placement.clone()),
		]);
		for (k, v) in &self.meta {
			out.set(k, v.clone());
		}
		out
	}
}

/// `bakeTake(sk, out, placement, meta)`: out = a compile result; placement = { position: [x,y,z], yaw } of the
/// character (None: the origin, facing +Z).
pub fn bake_take<L: Lanes>(l: &L, sk: &Skeleton, out: &L::Out, placement: Option<&Value>, meta: Vec<(String, Value)>) -> TakeV3 {
	let placement = placement.cloned().unwrap_or_else(|| Value::obj(vec![("position", nums(&[0.0, 0.0, 0.0])), ("yaw", Value::Num(0.0))]));
	let f_n = out.frames_len();
	let b_n = sk.names.len();
	let mut rot = vec![0f32; f_n * b_n * 4];
	let mut hips = vec![0f32; f_n * 3];
	let un_yaw = ry(-get(&placement, "yaw").as_f64().unwrap_or(0.0));
	let position = v3_of(get(&placement, "position")).unwrap_or([f64::NAN; 3]);
	for f in 0..f_n {
		let Some(s) = out.state(f) else { continue };
		let local = State { p: s.p.iter().map(|p| p.map(|p| apply(&un_yaw, sub(p, position)))).collect(), r: s.r.iter().map(|r| r.map(|r| mul(&un_yaw, &r))).collect() };
		let (quats, h) = to_local(sk, &local);
		for (b, q) in quats.iter().enumerate().take(b_n) {
			for k in 0..4 {
				rot[(f * b_n + b) * 4 + k] = q[k] as f32;
			}
		}
		for k in 0..3 {
			hips[f * 3 + k] = h[k] as f32;
		}
	}
	// one track per spec.objects key: a body, or a group root its parts ride; `hold` marks the frames a carried record
	// is in hand, and every frame of a follow entry; a switch bakes vis/lvl only
	let f0 = out.f0();
	let mut objects = Vec::new();
	for (id, spec) in entries(get(out.spec(), "objects")) {
		let carried = l.is_carried(spec);
		let follows = l.is_follow(spec);
		let rides = carried || follows;
		let moves = !l.is_switch(spec);
		let named = rides || !moves || l.is_free(spec);
		let mut t = ObjectTrack::default();
		let (mut pos, mut quat) = if moves { (Some(vec![0f32; f_n * 3]), Some(vec![0f32; f_n * 4])) } else { (None, None) };
		let visible = text(get(spec, "visible"));
		let level = text(get(spec, "level"));
		let mut vis = (named && truthy(get(spec, "visible"))).then(|| vec![0u8; f_n]);
		let mut hold = rides.then(|| vec![0u8; f_n]);
		let mut lvl = (named && truthy(get(spec, "level"))).then(|| vec![0f32; f_n]);
		let (grab, release) = if carried { l.span_of(out, spec) } else { (0.0, 0.0) };
		let mut world = (carried && l.rider_of(out, id)).then(|| vec![0u8; f_n]);
		let baked_vis = vis.as_ref().and_then(|_| out.baked(&visible));
		let baked_lvl = lvl.as_ref().and_then(|_| out.baked(&level));
		for f in 0..f_n {
			let at = f as i64 + f0;
			if let Some(v) = vis.as_mut() {
				v[f] = if baked_vis.as_ref().and_then(|b| b.get(at as usize).copied()).unwrap_or(0.0) > 0.5 { 1 } else { 0 };
			}
			if let Some(v) = lvl.as_mut() {
				let x = baked_lvl.as_ref().and_then(|b| b.get(at as usize).copied()).unwrap_or(1.0);
				v[f] = crate::math::max(0.0, crate::math::min(4.0, x)) as f32;
			}
			if !moves {
				continue;
			}
			let Some(o) = l.root_pose_at(out, id, at) else { continue };
			let q = quat_from_mat(&o.r);
			for k in 0..3 {
				pos.as_mut().unwrap()[f * 3 + k] = o.pos[k] as f32;
			}
			for k in 0..4 {
				quat.as_mut().unwrap()[f * 4 + k] = q[k] as f32;
			}
			if let Some(h) = hold.as_mut() {
				h[f] = (follows || (at as f64 >= grab && at as f64 <= release)) as u8;
			}
			if let Some(w) = world.as_mut() {
				w[f] = (at as f64 > release) as u8;
			}
		}
		t.pos = pos.take();
		t.quat = quat.take();
		t.vis = vis;
		t.hold = hold;
		t.world = world;
		t.lvl = lvl;
		objects.push((id.clone(), t));
	}
	TakeV3 { fps: out.fps(), frame_count: f_n, rig: sk.model.clone(), bones: sk.names.clone(), rot, hips, objects, placement, meta }
}

/// `takeHips(take, f)`: the hips at frame f (rounded and clamped to the take).
pub fn take_hips(hips: &[f32], frame_count: usize, f: f64) -> [f64; 3] {
	let ff = crate::math::max(0.0, crate::math::min(frame_count as f64 - 1.0, crate::math::round(f))) as usize * 3;
	[0, 1, 2].map(|k| hips.get(ff + k).map(|x| *x as f64).unwrap_or(f64::NAN))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn hips_clamp_to_the_take() {
		let hips = [0.0, 1.0, 0.0, 0.5, 1.0, 0.0, 1.0, 1.0, 0.0];
		assert_eq!(take_hips(&hips, 3, -4.0), [0.0, 1.0, 0.0]);
		assert_eq!(take_hips(&hips, 3, 1.4), [0.5, 1.0, 0.0]);
		assert_eq!(take_hips(&hips, 3, 9.0), [1.0, 1.0, 0.0]);
	}
}
