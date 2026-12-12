//! A pose drag's lane calls on the live rigs of the rig host (`super::rigs`): what domains/motion.js ikSolve and
//! ikDragEnd call while a Pose mode handle is dragged. motion/ik-drag.js (solveDragTarget, clampDragTarget,
//! chainsChangedBy, bakeIkDragKey, bakeIkDragRange) is ported by pose-drag on the traced three.js values (chains whose
//! bones are value copies); here the same functions run on the typed rig, where a chain is a handle to the live rig's
//! bones, so the solve a drag makes is the pose the next call reads (as three.js objects are shared in the page). The
//! IK core is pose-ik's (motion_ik), the contact projector pose-collide's (motion_contact_project), the collision
//! capsules and the other characters' blockers pose-collide's (motion_fix_collisions, motion_collision_blockers), and
//! Fix mode's island bake pose-take's (domains_motion_fix_islands).
//!
//! The contact side of a drag (clampDragTarget's `record.contact`) lives here for the drag in progress: the domain
//! keeps its drag record as a value, so the projector and the limb's capsules are kept beside it and dropped with
//! the rigs when the next action builds its rigs again.
use super::rigs::{hold, id_of, picked, restore, with_live, write_state, Live};
use crate::m::domains_motion::{js, Motion};
use crate::m::domains_motion_fix_islands::{bake_fix_island_with, FixHost};
use crate::m::motion_collision_blockers::character_blocker_list;
use crate::m::motion_contact_project::{Allow, ContactCapsule, ContactProjector};
use crate::m::motion_fix_collisions::collision_capsules;
use crate::m::motion_ik::{self, SolveOpts};
use crate::m::motion_ik_drag::{angle_to, drag_allowance};
use crate::trace::{Node, Res, TVal};
use crate::types::*;
use cc_doc::math;
use cc_view::scene::three_object::{add, q_invert, q_mul, sub};
use std::cell::RefCell;
use std::sync::Arc;

/// One capsule of the dragged limb (openDragContact's reads): its id, its bones, its radius.
struct Read {
	id: String,
	start: usize,
	end: usize,
	radius: f64,
}

/// An open contact side: the projector over the other characters' capsules, the limb's capsules, the bone that
/// carries the handle, the last clean target and whether the hint was told.
struct Open {
	rig: String,
	projector: ContactProjector,
	reads: Vec<Read>,
	handle: usize,
	last_good: V3,
	told: bool,
}

enum Contact {
	Unopened,
	None,
	Open(Box<Open>),
}

thread_local! {
	static CONTACT: RefCell<Contact> = const { RefCell::new(Contact::Unopened) };
	/// The cast as the page hands it to a drag's contact side (appContext.shared.characters: id and hidden).
	static CAST: RefCell<TVal> = const { RefCell::new(TVal::Null) };
	/// fix-door.js fixModeOn(): the Studio starts with Fix mode on.
	static FIX_MODE: RefCell<bool> = const { RefCell::new(true) };
	/// What a drag told the user (contactHint, the fix island's key toast), in the page's three languages.
	static TOLD: RefCell<Vec<[String; 3]>> = const { RefCell::new(Vec::new()) };
}

/// Forgets the drag in progress (a new action builds its rigs again).
pub fn clear() {
	CONTACT.with(|c| *c.borrow_mut() = Contact::Unopened);
	TOLD.with(|t| t.borrow_mut().clear());
}

/// The cast rows of the scene a drag runs in (the session sets them).
pub fn set_cast(rows: &TVal) {
	CAST.with(|c| *c.borrow_mut() = rows.clone());
}

/// Fix mode (fix-door.js) for the actions that follow.
pub fn set_fix_mode(on: bool) {
	FIX_MODE.with(|f| *f.borrow_mut() = on);
}

pub fn fix_mode() -> bool {
	FIX_MODE.with(|f| *f.borrow())
}

/// What the drags since `clear` told the user.
pub fn told() -> Vec<[String; 3]> {
	TOLD.with(|t| t.borrow().clone())
}

/// The track a chain or FK joint handle names (`{ $rig, track: { id } }`).
fn track(v: &TVal) -> String {
	v.get("track").get("id").str().to_string()
}

