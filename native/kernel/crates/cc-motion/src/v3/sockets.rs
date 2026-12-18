//! Port of `src/motion3/sockets.js` (185 lines). Grasp sockets: where and how a hand takes hold of an object, so the
//! agent names the part and the grasp and the compiler turns the hand. A socket is, in its record's own axes (metres
//! from the base pivot): at (the point the fingers close on), axis (the line across the palm), from (the side the hand
//! comes from), thumb (the end of the axis the thumb takes). A record stores named sockets in `grasp`; every thin body
//! (two half sizes under THIN m) is one too, named by its id, through its centre along its long axis; a disc (a
//! cylinder flat along its axis and round across it) is a rim socket: `rim` its radius, `normal` its axis.
use super::edit_lanes::{Body, Lanes};
use super::edit_vals::{entries, get, v3_of};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, cross, dot, len, norm, ry, scale, sub, t, M3, V};
use std::collections::BTreeSet;

const THIN: f64 = 0.045;
const AXES: [V; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
fn flat(v: V, n: V) -> V {
	sub(v, scale(n, dot(v, n)))
}

/// The long axis index of a thin body's half sizes, else None.
fn thin_axis(half: Option<V>) -> Option<usize> {
	let half = half?;
	let long = (0..3).fold(0, |a, i| if half[i] > half[a] { i } else { a });
	(0..3).filter(|i| *i != long).all(|i| half[i] < THIN).then_some(long)
}

/// A cylinder flat along its axis (its height under THIN m) and round across it, both sides over THIN m.
fn is_disc(renderer: &str, half: Option<V>) -> bool {
	let Some(h) = half else { return false };
	renderer == "cylinder" && h[1] < THIN && crate::math::min(h[0], h[2]) >= THIN && (h[0] - h[2]).abs() < 0.1 * h[0]
}

/// The record's stored sockets: a body's in scene.objects, a group's (an Empty) in scene.others.
fn stored<'a>(scene: &'a Value, id: &str) -> &'a Value {
	let own = get(get(get(scene, "objects"), id), "grasp");
	if !own.is_null() {
		return own;
	}
	get(get(get(scene, "others"), id), "grasp")
}

/// A socket in its owner's axes.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Socket {
	pub name: String,
	pub owner: String,
	pub at: Option<V>,
	pub axis: Option<V>,
	pub from: Option<V>,
	pub thumb: Option<V>,
	pub radius: Option<f64>,
	pub rim: Option<f64>,
	pub normal: Option<V>,
	/// The stored socket's other fields (a record may carry more), in written order.
	pub extra: Vec<(String, Value)>,
}

fn socket_of(s: &Value, name: String, owner: &str) -> Socket {
	let mut out = Socket { name, owner: owner.to_string(), ..Default::default() };
	for (k, v) in entries(s) {
		match k.as_str() {
			"at" => out.at = v3_of(v),
			"axis" => out.axis = v3_of(v),
			"from" => out.from = v3_of(v),
			"thumb" => out.thumb = v3_of(v),
			"radius" => out.radius = v.as_f64(),
			"rim" => out.rim = v.as_f64(),
			"normal" => out.normal = v3_of(v),
			"name" | "owner" => {}
			_ => out.extra.push((k.clone(), v.clone())),
		}
	}
	out
}

/// `socketsOf(scene, id)`: every socket of body or group `id`, each in its owner's axes: the record's own by name; a
/// part's as "<part>.<name>"; a thin part's derived one by the part id.
pub fn sockets_of<L: Lanes>(l: &L, scene: &Value, id: &str) -> Vec<Socket> {
	let mut out = Vec::new();
	let own = |out: &mut Vec<Socket>, owner: &str, prefix: &str| {
		for (name, s) in entries(stored(scene, owner)) {
			out.push(socket_of(s, format!("{prefix}{name}"), owner));
		}
	};
	own(&mut out, id, "");
	for part in l.parts_of(scene, id) {
		if part != id {
			own(&mut out, &part, &format!("{part}."));
		}
		let e = get(get(scene, "objects"), &part);
		let half = v3_of(get(e, "half"));
		let renderer = super::edit_vals::text(get(e, "renderer"));
		if let Some(long) = thin_axis(half) {
			let h = half.unwrap();
			let radius = crate::math::min_of(&(0..3).filter(|i| *i != long).map(|i| h[i]).collect::<Vec<_>>());
			out.push(Socket { name: part.clone(), owner: part.clone(), at: Some([0.0, h[1], 0.0]), axis: Some(AXES[long]), radius: Some(radius), ..Default::default() });
		} else if is_disc(&renderer, half) {
			let h = half.unwrap();
			out.push(Socket { name: part.clone(), owner: part.clone(), at: Some([0.0, h[1], 0.0]), rim: Some(h[0]), normal: Some(AXES[1]), ..Default::default() });
		}
	}
	out
}

