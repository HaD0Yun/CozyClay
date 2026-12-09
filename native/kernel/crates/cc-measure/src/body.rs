//! Body facts: what the installed takes put where, measured from the document's data through cc-body
//! (CONTRACT-HUMAN.md, section 5). Body lane. Each constant names the JavaScript line whose meaning it keeps.
//!
//! The set a body is measured against is every interpreted, not hidden object of the scene as its boxes (a human
//! project's other sculpt shapes by their bounding box, `Set::of`), each object a take's track moves where the track
//! puts it at that frame (`cc_body::object_pose_at`), and hidden on the frames the track hides it. Facts are neutral
//! measurements: none says what to do (rule 6), and nothing told is a hold, a reach or a miss of a target, which are
//! the engine's facts of a compile and are in no document.

use cc_doc::math;
use cc_doc::model::{Document, Form, Uninterpreted};
use cc_doc::probe::Aabb;
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};

use crate::geom::{self, SolidBox, M3, V3};
use crate::set::{object_matrix, Set};
use crate::{Fact, FactKind};

pub use cc_body::{Body, BodyState, PartBox, Pose};

/// A body part this near a box, or in it, meets it: metres times the body's size (src/lowvis/studio/contacts.js:30).
pub const TOUCH_M: f64 = 0.03;
/// A part only near a box is a contact from this many frames in a row (contacts.js:31).
pub const CONTACT_MIN_FRAMES: u32 = 3;
/// A contact whose place moves farther than this from its row's mean place starts a new row: metres, times the
/// body's size when that is larger than 1 (contacts.js:33).
pub const CONTACT_MOVE_M: f64 = 0.1;
/// Frames of a contact apart by at most this many join one row (contacts.js:127, `f - last <= 3`).
pub const CONTACT_JOIN_FRAMES: u32 = 3;
/// Of one body on one object at most this many contacts are told, the longest first; the rest are counted in one
/// more fact (contacts.js:35 ROWS, :194 cut: the base's line tells 6 rows of an object, then how many more).
pub const CONTACT_ROWS: usize = 6;
/// The Hips joint over a seat top at body size 1, metres (contacts.js:34).
pub const SEAT_UP_M: f64 = 0.13;
/// A drawn part deeper than this inside an object is told: metres times the body's size
/// (src/lowvis/pi/inside.mjs:58).
pub const INSIDE_LIMIT_M: f64 = 0.025;
/// A foot point or a joint lower than this under the floor is told, metres (src/lowvis/pi/measure.mjs:89-90).
pub const UNDER_FLOOR_M: f64 = 0.01;
/// The Hips joint travels while it moves faster than this on the floor plane, metres a second (measure.mjs:293).
pub const TRAVEL_MIN_SPEED: f64 = 0.05;
/// At most this many frames of a body's `pose` fact (bin/agent/motion-facts.mjs:8).
pub const POSE_MAX_FRAMES: usize = 8;
/// Under this level share of its forward direction a body faces up or down, not a way round (motion-facts.mjs:9).
pub const FACING_UPRIGHT: f64 = 0.5;
/// A pair past the limit on fewer frames than a tenth of a second is not told, unless it holds the take's first or
/// last frame (inside.mjs:258-259, src/lowvis/pi/prompt.mjs:101 seenFrames at 24 fps).
pub const INSIDE_MIN_FRAMES: u32 = 3;
/// The frame rate of a take (codec.js:12).
pub const FPS: f64 = 24.0;
/// The body actions of a spec and those that travel (measure.mjs:257).
pub const BODY_VERBS: [&str; 10] = ["idle", "walk", "run", "push", "turn", "sit", "stand", "kneel", "lie", "launch"];
pub const MOVING_VERBS: [&str; 3] = ["walk", "run", "push"];
/// The parts a contact is read for (contacts.js:38 PARTS).
pub const CONTACT_PARTS: [&str; 5] = ["left hand", "right hand", "left foot", "right foot", "seat"];

fn r2(v: f64) -> f64 {
	let r = math::round_to(v, 2);
	if r == 0.0 {
		0.0
	} else {
		r
	}
}
fn num(v: f64) -> String {
	cc_doc::json::fmt_number(v)
}
fn list(v: &[f64]) -> String {
	format!("[{}]", v.iter().map(|x| num(*x)).collect::<Vec<_>>().join(", "))
}
fn arr(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|x| Value::num(*x)).collect())
}

// ---- the measured world of one document --------------------------------------------------------------------------

/// One box of an object, with what the measures read of it: centre, unit axes (columns), half sizes.
#[derive(Clone, Debug)]
pub struct ObjBox {
	pub object: usize,
	pub solid: SolidBox,
	pub axes: [V3; 3],
	pub half: V3,
}

impl ObjBox {
	fn of(object: usize, solid: SolidBox) -> ObjBox {
		let cols = [geom::column(&solid.axes, 0), geom::column(&solid.axes, 1), geom::column(&solid.axes, 2)];
		let half = [geom::length(cols[0]), geom::length(cols[1]), geom::length(cols[2])];
		ObjBox { object, axes: [geom::normalize(cols[0]), geom::normalize(cols[1]), geom::normalize(cols[2])], half, solid }
	}
	/// Signed distance of a point from the box, metres: negative inside (contacts.js:53 toBox).
	pub fn distance(&self, p: V3) -> f64 {
		let d = geom::sub(p, self.solid.center);
		let e = [0, 1, 2].map(|k| geom::dot(d, self.axes[k]).abs() - self.half[k]);
		let out = math::hypot3(e[0].max(0.0), e[1].max(0.0), e[2].max(0.0));
		out + e[0].max(e[1]).max(e[2]).min(0.0)
	}
	fn reach(&self) -> f64 {
		math::hypot3(self.half[0], self.half[1], self.half[2])
	}
}

/// An oriented box of a body part: centre, unit axes, half sizes.
#[derive(Clone, Debug)]
pub struct PartSolid {
	pub centre: V3,
	pub axes: [V3; 3],
	pub half: V3,
	pub joint: usize,
	pub name: String,
}

