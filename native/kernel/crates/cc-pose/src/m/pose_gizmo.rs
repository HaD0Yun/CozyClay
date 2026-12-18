//! Port of `src/pose-gizmo.js` (96 lines at 7ce50923), lane pose-ghosts: the pose handles' colours, the rotation
//! rings' axes and back-face fade, the ring drag's angle, the rotation readout, and a bone's bind quaternion.
//!
//! `backFaceFade` patches a three.js shader in the JS; here it marks a material description (`HandleMaterial`) with
//! the fade the GPU draw applies (`ring_front_alpha`), the same rule the patched shader computes.
#![allow(clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use cc_doc::math;
use cc_view::handles::three as t3;

/// `HANDLE_COLORS`: left side cool, right side warm, the pelvis amber.
pub const HANDLE_COLORS: [(&str, &str); 7] = [
	("pelvis", "#ffb21e"),
	("torso", "#2fd66b"),
	("head", "#a37bff"),
	("leftArm", "#3d8bff"),
	("leftLeg", "#14c8e6"),
	("rightArm", "#ff4d6a"),
	("rightLeg", "#e44dff"),
];

/// One rotation ring's axis (`ROTATION_AXES`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotationAxis {
	pub axis: &'static str,
	pub dir: V3,
	pub color: &'static str,
}

/// `ROTATION_AXES`.
pub const ROTATION_AXES: [RotationAxis; 3] = [
	RotationAxis { axis: "x", dir: [1.0, 0.0, 0.0], color: "#ff6b5e" },
	RotationAxis { axis: "y", dir: [0.0, 1.0, 0.0], color: "#7ee07a" },
	RotationAxis { axis: "z", dir: [0.0, 0.0, 1.0], color: "#5c9dff" },
];

/// `RING_BACK_OPACITY`: how much of the alpha the far half of a ring keeps.
pub const RING_BACK_OPACITY: f64 = 0.22;
/// `customProgramCacheKey` of a faded ring material.
pub const RING_PROGRAM_KEY: &str = "pose-ring-backfade";

/// A three.js material as the handles and ghosts set it: the fields the JS writes and the trace records (type,
/// linear colour, opacity, transparent, side 0 front / 1 back / 2 double, depthWrite, depthTest, visible), plus the
/// ring back-face fade `backFaceFade` adds (None for a material without it).
#[derive(Clone, Debug, PartialEq)]
pub struct HandleMaterial {
	pub kind: String,
	pub color: [f64; 3],
	pub opacity: f64,
	pub transparent: bool,
	pub side: u8,
	pub depth_write: bool,
	pub depth_test: bool,
	pub visible: bool,
	/// `ringBackOpacity` of the patched shader.
	pub ring_back_opacity: Option<f64>,
	/// `customProgramCacheKey()`.
	pub program_key: Option<&'static str>,
}

impl HandleMaterial {
	/// A three.js material description as the trace hook writes one.
	pub fn from_tval(v: &TVal) -> Option<HandleMaterial> {
		let TVal::Three(kind, _) = v else { return None };
		let color = match v.get("color") {
			TVal::Arr(c) if c.len() == 3 => [c[0].num(), c[1].num(), c[2].num()],
			TVal::Color(c) => *c,
			_ => [1.0, 1.0, 1.0],
		};
		let flag = |k: &str, d: bool| match v.get(k) {
			TVal::Bool(b) => *b,
			_ => d,
		};
		let opacity = match v.get("opacity") {
			TVal::Num(n) => *n,
			_ => 1.0,
		};
		let side = match v.get("side") {
			TVal::Num(n) => *n as u8,
			_ => 0,
		};
		Some(HandleMaterial {
			kind: kind.clone(),
			color,
			opacity,
			transparent: flag("transparent", false),
			side,
			depth_write: flag("depthWrite", true),
			depth_test: flag("depthTest", true),
			visible: flag("visible", true),
			ring_back_opacity: None,
			program_key: None,
		})
	}