/// `socketNamed(scene, id, name)`.
pub fn socket_named<L: Lanes>(l: &L, scene: &Value, id: &str, name: &str) -> Option<Socket> {
	sockets_of(l, scene, id).into_iter().find(|s| s.name == name)
}

/// A socket in world space: { p, axis?, from?, thumb?, radius?, rim?, normal? } (and `down`, which a support hold sets).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct WorldSocket {
	pub p: V,
	pub axis: Option<V>,
	pub from: Option<V>,
	pub thumb: Option<V>,
	pub radius: Option<f64>,
	pub rim: Option<f64>,
	pub normal: Option<V>,
	pub down: Option<V>,
}

/// `socketWorld(socket, pose)`: a socket on its owner's pose { pos, R }.
pub fn socket_world(socket: &Socket, pos: V, r: &M3) -> WorldSocket {
	let dir = |v: Option<V>| v.map(|v| norm(apply(r, v)));
	let rim = socket.rim.filter(|x| *x != 0.0 && !x.is_nan());
	WorldSocket {
		p: add(pos, apply(r, socket.at.unwrap_or([0.0; 3]))),
		axis: dir(socket.axis),
		from: dir(socket.from),
		thumb: dir(socket.thumb),
		radius: socket.radius,
		rim,
		normal: if rim.is_some() { dir(socket.normal) } else { None },
		down: None,
	}
}

/// `rimPoint(w, q)`: the point of world rim socket w nearest world point q, and the rim's direction there.
pub fn rim_point(w: &WorldSocket, q: V) -> (V, V) {
	let n = w.normal.unwrap_or([f64::NAN; 3]);
	let v = flat(sub(q, w.p), n);
	let r = if len(v) > 1e-6 { norm(v) } else { norm(flat(if n[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }, n)) };
	(add(w.p, scale(r, w.rim.unwrap_or(f64::NAN))), norm(cross(n, r)))
}

/// `faceFrom(boxes, p)`: the outward normal of the face of the box nearest world point p, or None.
pub fn face_from(boxes: &[Body], p: V) -> Option<V> {
	let mut best: Option<(f64, V)> = None;
	for b in boxes {
		let q = apply(&t(&b.r), sub(p, add(b.pos, apply(&b.r, [0.0, b.half[1], 0.0]))));
		let out = [0, 1, 2].map(|i| q[i].abs() - b.half[i]);
		let i = (0..3).fold(0, |m, j| if out[j] > out[m] { j } else { m });
		let gap = crate::math::max_of(&out);
		if best.is_none_or(|bb| gap < bb.0) {
			best = Some((gap, scale([b.r[0][i], b.r[1][i], b.r[2][i]], if q[i] < 0.0 { -1.0 } else { 1.0 })));
		}
	}
	best.map(|b| b.1)
}

// A support hold (grasp "support"): a box carried from below at its sides, the palm flat on a side face low and the
// fingers round its bottom edge; see the JS's head comment for face, along, height and frame.
pub const SUPPORT_CLEAR: f64 = 0.03;
pub const SUPPORT_SLIDE: f64 = 0.1;
pub const SUPPORT_LEAD: f64 = 6.0;
pub const SUPPORT_MARGIN: f64 = 0.06;
const SUPPORT_SKIN: f64 = 0.002;

