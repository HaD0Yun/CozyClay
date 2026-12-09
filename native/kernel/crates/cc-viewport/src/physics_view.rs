//! What the physics overlay draws, frame by frame (lane page-overlays): a port of `src/motion3/physics-view.js`
//! (comAt, supportAt, airArcs, physicsView), `src/motion3/physics-trail.js` (tipTrails) and the parts of motion3 QA
//! they call, one to one, as the page reads them at 73ed8132:
//! - `physics-frames.js` takeOut, trackPose, obstaclesAt (the frames QA measured, rebuilt from the installed take);
//! - `scene.js` motionScene, groupsOf and `object-size.js` objectSize (the obstacle boxes);
//! - `carried.js` isCarried, isFollow, isSwitch, movesRecord, compose, relative;
//! - `qa/com.js` SEGMENT_FRACTIONS, centerOfMass, bodyCentre, convexHull, supportMargin, balanceAt;
//! - `qa/ground.js` groundY, groundSole (SINK, the vertical-line test of a box's top);
//! - `qa/geometry.js` CAPSULES, capsulesFor, segPoints, fingerCapsules, sdBox, solePoints;
//! - `qa/style.js` supported (FLOOR_REST), balanceFrames, handDown, airRuns, missingFall, floatChecks (FLOAT_LIMIT);
//! - `qa/support.js` skinCarries, boxDist, boxesAt, overTop; `qa/floor.js` bodySkin, visitSkin (COARSE);
//! - `body.js` bodyFor, decode (the fitted body of the X and Y Bot, the same asset files `src/motion3/rigs/*-body.json`);
//! - `qa/body-checks.js` regionOf; `qa/ballistic.js` ballisticArc; `qa/checks.js` QA_LIMITS.balance.
//!
//! The skeleton, forward kinematics and the 3x3 math are cc-pose's ports of motion3 (`motion3_compiler_skeleton`,
//! `motion3_rigs_index`, `motion3_compiler_math::r3`). Transcendentals through `cc_doc::math`.
//!
//! - `physics-trail.js` springTips, tipTrails (TRAIL_FRAMES), with `object-pose.js` partsOf and `free-motion.js` corners.
//!
//! Not ported (counted where met): `expandUse` of a spec that `use`s skills (the motion3 skill library): such a take's
//! spec is read as stored, as takeOut's own fallback does when expandUse throws.
//! Per-model data of the JS (the two shipped body fits) is ported as it is (rules 1, 2).
use cc_doc::json::{self, Value};
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{self, M3, V};
use cc_pose::m::motion3_compiler_skeleton::{bone_point_typed, fk_typed, rig_scale_typed, sole_heel_typed, Skeleton, State};
use cc_view::page::physics_overlay::OverlayFrame;
use cc_view::scene::character_playback::Take;
use std::sync::Arc;

/// qa/checks.js QA_LIMITS.balance.
const BALANCE_LIMIT: f64 = 0.08;
/// physics-view.js: floatChecks judges runs of this many frames or more.
const MIN_RUN: usize = 4;

// ---- object-size.js, scene.js, carried.js ----

/// One motion box (scene.js motionScene's entry): base pivot, rotation, half size, ancestors.
#[derive(Clone, Debug)]
pub struct MBox {
	pub id: String,
	pub pos: V,
	pub r: M3,
	pub half: Option<V>,
	pub ancestors: Vec<String>,
	pub ancestor_poses: Vec<(V, M3)>,
	pub ignore: bool,
}

fn num(v: Option<&Value>, d: f64) -> f64 {
	match v {
		Some(Value::Num(n)) => *n,
		_ => d,
	}
}

/// object-size.js `objectSize(object)`.
fn object_size(o: &Value) -> V {
	let fp = o.get("footprint");
	[num(fp.and_then(|f| f.get("width")), 1.0) * num(o.get("scaleX"), 1.0), num(o.get("height"), 1.0) * num(o.get("scaleY"), 1.0), num(fp.and_then(|f| f.get("depth")), 1.0) * num(o.get("scaleZ"), 1.0)]
}

fn pose_of(o: &Value) -> (V, M3) {
	([num(o.get("x"), 0.0), num(o.get("y"), 0.0), num(o.get("z"), 0.0)], r3::mul(&r3::rx(num(o.get("rotX"), 0.0)), &r3::mul(&r3::ry(num(o.get("rot"), 0.0)), &r3::rz(num(o.get("rotZ"), 0.0)))))
}

fn id_of(o: &Value) -> String {
	o.get("id").map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_json())).unwrap_or_default()
}

/// scene.js `motionScene(objects).objects` (bodies only, in record order; a later record of an id replaces).
pub fn motion_scene(objects: &[Value]) -> Vec<(String, MBox)> {
	let by_id = |id: &Value| objects.iter().rev().find(|o| o.get("id") == Some(id));
	let mut out: Vec<(String, MBox)> = Vec::new();
	for o in objects {
		if o.is_null() || o.get("hidden").is_some_and(|h| cc_view::page::view_ghosts::truthy(h)) {
			continue;
		}
		let size = object_size(o);
		// ancestorsOf: parent records, nearest first (a cycle, a missing parent or an attached record stops it)
		let mut up: Vec<&Value> = Vec::new();
		let mut p = o.get("parent").and_then(by_id);
		while let Some(q) = p {
			if up.iter().any(|u| std::ptr::eq(*u, q)) || q.get("attach").is_some_and(cc_view::page::view_ghosts::truthy) {
				break;
			}
			up.push(q);
			p = q.get("parent").and_then(by_id);
		}
		let renderer = o.get("renderer").and_then(Value::as_str).unwrap_or("");
		if ["empty", "plane", "cutout"].contains(&renderer) || !(size[0] > 0.0 && size[1] > 0.0 && size[2] > 0.0) {
			continue;
		}
		let (pos, r) = pose_of(o);
		let id = id_of(o);
		let entry = MBox { id: id.clone(), pos, r, half: Some([size[0] / 2.0, size[1] / 2.0, size[2] / 2.0]), ancestors: up.iter().map(|u| id_of(u)).collect(), ancestor_poses: up.iter().map(|u| pose_of(u)).collect(), ignore: false };
		match out.iter_mut().find(|(k, _)| *k == id) {
			Some(e) => e.1 = entry,
			None => out.push((id, entry)),
		}
	}
	out
}

