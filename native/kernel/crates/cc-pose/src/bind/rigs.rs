//! The rig host: each character's rig as the Studio holds it (rig-model.js buildRigModel with the bind pose primed),
//! kept live while an action runs, and the motion domain's rig-bound lane calls run on it with the typed ports
//! (pose-ik's IK core, pose-rig's poses and fingers). The domain holds a rig, its chains and its FK joints as JS
//! values; here those values are handles (`{ "$rig": id, ... }`) to the live rig, so a call that poses the rig is
//! seen by the next call, as three.js objects are shared in the page.
//!
//! The rig stands where the Studio's stage group puts it at the playhead (App.jsx characterViews: the placement, the
//! yaw, the model's centimetre scale times the body scale), so world-space reads (pins, contacts) are the page's.
//! Range pin capture and baking (motion/range-pin.js captureRangePinTarget, applyRangePin) run here on the live rig.
//!
//! The drag's solves, clamp and bakes run on the live rig too (`super::drag`). Not here yet (it refuses through the
//! lane that waits for it): the finger gestures.
use crate::m::domains_motion::js;
use crate::m::{motion_fingers, motion_ik, poses, rig_model};
use crate::trace::TVal;
use crate::types::*;
use std::cell::RefCell;

/// One character's live rig and what resolveIkRig found on it.
pub(super) struct Live {
	pub(super) id: String,
	pub(super) rig: Rig,
	pub(super) ik: Option<IkRig>,
	fingers: Vec<motion_fingers::Finger>,
	contact: motion_ik::ContactCache,
	hinge: motion_fingers::HingeCache,
	/// motion/ik.js chainClipPositions: ikEvaluate writes it, ikBakeKeyframe reads it (new chains, a new table).
	pub(super) clip: motion_ik::ClipPositions,
}

impl Live {
	/// A finger resolveFingers found on this rig, by id.
	pub(super) fn finger(&self, id: &str) -> Option<&motion_fingers::Finger> {
		self.fingers.iter().find(|f| f.id == id)
	}
	/// The fingers as handles (the `fingers` Map `resolve` answers), in the order resolveFingers found them.
	pub(super) fn fingers_handles(&self, id: &str) -> Vec<(TVal, TVal)> {
		self.fingers.iter().map(|f| (js::s(&f.id), js::obj(vec![(KEY, js::s(id)), ("id", js::s(&f.id))]))).collect()
	}
}

thread_local! {
	static RIGS: RefCell<Vec<Live>> = const { RefCell::new(Vec::new()) };
	/// The stage's figureBody (scenes.js): the body its rig characters' scales are of (None: the rig's own body).
	static FIGURE_BODY: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

/// The stage the rigs stand on: its `figureBody` (the session sets it from the active scene).
pub fn set_figure_body(body: Option<f64>) {
	FIGURE_BODY.with(|b| b.set(body));
}

/// figure.js bodyScale of a row as the page holds it after loading: scenes.js createSceneStage carries a row stored
/// under another look's body over to the page's look (carriedOver: scale x stored / page body), then bodyScale
/// multiplies the page's look body back in: the launched look's body (cc-view figure.rs `look_body`).
fn body_scale(entry: &cc_doc::json::Value) -> f64 {
	use cc_doc::json::Value;
	const LOOK_RIG: &str = "x-bot-tpose";
	let to = cc_view::scene::figure::look_body(cc_view::scene::figure::launched().as_deref());
	let from = FIGURE_BODY.with(|b| b.get()).filter(|b| b.is_finite() && *b > 0.0).unwrap_or(1.0);
	let rig = entry.get("model").and_then(Value::as_str) == Some(LOOK_RIG);
	let scale = entry.get("scale").and_then(Value::as_f64).filter(|s| s.is_finite()).unwrap_or(1.0);
	let carried = if from == to || !rig { scale } else { scale * from / to };
	carried * if rig { to } else { 1.0 }
}

/// Drops every live rig (a new action builds its rigs again from the document).
pub fn clear() {
	RIGS.with(|r| r.borrow_mut().clear());
	super::drag::clear();
}

const KEY: &str = "$rig";

fn handle(id: &str) -> TVal {
	js::obj(vec![(KEY, js::s(id))])
}

/// The rig id a handle (a rig, a chain, an FK joint, or a Map of them) names.
pub(super) fn id_of(v: &TVal) -> Option<String> {
	match v.get(KEY) {
		TVal::Str(s) => return Some(s.clone()),
		_ => {}
	}
	match v {
		TVal::Map(e) => e.iter().find_map(|(_, x)| id_of(x)),
		_ => None,
	}
}

/// `f` over every live rig, in the order they were built (the order of shared.rigs).
pub(super) fn all<T>(mut f: impl FnMut(&Live) -> T) -> Vec<T> {
	RIGS.with(|r| r.borrow().iter().map(&mut f).collect())
}

pub(super) fn with_live<T>(id: &str, f: impl FnOnce(&mut Live) -> T) -> Option<T> {
	RIGS.with(|r| r.borrow_mut().iter_mut().find(|l| l.id == id).map(f))
}

/// stage-attach-frames.js MIXAMO_ATTACH_BONES over SCENE_ATTACH_BONES: an attach track id's rig bone.
fn attach_bone_name(bone: &str) -> Option<&'static str> {
	Some(match bone {
		"hips" => "Hips",
		"spine" => "Spine",
		"chest" => "Spine1",
		"neck" => "Neck",
		"head" => "Head",
		"leftShoulder" => "LeftArm",
		"leftElbow" => "LeftForeArm",
		"leftHand" => "LeftHand",
		"rightShoulder" => "RightArm",
		"rightElbow" => "RightForeArm",
		"rightHand" => "RightHand",
		"leftKnee" => "LeftLeg",
		"leftFoot" => "LeftFoot",
		"rightKnee" => "RightLeg",
		"rightFoot" => "RightFoot",
		_ => return None,
	})
}