fn chain_in(l: &Live, track: &str) -> Option<Chain> {
	l.ik.as_ref()?.chains.iter().find(|c| c.track == track).cloned()
}

fn joint_in(l: &Live, track: &str) -> Option<FkJoint> {
	l.ik.as_ref()?.fk_joints.iter().find(|j| j.track == track).cloned()
}

/// Runs `f` on the live rig and the chain a handle names.
fn on_chain(chain: &TVal, f: impl FnOnce(&mut Rig, &Chain)) {
	let Some(id) = id_of(chain) else { return };
	let t = track(chain);
	with_live(&id, |l| {
		if let Some(c) = chain_in(l, &t) {
			f(&mut l.rig, &c);
		}
	});
}

fn on_joint(joint: &TVal, f: impl FnOnce(&mut Rig, &FkJoint)) {
	let Some(id) = id_of(joint) else { return };
	let t = track(joint);
	with_live(&id, |l| {
		if let Some(j) = joint_in(l, &t) {
			f(&mut l.rig, &j);
		}
	});
}

fn measures(v: &TVal) -> Option<Vec<(String, f64)>> {
	match v {
		TVal::Obj(f) => Some(f.iter().map(|(k, x)| (k.clone(), x.num())).collect()),
		_ => None,
	}
}

/// solveDragTarget(kind, chain, target): a mid drag solves the elbow or knee, a chain drag the limb with exactHinge.
fn solve_on(rig: &mut Rig, kind: &str, chain: &Chain, target: V3) {
	if kind == "mid" {
		motion_ik::solve_mid_joint(rig, chain, target);
	} else {
		motion_ik::solve_ik(rig, chain, target, SolveOpts { exact_hinge: true, ..SolveOpts::default() });
	}
}

pub fn solve_drag_target(kind: &str, chain: &TVal, target: V3) {
	on_chain(chain, |rig, c| solve_on(rig, kind, c, target));
}

pub fn solve_effector_swing(chain: &TVal, axis: V3, angle: f64, start_quat: Q, start_parent_quat: Q) {
	on_chain(chain, |rig, c| motion_ik::solve_effector_swing(rig, c, axis, angle, start_quat, start_parent_quat));
}

pub fn solve_swing_angle(joint: &TVal, axis: V3, angle: f64, start_quat: Q, start_parent_quat: Q) {
	on_joint(joint, |rig, j| motion_ik::solve_swing_angle(rig, j, axis, angle, start_quat, start_parent_quat));
}

pub fn solve_hips_translate(joint: &TVal, world_delta: V3, start_local_pos: V3) {
	on_joint(joint, |rig, j| motion_ik::solve_hips_translate(rig, j, world_delta, start_local_pos));
}

pub fn solve_hips_translate_to_floor(joint: &TVal, world_delta: V3, start_local_pos: V3, floor_y: f64, contact_heights: &TVal, contact_radii: &TVal) {
	let (h, r) = (measures(contact_heights), measures(contact_radii));
	on_joint(joint, |rig, j| {
		motion_ik::solve_hips_translate_to_floor(rig, j, world_delta, start_local_pos, floor_y, h.as_deref(), r.as_deref());
		// Lying down, the head or an unplanted heel can be below the pelvis and
		// shoulder capsules. Lift the whole body without bending the legs.
		let Some(head) = motion_ik::find_bone(rig, 0, "mixamorigHead") else { return };
		let [x, y, z] = sub(motion_ik::world_position(rig, head), motion_ik::world_position(rig, j.bone));
		if y * y >= x * x + z * z { return; }
		if let [Some(low), _] = motion_ik::skin_minima(rig) {
			if low < floor_y {
				motion_ik::solve_hips_translate(rig, j, [0.0, floor_y - low, 0.0], rig.nodes[j.bone].position);
			}
		}
	});
}

/// The live rig id and its chains (in the rig's order) that a Map of chain handles names.
fn chains_of(chains: &TVal) -> Option<(String, Vec<Chain>, Vec<FkJoint>)> {
	let id = id_of(chains)?;
	with_live(&id, |l| {
		let (c, f) = picked(l, chains, &TVal::Null);
		(id.clone(), c, f)
	})
}

