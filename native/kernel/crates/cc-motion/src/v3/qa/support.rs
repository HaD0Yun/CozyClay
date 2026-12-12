//! qa/support.js. What carries a body whose soles are off the ground, from the skin model (#1125), for FLOAT (style.js
//! airRuns): any skin but the feet (the trunk, the neck, the head, an arm or a leg: floor.js visitSkin) within NEAR of
//! the ground under it (the floor or an object's top, ground.js), or a palm or a finger within NEAR of a scene body (one
//! it holds or presses: a bar, a hold, a crate's side). A body part that near a surface is not in the air; one farther
//! than NEAR from every surface is, and FLOAT judges those frames.
//! Physics bench v2 (2026-11-07): the joint capsules carried the body only by the trunk within 4 cm and the hands'
//! joints within 6 cm, so FLOAT stayed open where knees, shins, forearms, the head or the back lay on the floor: trip-run
//! r1 f61-94 (the skin 1.4-4.8 cm over the floor there, then 5.5 cm on the two frames before the feet came down), rolls
//! r1 f38-42 (the head on the mat), crawl r1 beside GROUND groups that said the same body was in the floor. Lying bodies
//! the agents had placed by the capsules ride 3-4.4 cm over the floor on the skin (rolls r1 f49-59), so NEAR is 5 cm,
//! not the 2 cm a resting skin sits at: what lies 2-5 cm over a surface is a gap, not a flight.
use super::seam_b::{cm, ix, mat, truthy, v3_of, JsVal, Out, M3, V3};
use crate::math as jm;

/// A body part within this (m) of a surface is on it, not in the air.
pub const NEAR: f64 = 0.05;
const HAND_JOINTS: [&str; 2] = ["LeftHand", "RightHand"];
const HAND_REACH: f64 = 0.25;
/// ground.js SINK: a top up to this far over a point is still the ground under it. A box whose up is within 8 deg of
/// the world's has a flat top.
const SINK: f64 = 0.05;
const UPRIGHT: f64 = 0.99;
/// No skin lies farther than this (m) below the lowest joint: 15.2 cm at most on the 30 bench v2 takes (rolls r2 f36).
const SKIN_REACH: f64 = 0.2;

/// /^(hand|fingers)_[lr]$/
fn is_hand_part(p: &str) -> bool {
	let rest = p.strip_prefix("hand_").or_else(|| p.strip_prefix("fingers_"));
	matches!(rest, Some("l") | Some("r"))
}

/// A box for boxDist: its pose, its half sizes and its turn transposed (RT).
#[derive(Clone, Debug)]
pub struct BoxT {
	pub pos: V3,
	pub half: V3,
	pub rt: M3,
}
impl BoxT {
	pub fn of(b: &JsVal) -> BoxT {
		let r = mat(b.get("R")).unwrap_or([[f64::NAN; 3]; 3]);
		BoxT { pos: v3_of(b.get("pos")), half: v3_of(b.get("half")), rt: cm::T(r) }
	}
}

/// Signed distance from (x, y, z) to box b (geometry.js sdBox, without its arrays: the skin's points every frame).
pub fn box_dist(b: &BoxT, x: f64, y: f64, z: f64) -> f64 {
	let (pos, half, rt) = (b.pos, b.half, b.rt);
	let (px, py, pz) = (x - pos[0], y - pos[1], z - pos[2]);
	let d0 = (rt[0][0] * px + rt[0][1] * py + rt[0][2] * pz).abs() - half[0];
	let d1 = (rt[1][0] * px + rt[1][1] * py + rt[1][2] * pz - half[1]).abs() - half[1];
	let d2 = (rt[2][0] * px + rt[2][1] * py + rt[2][2] * pz).abs() - half[2];
	jm::hypot3(jm::max(d0, 0.0), jm::max(d1, 0.0), jm::max(d2, 0.0)) + jm::min(jm::max_of(&[d0, d1, d2]), 0.0)
}

/// An obstacle box at a frame: { box, RT, c (centre), r (bounding radius), top (an upright box's top centre) }.
struct SBox {
	b: BoxT,
	c: V3,
	r: f64,
	top: Option<V3>,
}