impl PartSolid {
	pub fn of(p: &PartBox) -> PartSolid {
		let ax = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|a| cc_body::q_rotate(p.quat, a));
		PartSolid { centre: p.centre, axes: ax, half: p.half, joint: p.joint, name: p.name.clone() }
	}
	fn reach(&self) -> f64 {
		math::hypot3(self.half[0], self.half[1], self.half[2])
	}
	/// As a cc-measure solid box (the round 1 shot code reads those).
	pub fn solid(&self) -> Option<SolidBox> {
		let c = |k: usize| geom::scale(self.axes[k], self.half[k]);
		let (a, b, d) = (c(0), c(1), c(2));
		SolidBox::new(self.centre, [[a[0], b[0], d[0]], [a[1], b[1], d[1]], [a[2], b[2], d[2]]])
	}
}

/// Depth of two oriented boxes by separating axes (inside.mjs:64 boxBox): the least overlap, <= 0 when apart.
pub fn box_depth(ac: V3, aax: &[V3; 3], ah: V3, bc: V3, bax: &[V3; 3], bh: V3) -> f64 {
	let t = geom::sub(bc, ac);
	let mut axes: Vec<V3> = aax.iter().chain(bax.iter()).copied().collect();
	for u in aax {
		for v in bax {
			let n = geom::cross(*u, *v);
			let l = geom::length(n);
			if l > 1e-9 {
				axes.push(geom::scale(n, 1.0 / l));
			}
		}
	}
	let mut depth = f64::INFINITY;
	for l in axes {
		let ra = ah[0] * geom::dot(aax[0], l).abs() + ah[1] * geom::dot(aax[1], l).abs() + ah[2] * geom::dot(aax[2], l).abs();
		let rb = bh[0] * geom::dot(bax[0], l).abs() + bh[1] * geom::dot(bax[1], l).abs() + bh[2] * geom::dot(bax[2], l).abs();
		let o = ra + rb - geom::dot(t, l).abs();
		if o <= 0.0 {
			return o;
		}
		depth = depth.min(o);
	}
	depth
}

/// The document's bodies, look and set, read once, with the frame each object stands at.
pub struct World<'a> {
	pub doc: &'a Document,
	pub set: Set,
	pub bodies: Vec<Body>,
	pub look: &'static cc_body::Look,
	/// Per set object: the body whose take moves or hides it (cc_body::object_pose_at), if any.
	tracked: Vec<bool>,
	/// The boxes of the objects no take moves, read once.
	still: Vec<ObjBox>,
	/// (record id, script name) of what the kernel block binds.
	names: Vec<(String, String)>,
}

