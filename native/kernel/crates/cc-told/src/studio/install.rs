//! src/lowvis/studio/install.js (287 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_install
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): LOWVIS_ID.
//! Async in the JS (no trace; checked by the whole oracle): addStandIn, installClip.
#![allow(unused_variables, clippy::all)]
use super::attach::{attach_of_with, euler_obj, same_key, turn_on_bone_of, Body};
use super::line_objects::line_segments;
use super::scene::jsx::*;
use super::scene::local;
use super::take::{clip_track, TRACK_RIG};
use cc_motion::math::{acos, atan2, cos, q_conj, q_mul, q_rotate, sin};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

pub const LOWVIS_ID: &str = "^lowvis-";
const DEG: f64 = 180.0 / std::f64::consts::PI;
const EPS: f64 = 1e-4;
const STAND_IN_MIN_HEIGHT: f64 = 0.05;
type V3 = [f64; 3];
type Q = [f64; 4];
/// The editor's action runner: the receipt, or None when the Studio refused the step.
pub type Run<'a> = dyn FnMut(&str, JsVal) -> Option<JsVal> + 'a;

fn safe(id: &str) -> String {
	id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}
fn g(v: &[f64], i: usize) -> f64 {
	v.get(i).copied().unwrap_or(f64::NAN)
}
fn clip_start(clip: &JsVal, index: usize) -> (f64, f64, f64) {
	let c = clip.get("characters").get(&index.to_string());
	let (pos, quat) = (fl(c.get("pos")), fl(c.get("quat")));
	let forward = q_rotate([g(&quat, 0), g(&quat, 1), g(&quat, 2), g(&quat, 3)], [0.0, 0.0, 1.0]);
	(g(&pos, 0), g(&pos, 2), round(atan2(forward[0], forward[2]) * DEG * 10.0) / 10.0)
}
/// A clip prop's numbers (pos, quat, size, shape).
struct P<'a> {
	v: &'a JsVal,
	pos: Vec<f64>,
	quat: Vec<f64>,
	size: Vec<f64>,
	sphere: bool,
}
impl<'a> P<'a> {
	fn of(v: &'a JsVal) -> P<'a> {
		P { v, pos: fl(v.get("pos")), quat: fl(v.get("quat")), size: fl(v.get("size")), sphere: v.get("shape").str() == Some("sphere") }
	}
	fn frames(&self) -> usize {
		self.pos.len() / 3
	}
	/// pivot(prop, f, point): the base pivot (a point object's: the centre) and the rotation at frame f.
	fn pivot(&self, f: usize, point: bool) -> (V3, Q) {
		let nf = self.pos.len() as f64 / 3.0;
		let k = min2(f as f64, nf - 1.0);
		let k = if k < 0.0 || k.is_nan() { usize::MAX } else { k as usize };
		let gi = |v: &Vec<f64>, i: usize| if k == usize::MAX { f64::NAN } else { g(v, i) };
		let q = [gi(&self.quat, k * 4), gi(&self.quat, k * 4 + 1), gi(&self.quat, k * 4 + 2), gi(&self.quat, k * 4 + 3)];
		let height = if point { 0.0 } else if self.sphere { g(&self.size, 0) } else { g(&self.size, 1) };
		let down = q_rotate(q, [0.0, -height / 2.0, 0.0]);
		([gi(&self.pos, k * 3) + down[0], gi(&self.pos, k * 3 + 1) + down[1], gi(&self.pos, k * 3 + 2) + down[2]], q)
	}
	fn moves(&self) -> bool {
		let nf = self.frames();
		for f in 1..nf {
			for k in 0..3 {
				if (self.pos[f * 3 + k] - self.pos[k]).abs() > EPS {
					return true;
				}
			}
			for k in 0..4 {
				if (g(&self.quat, f * 4 + k) - g(&self.quat, k)).abs() > EPS {
					return true;
				}
			}
		}
		false
	}
}
fn yaw_of(q: Q) -> f64 {
	round(2.0 * atan2(q[1], q[3]) * DEG * 100.0) / 100.0
}
fn stand_in_recipe(size: &[f64]) -> JsVal {
	o(vec![("version", n(1.0)), ("parts", a(vec![o(vec![("id", s("box")), ("shape", s("box")), ("size", nums(size)), ("position", nums(&[0.0, g(size, 1) / 2.0, 0.0])), ("roundness", n(0.0))])]))])
}
/// standInOf(prop): { kind, size, placement, upright }.
pub fn stand_in_of_v(prop: &JsVal) -> JsVal {
	let p = P::of(prop);
	let at = p.pivot(0, false);
	let upright = at.1[0].abs() < EPS && at.1[2].abs() < EPS;
	let size = if p.sphere { vec![g(&p.size, 0); 3] } else { p.size.clone() };
	let size_js = if p.sphere { nums(&size) } else { prop.get("size").clone() };
	let kind = if p.sphere { "sphere" } else if g(&size, 1) >= STAND_IN_MIN_HEIGHT { "sculpt" } else { "cube" };
	o(vec![("kind", s(kind)), ("size", size_js), ("placement", o(vec![("x", n(at.0[0])), ("y", n(at.0[1])), ("z", n(at.0[2])), ("rot", n(if upright { yaw_of(at.1) } else { 0.0 }))])), ("upright", b(upright))])
}
/// `standInOf(prop)`.
pub fn stand_in_of(prop: &JsVal) -> Res<JsVal> {
	Ok(stand_in_of_v(prop))
}
fn scaled(size: &[f64]) -> JsVal {
	o(vec![("scaleX", n(g(size, 0))), ("scaleY", n(g(size, 1))), ("scaleZ", n(g(size, 2)))])
}
/// addStandIn(prop, run, motion): its Studio id, or None when the Studio refused a step.
pub fn add_stand_in_v(prop: &JsVal, run: &mut Run, motion: Option<&str>) -> Option<JsVal> {
	let si = stand_in_of_v(prop);
	let kind = js_string(si.get("kind"));
	let size = fl(si.get("size"));
	let placement = si.get("placement").clone();
	let mut args = Ob::new();
	if kind == "sculpt" {
		args = args.with("name", s(js_string(prop.get("id")))).with("placement", placement).with("recipe", stand_in_recipe(&size));
	} else {
		args = args.with("kind", s(kind.clone())).with("name", s(js_string(prop.get("id")))).with("placement", placement);
	}
	if let Some(m) = motion {
		let cut = |t: &str| crate::agent::motion_left::slice16(t, 0, 80);
		args.set("made", o(vec![("motion", s(cut(m))), ("prop", s(cut(&js_string(prop.get("id")))))]));
	}
	let added = run(if kind == "sculpt" { "object.sculpt" } else { "object.add" }, args.done());
	let id = added.as_ref().map(|r| r.get("affectedIds").get("0").clone()).unwrap_or(U);
	if !truthy(&id) {
		return None;
	}
	if kind != "sculpt" && !run("object.update", o(vec![("id", id.clone()), ("patch", scaled(&size))])).is_some_and(|r| truthy(&r)) {
		return None;
	}
	Some(id)
}
/// `addStandIn(prop, run, motion = null)` (async in the JS; run is a function: called from Rust through add_stand_in_v).
pub fn add_stand_in(prop: &JsVal, run: &JsVal, motion: &JsVal) -> Res<JsVal> {
	Err(thrown("addStandIn takes run as a Rust function: call add_stand_in_v"))
}

/// ownerOf(clip, prop): the clip character whose take draws a moving prop.
fn owner_of(clip: &JsVal, prop: &JsVal) -> usize {
	let nc = arr(clip.get("characters")).len();
	let p = P::of(prop);
	let (mut moved, mut held) = (vec![0usize; nc], vec![0usize; nc]);
	let nf = p.frames();
	let mut last: Vec<usize> = Vec::new();
	let seen0 = vec![js_string(prop.get("id"))];
	for f in 0..nf {
		let now = super::attach::carriers_at(clip, prop, f, &seen0);
		if !now.is_empty() {
			last = now.clone();
		}
		for &i in &now {
			held[i] += 1;
		}
		let step = f > 0 && ((0..3).any(|k| (p.pos[f * 3 + k] - p.pos[f * 3 - 3 + k]).abs() > EPS) || (0..4).any(|k| (g(&p.quat, f * 4 + k) - g(&p.quat, f * 4 - 4 + k)).abs() > EPS));
		if step {
			for &i in &last {
				moved[i] += 1;
			}
		}
	}
	let mut best = 0;
	for i in 1..moved.len() {
		if moved[i] > moved[best] || (moved[i] == moved[best] && held[i] > held[best]) {
			best = i;
		}
	}
	best
}
fn quat_xyz(local: &JsVal) -> Vec<f64> {
	let h = [or_n(local.get("rotX"), 0.0), or_n(local.get("rot"), 0.0), or_n(local.get("rotZ"), 0.0)].map(|v| v / DEG / 2.0);
	let (cx, cy, cz) = (cos(h[0]), cos(h[1]), cos(h[2]));
	let (sx, sy, sz) = (sin(h[0]), sin(h[1]), sin(h[2]));
	[sx * cy * cz + cx * sy * sz, cx * sy * cz - sx * cy * sz, cx * cy * sz + sx * sy * cz, cx * cy * cz - sx * sy * sz].iter().map(|v| round(v * 1e6) / 1e6).collect()
}
fn turn_between(x: &[f64], y: &[f64]) -> f64 {
	let d = (g(x, 0) * g(y, 0) + g(x, 1) * g(y, 1) + g(x, 2) * g(y, 2) + g(x, 3) * g(y, 3)).abs();
	let den = { let v = hypot(x) * hypot(y); if v == 0.0 || v.is_nan() { 1.0 } else { v } };
	2.0 * acos(min2(1.0, d / den)) * DEG
}
/// placeSetLater(before, id, known).
pub fn place_set_later_v(before: &JsVal, id: &JsVal, known: &JsVal) -> bool {
	if !truthy(before) || !truthy(known.get("attach")) {
		return false;
	}
	let set = before.get("objects").get(&js_string(id));
	let cid = known.get("attach").get("characterId");
	if !truthy(set) {
		return !arr(before.get("older")).iter().any(|x| same_key(x, cid));
	}
	let kbone = if known.get("attach").get("bone").is_nullish() { s("root") } else { known.get("attach").get("bone").clone() };
	if !same_key(set.get("characterId"), cid) || !same_key(set.get("bone"), &kbone) {
		return true;
	}
	let at = fl(set.get("at"));
	hypot(&[g(&at, 0) - to_number(known.get("x")), g(&at, 1) - to_number(known.get("y")), g(&at, 2) - to_number(known.get("z"))]) > 0.0005 || (is_arr(known.get("quat")) && turn_between(&fl(set.get("quat")), &fl(known.get("quat"))) > 0.1)
}
/// `placeSetLater(before, id, known)`.
pub fn place_set_later(before: &JsVal, id: &JsVal, known: &JsVal) -> Res<JsVal> {
	Ok(b(place_set_later_v(before, id, known)))
}
fn keeps_place(existing: &JsVal, clip: &JsVal, ride: &JsVal, id: &JsVal, known: &JsVal) -> bool {
	let idx = or_n(ride.get("index"), f64::NAN);
	let cid = clip.get("characters").get(&(idx as usize).to_string()).get("id");
	let carrier = existing.get("characters").get(&js_string(cid));
	truthy(carrier) && same_key(known.get("attach").get("characterId"), carrier) && same_key(or(known.get("attach").get("bone"), &s("root")), ride.get("bone")) && place_set_later_v(existing.get("attachedBefore"), id, known)
}

/// installClip(clip, run, { label, remove, existing, turn, drafted, body, source }).
pub fn install_clip_v(clip: &JsVal, run: &mut Run, opts: &JsVal) -> JsVal {
	let label = if matches!(opts.get("label"), JsVal::Undef) { s("lowvis") } else { opts.get("label").clone() };
	let remove = opts.get("remove");
	let existing = if matches!(opts.get("existing"), JsVal::Undef) { NULL } else { opts.get("existing").clone() };
	let turned = truthy(opts.get("turn"));
	let drafted = opts.get("drafted");
	let look = if matches!(opts.get("body"), JsVal::Undef) { 1.0 } else { to_number(opts.get("body")) };
	let source = if matches!(opts.get("source"), JsVal::Undef) { NULL } else { opts.get("source").clone() };
	for cid in arr(remove.get("characterIds")) {
		run("character.remove", o(vec![("characterId", cid.clone())]));
	}
	if !arr(remove.get("objectIds")).is_empty() {
		run("object.remove", o(vec![("ids", remove.get("objectIds").clone())]));
	}
	let frames = or_n(clip.get("frameCount"), 0.0) as usize;
	let (mut object_ids, mut character_ids, mut switched, mut bodies, mut moved): (Vec<JsVal>, Vec<JsVal>, Vec<JsVal>, Vec<JsVal>, Vec<JsVal>) = Default::default();
	let mut placed = Ob::new();
	let mut lines: Vec<(String, Vec<JsVal>)> = Vec::new();
	let mut tracks: Vec<(String, JsVal)> = Vec::new();
	let mut owners: Vec<(String, usize)> = Vec::new();
	let mut rides: Vec<JsVal> = Vec::new();
	let mut attached: Vec<JsVal> = Vec::new();
	macro_rules! stop {
		() => {
			return o(vec![("characterIds", a(character_ids)), ("objectIds", a(object_ids)), ("switched", a(switched)), ("placed", placed.done()), ("ok", b(false))])
		};
	}
	let ok_r = |r: Option<JsVal>| r.is_some_and(|x| truthy(&x));
	let set_track = |tracks: &mut Vec<(String, JsVal)>, id: String, t: JsVal| match tracks.iter_mut().find(|(k, _)| *k == id) {
		Some(e) => e.1 = t,
		None => tracks.push((id, t)),
	};
	let set_owner = |owners: &mut Vec<(String, usize)>, id: String, i: usize| match owners.iter_mut().find(|(k, _)| *k == id) {
		Some(e) => e.1 = i,
		None => owners.push((id, i)),
	};
	let f32s = |v: Vec<f64>| JsVal::Typed("f32".into(), v.iter().map(|x| *x as f32 as f64).collect());
	for prop in arr(clip.get("props")) {
		let pid = js_string(prop.get("id"));
		let known = existing.get("props").get(&pid);
		let known = if truthy(known) { Some(known) } else { None };
		let point = known.is_some_and(|k| truthy(k.get("point")));
		let p = P::of(prop);
		let at = p.pivot(0, point);
		let upright = at.1[0].abs() < EPS && at.1[2].abs() < EPS;
		let own = turned && !p.sphere && !point;
		let draft = if known.is_some() { None } else { Some(drafted.get(&pid)).filter(|d| truthy(d)) };
		let mut id: JsVal = known.map(|k| k.get("id").clone()).or_else(|| draft.map(|d| d.get("id").clone())).unwrap_or(U);
		let mut turn: Option<Q> = None;
		let q4 = |v: &JsVal| -> Q { let x = fl(v); [g(&x, 0), g(&x, 1), g(&x, 2), g(&x, 3)] };
		if let Some(k) = known.filter(|k| truthy(k.get("attach"))) {
			let on = arr(clip.get("characters")).iter().find(|c| same_key(existing.get("characters").get(&js_string(c.get("id"))), k.get("attach").get("characterId")));
			let world = match on {
				Some(c) if truthy(k.get("quat")) => turn_on_bone_of(&Body::of(c), &js_string(k.get("attach").get("bone")), q4(k.get("quat"))),
				_ => None,
			};
			if point || !own {
				turn = match world { Some(w) => Some(q_mul(q_conj(at.1), w)), None => if point { if k.get("quat").is_nullish() { None } else { Some(q4(k.get("quat"))) } } else { None } };
			}
		} else if point {
			let k = known.unwrap();
			turn = if k.get("quat").is_nullish() { None } else { Some(q4(k.get("quat"))) };
		} else if let Some(k) = known.filter(|k| truthy(k.get("rot")) && !own) {
			let r = to_number(k.get("rot"));
			turn = Some([0.0, sin(r / DEG / 2.0), 0.0, cos(r / DEG / 2.0)]);
		}
		let pose_at = |f: usize| -> (V3, Q) { let pv = p.pivot(f, point); (pv.0, match turn { Some(t) => q_mul(pv.1, t), None => pv.1 }) };
		let ride = if p.moves() && !known.is_some_and(|k| truthy(k.get("group"))) { Some(attach_of_with(clip, prop, &mut |f| pose_at(f))).filter(|r| !r.is_nullish()) } else { None };
		if let Some(k) = known.filter(|k| truthy(k.get("attach"))) {
			if ride.is_none() {
				let p0 = pose_at(0).1;
				let patch = Ob::new().with("x", n(at.0[0])).with("y", n(at.0[1])).with("z", n(at.0[2])).spread(&euler_obj(p0)).done();
				if !ok_r(run("object.detach", o(vec![("objectId", id.clone())]))) || !ok_r(run("object.update", o(vec![("id", id.clone()), ("patch", patch)]))) {
					stop!();
				}
				moved.push(id.clone());
			}
		} else if let Some(k) = known {
			let mut patch = Ob::new();
			if hypot(&[at.0[0] - to_number(k.get("x")), at.0[1] - to_number(k.get("y")), at.0[2] - to_number(k.get("z"))]) > 0.005 {
				patch = patch.with("x", n(at.0[0])).with("y", n(at.0[1])).with("z", n(at.0[2]));
			}
			if own && upright {
				let rot = yaw_of(at.1);
				if (rem(rem(rot - to_number(k.get("rot")), 360.0) + 540.0, 360.0) - 180.0).abs() > 0.05 {
					patch.set("rot", n(rot));
				}
			}
			let changed = !patch.0.is_empty();
			if changed && !ok_r(run("object.update", o(vec![("id", id.clone()), ("patch", patch.done())]))) {
				stop!();
			}
			if changed {
				moved.push(id.clone());
			}
		} else if let Some(d) = draft {
			let si = stand_in_of_v(prop);
			let (kind, size, placement) = (js_string(si.get("kind")), fl(si.get("size")), si.get("placement").clone());
			let dsize = fl(d.get("size"));
			let resize = truthy(d.get("untouched")) && size.iter().enumerate().any(|(k, v)| (v - g(&dsize, k)).abs() > 1e-6);
			let dp = d.get("place");
			let still = !resize && truthy(dp) && ["x", "y", "z"].iter().all(|k| (to_number(placement.get(k)) - to_number(dp.get(k))).abs() < EPS) && (rem(rem(to_number(placement.get("rot")) - to_number(dp.get("rot")), 360.0) + 540.0, 360.0) - 180.0).abs() < 0.05;
			let done = still
				|| if resize && kind == "sculpt" {
					ok_r(run("object.sculpt", o(vec![("id", id.clone()), ("placement", placement.clone()), ("recipe", stand_in_recipe(&size))])))
				} else {
					let patch = Ob::new().spread(&placement);
					let patch = if resize { patch.spread(&scaled(&size)) } else { patch };
					ok_r(run("object.update", o(vec![("id", id.clone()), ("patch", patch.done())])))
				};
			if !done {
				stop!();
			}
		} else {
			let motion = if source.get("name").is_nullish() { None } else { Some(js_string(source.get("name"))) };
			match add_stand_in_v(prop, run, motion.as_deref()) {
				Some(x) => {
					id = x;
					object_ids.push(id.clone());
				}
				None => stop!(),
			}
		}
		placed.set(&pid, id.clone());
		let shown = prop.get("shown");
		let vis: Option<Vec<f64>> = if truthy(shown) && fl(shown).iter().any(|v| *v == 0.0 || v.is_nan()) { Some(fl(shown).iter().map(|v| (*v as i64 & 255) as f64).collect()) } else { None };
		let ids = js_string(&id);
		if let Some(r) = &ride {
			let mut e = Ob::new().with("id", id.clone()).spread(r);
			if let Some(k) = known.filter(|k| truthy(k.get("attach"))) {
				if keeps_place(&existing, clip, r, &id, k) {
					e.set("kept", b(true));
				}
			}
			rides.push(e.done());
		}
		if ride.is_none() && (p.moves() || (known.is_none() && !upright)) {
			let (mut pos, mut quat) = (vec![0.0; frames * 3], vec![0.0; frames * 4]);
			for f in 0..frames {
				let pz = pose_at(f);
				pos[f * 3..f * 3 + 3].copy_from_slice(&pz.0);
				quat[f * 4..f * 4 + 4].copy_from_slice(&pz.1);
			}
			let mut t = Ob::new().with("pos", f32s(pos)).with("quat", f32s(quat));
			if let Some(v) = &vis {
				t.set("vis", JsVal::Typed("u8".into(), v.clone()));
			}
			set_track(&mut tracks, ids.clone(), t.done());
			set_owner(&mut owners, ids, owner_of(clip, prop));
		} else if let Some(v) = vis {
			set_track(&mut tracks, ids.clone(), o(vec![("vis", JsVal::Typed("u8".into(), v))]));
			let ow = match &ride { Some(r) => or_n(r.get("index"), 0.0) as usize, None => owner_of(clip, prop) };
			set_owner(&mut owners, ids, ow);
		}
	}
	for line in arr(clip.get("lines")) {
		let segs_v = line_segments(line, &n(frames as f64)).unwrap_or(a(vec![]));
		let segs = arr(&segs_v).to_vec();
		let lid = js_string(line.get("id"));
		let had = existing.get("lines").get(&lid);
		let fits = truthy(had) && arr(had.get("ids")).len() == segs.len() && (to_number(had.get("length")) - to_number(line.get("length"))).abs() < 1e-6 && (to_number(had.get("thick")) - to_number(line.get("thick"))).abs() < 1e-6;
		let reuse: Option<Vec<JsVal>> = if fits { Some(arr(had.get("ids")).to_vec()) } else { None };
		if truthy(had) && reuse.is_none() && !ok_r(run("object.remove", o(vec![("ids", had.get("ids").clone())]))) {
			stop!();
		}
		match lines.iter_mut().find(|(k, _)| *k == lid) {
			Some(e) => e.1 = vec![],
			None => lines.push((lid.clone(), vec![])),
		}
		for (k, seg) in segs.iter().enumerate() {
			let id = match reuse.as_ref().and_then(|r| r.get(k).cloned()).filter(|x| truthy(x)) {
				Some(x) => x,
				None => {
					let motion = if source.get("name").is_nullish() { None } else { Some(js_string(source.get("name"))) };
					match add_stand_in_v(seg, run, motion.as_deref()) {
						Some(x) => x,
						None => stop!(),
					}
				}
			};
			if reuse.is_none() {
				object_ids.push(id.clone());
			}
			lines.iter_mut().find(|(x, _)| *x == lid).unwrap().1.push(id.clone());
			let sp = P::of(seg);
			let (mut pos, mut quat) = (vec![0.0; frames * 3], vec![0.0; frames * 4]);
			for f in 0..frames {
				let pz = sp.pivot(f, false);
				pos[f * 3..f * 3 + 3].copy_from_slice(&pz.0);
				quat[f * 4..f * 4 + 4].copy_from_slice(&pz.1);
			}
			let mut t = Ob::new().with("pos", f32s(pos)).with("quat", f32s(quat));
			let sh = seg.get("shown");
			if truthy(sh) && fl(sh).iter().any(|v| *v == 0.0 || v.is_nan()) {
				t.set("vis", JsVal::Typed("u8".into(), fl(sh).iter().map(|v| (*v as i64 & 255) as f64).collect()));
			}
			let ids = js_string(&id);
			set_track(&mut tracks, ids.clone(), t.done());
			set_owner(&mut owners, ids, owner_of(clip, seg));
		}
	}
	for (index, figure) in arr(clip.get("characters")).iter().enumerate() {
		let fid = if figure.get("id").is_nullish() { n(index as f64) } else { figure.get("id").clone() };
		let known = existing.get("characters").get(&js_string(figure.get("id")));
		let known = if truthy(known) { Some(known.clone()) } else { None };
		let character_id = known.clone().unwrap_or_else(|| s(format!("lowvis-{}", safe(&js_string(&fid)))));
		let has_v = known.as_ref().map(|k| existing.get("bodies").get(&js_string(k)).clone()).filter(|v| truthy(v)).unwrap_or_else(|| o(vec![("scale", n(1.0)), ("tint", NULL)]));
		let scale = local::x_scale_of(or_n(figure.get("scale"), 1.0), look);
		let mut body = Ob::new();
		if (scale - or_n(has_v.get("scale"), 1.0)).abs() > 1e-6 {
			body.set("scale", n(scale));
		}
		if let Some(t) = figure.get("tint").str().filter(|t| !t.is_empty()) {
			let ht = if has_v.get("tint").is_nullish() { String::new() } else { js_string(has_v.get("tint")) };
			if t.to_lowercase() != ht.to_lowercase() {
				body.set("tint", s(t));
			}
		}
		let sized = !body.0.is_empty();
		let body = body.done();
		if sized {
			bodies.push(Ob::new().with("id", character_id.clone()).spread(&body).done());
		}
		if known.is_none() {
			let start = clip_start(clip, index);
			let character = Ob::new().with("id", character_id.clone()).with("model", s(TRACK_RIG)).with("x", n(start.0)).with("z", n(start.1)).with("rot", n(start.2)).spread(&body).done();
			if !ok_r(run("character.add", o(vec![("character", character)]))) {
				stop!();
			}
			character_ids.push(character_id.clone());
		} else {
			let kv = known.clone().unwrap();
			if arr(existing.get("switch")).iter().any(|x| same_key(x, &kv)) {
				if !ok_r(run("character.update", o(vec![("characterId", character_id.clone()), ("patch", o(vec![("model", s(TRACK_RIG))]))]))) {
					stop!();
				}
				switched.push(character_id.clone());
			}
			if sized && !ok_r(run("character.update", o(vec![("characterId", character_id.clone()), ("patch", body.clone())]))) {
				stop!();
			}
			if !ok_r(run("character.clearWaypoints", o(vec![("characterId", character_id.clone())]))) {
				stop!();
			}
		}
		let mine: Vec<JsVal> = rides.iter().filter(|r| or_n(r.get("index"), f64::NAN) == index as f64).cloned().collect();
		for r in &mine {
			let kept = truthy(r.get("kept"));
			if !kept && !ok_r(run("object.attach", o(vec![("objectId", r.get("id").clone()), ("characterId", character_id.clone()), ("bone", r.get("bone").clone()), ("local", r.get("local").clone())]))) {
				stop!();
			}
			let mut e = Ob::new().with("id", r.get("id").clone()).with("characterId", character_id.clone()).with("bone", r.get("bone").clone()).with("joint", r.get("joint").clone()).with("drift", r.get("drift").clone());
			if kept {
				e.set("kept", b(true));
			}
			attached.push(e.done());
		}
		let mut raw = clip_track(clip, &n(index as f64)).unwrap_or(NULL);
		let mut objs = Ob::new();
		for (id, t) in &tracks {
			if owners.iter().find(|(k, _)| k == id).map(|(_, i)| *i) == Some(index) {
				objs.set(id, t.clone());
			}
		}
		set(&mut raw, "objects", objs.done());
		let kept = if truthy(&source) {
			Some(Ob::new()
				.spread(&source)
				.with("as", s(js_string(&fid)))
				.with("attached", a(mine.iter().map(|r| { let l = r.get("local"); o(vec![("id", r.get("id").clone()), ("bone", r.get("bone").clone()), ("at", a(vec![l.get("x").clone(), l.get("y").clone(), l.get("z").clone()])), ("quat", nums(&quat_xyz(l)))]) }).collect()))
				.with("ties", placed.clone().done())
				.done())
		} else {
			None
		};
		let lab = crate::agent::motion_left::slice16(&js_string(&label), 0, 80);
		let mut args = Ob::new().with("characterId", character_id.clone()).with("raw", crate::records::codec::encode_raw_track(&raw)).with("label", s(lab));
		if let Some(k) = kept {
			args.set("lowvis", k);
		}
		if !ok_r(run("motion.v4.install", args.done())) {
			stop!();
		}
	}
	let moving: Vec<JsVal> = tracks.iter().filter(|(_, t)| truthy(t.get("pos"))).map(|(id, _)| s(id.clone())).collect();
	let mut ob = Ob::new().with("characterIds", a(character_ids)).with("objectIds", a(object_ids)).with("switched", a(switched)).with("placed", placed.done()).with("ok", b(true));
	if !lines.is_empty() {
		let mut lo = Ob::new();
		for (k, v) in lines {
			lo.set(&k, a(v));
		}
		ob.set("lines", lo.done());
	}
	if !bodies.is_empty() {
		ob.set("bodies", a(bodies));
	}
	if !moved.is_empty() {
		ob.set("moved", a(moved));
	}
	if !moving.is_empty() {
		ob.set("moving", a(moving));
	}
	if !attached.is_empty() {
		ob.set("attached", a(attached));
	}
	ob.done()
}
/// `installClip(clip, run, { ... })` (async in the JS; run is a function: called from Rust through install_clip_v).
pub fn install_clip(clip: &JsVal, run: &JsVal, arg2: &JsVal) -> Res<JsVal> {
	Err(thrown("installClip takes run as a Rust function: call install_clip_v"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("standInOf", |call: &mut Call| {
			let prop: JsVal = call.arg(0);
			let result_ = stand_in_of(&prop);
			call.done(result_)
		}),
		("placeSetLater", |call: &mut Call| {
			let before: JsVal = call.arg(0);
			let id: JsVal = call.arg(1);
			let known: JsVal = call.arg(2);
			let result_ = place_set_later(&before, &id, &known);
			call.done(result_)
		}),
	]
}
