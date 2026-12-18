//! Port of `src/fly-speed.js` (17 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.

const FLY_SPEED_MIN: f64 = 0.15;
const FLY_SPEED_MAX: f64 = 6.0;

/// JS `clampFlySpeed` over a number (`Number(value)`; NaN for a value that is not finite).
pub fn clamp_fly_speed(value: f64) -> f64 {
	if !value.is_finite() {
		return f64::NAN;
	}
	FLY_SPEED_MAX.min(FLY_SPEED_MIN.max(value))
}

/// JS `stepFlySpeed`: one wheel notch, down (deltaY > 0) 10 % slower, up 10 % faster.
pub fn step_fly_speed(speed: f64, delta_y: f64) -> f64 {
	clamp_fly_speed(speed * if delta_y > 0.0 { 0.9 } else { 1.1 })
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn steps_and_clamps() {
		assert_eq!(step_fly_speed(1.0, 100.0), 0.9);
		assert_eq!(step_fly_speed(1.0, -100.0), 1.1);
		assert_eq!(step_fly_speed(6.0, -1.0), 6.0);
		assert_eq!(step_fly_speed(0.15, 1.0), 0.15);
		assert!(clamp_fly_speed(f64::NAN).is_nan());
	}
}