impl<'a> World<'a> {
	pub fn of(doc: &'a Document) -> KernelResult<World<'a>> {
		let set = Set::of(doc);
		// a box project's rig rows are carried, not read (CONTRACT.md 2): no body there moves anything
		let bodies = if doc.form() == Form::Human { cc_body::bodies(doc)? } else { Vec::new() };
		let look = cc_body::look_of(doc)?;
		let tracked: Vec<bool> = set.objects.iter().map(|o| bodies.iter().any(|b| matches!(&b.state, BodyState::Posed(t) if t.objects.iter().any(|tr| tr.object_id == o.id)))).collect();
		let still = set.boxes.iter().filter(|b| !tracked[b.object]).map(|b| ObjBox::of(b.object, b.solid.clone())).collect();
		let names = doc.kernel_block().names.into_iter().map(|n| (n.id, n.name)).collect();
		Ok(World { doc, set, bodies, look, tracked, still, names })
	}

	/// The object boxes at `frame`: the still ones, and each tracked object where its take puts it (none on a frame
	/// its take hides it).
	pub fn boxes_at(&self, frame: u32) -> Vec<ObjBox> {
		let mut out = self.still.clone();
		for (i, o) in self.set.objects.iter().enumerate() {
			if !self.tracked[i] {
				continue;
			}
			let (origin, m) = match self.object_frame(i, frame) {
				Some(f) => f,
				None => continue,
			};
			for b in self.set.boxes.iter().filter(|b| b.object == i) {
				// the part's place in the object's frame, from the record's own matrix, then the take's turn and place
				let own = object_matrix(o);
				let inv = match geom::inverse(&own) {
					Some(v) => v,
					None => continue,
				};
				let local_c = geom::mul_v(&inv, geom::sub(b.solid.center, [o.x, o.y, o.z]));
				let local_axes = geom::mul_m(&inv, &b.solid.axes);
				if let Some(solid) = SolidBox::new(geom::add(origin, geom::mul_v(&m, local_c)), geom::mul_m(&m, &local_axes)) {
					out.push(ObjBox::of(i, solid));
				}
			}
		}
		out
	}

	/// The set at `frame`: as `Set::of` gives it, each object a take moves where the take puts it, and left out on a
	/// frame its take hides it.
	pub fn set_at(&self, frame: u32) -> Set {
		if !self.tracked.iter().any(|t| *t) {
			return self.set.clone();
		}
		let moved = self.boxes_at(frame);
		let mut out = Set { objects: self.set.objects.clone(), boxes: Vec::new(), names: self.set.names.clone(), bounded: self.set.bounded.clone() };
		let mut k = vec![0usize; self.set.objects.len()];
		for b in &self.set.boxes {
			if !self.tracked[b.object] {
				out.boxes.push(b.clone());
				continue;
			}
			// the tracked object's boxes come in the set's order after the still ones (boxes_at)
			let mine: Vec<&ObjBox> = moved.iter().filter(|m| m.object == b.object).collect();
			if let Some(m) = mine.get(k[b.object]) {
				let mut placed = b.clone();
				placed.solid = m.solid.clone();
				out.boxes.push(placed);
			}
			k[b.object] += 1;
		}
		out
	}

	/// The rig figures a human project shows at `frame`, in cast order: each as the boxes of its drawn parts (a
	/// figure with no take as the one box it is told as). Figures the kernel does not read are left out (they are in
	/// `notMeasured`).
	pub fn figures_at(&self, frame: u32) -> Vec<(String, Vec<SolidBox>)> {
		self.bodies
			.iter()
			.filter_map(|b| {
				let boxes = cc_body::boxes_at(self.doc, b, frame).ok()?;
				Some((b.id.clone(), boxes.iter().filter_map(|p| PartSolid::of(p).solid()).collect()))
			})
			.collect()
	}

	/// The frame of object `i` at `frame`: its origin (the middle of its underside) and its turn and scale as one
	/// matrix; none on a frame a take hides it.
	pub fn object_frame(&self, i: usize, frame: u32) -> Option<(V3, M3)> {
		let o = &self.set.objects[i];
		if !self.tracked[i] {
			return Some(([o.x, o.y, o.z], object_matrix(o)));
		}
		let pose = cc_body::object_pose_at(&self.bodies, &o.id, frame).ok().flatten()?;
		if !pose.shown {
			return None;
		}
		match (pose.pivot, pose.quat) {
			(Some(p), Some(q)) => {
				let r = quat_matrix(q);
				Some((p, geom::mul_m(&r, &[[o.scale_x, 0.0, 0.0], [0.0, o.scale_y, 0.0], [0.0, 0.0, o.scale_z]])))
			}
			_ => Some(([o.x, o.y, o.z], object_matrix(o))),
		}
	}

	/// The turn of object `i` alone at `frame` (no scale): the frame a contact's place is written in.
	fn object_turn(&self, i: usize, frame: u32) -> Option<(V3, M3)> {
		let o = &self.set.objects[i];
		if self.tracked[i] {
			let pose = cc_body::object_pose_at(&self.bodies, &o.id, frame).ok().flatten()?;
			if let (Some(p), Some(q)) = (pose.pivot, pose.quat) {
				return Some((p, quat_matrix(q)));
			}
		}
		Some(([o.x, o.y, o.z], geom::euler_xyz_deg(o.rot_x, o.rot, o.rot_z)))
	}

	/// An object's label as the facts write it, `(its bounding box)` after one read by its bounding box.
	pub fn label(&self, i: usize) -> String {
		self.set.label(Some(&self.set.objects[i].id))
	}

	/// Another body as a fact writes it: by its script name when the kernel block binds one, else its id.
	pub fn body_label(&self, i: usize) -> String {
		let id = &self.bodies[i].id;
		self.names.iter().find(|(bound, _)| bound == id).map(|(_, name)| name.clone()).unwrap_or_else(|| id.clone())
	}
}

/// The rotation matrix of a unit quaternion [x, y, z, w].
pub fn quat_matrix(q: [f64; 4]) -> M3 {
	let x = cc_body::q_rotate(q, [1.0, 0.0, 0.0]);
	let y = cc_body::q_rotate(q, [0.0, 1.0, 0.0]);
	let z = cc_body::q_rotate(q, [0.0, 0.0, 1.0]);
	[[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]]
}

// ---- the facts -------------------------------------------------------------------------------------------------

/// The frames of the actions of one spec entry, by frame (motion-facts.mjs:13 framesOf).
fn action_frames(actions: Option<&Value>, last: u32) -> Vec<u32> {
	let mut out: Vec<u32> = Vec::new();
	for a in actions.and_then(Value::as_arr).unwrap_or(&[]) {
		let Some(item) = a.as_arr() else { continue };
		let (Some(f), Some(_)) = (item.first().and_then(Value::as_finite), item.get(1).and_then(Value::as_str)) else { continue };
		let f = math::round(f).max(0.0).min(last as f64) as u32;
		if !out.contains(&f) {
			out.push(f);
		}
	}
	out.sort_unstable();
	out
}

/// At most n of the frames, the first and the last kept (motion-facts.mjs:31 thin).
fn thin(frames: Vec<u32>, n: usize) -> Vec<u32> {
	if frames.len() <= n {
		return frames;
	}
	(0..n).map(|k| frames[math::round(k as f64 * (frames.len() - 1) as f64 / (n - 1) as f64) as usize]).collect()
}

/// The kept spec's actions of the body (`spec.lowvis.spec[<as>]`), with repeats written out
/// (src/lowvis/engine-simple/spec-layers.js:244 expandRepeats): [(frame, verb)] in the written order.
fn kept_actions(take: &cc_body::Take, frames: u32) -> Option<Vec<(f64, String)>> {
	let kept = take.kept.as_ref()?;
	let list = kept.spec.get(&kept.writer_id)?.as_arr()?;
	let mut plain: Vec<(f64, String)> = Vec::new();
	let mut repeats: Vec<(f64, f64, f64)> = Vec::new();
	for a in list {
		let Some(item) = a.as_arr() else { continue };
		let (Some(f), Some(verb)) = (item.first().and_then(Value::as_finite), item.get(1).and_then(Value::as_str)) else { continue };
		if verb == "repeat" {
			let o = item.get(2);
			let len = o.and_then(|o| o.get("len")).and_then(Value::as_finite).unwrap_or(0.0);
			let times = o.and_then(|o| o.get("times")).and_then(Value::as_finite).unwrap_or(0.0);
			repeats.push((f, len, times));
		} else {
			plain.push((f, verb.to_string()));
		}
	}
	let mut out = plain.clone();
	for (f, len, times) in repeats {
		if len < 1.0 || times < 1.0 {
			continue;
		}
		let span: Vec<&(f64, String)> = plain.iter().filter(|(a, _)| *a >= f && *a < f + len).collect();
		for k in 1..(times as u32) {
			for (a, verb) in &span {
				if a + k as f64 * len < frames as f64 {
					out.push((a + k as f64 * len, verb.clone()));
				}
			}
		}
	}
	Some(out)
}

fn facing_of(q: [f64; 4]) -> Value {
	let ahead = cc_body::q_rotate(q, [0.0, 0.0, 1.0]);
	if math::hypot(ahead[0], ahead[2]) < FACING_UPRIGHT {
		return Value::str(if ahead[1] > 0.0 { "up" } else { "down" });
	}
	Value::num(math::modulo(math::round(math::atan2(ahead[0], ahead[2]) * 180.0 / math::PI) + 360.0, 360.0))
}

fn facing_text(v: &Value) -> String {
	v.as_str().map(str::to_string).unwrap_or_else(|| num(v.as_f64().unwrap_or(0.0)))
}

struct Track {
	poses: Vec<Pose>,
	parts: Vec<Vec<PartSolid>>,
}

fn track_of(world: &World, body: &Body, frames: u32) -> KernelResult<Track> {
	let mut poses = Vec::with_capacity(frames as usize);
	let mut parts = Vec::with_capacity(frames as usize);
	for f in 0..frames {
		let pose = cc_body::pose_at(world.doc, body, f)?;
		parts.push(cc_body::parts_at(world.look, body, &pose)?.iter().map(PartSolid::of).collect());
		poses.push(pose);
	}
	Ok(Track { poses, parts })
}

fn pose_fact(body: &Body, take: &cc_body::Take, track: &Track) -> Fact {
	let last = take.frames.saturating_sub(1);
	let mut frames = match take.kept.as_ref().and_then(|k| k.spec.get(&k.writer_id)) {
		Some(actions) => {
			let mut f = vec![0];
			f.extend(action_frames(Some(actions), last));
			f.push(last);
			f
		}
		None => {
			let mut f: Vec<u32> = (0..POSE_MAX_FRAMES).map(|k| math::round(k as f64 * last as f64 / (POSE_MAX_FRAMES - 1) as f64) as u32).collect();
			f.push(0);
			f.push(last);
			f
		}
	};
	frames.sort_unstable();
	frames.dedup();
	let frames = thin(frames, POSE_MAX_FRAMES);
	let mut at = Vec::new();
	let mut texts = Vec::new();
	for f in &frames {
		let pose = &track.poses[*f as usize];
		let hips = [r2(pose.joints[0][0]), r2(pose.joints[0][1]), r2(pose.joints[0][2])];
		let facing = facing_of(pose.quats[0]);
		let text = format!("hips {} facing {}", list(&hips), facing_text(&facing));
		texts.push(format!("f{f} {text}"));
		at.push(Value::obj(vec![("frame", Value::num(*f as f64)), ("hips", arr(&hips)), ("facing", facing)]));
	}
	Fact { kind: FactKind::Pose, subject: body.id.clone(), frames: (0, last), text: texts.join("; "), data: Value::obj(vec![("at", Value::Arr(at))]) }
}

fn travel_facts(body: &Body, take: &cc_body::Take, track: &Track) -> Vec<Fact> {
	let frames = take.frames;
	let last = frames.saturating_sub(1);
	let mut runs: Vec<(u32, u32, Vec<String>)> = Vec::new();
	match kept_actions(take, frames) {
		Some(actions) => {
			let mut body_acts: Vec<(f64, String)> = actions.into_iter().filter(|(_, v)| BODY_VERBS.contains(&v.as_str())).collect();
			body_acts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
			let mut i = 0;
			while i < body_acts.len() {
				if !MOVING_VERBS.contains(&body_acts[i].1.as_str()) {
					i += 1;
					continue;
				}
				let a = body_acts[i].0;
				let mut verbs: Vec<String> = Vec::new();
				while i + 1 < body_acts.len() && MOVING_VERBS.contains(&body_acts[i + 1].1.as_str()) {
					if !verbs.contains(&body_acts[i].1) {
						verbs.push(body_acts[i].1.clone());
					}
					i += 1;
				}
				if !verbs.contains(&body_acts[i].1) {
					verbs.push(body_acts[i].1.clone());
				}
				let b = body_acts.get(i + 1).map(|n| n.0).unwrap_or(last as f64).min(last as f64);
				runs.push((a.max(0.0) as u32, b.max(0.0) as u32, verbs));
				i += 1;
			}
		}
		None => runs.push((0, last, Vec::new())),
	}
	let mut out = Vec::new();
	let told_alone = take.kept.is_none();
	for (a, b, verbs) in runs {
		let (mut distance, mut moving) = (0.0, 0u32);
		for f in (a + 1)..=b {
			let (p, q) = (track.poses[f as usize].joints[0], track.poses[f as usize - 1].joints[0]);
			let d = math::hypot(p[0] - q[0], p[2] - q[2]);
			if d * FPS > TRAVEL_MIN_SPEED {
				distance += d;
				moving += 1;
			}
		}
		let seconds = moving as f64 / FPS;
		let speed = if seconds > 0.0 { distance / seconds } else { 0.0 };
		if told_alone && moving == 0 {
			continue;
		}
		let head = if verbs.is_empty() { "moves".to_string() } else { format!("{}:", verbs.join("+")) };
		let text = format!("{head} {} m in {} s ({} m/s)", num(r2(distance)), num(math::round_to(seconds, 1)), num(r2(speed)));
		let mut data = vec![("distanceM", Value::num(r2(distance))), ("seconds", Value::num(r2(seconds))), ("speedMps", Value::num(r2(speed)))];
		if !verbs.is_empty() {
			data.push(("verbs", Value::Arr(verbs.iter().map(|v| Value::str(v.clone())).collect())));
		}
		out.push(Fact { kind: FactKind::Travel, subject: body.id.clone(), frames: (a, b), text, data: Value::obj(data) });
	}
	out
}

fn floor_facts(body: &Body, track: &Track) -> KernelResult<Vec<Fact>> {
	let t = cc_body::tables()?;
	let feet = [("left foot", t.joint("LeftFoot").unwrap_or(13)), ("right foot", t.joint("RightFoot").unwrap_or(16))];
	let mut out = Vec::new();
	let mut run: Option<(u32, u32, f64, String, u32)> = None; // first, last, lowest, part, at
	let frames = track.poses.len() as u32;
	for f in 0..=frames {
		let low = if f < frames {
			let pose = &track.poses[f as usize];
			let mut best = (f64::INFINITY, String::new());
			for (name, j) in feet {
				for o in [t.toe, t.sole] {
					let y = pose.joints[j][1] + cc_body::q_rotate(pose.quats[j], o)[1] * body.size;
					if y < best.0 {
						best = (y, name.to_string());
					}
				}
			}
			for (j, p) in pose.joints.iter().enumerate() {
				if p[1] < best.0 {
					best = (p[1], t.joints[j].name.clone());
				}
			}
			Some(best)
		} else {
			None
		};
		match (low, run.as_mut()) {
			(Some((y, part)), Some(r)) if y < -UNDER_FLOOR_M => {
				r.1 = f;
				if y < r.2 {
					r.2 = y;
					r.3 = part;
					r.4 = f;
				}
			}
			(Some((y, part)), None) if y < -UNDER_FLOOR_M => run = Some((f, f, y, part, f)),
			_ => {
				if let Some((a, b, y, part, at)) = run.take() {
					out.push(Fact {
						kind: FactKind::Floor,
						subject: body.id.clone(),
						frames: (a, b),
						text: format!("{part} {} m under the floor at f{at}", num(r2(-y))),
						data: Value::obj(vec![("lowestM", Value::num(r2(y))), ("part", Value::str(part)), ("atFrame", Value::num(at as f64))]),
					});
				}
			}
		}
	}
	Ok(out)
}

/// One case of a body part inside something over the take: (deepest depth, its frame, its part, frames past the
/// limit, first, last).
#[derive(Clone, Debug)]
struct Case {
	depth: f64,
	at: u32,
	part: String,
	count: u32,
	first: u32,
	last: u32,
}

fn note(cases: &mut Vec<(String, Case)>, key: &str, f: u32, depth: f64, part: &str) {
	match cases.iter_mut().find(|(k, _)| k == key) {
		Some((_, c)) => {
			if c.last != f {
				c.count += 1;
			}
			c.last = f;
			if depth > c.depth {
				c.depth = depth;
				c.at = f;
				c.part = part.to_string();
			}
		}
		None => cases.push((key.to_string(), Case { depth, at: f, part: part.to_string(), count: 1, first: f, last: f })),
	}
}

/// A look's solid with what the depth measure reads of it, once (inside.mjs:36 prepared): the extent of its corners
/// along each face normal, its edges' directions with the normals of their two faces, the middle of its corners and
/// the ball about it inside the solid, and how far its farthest corner is from the centre of its box.
pub struct Prepared {
	pub joint: usize,
	pub centre: V3,
	pub half: V3,
	pub corners: Vec<V3>,
	pub planes: Vec<(V3, f64, f64)>,
	pub edges: Vec<(V3, V3, V3)>,
	pub g: V3,
	pub ri: f64,
	pub reach: f64,
}

fn unit(v: V3) -> Option<V3> {
	let l = math::hypot3(v[0], v[1], v[2]);
	if l > 1e-9 {
		Some([v[0] / l, v[1] / l, v[2] / l])
	} else {
		None
	}
}

/// The prepared solids of a look.
pub fn prepared(look: &cc_body::Look) -> Vec<Prepared> {
	look.solids
		.iter()
		.map(|o| {
			let planes: Vec<(V3, f64, f64)> = o.normals.iter().map(|n| {
				let d: Vec<f64> = o.corners.iter().map(|p| geom::dot(*p, *n)).collect();
				(*n, d.iter().copied().fold(f64::INFINITY, f64::min), d.iter().copied().fold(f64::NEG_INFINITY, f64::max))
			}).collect();
			let count = o.corners.len() as f64;
			let g = [0, 1, 2].map(|k| o.corners.iter().map(|p| p[k]).sum::<f64>() / count);
			let ri = planes.iter().map(|(n, _, hi)| hi - geom::dot(*n, g)).fold(f64::INFINITY, f64::min).max(0.0);
			let edges = o.edges.iter().filter_map(|(i, j, n1, n2)| {
				let d = unit(geom::sub(o.corners[*j], o.corners[*i]))?;
				if geom::dot(*n1, *n2) < 1.0 - 1e-9 { Some((d, *n1, *n2)) } else { None }
			}).collect();
			let reach = o.corners.iter().map(|p| geom::length(geom::sub(*p, o.centre))).fold(0.0, f64::max);
			Prepared { joint: o.joint, centre: o.centre, half: o.half, corners: o.corners.clone(), planes, edges, g, ri, reach }
		})
		.collect()
}

/// A box in a joint's frame: centre, unit axes, half sizes.
pub struct Local {
	pub centre: V3,
	pub axes: [V3; 3],
	pub half: V3,
}

/// Depth of a ball in a box: its radius less its centre's signed distance to the box (inside.mjs:78 ballBox).
pub fn ball_depth(c: V3, r: f64, b: &Local) -> f64 {
	let d = geom::sub(c, b.centre);
	let l = [0, 1, 2].map(|k| geom::dot(d, b.axes[k]).abs() - b.half[k]);
	r - (math::hypot3(l[0].max(0.0), l[1].max(0.0), l[2].max(0.0)) + l[0].max(l[1]).max(l[2]).min(0.0))
}

/// Depth of a drawn solid (at size s) in a box given in the solid's joint frame (inside.mjs:97 partDepth): the least
/// overlap over the separating axes of the two (the solid's face normals, the box's axes, and the crosses of an
/// edge of the solid with an axis of the box where the edge's two faces lie on either side of that axis), worked
/// out whole.
pub fn part_depth(o: &Prepared, s: f64, b: &Local) -> f64 {
	let mut best = f64::INFINITY;
	let radius = |u: V3| b.half[0] * geom::dot(b.axes[0], u).abs() + b.half[1] * geom::dot(b.axes[1], u).abs() + b.half[2] * geom::dot(b.axes[2], u).abs();
	let over = |best: &mut f64, u: V3, lo: f64, hi: f64| {
		let (m, r) = (geom::dot(b.centre, u), radius(u));
		*best = best.min(hi - (m - r)).min(m + r - lo);
	};
	let scan = |best: &mut f64, u: V3| {
		let (m, r, g, ri) = (geom::dot(b.centre, u), radius(u), geom::dot(o.g, u) * s, o.ri * s);
		if (g + ri - m + r).min(m + r - g + ri) >= *best {
			return;
		}
		let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
		for p in &o.corners {
			let d = geom::dot(*p, u);
			lo = lo.min(d);
			hi = hi.max(d);
		}
		over(best, u, lo * s, hi * s);
	};
	for (n, lo, hi) in &o.planes {
		over(&mut best, *n, lo * s, hi * s);
	}
	for a in &b.axes {
		scan(&mut best, *a);
	}
	for a in &b.axes {
		for (d, n1, n2) in &o.edges {
			if geom::dot(*n1, *a) * geom::dot(*n2, *a) >= 0.0 {
				continue;
			}
			if let Some(u) = unit(geom::cross(*d, *a)) {
				scan(&mut best, u);
			}
		}
	}
	best
}

fn inside_facts(world: &World, index: usize, tracks: &[Option<Track>], frames: u32) -> Vec<Fact> {
	let body = &world.bodies[index];
	let Some(track) = &tracks[index] else { return Vec::new() };
	let limit = INSIDE_LIMIT_M * body.size;
	let s = body.size;
	let solids = prepared(world.look);
	let joint_names: Vec<String> = cc_body::tables().map(|t| t.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default();
	let mut cases: Vec<(String, Case)> = Vec::new();
	for f in 0..frames {
		let parts = &track.parts[f as usize];
		let hips = track.poses[f as usize].joints[0];
		let all = parts.iter().map(|p| geom::length(geom::sub(p.centre, hips)) + p.reach()).fold(0.0, f64::max);
		for b in world.boxes_at(f) {
			if geom::length(geom::sub(b.solid.center, hips)) > all + b.reach() {
				continue;
			}
			// each solid the look draws, as inside.mjs:214-240 measures it: its box first, then the solid itself
			let pose = &track.poses[f as usize];
			let mut best: Option<(f64, usize)> = None;
			for (k, o) in solids.iter().enumerate() {
				let (joint, turn) = (pose.joints[o.joint], pose.quats[o.joint]);
				let centre = geom::add(joint, cc_body::q_rotate(turn, geom::scale(o.centre, s)));
				if geom::length(geom::sub(centre, b.solid.center)) > o.reach * s + b.reach() {
					continue;
				}
				let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|a| cc_body::q_rotate(turn, a));
				let up = box_depth(centre, &axes, geom::scale(o.half, s), b.solid.center, &b.axes, b.half);
				if up <= limit {
					continue;
				}
				// the object's box in the joint's frame
				let back = cc_body::q_conj(turn);
				let own = Local { centre: cc_body::q_rotate(back, geom::sub(b.solid.center, joint)), axes: b.axes.map(|a| cc_body::q_rotate(back, a)), half: b.half };
				let d = ball_depth(geom::scale(o.g, s), o.ri * s, &own).max(part_depth(o, s, &own));
				if d > limit && best.is_none_or(|(x, _)| d > x) {
					best = Some((d, k));
				}
			}
			if let Some((d, k)) = best {
				note(&mut cases, &format!("o{}", b.object), f, d, &joint_names[solids[k].joint]);
			}
		}
		// another body: a part of this one inside a part of the other (each pair once, told for the earlier body)
		for (other, t) in tracks.iter().enumerate().skip(index + 1) {
			let Some(t) = t else { continue };
			let theirs = &t.parts[(f as usize).min(t.parts.len() - 1)];
			let mut best: Option<(f64, &str)> = None;
			for p in parts {
				for q in theirs {
					if geom::length(geom::sub(p.centre, q.centre)) > p.reach() + q.reach() {
						continue;
					}
					let d = box_depth(p.centre, &p.axes, p.half, q.centre, &q.axes, q.half);
					if d > limit && best.is_none_or(|(x, _)| d > x) {
						best = Some((d, &p.name));
					}
				}
			}
			if let Some((d, part)) = best {
				note(&mut cases, &format!("b{other}"), f, d, part);
			}
		}
	}
	let last = frames.saturating_sub(1);
	let mut out: Vec<Fact> = Vec::new();
	for (key, c) in cases {
		if !(c.count >= INSIDE_MIN_FRAMES || c.first == 0 || c.last == last) {
			continue;
		}
		let (id, label) = if let Some(o) = key.strip_prefix('o') {
			let i: usize = o.parse().unwrap_or(0);
			(world.set.objects[i].id.clone(), world.label(i))
		} else {
			// another body is read by the boxes round its drawn parts, and so is this one against it: said in the text
			let i: usize = key[1..].parse().unwrap_or(0);
			(world.bodies[i].id.clone(), format!("{} (the boxes round both bodies' drawn parts)", world.body_label(i)))
		};
		out.push(Fact {
			kind: FactKind::Inside,
			subject: body.id.clone(),
			frames: (c.first, c.last),
			// the limit to the millimetre: 0.025 m times the body's size is not a whole centimetre
			text: format!("{} {} m inside {label} at f{}, deeper than {} m on {} frame{}", c.part, num(r2(c.depth)), c.at, num(math::round_to(limit, 3)), c.count, if c.count == 1 { "" } else { "s" }),
			data: Value::obj(vec![("objectId", Value::str(id)), ("part", Value::str(c.part)), ("depthM", Value::num(r2(c.depth))), ("atFrame", Value::num(c.at as f64)), ("frameCount", Value::num(c.count as f64))]),
		});
	}
	out.sort_by_key(|f| (f.frames.0, f.frames.1));
	out
}

/// A body's contact points on a frame (contacts.js:59 bodyOf): a hand's five points from the wrist to the finger
/// tip, a foot's sole (heel, middle, toe), the seat (the Hips joint less the seat height).
fn contact_points(body: &Body, pose: &Pose, part: usize) -> KernelResult<Vec<V3>> {
	let t = cc_body::tables()?;
	let s = body.size;
	let from = |name: &str, rest: V3| -> KernelResult<V3> {
		let j = t.joint(name).ok_or_else(|| KernelError::new(ErrorCode::InvalidDocument, name.to_string()))?;
		Ok(geom::add(pose.joints[j], cc_body::q_rotate(pose.quats[j], geom::scale(geom::sub(rest, t.joints[j].rest), s))))
	};
	let side = if part % 2 == 0 { "Left" } else { "Right" };
	Ok(match part {
		0 | 1 => {
			let name = format!("{side}Hand");
			let j = t.joint(&name).unwrap_or(0);
			let w = pose.joints[j];
			let tip = from(&name, t.tip(&name).unwrap_or(t.joints[j].rest))?;
			(0..5).map(|i| geom::add(w, geom::scale(geom::sub(tip, w), i as f64 / 4.0))).collect()
		}
		2 | 3 => {
			let name = format!("{side}Foot");
			let j = t.joint(&name).unwrap_or(0);
			let a = t.joints[j].rest;
			let heel = from(&name, [a[0], 0.0, a[2]])?;
			let toe = from(&name, t.tip(&name).unwrap_or(a))?;
			vec![heel, geom::scale(geom::add(heel, toe), 0.5), toe]
		}
		_ => vec![geom::sub(pose.joints[0], [0.0, SEAT_UP_M * s, 0.0])],
	})
}

fn contact_facts(world: &World, body: &Body, track: &Track, frames: u32) -> KernelResult<Vec<Fact>> {
	// hits: (object, part) -> [(frame, place in the object's frame)]
	let mut hits: Vec<((usize, usize), Vec<(u32, V3)>)> = Vec::new();
	let touch = TOUCH_M * body.size;
	for f in 0..frames {
		let pose = &track.poses[f as usize];
		let boxes = world.boxes_at(f);
		let points: Vec<Vec<V3>> = (0..5).map(|k| contact_points(body, pose, k)).collect::<KernelResult<_>>()?;
		let hips = pose.joints[0];
		let mut met: Vec<(usize, usize)> = Vec::new();
		for b in &boxes {
			for (k, pts) in points.iter().enumerate() {
				if met.contains(&(b.object, k)) {
					continue;
				}
				if k == 4 {
					// the seat: the Hips over the box's footprint (its own axes across), the seat point on or in it
					let d = geom::sub(hips, b.solid.center);
					if geom::dot(d, b.axes[0]).abs() > b.half[0] || geom::dot(d, b.axes[2]).abs() > b.half[2] {
						continue;
					}
				}
				if pts.iter().map(|p| b.distance(*p)).fold(f64::INFINITY, f64::min) <= touch {
					met.push((b.object, k));
				}
			}
		}
		for (object, k) in met {
			let Some((origin, turn)) = world.object_turn(object, f) else { continue };
			let pts = &points[k];
			let place = pts[pts.len() >> 1];
			// the place in the object's frame: its turn undone about the middle of its underside
			let d = geom::sub(place, origin);
			let local = [geom::dot(geom::column(&turn, 0), d), geom::dot(geom::column(&turn, 1), d), geom::dot(geom::column(&turn, 2), d)];
			match hits.iter_mut().find(|(key, _)| *key == (object, k)) {
				Some((_, list)) => list.push((f, local)),
				None => hits.push(((object, k), vec![(f, local)])),
			}
		}
	}
	// per object: (frames it holds, the fact)
	let mut found: Vec<(usize, u32, Fact)> = Vec::new();
	let reach = CONTACT_MOVE_M * body.size.max(1.0);
	for ((object, k), seen) in hits {
		let mut runs: Vec<(Vec<u32>, Vec<V3>, V3)> = Vec::new();
		for (f, l) in seen {
			let joined = match runs.last_mut() {
				Some((fs, places, sum)) => {
					let n = fs.len() as f64;
					let mean = geom::scale(*sum, 1.0 / n);
					if f - fs[fs.len() - 1] <= CONTACT_JOIN_FRAMES && math::hypot3(l[0] - mean[0], l[1] - mean[1], l[2] - mean[2]) <= reach {
						fs.push(f);
						places.push(l);
						*sum = geom::add(*sum, l);
						true
					} else {
						false
					}
				}
				None => false,
			};
			if !joined {
				runs.push((vec![f], vec![l], l));
			}
		}
		for (fs, places, _) in runs {
			if (fs.len() as u32) < CONTACT_MIN_FRAMES {
				continue;
			}
			let median = |c: usize| {
				let mut v: Vec<f64> = places.iter().map(|p| p[c]).collect();
				v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
				r2(v[(v.len() - 1) >> 1])
			};
			let at = [median(0), median(1), median(2)];
			let part = CONTACT_PARTS[k];
			// "meets": on the box, within the touch distance of it, or in it (contacts.js: a part meets a prop's box);
			// the place is in the object's own frame, said so (every other place of a fact is in the world)
			found.push((object, fs.len() as u32, Fact {
				kind: FactKind::Contact,
				subject: body.id.clone(),
				frames: (fs[0], fs[fs.len() - 1]),
				text: format!("{part} meets {} at {} of its own frame", world.label(object), list(&at)),
				data: Value::obj(vec![("objectId", Value::str(world.set.objects[object].id.clone())), ("part", Value::str(part)), ("at", arr(&at)), ("frameCount", Value::num(fs.len() as f64))]),
			}));
		}
	}
	// of one object the longest CONTACT_ROWS, then one fact that counts the rest (none is left unsaid)
	let mut objects: Vec<usize> = found.iter().map(|(o, _, _)| *o).collect();
	objects.sort_unstable();
	objects.dedup();
	let mut out = Vec::new();
	for object in objects {
		let mut mine: Vec<(u32, Fact)> = found.iter().filter(|(o, _, _)| *o == object).map(|(_, n, f)| (*n, f.clone())).collect();
		mine.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.frames.cmp(&b.1.frames)));
		let rest = if mine.len() > CONTACT_ROWS { mine.split_off(CONTACT_ROWS) } else { Vec::new() };
		out.extend(mine.into_iter().map(|(_, f)| f));
		if !rest.is_empty() {
			let (first, last) = (rest.iter().map(|(_, f)| f.frames.0).min().unwrap_or(0), rest.iter().map(|(_, f)| f.frames.1).max().unwrap_or(0));
			let longest = rest.iter().map(|(n, _)| *n).max().unwrap_or(0);
			out.push(Fact {
				kind: FactKind::Contact,
				subject: body.id.clone(),
				frames: (first, last),
				text: format!("meets {} at {} more place{}, each for {} frame{} or fewer", world.label(object), rest.len(), if rest.len() == 1 { "" } else { "s" }, longest, if longest == 1 { "" } else { "s" }),
				data: Value::obj(vec![("objectId", Value::str(world.set.objects[object].id.clone())), ("more", Value::num(rest.len() as f64)), ("longestFrames", Value::num(longest as f64))]),
			});
		}
	}
	out.sort_by_key(|f| (f.frames.0, f.frames.1));
	Ok(out)
}

