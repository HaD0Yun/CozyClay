//! The rig host: each character's rig as the Studio holds it (rig-model.js buildRigModel with the bind pose primed),
//! kept live while an action runs, and the motion domain's rig-bound lane calls run on it with the typed ports
//! (pose-ik's IK core, pose-rig's poses and fingers). The domain holds a rig, its chains and its FK joints as JS
//! values; here those values are handles (`{ "$rig": id, ... }`) to the live rig, so a call that poses the rig is
//! seen by the next call, as three.js objects are shared in the page.
//!
//! Not here yet (each refuses through the lane that waits for it): the drag's solves and clamps, range pin capture
//! and baking, the finger gestures. The rig's root stands at the identity (the stage placement is not applied), so
//! world-space reads (handles, pins, contacts) are not bound either.
use crate::m::domains_motion::js;
use crate::m::{motion_fingers, motion_ik, poses, rig_model};
use crate::trace::TVal;
use crate::types::*;
use std::cell::RefCell;

/// One character's live rig and what resolveIkRig found on it.
struct Live {
	id: String,
	rig: Rig,
	ik: Option<IkRig>,
	fingers: Vec<motion_fingers::Finger>,
	contact: motion_ik::ContactCache,
	hinge: motion_fingers::HingeCache,
}

thread_local! {
	static RIGS: RefCell<Vec<Live>> = const { RefCell::new(Vec::new()) };
}

/// Drops every live rig (a new action builds its rigs again from the document).
pub fn clear() {
	RIGS.with(|r| r.borrow_mut().clear());
}

const KEY: &str = "$rig";

fn handle(id: &str) -> TVal {
	js::obj(vec![(KEY, js::s(id))])
}

/// The rig id a handle (a rig, a chain, an FK joint, or a Map of them) names.
fn id_of(v: &TVal) -> Option<String> {
	match v.get(KEY) {
		TVal::Str(s) => return Some(s.clone()),
		_ => {}
	}
	match v {
		TVal::Map(e) => e.iter().find_map(|(_, x)| id_of(x)),
		_ => None,
	}
}

fn with_live<T>(id: &str, f: impl FnOnce(&mut Live) -> T) -> Option<T> {
	RIGS.with(|r| r.borrow_mut().iter_mut().find(|l| l.id == id).map(f))
}

/// The rig of character `id` of `model`: built on first use (None for a model without a rig, as the Studio has none
/// for a capsule figure).
pub fn rig(id: &str, model: &str) -> Option<TVal> {
	let exists = RIGS.with(|r| r.borrow().iter().any(|l| l.id == id));
	if !exists {
		let mut rig = rig_model::build_rig_model_rig(model, None).ok()?;
		poses::prime_bind_pose_rig(&mut rig);
		let live = Live { id: id.to_string(), rig, ik: None, fingers: Vec::new(), contact: motion_ik::ContactCache::default(), hinge: motion_fingers::HingeCache::default() };
		RIGS.with(|r| r.borrow_mut().push(live));
	}
	Some(handle(id))
}

fn track_of(id: &str) -> TVal {
	js::obj(vec![("id", js::s(id))])
}

