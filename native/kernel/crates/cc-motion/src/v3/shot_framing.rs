//! Port of `src/motion3/shot-framing.js` (77 lines). A held camera for a whole take: fitHeld frames every pose of the
//! shot and turns the camera off the asked view only as far as the sightlines need; heldIssues says what any held
//! camera misses. Angles are degrees of azimuth: 0 looks from +z, 90 from +x.
use super::edit_lanes::CompiledOut;
use super::refs::frame_index;
use super::sightline::{blockers_at, Solids, HIDDEN_SHARE};
use crate::math::{cos, sin, tan, PI};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::V;

const NEAR_DEG: f64 = 45.0;
const LENS_FACTORS: [f64; 4] = [1.0, 1.5, 2.0, 3.0];
const CLEAR: f64 = 0.25;
const STEP: f64 = 3.0;
const MARGIN: f64 = 1.1;
const PAD: f64 = 0.12;
const DEG: f64 = PI / 180.0;
fn min_tan_v() -> f64 {
	tan((7.5 * PI) / 180.0)
}
fn dot_of(a: V, b: V) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn joints_at<O: CompiledOut + ?Sized>(out: &O, f: i64) -> Vec<V> {
	frame_index(out, f).and_then(|i| out.state(i)).map(|s| s.p.iter().flatten().copied().collect()).unwrap_or_default()
}

/// `placedOut`'s moves: a compile in the world of take.placement, of a body of scale `of`, carried to where the
/// character now stands (character: { x, y, z, rot (deg), scale }) at `body_scale` (figure.js bodyScale). None when
/// nothing moved (the JS answers out itself); else the map of a joint.
pub fn placed_move(placement: &Value, character: &Value, of: f64, body_scale: f64) -> Option<impl Fn(V) -> V> {
	let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64);
	let from = placement.get("position").and_then(super::edit_vals::v3_of).unwrap_or([0.0; 3]);
	let was = num(placement, "yaw").unwrap_or(0.0);
	let to = [num(character, "x").unwrap_or(0.0), num(character, "y").unwrap_or(0.0), num(character, "z").unwrap_or(0.0)];
	let yaw = num(character, "rot").unwrap_or(0.0);
	let k = body_scale / of;
	if (was - yaw).abs() < 1e-6 && (0..3).all(|i| (from[i] - to[i]).abs() < 1e-6) && (k - 1.0).abs() < 1e-9 {
		return None;
	}
	let a = (yaw - was) * DEG;
	let (c, n) = (cos(a), sin(a));
	Some(move |p: V| {
		let (x, y, z) = ((p[0] - from[0]) * k, (p[1] - from[1]) * k, (p[2] - from[2]) * k);
		[x * c + z * n + to[0], y + to[1], -x * n + z * c + to[2]]
	})
}

/// A camera's place: { eye, lookAt }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
	pub eye: V,
	pub look_at: V,
}

/// The lens and picture a held camera is fitted for.
#[derive(Clone)]
pub struct HeldOpts<'a> {
	/// asked azimuth (deg)
	pub asked: f64,
	/// mirror azimuth (deg), None: asked
	pub mirror: Option<f64>,
	pub tan_v: f64,
	pub aspect: f64,
	/// of the picture's height the poses' height fills
	pub fraction: f64,
	pub level_share: f64,
	pub fixed_lens: bool,
	pub solids: Solids<'a>,
}

/// The camera at azimuth deg on these points: their middle in view, far enough to hold them all at MARGIN and fill
/// `fraction` of the height.
fn fit_at(points: &[V], deg: f64, tan_v: f64, aspect: f64, fraction: f64, level_share: f64) -> Held {
	use crate::math::{max_of, min_of};
	let back = [sin(deg * DEG), 0.0, cos(deg * DEG)];
	let right = [back[2], 0.0, -back[0]];
	let xs: Vec<f64> = points.iter().map(|p| dot_of(*p, right)).collect();
	let ys: Vec<f64> = points.iter().map(|p| p[1]).collect();
	let zs: Vec<f64> = points.iter().map(|p| dot_of(*p, back)).collect();
	let mid = |v: &[f64]| (min_of(v) + max_of(v)) / 2.0;
	let (cx, cy, cz) = (mid(&xs), mid(&ys), mid(&zs));
	let height = max_of(&ys) - min_of(&ys);
	let mut all = vec![height / (2.0 * fraction * tan_v)];
	all.extend((0..points.len()).map(|i| zs[i] - cz + MARGIN * crate::math::max(((xs[i] - cx).abs() + PAD) / (aspect * tan_v), ((ys[i] - cy).abs() + PAD) / tan_v)));
	let distance = max_of(&all);
	let at = |k: usize| right[k] * cx + back[k] * cz;
	let look_at = [at(0), cy, at(2)];
	Held { eye: [look_at[0] + back[0] * distance, min_of(&ys) + height * level_share, look_at[2] + back[2] * distance], look_at }
}