/// ikPlantFeet(chains, ikState) with its default maxY 0.35.
pub fn ik_plant_feet(chains: &TVal, state: &mut TVal) {
	let Some((id, c, _)) = chains_of(chains) else { return };
	let mut s = motion_ik::ik_state_of(state);
	if with_live(&id, |l| motion_ik::ik_plant_feet(&mut l.rig, &c, &mut s, 0.35)).is_some() {
		write_state(state, &s);
	}
}

pub fn ik_solve_planted_feet(chains: &TVal, state: &mut TVal) {
	let Some((id, c, _)) = chains_of(chains) else { return };
	let s = motion_ik::ik_state_of(state);
	with_live(&id, |l| motion_ik::ik_solve_planted_feet(&mut l.rig, &c, &s));
}

/// applyBodyContact(chains, fkJoints, floorY, { skipFeet }) (false without chains or FK joints, as the JS).
pub fn apply_body_contact(chains: &TVal, fk_joints: &TVal, floor_y: f64, skip_feet: bool) -> bool {
	if !chains.truthy() || !fk_joints.truthy() {
		return false;
	}
	let Some((id, c, _)) = chains_of(chains) else { return false };
	with_live(&id, |l| motion_ik::apply_body_contact(&mut l.rig, &c, floor_y, skip_feet)).unwrap_or(false)
}

/// chainsChangedBy(chains, write): the chain ids (in the Map's order) whose bone locals `write` changed.
pub fn chains_changed_by(chains: &TVal, write: &mut dyn FnMut()) -> Vec<String> {
	let Some((id, c, _)) = chains_of(chains) else {
		write();
		return Vec::new();
	};
	let snap = |id: &str| with_live(id, |l| c.iter().map(|ch| (ch.track.clone(), ch.bones.iter().map(|&b| (l.rig.nodes[b].quaternion, l.rig.nodes[b].position)).collect::<Vec<_>>())).collect::<Vec<_>>()).unwrap_or_default();
	let before = snap(&id);
	write();
	let after = snap(&id);
	let order: Vec<String> = js::map_entries(chains).iter().map(|(k, _)| k.str().to_string()).collect();
	order
		.into_iter()
		.filter(|t| {
			let (Some(b), Some(a)) = (before.iter().find(|(k, _)| k == t), after.iter().find(|(k, _)| k == t)) else { return false };
			// three.js equals: exact components (a NaN never equals)
			a.1.iter().zip(&b.1).any(|((qa, pa), (qb, pb))| qa.iter().zip(qb).any(|(x, y)| x != y) || pa.iter().zip(pb).any(|(x, y)| x != y))
		})
		.collect()
}

// ---- a three.js node tree of a live rig, for the collision modules (they read the traced three.js values) ----

fn kind_name(k: NodeKind) -> &'static str {
	match k {
		NodeKind::Bone => "Bone",
		NodeKind::Group => "Group",
		NodeKind::Mesh => "Mesh",
		NodeKind::SkinnedMesh => "SkinnedMesh",
		NodeKind::Other => "Object3D",
	}
}

/// The rig as a traced three.js tree (node ids are the rig's indices + 1; userData.poseBind on the root), without
/// the skin: the collision capsules are built from bone positions, and their radii are given (the rig's measured
/// contact radii, the ones measureContactRadii's cache answers for it).
fn node_tree(rig: &Rig) -> TVal {
	fn node(rig: &Rig, i: usize, user_data: TVal) -> Arc<Node> {
		let n = &rig.nodes[i];
		Arc::new(Node {
			id: i as i64 + 1,
			kind: kind_name(n.kind).to_string(),
			name: n.name.clone(),
			bone: n.kind == NodeKind::Bone,
			position: n.position,
			quaternion: n.quaternion,
			scale: n.scale,
			up: [0.0, 1.0, 0.0],
			world: rig.world[i],
			visible: n.visible,
			user_data,
			mesh: TVal::Null,
			children: n.children.iter().map(|&c| TVal::Node(node(rig, c, TVal::Obj(Vec::new())))).collect(),
		})
	}
	let bind = match &rig.pose_bind {
		Some(list) => TVal::Map(
			list.iter()
				.map(|(i, p, q)| {
					let key = TVal::Node(Arc::new(Node { id: *i as i64 + 1, kind: "Bone".into(), name: rig.nodes[*i].name.clone(), bone: true, position: [0.0; 3], quaternion: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], up: [0.0, 1.0, 0.0], world: IDENTITY, visible: true, user_data: TVal::Obj(Vec::new()), mesh: TVal::Null, children: Vec::new() }));
					let value = js::obj(vec![("x", js::n(q[0])), ("y", js::n(q[1])), ("z", js::n(q[2])), ("w", js::n(q[3])), ("position", js::obj(vec![("x", js::n(p[0])), ("y", js::n(p[1])), ("z", js::n(p[2]))]))]);
					(key, value)
				})
				.collect(),
		),
		None => TVal::Undef,
	};
	TVal::Node(node(rig, 0, js::obj(vec![("poseBind", bind)])))
}