/// scene.js `groupsOf(scene)`: { id: { pos, R } } rebuilt from the entries' ancestors.
fn groups_of(objects: &[(String, MBox)]) -> Vec<(String, (V, M3))> {
	let mut groups: Vec<(String, (V, M3))> = Vec::new();
	for (_, o) in objects {
		for (i, g) in o.ancestors.iter().enumerate() {
			if !groups.iter().any(|(k, _)| k == g) {
				let pose = o.ancestor_poses.get(i).copied().unwrap_or(([0.0; 3], r3::i3()));
				groups.push((g.clone(), pose));
			}
		}
	}
	groups
}

fn is_carried(o: &Value) -> bool {
	o.get("prop").and_then(Value::as_str).is_some()
}
fn is_follow(o: &Value) -> bool {
	!is_carried(o) && o.get("follow").is_some()
}
fn is_switch(o: &Value) -> bool {
	matches!(o, Value::Obj(_)) && ["prop", "follow", "pivot", "axis", "channel", "keys", "fall"].iter().all(|k| o.get(k).is_none())
}
/// carried.js `movesRecord(o)`.
fn moves_record(o: Option<&Value>) -> bool {
	o.is_some_and(|o| matches!(o, Value::Obj(_)) && !is_switch(o))
}

/// physics-frames.js `trackPose(track, f)`.
pub fn track_pose(take: &Take, id: &str, f: usize) -> Option<(V, M3)> {
	let tr = &take.objects.iter().find(|(k, _)| k == id)?.1;
	let (p, q) = (tr.pos.as_ref()?, tr.quat.as_ref()?);
	if (f + 1) * 3 > p.len() {
		return None;
	}
	let at = |v: &[f32], i: usize| v.get(i).map_or(f64::NAN, |x| *x as f64);
	Some(([at(p, f * 3), at(p, f * 3 + 1), at(p, f * 3 + 2)], r3::mat_from_quat([at(q, f * 4), at(q, f * 4 + 1), at(q, f * 4 + 2), at(q, f * 4 + 3)])))
}

/// physics-frames.js `obstaclesAt(take, spec, scene, f)`.
fn obstacles_at(take: &Take, spec: &Value, scene: &[(String, MBox)], groups: &[(String, (V, M3))], f: usize) -> Vec<MBox> {
	let entries = spec.get("objects");
	let mut out = Vec::new();
	for (id, o) in scene {
		let chain: Vec<&String> = std::iter::once(id).chain(o.ancestors.iter()).collect();
		let mover = chain.into_iter().find(|k| moves_record(entries.and_then(|e| e.get(k))));
		let Some(mover) = mover else {
			out.push(o.clone());
			continue;
		};
		let entry = entries.and_then(|e| e.get(mover)).unwrap();
		if is_carried(entry) || is_follow(entry) {
			continue;
		}
		let rest = scene.iter().find(|(k, _)| k == mover).map(|(_, b)| (b.pos, b.r)).or_else(|| groups.iter().find(|(k, _)| k == mover).map(|(_, g)| *g));
		match (track_pose(take, mover, f), rest) {
			(Some(pose), Some(rest)) => {
				// compose(pose, relative(rest, o))
				let rel_pos = r3::apply(&r3::t(&rest.1), r3::sub(o.pos, rest.0));
				let rel_r = r3::mul(&r3::t(&rest.1), &o.r);
				let mut b = o.clone();
				b.pos = r3::add(pose.0, r3::apply(&pose.1, rel_pos));
				b.r = r3::mul(&pose.1, &rel_r);
				out.push(b);
			}
			_ => out.push(o.clone()),
		}
	}
	out
}

// ---- the frames QA measured (physics-frames.js takeOut) ----

pub struct Out {
	pub sk: Arc<Skeleton>,
	pub frames: Vec<State>,
	pub spec: Value,
	pub fps: f64,
	/// objectsAt(f) per frame (built on first use in the JS; all frames here).
	pub boxes: Vec<Vec<MBox>>,
	/// The motion scene's bodies (`ctx.scene.objects`) and its groups (`groupsOf(scene)`).
	pub scene: Vec<(String, MBox)>,
	pub groups: Vec<(String, (V, M3))>,
	idx: Idx,
}

/// The joint indexes the QA reads, by name.
struct Idx {
	hips: usize,
	names: Vec<(String, usize)>,
}

impl Out {
	fn i(&self, name: &str) -> Option<usize> {
		if name == "Hips" {
			return Some(self.idx.hips);
		}
		self.idx.names.iter().find(|(n, _)| n == name).map(|(_, i)| *i)
	}
	fn p(&self, f: usize, j: usize) -> V {
		self.frames[f].p[j].unwrap_or([f64::NAN; 3])
	}
}

/// `takeOut(take, objects)` of a compiled take with its saved source (placement, spec); None for a body motion3 cannot
/// drive.
pub fn take_out(take: &Take, source: &Value, objects: &[Value], fps: f64) -> Option<Out> {
	if take.frame_count == 0 {
		return None;
	}
	let sk = cc_pose::m::motion3_rigs_index::skeleton_for_typed(&take.rig)?;
	let b = take.bones.len();
	let slot: Vec<Option<usize>> = take.bones.iter().map(|n| sk.idx(n)).collect();
	let placement = source.get("placement");
	let yaw = r3::ry(num(placement.and_then(|p| p.get("yaw")), 0.0));
	let at = placement.and_then(|p| p.get("position")).and_then(Value::as_arr).map(|a| [num(a.first(), 0.0), num(a.get(1), 0.0), num(a.get(2), 0.0)]).unwrap_or([0.0; 3]);
	let size = take.scale.unwrap_or(1.0);
	let mut frames = Vec::with_capacity(take.frame_count);
	for f in 0..take.frame_count {
		let mut quats: Vec<Option<[f64; 4]>> = vec![Some([0.0, 0.0, 0.0, 1.0]); sk.names.len()];
		for (bi, s) in slot.iter().enumerate() {
			if let Some(s) = s {
				let i = (f * b + bi) * 4;
				quats[*s] = Some([take.rot[i] as f64, take.rot[i + 1] as f64, take.rot[i + 2] as f64, take.rot[i + 3] as f64]);
			}
		}
		let local = fk_typed(&sk, &quats, [take.hips[f * 3] as f64, take.hips[f * 3 + 1] as f64, take.hips[f * 3 + 2] as f64]);
		frames.push(State {
			p: local.p.iter().map(|p| p.map(|p| r3::add(at, r3::apply(&yaw, if size == 1.0 { p } else { r3::scale(p, size) })))).collect(),
			r: local.r.iter().map(|r| r.map(|r| r3::mul(&yaw, &r))).collect(),
		});
	}
	let scene = motion_scene(objects);
	let groups = groups_of(&scene);
	// expandUse of a spec without skills is the spec itself; a spec that uses skills is read as stored (not ported)
	let spec = source.get("spec").cloned().unwrap_or(Value::Obj(Vec::new()));
	let boxes = (0..take.frame_count).map(|f| obstacles_at(take, &spec, &scene, &groups, f)).collect();
	let names = sk.index.clone();
	let hips = sk.idx("Hips")?;
	Some(Out { sk, frames, spec, fps, boxes, scene, groups, idx: Idx { hips, names } })
}