/// `heldIssues`'s answer: frames where a body hides most of the character, frames where a joint leaves the picture.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Issues {
	pub hidden: Vec<i64>,
	pub out_of_frame: Vec<i64>,
	pub bottom_only: bool,
}

/// A medium composition deliberately crops the legs. Keep its lens, position
/// and azimuth. Tilt only enough to leave room above the highest sampled
/// joint, including hands raised later in the shot. A large change of view
/// (a jump or a subject behind the camera) still needs an explicit reframe.
pub fn gesture_aim(cam: Held, tan_v: f64, points: impl Iterator<Item = V>) -> Option<f64> {
	use crate::math::{atan, atan2, hypot2};
	let [x, y, z] = cam.eye;
	let (dx, dz) = (cam.look_at[0] - x, cam.look_at[2] - z);
	let distance = hypot2(dx, dz);
	if distance < 1e-6 || !(tan_v > 0.0 && tan_v <= 1.0) {
		return None;
	}
	let mut highest = f64::NEG_INFINITY;
	for p in points {
		let forward = ((p[0] - x) * dx + (p[2] - z) * dz) / distance;
		if forward < 1e-6 {
			return None;
		}
		highest = highest.max((p[1] - y) / forward);
	}
	if !highest.is_finite() {
		return None;
	}
	let pitch = atan2(cam.look_at[1] - y, distance);
	// Leave 10% above the highest sample for fingertips and motion between samples.
	let minimum = atan(highest) - atan(0.8 * tan_v);
	if minimum <= pitch + 1e-6 || !minimum.is_finite() {
		return None;
	}
	let tilt = (minimum - pitch).min(0.4 * atan(tan_v));
	let aim = y + distance * tan(pitch + tilt);
	(aim.is_finite() && aim > cam.look_at[1]).then_some(aim)
}

fn axes(cam: Held) -> (V, V, V) {
	let (eye, look_at) = (cam.eye, cam.look_at);
	let f = [look_at[0] - eye[0], look_at[1] - eye[1], look_at[2] - eye[2]];
	let l = crate::math::hypot3(f[0], f[1], f[2]);
	let len = if l == 0.0 || l.is_nan() { 1.0 } else { l };
	let ahead = f.map(|v| v / len);
	let fl = crate::math::hypot2(ahead[0], ahead[2]);
	let flat = if fl == 0.0 || fl.is_nan() { 1.0 } else { fl };
	let right = [-ahead[2] / flat, 0.0, ahead[0] / flat];
	let up = [right[1] * ahead[2] - right[2] * ahead[1], right[2] * ahead[0] - right[0] * ahead[2], right[0] * ahead[1] - right[1] * ahead[0]];
	(ahead, right, up)
}

/// Extend a medium shot to small sideways movements without changing
/// magnification, height or viewing direction. Each joint admits an interval
/// of camera translations along the screen's right axis. Use the nearest
/// point to zero in their intersection. Leave longer moves to a travel shot.
pub fn gesture_room(mut cam: Held, tan_v: f64, aspect: f64, points: impl Iterator<Item = V> + Clone) -> (Held, Option<f64>) {
	if let Some(y) = gesture_aim(cam, tan_v, points.clone()) {
		cam.look_at[1] = y;
	}
	let (ahead, right, _) = axes(cam);
	if right == [0.0; 3] || !(aspect > 0.0 && tan_v > 0.0 && tan_v <= 1.0) {
		return (cam, None);
	}
	let mut lower = f64::NEG_INFINITY;
	let mut upper = f64::INFINITY;
	for p in points {
		let rel = [p[0] - cam.eye[0], p[1] - cam.eye[1], p[2] - cam.eye[2]];
		let half = dot_of(rel, ahead) * tan_v * aspect;
		if !(half.is_finite() && half > 0.0) {
			return (cam, None);
		}
		let x = dot_of(rel, right);
		// Keep 5% clear at either edge. Never shift more than a fifth
		// of the image width at the nearest joint.
		lower = lower.max(x - 0.9 * half).max(-0.4 * half);
		upper = upper.min(x + 0.9 * half).min(0.4 * half);
	}
	if lower > upper || (lower <= 0.0 && upper >= 0.0) {
		return (cam, None);
	}
	let shift = if lower > 0.0 { lower } else { upper };
	for k in [0, 2] {
		cam.eye[k] += shift * right[k];
		cam.look_at[k] += shift * right[k];
	}
	(cam, Some(shift))
}