/// The rig's node indices in the tree's traverse order (depth first, children in order), as RigIndex walks it.
fn tree_order(rig: &Rig) -> Vec<usize> {
	fn walk(rig: &Rig, i: usize, out: &mut Vec<usize>) {
		out.push(i);
		for &c in &rig.nodes[i].children {
			walk(rig, c, out);
		}
	}
	let mut out = Vec::new();
	walk(rig, 0, &mut out);
	out
}

fn radii_of(l: &Live) -> TVal {
	match &l.ik {
		Some(ik) => TVal::Obj(ik.contact_radii.iter().map(|(k, v)| (k.clone(), TVal::Num(*v))).collect()),
		None => TVal::Null,
	}
}

/// openDragContact(kind, chain, open()): the other characters' capsules as blockers (none: no contact side), the
/// dragged limb's own capsules, the projector with the take's person allowance.
fn open_contact(rig_id: &str, kind: &str, chain: &Chain, allow: &TVal) -> Contact {
	let cast = CAST.with(|c| c.borrow().clone());
	// characterBlockers(rigs, activeId, { characterIds: cast }): every live rig, as shared.rigs holds them
	let (rigs, radii): (Vec<(TVal, TVal)>, Vec<(TVal, TVal)>) = super::rigs::all(|l| (js::s(&l.id), node_tree(&l.rig), radii_of(l))).into_iter().map(|(k, n, r)| ((k.clone(), n), (k, r))).unzip();
	let blockers = character_blocker_list(&TVal::Map(rigs), Some(rig_id), &TVal::Map(radii), &cast);
	if blockers.is_empty() {
		return Contact::None;
	}
	let own = with_live(rig_id, |l| collision_capsules(&node_tree(&l.rig), &radii_of(l))).flatten();
	// the capsules name bones by the tree's traverse order (RigIndex): back to the rig's indices
	let order = with_live(rig_id, |l| tree_order(&l.rig)).unwrap_or_default();
	let Some(own) = own else { return Contact::None };
	let reads: Vec<Read> = own
		.list
		.iter()
		.filter(|c| c.def.movable.as_ref().is_some_and(|m| m.chain == chain.track) && c.def.hand_id.is_none() && !c.def.optional)
		.map(|c| Read { id: c.def.id.clone(), start: order[c.bones[0]], end: order[*c.bones.get(1).unwrap_or(&c.bones[0])], radius: c.radius })
		.collect();
	let capsules: Vec<ContactCapsule> = blockers.iter().map(|b| ContactCapsule::from_tval(&b.to_tval())).collect();
	let allow = allow.clone();
	let lookup = Allow::Lookup(Box::new(move |probe: &str, blocker: &str| match drag_allowance(&allow, probe, blocker) {
		TVal::Num(n) => Some(n),
		_ => None,
	}));
	let handle = chain.bones[if kind == "mid" { 1 } else { 2 }];
	let last_good = with_live(rig_id, |l| motion_ik::world_position(&mut l.rig, handle)).unwrap_or([f64::NAN; 3]);
	Contact::Open(Box::new(Open { rig: rig_id.to_string(), projector: ContactProjector::new(capsules, lookup, 0.004, 4.0, 32.0), reads, handle, last_good, told: false }))
}

/// contact.shown(): the limb's capsules as the rig stands.
fn shown(rig: &mut Rig, reads: &[Read]) -> Vec<ContactCapsule> {
	reads.iter().map(|r| ContactCapsule { id: r.id.clone(), a: motion_ik::world_position(rig, r.start), b: motion_ik::world_position(rig, r.end), radius: r.radius }).collect()
}