// ---- qa/geometry.js ----

/// CAPSULES: [part, from joint, to joint, radius].
fn capsules() -> Vec<(String, String, String, f64)> {
	let mut c: Vec<(String, String, String, f64)> = [("torso_lo", "Spine", "Spine2", 0.12), ("torso_hi", "Spine2", "Neck", 0.105), ("hips", "LeftUpLeg", "RightUpLeg", 0.095), ("neck", "Neck", "Head", 0.055)]
		.iter()
		.map(|(p, a, b, r)| (p.to_string(), a.to_string(), b.to_string(), *r))
		.collect();
	for s in ["Left", "Right"] {
		let k = if s == "Left" { "l" } else { "r" };
		for (p, a, b, r) in [("thigh", "UpLeg", "Leg", 0.07), ("shin", "Leg", "Foot", 0.05), ("uarm", "Arm", "ForeArm", 0.042), ("farm", "ForeArm", "Hand", 0.033), ("hand", "Hand", "HandMiddle3", 0.022)] {
			c.push((format!("{p}_{k}"), format!("{s}{a}"), format!("{s}{b}"), r));
		}
	}
	c
}

/// `capsulesFor(sk)`: the radii times the rig's girth.
fn capsules_for(sk: &Skeleton) -> Vec<(String, String, String, f64)> {
	let g = rig_scale_typed(sk, "girth");
	capsules().into_iter().map(|(p, a, b, r)| (p, a, b, if g == 1.0 { r } else { r * g })).collect()
}

/// `segPoints(a, b, n)`.
fn seg_points(a: V, b: V, n: usize) -> Vec<V> {
	(0..n).map(|i| r3::add(a, r3::scale(r3::sub(b, a), i as f64 / (n - 1) as f64))).collect()
}

/// `fingerCapsules(sk, s, side)`.
fn finger_capsules(sk: &Skeleton, s: &State, side: &str) -> Vec<(String, V, V, f64)> {
	let part = format!("fingers_{}", if side == "Left" { "l" } else { "r" });
	let k = rig_scale_typed(sk, "hand");
	let (r, past) = (0.009 * k, 0.002 * k);
	let mut out = Vec::new();
	for f in ["Thumb", "Index", "Middle", "Ring", "Pinky"] {
		let j: Vec<Option<usize>> = (1..=4).map(|i| sk.idx(&format!("{side}Hand{f}{i}"))).collect();
		if j.iter().any(Option::is_none) {
			return Vec::new();
		}
		for i in 0..3 {
			let a = s.p[j[i].unwrap()].unwrap_or([f64::NAN; 3]);
			let tip = s.p[j[i + 1].unwrap()].unwrap_or([f64::NAN; 3]);
			let ab = r3::sub(tip, a);
			let l = r3::len(ab);
			out.push((part.clone(), a, if i == 2 && l > 1e-9 { r3::sub(tip, r3::scale(ab, r3::js_min(0.9, (r - past) / l))) } else { tip }, r));
		}
	}
	out
}

/// `sdBox(p, box)`.
fn sd_box(p: V, b: &MBox) -> f64 {
	let half = b.half.unwrap_or([0.0; 3]);
	let q = r3::apply(&r3::t(&b.r), r3::sub(p, b.pos));
	let d = [q[0].abs() - half[0], (q[1] - half[1]).abs() - half[1], q[2].abs() - half[2]];
	let outside = r3::len([r3::js_max(d[0], 0.0), r3::js_max(d[1], 0.0), r3::js_max(d[2], 0.0)]);
	outside + r3::js_min(r3::js_max(r3::js_max(d[0], d[1]), d[2]), 0.0)
}

/// `solePoints(sk, s, side)`: heel, ball, tip.
fn sole_points(sk: &Skeleton, s: &State, side: &str) -> [V; 3] {
	let p = &sk.rest_world_pos;
	let foot = sk.idx(&format!("{side}Foot")).unwrap();
	let toe = sk.idx(&format!("{side}ToeBase")).unwrap();
	let toe_end = sk.idx(&format!("{side}Toe_End")).unwrap_or(toe);
	let hb = sole_heel_typed(sk);
	let heel_rest = [p[foot][0], hb[1], p[foot][2] - hb[0]];
	let heel_local = r3::apply(&r3::t(&sk.rest_world_rot[foot]), r3::sub(heel_rest, p[foot]));
	let below = |b: usize, drop: f64| if drop != 0.0 { bone_point_typed(s, b, r3::apply(&r3::t(&sk.rest_world_rot[b]), [0.0, -drop, 0.0])) } else { s.p[b].unwrap_or([f64::NAN; 3]) };
	[bone_point_typed(s, foot, heel_local), below(toe, sk.landmarks.sole.ball), below(toe_end, sk.landmarks.sole.tip)]
}

// ---- qa/ground.js ----

const SINK: f64 = 0.05;

struct GroundBox {
	rt: M3,
	c: V,
	half: V,
	up: V,
	r: f64,
}

fn ground_boxes(objs: &[MBox]) -> Vec<GroundBox> {
	objs.iter()
		.filter(|b| b.half.is_some() && !b.ignore)
		.map(|b| {
			let half = b.half.unwrap();
			GroundBox { rt: r3::t(&b.r), c: [b.pos[0] + b.r[0][1] * half[1], b.pos[1] + b.r[1][1] * half[1], b.pos[2] + b.r[2][1] * half[1]], half, up: [b.r[1][0], b.r[1][1], b.r[1][2]], r: r3::len(half) }
		})
		.collect()
}