/// stage-attach-frames.js attachFrameMatrix(rigs[id], bone) on character `id`'s live rig as it stands now (the
/// Studio's `shared.attachFrameRef`): the bone's place and turn at unit scale; no bone, the hips' place at the
/// character group's turn. None when the character has no live rig or the rig lacks the bone.
pub fn attach_frame(id: &str, bone: Option<&str>) -> Option<M4> {
	use cc_view::scene::three_object as t;
	let name = attach_bone_name(bone.unwrap_or("hips"))?;
	with_live(id, |l| {
		let node = crate::m::poser_ui_rig_bridge::find_bone_in(&l.rig, name)?;
		// node.updateWorldMatrix(true, false): the bones may have been posed since the last update
		poses::update_all(&mut l.rig);
		let (p, q, _) = t::decompose(&l.rig.world[node]);
		if bone.is_some() {
			return Some(t::compose(p, q, [1.0; 3]));
		}
		// the rig model hangs off the character group: the group's turn (the model's scale aside)
		let (_, root_q, _) = t::decompose(&l.rig.parent_world);
		Some(t::compose(p, root_q, [1.0; 3]))
	})
	.flatten()
}

/// App.jsx characterViews and RiggedCharacter: the character's group (its placement at `frame`, the yaw in degrees)
/// times the model's scale (centimetres, times figure.js bodyScale), the rig root's parent in the world.
fn stage_matrix(row: &TVal, frame: f64) -> M4 {
	use cc_view::scene::three_object as t;
	let entry = js::to_json(row);
	let p = cc_view::scene::root_path::placement_at(&entry, frame);
	let y = p.y.filter(|y| y.is_finite()).unwrap_or_else(|| cc_view::scene::js::num_or(entry.get("y"), 0.0));
	let group = t::compose([p.x, y, p.z], t::q_from_euler([0.0, (p.rot * cc_doc::math::PI) / 180.0, 0.0], t::Order::Xyz), [1.0; 3]);
	let model = t::compose([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.01 * body_scale(&entry); 3]);
	t::mul(&group, &model)
}

