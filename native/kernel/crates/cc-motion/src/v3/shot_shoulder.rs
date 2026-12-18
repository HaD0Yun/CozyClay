//! A held reverse angle. Locate the two actors from their own rigs, not
//! their rest positions. Only the far actor is the subject of the shot.
use super::edit_lanes::CompiledOut;
use super::refs::frame_index;
use super::shot_framing::{held_issues, FitHeld, Held};
use super::sightline::Solids;
use crate::math::{asin, atan, atan2, cos, hypot2, sin, PI};
use cc_pose::m::motion3_compiler_math::r3::{dist, dot, scale, sub, V};

#[derive(Clone, Copy)]
struct Actor {
	head: V,
	height: f64, // hips to head
}

fn actor(out: &impl CompiledOut, frames: &[i64]) -> Option<Actor> {
	let head = out.sk().idx("Head")?;
	let hips = out.sk().idx("Hips")?;
	let mut centre = [0.0; 3];
	let mut height = 0.0;
	for &f in frames {
		let pose = &out.state(frame_index(out, f)?)?.p;
		let p = (*pose.get(head)?)?;
		let base = (*pose.get(hips)?)?;
		for i in 0..3 {
			centre[i] += p[i];
		}
		height += p[1] - base[1];
	}
	let n = frames.len() as f64;
	let a = Actor { head: centre.map(|v| v / n), height: height / n };
	(a.height.is_finite() && a.height > 0.01 && a.head.iter().all(|v| v.is_finite())).then_some(a)
}

// Half-width coordinates on screen. The far face is just inside the
// opposite third. Part of the near figure deliberately leaves the picture.
const FOCUS: f64 = 0.28;
const FOREGROUND: f64 = 0.84;

pub struct Shoulder {
	pub aspect: f64,
	pub side: f64, // +1 puts the foreground on the left
	pub previous_eye: Option<V>,
}

fn place(far: Actor, near: Actor, options: &Shoulder, setback: f64) -> Option<(Held, f64)> {
	let dx = near.head[0] - far.head[0];
	let dz = near.head[2] - far.head[2];
	let separation = hypot2(dx, dz);
	if separation < 0.25 * (far.height + near.height) || !(options.aspect > 0.0 && options.aspect.is_finite()) {
		return None;
	}
	// The previous shot fixes the side of the line of action. For a first
	// shot or an axial view the caller supplies a stable cast-order fallback.
	let (x, z) = (dx / separation, dz / separation);
	let side = options.previous_eye.map(|p| (p[0] - far.head[0]) * z - (p[2] - far.head[2]) * x)
		.filter(|s| s.abs() > far.height * 0.01).unwrap_or(options.side).signum();
	let depth = separation + near.height * setback;
	let camera_y = near.head[1] + 0.08 * near.height;
	let aim_y = far.head[1] - 0.32 * far.height;
	let distance = hypot2(depth, camera_y - aim_y);
	// Stay inside the editor's 14°–90° vertical lens range, even for actors of very different sizes.
	let half_height = (0.88 * far.height).clamp(0.14 * distance, 0.98 * distance);
	let width = half_height * options.aspect;
	// Solve for yaw so that the two head centres project at opposite
	// horizontal offsets. Their depths differ by separation * cos(yaw).
	// sin(yaw) + q*cos(yaw) = (FOCUS + FOREGROUND)*width/separation
	let q = FOREGROUND * width / depth;
	let ratio = (FOCUS + FOREGROUND) * width / (separation * hypot2(1.0, q));
	let yaw = (asin(ratio.min(1.0)) - atan(q)).clamp(0.0, PI / 4.0) * side;
	let (bx, bz) = (x * cos(yaw) + z * sin(yaw), z * cos(yaw) - x * sin(yaw));
	let offset = side * FOCUS * width;
	let look_at = [far.head[0] - bz * offset, aim_y, far.head[2] + bx * offset];
	let eye = [look_at[0] + bx * depth, camera_y, look_at[2] + bz * depth];
	Some((Held { eye, look_at }, half_height / distance))
}