/// `heldIssues(out, { eye, lookAt }, frames, { tanV, aspect, solids })`: what a camera that holds still misses.
pub fn held_issues<O: CompiledOut + ?Sized>(out: &O, cam: Held, frames: &[i64], tan_v: f64, aspect: f64, solids: Solids) -> Issues {
	let eye = cam.eye;
	let (ahead, right, up) = axes(cam);
	// Classify the crop in the same pass. A medium shot may deliberately
	// crop legs, but a second joint above or beside the picture still matters.
	let mut out_of_frame = Vec::new();
	let mut only_bottom = true;
	for &fr in frames {
		let Some(state) = frame_index(out, fr).and_then(|i| out.state(i)) else { continue };
		let mut clipped = false;
		for p in state.p.iter().flatten() {
			let rel = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
			let depth = dot_of(rel, ahead);
			let top = depth * tan_v;
			let y = dot_of(rel, up);
			if !(depth > 0.0 && dot_of(rel, right).abs() <= top * aspect && y <= top) {
				only_bottom = false;
				clipped = true;
				break;
			}
			clipped |= y < -top;
		}
		if clipped {
			out_of_frame.push(fr);
		}
	}
	Issues {
		hidden: frames.iter().copied().filter(|&fr| blockers_at(out, eye, fr, &[], solids).share >= HIDDEN_SHARE).collect(),
		bottom_only: only_bottom && !out_of_frame.is_empty(),
		out_of_frame,
	}
}

/// `fitHeld`'s answer: the camera, the azimuth chosen (deg, -180..180), the focal length multiple and its issues.
#[derive(Clone, Debug, PartialEq)]
pub struct FitHeld {
	pub held: Held,
	pub chosen: f64,
	pub lens_factor: f64,
	pub issues: Issues,
}