	/// The fields the trace hook records (the shader patch is not among them).
	pub fn to_tval(&self) -> TVal {
		TVal::Three(
			self.kind.clone(),
			vec![
				("color".into(), TVal::Arr(self.color.iter().map(|c| TVal::Num(*c)).collect())),
				("opacity".into(), TVal::Num(self.opacity)),
				("transparent".into(), TVal::Bool(self.transparent)),
				("side".into(), TVal::Num(self.side as f64)),
				("depthWrite".into(), TVal::Bool(self.depth_write)),
				("depthTest".into(), TVal::Bool(self.depth_test)),
				("visible".into(), TVal::Bool(self.visible)),
			],
		)
	}
}

/// `backFaceFade(material)`: the far half of a ring (relative to its centre, in view space) drawn at
/// RING_BACK_OPACITY of its alpha. Returns the material, marked.
pub fn back_face_fade_material(mut material: HandleMaterial) -> HandleMaterial {
	material.ring_back_opacity = Some(RING_BACK_OPACITY);
	material.program_key = Some(RING_PROGRAM_KEY);
	material
}

/// The factor the patched fragment shader multiplies alpha by: `mix(back, 1, smoothstep(-0.02, 0.02, z - centreZ))`
/// with `z` the vertex's view-space depth and `centreZ` the ring centre's (interpolated per fragment).
pub fn ring_front_alpha(view_z: f64, centre_view_z: f64, back: f64) -> f64 {
	let x = view_z - centre_view_z;
	let t = ((x + 0.02) / 0.04).clamp(0.0, 1.0);
	let front = t * t * (3.0 - 2.0 * t);
	back * (1.0 - front) + front
}

/// `backFaceFade` (pose-gizmo.js) on a traced material: the same material back (the patch lives in the shader).
pub fn back_face_fade(material: &TVal) -> TVal {
	match HandleMaterial::from_tval(material) {
		Some(m) => back_face_fade_material(m).to_tval(),
		None => material.clone(),
	}
}

/// `handlePart(id)`: the body part a handle id belongs to.
fn handle_part(id: &str) -> &'static str {
	let rest = id.strip_prefix("left").map(|r| ("left", r)).or_else(|| id.strip_prefix("right").map(|r| ("right", r)));
	if let Some((side, rest)) = rest {
		let lower = rest.to_ascii_lowercase();
		let leg = ["knee", "foot", "leg", "toe", "hip"].iter().any(|w| lower.contains(w));
		return match (side, leg) {
			("left", true) => "leftLeg",
			("left", false) => "leftArm",
			(_, true) => "rightLeg",
			_ => "rightArm",
		};
	}
	if id == "hips" {
		return "pelvis";
	}
	if id == "head" {
		"head"
	} else {
		"torso"
	}
}

/// `handleColor` (pose-gizmo.js): the colour of a handle's body part.
pub fn handle_color(id: &str) -> TVal {
	let part = handle_part(id);
	TVal::Str(HANDLE_COLORS.iter().find(|(p, _)| *p == part).map(|(_, c)| c.to_string()).unwrap_or_default())
}

/// `ringAngle` (pose-gizmo.js): the signed angle (radians) that turns `start` into `current` about `axis`, both
/// measured from `origin`.
pub fn ring_angle(axis: V3, origin: V3, start: V3, current: V3) -> f64 {
	let v0 = t3::sub(start, origin);
	let v1 = t3::sub(current, origin);
	if t3::length_sq(v0) < 1e-12 || t3::length_sq(v1) < 1e-12 {
		return 0.0;
	}
	let cross = t3::cross(v0, v1);
	math::atan2(t3::dot(cross, axis), t3::dot(v0, v1))
}

/// three.js MathUtils.radToDeg.
fn rad_to_deg(r: f64) -> f64 {
	r * (180.0 / math::PI)
}

/// `rotationFromBindDeg` typed: the rotation away from the bind (`current · bind⁻¹`) as XYZ Euler degrees rounded
/// to 0.1; `None` for the bind is the identity.
pub fn rotation_from_bind(bind_quat: Option<Q>, quat: Q) -> V3 {
	let bind = bind_quat.unwrap_or([0.0, 0.0, 0.0, 1.0]);
	// Quaternion.invert is the conjugate; premultiply(quat) is quat * relative
	let inv = [-bind[0], -bind[1], -bind[2], bind[3]];
	let relative = t3::quat_mul(quat, inv);
	let e = t3::euler_xyz_from_quat(relative);
	let round = |rad: f64| {
		let v = math::round(rad_to_deg(rad) * 10.0) / 10.0;
		if v == 0.0 || v.is_nan() {
			0.0
		} else {
			v
		}
	};
	[round(e[0]), round(e[1]), round(e[2])]
}