/// The rig of cast row `row`: built on first use and placed on the stage at `frame` (None for a model without a rig,
/// as the Studio has none for a capsule figure).
pub fn rig(id: &str, row: &TVal, frame: f64) -> Option<TVal> {
	let exists = RIGS.with(|r| r.borrow().iter().any(|l| l.id == id));
	if !exists {
		let mut rig = rig_model::build_rig_model_rig(row.get("model").str(), None).ok()?;
		rig.parent_world = stage_matrix(row, frame);
		motion_ik::update_matrix_world(&mut rig, 0);
		poses::prime_bind_pose_rig(&mut rig);
		let live = Live { id: id.to_string(), rig, ik: None, fingers: Vec::new(), contact: motion_ik::ContactCache::default(), hinge: motion_fingers::HingeCache::default(), clip: motion_ik::ClipPositions::default() };
		RIGS.with(|r| r.borrow_mut().push(live));
	}
	Some(handle(id))
}

/// Whether a character of `model` can be posed: `rig` builds a rig for it, and the rig carries the bind
/// (prime_bind_pose_rig stamps one on every rig it builds). This is what the Studio's three.js rig said with
/// `userData.poseBind` (poses.js primeBindPose, stamped at clone time) and the entity row's `capabilities.ik` read;
/// without building the rig, since only whether one is built is asked.
pub fn posable(model: &str) -> bool {
	cc_view::scene::rig_model::rig_data(model).is_some()
}

fn track_of(id: &str) -> TVal {
	js::obj(vec![("id", js::s(id))])
}

trait Bare {
	fn clone_bare(&self) -> RigNode;
}
impl Bare for RigNode {
	/// The node without its mesh data.
	fn clone_bare(&self) -> RigNode {
		RigNode { name: self.name.clone(), kind: self.kind, parent: self.parent, children: self.children.clone(), position: self.position, quaternion: self.quaternion, scale: self.scale, visible: self.visible, mesh: None }
	}
}

/// Inspect the posed body and hands on demand, without copying the skin into the handle model.
pub fn skin_minima(id: &str) -> Option<[Option<f64>; 2]> {
	with_live(id, |l| {
		poses::update_all(&mut l.rig);
		motion_ik::skin_minima(&l.rig)
	})
}

/// The live rig of character `id` as it stands now, what resolveIkRig found on it, and the finger tracks among its
/// FK joints (resolveFingers'; the finger handles are FingerHandles', not IkHandles').
pub fn live_rig(id: &str) -> Option<(Rig, IkRig, Vec<String>)> {
	with_live(id, |l| {
		// the bones and their worlds, without the skin (the handles read bones only)
		let rig = Rig { model: l.rig.model.clone(), nodes: l.rig.nodes.iter().map(|n| n.clone_bare()).collect(), parent_world: l.rig.parent_world, world: l.rig.world.clone(), pose_bind: l.rig.pose_bind.clone() };
		l.ik.clone().map(|ik| (rig, ik, l.fingers.iter().flat_map(|f| f.track_ids.iter().cloned()).collect()))
	})
	.flatten()
}

/// pose-breakdown.js snapshotLocalRig on the live rig: each bone's local position and quaternion by name (the
/// first bone of a name, traverse order).
pub fn snapshot_local(id: &str) -> Vec<(String, V3, Q)> {
	with_live(id, |l| {
		let mut out: Vec<(String, V3, Q)> = Vec::new();
		for i in poses::traverse(&l.rig, 0) {
			let n = &l.rig.nodes[i];
			if n.kind == NodeKind::Bone && !out.iter().any(|(k, ..)| *k == n.name) {
				out.push((n.name.clone(), n.position, n.quaternion));
			}
		}
		out
	})
	.unwrap_or_default()
}

/// Every bone of the live rig whose name `pose` answers for set to that local pose, then the world matrices
/// (restoreLocalRig, applyBreakdownPose).
pub fn set_local(id: &str, pose: &dyn Fn(&str) -> Option<(V3, Q)>) {
	with_live(id, |l| {
		for n in l.rig.nodes.iter_mut().filter(|n| n.kind == NodeKind::Bone) {
			if let Some((p, q)) = pose(&n.name) {
				n.position = p;
				n.quaternion = q;
			}
		}
		poses::update_all(&mut l.rig);
	});
}