/// `fitHeld(out, frames, opts)`: the held camera for frames. A view near the asked one (or its mirror) is tried from
/// farther back on a longer lens first; failing that, every STEP degrees on the asked lens; a frame counts as blocked
/// when a body hides CLEAR or more of the character, and the first clear camera wins, else the one blocked least.
/// None with no poses.
pub fn fit_held<O: CompiledOut + ?Sized>(out: &O, frames: &[i64], opts: &HeldOpts) -> Option<FitHeld> {
	let points: Vec<V> = frames.iter().flat_map(|&f| joints_at(out, f)).collect();
	if points.is_empty() {
		return None;
	}
	let score = |cam: &Held| {
		frames.iter().fold(0.0, |sum, &f| {
			let share = blockers_at(out, cam.eye, f, &[], opts.solids).share;
			sum + if share >= CLEAR { share } else { 0.0 }
		})
	};
	let wrap = |d: f64| ((((d + 180.0) % 360.0) + 360.0) % 360.0) - 180.0;
	let mirror = opts.mirror.unwrap_or(opts.asked);
	let off = |d: f64| crate::math::min(wrap(d - opts.asked).abs(), wrap(d - mirror).abs());
	let mut around: Vec<f64> = (0..(360.0 / STEP) as usize).map(|k| wrap(opts.asked + k as f64 * STEP)).collect();
	around.sort_by(|a, b| {
		let d = off(*a) - off(*b);
		let d = if d == 0.0 { wrap(a - opts.asked).abs() - wrap(b - opts.asked).abs() } else { d };
		d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
	});
	let near: Vec<f64> = around.iter().copied().filter(|d| off(*d) <= NEAR_DEG).collect();
	let factors: Vec<f64> = if opts.fixed_lens { vec![1.0] } else { LENS_FACTORS.iter().copied().filter(|k| opts.tan_v / k >= min_tan_v()).collect() };
	let mut tries: Vec<(f64, f64)> = factors.iter().flat_map(|&lf| near.iter().map(move |&c| (c, lf))).collect();
	tries.extend(around.iter().copied().filter(|d| off(*d) > NEAR_DEG).map(|c| (c, 1.0)));
	let mut best: Option<(Held, f64, f64, f64)> = None;
	for (chosen, lens_factor) in tries {
		let cam = fit_at(&points, chosen, opts.tan_v / lens_factor, opts.aspect, opts.fraction, opts.level_share);
		let hides = score(&cam);
		if best.is_none_or(|b| hides < b.3) {
			best = Some((cam, chosen, lens_factor, hides));
		}
		if hides == 0.0 {
			break;
		}
	}
	let (held, chosen, lens_factor, _) = best?;
	let issues = held_issues(out, held, frames, opts.tan_v / lens_factor, opts.aspect, opts.solids);
	Some(FitHeld { held, chosen, lens_factor, issues })
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn medium_gesture_uses_the_highest_angle_and_keeps_clear_poses_unchanged() {
		let cam = Held { eye: [5.0, 1.5, 1.0], look_at: [1.0, 1.5, 1.0] };
		let face = [1.0, 1.8, 1.0];
		let hand = [3.0, 2.1, 1.2];
		assert_eq!(gesture_aim(cam, 0.25, [face].into_iter()), None);
		let aim = gesture_aim(cam, 0.25, [face, hand, [1.0, 2.3, 1.1]].into_iter()).unwrap();
		let rise = (aim - 1.5) / 4.0;
		assert!(((0.3 - rise) / (1.0 + 0.3 * rise) / 0.25 - 0.8).abs() < 1e-8);
		assert_eq!(gesture_aim(cam, 0.25, [hand, [5.5, 2.5, 1.0]].into_iter()), None);
		assert_eq!(gesture_aim(cam, 0.25, std::iter::empty()), None);
	}

	#[test]
	fn fit_at_holds_the_points() {
		let pts = [[0.0, 0.0, 0.0], [0.0, 1.8, 0.0]];
		let t = tan(20.0 * DEG);
		let h = fit_at(&pts, 0.0, t, 1.5, 0.8, 0.5);
		assert_eq!(h.look_at, [0.0, 0.9, 0.0]);
		// distance: max(1.8 / (1.6 t), 1.1 (0.9 + 0.12) / t)
		let d = crate::math::max(1.8 / (1.6 * t), 1.1 * (1.02 / t));
		assert!((h.eye[2] - d).abs() < 1e-12 && h.eye[1] == 0.9);
	}

	#[test]
	fn placed_move_turns_and_scales() {
		let placement = parse(r#"{"position":[1,0,0],"yaw":0}"#).unwrap();
		let same = parse(r#"{"x":1,"y":0,"z":0,"rot":0}"#).unwrap();
		assert!(placed_move(&placement, &same, 1.0, 1.0).is_none());
		let turned = parse(r#"{"x":0,"y":0,"z":0,"rot":90}"#).unwrap();
		let m = placed_move(&placement, &turned, 1.0, 2.0).unwrap();
		let p = m([2.0, 1.0, 0.0]);
		assert!((p[0] - 0.0).abs() < 1e-12 && p[1] == 2.0 && (p[2] + 2.0).abs() < 1e-12);
	}

	#[test]
	fn lateral_room_uses_the_smallest_translation_that_fits_every_pose() {
		let cam = Held { eye: [0.0, 1.0, 4.0], look_at: [0.0, 1.0, 0.0] };
		let fit = |points: &[V]| gesture_room(cam, 0.25, 2.0, points.iter().copied());
		let still = [0.0, 1.0, 0.0];
		assert_eq!(fit(&[still]), (cam, None));
		assert_eq!(fit(&[]), (cam, None));
		for sign in [-1.0, 1.0] {
			let edge = [sign * 2.1, 1.0, 0.0];
			let (new, shift) = fit(&[still, edge]);
			assert!((shift.unwrap() - sign * 0.3).abs() < 1e-9);
			assert_eq!(new.eye, [shift.unwrap(), 1.0, 4.0]);
			assert_eq!(new.look_at, [shift.unwrap(), 1.0, 0.0]);
			assert_eq!(fit(&[edge, [-sign * 1.6, 1.0, 0.0]]), (cam, None));
			assert_eq!(fit(&[edge, [0.0, 1.0, 4.0]]), (cam, None));
			assert_eq!(fit(&[[sign * 3.0, 1.0, 0.0]]), (cam, None));
		}
	}
}