// Test a foreground joint against the cone from the lens to the face.
// Radii are fractions of each actor's own hip-to-head height. This is a
// placement heuristic, independent of the actual shot checks and pictures.
fn blocks_face(eye: V, face: V, joint: V, face_radius: f64, hand_radius: f64) -> bool {
	let ray = sub(face, eye);
	let hand = sub(joint, eye);
	let t = dot(hand, ray) / dot(ray, ray);
	t > 0.0 && t < 1.0 && dist(scale(ray, t), hand) < face_radius * t + hand_radius
}

pub fn fit_shoulder(
	far: &impl CompiledOut, near: &impl CompiledOut, frames: &[i64], options: &Shoulder, tan_v: f64, solids: Solids,
) -> Option<FitHeld> {
	let (subject, foreground) = (actor(far, frames)?, actor(near, frames)?);
	let head = far.sk().idx("Head")?;
	let arms: Vec<_> = ["LeftForeArm", "LeftHand", "RightForeArm", "RightHand"].iter().filter_map(|name| near.sk().idx(name)).collect();
	let mut best = None;
	let mut fewest = usize::MAX;
	// Pull back on a longer lens only if an arm crosses the face. Keep the
	// line of action and composition, including the foreground shoulder.
	for setback in [1.65, 2.5, 3.75, 5.0] {
		let candidate = place(subject, foreground, options, setback)?;
		let mut obscured = 0;
		for &f in frames {
			let face = (*far.state(frame_index(far, f)?)?.p.get(head)?)?;
			let pose = &near.state(frame_index(near, f)?)?.p;
			if arms.iter().filter_map(|&i| pose.get(i).copied().flatten()).any(|p| {
				blocks_face(candidate.0.eye, face, p, 0.22 * subject.height, 0.13 * foreground.height)
			}) {
				obscured += 1;
			}
			if obscured >= fewest {
				break;
			}
		}
		if obscured < fewest {
			best = Some(candidate);
			fewest = obscured;
			if fewest == 0 {
				break;
			}
		}
	}
	let (held, tangent) = best?;
	let lens_factor = tan_v / tangent;
	let chosen = atan2(held.eye[0] - held.look_at[0], held.eye[2] - held.look_at[2]) * 180.0 / PI;
	let issues = held_issues(far, held, frames, tangent, options.aspect, solids);
	Some(FitHeld { held, chosen, lens_factor, issues })
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn reverse_keeps_the_previous_side_and_the_foreground_near_the_edge() {
		let a = Actor { head: [1.0, 1.2, -0.5], height: 0.7 };
		let b = Actor { head: [1.0, 1.15, 1.0], height: 0.68 };
		let mut options = Shoulder { aspect: 16.0 / 9.0, side: -1.0, previous_eye: Some([4.0, 1.0, 0.0]) };
		for (far, near, sign) in [(a, b, 1.0), (b, a, -1.0)] {
			let (cam, t) = place(far, near, &options, 1.65).unwrap();
			assert!(cam.eye[0] > 1.0 && (cam.eye[2] - near.head[2]) * sign > 0.0);
			let (x, z) = (cam.eye[0] - cam.look_at[0], cam.eye[2] - cam.look_at[2]);
			let project = |p: V| {
				let (u, v) = (p[0] - cam.eye[0], p[2] - cam.eye[2]);
				(z * u - x * v) / ((-x * u - z * v) * t * options.aspect)
			};
			assert!((project(far.head) - sign * FOCUS).abs() < 0.02);
			assert!((project(near.head) + sign * FOREGROUND).abs() < 0.03);
			options.previous_eye = Some(cam.eye);
		}
		assert!(place(a, a, &options, 1.65).is_none());
	}

	#[test]
	fn a_gesture_only_counts_between_the_lens_and_the_face() {
		let blocked = |x, z| blocks_face([0.0, 1.0, 0.0], [0.0, 1.0, 3.0], [x, 1.0, z], 0.2, 0.08);
		assert!(blocked(0.16, 1.5));
		assert!(!blocked(0.3, 1.5));
		assert!(!blocked(0.0, 3.5));
		assert!(!blocked(0.0, -0.25));
	}
}
