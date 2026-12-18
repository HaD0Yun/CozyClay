//! Port of `src/camera-hold-body.js` (147 lines at 251d40bb), lane screen-camera: a follow (and an aimless rail)
//! camera that keeps its subjects' posed bodies inside the picture. The JS is the specification (PORT-screen.md).

use cc_doc::math;

const HOLD_MARGIN: f64 = 0.92;
const STEP: f64 = 0.04;
const MAX_STEPS: usize = 80;
const AIM_ITERATIONS: usize = 12;
const REST_ITERATIONS: usize = 60;
const NEAR: f64 = 0.05;
const PITCH_LIMIT: f64 = 1.5;

/// One track sample as holdBody reads it (`{ pos, yaw, pitch, fovDeg?, rollDeg?, ... }`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoldSample {
	pub pos: [f64; 3],
	pub yaw: f64,
	pub pitch: f64,
	pub fov_deg: Option<f64>,
	pub roll_deg: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
struct Lens {
	tan_v: f64,
	aspect: f64,
}

#[derive(Debug, Clone, Copy)]
struct Box2 {
	x_min: f64,
	x_max: f64,
	y_min: f64,
	y_max: f64,
}

fn wrap_angle(a: f64) -> f64 {
	math::atan2(math::sin(a), math::cos(a))
}

/// JS `screenBox(sample, points, { tanV, aspect })`: None when a point is behind the near distance.
fn screen_box(s: &HoldSample, points: &[[f64; 3]], lens: Lens) -> Option<Box2> {
	let (cy, sy, cp, sp) = (math::cos(s.yaw), math::sin(s.yaw), math::cos(s.pitch), math::sin(s.pitch));
	let f = [-sy * cp, sp, -cy * cp];
	let r = [cy, 0.0, -sy];
	let u = [r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0]];
	let mut b = Box2 { x_min: f64::INFINITY, x_max: f64::NEG_INFINITY, y_min: f64::INFINITY, y_max: f64::NEG_INFINITY };
	for p in points {
		let d = [p[0] - s.pos[0], p[1] - s.pos[1], p[2] - s.pos[2]];
		let depth = d[0] * f[0] + d[1] * f[1] + d[2] * f[2];
		if depth <= NEAR {
			return None;
		}
		let sx = (d[0] * r[0] + d[1] * r[1] + d[2] * r[2]) / (depth * lens.tan_v * lens.aspect);
		let syy = (d[0] * u[0] + d[1] * u[1] + d[2] * u[2]) / (depth * lens.tan_v);
		b.x_min = b.x_min.min(sx);
		b.x_max = b.x_max.max(sx);
		b.y_min = b.y_min.min(syy);
		b.y_max = b.y_max.max(syy);
	}
	Some(b)
}

/// JS `screenBox(sample, points, { tanV, aspect })` for a caller outside the hold (the AI reference's facts, lane
/// camera-rest): `[xMin, xMax, yMin, yMax]` in NDC, or None when a point is behind the near distance.
pub fn screen_box_of(pos: [f64; 3], yaw: f64, pitch: f64, points: &[[f64; 3]], tan_v: f64, aspect: f64) -> Option<[f64; 4]> {
	let s = HoldSample { pos, yaw, pitch, fov_deg: None, roll_deg: None };
	screen_box(&s, points, Lens { tan_v, aspect }).map(|b| [b.x_min, b.x_max, b.y_min, b.y_max])
}

fn holds(b: Option<Box2>, m: f64) -> bool {
	b.is_some_and(|b| b.x_min >= -m && b.x_max <= m && b.y_min >= -m && b.y_max <= m)
}

fn shift_into(lo: f64, hi: f64, m: f64) -> f64 {
	if hi - lo > 2.0 * m {
		return (lo + hi) / 2.0;
	}
	if hi > m {
		hi - m
	} else if lo < -m {
		lo + m
	} else {
		0.0
	}
}

fn reaim(sample: HoldSample, points: &[[f64; 3]], lens: Lens, margin: f64, steps: usize) -> HoldSample {
	let mut out = sample;
	for _ in 0..steps {
		let Some(b) = screen_box(&out, points, lens) else { return out };
		let (dx, dy) = (shift_into(b.x_min, b.x_max, margin), shift_into(b.y_min, b.y_max, margin));
		if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
			return out;
		}
		out.yaw -= math::atan(dx * lens.tan_v * lens.aspect);
		out.pitch = (-PITCH_LIMIT).max(PITCH_LIMIT.min(out.pitch + math::atan(dy * lens.tan_v)));
	}
	out
}