fn top_over(b: &GroundBox, p: V) -> Option<f64> {
	if m::hypot(p[0] - b.c[0], p[2] - b.c[2]) > b.r {
		return None;
	}
	let q = r3::apply(&b.rt, r3::sub(p, b.c));
	let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
	for k in 0..3 {
		let (d, h) = (b.up[k], b.half[k]);
		if d.abs() < 1e-9 {
			if q[k].abs() > h {
				return None;
			}
			continue;
		}
		let (t1, t2) = ((-h - q[k]) / d, (h - q[k]) / d);
		lo = r3::js_max(lo, r3::js_min(t1, t2));
		hi = r3::js_min(hi, r3::js_max(t1, t2));
	}
	(lo <= hi).then_some(p[1] + hi)
}

/// `groundY(out, i, p)`.
fn ground_y(out: &Out, i: usize, p: V) -> f64 {
	let mut g = 0.0;
	for b in ground_boxes(&out.boxes[i]) {
		if let Some(top) = top_over(&b, p) {
			if top <= p[1] + SINK && top > g {
				g = top;
			}
		}
	}
	g
}

/// `groundSole(out, i, side)`: the sole points with y over the ground, and the ground heights.
fn ground_sole(out: &Out, i: usize, side: &str) -> ([V; 3], [f64; 3]) {
	let mut sp = sole_points(&out.sk, &out.frames[i], side);
	let mut ground = [0.0; 3];
	for k in 0..3 {
		ground[k] = ground_y(out, i, sp[k]);
		sp[k] = [sp[k][0], sp[k][1] - ground[k], sp[k][2]];
	}
	(sp, ground)
}

// ---- qa/com.js ----

const SEGMENTS: [(&str, &str, f64); 11] = [
	("Hips", "Spine1", 0.142),
	("Spine1", "Neck", 0.355),
	("Neck", "Head", 0.081),
	("LeftArm", "LeftForeArm", 0.028),
	("LeftForeArm", "LeftHand", 0.022),
	("RightArm", "RightForeArm", 0.028),
	("RightForeArm", "RightHand", 0.022),
	("LeftUpLeg", "LeftLeg", 0.100),
	("LeftLeg", "LeftFoot", 0.061),
	("RightUpLeg", "RightLeg", 0.100),
	("RightLeg", "RightFoot", 0.061),
];

/// `bodyCentre(sk, s)` (centerOfMass, or the trunk's average).
fn body_centre(sk: &Skeleton, s: &State) -> V {
	let mut c = [0.0; 3];
	let mut total = 0.0;
	let mut whole = true;
	for (a, b, mass) in SEGMENTS {
		let (Some(ia), Some(ib)) = (sk.idx(a), sk.idx(b)) else {
			whole = false;
			break;
		};
		let (Some(pa), Some(pb)) = (s.p[ia], s.p[ib]) else {
			whole = false;
			break;
		};
		for k in 0..3 {
			c[k] += mass * (pa[k] + pb[k]) / 2.0;
		}
		total += mass;
	}
	if whole {
		return c.map(|v| v / total);
	}
	let js: Vec<usize> = ["Hips", "Spine1", "Spine2", "Head"].iter().filter_map(|j| sk.idx(j)).collect();
	[0, 1, 2].map(|k| js.iter().fold(0.0, |acc, j| acc + s.p[*j].unwrap_or([f64::NAN; 3])[k]) / js.len() as f64)
}

