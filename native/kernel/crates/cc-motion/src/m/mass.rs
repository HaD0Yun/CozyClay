//! engine-simple/mass.js (55 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion mass` against the module's traces.
//!
//! The body's centre of mass and its soles: the one segment table the engine weighs a body by (balance.js, low-reach.js).
//! A pose is read as its 17 positions and turns (solve.js pos, quat); a joint the pose has not placed is NaN, as the
//! JS's undefined gives NaN in its sums.
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::m::solve::jx;
use crate::math::*;
use crate::rig::{j, rig};
use crate::trace::{Adapter, Call};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
/// The JS value as JSON (an object or list of objects): parse it, or type it, in this module's port.
pub const SOLES_JSON: &str = r#"[[[0.04499990047290378,-0.08729352632990911,0.19988693606101998],[-0.045000099527096216,-0.08729352632990911,0.19988693606101998],[0.045,-0.08729483932050527,-0.06],[-0.045,-0.08729483932050527,-0.06]],[[0.04499990041275777,-0.08729353836254028,0.19988678108893945],[-0.04500009958724223,-0.08729353836254028,0.19988678108893945],[0.045,-0.08729483932050527,-0.06],[-0.045,-0.08729483932050527,-0.06]]]"#;

/// A tip from its joint, in the joint's rest frame (TIPS[name] - REST[J[name]]).
fn tip_of(name: &str, joint: usize) -> V3 {
	sub(rig().tip(name), rig().rest[joint])
}

/// A place of the segment table: a joint, the midpoint of two joints, or a joint and a tip offset.
#[derive(Clone, Copy)]
enum At {
	J(usize),
	Mid(usize, usize),
	Tip(usize, V3),
}

/// [share of the body's mass, from, to, where its centre lies from `from`].
fn segments() -> &'static Vec<(f64, At, At, f64)> {
	static S: std::sync::OnceLock<Vec<(f64, At, At, f64)>> = std::sync::OnceLock::new();
	S.get_or_init(|| {
		let mut s = vec![
			(0.081, At::J(j::HEAD), At::Tip(j::HEAD, tip_of("Head", j::HEAD)), 0.5),
			(0.216, At::J(j::SPINE2), At::J(j::NECK), 0.5),
			(0.139, At::J(j::SPINE), At::J(j::SPINE2), 0.5),
			(0.142, At::J(j::HIPS), At::Mid(j::LEFT_UP_LEG, j::RIGHT_UP_LEG), 0.5),
		];
		for (arm, fore, hand, up, leg, foot, hn, fname) in [
			(j::LEFT_ARM, j::LEFT_FORE_ARM, j::LEFT_HAND, j::LEFT_UP_LEG, j::LEFT_LEG, j::LEFT_FOOT, "LeftHand", "LeftFoot"),
			(j::RIGHT_ARM, j::RIGHT_FORE_ARM, j::RIGHT_HAND, j::RIGHT_UP_LEG, j::RIGHT_LEG, j::RIGHT_FOOT, "RightHand", "RightFoot"),
		] {
			s.push((0.028, At::J(arm), At::J(fore), 0.436));
			s.push((0.016, At::J(fore), At::J(hand), 0.43));
			s.push((0.006, At::J(hand), At::Tip(hand, tip_of(hn, hand)), 0.4));
			s.push((0.1, At::J(up), At::J(leg), 0.433));
			s.push((0.0465, At::J(leg), At::J(foot), 0.433));
			s.push((0.0145, At::J(foot), At::Tip(foot, tip_of(fname, foot)), 0.5));
		}
		s
	})
}

const FEET: [usize; 2] = [j::LEFT_FOOT, j::RIGHT_FOOT];

/// The corners of each sole in the foot's rest frame: the toe tip and 60 mm behind the point under the ankle, 90 mm wide.
pub fn soles() -> &'static [[V3; 4]; 2] {
	static S: std::sync::OnceLock<[[V3; 4]; 2]> = std::sync::OnceLock::new();
	S.get_or_init(|| {
		let mk = |name: &str, joint: usize| {
			let t = tip_of(name, joint);
			let o2 = [0.0, -rig().ankle_height, -0.06];
			let mut out = [[0.0; 3]; 4];
			let mut n = 0;
			for o in [t, o2] {
				for x in [1.0, -1.0] {
					out[n] = [o[0] + x * 0.045, o[1], o[2]];
					n += 1;
				}
			}
			out
		};
		[mk("LeftFoot", j::LEFT_FOOT), mk("RightFoot", j::RIGHT_FOOT)]
	})
}

/// A pose's positions and turns (solve.js pos, quat) as 17 points and turns; a missing one NaN.
pub fn pose_parts(p: &JsVal) -> (Vec<V3>, Vec<Q>) {
	let pos = (0..17).map(|k| jx::v3(jx::at(p.get("pos"), k))).collect();
	let quat = (0..17).map(|k| jx::q4(jx::at(p.get("quat"), k))).collect();
	(pos, quat)
}

/// The centre of mass of a solved pose (world).
pub fn centre_of(pos: &[V3], quat: &[Q], s: f64) -> V3 {
	let at = |x: &At| -> V3 {
		match *x {
			At::J(a) => pos[a],
			At::Mid(a, b) => [0, 1, 2].map(|k| (pos[a][k] + pos[b][k]) / 2.0),
			At::Tip(a, o) => {
				let r = q_rotate(quat[a], o);
				[0, 1, 2].map(|k| pos[a][k] + r[k] * s)
			}
		}
	};
	let mut m = [0.0; 3];
	for (w, a, b, t) in segments() {
		let (p, q) = (at(a), at(b));
		for k in 0..3 {
			m[k] += w * (p[k] + (q[k] - p[k]) * t);
		}
	}
	m
}