fn settled(sample: HoldSample, points: &[[f64; 3]], lens: Lens, margin: f64) -> Option<HoldSample> {
	let out = reaim(sample, points, lens, margin, REST_ITERATIONS);
	let b = screen_box(&out, points, lens)?;
	(shift_into(b.x_min, b.x_max, margin).abs() < 1e-4 && shift_into(b.y_min, b.y_max, margin).abs() < 1e-4).then_some(out)
}

fn middle(points: &[[f64; 3]]) -> (f64, f64) {
	let (sx, sz) = points.iter().fold((0.0, 0.0), |acc, p| (acc.0 + p[0], acc.1 + p[2]));
	(sx / points.len() as f64, sz / points.len() as f64)
}

fn dollied(sample: HoldSample, centre: (f64, f64), extra: f64) -> HoldSample {
	if !(extra > 0.0) {
		return sample;
	}
	let (dx, dz) = (sample.pos[0] - centre.0, sample.pos[2] - centre.1);
	let len = math::hypot(dx, dz);
	let (ux, uz) = if len > 1e-6 { (dx / len, dz / len) } else { (1.0, 0.0) };
	let mut out = sample;
	out.pos[0] = sample.pos[0] + ux * extra;
	out.pos[2] = sample.pos[2] + uz * extra;
	out
}

fn fit_frame(sample: HoldSample, points: &[[f64; 3]], lens: Lens, dolly: bool, margin: f64) -> (HoldSample, f64) {
	let centre = middle(points);
	let start = math::hypot(sample.pos[0] - centre.0, sample.pos[2] - centre.1);
	let mut extra = 0.0;
	let mut fitted = reaim(sample, points, lens, margin, AIM_ITERATIONS);
	let mut k = 0;
	while dolly && k < MAX_STEPS && !holds(screen_box(&fitted, points, lens), margin) {
		extra += STEP * (start + extra).max(0.5);
		fitted = reaim(dollied(sample, centre, extra), points, lens, margin, AIM_ITERATIONS);
		k += 1;
	}
	(fitted, extra)
}

fn ease_up(values: &[f64], w: i64) -> Vec<f64> {
	let n = values.len() as i64;
	let at = |a: &[f64], i: i64| a[0.max((n - 1).min(i)) as usize];
	let peak: Vec<f64> = (0..n)
		.map(|i| {
			let mut m = 0f64;
			for k in -w..=w {
				m = m.max(at(values, i + k));
			}
			m
		})
		.collect();
	(0..n)
		.map(|i| {
			let mut s = 0.0;
			for k in -w..=w {
				s += at(&peak, i + k);
			}
			s / (2 * w + 1) as f64
		})
		.collect()
}

fn ease_signed(values: &[f64], w: i64) -> Vec<f64> {
	let up = ease_up(&values.iter().map(|v| v.max(0.0)).collect::<Vec<_>>(), w);
	let down = ease_up(&values.iter().map(|v| (-v).max(0.0)).collect::<Vec<_>>(), w);
	up.iter().zip(down).map(|(u, d)| u - d).collect()
}

fn mean_around(values: &[f64], f: usize, h: i64) -> f64 {
	let mut sum = 0.0;
	for k in -h..=h {
		sum += values[0.max((values.len() as i64 - 1).min(f as i64 + k)) as usize];
	}
	sum / (2 * h + 1) as f64
}