fn cross2(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
	(a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// `convexHull(points)`: indexes into `points` (the JS keeps the points themselves; supportAt finds each by identity).
fn convex_hull(points: &[[f64; 2]]) -> Vec<usize> {
	let mut p: Vec<usize> = (0..points.len()).collect();
	p.sort_by(|&a, &b| {
		let d = points[a][0] - points[b][0];
		let d = if d != 0.0 && !d.is_nan() { d } else { points[a][1] - points[b][1] };
		d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
	});
	if p.len() < 3 {
		return p;
	}
	let half = |list: &[usize]| {
		let mut h: Vec<usize> = Vec::new();
		for &q in list {
			while h.len() >= 2 && cross2(points[h[h.len() - 2]], points[h[h.len() - 1]], points[q]) <= 1e-12 {
				h.pop();
			}
			h.push(q);
		}
		h.pop();
		h
	};
	let mut out = half(&p);
	let rev: Vec<usize> = p.iter().rev().copied().collect();
	out.extend(half(&rev));
	out
}

fn on_segment(c: [f64; 2], a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
	let d = [b[0] - a[0], b[1] - a[1]];
	let l2 = d[0] * d[0] + d[1] * d[1];
	let t = if l2 > 0.0 { r3::js_max(0.0, r3::js_min(1.0, ((c[0] - a[0]) * d[0] + (c[1] - a[1]) * d[1]) / l2)) } else { 0.0 };
	[a[0] + t * d[0], a[1] + t * d[1]]
}

/// `supportMargin(c, points).margin`.
fn support_margin(c: [f64; 2], points: &[[f64; 2]]) -> f64 {
	let h: Vec<[f64; 2]> = convex_hull(points).into_iter().map(|i| points[i]).collect();
	let mut best = f64::INFINITY;
	let n = if h.len() > 1 { h.len() } else { 1 };
	for i in 0..n {
		let q = if h.len() > 1 { on_segment(c, h[i], h[(i + 1) % h.len()]) } else { h[0] };
		let d = m::hypot(q[0] - c[0], q[1] - c[1]);
		if d < best {
			best = d;
		}
	}
	let inside = h.len() >= 3 && (0..h.len()).all(|i| cross2(h[i], h[(i + 1) % h.len()], c) >= 0.0);
	if inside {
		best
	} else {
		-best
	}
}

/// `balanceAt(out, i)`: None for "air".
#[derive(Clone, Debug)]
pub struct Balance {
	pub margin: f64,
	pub com: V,
	pub feet: Vec<[f64; 2]>,
	pub ground: Vec<f64>,
}

fn balance_at(out: &Out, i: usize) -> Option<Balance> {
	let n = out.frames.len();
	let h = out.idx.hips;
	let moving = i > 0 && i < n - 1 && m::hypot(out.p(i + 1, h)[0] - out.p(i - 1, h)[0], out.p(i + 1, h)[2] - out.p(i - 1, h)[2]) / 2.0 > 0.006;
	let (mut feet, mut ground) = (Vec::new(), Vec::new());
	for side in ["Left", "Right"] {
		let (sp, g) = ground_sole(out, i, side);
		if !moving && r3::js_min(sp[0][1], sp[1][1]) >= 0.02 {
			continue;
		}
		for k in 0..3 {
			feet.push([sp[k][0], sp[k][2]]);
			ground.push(g[k]);
		}
	}
	if feet.is_empty() {
		return None;
	}
	let com = body_centre(&out.sk, &out.frames[i]);
	let margin = support_margin([com[0], com[2]], &feet);
	Some(Balance { margin, com, feet, ground })
}

// ---- qa/style.js ----

/// A frame's balance: carried by a declared support (null), "air", or the balance.
#[derive(Clone, Debug)]
pub enum Frame {
	Supported,
	Air,
	On(Balance),
}

fn supported(out: &Out, f: usize, supports: &[Value]) -> bool {
	let caps = capsules_for(&out.sk);
	let p = |name: &str| out.i(name).map_or([f64::NAN; 3], |j| out.p(f, j));
	if caps.iter().any(|(part, a, b, r)| ["hips", "torso_lo", "torso_hi"].contains(&part.as_str()) && r3::js_min(p(a)[1], p(b)[1]) - r < 0.04) {
		return true;
	}
	supports.iter().any(|sp| {
		let object = sp.get("object").map(|o| o.as_str().map(str::to_string).unwrap_or_else(|| o.to_json())).unwrap_or_default();
		let Some(bx) = out.boxes[f].iter().find(|b| b.id == object) else { return false };
		let part = sp.get("part").and_then(Value::as_str).unwrap_or("hips");
		let Some(cap) = caps.iter().find(|c| c.0 == part) else { return false };
		let min = seg_points(p(&cap.1), p(&cap.2), 9).into_iter().map(|q| sd_box(q, bx)).fold(f64::INFINITY, r3::js_min);
		min - cap.3 < num(sp.get("tol"), 0.04)
	})
}

/// `balanceFrames(out, supports)`.
fn balance_frames(out: &Out, supports: &[Value]) -> Vec<Frame> {
	(0..out.frames.len()).map(|f| if supported(out, f, supports) { Frame::Supported } else { balance_at(out, f).map_or(Frame::Air, Frame::On) }).collect()
}

fn hand_down(out: &Out, f: usize) -> bool {
	["Left", "Right"].iter().any(|s| [format!("{s}Hand"), format!("{s}HandMiddle1")].iter().any(|j| out.i(j).is_some_and(|j| out.p(f, j)[1] - ground_y(out, f, out.p(f, j)) < 0.06)))
}

/// `airRuns(out, supports)` (skin on).
fn air_runs(out: &Out, supports: &[Value], skin: &Skin) -> Vec<(usize, usize)> {
	let n = out.frames.len();
	let air: Vec<bool> = (0..n)
		.map(|f| {
			["Left", "Right"].iter().all(|s| {
				let (sp, _) = ground_sole(out, f, s);
				r3::js_min(sp[0][1], sp[1][1]) >= 0.02
			}) && !hand_down(out, f)
				&& !supported(out, f, supports)
				&& !skin_carries(out, f, skin)
		})
		.collect();
	let mut runs = Vec::new();
	let mut a = 0;
	while a < n {
		if !air[a] {
			a += 1;
			continue;
		}
		let mut b = a;
		while b + 1 < n && air[b + 1] {
			b += 1;
		}
		runs.push((a, b));
		a = b + 1;
	}
	runs
}

fn missing_fall(out: &Out, a: usize, b: usize) -> f64 {
	let n = out.frames.len() as i64;
	let g = 9.81 / (out.fps * out.fps);
	let y = |f: i64| out.p(f.clamp(0, n - 1) as usize, out.idx.hips)[1];
	let (a, b) = (a as i64, b as i64);
	let vin = if a > 0 { y(a) - y(a - 1) } else { y(a + 1) - y(a) };
	let vout = if b < n - 1 { y(b + 1) - y(b) } else { y(b) - y(b - 1) };
	1.0 - (vin - vout) / (b - a + 1) as f64 / g
}

/// The frames `floatChecks(out, checks)` marks FLOAT.
fn float_frames(out: &Out, runs: &[(usize, usize)]) -> Vec<usize> {
	let mut frames = Vec::new();
	for &(a, b) in runs {
		if b - a + 1 < 4 || missing_fall(out, a, b) <= 0.75 {
			continue;
		}
		frames.extend(a..=b);
	}
	frames
}

// ---- body.js, qa/floor.js, qa/support.js ----

/// The fitted body's skin points one per COARSE cube: (bone, local point, part).
pub struct Skin {
	pub points: Option<Vec<(usize, V, String)>>,
}

const X_BODY: &str = include_str!("../../../../../src/motion3/rigs/x-bot-tpose-body.json");
const Y_BODY: &str = include_str!("../../../../../src/motion3/rigs/y-bot-tpose-body.json");

fn base64(text: &str) -> Vec<i8> {
	const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
	let mut out = Vec::new();
	let (mut acc, mut bits) = (0u32, 0u32);
	for &c in text.as_bytes() {
		let Some(v) = ABC.iter().position(|&a| a == c) else { continue };
		acc = (acc << 6) | v as u32;
		bits += 6;
		if bits >= 8 {
			bits -= 8;
			out.push(((acc >> bits) & 255) as u8 as i8);
		}
	}
	out
}

/// qa/body-checks.js `regionOf(sk, b)`.
fn region_of(sk: &Skeleton, b: usize) -> String {
	let name = sk.names.get(b).cloned().unwrap_or_default();
	let side = if name.starts_with("Left") { "_l" } else if name.starts_with("Right") { "_r" } else { "" };
	let hit = if name == "Hips" {
		Some("hips")
	} else if name == "Spine" || name == "Spine1" {
		Some("torso_lo")
	} else if name == "Spine2" {
		Some("torso_hi")
	} else if name == "Neck" {
		Some("neck")
	} else if name.starts_with("Head") {
		Some("head")
	} else if name.ends_with("Shoulder") {
		Some("shoulder")
	} else if name.ends_with("UpLeg") {
		Some("thigh")
	} else if name.ends_with("Leg") {
		Some("shin")
	} else if name.contains("Foot") || name.contains("Toe") {
		Some("foot")
	} else if name.ends_with("ForeArm") {
		Some("farm")
	} else if name.ends_with("Arm") {
		Some("uarm")
	} else if name.ends_with("Hand") {
		Some("hand")
	} else {
		None
	};
	hit.map_or(name.clone(), |h| format!("{h}{side}"))
}

/// floor.js `bodySkin(sk, COARSE)` of the shipped fits.
pub fn body_skin(sk: &Skeleton) -> Skin {
	let text = match sk.model.as_str() {
		"x-bot-tpose" => X_BODY,
		"y-bot-tpose" => Y_BODY,
		_ => return Skin { points: None },
	};
	let Ok(fit) = json::parse(text) else { return Skin { points: None } };
	let step = num(fit.get("step"), 0.015);
	let spacing = 0.03;
	let mut out = Vec::new();
	for (name, g) in fit.get("grids").and_then(Value::as_obj).unwrap_or(&[]) {
		let Some(b) = sk.idx(name) else { continue };
		if sk.names[b].contains("Foot") || sk.names[b].contains("Toe") {
			continue;
		}
		let dims: Vec<usize> = g.get("dims").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|v| v.as_f64().unwrap_or(0.0) as usize).collect();
		let min: Vec<f64> = g.get("min").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|v| v.as_f64().unwrap_or(0.0)).collect();
		let data = base64(g.get("data").and_then(Value::as_str).unwrap_or(""));
		let (nx, ny, nz) = (dims[0], dims[1], dims[2]);
		let at = |i: usize, j: usize, k: usize| data.get((i * ny + j) * nz + k).map_or(f64::NAN, |v| *v as f64) / 1000.0;
		let part = region_of(sk, b);
		let mut seen = std::collections::HashSet::new();
		for i in 1..nx - 1 {
			for j in 1..ny - 1 {
				for k in 1..nz - 1 {
					let d = at(i, j, k);
					if d.abs() > step / 2.0 {
						continue;
					}
					let grad = [at(i + 1, j, k) - at(i - 1, j, k), at(i, j + 1, k) - at(i, j - 1, k), at(i, j, k + 1) - at(i, j, k - 1)];
					let l = r3::len(grad);
					if l < 1e-9 {
						continue;
					}
					let q = r3::sub([min[0] + i as f64 * step, min[1] + j as f64 * step, min[2] + k as f64 * step], r3::scale(grad, d / l));
					let cell = q.map(|v| m::floor(v / spacing) as i64);
					if seen.insert(cell) {
						out.push((b, q, part.clone()));
					}
				}
			}
		}
	}
	Skin { points: Some(out) }
}