/// `supportFace(half, lateral, shoulder, margin)`: { axis, sign, at } with `at` its palm point but the height.
pub fn support_face(half: V, lateral: V, shoulder: V, margin: f64) -> (usize, f64, V) {
	let mut best: Option<(usize, f64, f64)> = None;
	for axis in [0usize, 2] {
		for sign in [1.0, -1.0] {
			if best.is_none_or(|b| sign * lateral[axis] > b.2) {
				best = Some((axis, sign, sign * lateral[axis]));
			}
		}
	}
	let (axis, sign, _) = best.unwrap();
	let t = 2 - axis;
	let room = crate::math::max(0.0, half[t] - margin);
	let mut at = [0.0; 3];
	at[axis] = sign * (half[axis] + SUPPORT_SKIN);
	at[t] = crate::math::max(-room, crate::math::min(room, shoulder[t]));
	(axis, sign, at)
}

/// `supportHeight(low, press, gap)`: the palm's height above the bottom of a support hold whose bottom clears what is
/// under it by `gap` m.
pub fn support_height(low: f64, press: f64, gap: f64) -> f64 {
	let t = crate::math::min(1.0, crate::math::max(0.0, gap / SUPPORT_SLIDE));
	let e = t * t * (3.0 - 2.0 * t);
	crate::math::max(low + crate::math::max(0.0, SUPPORT_CLEAR - gap), press + (low - press) * e)
}

/// `bottomPoints(pose, half)`: nine points across the bottom face of a body on pose { pos, R } (its base pivot).
pub fn bottom_points(pos: V, r: &M3, half: V) -> Vec<V> {
	let mut out = Vec::with_capacity(9);
	for x in [-1.0, 0.0, 1.0] {
		for z in [-1.0, 0.0, 1.0] {
			out.push(add(pos, apply(r, [x * half[0], 0.0, z * half[2]])));
		}
	}
	out
}

/// `gapUnder(scene, own, pts, bodies)`: how far points `pts` stand above what is under them: the ground (y 0) and every
/// body of `bodies` (id -> pose, half sizes in scene.objects) not in `own` whose top is at most 5 mm above their
/// lowest, by the nearest point. -> (gap >= 0, on: that body's id, None: the ground)
pub fn gap_under<L: Lanes>(l: &L, scene: &Value, own: &BTreeSet<String>, pts: &[V], bodies: &[(String, Body)]) -> (f64, Option<String>) {
	let bottom = crate::math::min_of(&pts.iter().map(|p| p[1]).collect::<Vec<_>>());
	let (mut gap, mut on) = (bottom, None);
	for (oid, b) in bodies {
		let h = v3_of(get(get(get(scene, "objects"), oid), "half"));
		let Some(h) = h else { continue };
		if own.contains(oid) || !b.has_r {
			continue;
		}
		let top = b.pos[1] + b.r[1][1] * h[1] + (0..3).fold(0.0, |m, i| m + b.r[1][i].abs() * h[i]);
		if top > bottom + 0.005 {
			continue;
		}
		for p in pts {
			let d = l.sd_box(*p, &Body::new(b.pos, b.r, h));
			if d < gap {
				gap = d;
				on = Some(oid.clone());
			}
		}
	}
	(crate::math::max(0.0, gap), on)
}

/// `socketDistance(w, q)`: how far world point q is from a world socket: from its rim, else its axis line, else p.
pub fn socket_distance(w: &WorldSocket, q: V) -> f64 {
	let v = sub(q, w.p);
	if let (Some(rim), Some(n)) = (w.rim, w.normal) {
		return crate::math::hypot2(dot(v, n), len(flat(v, n)) - rim);
	}
	len(match w.axis {
		Some(a) => flat(v, a),
		None => v,
	})
}

fn cols(a: V, b: V, c: V) -> M3 {
	[[a[0], b[0], c[0]], [a[1], b[1], c[1]], [a[2], b[2], c[2]]]
}

/// fwd made perpendicular to v (unit); any perpendicular when fwd runs along v.
fn across(fwd: V, v: V) -> V {
	let d = flat(fwd, v);
	norm(if len(d) > 1e-3 { d } else { flat(if v[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }, v) })
}