/// resolveIkRig(rig): the chains, the FK joints (the finger bones' after the body's), the contact measures.
pub(super) fn tracks(rig: &mut Rig, contact: &mut motion_ik::ContactCache, hinge: &mut motion_fingers::HingeCache) -> (Option<IkRig>, Vec<motion_fingers::Finger>) {
	let mut fingers = Vec::new();
	let ik = motion_ik::resolve_ik_rig_with(rig, contact, |rig, fk| {
		let mut tracks: Vec<motion_fingers::FingerTrack> = Vec::new();
		fingers = motion_fingers::resolve_fingers_rig(rig, &mut tracks, hinge);
		for t in tracks {
			if !fk.iter().any(|j| j.track == t.joint.track) {
				fk.push(t.joint);
			}
		}
		cc_doc::json::Value::Null
	});
	(ik, fingers)
}

pub fn resolve(rig: &TVal) -> TVal {
	let Some(id) = id_of(rig) else { return TVal::Null };
	with_live(&id, |l| {
		let (ik, fingers) = tracks(&mut l.rig, &mut l.contact, &mut l.hinge);
		l.fingers = fingers;
		l.ik = ik;
		l.clip = motion_ik::ClipPositions::default();
		let Some(ik) = &l.ik else { return TVal::Null };
		let measures = |m: &[(String, f64)]| TVal::Obj(m.iter().map(|(k, v)| (k.clone(), TVal::Num(*v))).collect());
		let entry = |track: &str| js::obj(vec![(KEY, js::s(&id)), ("track", track_of(track))]);
		// The drag domain reads floor clearance from the chain handle itself. Keeping it
		// only on the resolved rig leaves the hips translation unconstrained.
		let chains = TVal::Map(ik.chains.iter().map(|c| {
			(js::s(&c.track), js::obj(vec![
				(KEY, js::s(&id)), ("track", track_of(&c.track)),
				("contactHeights", measures(&c.contact_heights)), ("contactRadii", measures(&c.contact_radii)),
			]))
		}).collect());
		let fk = TVal::Map(ik.fk_joints.iter().map(|j| (js::s(&j.track), entry(&j.track))).collect());
		let fingers = TVal::Map(l.fingers.iter().map(|f| (js::s(&f.id), js::obj(vec![(KEY, js::s(&id)), ("id", js::s(&f.id))]))).collect());
		js::obj(vec![("chains", chains), ("fkJoints", fk), ("fingers", fingers), ("contactRadii", measures(&ik.contact_radii)), ("contactHeights", measures(&ik.contact_heights))])
	})
	.unwrap_or(TVal::Null)
}

/// The chains and FK joints of a live rig that `chains` and `fk` name (a Map keyed by track), in the rig's order.
pub(super) fn picked(l: &Live, chains: &TVal, fk: &TVal) -> (Vec<Chain>, Vec<FkJoint>) {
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
pub(super) fn write_state(v: &mut TVal, s: &IkState) {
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
		motion_ik::ik_bake_keyframe(&l.rig, &c, &mut s, frame, &f, None, None, None, &l.clip);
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
		motion_ik::ik_evaluate(&mut l.rig, &c, &s, frame, &f, blend, original, &mut l.clip);
	});
}

/// App.jsx poseMemberAtFrame(rig, clip, ikState, frame, blendFrames): the clip's frame (sampleAt's motion frame), then
/// the layer when it belongs to this rig and has keys.
pub fn pose_member_at_frame(id: &str, clip: Option<&TVal>, state: Option<&TVal>, frame: f64, blend: Option<f64>) {
	if !RIGS.with(|r| r.borrow().iter().any(|l| l.id == id)) {
		return;
	}
	if let Some(clip) = clip {
		// sampleAt({ frameCount: clip.frames, motion: clip }, null, frame).motionFrame
		let frames = clip.get("frames");
		let max_frame = match frames {
			TVal::Num(n) if n.is_finite() => (cc_doc::math::round(*n) - 1.0).max(0.0),
			_ => 0.0,
		};
		let sampled = (if frame.is_finite() { frame } else { 0.0 }).max(0.0).min(max_frame);
		let rounded = cc_doc::math::round(sampled);
		let motion_frame = match frames {
			TVal::Num(n) if n.is_finite() && *n > 0.0 => rounded.max(0.0).min(n - 1.0),
			_ => rounded,
		};
		play_take_frame(id, clip, motion_frame);
	}
	let Some(state) = state else { return };
	if js::map_entries(state.get("keys")).is_empty() || !state.get("chains").truthy() || (state.get("rig").str() != id && id_of(state.get("rig")).as_deref() != Some(id)) {
		return;
	}
	ik_evaluate(state.get("chains"), state, frame, state.get("fkJoints"), if clip.is_some() { blend.unwrap_or(0.0) } else { 0.0 });
}

