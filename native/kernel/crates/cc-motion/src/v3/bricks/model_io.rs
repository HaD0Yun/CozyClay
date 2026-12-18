//! Port of src/motion3/bricks/model-io.js: the MotionBricks SOMA model's tensors, SOMA poses -> the seven inputs, the
//! raw output -> SOMA poses. A port of the upstream encode/decode kernels (Apache-2.0): the poses are turned so the last
//! context pose faces +X with its hips over the origin, and the output is turned back. No endpoint correction here.
//! SOMA space throughout.
use super::{add, apply, cross, mul, norm, soma_fk, sub, t, Pose, M, V};
use cc_doc::math;
use cc_doc::Value;

const FPS: f64 = 30.0;
const NJ: usize = 30;
pub const FEAT: usize = 366;
const ROT0: usize = 5 + (NJ - 1) * 3;
pub const MIN_TOKENS: i64 = 6;
pub const MAX_TOKENS: i64 = 16;

/// One input tensor: its numbers (float32 values, or int32), dims and type.
#[derive(Clone, Debug, PartialEq)]
pub struct Tensor {
	pub data: Vec<f64>,
	pub dims: Vec<usize>,
	pub int: bool,
}

/// The seven inputs, in the order the JS feed object lists them.
#[derive(Clone, Debug, PartialEq)]
pub struct Feed(pub Vec<(&'static str, Tensor)>);

impl Feed {
	/// `{ name: { data, dims, type } }` (the host makes the typed arrays).
	pub fn to_value(&self) -> Value {
		Value::Obj(
			self.0
				.iter()
				.map(|(k, t)| {
					let data = Value::Arr(t.data.iter().map(|x| Value::Num(*x)).collect());
					let dims = Value::Arr(t.dims.iter().map(|d| Value::Num(*d as f64)).collect());
					(k.to_string(), Value::obj(vec![("data", data), ("dims", dims), ("type", Value::str(if t.int { "int32" } else { "float32" }))]))
				})
				.collect(),
		)
	}
}

/// How the request was turned: the alignment origin and rotation (decodeMotion turns the output back with them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Align {
	pub ap: V,
	pub ar: M,
}

fn rot_y(th: f64) -> M {
	let (c, s) = (math::cos(th), math::sin(th));
	[[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

fn heading(p: &[V]) -> f64 {
	let (r, l) = (p[super::sid("RightLeg")], p[super::sid("LeftLeg")]);
	let (ax, az) = (r[0] - l[0], r[2] - l[2]);
	let n = super::hypot(&[ax, az]);
	if n > 1e-6 {
		math::atan2(az / n, -ax / n)
	} else {
		0.0
	}
}

fn f32v(x: f64) -> f64 {
	x as f32 as f64
}

/// `encodePoses(poses, tokens)`: 4 context + 1..4 target SOMA poses (30 fps apart within each group), the allowed token
/// counts -> the feed and the alignment.
pub fn encode_poses(poses: &[Pose], tokens: &[i64]) -> (Feed, Align) {
	let n_target = poses.len() as i64 - 4;
	let mut slots: Vec<&Pose> = poses.iter().collect();
	while slots.len() < 8 {
		let last = *slots.last().expect("poses");
		slots.push(last);
	}
	let ctx = slots[3];
	let cur = heading(&ctx.p);
	let ap = [ctx.p[0][0], 0.0, ctx.p[0][2]];
	let ar = rot_y(cur - math::PI / 2.0);
	let ai = t(&ar);
	let pos: Vec<Vec<V>> = slots.iter().map(|p| p.p.iter().map(|q| apply(&ai, sub(*q, ap))).collect()).collect();
	let rots: Vec<Vec<M>> = slots.iter().map(|p| p.r.iter().map(|r| mul(&ai, r)).collect()).collect();
	let (mut gr, mut lr, mut lp) = (vec![0.0; 8 * 5], vec![0.0; 8 * 4], vec![0.0; 8 * 267]);
	for f in 0..8 {
		let nx = if f == 3 { f } else { (f + 1).min(7) };
		let (h, hn) = (heading(&pos[f]), heading(&pos[nx]));
		let dh = math::atan2(math::sin(hn - h), math::cos(hn - h));
		let hip = pos[f][0];
		gr[f * 5..f * 5 + 5].copy_from_slice(&[hip[0], hip[1], hip[2], math::cos(h), math::sin(h)].map(f32v));
		lr[f * 4..f * 4 + 4].copy_from_slice(&[dh * FPS, (pos[nx][0][0] - hip[0]) * FPS, (pos[nx][0][2] - hip[2]) * FPS, hip[1]].map(f32v));
		for j in 1..NJ {
			let o = f * 267 + (j - 1) * 3;
			lp[o..o + 3].copy_from_slice(&[pos[f][j][0] - hip[0], pos[f][j][1], pos[f][j][2] - hip[2]].map(f32v));
		}
		for j in 0..NJ {
			let r = rots[f][j];
			let o = f * 267 + 87 + j * 6;
			lp[o..o + 6].copy_from_slice(&[r[0][0], r[1][0], r[2][0], r[0][1], r[1][1], r[2][1]].map(f32v));
		}
	}
	let m: Vec<f64> = (0..8).map(|i| if (i as i64) < 4 + n_target { 1.0 } else { 0.0 }).collect();
	let mut ml = m.clone();
	ml[3] = 0.0;
	if let Some(x) = usize::try_from(3 + n_target).ok().and_then(|i| ml.get_mut(i)) {
		*x = 0.0;
	}
	let allowed: Vec<f64> = (0..(MAX_TOKENS - MIN_TOKENS + 1)).map(|i| if tokens.contains(&(i + MIN_TOKENS)) { 1.0 } else { 0.0 }).collect();
	let f = |data: Vec<f64>, dims: Vec<usize>| Tensor { data, dims, int: false };
	let i = |data: Vec<f64>, dims: Vec<usize>| Tensor { data, dims, int: true };
	let feed = Feed(vec![
		("global_root_values", f(gr, vec![1, 8, 5])),
		("has_global_root_values", i(m.clone(), vec![1, 8])),
		("local_root_values", f(lr, vec![1, 8, 4])),
		("has_local_root_values", i(ml, vec![1, 8])),
		("local_poses", f(lp, vec![1, 8, 267])),
		("has_local_poses", i(m, vec![1, 8])),
		("allowed_pred_num_tokens", i(allowed, vec![1, (MAX_TOKENS - MIN_TOKENS + 1) as usize])),
	]);
	(feed, Align { ap, ar })
}

fn rot6d(o: &[f64], at: usize) -> M {
	let x = norm([o[at], o[at + 1], o[at + 2]]);
	let z = norm(cross(x, [o[at + 3], o[at + 4], o[at + 5]]));
	let y = cross(z, x);
	[[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]]
}

/// `decodeMotion(out, tokens, align)`: the raw output (64 x 366) and the chosen token count -> the 4n-6 valid frames as
/// SOMA poses with their contacts.
pub fn decode_motion(out: &[f64], tokens: f64, align: &Align) -> Vec<Pose> {
	let n = (tokens * 4.0 - 6.0).max(0.0) as usize;
	let mut frames = Vec::with_capacity(n);
	for k in 0..n {
		let o = (3 + k) * FEAT;
		if o + FEAT > out.len() {
			break;
		}
		let r: Vec<M> = (0..NJ).map(|j| mul(&align.ar, &rot6d(out, o + ROT0 + j * 6))).collect();
		let root = add(align.ap, apply(&align.ar, [out[o], out[o + 1], out[o + 2]]));
		let contacts = [0, 1, 2, 3].map(|i| 0f64.max(1f64.min(out[o + FEAT - 4 + i])));
		frames.push(Pose { root: None, p: soma_fk(root, &r), r, contacts: Some(contacts) });
	}
	frames
}

#[cfg(test)]
mod tests {
	use super::*;

	fn stand() -> Pose {
		let r = vec![[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]; 30];
		let root = [0.3, 1.0, -0.2];
		Pose { root: Some(root), p: soma_fk(root, &r), r, contacts: None }
	}

	#[test]
	fn the_feed_has_the_seven_inputs_and_masks() {
		let p = stand();
		let (feed, align) = encode_poses(&[p.clone(), p.clone(), p.clone(), p.clone(), p], &[8, 9]);
		let names: Vec<&str> = feed.0.iter().map(|(k, _)| *k).collect();
		assert_eq!(names, ["global_root_values", "has_global_root_values", "local_root_values", "has_local_root_values", "local_poses", "has_local_poses", "allowed_pred_num_tokens"]);
		// one target: slots 0..4 have data, slot 3 and slot 4 carry no local root
		assert_eq!(feed.0[1].1.data, [1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
		assert_eq!(feed.0[3].1.data, [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
		assert_eq!(feed.0[6].1.data, [0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
		// the hips over the origin: x and z of the root are 0 after alignment
		assert!(feed.0[0].1.data[0].abs() < 1e-6 && feed.0[0].1.data[2].abs() < 1e-6);
		assert_eq!(align.ap, [0.3, 0.0, -0.2]);
	}

	#[test]
	fn a_decoded_frame_turns_back_onto_the_alignment() {
		let align = Align { ap: [1.0, 0.0, 2.0], ar: rot_y(0.0) };
		let mut out = vec![0.0; 64 * FEAT];
		for k in 0..10 {
			let o = (3 + k) * FEAT;
			out[o + 1] = 0.9;
			for j in 0..NJ {
				let a = o + ROT0 + j * 6;
				out[a] = 1.0;
				out[a + 4] = 1.0;
			}
			out[o + FEAT - 1] = 2.0;
		}
		let frames = decode_motion(&out, 6.0, &align);
		assert_eq!(frames.len(), 18);
		assert_eq!(frames[0].p[0], [1.0, 0.9, 2.0]);
		assert_eq!(frames[0].contacts, Some([0.0, 0.0, 0.0, 1.0]));
		assert_eq!(frames[0].r[5], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
	}
}