/// `socketPalm(side, w, type, fwd, yawDeg)`: the palm frame (columns d, l, n) a grasp of `type` takes on world socket
/// w, the forearm along fwd, the body turned yawDeg (see the JS's comment for each case).
pub fn socket_palm(side: &str, w: &WorldSocket, kind: &str, fwd: V, yaw_deg: f64) -> M3 {
	let right = side == "Right";
	let sign = |v: V| if right { v } else { scale(v, -1.0) };
	if kind == "support" {
		if let (Some(from), Some(down)) = (w.from, w.down) {
			if len(flat(down, from)) > 1e-3 {
				let n = sign(from);
				let d = norm(flat(down, n));
				return cols(d, cross(n, d), n);
			}
		}
	}
	if let Some(axis) = w.axis {
		if kind != "palm" && !w.from.is_some_and(|f| len(flat(axis, f)) < 1e-3) {
			if let Some(from) = w.from {
				let n = sign(from);
				let l0 = norm(flat(axis, n));
				let pick = |l: V| match w.thumb {
					Some(th) => dot(l, th),
					None => dot(cross(l, n), fwd),
				};
				let l = if pick(l0) >= pick(scale(l0, -1.0)) { l0 } else { scale(l0, -1.0) };
				return cols(cross(l, n), l, n);
			}
			let d = across(fwd, axis);
			let medial = apply(&ry(yaw_deg), [if right { 1.0 } else { -1.0 }, 0.0, 0.0]);
			let vy = d[1].abs();
			let want = w.thumb.unwrap_or_else(|| flat(add(scale([0.0, 1.0, 0.0], 1.0 - vy), scale(medial, vy)), d));
			let l0 = norm(flat(axis, d));
			let l = if dot(l0, want) >= 0.0 { l0 } else { scale(l0, -1.0) };
			return cols(d, l, cross(d, l));
		}
	}
	let n = sign(w.from.unwrap_or_else(|| scale(fwd, -1.0)));
	let d = across(fwd, n);
	cols(d, cross(n, d), n)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::edit_lanes::tests::Fake;
	use cc_doc::json::parse;

	#[test]
	fn thin_bodies_and_discs_are_sockets() {
		let l = Fake::default();
		let scene = parse(r#"{"objects":{"bar":{"renderer":"box","half":[0.5,0.015,0.015]},"wheel":{"renderer":"cylinder","half":[0.2,0.02,0.2]},"crate":{"renderer":"box","half":[0.2,0.2,0.2],"grasp":{"handle":{"at":[0,0.4,0],"axis":[1,0,0]}}}}}"#).unwrap();
		let bar = sockets_of(&l, &scene, "bar");
		assert_eq!(bar.len(), 1);
		assert_eq!((bar[0].axis, bar[0].radius, bar[0].at), (Some([1.0, 0.0, 0.0]), Some(0.015), Some([0.0, 0.015, 0.0])));
		let wheel = sockets_of(&l, &scene, "wheel");
		assert_eq!((wheel[0].rim, wheel[0].normal), (Some(0.2), Some([0.0, 1.0, 0.0])));
		let c = sockets_of(&l, &scene, "crate");
		assert_eq!(c.len(), 1);
		assert_eq!(c[0].name, "handle");
		assert!(socket_named(&l, &scene, "crate", "handle").is_some());
	}

	#[test]
	fn support_and_distance() {
		let (axis, sign, at) = support_face([0.2, 0.2, 0.15], [1.0, 0.0, 0.2], [0.0, 0.0, 0.5], SUPPORT_MARGIN);
		assert_eq!((axis, sign), (0, 1.0));
		assert!((at[0] - 0.202).abs() < 1e-12 && (at[2] - 0.09).abs() < 1e-12);
		assert_eq!(support_height(0.05, 0.2, 0.2), 0.05);
		assert!((support_height(0.05, 0.2, 0.0) - 0.2).abs() < 1e-12);
		let w = WorldSocket { p: [0.0, 1.0, 0.0], axis: Some([1.0, 0.0, 0.0]), ..Default::default() };
		assert!((socket_distance(&w, [3.0, 1.0, 0.4]) - 0.4).abs() < 1e-12);
		let palm = socket_palm("Right", &WorldSocket { p: [0.0; 3], from: Some([0.0, 0.0, 1.0]), ..Default::default() }, "power", [0.0, 0.0, 1.0], 0.0);
		assert_eq!([palm[0][2], palm[1][2], palm[2][2]], [0.0, 0.0, 1.0]);
	}
}