/// The contact hint (motion/ik-drag.js contactHint), in the page's three languages.
fn contact_hint() -> [String; 3] {
	crate::m::motion_ik_drag::CONTACT_HINT.map(str::to_string)
}

/// clampDragTarget({ kind, trackId, targetWorld, bodyContact, chains, record, open, bypass }) on the live rig: the
/// floor with Body contact, then out of the other characters (the contact side opens on the drag's first event).
pub fn clamp_drag_target(args: &TVal) -> V3 {
	let kind = args.get("kind").str().to_string();
	let track_id = args.get("trackId").str().to_string();
	let target = match args.get("targetWorld") {
		TVal::V3(v) => *v,
		v => motion_ik::v3_like(v).unwrap_or([f64::NAN; 3]),
	};
	let chains = args.get("chains");
	let key = if kind == "mid" { crate::m::posestudio::MID_TRACKS.iter().find(|(m, _)| *m == track_id).map(|(_, c)| c.to_string()) } else { Some(track_id.clone()) };
	let Some(id) = id_of(chains) else { return target };
	let all = with_live(&id, |l| l.ik.as_ref().map(|ik| ik.chains.clone())).flatten().unwrap_or_default();
	let chain = key.as_ref().filter(|k| js::map_get(chains, &js::s(k)).is_some()).and_then(|k| all.iter().find(|c| c.track == *k)).cloned();
	let heights = match &chain {
		Some(c) => c.contact_heights.clone(),
		None => all.first().map(|c| c.contact_heights.clone()).unwrap_or_default(),
	};
	let floored = if args.get("bodyContact").truthy() { motion_ik::clamp_ik_target_to_floor(&track_id, target, 0.0, Some(&heights)) } else { target };
	// the domain hands a record (ikDragRef) and an open() on every chain or mid drag
	let Some(chain) = chain.filter(|_| args.get("record").truthy() && (kind == "chain" || kind == "mid")) else { return floored };
	CONTACT.with(|c| {
		if matches!(*c.borrow(), Contact::Unopened) {
			let opened = open_contact(&id, &kind, &chain, args.get("allow"));
			*c.borrow_mut() = opened;
		}
	});
	if args.get("bypass").truthy() {
		return floored;
	}
	let mut contact = CONTACT.with(|c| std::mem::replace(&mut *c.borrow_mut(), Contact::Unopened));
	let out = match &mut contact {
		Contact::Open(o) if o.rig == id => {
			let reads = std::mem::take(&mut o.reads);
			let (handle, last_good) = (o.handle, o.last_good);
			let projector = &mut o.projector;
			let projected = with_live(&id, |l| {
				// every probe starts from this event's pose, and the limb goes back to it
				let pose: Vec<Q> = chain.bones.iter().map(|&b| l.rig.nodes[b].quaternion).collect();
				let put_back = |rig: &mut Rig| {
					for (&b, q) in chain.bones.iter().zip(&pose) {
						rig.nodes[b].quaternion = *q;
					}
					motion_ik::update_matrix_world(rig, chain.bones[0]);
				};
				// the sweep starts from the limb as displayed, not from a re-solve toward lastGood
				let from = (motion_ik::world_position(&mut l.rig, handle), shown(&mut l.rig, &reads));
				let rig = &mut l.rig;
				let mut probe = |candidate: V3| -> Vec<ContactCapsule> {
					put_back(rig);
					solve_on(rig, &kind, &chain, candidate);
					shown(rig, &reads)
				};
				let p = projector.project(floored, &mut probe, Some(last_good), Some(from));
				put_back(&mut l.rig);
				p
			});
			o.reads = reads;
			match projected {
				Some(p) => {
					if p.depth == 0.0 {
						o.last_good = p.target;
					}
					if p.target != floored && !o.told {
						o.told = true;
						TOLD.with(|t| t.borrow_mut().push(contact_hint()));
					}
					p.target
				}
				None => floored,
			}
		}
		_ => floored,
	};
	CONTACT.with(|c| *c.borrow_mut() = contact);
	out
}

// ---- the bakes: bakeIkDragKey, bakeIkDragRange ----