/// resolveIkRig(rig): the chains, the FK joints (the finger bones' after the body's), the contact measures.
pub fn resolve(rig: &TVal) -> TVal {
	let Some(id) = id_of(rig) else { return TVal::Null };
	with_live(&id, |l| {
		let mut fingers = Vec::new();
		let hinge = &mut l.hinge;
		let ik = motion_ik::resolve_ik_rig_with(&mut l.rig, &mut l.contact, |rig, fk| {
			let mut tracks: Vec<motion_fingers::FingerTrack> = Vec::new();
			fingers = motion_fingers::resolve_fingers_rig(rig, &mut tracks, hinge);
			for t in tracks {
				if !fk.iter().any(|j| j.track == t.joint.track) {
					fk.push(t.joint);
				}
			}
			cc_doc::json::Value::Null
		});
		l.fingers = fingers;
		l.ik = ik;
		let Some(ik) = &l.ik else { return TVal::Null };
		let measures = |m: &[(String, f64)]| TVal::Obj(m.iter().map(|(k, v)| (k.clone(), TVal::Num(*v))).collect());
		let entry = |track: &str| js::obj(vec![(KEY, js::s(&id)), ("track", track_of(track))]);
		let chains = TVal::Map(ik.chains.iter().map(|c| (js::s(&c.track), entry(&c.track))).collect());
		let fk = TVal::Map(ik.fk_joints.iter().map(|j| (js::s(&j.track), entry(&j.track))).collect());
		let fingers = TVal::Map(l.fingers.iter().map(|f| (js::s(&f.id), js::obj(vec![(KEY, js::s(&id)), ("id", js::s(&f.id))]))).collect());
		js::obj(vec![("chains", chains), ("fkJoints", fk), ("fingers", fingers), ("contactRadii", measures(&ik.contact_radii)), ("contactHeights", measures(&ik.contact_heights))])
	})
	.unwrap_or(TVal::Null)
}

/// The chains and FK joints of a live rig that `chains` and `fk` name (a Map keyed by track), in the rig's order.
fn picked(l: &Live, chains: &TVal, fk: &TVal) -> (Vec<Chain>, Vec<FkJoint>) {
	let names = |m: &TVal| -> Vec<String> { js::map_entries(m).iter().map(|(k, _)| k.str().to_string()).collect() };
	let (cn, fnames) = (names(chains), names(fk));
	let Some(ik) = &l.ik else { return (Vec::new(), Vec::new()) };
	(ik.chains.iter().filter(|c| cn.contains(&c.track)).cloned().collect(), ik.fk_joints.iter().filter(|j| fnames.contains(&j.track)).cloned().collect())
}

pub fn restore_bind_positions(rig: &TVal) {
	if let Some(id) = id_of(rig) {
		with_live(&id, |l| poses::restore_bind_positions_rig(&mut l.rig));
	}
}

pub fn apply_pose(rig: &TVal, bones: &TVal) {
	if let Some(id) = id_of(rig) {
		let pose = poses::pose_bones_of(bones);
		with_live(&id, |l| poses::apply_pose_rig(&mut l.rig, Some(&pose)));
	}
}

pub fn apply_hips_offset(rig: &TVal, root_y: f64) {
	if let Some(id) = id_of(rig) {
		with_live(&id, |l| poses::apply_hips_offset_rig(&mut l.rig, root_y));
	}
}

pub fn rest_fingers(fk_joints: &TVal) {
	if let Some(id) = id_of(fk_joints) {
		with_live(&id, |l| motion_fingers::rest_fingers_rig(&mut l.rig, &l.fingers));
	}
}

/// motion3/playback.js applyTakeFrame (character-playback.js playTakeFrame of a built-in body): each take bone's local
/// quaternion onto its bone (the first of its normalised name in traverse order), the hips position in centimetres,
/// every other take bone back to its bind position.
pub fn play_take_frame(id: &str, take: &TVal, frame: f64) {
	let bones: Vec<String> = js::arr(take.get("bones")).iter().map(|b| b.str().to_string()).collect();
	let (TVal::Typed(_, rot), TVal::Typed(_, hips)) = (take.get("rot"), take.get("hips")) else { return };
	let count = take.get("frameCount").num();
	with_live(id, |l| {
		let Some(model) = cc_view::scene::rig_model::build_rig_model(&l.rig.model) else { return };
		let r = cc_doc::math::round(frame);
		let f = (if r.is_nan() { 0.0 } else { r }).min(count - 1.0).max(0.0) as usize;
		let b = bones.len();
		let hip = bones.iter().position(|n| n == "Hips");
		for (bi, name) in bones.iter().enumerate() {
			let Some(data_bone) = model.find(name) else { continue };
			let node_name = &model.bone_names[data_bone];
			let Some(node) = l.rig.nodes.iter().position(|n| n.kind == NodeKind::Bone && &n.name == node_name) else { continue };
			let i = (f * b + bi) * 4;
			l.rig.nodes[node].quaternion = [rot[i] as f32 as f64, rot[i + 1] as f32 as f64, rot[i + 2] as f32 as f64, rot[i + 3] as f32 as f64];
			l.rig.nodes[node].position = if Some(bi) == hip { [hips[f * 3] as f32 as f64 * 100.0, hips[f * 3 + 1] as f32 as f64 * 100.0, hips[f * 3 + 2] as f32 as f64 * 100.0] } else { model.data.local_pos[data_bone] };
		}
		poses::update_all(&mut l.rig);
	});
}