/// JS `holdBody(track, bodies, { fovDeg, aspect, dolly, fps, margin, easeSeconds })`; `bodies[f]` the subjects'
/// joints at frame f (None or empty where there is none).
#[allow(clippy::too_many_arguments)]
pub fn hold_body(track: &[Option<HoldSample>], bodies: &[Option<Vec<[f64; 3]>>], fov_deg: f64, aspect: f64, dolly: bool, fps: f64, margin: f64, ease_seconds: f64) -> Vec<Option<HoldSample>> {
	if !(aspect > 0.0) {
		return track.to_vec();
	}
	let lens_of = |s: &HoldSample| Lens { tan_v: math::tan((s.fov_deg.filter(|f| f.is_finite()).unwrap_or(fov_deg) * math::PI) / 360.0), aspect };
	let body = |f: usize| bodies.get(f).and_then(|b| b.as_deref()).filter(|b| !b.is_empty());
	let usable = |f: usize| track[f].is_some_and(|s| s.roll_deg.is_none_or(|r| r == 0.0 || r.is_nan()) && body(f).is_some() && lens_of(&s).tan_v.is_finite());
	if !(0..track.len()).any(usable) {
		return track.to_vec();
	}
	let w = 1i64.max(math::round(ease_seconds * fps) as i64);
	let extras = ease_up(
		&(0..track.len()).map(|f| if dolly && usable(f) { let s = track[f].unwrap(); fit_frame(s, body(f).unwrap(), lens_of(&s), dolly, margin).1 } else { 0.0 }).collect::<Vec<_>>(),
		w,
	);
	let moved: Vec<Option<HoldSample>> = (0..track.len()).map(|f| if usable(f) { Some(dollied(track[f].unwrap(), middle(body(f).unwrap()), extras[f])) } else { track[f] }).collect();
	let held = |s: &HoldSample, f: usize| holds(screen_box(s, body(f).unwrap(), lens_of(s)), margin);
	let aims: Vec<Option<HoldSample>> = (0..track.len()).map(|f| if usable(f) { settled(moved[f].unwrap(), body(f).unwrap(), lens_of(&moved[f].unwrap()), margin).or(moved[f]) } else { moved[f] }).collect();
	let pitch_of = |s: &Option<HoldSample>| s.map_or(f64::NAN, |s| s.pitch);
	let yaw_of = |s: &Option<HoldSample>| s.map_or(f64::NAN, |s| s.yaw);
	let tilts = ease_signed(&(0..track.len()).map(|f| pitch_of(&aims[f]) - pitch_of(&moved[f])).collect::<Vec<_>>(), w);
	let pans = ease_signed(&(0..track.len()).map(|f| wrap_angle(yaw_of(&aims[f]) - yaw_of(&moved[f]))).collect::<Vec<_>>(), w);
	let out: Vec<Option<HoldSample>> = (0..track.len())
		.map(|f| {
			if !usable(f) {
				return moved[f];
			}
			let s = moved[f].unwrap();
			let mut eased = s;
			eased.yaw = s.yaw + pans[f];
			eased.pitch = s.pitch + tilts[f];
			if held(&eased, f) {
				return Some(eased);
			}
			let fitted = fit_frame(eased, body(f).unwrap(), lens_of(&s), dolly, margin).0;
			Some(if held(&fitted, f) { fitted } else { settled(fitted, body(f).unwrap(), lens_of(&s), margin).unwrap_or(eased) })
		})
		.collect();
	let loose: Vec<bool> = (0..out.len()).map(|f| usable(f) && !held(&out[f].unwrap(), f)).collect();
	if !loose.iter().any(|l| *l) {
		return out;
	}
	let mut reach = vec![w; out.len()];
	let mut d = w;
	for f in 0..out.len() {
		d = if loose[f] { d + 1 } else { 0 };
		reach[f] = reach[f].min(d);
	}
	d = w;
	for f in (0..out.len()).rev() {
		d = if loose[f] { d + 1 } else { 0 };
		reach[f] = reach[f].min(d);
	}
	let pan: Vec<f64> = (0..out.len()).map(|f| wrap_angle(yaw_of(&out[f]) - yaw_of(&moved[f]))).collect();
	let tilt: Vec<f64> = (0..out.len()).map(|f| pitch_of(&out[f]) - pitch_of(&moved[f])).collect();
	(0..out.len())
		.map(|f| {
			if !loose[f] {
				return out[f];
			}
			let mut s = out[f].unwrap();
			let m = moved[f].unwrap();
			let own = m.pitch;
			let pitch = own + mean_around(&tilt, f, reach[f]);
			s.yaw = m.yaw + mean_around(&pan, f, reach[f]);
			s.pitch = (-PITCH_LIMIT).min(own).max(PITCH_LIMIT.max(own).min(pitch));
			Some(s)
		})
		.collect()
}

pub const DEFAULT_MARGIN: f64 = HOLD_MARGIN;