/// Every body fact of the active scene: per rig figure in cast order `pose`, `travel`, `floor`, `inside`,
/// `contact`, each earliest first; a figure the kernel does not read gives none (it is in `notMeasured`). A box
/// project holds no rig figure the kernel reads (CONTRACT.md 2): none.
pub fn body_facts(doc: &Document) -> KernelResult<Vec<Fact>> {
	if doc.form() != Form::Human {
		return Ok(Vec::new());
	}
	let world = World::of(doc)?;
	let mut tracks: Vec<Option<Track>> = Vec::new();
	for body in &world.bodies {
		tracks.push(match &body.state {
			BodyState::Posed(take) => Some(track_of(&world, body, take.frames)?),
			_ => None,
		});
	}
	let mut out = Vec::new();
	for (i, body) in world.bodies.iter().enumerate() {
		let (BodyState::Posed(take), Some(track)) = (&body.state, &tracks[i]) else { continue };
		out.push(pose_fact(body, take, track));
		out.extend(travel_facts(body, take, track));
		out.extend(floor_facts(body, track)?);
		out.extend(inside_facts(&world, i, &tracks, take.frames));
		out.extend(contact_facts(&world, body, track, take.frames)?);
	}
	Ok(out)
}

/// The world box a rig figure fills at `frame` (cc_body::bounds_at): what a shot is framed from and what the
/// shot facts read as its corners.
pub fn body_bounds(doc: &Document, character_id: &str, frame: f64) -> KernelResult<Aabb> {
	let bodies = cc_body::bodies(doc)?;
	let body = bodies.iter().find(|b| b.id == character_id).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no rig figure {character_id}")))?;
	cc_body::bounds_at(doc, body, frame.max(0.0) as u32)
}