/// `rotationFromBindDeg` (pose-gizmo.js): `{ x, y, z }` degrees. A bind of NaNs stands for the JS's null bind.
pub fn rotation_from_bind_deg(bind_quat: Q, quat: Q) -> TVal {
	let bind = if bind_quat.iter().any(|x| x.is_nan()) { None } else { Some(bind_quat) };
	let d = rotation_from_bind(bind, quat);
	TVal::Obj(vec![("x".into(), TVal::Num(d[0])), ("y".into(), TVal::Num(d[1])), ("z".into(), TVal::Num(d[2]))])
}

/// `String(n)` of a number as a JS engine writes it.
pub(crate) fn js_string(n: f64) -> String {
	if n.is_nan() {
		"NaN".into()
	} else if n.is_infinite() {
		if n > 0.0 { "Infinity".into() } else { "-Infinity".into() }
	} else {
		cc_doc::json::fmt_number(n)
	}
}

/// `Number.prototype.toFixed(digits)` for a finite value under 1e21: the nearest decimal, a tie going away from
/// zero (Rust's formatting breaks an exact tie to even, so a tie is found on the exact expansion and rounded up).
pub(crate) fn js_to_fixed(x: f64, digits: usize) -> String {
	if !x.is_finite() || x.abs() >= 1e21 {
		return js_string(x);
	}
	let exact = format!("{:.1100}", x.abs());
	let dot = exact.find('.').unwrap();
	let tail = &exact[dot + 1 + digits..];
	let tie = tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0');
	let mut out = if tie {
		// round the truncated value up by one unit in the last place
		let truncated: String = exact[..dot + 1 + digits].chars().filter(|c| *c != '.').collect();
		let mut d: Vec<u8> = truncated.into_bytes();
		let mut i = d.len();
		loop {
			if i == 0 {
				d.insert(0, b'1');
				break;
			}
			i -= 1;
			if d[i] == b'9' {
				d[i] = b'0';
			} else {
				d[i] += 1;
				break;
			}
		}
		let s = String::from_utf8(d).unwrap();
		let int_len = s.len() - digits;
		if digits == 0 {
			s
		} else {
			format!("{}.{}", &s[..int_len], &s[int_len..])
		}
	} else {
		format!("{:.*}", digits, x.abs())
	};
	// x < 0 (not -0) writes a minus even when the digits round to zero: (-0.01).toFixed(1) is "-0.0"
	if x < 0.0 {
		out.insert(0, '-');
	}
	out
}

/// `rotationReadout` (pose-gizmo.js): the three axes' whole degrees, and while a ring is dragged its signed angle.
pub fn rotation_readout(deg: &TVal, drag: &TVal) -> TVal {
	let axes = ["x", "y", "z"]
		.iter()
		.map(|axis| {
			let v = math::round(deg.get(axis).num());
			let active = !drag.is_nullish() && drag.get("axis") == &TVal::Str(axis.to_string());
			TVal::Obj(vec![
				("axis".into(), TVal::Str(axis.to_string())),
				("value".into(), TVal::Str(format!("{}°", js_string(v)))),
				("active".into(), TVal::Bool(active)),
			])
		})
		.collect();
	if drag.is_nullish() {
		return TVal::Obj(vec![("delta".into(), TVal::Null), ("axes".into(), TVal::Arr(axes))]);
	}
	let value = rad_to_deg(drag.get("angle").num());
	let sign = if value >= 0.0 { "+" } else { "\u{2212}" };
	let delta = TVal::Obj(vec![("axis".into(), drag.get("axis").clone()), ("value".into(), TVal::Str(format!("{sign}{}°", js_to_fixed(value.abs(), 1))))]);
	TVal::Obj(vec![("delta".into(), delta), ("axes".into(), TVal::Arr(axes))])
}

/// `bindQuaternionOf` on a rig: the bone's bind quaternion from the nearest node up its parents that carries
/// userData.poseBind (in a rig only the root does: `Rig::pose_bind`), or None when it has none.
pub fn bind_quaternion_in(rig: &Rig, bone: usize) -> Option<Q> {
	rig.pose_bind.as_ref()?.iter().find(|(i, _, _)| *i == bone).map(|(_, _, q)| *q)
}

