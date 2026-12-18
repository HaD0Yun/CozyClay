//! Port of `src/dolly-spring.js` (55 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.

use cc_doc::math;

/// JS `substeppedSpringStep(pos, vel, target, omega, dt)`: a critically damped spring, sub-stepped so `omega * h`
/// stays at most 0.5.
pub fn substepped_spring_step(mut pos: f64, mut vel: f64, target: f64, omega: f64, dt: f64) -> (f64, f64) {
	let steps = 1f64.max(math::ceil((omega * dt) / 0.5));
	let h = dt / steps;
	let mut i = 0.0;
	while i < steps {
		vel += (omega * omega * (target - pos) - 2.0 * omega * vel) * h;
		pos += vel * h;
		i += 1.0;
	}
	(pos, vel)
}

/// JS `pullReach(scheduleSpeed, omega, seconds)`.
pub fn pull_reach(schedule_speed: f64, omega: f64, seconds: f64) -> f64 {
	0f64.max(schedule_speed) / (omega + math::PI / seconds)
}

/// JS `joinedStep(s, ahead, asked, end, omega, dt)`: `(next, next - asked)`.
pub fn joined_step(s: f64, ahead: f64, asked: f64, end: f64, omega: f64, dt: f64) -> (f64, f64) {
	let step = asked - (s - ahead);
	let next = if !(ahead > 0.0) {
		s.max(asked)
	} else if step > 0.0 {
		end.min(asked.max(s + step * super::camera_follow::exp((-omega * dt * ahead) / step)))
	} else {
		s
	};
	(next, next - asked)
}