/// `bodySkin` once per model (the JS caches it per skeleton).
fn skin_of(sk: &Skeleton) -> Arc<Skin> {
	static MADE: std::sync::Mutex<Vec<(String, Arc<Skin>)>> = std::sync::Mutex::new(Vec::new());
	if let Some((_, s)) = MADE.lock().unwrap().iter().find(|(m, _)| *m == sk.model) {
		return s.clone();
	}
	let s = Arc::new(body_skin(sk));
	MADE.lock().unwrap().push((sk.model.clone(), s.clone()));
	s
}

/// floor.js `visitSkin(sk, s, visit, keep)`.
fn visit_skin(sk: &Skeleton, s: &State, skin: &Skin, visit: &mut dyn FnMut(&str, f64, f64, f64, f64) -> bool, keep: Option<&dyn Fn(&str) -> bool>) -> bool {
	let kept = |part: &str| keep.is_none_or(|k| k(part));
	let axis = |part: &str, a: V, b: V, r: f64, visit: &mut dyn FnMut(&str, f64, f64, f64, f64) -> bool| kept(part) && seg_points(a, b, 3).into_iter().any(|p| visit(part, p[0], p[1], p[2], r));
	if let Some(points) = &skin.points {
		for (b, q, part) in points {
			if !kept(part) {
				continue;
			}
			let (Some(rr), Some(pp)) = (s.r[*b], s.p[*b]) else { continue };
			let w = [pp[0] + rr[0][0] * q[0] + rr[0][1] * q[1] + rr[0][2] * q[2], pp[1] + rr[1][0] * q[0] + rr[1][1] * q[1] + rr[1][2] * q[2], pp[2] + rr[2][0] * q[0] + rr[2][1] * q[1] + rr[2][2] * q[2]];
			if visit(part, w[0], w[1], w[2], 0.0) {
				return true;
			}
		}
	} else {
		for (part, a, b, r) in capsules_for(sk) {
			let (Some(ia), Some(ib)) = (sk.idx(&a), sk.idx(&b)) else { continue };
			if axis(&part, s.p[ia].unwrap_or([f64::NAN; 3]), s.p[ib].unwrap_or([f64::NAN; 3]), r, visit) {
				return true;
			}
		}
	}
	["Left", "Right"].iter().any(|side| finger_capsules(sk, s, side).into_iter().any(|(part, a, b, r)| axis(&part, a, b, r, visit)))
}

struct SupportBox {
	b: MBox,
	rt: M3,
	c: V,
	r: f64,
	top: Option<V>,
}

/// support.js `boxDist`.
fn box_dist(b: &SupportBox, x: f64, y: f64, z: f64) -> f64 {
	let half = b.b.half.unwrap();
	let (px, py, pz) = (x - b.b.pos[0], y - b.b.pos[1], z - b.b.pos[2]);
	let rt = b.rt;
	let d0 = (rt[0][0] * px + rt[0][1] * py + rt[0][2] * pz).abs() - half[0];
	let d1 = (rt[1][0] * px + rt[1][1] * py + rt[1][2] * pz - half[1]).abs() - half[1];
	let d2 = (rt[2][0] * px + rt[2][1] * py + rt[2][2] * pz).abs() - half[2];
	m::hypot3(r3::js_max(d0, 0.0), r3::js_max(d1, 0.0), r3::js_max(d2, 0.0)) + r3::js_min(r3::js_max(r3::js_max(d0, d1), d2), 0.0)
}

fn support_boxes(out: &Out, f: usize) -> Vec<SupportBox> {
	out.boxes[f]
		.iter()
		.filter(|b| b.half.is_some() && !b.ignore)
		.map(|b| {
			let half = b.half.unwrap();
			SupportBox {
				rt: r3::t(&b.r),
				r: m::hypot3(half[0], half[1], half[2]),
				c: [b.pos[0] + b.r[0][1] * half[1], b.pos[1] + b.r[1][1] * half[1], b.pos[2] + b.r[2][1] * half[1]],
				top: (b.r[1][1] > 0.99).then(|| [0, 1, 2].map(|i: usize| b.pos[i] + 2.0 * half[1] * b.r[i][1])),
				b: b.clone(),
			}
		})
		.collect()
}