/// `bindQuaternionOf` (pose-gizmo.js) on a traced bone. A traced node carries no parent, so the rig the bone stands
/// in is found among the rig models (cc-view's rig JSONs: the bind primeBindPose stamps on an untouched rig) as the
/// one whose bone of that name has the traced bone's child bones at the same local positions; the first model with
/// the name when none matches. NaNs when no model has the bone (the JS's null).
pub fn bind_quaternion_of(bone: &TVal) -> Q {
	let TVal::Node(node) = bone else { return [f64::NAN; 4] };
	let short = node.name.strip_prefix("mixamorig").unwrap_or(&node.name).trim_start_matches(':');
	let children: Vec<(String, V3)> = node
		.children
		.iter()
		.filter_map(|c| match c {
			TVal::Node(c) if c.bone => Some((c.name.strip_prefix("mixamorig").unwrap_or(&c.name).trim_start_matches(':').to_string(), c.position)),
			_ => None,
		})
		.collect();
	let mut first: Option<Q> = None;
	for model in ["x-bot-tpose", "y-bot-tpose"] {
		let Some(data) = cc_view::scene::rig_model::rig_data(model) else { continue };
		let Some(i) = data.names.iter().position(|n| n == short) else { continue };
		first.get_or_insert(data.local_quat[i]);
		let fits = children.iter().all(|(name, p)| {
			data.names.iter().position(|n| n == name).is_some_and(|c| data.parent[c] == i as i64 && (0..3).all(|k| (data.local_pos[c][k] - p[k]).abs() <= 1e-6 * 1f64.max(p[k].abs())))
		});
		if fits {
			return data.local_quat[i];
		}
	}
	first.unwrap_or([f64::NAN; 4])
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("backFaceFade", |c: &mut Call| -> Res<TVal> { Ok(back_face_fade(c.arg(0))) }),
	("handleColor", |c: &mut Call| -> Res<TVal> { Ok(handle_color(trace::string(c.arg(0)))) }),
	("ringAngle", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(ring_angle(trace::v3(c.arg(0)), trace::v3(c.arg(1)), trace::v3(c.arg(2)), trace::v3(c.arg(3))))) }),
	("rotationFromBindDeg", |c: &mut Call| -> Res<TVal> { Ok(rotation_from_bind_deg(trace::quat(c.arg(0)), trace::quat(c.arg(1)))) }),
	("rotationReadout", |c: &mut Call| -> Res<TVal> { Ok(rotation_readout(c.arg(0), c.arg(1))) }),
	("bindQuaternionOf", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(bind_quaternion_of(c.arg(0)))) }),
];

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn to_fixed_breaks_a_tie_away_from_zero() {
		assert_eq!(js_to_fixed(0.25, 1), "0.3");
		assert_eq!(js_to_fixed(0.35, 1), "0.3"); // 0.35 is 0.34999... in binary
		assert_eq!(js_to_fixed(2.5, 0), "3");
		assert_eq!(js_to_fixed(9.95, 1), "9.9");
		assert_eq!(js_to_fixed(9.75, 1), "9.8");
		assert_eq!(js_to_fixed(99.95, 1), "100.0"); // 99.95 is 99.9500000000000028...
		assert_eq!(js_to_fixed(12.0, 1), "12.0");
	}

	/// Generated inputs through the JS pose-gizmo.js in Node (notes: gizmo-gen.mjs): readouts (toFixed ties, ends),
	/// bind-relative turns (near the gimbal too), ring angles (degenerate arms too), handle colours.
	/// CC_POSE_GIZMO_GEN=<gizmo-gen.json> cargo test --release -j 2 -p cc-pose --lib gizmo_generated -- --nocapture
	#[test]
	fn gizmo_generated() {
		use cc_doc::json::{self, Value};
		let Some(path) = std::env::var_os("CC_POSE_GIZMO_GEN") else { return };
		let doc = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let rows = |k: &str| doc.get(k).and_then(Value::as_arr).unwrap().iter().map(|r| r.as_arr().unwrap().to_vec()).collect::<Vec<_>>();
		let f = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
		let arr = |v: &Value| v.as_arr().unwrap().iter().map(f).collect::<Vec<f64>>();
		let tv = |v: &Value| -> TVal {
			match v {
				Value::Null => TVal::Null,
				Value::Obj(fields) => TVal::Obj(fields.iter().map(|(k, x)| (k.clone(), match x {
					Value::Str(s) => TVal::Str(s.clone()),
					x => TVal::Num(f(x)),
				})).collect()),
				_ => TVal::Undef,
			}
		};
		let mut differ: Vec<String> = Vec::new();
		let (mut n, mut same) = (0, 0);
		for r in rows("readout") {
			let got = rotation_readout(&tv(&r[0]), &tv(&r[1]));
			let want = &r[2];
			let delta_ok = match (got.get("delta"), want.get("delta")) {
				(TVal::Null, Some(Value::Null)) => true,
				(d, Some(w)) => d.get("value").str() == w.get("value").and_then(Value::as_str).unwrap_or("?") && d.get("axis").str() == w.get("axis").and_then(Value::as_str).unwrap_or("?"),
				_ => false,
			};
			let axes_ok = match (got.get("axes"), want.get("axes").and_then(Value::as_arr)) {
				(TVal::Arr(g), Some(w)) => g.len() == w.len() && g.iter().zip(w).all(|(g, w)| g.get("value").str() == w.get("value").and_then(Value::as_str).unwrap_or("?") && g.get("active") == &TVal::Bool(w.get("active").and_then(Value::as_bool).unwrap_or(false))),
				_ => false,
			};
			n += 1;
			if delta_ok && axes_ok { same += 1 } else if differ.len() < 20 { differ.push(format!("readout {:?} {:?}: {:?}", r[0], r[1], got)) }
		}
		for r in rows("bind") {
			let bind = (!r[0].is_null()).then(|| { let a = arr(&r[0]); [a[0], a[1], a[2], a[3]] });
			let c = arr(&r[1]);
			let got = rotation_from_bind(bind, [c[0], c[1], c[2], c[3]]);
			let want = [f(r[2].get("x").unwrap()), f(r[2].get("y").unwrap()), f(r[2].get("z").unwrap())];
			n += 1;
			if got == want { same += 1 } else if differ.len() < 20 { differ.push(format!("bind {:?}: {got:?} != {want:?}", r[1])) }
		}
		let v3 = |v: &Value| { let a = arr(v); [a[0], a[1], a[2]] };
		// ringAngle ends in atan2, whose last bit the workspace's libm and the JS engine round differently on some
		// inputs: a one-ulp difference is counted apart (the readout rounds to 0.1 degree)
		let mut ulp = 0;
		for r in rows("ring") {
			let got = ring_angle(v3(&r[0]), v3(&r[1]), v3(&r[2]), v3(&r[3]));
			let want = f(&r[4]);
			n += 1;
			if got == want {
				same += 1
			} else if (got.to_bits() as i64 - want.to_bits() as i64).abs() == 1 {
				ulp += 1
			} else if differ.len() < 20 {
				differ.push(format!("ring: {got} != {want}"))
			}
		}
		for r in rows("color") {
			n += 1;
			if handle_color(r[0].as_str().unwrap()).str() == r[1].as_str().unwrap() { same += 1 } else { differ.push(format!("color {:?}", r[0])) }
		}
		println!("gizmo generated: {n} inputs, {same} the same, {ulp} ring angles one ulp apart (atan2's last bit)");
		for d in &differ {
			println!("  differ: {d}");
		}
		assert_eq!(n, same + ulp);
	}

	#[test]
	fn handle_colours_follow_the_side_and_limb() {
		assert_eq!(handle_color("leftHand"), TVal::Str("#3d8bff".into()));
		assert_eq!(handle_color("rightKnee"), TVal::Str("#e44dff".into()));
		assert_eq!(handle_color("leftHipTwist"), TVal::Str("#14c8e6".into()));
		assert_eq!(handle_color("hips"), TVal::Str("#ffb21e".into()));
		assert_eq!(handle_color("head"), TVal::Str("#a37bff".into()));
		assert_eq!(handle_color("chest"), TVal::Str("#2fd66b".into()));
		assert_eq!(handle_color(""), TVal::Str("#2fd66b".into()));
	}

	#[test]
	fn ring_fade_keeps_the_front_and_dims_the_back() {
		assert_eq!(ring_front_alpha(1.0, 0.0, RING_BACK_OPACITY), 1.0);
		assert_eq!(ring_front_alpha(-1.0, 0.0, RING_BACK_OPACITY), RING_BACK_OPACITY);
		assert!((ring_front_alpha(0.0, 0.0, RING_BACK_OPACITY) - (RING_BACK_OPACITY + 1.0) / 2.0).abs() < 1e-12);
	}

	/// Times the lane's traced functions on the traced samples (the inputs time-js.mjs in the notes folder gives the
	/// JS originals): mean microseconds per call over 1000 passes. The exposure blockers are built once per sample,
	/// as the JS replica builds its meshes once.
	/// CC_POSE_TRACES=<traces> cargo test --release -j 2 -p cc-pose --lib lane_timing -- --nocapture
	#[test]
	fn lane_timing() {
		use crate::m::motion_ik_exposure::{blocker_distance, blocker_of, Raycaster};
		use crate::trace::{decode, Bins};
		use cc_doc::json::{self, Value};
		let Some(dir) = std::env::var_os("CC_POSE_TRACES") else { return };
		let load = |f: &str| -> Vec<Vec<TVal>> {
			let doc = json::parse(&std::fs::read_to_string(std::path::Path::new(&dir).join(f)).unwrap()).unwrap();
			let bins = Bins(doc.get("bins").and_then(Value::as_obj).unwrap_or(&[]).iter().cloned().collect());
			doc.get("samples").and_then(Value::as_arr).unwrap().iter().map(|s| match decode(s.get("args").unwrap(), &bins) {
				TVal::Arr(a) => a,
				_ => Vec::new(),
			}).collect()
		};
		let time = |name: &str, calls: &mut dyn FnMut() -> usize| {
			let n = calls();
			let t0 = std::time::Instant::now();
			for _ in 0..1000 {
				std::hint::black_box(calls());
			}
			println!("{name}: {n} samples, {:.4} us per call", t0.elapsed().as_secs_f64() * 1e6 / (1000.0 * n as f64));
		};
		let s = load("pose-gizmo.js/ringAngle.json");
		time("ringAngle", &mut || { s.iter().for_each(|a| { std::hint::black_box(ring_angle(trace::v3(&a[0]), trace::v3(&a[1]), trace::v3(&a[2]), trace::v3(&a[3]))); }); s.len() });
		let s = load("pose-gizmo.js/rotationFromBindDeg.json");
		time("rotationFromBindDeg", &mut || { s.iter().for_each(|a| { std::hint::black_box(rotation_from_bind_deg(trace::quat(&a[0]), trace::quat(&a[1]))); }); s.len() });
		let s = load("pose-gizmo.js/rotationReadout.json");
		time("rotationReadout", &mut || { s.iter().for_each(|a| { std::hint::black_box(rotation_readout(&a[0], a.get(1).unwrap_or(&TVal::Undef))); }); s.len() });
		let s = load("pose-gizmo.js/handleColor.json");
		time("handleColor", &mut || { s.iter().for_each(|a| { std::hint::black_box(handle_color(a[0].str())); }); s.len() });
		let s = load("ik-camera.js/chooseIkEntryPose.json");
		time("chooseIkEntryPose", &mut || { s.iter().for_each(|a| { std::hint::black_box(crate::m::ik_camera::choose_ik_entry_pose(&a[0])); }); s.len() });
		let s = load("motion/ik-pick.js/pickIkHit.json");
		time("pickIkHit", &mut || { s.iter().for_each(|a| { std::hint::black_box(crate::m::motion_ik_pick::pick_ik_hit(&a[0], &a[1], &a[2])); }); s.len() });
		let s = load("motion/ik-exposure.js/blockerDistanceTo.json");
		let built: Vec<_> = s.iter().map(|a| {
			let blockers: Vec<_> = match &a[4] { TVal::Arr(l) => l.iter().filter_map(|b| blocker_of(b, &|_| 1)).collect(), _ => Vec::new() };
			(trace::v3(&a[1]), trace::v3(&a[2]), a[3].num(), blockers)
		}).collect();
		time("blockerDistanceTo", &mut || { built.iter().for_each(|(c, d, t, b)| { let mut r = Raycaster::default(); std::hint::black_box(blocker_distance(&mut r, *c, *d, *t, b, &[])); }); built.len() });
	}
}