/// The obstacle boxes at frame index f.
fn boxes_at(out: &dyn Out, f: i64) -> Vec<SBox> {
	let all = out.objects_at(f);
	let vals: Vec<JsVal> = match &all {
		JsVal::Obj(fields) => fields.iter().map(|(_, v)| v.clone()).collect(),
		_ => Vec::new(),
	};
	vals.iter().filter(|b| truthy(b.get("half")) && !truthy(b.get("ignore"))).map(|bx| {
		let pos = v3_of(bx.get("pos"));
		let half: Vec<f64> = super::seam_b::items(bx.get("half")).iter().map(|v| v.num().unwrap_or(f64::NAN)).collect();
		let h = v3_of(bx.get("half"));
		let r = mat(bx.get("R")).unwrap_or([[f64::NAN; 3]; 3]);
		SBox {
			b: BoxT { pos, half: h, rt: cm::T(r) },
			r: jm::hypot(&half),
			c: [pos[0] + r[0][1] * h[1], pos[1] + r[1][1] * h[1], pos[2] + r[2][1] * h[1]],
			top: if r[1][1] > UPRIGHT { Some([0, 1, 2].map(|i| pos[i] + 2.0 * h[1] * r[i][1])) } else { None },
		}
	}).collect()
}

/// How high (m) (x, low, z) stands over box b's top when the vertical through it meets the top, else None; ground.js
/// topOver for any other turn.
fn over_top(out: &dyn Out, f: i64, b: &SBox, x: f64, low: f64, z: f64) -> Option<f64> {
	let Some(top) = b.top else {
		let g = out.ground_y(f, [x, low, z]);
		return if g > 0.0 { Some(low - g) } else { None };
	};
	let (pos, half, rt) = (b.b.pos, b.b.half, b.b.rt);
	let (px, pz) = (x - pos[0], z - pos[2]);
	if !((rt[0][0] * px + rt[0][2] * pz).abs() <= half[0] && (rt[2][0] * px + rt[2][2] * pz).abs() <= half[2]) {
		return None;
	}
	// the top's height over (x, z): a tilted top slopes along its own up (RT[1]), so it is read at the point, not at its centre
	let n = rt[1];
	let y = top[1] - (n[0] * (x - top[0]) + n[2] * (z - top[2])) / n[1];
	Some(low - y)
}

/// True when the skin carries the body at frame index f of out: a part within NEAR of the ground under it, or a hand on
/// a scene body.
pub fn skin_carries(out: &dyn Out, f: i64) -> bool {
	let sk = out.sk();
	let s = &out.frames()[f as usize].s;
	let low = jm::min_of(&s.p.iter().map(|p| p[1]).collect::<Vec<_>>()) - SKIN_REACH;
	// the floor first, on the heights alone (none of the skin is SKIN_REACH below the lowest joint)
	if low < NEAR && out.visit_skin(sk, s, &mut |_, _x, y, _z, r| y - r < NEAR, None) {
		return true;
	}
	let boxes = boxes_at(out, f);
	if boxes.is_empty() {
		return false;
	}
	// a hand on a body (a bar, a hold, a crate's side), then any skin on a top: up to ground.js SINK in it is on it
	let held: Vec<&SBox> = boxes.iter().filter(|b| HAND_JOINTS.iter().any(|j| {
		let p = s.p[ix(sk, j)];
		jm::hypot3(p[0] - b.c[0], p[1] - b.c[1], p[2] - b.c[2]) < b.r + HAND_REACH
	})).collect();
	if !held.is_empty() && out.visit_skin(sk, s, &mut |_, x, y, z, r| held.iter().any(|b| box_dist(&b.b, x, y, z) - r < NEAR), Some(&is_hand_part)) {
		return true;
	}
	let high = jm::max_of(&boxes.iter().map(|b| b.c[1] + b.r).collect::<Vec<_>>()) + NEAR;
	low < high && out.visit_skin(sk, s, &mut |_, x, y, z, r| y - r < high && boxes.iter().any(|b| {
		let h = over_top(out, f, b, x, y - r, z);
		h.is_some_and(|h| h > -SINK && h < NEAR)
	}), None)
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn distances() {
		let b = BoxT { pos: [0.0, 0.0, 0.0], half: [0.5, 0.25, 0.5], rt: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] };
		// on the top face, above it, inside it, beside it
		assert_eq!(box_dist(&b, 0.0, 0.5, 0.0), 0.0);
		assert!((box_dist(&b, 0.0, 0.7, 0.0) - 0.2).abs() < 1e-12);
		assert!((box_dist(&b, 0.0, 0.25, 0.0) + 0.25).abs() < 1e-12);
		assert!((box_dist(&b, 0.8, 0.25, 0.0) - 0.3).abs() < 1e-12);
		assert!(is_hand_part("hand_l") && is_hand_part("fingers_r") && !is_hand_part("hand_x") && !is_hand_part("farm_l"));
	}
}
