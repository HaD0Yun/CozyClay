//! Port of `src/motion3/skills/stance.js`. Where a standing body stands (standIdle): clear of the scene's bodies, and
//! within reach of what it reaches for. Two rules:
//!   clear   a stance whose legs, feet or hips are inside a body (a table, a box on the floor) slides out of it, the
//!           least distance that clears it by MARGIN: straight back first, then sideways, then the diagonals
//!   reach   standIdle with no `at` (and no root keyed) before a reachGrip in the same spec keeps its heading and steps
//!           up to the anchor: the reaching shoulder in line with it, as near as COMFORT of the arm's length allows,
//!           then back out of whatever is in the way (it stands at a table's edge)
//! The body is the rest pose's legs, feet and hips as capsules (qa/geometry.js radii); a body whose top is under
//! SUPPORT m (a floor, a mat, a low step) is stood on, not stood clear of.
use super::host::{Ctx, Host};
use crate::v3::val::{fields, fixed, m3, num, vec3};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, len, ry, scale, sub, V};
use cc_pose::m::motion3_compiler_skeleton::{rig_scale_typed, Skeleton};

const MARGIN: f64 = 0.01;
const SUPPORT: f64 = 0.12;
const COMFORT: f64 = 0.8;
const SLIDE: f64 = 0.6;
const STEP: f64 = 0.01;
const NEAREST: f64 = 0.15;
const HANG: f64 = 0.62;

/// [from, to, radius] of the standing body, as in qa/geometry.js CAPSULES (the foot: ankle to the toe tip).
fn parts() -> Vec<(String, String, f64)> {
	let mut out = Vec::new();
	for s in ["Left", "Right"] {
		out.push((format!("{s}UpLeg"), format!("{s}Leg"), 0.07));
		out.push((format!("{s}Leg"), format!("{s}Foot"), 0.05));
		out.push((format!("{s}Foot"), format!("{s}ToeBase"), 0.045));
		out.push((format!("{s}ToeBase"), format!("{s}Toe_End"), 0.04));
	}
	out.push(("LeftUpLeg".into(), "RightUpLeg".into(), 0.095));
	out.push(("Hips".into(), "Spine2".into(), 0.12));
	out
}

fn dirs() -> [[f64; 2]; 5] {
	let h = std::f64::consts::FRAC_1_SQRT_2;
	[[0.0, -1.0], [1.0, 0.0], [-1.0, 0.0], [h, -h], [-h, -h]]
}

/// The standing body's sample points [p, r] at ground point c = [x, z] facing heading h (deg): legs, feet, hips and
/// the arms hanging at the sides (standIdle's FK arms down).
fn body_points(sk: &Skeleton, c: [f64; 2], h: f64) -> Vec<(V, f64)> {
	let p = |n: &str| sk.idx(n).map(|i| sk.rest_world_pos[i]);
	let hip = p("Hips").unwrap_or([f64::NAN; 3]);
	let r = ry(h);
	let at = |q: V| add([c[0], 0.0, c[1]], apply(&r, [q[0] - hip[0], q[1], q[2] - hip[2]]));
	let seg = |a: V, b: V, rad: f64| [0.0, 0.25, 0.5, 0.75, 1.0].map(|t| (add(a, scale(sub(b, a), t)), rad));
	let mut out = Vec::new();
	for (a, b, rad) in parts() {
		if let (Some(pa), Some(pb)) = (p(&a), p(&b)) {
			out.extend(seg(at(pa), at(pb), rad));
		}
	}
	for s in ["Left", "Right"] {
		let sh = p(&format!("{s}Arm")).unwrap_or([f64::NAN; 3]);
		let d = sh[0] - hip[0];
		let side = (if d > 0.0 { 1.0 } else if d < 0.0 { -1.0 } else { d }) * 0.04;
		out.extend(seg(at(sh), at([sh[0] + side, sh[1] - HANG * rig_scale_typed(sk, "arm"), sh[2]]), 0.045));
	}
	out
}