/// captureRawBase: the raw clip locals of `ids` (chains: their bones' quaternions; FK joints: quaternion and
/// position), read after `apply_raw` posed the clip alone, every node of the rig put back after.
struct RawBase {
	quats: Vec<(String, Vec<Q>)>,
	positions: Vec<(String, V3)>,
}

fn capture_raw_base(id: &str, chains: &[Chain], fk: &[FkJoint], ids: &[String], apply_raw: &mut dyn FnMut()) -> RawBase {
	let held = hold(id);
	apply_raw();
	let base = with_live(id, |l| {
		let mut base = RawBase { quats: Vec::new(), positions: Vec::new() };
		for t in ids {
			if let Some(c) = chains.iter().find(|c| c.track == *t) {
				base.quats.push((t.clone(), c.bones.iter().map(|&b| l.rig.nodes[b].quaternion).collect()));
			} else if let Some(j) = fk.iter().find(|j| j.track == *t) {
				base.quats.push((t.clone(), vec![l.rig.nodes[j.bone].quaternion]));
				base.positions.push((t.clone(), l.rig.nodes[j.bone].position));
			}
		}
		base
	});
	restore(id, held);
	base.unwrap_or(RawBase { quats: Vec::new(), positions: Vec::new() })
}

/// bakeIkDragKey on the live rig: the entry a drag leaves at `frame` for exactly `ids`, delta keys over the raw clip
/// when `apply_raw` poses it.
fn bake_key(id: &str, chains: &[Chain], fk: &[FkJoint], frame: f64, ids: &[String], apply_raw: Option<&mut dyn FnMut()>) -> Option<Vec<(String, TrackKey)>> {
	if ids.is_empty() {
		return None;
	}
	let base = apply_raw.map(|f| capture_raw_base(id, chains, fk, ids, f));
	let mut scratch = IkState::default();
	let base_quats: Option<motion_ik::BaseQuats> = base.as_ref().map(|b| b.quats.iter().map(|(k, q)| (k.clone(), q.iter().map(|x| Some(*x)).collect())).collect());
	with_live(id, |l| motion_ik::ik_bake_keyframe(&l.rig, chains, &mut scratch, frame, fk, Some(ids), None, base_quats.as_ref(), &l.clip))?;
	let mut entry = scratch.keys.into_iter().find(|(f, _)| *f == frame).map(|(_, e)| e)?;
	let Some(base) = base else { return Some(entry) };
	for (t, key) in entry.iter_mut() {
		if chains.iter().any(|c| c.track == *t) || !fk.iter().any(|j| j.track == *t) {
			continue;
		}
		let base_q = base.quats.iter().find(|(k, _)| k == t).and_then(|(_, q)| q.first().copied());
		let base_pos = base.positions.iter().find(|(k, _)| k == t).map(|(_, p)| *p);
		let (Some(base_q), Some(base_pos)) = (base_q, base_pos) else { continue };
		if key.p.is_none() {
			continue;
		}
		key.base_pos = Some(base_pos);
		match key.q.as_ref().and_then(|q| q.first().copied()) {
			Some(q) if angle_to(q, base_q) > 1e-7 => key.base_q = Some(vec![base_q]),
			_ => key.q = None,
		}
	}
	Some(entry)
}

fn entry_tval(entry: &[(String, TrackKey)]) -> TVal {
	TVal::Map(entry.iter().map(|(t, k)| (js::s(t), motion_ik::track_key_tval(k))).collect())
}

fn ids_of(v: &TVal) -> Vec<String> {
	match v {
		TVal::Set(s) | TVal::Arr(s) => s.iter().map(|x| x.str().to_string()).collect(),
		_ => Vec::new(),
	}
}

/// The rig id, chains and FK joints a drag's state names (state.chains, state.fkJoints).
fn parts(chains: &TVal, fk_joints: &TVal) -> Option<(String, Vec<Chain>, Vec<FkJoint>)> {
	let id = id_of(chains).or_else(|| id_of(fk_joints))?;
	with_live(&id, |l| {
		let (c, f) = picked(l, chains, fk_joints);
		(id.clone(), c, f)
	})
}

