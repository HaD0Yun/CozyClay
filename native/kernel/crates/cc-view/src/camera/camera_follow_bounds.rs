//! Port of `src/camera-follow-bounds.js` (87 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.

use cc_doc::math;

const AIM_REACH: f64 = 0.25;
const LEAD_ROOM: f64 = 0.5;
const STEER_SCALE: f64 = 2.0;
const STEER_FLOOR: f64 = 2.8;

fn knee(x: f64) -> f64 {
	1.0 / math::sqrt(math::sqrt(1.0 + math::pow(x, 4.0)))
}

/// JS `framedAim(aim, subject, camera, lead, lensHalfTan)` over (x, y, z) aims and ground points (x, z).
pub fn framed_aim(aim: (f64, f64, f64), subject: (f64, f64), camera: (f64, f64), lead: f64, lens_half_tan: f64) -> (f64, f64, f64) {
	let (ex, ez) = (aim.0 - subject.0, aim.2 - subject.1);
	let e = math::hypot(ex, ez);
	if e < 1e-9 {
		return aim;
	}
	let asked = AIM_REACH.max(if lead.is_finite() { lead } else { 0.0 }).min(2.0 * AIM_REACH);
	let share = if lens_half_tan > 0.0 { asked.min(LEAD_ROOM * lens_half_tan) } else { asked };
	let reach = share * math::hypot(camera.0 - subject.0, camera.1 - subject.1).max(1e-3);
	let k = knee(e / reach);
	(subject.0 + ex * k, aim.1, subject.1 + ez * k)
}

/// JS `steerLead(velocity, omega, dt, distance)`.
pub fn steer_lead(velocity: (f64, f64), omega: f64, dt: f64, distance: f64) -> f64 {
	let ahead = math::hypot(velocity.0, velocity.1) * dt;
	2.0 / omega - dt * (1.0 - knee(ahead / (AIM_REACH * distance.max(1e-3))))
}

fn pace(subject: &[(f64, f64)], f: usize, dt: f64) -> f64 {
	let step = |i: i64| {
		let k = (i.max(1)).min(subject.len() as i64 - 1);
		if k > 0 {
			let (a, b) = (subject[k as usize], subject[k as usize - 1]);
			math::hypot(a.0 - b.0, a.1 - b.1) / dt
		} else {
			0.0
		}
	};
	let f = f as i64;
	let (a, b, c) = (step(f - 1), step(f), step(f + 1));
	a.min(b).max(a.max(b).min(c))
}

/// JS `steerBudget(subject, velocity, f, dt)`.
pub fn steer_budget(subject: &[(f64, f64)], velocity: (f64, f64), f: usize, dt: f64) -> f64 {
	STEER_FLOOR.max(STEER_SCALE * math::hypot(velocity.0, velocity.1).min(pace(subject, f, dt)))
}