/// Writes a typed IK state into its JS value: a key unchanged keeps its value (motion_ik's patch, here for the domain).
fn write_state(v: &mut TVal, s: &IkState) {
	let old = v.get("keys").clone();
	let old_key = |frame: f64, track: &str| -> Option<TVal> {
		let entries = js::map_entries(&old);
		let entry = entries.iter().find(|(f, _)| f.num() == frame)?.1.clone();
		js::map_entries(&entry).iter().find(|(k, _)| k.str() == track).map(|(_, x)| (*x).clone())
	};
	let keys = TVal::Map(
		s.keys
			.iter()
			.map(|(frame, entry)| {
				let tracks = entry
					.iter()
					.map(|(track, key)| {
						let value = match old_key(*frame, track) {
							Some(o) if motion_ik::track_key_of(&o) == *key => o,
							_ => motion_ik::track_key_tval(key),
						};
						(js::s(track), value)
					})
					.collect();
				(TVal::Num(*frame), TVal::Map(tracks))
			})
			.collect(),
	);
	let v3m = |m: &[(String, V3)]| TVal::Map(m.iter().map(|(k, p)| (js::s(k), TVal::V3(*p))).collect());
	js::set(v, "keys", keys);
	js::set(v, "tracked", TVal::Set(s.tracked.iter().map(|t| js::s(t)).collect()));
	js::set(v, "targets", v3m(&s.targets));
	js::set(v, "plants", v3m(&s.plants));
}

pub fn ik_bake_keyframe(chains: &TVal, state: &mut TVal, frame: f64, fk_joints: &TVal) {
	let Some(id) = id_of(chains).or_else(|| id_of(fk_joints)) else { return };
	let mut s = motion_ik::ik_state_of(state);
	let done = with_live(&id, |l| {
		let (c, f) = picked(l, chains, fk_joints);
		motion_ik::ik_bake_keyframe(&l.rig, &c, &mut s, frame, &f, None, None, None, &motion_ik::ClipPositions::default());
	});
	if done.is_some() {
		write_state(state, &s);
	}
}

pub fn ik_seed_targets(chains: &TVal, state: &mut TVal) {
	let Some(id) = id_of(chains) else { return };
	let mut s = motion_ik::ik_state_of(state);
	let done = with_live(&id, |l| {
		let (c, _) = picked(l, chains, &TVal::Null);
		motion_ik::ik_seed_targets(&mut l.rig, &c, &mut s);
	});
	if done.is_some() {
		write_state(state, &s);
	}
}

pub fn ik_evaluate(chains: &TVal, state: &TVal, frame: f64, fk_joints: &TVal, blend: f64) {
	let Some(id) = id_of(chains).or_else(|| id_of(fk_joints)) else { return };
	let s = motion_ik::ik_state_of(state);
	let original = state.get("fixView").str() == "original";
	with_live(&id, |l| {
		let (c, f) = picked(l, chains, fk_joints);
		motion_ik::ik_evaluate(&mut l.rig, &c, &s, frame, &f, blend, original, &mut motion_ik::ClipPositions::default());
	});
}