type Pr<T> = crate::m::domains_motion::PResult<T>;

fn thrown(t: crate::trace::Thrown) -> crate::m::domains_motion::ProtocolError {
	crate::m::domains_motion::ProtocolError::new(t.code.as_deref().unwrap_or(&t.name), t.message)
}

/// holdRig(rig): every node's position, quaternion and scale, put back with a world update.
pub(super) fn hold(id: &str) -> Option<Vec<(V3, Q, V3)>> {
	with_live(id, |l| l.rig.nodes.iter().map(|n| (n.position, n.quaternion, n.scale)).collect())
}
pub(super) fn restore(id: &str, held: Option<Vec<(V3, Q, V3)>>) {
	let Some(held) = held else { return };
	with_live(id, |l| {
		for (n, (p, q, s)) in l.rig.nodes.iter_mut().zip(held) {
			n.position = p;
			n.quaternion = q;
			n.scale = s;
		}
		poses::update_all(&mut l.rig);
	});
}

/// The rig id, chains and FK joints of a resolveIkRig answer, and the chain of `track` (chainFor: UNKNOWN_TRACK).
fn resolved_parts(resolved: &TVal, track: &TVal) -> Pr<(String, Vec<Chain>, Vec<FkJoint>, Chain)> {
	let unknown = || thrown(crate::m::motion_range_pin::pin_error("UNKNOWN_TRACK", format!("The rig has no \"{}\" chain.", crate::m::motion_range_pin::js_string(track))));
	let id = id_of(resolved.get("chains")).ok_or_else(unknown)?;
	let (chains, fk) = with_live(&id, |l| l.ik.as_ref().map(|ik| (ik.chains.clone(), ik.fk_joints.clone()))).flatten().ok_or_else(unknown)?;
	let chain = match track {
		TVal::Str(t) => chains.iter().find(|c| c.track == *t).cloned(),
		_ => None,
	}
	.ok_or_else(unknown)?;
	Ok((id, chains, fk, chain))
}

fn effector(id: &str, chain: &Chain) -> V3 {
	with_live(id, |l| motion_ik::world_position(&mut l.rig, chain.bones[2])).unwrap_or([f64::NAN; 3])
}

/// range-pin.js captureRangePinTarget on the live rig: the effector of `track` at `frame` as `apply_frame` poses it,
/// the rig left as it was found.
pub fn capture_range_pin_target(chains: &TVal, track: &str, frame: f64, apply_frame: &mut dyn FnMut(f64), space: &str, object_id: Option<&str>, mut object_world_matrix: Option<crate::m::domains_motion::ObjectMatrix>) -> Pr<TVal> {
	use crate::m::motion_range_pin as rp;
	let resolved = js::obj(vec![("chains", chains.clone())]);
	let (id, _, _, chain) = resolved_parts(&resolved, &js::s(track))?;
	let held = hold(&id);
	apply_frame(frame);
	let world = effector(&id, &chain);
	restore(&id, held);
	let arr = |v: V3| TVal::Arr(v.iter().map(|x| TVal::Num(*x)).collect());
	if space == "world" {
		return Ok(js::obj(vec![("space", js::s("world")), ("position", arr(world))]));
	}
	if space != "object" {
		return Err(thrown(rp::pin_error("BAD_TARGET", format!("Unknown target space \"{space}\"."))));
	}
	let object = object_id.map(js::s).unwrap_or(TVal::Null);
	let m = match object_world_matrix.as_mut().and_then(|f| f(object.str(), frame)) {
		Some(m) if m.iter().all(|x| x.is_finite()) => m,
		_ => {
			let at = crate::m::motion_range_pin::js_string(&TVal::Num(frame));
			return Err(thrown(rp::pin_error("OBJECT_UNAVAILABLE", format!("No world transform for object \"{}\" at frame {at}.", rp::js_string(&object)))));
		}
	};
	let local = cc_view::scene::three_object::apply_m4(world, &cc_view::scene::three_object::invert(&m));
	Ok(js::obj(vec![("space", js::s("object")), ("objectId", object), ("local", arr(local))]))
}

