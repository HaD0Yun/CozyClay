//! src/motion3/compiler/spring.js: spring secondary motion for a carried or free object (spec.objects[id].spring): a
//! damped pendulum hung on the object's anchor lags the anchor's horizontal acceleration, swings and settles. A fixed
//! step dt = 1 / fps from frame 0, semi-implicit Euler with implicit damping; + - * / and sqrt only, then the swing to
//! a turn through the quaternion helpers.
use super::hold::Pose3;
use super::math::{mat_from_quat, quat_from_mat, V3};
use super::quat::{qexp, qmul, qnorm};
use crate::math as jm;

/// The schema's ranges and defaults: [min, max] of length, stiffness, damping and the damping default.
pub struct Range {
	pub min: f64,
	pub max: f64,
}
pub const SPRING_LENGTH: Range = Range { min: 0.05, max: 2.0 };
pub const SPRING_STIFFNESS: Range = Range { min: 0.0, max: 500.0 };
pub const SPRING_DAMPING: Range = Range { min: 0.0, max: 1.0 };
pub const SPRING_DAMPING_DEFAULT: f64 = 0.5;
/// SPRING[k]: the range of a spring field by name.
pub fn spring_range(k: &str) -> Option<&'static Range> {
	match k {
		"length" => Some(&SPRING_LENGTH),
		"stiffness" => Some(&SPRING_STIFFNESS),
		"damping" => Some(&SPRING_DAMPING),
		_ => None,
	}
}
/// Gravity, m/s^2.
const G: f64 = 9.81;
/// The largest swing drawn, rad (60 degrees).
fn spring_max() -> f64 {
	jm::PI / 3.0
}
/// The shortest pendulum, m.
const SPRING_MIN_LENGTH: f64 = 0.05;

fn clamp_swing(v: f64) -> f64 {
	let m = spring_max();
	if v > m {
		m
	} else if v < -m {
		-m
	} else {
		v
	}
}

/// The pendulum's state: two swing angles, their rates and the anchor's last two positions.
#[derive(Clone, Debug, PartialEq)]
pub struct SpringState {
	pub th: [f64; 2],
	pub w: [f64; 2],
	pub p1: Option<V3>,
	pub p2: Option<V3>,
}
/// The resting state: no swing, no anchor history.
pub fn spring_rest() -> SpringState {
	SpringState { th: [0.0, 0.0], w: [0.0, 0.0], p1: None, p2: None }
}

/// The solver options { fps, stiffness, damping, length }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringOpts {
	pub fps: f64,
	pub stiffness: f64,
	pub damping: f64,
	pub length: f64,
}

/// One frame: the state after anchor position p is fed to `state` (pure).
pub fn spring_step(state: &SpringState, p: V3, o: &SpringOpts) -> SpringState {
	let dt = 1.0 / o.fps;
	let k = o.stiffness;
	let c = 2.0 * o.damping * jm::sqrt(o.stiffness);
	let l = if o.length > SPRING_MIN_LENGTH { o.length } else { SPRING_MIN_LENGTH };
	let (mut ax, mut az) = (0.0, 0.0);
	if let (Some(p1), Some(p2)) = (state.p1, state.p2) {
		let f2 = o.fps * o.fps;
		ax = (p[0] - 2.0 * p1[0] + p2[0]) * f2;
		az = (p[2] - 2.0 * p1[2] + p2[2]) * f2;
	}
	let wx = (state.w[0] + (-k * state.th[0] - ax / l) * dt) / (1.0 + c * dt);
	let wz = (state.w[1] + (-k * state.th[1] - az / l) * dt) / (1.0 + c * dt);
	SpringState { th: [state.th[0] + wx * dt, state.th[1] + wz * dt], w: [wx, wz], p1: Some(p), p2: state.p1 }
}

/// The solver options for a spring entry's { length?, stiffness?, damping? } at fps.
pub fn spring_opts(length: Option<f64>, stiffness: Option<f64>, damping: Option<f64>, fps: f64, fallback: f64) -> SpringOpts {
	let length = jm::max(SPRING_MIN_LENGTH, length.unwrap_or(fallback));
	SpringOpts { fps, stiffness: stiffness.unwrap_or(G / length), damping: damping.unwrap_or(SPRING_DAMPING_DEFAULT), length }
}

/// The swing of every frame for anchor positions `anchors` (one per frame from frame 0), each clamped to 60 degrees.
pub fn spring_angles(anchors: &[V3], fps: f64, stiffness: Option<f64>, damping: Option<f64>, length: Option<f64>) -> Vec<[f64; 2]> {
	let opts = spring_opts(length, stiffness, damping, fps, SPRING_MIN_LENGTH);
	let mut state = spring_rest();
	let mut out = Vec::with_capacity(anchors.len());
	for p in anchors {
		state = spring_step(&state, *p, &opts);
		out.push([clamp_swing(state.th[0]), clamp_swing(state.th[1])]);
	}
	out
}

/// The clamped swing of a state.
pub fn swing_of(state: &SpringState) -> [f64; 2] {
	[clamp_swing(state.th[0]), clamp_swing(state.th[1])]
}

/// Pose turned by swing th = [tx, tz] about its own base (position unchanged), in world axes on top of R.
pub fn swung_pose(pose: &Pose3, th: [f64; 2]) -> Pose3 {
	if th[0] == 0.0 && th[1] == 0.0 {
		return *pose;
	}
	let turn = qexp([-th[1], 0.0, th[0]]);
	Pose3 { pos: pose.pos, r: mat_from_quat(qnorm(qmul(turn, quat_from_mat(&pose.r)))) }
}

/// Pendulum length of a body or group from its boxes' corners: half the longest side of their bounding box, >= 5 cm.
pub fn spring_length(corners: &[V3]) -> f64 {
	if corners.is_empty() {
		return SPRING_MIN_LENGTH;
	}
	let mut longest: f64 = 0.0;
	for i in 0..3 {
		let vs: Vec<f64> = corners.iter().map(|c| c[i]).collect();
		longest = jm::max(longest, jm::max_of(&vs) - jm::min_of(&vs));
	}
	jm::max(SPRING_MIN_LENGTH, longest / 2.0)
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn still_anchor_does_not_swing() {
		let a = spring_angles(&[[0.0, 1.0, 0.0]; 10], 24.0, None, None, Some(0.3));
		assert!(a.iter().all(|t| t[0] == 0.0 && t[1] == 0.0));
		let moving: Vec<V3> = (0..20).map(|f| [if f > 5 { 0.1 * (f - 5) as f64 } else { 0.0 }, 1.0, 0.0]).collect();
		let a = spring_angles(&moving, 24.0, None, None, Some(0.3));
		assert!(a[7][0] < 0.0);
		assert_eq!(spring_length(&[[0.0, 0.0, 0.0], [0.4, 0.1, 0.0]]), 0.2);
	}
}