fn over_top(out: &Out, f: usize, b: &SupportBox, x: f64, low: f64, z: f64) -> Option<f64> {
	let Some(top) = b.top else {
		let g = ground_y(out, f, [x, low, z]);
		return (g > 0.0).then_some(low - g);
	};
	let half = b.b.half.unwrap();
	let (px, pz) = (x - b.b.pos[0], z - b.b.pos[2]);
	let rt = b.rt;
	if !((rt[0][0] * px + rt[0][2] * pz).abs() <= half[0] && (rt[2][0] * px + rt[2][2] * pz).abs() <= half[2]) {
		return None;
	}
	let n = rt[1];
	let y = top[1] - (n[0] * (x - top[0]) + n[2] * (z - top[2])) / n[1];
	Some(low - y)
}

/// support.js `skinCarries(out, f)`.
fn skin_carries(out: &Out, f: usize, skin: &Skin) -> bool {
	const NEAR: f64 = 0.05;
	let sk = &out.sk;
	let s = &out.frames[f];
	let low = s.p.iter().flatten().map(|p| p[1]).fold(f64::INFINITY, r3::js_min) - 0.2;
	if low < NEAR && visit_skin(sk, s, skin, &mut |_, _, y, _, r| y - r < NEAR, None) {
		return true;
	}
	let boxes = support_boxes(out, f);
	if boxes.is_empty() {
		return false;
	}
	let hands: Vec<V> = ["LeftHand", "RightHand"].iter().filter_map(|j| out.i(j)).map(|j| out.p(f, j)).collect();
	let held: Vec<&SupportBox> = boxes.iter().filter(|b| hands.iter().any(|h| m::hypot3(h[0] - b.c[0], h[1] - b.c[1], h[2] - b.c[2]) < b.r + 0.25)).collect();
	let hand_part = |p: &str| p.strip_suffix("_l").or(p.strip_suffix("_r")).is_some_and(|stem| stem == "hand" || stem == "fingers");
	if !held.is_empty() && visit_skin(sk, s, skin, &mut |_, x, y, z, r| held.iter().any(|b| box_dist(b, x, y, z) - r < NEAR), Some(&hand_part)) {
		return true;
	}
	let high = boxes.iter().map(|b| b.c[1] + b.r).fold(f64::NEG_INFINITY, r3::js_max) + NEAR;
	low < high
		&& visit_skin(
			sk,
			s,
			skin,
			&mut |_, x, y, z, r| {
				y - r < high
					&& boxes.iter().any(|b| match over_top(out, f, b, x, y - r, z) {
						Some(h) => h > -SINK && h < NEAR,
						None => false,
					})
			},
			None,
		)
}

// ---- qa/ballistic.js ----

struct Arc2 {
	from: usize,
	to: usize,
	delta: Vec<f64>,
	worst: usize,
}

fn ballistic_arc(y: &[f64], a: usize, b: usize, g: f64) -> Option<Arc2> {
	if b < a || !(g > 0.0) || a == 0 || b + 1 > y.len() - 1 {
		return None;
	}
	let (aa, bb) = (a - 1, b + 1);
	let (ya, yb) = (y[aa], y[bb]);
	let t = (bb - aa) as f64;
	if !ya.is_finite() || !yb.is_finite() {
		return None;
	}
	let v0 = (yb - ya) / t + g * t / 2.0;
	let mut delta = Vec::new();
	let mut worst = a;
	for f in a..=b {
		if !y[f].is_finite() {
			return None;
		}
		let t = (f - aa) as f64;
		let d = ya + v0 * t - g / 2.0 * t * t - y[f];
		delta.push(d);
		if d.abs() > delta[worst - a].abs() {
			worst = f;
		}
	}
	Some(Arc2 { from: aa, to: bb, delta, worst })
}

// ---- physics-view.js ----

/// One air arc: its run, anchors, whether QA calls it FLOAT, the hips path, the parabola and the worst gap.
pub struct AirArc {
	pub a: usize,
	pub b: usize,
	pub float: bool,
	pub path: Vec<V>,
	pub fit: Vec<V>,
	pub worst: f64,
}

/// `physicsView(take, objects)`: the frames, the balance of every frame and the air arcs.
pub struct PhysicsView {
	pub out: Out,
	pub limit: f64,
	pub balance: Vec<Frame>,
	pub arcs: Vec<AirArc>,
	/// physics-trail.js `springTips(view)`: each spring object the take tracks, with its tip in its own frame.
	pub tips: Vec<(String, V)>,
	/// The take the trails read their tracks from (`view.take`).
	take: Take,
}

/// physics-trail.js `TRAIL_FRAMES`: how many frames back a trail reaches (the playhead's frame included).
pub const TRAIL_FRAMES: usize = 24;

/// free-motion.js `corners(box)`: base pivot, x and z about the centre, y from the base up.
fn corners(b: &MBox) -> Vec<V> {
	let half = b.half.unwrap_or([f64::NAN; 3]);
	let mut out = Vec::with_capacity(8);
	for x in [-1.0, 1.0] {
		for y in [0.0, 2.0] {
			for z in [-1.0, 1.0] {
				out.push(r3::add(b.pos, r3::apply(&b.r, [x * half[0], y * half[1], z * half[2]])));
			}
		}
	}
	out
}

/// physics-trail.js `springTips(view)`: per spec object with a truthy `spring`, a rest pose (a body or a group) and a
/// tracked position, the corner of its parts' boxes (object-pose.js partsOf: itself and every body under it) farthest
/// from its anchor, in its own frame.
fn spring_tips(take: &Take, out: &Out) -> Vec<(String, V)> {
	let mut list = Vec::new();
	let Some(entries) = out.spec.get("objects").and_then(Value::as_obj) else { return list };
	for (id, o) in entries {
		if !o.get("spring").is_some_and(cc_view::page::view_ghosts::truthy) {
			continue;
		}
		let rest = out.scene.iter().find(|(k, _)| k == id).map(|(_, b)| (b.pos, b.r)).or_else(|| out.groups.iter().find(|(k, _)| k == id).map(|(_, g)| *g));
		let tracked = take.objects.iter().find(|(k, _)| k == id).is_some_and(|(_, t)| t.pos.is_some());
		let Some(rest) = rest.filter(|_| tracked) else { continue };
		let mut local: Option<V> = None;
		for (_, part) in out.scene.iter().filter(|(k, b)| k == id || b.ancestors.iter().any(|a| a == id)) {
			for c in corners(part) {
				let q = r3::apply(&r3::t(&rest.1), r3::sub(c, rest.0));
				if local.map_or(true, |l| r3::len(q) > r3::len(l) + 1e-9) {
					local = Some(q);
				}
			}
		}
		if let Some(local) = local {
			list.push((id.clone(), local));
		}
	}
	list
}