/// The bodies a stance must stay clear of: every scene body whose top is above SUPPORT m.
fn obstacles(objects: &[(String, Value)]) -> Vec<&Value> {
	objects
		.iter()
		.map(|(_, o)| o)
		.filter(|o| {
			let (Some(half), Some(pos), Some(r)) = (vec3(o.get("half")), vec3(o.get("pos")), m3(o.get("R"))) else { return false };
			pos[1] + 2.0 * half[1] * r[1][1] > SUPPORT
		})
		.collect()
}

/// How far the body at c, h is clear of the obstacles (m; negative: inside one by that much, past MARGIN).
fn clearance(host: &dyn Host, sk: &Skeleton, boxes: &[&Value], c: [f64; 2], h: f64) -> f64 {
	let mut worst = f64::INFINITY;
	for (p, r) in body_points(sk, c, h) {
		for b in boxes {
			worst = worst.min(host.sd_box(p, b) - r - MARGIN);
		}
	}
	worst
}

/// `clearStance(sk, scene, c, h)`: a stance at c ([x, z]) facing h moved the least distance out of the scene's bodies:
/// Some((at, moved)) or None when it is clear.
pub fn clear_stance(host: &dyn Host, sk: &Skeleton, scene: &Value, c: [f64; 2], h: f64) -> Option<([f64; 2], f64)> {
	let objects = fields(scene.get("objects"));
	let boxes = obstacles(objects);
	if boxes.is_empty() || clearance(host, sk, &boxes, c, h) >= 0.0 {
		return None;
	}
	let r = ry(h);
	let mut d = STEP;
	while d <= SLIDE + 1e-9 {
		for [x, z] in dirs() {
			let v = apply(&r, [x * d, 0.0, z * d]);
			let at = [c[0] + v[0], c[1] + v[2]];
			if clearance(host, sk, &boxes, at, h) >= 0.0 {
				return Some((at.map(|n| fixed(n, 4)), fixed(d, 2)));
			}
		}
		d += STEP;
	}
	None
}

/// `standClearance(sk, scene, c, h, skip)`: the standing body at c ([x, z]) facing h: its least distance to the bodies
/// (ids not in skip; m, negative inside).
pub fn stand_clearance(host: &dyn Host, sk: &Skeleton, scene: &Value, c: [f64; 2], h: f64, skip: &[String]) -> f64 {
	let objects: Vec<(String, Value)> = fields(scene.get("objects")).iter().filter(|(id, _)| !skip.contains(id)).cloned().collect();
	let boxes = obstacles(&objects);
	if boxes.is_empty() {
		f64::INFINITY
	} else {
		clearance(host, sk, &boxes, c, h)
	}
}

/// The world point an anchor definition names on the still scene, as anchors.js resolves it: world p; an object's (or
/// a group's) `local` point, its base pivot without one; with `grasp` and no `local`, the centre of its parts (where a
/// thin part's socket sits). None for any other kind.
fn anchor_point(host: &dyn Host, scene: &Value, a: Option<&Value>) -> Option<V> {
	let kind = a.and_then(|a| a.get("kind")).and_then(Value::as_str);
	let a = a?;
	if kind == Some("world") {
		if let Some(Value::Arr(_)) = a.get("p") {
			return vec3(a.get("p"));
		}
	}
	if kind != Some("object") {
		return None;
	}
	let id = a.get("object").and_then(Value::as_str)?;
	let o = scene.get("objects").and_then(|x| x.get(id)).filter(|v| !v.is_null()).or_else(|| scene.get("groups").and_then(|x| x.get(id)))?;
	let local = a.get("local").filter(|v| crate::v3::val::truthy_ref(v));
	if !crate::v3::val::truthy(a.get("grasp")) || local.is_some() {
		let l = a.get("local").filter(|v| !v.is_null()).map(|v| vec3(Some(v)).unwrap_or([f64::NAN; 3])).unwrap_or([0.0; 3]);
		return Some(add(vec3(o.get("pos")).unwrap_or([f64::NAN; 3]), apply(&m3(o.get("R")).unwrap_or([[f64::NAN; 3]; 3]), l)));
	}
	let centres: Vec<V> = host
		.parts_of(scene, id)
		.iter()
		.filter_map(|pid| scene.get("objects").and_then(|x| x.get(pid)))
		.filter(|p| p.get("half").is_some_and(crate::v3::val::truthy_ref))
		.map(|p| add(vec3(p.get("pos")).unwrap_or([f64::NAN; 3]), apply(&m3(p.get("R")).unwrap_or([[f64::NAN; 3]; 3]), [0.0, vec3(p.get("half")).unwrap_or([f64::NAN; 3])[1], 0.0])))
		.collect();
	let n = centres.len() as f64;
	Some(centres.iter().fold([0.0; 3], |m, p| add(m, p.map(|v| v / n))))
}