/// What the kernel carries and does not measure, as `Document::uninterpreted` lists it, with a human project's rig
/// figures and sculpt shapes answered by what this round reads (CONTRACT-HUMAN.md 2.3, 2.4, 2.5): a posed figure
/// and a shape read by its bounding box are measured (the shape is listed once, saying so), a figure with no take
/// is said to be a box, any other row says why it is not read. A box project's list is round 1's.
pub fn not_measured(doc: &Document) -> Vec<Uninterpreted> {
	// what the pictures draw of each row, said as they draw it now (crate::drawn)
	crate::drawn::told(doc, read_rows(doc))
}

fn read_rows(doc: &Document) -> Vec<Uninterpreted> {
	let all = doc.uninterpreted();
	if doc.form() != Form::Human {
		return all;
	}
	let Ok(look) = cc_body::look_of(doc) else { return all };
	let set = Set::of(doc);
	let cast = doc.characters();
	let mut out = Vec::new();
	for u in all {
		if u.what == "character" {
			if let Some(c) = cast.iter().find(|c| c.id == u.id) {
				if c.hidden && doc.character_value(&c.id).is_some_and(|_| cc_body::rig_figure(doc, c).is_ok()) {
					// a hidden rig figure is not measured and not drawn, as a hidden box person is not: not listed
					continue;
				}
				if c.is_rig_model() || c.model.starts_with("rig-") || doc.character_value(&c.id).is_some_and(|r| r.get("adaptedRig").is_some_and(|v| !v.is_null())) {
					let body = Body { id: c.id.clone(), size: c.scale * look.body, tint: c.tint.clone(), state: BodyState::NoTake, at: [c.x, c.y, c.z], yaw: c.rot };
					let state = if c.is_rig_model() { cc_body::take_of(doc, &c.id).unwrap_or(BodyState::NotRead("its row does not read".into())) } else { BodyState::NotRead(cc_body::rig_figure(doc, c).err().unwrap_or_default()) };
					match state {
						BodyState::Posed(_) => continue,
						BodyState::NoTake => {
							let b = cc_body::no_take_box(look, &body);
							let size = |v: f64| num(r2(v * 2.0));
							out.push(Uninterpreted { what: u.what, id: u.id, reason: format!("no take: the document holds no pose of this body; the kernel counts it as a box {} x {} x {} m at its place", size(b.half[0]), size(b.half[1]), size(b.half[2])) });
						}
						BodyState::NotRead(reason) => out.push(Uninterpreted { what: u.what, id: u.id, reason }),
					}
					continue;
				}
			}
		}
		if u.what == "object" && set.bounded.iter().any(|id| *id == u.id) {
			if let Some(o) = set.objects.iter().find(|o| o.id == u.id) {
				let (w, d) = o.footprint.unwrap_or((0.0, 0.0));
				let h = o.height.unwrap_or(0.0);
				out.push(Uninterpreted { what: u.what, id: u.id, reason: format!("the kernel measures it as its bounding box {} x {} x {} m (its parts are not plain boxes); the plan draws that box; shot pictures, sheets and videos (cozykernel, on the GPU) draw its parts", num(r2(w * o.scale_x)), num(r2(h * o.scale_y)), num(r2(d * o.scale_z))) });
				continue;
			}
		}
		out.push(u);
	}
	out
}