/// physicsView of a compiled take and its source over the authored records.
pub fn physics_view(take: &Take, source: &Value, objects: &[Value], fps: f64) -> Option<PhysicsView> {
	let out = take_out(take, source, objects, fps)?;
	let checks = out.spec.get("checks").cloned().unwrap_or(Value::Obj(Vec::new()));
	let limit = checks.get("limits").and_then(|l| l.get("balance")).and_then(Value::as_f64).unwrap_or(BALANCE_LIMIT);
	let supports: Vec<Value> = checks.get("supports").and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
	let balance = balance_frames(&out, &supports);
	let skin = skin_of(&out.sk);
	let runs = air_runs(&out, &supports, &skin);
	let floats = float_frames(&out, &runs);
	let hips: Vec<V> = (0..out.frames.len()).map(|f| out.p(f, out.idx.hips)).collect();
	let y: Vec<f64> = hips.iter().map(|p| p[1]).collect();
	let g = 9.81 / (out.fps * out.fps);
	let mut arcs = Vec::new();
	for &(a, b) in &runs {
		let Some(arc) = (b - a + 1 >= MIN_RUN).then(|| ballistic_arc(&y, a, b, g)).flatten() else { continue };
		let path: Vec<V> = hips[arc.from..=arc.to].to_vec();
		let fit = path.iter().enumerate().map(|(i, p)| if i == 0 || i == path.len() - 1 { *p } else { [p[0], p[1] + arc.delta[i - 1], p[2]] }).collect();
		let float = (a..=b).all(|f| floats.contains(&f));
		arcs.push(AirArc { a, b, float, path, fit, worst: arc.delta[arc.worst - a] });
	}
	let tips = spring_tips(take, &out);
	Some(PhysicsView { out, limit, balance, arcs, tips, take: take.clone() })
}

impl PhysicsView {
	fn view_frame(&self, frame: f64) -> usize {
		let r = cc_view::page::view_ghosts::js_round(frame);
		let r = if r.is_nan() { 0.0 } else { r };
		r.max(0.0).min(self.out.frames.len() as f64 - 1.0) as usize
	}

	/// `comAt(view, frame)`: (frame, p, ground, state, margin).
	pub fn com_at(&self, frame: f64) -> (usize, V, f64, &'static str, Option<f64>) {
		let f = self.view_frame(frame);
		let (p, state, margin) = match &self.balance[f] {
			Frame::On(b) => (b.com, if -b.margin > self.limit { "outside" } else { "inside" }, Some(b.margin)),
			Frame::Air => (body_centre(&self.out.sk, &self.out.frames[f]), "air", None),
			Frame::Supported => (body_centre(&self.out.sk, &self.out.frames[f]), "supported", None),
		};
		(f, p, ground_y(&self.out, f, p), state, margin)
	}

	/// `supportAt(view, frame)`.
	pub fn support_at(&self, frame: f64) -> Vec<V> {
		let f = self.view_frame(frame);
		let b = match &self.balance[f] {
			Frame::On(b) => Some(b.clone()),
			Frame::Air => None,
			Frame::Supported => balance_at(&self.out, f),
		};
		let Some(b) = b else { return Vec::new() };
		convex_hull(&b.feet).into_iter().map(|i| [b.feet[i][0], b.ground[i], b.feet[i][1]]).collect()
	}

	/// physics-trail.js `tipTrails(view, frame)`: each spring object's tip from TRAIL_FRAMES - 1 frames before `frame`
	/// up to it, oldest first.
	pub fn tip_trails(&self, frame: f64) -> Vec<(String, Vec<V>)> {
		let last = self.view_frame(frame);
		self.tips
			.iter()
			.map(|(id, local)| {
				let points = (last.saturating_sub(TRAIL_FRAMES - 1)..=last).filter_map(|f| track_pose(&self.take, id, f)).map(|(pos, r)| r3::add(pos, r3::apply(&r, *local))).collect();
				(id.clone(), points)
			})
			.collect()
	}

	/// The overlay's numbers at `frame` (cc-view physics_overlay.rs `OverlayFrame`) and what `PhysicsOverlay.update`
	/// answers (`overlay.last`, the QA hook) for the parts `settings` asks.
	pub fn frame(&self, frame: f64, settings: cc_view::page::physics_overlay::OverlaySettings) -> (OverlayFrame, Value) {
		let (f, p, ground, state, margin) = self.com_at(frame);
		let support = if settings.support { self.support_at(frame) } else { Vec::new() };
		let trails = if settings.trail { self.tip_trails(frame) } else { Vec::new() };
		let arcs: Vec<(Vec<[f64; 3]>, Vec<[f64; 3]>)> = self.arcs.iter().map(|a| (a.path.clone(), a.fit.clone())).collect();
		let n = Value::Num;
		let v3 = |p: &V| Value::Arr(p.iter().map(|x| n(*x)).collect());
		let com = Value::obj(vec![("frame", n(f as f64)), ("p", v3(&p)), ("ground", n(ground)), ("state", Value::str(state)), ("margin", margin.map_or(Value::Null, n))]);
		let last = Value::obj(vec![
			("frame", n(f as f64)),
			("com", com),
			("support", Value::Arr(support.iter().map(v3).collect())),
			("arcs", Value::Arr(if settings.arc { self.arcs.iter().map(|a| Value::obj(vec![("a", n(a.a as f64)), ("b", n(a.b as f64)), ("float", Value::Bool(a.float)), ("worst", n(a.worst))])).collect() } else { Vec::new() })),
			("trails", Value::Arr(trails.iter().map(|(id, points)| Value::obj(vec![("id", Value::str(id.clone())), ("points", n(points.len() as f64))])).collect())),
		]);
		(OverlayFrame { com_frame: f as f64, com_p: p, com_ground: ground, com_state: state.to_string(), support, arcs, trails: trails.into_iter().map(|(_, points)| points).collect() }, last)
	}
}