/// range-pin.js bodyOffsets on the live rig: the hips offsets of a body pin over its range, or None when the limb
/// reaches every frame without help.
fn body_offsets(id: &str, chains: &[Chain], chain: &Chain, joint: &FkJoint, pin: &TVal, apply_layer: &mut dyn FnMut(f64), owm: &mut Option<crate::m::domains_motion::ObjectMatrix>) -> Pr<Option<Vec<V3>>> {
	use crate::m::motion_range_pin::{self as rp, distance, js_max, js_min, project_reach, Ball, BODY_STEP, BODY_VERTICAL, LEGS, REACH_MARGIN};
	use cc_view::scene::three_object::{length, sub};
	let reach_ball = |l: &mut Live, c: &Chain, target: V3, margin: f64| {
		let root = motion_ik::world_position(&mut l.rig, c.bones[0]);
		let mid = motion_ik::world_position(&mut l.rig, c.bones[1]);
		let end = motion_ik::world_position(&mut l.rig, c.bones[2]);
		Ball { center: sub(target, root), radius: js_max(1e-6, distance(root, mid) + distance(mid, end) - margin) }
	};
	let mut samples: Vec<(Vec<Ball>, V3)> = Vec::new();
	let mut needs_assist = false;
	let mut min_y = -BODY_VERTICAL;
	let (start, end) = (pin.get("startFrame").num(), pin.get("endFrame").num());
	let track = chain.track.clone();
	let hips_height = chain.contact_heights.iter().find(|(k, _)| k == "Hips").map(|(_, v)| *v).unwrap_or(0.01);
	let mut frame = start;
	while frame <= end {
		let target = rp::range_pin_target_world(pin, frame, owm).map_err(thrown)?;
		apply_layer(frame);
		let (balls, y) = with_live(id, |l| {
			let limb = reach_ball(l, chain, target, REACH_MARGIN);
			let mut balls = vec![limb];
			for leg_id in LEGS {
				if leg_id == track {
					continue; // the pinned foot goes to its target, not its old plant
				}
				let Some(leg) = chains.iter().find(|c| c.track == leg_id) else { continue };
				let plant = motion_ik::world_position(&mut l.rig, leg.bones[2]);
				balls.push(reach_ball(l, leg, plant, 1e-5));
			}
			(balls, motion_ik::world_position(&mut l.rig, joint.bone)[1])
		})
		.unwrap_or((Vec::new(), f64::NAN));
		if let Some(limb) = balls.first() {
			needs_assist = needs_assist || length(limb.center) > limb.radius;
		}
		min_y = js_max(min_y, hips_height - y);
		samples.push((balls, [0.0; 3]));
		frame += 1.0;
	}
	if !needs_assist {
		return Ok(None);
	}
	let max_y = js_max(min_y, BODY_VERTICAL);
	let clamp_y = |o: &mut V3| o[1] = js_max(min_y, js_min(max_y, o[1]));
	let origin = Ball { center: [0.0; 3], radius: BODY_STEP };
	for _pass in 0..256 {
		let mut change: f64 = 0.0;
		for (balls, offset) in samples.iter_mut() {
			let before = *offset;
			for ball in balls.iter() {
				project_reach(offset, ball);
			}
			clamp_y(offset);
			change = js_max(change, distance(before, *offset));
		}
		for i in (1..samples.len()).rev() {
			let (a, b) = (samples[i - 1].1, samples[i].1);
			let delta = sub(b, a);
			let mut limited = delta;
			project_reach(&mut limited, &origin);
			let correction = [(delta[0] - limited[0]) * 0.5, (delta[1] - limited[1]) * 0.5, (delta[2] - limited[2]) * 0.5];
			samples[i - 1].1 = [a[0] + correction[0], a[1] + correction[1], a[2] + correction[2]];
			samples[i].1 = [b[0] - correction[0], b[1] - correction[1], b[2] - correction[2]];
			change = js_max(change, length(correction));
		}
		if change < 1e-7 {
			break;
		}
	}
	for i in 0..samples.len() {
		let mut offset = samples[i].1;
		clamp_y(&mut offset);
		if i > 0 {
			let prev = samples[i - 1].1;
			let delta = rp::clamp_length(sub(offset, prev), 0.0, BODY_STEP);
			offset = [prev[0] + delta[0], prev[1] + delta[1], prev[2] + delta[2]];
		}
		samples[i].1 = offset;
	}
	Ok(Some(samples.into_iter().map(|(_, o)| o).collect()))
}