pub fn bake_ik_drag_key(chains: &TVal, fk_joints: &TVal, frame: f64, ids: &TVal, apply_raw: Option<&mut dyn FnMut(&TVal, f64)>) -> TVal {
	let ids = ids_of(ids);
	let Some((id, c, f)) = parts(chains, fk_joints) else { return TVal::Null };
	let rig = js::obj(vec![("$rig", js::s(&id))]);
	let entry = match apply_raw {
		Some(raw) => {
			let mut pose = || raw(&rig, frame);
			bake_key(&id, &c, &f, frame, &ids, Some(&mut pose))
		}
		None => bake_key(&id, &c, &f, frame, &ids, None),
	};
	entry.map(|e| entry_tval(&e)).unwrap_or(TVal::Null)
}

fn quat_at(v: &TVal, i: usize) -> Option<Q> {
	match v.at(i) {
		TVal::Quat(q) => Some(*q),
		_ => None,
	}
}

/// applyIkDragCorrection: one drag's correction delta (the key captured at the drag frame over its raw base) put on
/// the raw pose of another frame.
fn apply_correction(rig: &mut Rig, chains: &[Chain], fk: &[FkJoint], source: &TVal, base: &RawBase) {
	for (t, key) in js::map_entries(source) {
		let t = t.str();
		if let Some(chain) = chains.iter().find(|c| c.track == t) {
			if let (Some((_, raw)), true) = (base.quats.iter().find(|(k, _)| k == t), key.get("q").truthy()) {
				for (i, &bone) in chain.bones.iter().enumerate() {
					let (Some(r), Some(q), Some(source)) = (raw.get(i).copied(), quat_at(key.get("q"), i), quat_at(key.get("baseQ"), i)) else { continue };
					rig.nodes[bone].quaternion = q_mul(r, q_mul(q_invert(source), q));
				}
			}
			// chainP is an absolute translation payload: a drag correction leaves chain translations to the clip
			motion_ik::update_matrix_world(rig, chain.bones[0]);
			continue;
		}
		let Some(joint) = fk.iter().find(|j| j.track == t) else { continue };
		let raw_q = base.quats.iter().find(|(k, _)| k == t).and_then(|(_, q)| q.first().copied());
		if let (Some(raw_q), Some(q), Some(source)) = (raw_q, quat_at(key.get("q"), 0), quat_at(key.get("baseQ"), 0)) {
			rig.nodes[joint.bone].quaternion = q_mul(raw_q, q_mul(q_invert(source), q));
		}
		let raw_pos = base.positions.iter().find(|(k, _)| k == t).map(|(_, p)| *p);
		if let (Some(raw_pos), TVal::V3(p), TVal::V3(bp)) = (raw_pos, key.get("p"), key.get("basePos")) {
			rig.nodes[joint.bone].position = add(raw_pos, sub(*p, *bp));
		}
		motion_ik::update_matrix_world(rig, joint.bone);
	}
}

/// `{ ...key, correctionRange: { start, end } }` for every key of an entry.
fn with_range(entry: &TVal, start: f64, end: f64) -> TVal {
	let range = js::obj(vec![("start", js::n(start)), ("end", js::n(end))]);
	TVal::Map(
		js::map_entries(entry)
			.iter()
			.map(|(t, k)| {
				let mut k = match k {
					TVal::Obj(f) | TVal::Inst(_, f) => TVal::Obj(f.clone()),
					_ => TVal::Obj(Vec::new()),
				};
				js::set(&mut k, "correctionRange", range.clone());
				(t.clone(), k)
			})
			.collect(),
	)
}

pub fn bake_ik_drag_range(chains: &TVal, fk_joints: &TVal, source: &TVal, start: f64, end: f64, ids: &TVal, apply_raw: &mut dyn FnMut(&TVal, f64)) -> TVal {
	let ids = ids_of(ids);
	let mut frames = vec![math::round(start)];
	let last = math::round(end);
	if !frames.contains(&last) {
		frames.push(last);
	}
	frames.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
	let (first, last) = (frames[0], *frames.last().unwrap());
	let Some((id, c, f)) = parts(chains, fk_joints) else {
		return TVal::Map(frames.iter().map(|fr| (js::n(*fr), if source.truthy() { with_range(source, first, last) } else { TVal::Null })).collect());
	};
	let rig = js::obj(vec![("$rig", js::s(&id))]);
	let held = hold(&id);
	let mut out = Vec::new();
	for frame in frames {
		let mut apply_frame = || apply_raw(&rig, frame);
		let base = capture_raw_base(&id, &c, &f, &ids, &mut apply_frame);
		apply_frame();
		with_live(&id, |l| apply_correction(&mut l.rig, &c, &f, source, &base));
		let entry = bake_key(&id, &c, &f, frame, &ids, Some(&mut apply_frame));
		out.push((js::n(frame), entry.map(|e| with_range(&entry_tval(&e), first, last)).unwrap_or(TVal::Null)));
	}
	restore(&id, held);
	TVal::Map(out)
}