/// `reachStance(ctx)`'s answer.
pub struct Reach {
	pub at: [f64; 2],
	pub heading: f64,
	pub anchor: Value,
	pub moved: f64,
}

/// `reachStance(ctx)`: the stance for a standIdle with no `at`: the first reachGrip after it in `use` and its anchor.
/// The body keeps its facing (args.heading, else the keyed yaw, else 0) and steps up to the anchor: the reaching
/// shoulder lined up with it, COMFORT of the arm's length from it (at least NEAREST m ahead), then straight back out of
/// any body in the way. None when no reachGrip follows or its anchor has no still point.
pub fn reach_stance(ctx: &Ctx) -> Option<Reach> {
	let next = ctx.uses.iter().skip(ctx.index + 1).find(|u| u.get("skill").and_then(Value::as_str) == Some("reachGrip"))?;
	let nargs = next.get("args");
	let a = nargs.and_then(|x| x.get("define")).filter(|v| !v.is_null()).or_else(|| nargs.and_then(|x| x.get("anchor")).and_then(Value::as_str).and_then(|n| ctx.anchors.get(n)));
	let t = anchor_point(ctx.host, ctx.scene, a)?;
	let s = if nargs.and_then(|x| x.get("side")).and_then(Value::as_str) == Some("l") { "Left" } else { "Right" };
	let (hip, sh) = (ctx.rest("Hips"), ctx.rest(&format!("{s}Arm")));
	let arm = len(sub(ctx.rest(&format!("{s}ForeArm")), sh)) + len(sub(ctx.rest(&format!("{s}Hand")), ctx.rest(&format!("{s}ForeArm")))) + len(sub(ctx.rest(&format!("{s}HandMiddle2")), ctx.rest(&format!("{s}Hand"))));
	let dy = sh[1] - t[1];
	let ahead = NEAREST.max(cc_doc::math::sqrt(0f64.max((COMFORT * arm) * (COMFORT * arm) - dy * dy)));
	let h = num(ctx.arg("heading").filter(|v| !v.is_null())).or_else(|| num(ctx.st("yaw").filter(|v| !v.is_null()))).unwrap_or(0.0);
	let r = ry(h);
	let objects = fields(ctx.scene.get("objects"));
	let boxes = obstacles(objects);
	let off = apply(&r, [sh[0] - hip[0], 0.0, sh[2] - hip[2] + ahead]);
	let c0 = [t[0] - off[0], t[2] - off[2]];
	let mut moved = 0.0;
	let mut c = c0;
	while moved <= SLIDE + 1e-9 && clearance(ctx.host, ctx.sk, &boxes, c, h) < 0.0 {
		let back = apply(&r, [0.0, 0.0, -(moved + STEP)]);
		c = [c0[0] + back[0], c0[1] + back[2]];
		moved += STEP;
	}
	Some(Reach { at: c.map(|n| fixed(n, 4)), heading: h, anchor: nargs.and_then(|x| x.get("anchor")).cloned().unwrap_or(Value::Null), moved: fixed(moved, 2) })
}