/// range-pin.js applyRangePin on the live rig: `pin` solved over the existing motion, its keys answered (not written):
/// { entries: Map(frame -> Map(track -> key)), residuals }. This pin's own keys are held out of `state` while the
/// layer is posed; the rig and the layer are left as they were found.
pub fn apply_range_pin(resolved: &TVal, state: &mut TVal, pin: &TVal, object_world_matrix: crate::m::domains_motion::ObjectMatrix, apply_raw: &mut dyn FnMut(f64), apply_layer: &mut dyn FnMut(f64)) -> Pr<TVal> {
	use crate::m::motion_range_pin::{self as rp, distance, js_max, LEGS};
	let (id, chains, fk, chain) = resolved_parts(resolved, pin.get("track"))?;
	let own = rp::take_pin_keys(state, pin.get("id"));
	let held = hold(&id);
	let mut owm = Some(object_world_matrix);
	let exact = motion_ik::SolveOpts { exact_hinge: true, ..motion_ik::SolveOpts::default() };
	let out = (|| -> Pr<TVal> {
		let body = pin.get("reach") == &js::s("body");
		let joint = fk.iter().find(|j| j.track == "hips").cloned();
		if body && joint.is_none() {
			return Err(thrown(rp::pin_error("UNKNOWN_TRACK", "Body reach needs a hips joint.")));
		}
		let offsets = match (&joint, body) {
			(Some(joint), true) => body_offsets(&id, &chains, &chain, joint, pin, apply_layer, &mut owm)?,
			_ => None,
		};
		let ids: Vec<String> = if offsets.is_some() { js::arr(&rp::range_pin_tracks(pin)).iter().map(|t| t.str().to_string()).collect() } else { vec![chain.track.clone()] };
		let mut entries: Vec<(TVal, TVal)> = Vec::new();
		let mut residuals: Vec<TVal> = Vec::new();
		let (start, end) = (pin.get("startFrame").num(), pin.get("endFrame").num());
		let mut frame = start;
		while frame <= end {
			let target = rp::range_pin_target_world(pin, frame, &mut owm).map_err(thrown)?;
			apply_raw(frame);
			let (base_quats, base_positions) = with_live(&id, |l| {
				let quats: motion_ik::BaseQuats = ids.iter().filter_map(|t| chains.iter().find(|c| c.track == *t)).map(|c| (c.track.clone(), c.bones.iter().map(|&b| Some(l.rig.nodes[b].quaternion)).collect())).collect();
				let positions: Option<motion_ik::BasePositions> = match (&offsets, &joint) {
					(Some(_), Some(j)) => Some(vec![("hips".to_string(), l.rig.nodes[j.bone].position)]),
					_ => None,
				};
				(quats, positions)
			})
			.unwrap_or_default();
			apply_layer(frame);
			let step = with_live(&id, |l| {
				let mut plants: Vec<(&str, V3)> = Vec::new();
				if let (Some(offsets), Some(joint)) = (&offsets, &joint) {
					for leg in LEGS {
						let at = chains.iter().find(|c| c.track == leg).map(|c| motion_ik::world_position(&mut l.rig, c.bones[2])).unwrap_or([f64::NAN; 3]);
						plants.push((leg, at));
					}
					let start_pos = l.rig.nodes[joint.bone].position;
					motion_ik::solve_hips_translate_to_floor(&mut l.rig, joint, offsets[(frame - start) as usize], start_pos, 0.0, Some(&chain.contact_heights), Some(&chain.contact_radii));
					for (leg, plant) in &plants {
						if let Some(c) = chains.iter().find(|c| c.track == *leg) {
							motion_ik::solve_ik(&mut l.rig, c, *plant, exact);
						}
					}
				}
				motion_ik::solve_ik(&mut l.rig, &chain, target, exact);
				let at = motion_ik::world_position(&mut l.rig, chain.bones[2]);
				let mut residual = vec![("frame", js::n(frame)), ("errorM", js::n(distance(at, target)))];
				if body {
					// a pinned foot intentionally leaves its old clip position; only supporting feet count
					let mut feet: f64 = 0.0;
					for (leg, plant) in plants.iter().filter(|(leg, _)| *leg != chain.track) {
						let at = chains.iter().find(|c| c.track == *leg).map(|c| motion_ik::world_position(&mut l.rig, c.bones[2])).unwrap_or([f64::NAN; 3]);
						feet = js_max(feet, distance(at, *plant));
					}
					residual.push(("feetErrorM", js::n(feet)));
				}
				let mut scratch = IkState::default();
				motion_ik::ik_bake_keyframe(&l.rig, &chains, &mut scratch, frame, &fk, Some(&ids), base_positions.as_ref(), Some(&base_quats), &l.clip);
				let entry = scratch.keys.iter().find(|(f, _)| *f == frame).map(|(_, e)| e.clone());
				(js::obj(residual), entry)
			});
			let Some((residual, entry)) = step else { return Err(crate::m::domains_motion::ProtocolError::new("TARGET_NOT_READY", "Load a take and rig for this character first.")) };
			residuals.push(residual);
			let entry = entry.ok_or_else(|| thrown(rp::throw("TypeError", None, "Cannot read properties of undefined (reading 'values')")))?;
			let keys = entry
				.iter()
				.map(|(track, key)| {
					let mut k = motion_ik::track_key_tval(key);
					rp::obj_set(&mut k, "blend", pin.get("blend").clone());
					rp::obj_set(&mut k, "pin", pin.get("id").clone());
					(js::s(track), k)
				})
				.collect();
			match entries.iter_mut().find(|(f, _)| *f == TVal::Num(frame)) {
				Some(slot) => slot.1 = TVal::Map(keys),
				None => entries.push((TVal::Num(frame), TVal::Map(keys))),
			}
			frame += 1.0;
		}
		Ok(js::obj(vec![("entries", TVal::Map(entries)), ("residuals", TVal::Arr(residuals))]))
	})();
	restore(&id, held);
	rp::put_pin_keys(state, own);
	out
}