// ---- Fix mode: the island a drag over a take leaves (domains/motion/fix-islands.js bakeFixIsland) ----

/// What bakeFixIsland reads and writes of the Studio, over the kernel's motion domain.
struct FixOver<'a> {
	m: &'a mut Motion,
	take: TVal,
}

impl FixHost for FixOver<'_> {
	fn fix_mode_on(&mut self) -> bool {
		fix_mode()
	}
	fn active_character(&mut self) -> TVal {
		self.m.domain.host.active_char_id().map(|s| js::s(&s)).unwrap_or(TVal::Undef)
	}
	fn bake_ik_drag_key(&mut self, frame: f64, ids: &TVal) -> TVal {
		let state = self.m.domain.live_ik();
		let active = self.m.domain.host.active_char_id().unwrap_or_default();
		let (take, host) = (&self.take, &mut self.m.domain.host);
		let mut raw = |_rig: &TVal, at: f64| host.pose_member_at_frame(&active, Some(take), None, at, None);
		bake_ik_drag_key(state.get("chains"), state.get("fkJoints"), frame, ids, Some(&mut raw))
	}
	fn layer(&mut self, character_id: &TVal) -> TVal {
		self.m.domain.layer(character_id.str())
	}
	fn keys(&mut self, character_id: &TVal) -> TVal {
		let row = self.m.domain.layer(character_id.str());
		self.m.domain.lanes.decode_motion_keys(row.get("ikKeys"))
	}
	fn motion_frames(&mut self, character_id: &TVal) -> Option<f64> {
		self.m.domain.motion_for(character_id.str()).map(|t| t.get("frames").num())
	}
	fn set_keys(&mut self, character_id: &TVal, keys: TVal, preimage: &TVal) -> Res<()> {
		let id = character_id.str().to_string();
		let thrown = |e: crate::m::domains_motion::ProtocolError| crate::trace::Thrown { name: "StudioProtocolError".into(), message: e.message, code: Some(e.code) };
		let pre = preimage.truthy().then(|| vec![(id.clone(), preimage.clone())]);
		let session = self.m.domain.begin_action(pre).map_err(thrown)?;
		match self.m.domain.run_in(session, |d| d.set_keys(&id, &keys)) {
			Ok(()) => self.m.domain.commit_action(session).map(|_| ()).map_err(thrown),
			Err(e) => {
				self.m.domain.cancel_action(session);
				Err(thrown(e))
			}
		}
	}
	// the session's host keeps what is told (bind/rest.rs notify): one toast, told once
	fn notify(&mut self, text: String) {
		self.m.domain.host.notify(&text);
	}
}

/// The fix rows' edits (bind/fix_rows.rs: moveFixKey, removeFixKey, addRestKey) on the kernel's motion domain, through
/// the host bakeFixIsland uses (no take: those edits bake nothing).
pub fn with_fix_host<T>(m: &mut Motion, f: impl FnOnce(&mut dyn FixHost) -> T) -> T {
	let mut host = FixOver { m, take: TVal::Null };
	f(&mut host)
}

/// bakeFixIsland({ appContext, owner, motion, drag, preimage }): true when Fix mode took the drag.
pub fn bake_fix_island(m: &mut Motion, take: &Arc<TVal>, drag: &TVal, preimage: &TVal) -> bool {
	let take = (**take).clone();
	let mut host = FixOver { m, take: take.clone() };
	match bake_fix_island_with(&mut host, &take, drag, preimage) {
		Ok(b) => b,
		Err(t) => panic!("{}", t.message),
	}
}