/// The convex hull of [x, z] points, counter-clockwise (Andrew's monotone chain).
fn hull_of(pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
	let mut s = pts.to_vec();
	s.sort_by(|a, b| {
		let c = a[0] - b[0];
		let c = if jx::tn(c) { c } else { a[1] - b[1] };
		if c > 0.0 {
			std::cmp::Ordering::Greater
		} else if c < 0.0 {
			std::cmp::Ordering::Less
		} else {
			std::cmp::Ordering::Equal
		}
	});
	let cr = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
	if s.len() < 3 {
		return s;
	}
	let half = |list: &[[f64; 2]]| {
		let mut h: Vec<[f64; 2]> = Vec::new();
		for &q in list {
			while h.len() > 1 && cr(h[h.len() - 2], h[h.len() - 1], q) <= 1e-12 {
				h.pop();
			}
			h.push(q);
		}
		h.pop();
		h
	};
	let mut rev = s.clone();
	rev.reverse();
	let mut out = half(&s);
	out.extend(half(&rev));
	out
}

/// How far [x, z] point p must move to lie `margin` inside the hull of pts: [dx, dz], [0, 0] when it does.
pub fn move_inside(p: &[f64], pts: &[[f64; 2]], margin: f64) -> Res<Vec<f64>> {
	let h = hull_of(pts);
	let n = h.len();
	let (p0, p1) = (p.first().copied().unwrap_or(f64::NAN), p.get(1).copied().unwrap_or(f64::NAN));
	let seg = |a: [f64; 2], b: [f64; 2]| {
		let d = [b[0] - a[0], b[1] - a[1]];
		let l = pow(d[0], 2.0) + pow(d[1], 2.0);
		let t = if jx::tn(l) { clamp01(((p0 - a[0]) * d[0] + (p1 - a[1]) * d[1]) / l) } else { 0.0 };
		[a[0] + d[0] * t, a[1] + d[1] * t]
	};
	let (mut near, mut nd, mut depth, mut inward, mut inside) = (None::<[f64; 2]>, f64::INFINITY, f64::INFINITY, None::<[f64; 2]>, n > 2);
	for i in 0..n {
		let (a, b) = (h[i], h[(i + 1) % n]);
		let q = seg(a, b);
		let d = hypot2(p0 - q[0], p1 - q[1]);
		if d < nd {
			nd = d;
			near = Some(q);
		}
		if n < 3 {
			continue;
		}
		let e = [b[0] - a[0], b[1] - a[1]];
		let l0 = hypot2(e[0], e[1]);
		let l = if jx::tn(l0) { l0 } else { 1.0 };
		let side = (e[0] * (p1 - a[1]) - e[1] * (p0 - a[0])) / l;
		if side < 0.0 {
			inside = false;
		}
		if side < depth {
			depth = side;
			inward = Some([-e[1] / l, e[0] / l]);
		}
	}
	if inside {
		// the JS reads `inward` only when the point is less than `margin` inside: with every edge's side NaN (no edge
		// ever deeper than Infinity) it answers [0, 0] for a finite margin, and throws reading inward[0] otherwise
		if depth >= margin {
			return Ok(vec![0.0, 0.0]);
		}
		let inw = inward.ok_or_else(|| Thrown::Other("Cannot read properties of null (reading '0')".into()))?;
		return Ok(vec![inw[0] * (margin - depth), inw[1] * (margin - depth)]);
	}
	if nd < 1e-12 {
		return Ok(vec![0.0, 0.0]);
	}
	let k = if n < 3 { 1.0 } else { (nd + margin) / nd };
	let near = near.ok_or_else(|| Thrown::Other("Cannot read properties of null (reading '0')".into()))?;
	Ok(vec![(near[0] - p0) * k, (near[1] - p1) * k])
}

/// The corners of foot i's sole in pose P (world).
pub fn corners_of(pos: &[V3], quat: &[Q], i: usize, s: f64) -> Vec<V3> {
	let f = FEET[i];
	soles()[i]
		.iter()
		.map(|o| {
			let d = q_rotate(quat[f], *o);
			[0, 1, 2].map(|k| pos[f][k] + d[k] * s)
		})
		.collect()
}

/// [x, z] points from a JS list.
pub fn pts_of(v: &JsVal) -> Vec<[f64; 2]> {
	v.arr().unwrap_or(&[]).iter().map(|p| [jx::num(jx::at(p, 0)), jx::num(jx::at(p, 1))]).collect()
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("centreOf", |call: &mut Call| {
			let pose: JsVal = call.arg(0);
			let s: f64 = call.arg(1);
			let (pos, quat) = pose_parts(&pose);
			call.done(Ok(centre_of(&pos, &quat, s)))
		}),
		("cornersOf", |call: &mut Call| {
			let p: JsVal = call.arg(0);
			let i: f64 = call.arg(1);
			let s: f64 = call.arg(2);
			let (pos, quat) = pose_parts(&p);
			call.done(Ok(corners_of(&pos, &quat, i as usize, s)))
		}),
		("moveInside", |call: &mut Call| {
			let p: Vec<f64> = call.arg(0);
			let pts: JsVal = call.arg(1);
			let margin: f64 = call.arg(2);
			call.done(move_inside(&p, &pts_of(&pts), margin))
		}),
	]
}