/// One finger of a live rig as the finger panel reads it (motion/fingers.js fingersOf over resolveIkRig's fkJoints,
/// then fingerCurl): its id ("leftIndex"), side ("Left"), name ("Index"), how curled it is now (0..1) and its three
/// joint tracks.
#[derive(Clone, Debug, PartialEq)]
pub struct FingerShown {
	pub id: String,
	pub side: String,
	pub name: String,
	pub curl: f64,
	pub track_ids: [String; 3],
}

/// The fingers resolveFingers found on character `id`'s live rig, in its order, each with its curl as the rig stands.
pub fn finger_curls(id: &str) -> Vec<FingerShown> {
	with_live(id, |l| {
		l.fingers.iter().map(|f| FingerShown { id: f.id.clone(), side: f.side.clone(), name: f.name.clone(), curl: motion_fingers::finger_curl_rig(&l.rig, f), track_ids: f.track_ids.clone() }).collect()
	})
	.unwrap_or_default()
}

#[cfg(test)]
mod floor_tests {
	use super::*;

	#[test]
	fn a_hips_drag_gets_the_rigs_contact_measures_from_the_chain() {
		clear();
		let row = js::obj(vec![("model", js::s("y-bot-tpose")), ("x", TVal::Num(2.0)), ("z", TVal::Num(0.0)), ("rot", TVal::Num(0.0))]);
		let rig = rig("floor-test", &row, 0.0).unwrap();
		let resolved = resolve(&rig);
		let hand = js::map_get(resolved.get("chains"), &js::s("leftHand")).unwrap();
		for (set, bone) in [("contactHeights", "Hips"), ("contactRadii", "LeftArm")] {
			let distance = hand.get(set).get(bone).num();
			assert!(distance > 0.0 && distance < 0.5, "{bone} clearance in metres: {distance}");
			assert_eq!(distance, resolved.get(set).get(bone).num());
		}
		let (live, _, _) = live_rig("floor-test").unwrap();
		assert_eq!(live.world[0][12], 2.0);
		let [body, _] = skin_minima("floor-test").unwrap();
		assert!(body.unwrap().abs() < 0.05);
		clear();
	}
}
