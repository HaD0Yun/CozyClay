//! Port of `src/motion/ik-drag.js` (278 lines at 7ce50923), lane pose-drag: the bookkeeping of a manual IK drag over
//! a loaded motion. A drag keys ONLY the parts it wrote, as DELTA keys over the raw clip pose at the drag frame.
//!
//! The pose is the JS's (`chains`, `fkJoints` as trace values, src/m/motion_range_pin.rs); the drag record is a Rust
//! struct (`DragRecord`) because its contact side holds what the JS keeps in closures (the limb's capsule reads,
//! the page's notify). The page's callbacks (`open`, `applyRaw`, `write`, `notify`) are Rust closures. Calls into
//! other lanes go through `callee` / `callee_mut` (motion_range_pin.rs).
use crate::m::motion3_qa_checks::allowance;
use crate::m::motion_collision_blockers as blockers_mod;
use crate::m::motion_contact_project as contact_mod;
use crate::m::motion_fix_collisions as capsules_mod;
use crate::m::motion_range_pin::{
	bones, bones_mut, callee, ik_bake_keyframe, ik_clamp_target_to_floor, ik_create_ik_state, ik_solve_ik_exact, ik_solve_mid_joint, ik_touch, js_string, map_get, map_get_mut, node_p, node_q, node_world_pos, obj_set, set_node_p, set_node_q, ApplyFrame,
};
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use cc_doc::math;
use cc_view::scene::three_object::{add, q_invert, q_mul, sub};

/// motion/ik.js MID_TRACKS (pose-ik's table; the drag reads only which chain a mid handle bends).
const MID_TRACKS: [(&str, &str); 4] = [("leftElbow", "leftHand"), ("rightElbow", "rightHand"), ("leftKnee", "leftFoot"), ("rightKnee", "rightFoot")];

/// Studio capsule id -> the motion3 QA part an allow entry names (qa/geometry.js CAPSULES).
const QA_PART: [(&str, &str); 6] = [("UpperArm", "uarm"), ("ForeArm", "farm"), ("Hand", "hand"), ("Thigh", "thigh"), ("Shin", "shin"), ("Foot", "foot")];

/// Told once per drag, the first time the projection moves the handle (locale.js ko: English, Korean, Chinese). The
/// page's `notify` gets all three and shows the one of its locale, as ko() picks it.
pub const CONTACT_HINT: [&str; 3] = [
	"Stopped at the other character's body. Hold Alt while dragging to pass through",
	"다른 인물의 몸에 닿아 멈췄어요. Alt를 누른 채 드래그하면 통과해요",
	"已停在另一个角色的身体上。按住 Alt 拖动即可穿过",
];

/// `qaPart(capsuleId)`: `leftUpperArm` -> `uarm_l` (`/^(left|right)(\w+)$/`); any other id unchanged.
pub fn qa_part(capsule_id: &str) -> String {
	for side in ["left", "right"] {
		if let Some(part) = capsule_id.strip_prefix(side) {
			if !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
				let name = QA_PART.iter().find(|(k, _)| *k == part).map(|(_, v)| *v).unwrap_or(part);
				return format!("{name}_{}", &side[..1]);
			}
		}
	}
	capsule_id.to_string()
}

/// The person allowance a drag's contact projector reads (openDragContact's allowFor): the take's allow entries for
/// this limb part against `person:<character of the blocker>`.
pub fn drag_allowance(allow: &TVal, probe_id: &str, blocker_id: &str) -> TVal {
	let person = callee("motion/collision-blockers.js#blockerCharacterId", || blockers_mod::blocker_character_id(blocker_id), |v| v);
	allowance(allow, &qa_part(probe_id), &format!("person:{}", js_string(&person)))
}

/// One capsule of the dragged limb as the contact side reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct CapsuleRead {
	pub id: TVal,
	pub start: TVal,
	pub end: TVal,
	pub radius: TVal,
	pub a: V3,
	pub b: V3,
}

/// The contact side of a drag, built once when it opens (openDragContact).
pub struct DragContact {
	pub projector: TVal,
	/// This event's starting locals (set by clampDragTarget).
	pub pose: Option<Vec<Q>>,
	pub reads: Vec<CapsuleRead>,
	pub handle: TVal,
	pub last_good: V3,
	pub notify: Option<Box<dyn FnMut(&[&'static str; 3])>>,
	pub told: bool,
	pub allow: TVal,
}

/// `record.contact`: not opened yet (undefined), none (null: no other character, no capsules), or open.
pub enum Contact {
	Unopened,
	None,
	Open(Box<DragContact>),
	/// An open contact read back from a recording: its fields as the JS held them, without the closures behind them.
	Recorded(TVal),
}

/// The record of the drag in progress (ikDragRecord): its frame, the ids it wrote (a Set, insertion order), its
/// contact side, and the fields the page adds (characterId), kept as they are.
pub struct DragRecord {
	pub frame: f64,
	pub ids: Vec<String>,
	pub contact: Contact,
	pub extra: Vec<(String, TVal)>,
}

/// What `open()` answers: `{ rigs, activeId, cast, allow, notify }`.
pub struct DragOpen {
	pub rigs: TVal,
	pub active_id: TVal,
	pub cast: TVal,
	pub allow: TVal,
	pub notify: Option<Box<dyn FnMut(&[&'static str; 3])>>,
}

/// `ikDragRecord(current, frame)`: the record for the drag in progress. A record opens on the first solve and closes
/// on drag end; one left on another frame is stale and resets.
pub fn ik_drag_record(current: Option<DragRecord>, frame: f64) -> DragRecord {
	match current {
		Some(r) if r.frame == frame => r,
		_ => DragRecord { frame, ids: Vec::new(), contact: Contact::Unopened, extra: Vec::new() },
	}
}

/// `solveDragTarget(kind, chain, target)`: the solve a chain or mid drag applies toward its handle (a chain solves
/// with exactHinge).
pub fn solve_drag_target(kind: &str, chain: &mut TVal, target: V3) -> TVal {
	if kind == "mid" {
		ik_solve_mid_joint(chain, target);
	} else {
		ik_solve_ik_exact(chain, target);
	}
	TVal::Undef
}

fn mid_chain(track_id: &str) -> Option<&'static str> {
	MID_TRACKS.iter().find(|(id, _)| *id == track_id).map(|(_, c)| *c)
}

fn open_drag_contact(kind: &str, chain: &TVal, open: DragOpen) -> Contact {
	let opts = TVal::Obj(vec![("characterIds".into(), open.cast.clone())]);
	let blockers = callee("motion/collision-blockers.js#characterBlockers", || blockers_mod::character_blockers(&open.rigs, open.active_id.str(), &opts), |v| v);
	let has_blockers = matches!(&blockers, TVal::Arr(b) if !b.is_empty());
	let own = if has_blockers { callee("motion/fix-collisions.js#buildCollisionCapsules", || capsules_mod::build_collision_capsules(chain.get("rig"), &TVal::Undef), |v| v) } else { TVal::Null };
	if !own.truthy() {
		return Contact::None;
	}
	let track_id = chain.get("track").get("id");
	let capsules: Vec<&TVal> = match &own {
		TVal::Map(e) => e.iter().map(|(_, c)| c).collect(),
		_ => Vec::new(),
	};
	let reads: Vec<CapsuleRead> = capsules
		.into_iter()
		.filter(|c| {
			let def = c.get("def");
			def.get("movable").get("chain") == track_id && !def.get("handId").truthy() && !def.get("optional").truthy()
		})
		.map(|c| {
			let b = c.get("bones");
			let start = b.at(0).clone();
			let end = if b.at(1).is_nullish() { start.clone() } else { b.at(1).clone() };
			CapsuleRead { id: c.get("def").get("id").clone(), start, end, radius: c.get("radius").clone(), a: trace::v3(c.get("a")), b: trace::v3(c.get("b")) }
		})
		.collect();
	let arg = TVal::Obj(vec![("blockers".into(), blockers), ("allow".into(), TVal::Fn("allowFor".into()))]);
	let projector = callee("motion/contact-project.js#createContactProjector", || contact_mod::create_contact_projector(&arg), |v| v);
	let handle = bones(chain).get(if kind == "mid" { 1 } else { 2 }).cloned().unwrap_or(TVal::Undef);
	let last_good = node_world_pos(&handle);
	Contact::Open(Box::new(DragContact { projector, pose: None, reads, handle, last_good, notify: open.notify, told: false, allow: open.allow }))
}

fn restore_pose(chain: &mut TVal, pose: &[Q]) {
	if let Some(b) = bones_mut(chain) {
		for (bone, q) in b.iter_mut().zip(pose) {
			set_node_q(bone, *q);
		}
	}
}

/// The limb's capsules as they stand (contact.shown).
fn shown(reads: &mut [CapsuleRead]) -> Vec<CapsuleRead> {
	for r in reads.iter_mut() {
		r.a = node_world_pos(&r.start);
		r.b = node_world_pos(&r.end);
	}
	reads.to_vec()
}

/// contact.projector.project(target, probe, lastGood, from): motion/contact-project.js (pose-collide). Its projector
/// is a closure over the blockers; until pose-collide gives it a callable form the drag's contact path waits on it.
fn project(projector: &TVal, target: V3, probe: &mut dyn FnMut(V3) -> Vec<CapsuleRead>, last_good: V3, from: (V3, Vec<CapsuleRead>)) -> (V3, f64) {
	let _ = (projector, target, probe, last_good, from);
	todo!("motion/contact-project.js project (pose-collide): a callable contact projector")
}

/// What clampDragTarget reads (its one argument in the JS).
pub struct ClampDrag<'a> {
	pub kind: &'a str,
	pub track_id: &'a str,
	pub target_world: V3,
	pub body_contact: bool,
	pub chains: &'a mut TVal,
	pub record: Option<&'a mut DragRecord>,
	pub open: Option<&'a mut dyn FnMut() -> DragOpen>,
	pub bypass: bool,
}

/// `clampDragTarget({ kind, trackId, targetWorld, bodyContact, chains, record, open, bypass })`: where a chain or
/// mid drag may put its handle: on the floor with Body contact, then out of the other characters. `open()` is read
/// once, on the first event of the drag (the record keeps its result); `bypass` (Alt held) skips the projection.
pub fn clamp_drag_target(a: ClampDrag) -> V3 {
	let ClampDrag { kind, track_id, target_world, body_contact, chains, record, open, bypass } = a;
	let key = if kind == "mid" { mid_chain(track_id).map(str::to_string) } else { Some(track_id.to_string()) };
	let chain_key = key.filter(|k| map_get(chains, k).is_some());
	let heights = {
		let own = chain_key.as_ref().and_then(|k| map_get(chains, k)).map(|c| c.get("contactHeights").clone()).unwrap_or(TVal::Undef);
		if own.is_nullish() {
			match &*chains {
				TVal::Map(e) => e.first().map(|(_, c)| c.get("contactHeights").clone()).unwrap_or(TVal::Undef),
				_ => TVal::Undef,
			}
		} else {
			own
		}
	};
	let floored = if body_contact { ik_clamp_target_to_floor(track_id, target_world, 0.0, &heights) } else { target_world };
	let (Some(chain_key), Some(record), Some(open)) = (chain_key, record, open) else { return floored };
	if kind != "chain" && kind != "mid" {
		return floored;
	}
	if matches!(record.contact, Contact::Unopened) {
		let opened = open();
		record.contact = open_drag_contact(kind, map_get(chains, &chain_key).unwrap(), opened);
	}
	if bypass || matches!(record.contact, Contact::None) {
		return floored;
	}
	let Contact::Open(contact) = &mut record.contact else { todo!("a contact read back from a recording has no projector to call") };
	// every probe starts from this event's pose, and the limb goes back to it
	let pose: Vec<Q> = bones(map_get(chains, &chain_key).unwrap()).iter().map(node_q).collect();
	contact.pose = Some(pose.clone());
	// the sweep starts from the limb as displayed, not from a re-solve toward lastGood
	let from = (node_world_pos(&contact.handle), shown(&mut contact.reads));
	let (target, depth) = {
		let DragContact { projector, reads, last_good, .. } = &mut **contact;
		let mut probe = |candidate: V3| -> Vec<CapsuleRead> {
			let chain = map_get_mut(chains, &chain_key).unwrap();
			restore_pose(chain, &pose);
			solve_drag_target(kind, chain, candidate);
			shown(reads)
		};
		project(projector, floored, &mut probe, *last_good, from)
	};
	restore_pose(map_get_mut(chains, &chain_key).unwrap(), &pose);
	if depth == 0.0 {
		contact.last_good = target;
	}
	if target != floored && !contact.told {
		contact.told = true;
		if let Some(notify) = contact.notify.as_mut() {
			notify(&CONTACT_HINT);
		}
	}
	target
}

/// `ikDragTouch(ikState, record, id)`: mark `id` as written by this drag and touch it into the live layer.
pub fn ik_drag_touch(ik_state: &mut TVal, record: Option<&mut DragRecord>, id: &str) {
	ik_touch(ik_state, id);
	if let Some(r) = record {
		if !r.ids.iter().any(|x| x == id) {
			r.ids.push(id.to_string());
		}
	}
}

/// `chainsChangedBy(chains, write)`: run `write` and answer the chain ids whose bone locals it changed.
pub fn chains_changed_by(chains: &mut TVal, write: &mut dyn FnMut(&mut TVal)) -> TVal {
	let snapshot = |chains: &TVal| -> Vec<(TVal, Vec<(Q, V3)>)> {
		match chains {
			TVal::Map(e) => e.iter().map(|(id, c)| (id.clone(), bones(c).iter().map(|b| (node_q(b), node_p(b))).collect())).collect(),
			_ => Vec::new(),
		}
	};
	let before = snapshot(chains);
	write(chains);
	let after = snapshot(chains);
	let changed = after
		.into_iter()
		.filter(|(id, now)| {
			let saved = before.iter().find(|(k, _)| k == id).map(|(_, s)| s.as_slice()).unwrap_or(&[]);
			// three.js equals: exact components (a NaN never equals)
			now.iter().enumerate().any(|(i, (q, p))| saved.get(i).map_or(true, |(sq, sp)| q.iter().zip(sq).any(|(x, y)| x != y) || p.iter().zip(sp).any(|(x, y)| x != y)))
		})
		.map(|(id, _)| id)
		.collect();
	TVal::Arr(changed)
}

/// The raw clip locals of `ids` read without disturbing the live pose: snapshot, let `applyRaw` pose the clip
/// alone, read chain quaternions and FK joint quaternion + position, put every node back.
struct RawBase {
	quats: Vec<(String, Vec<Q>)>,
	positions: Vec<(String, V3)>,
}

fn capture_raw_base(chains: &mut TVal, fk_joints: &mut TVal, ids: &[String], apply_raw: &mut dyn FnMut(&mut TVal, &mut TVal, f64), frame: f64) -> RawBase {
	let held = (chains.clone(), fk_joints.clone());
	let mut base = RawBase { quats: Vec::new(), positions: Vec::new() };
	apply_raw(chains, fk_joints, frame);
	for id in ids {
		if let Some(chain) = map_get(chains, id) {
			base.quats.push((id.clone(), bones(chain).iter().map(node_q).collect()));
		} else if let Some(joint) = map_get(fk_joints, id) {
			base.quats.push((id.clone(), vec![node_q(joint.get("bone"))]));
			base.positions.push((id.clone(), node_p(joint.get("bone"))));
		}
	}
	*chains = held.0;
	*fk_joints = held.1;
	base
}

/// Quaternion.angleTo: 2 acos(|clamp(dot, -1, 1)|), acos as the workspace writes it (cc-view three_math: atan2 of
/// sqrt((1 - x)(1 + x)), exact in 1 - x near 1, where the 1e-7 test reads it).
pub(crate) fn angle_to(a: Q, b: Q) -> f64 {
	let d = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]).clamp(-1.0, 1.0).abs();
	2.0 * cc_view::camera::three_math::acos(d)
}

fn has(m: &TVal, id: &str) -> bool {
	map_get(m, id).is_some()
}

/// `bakeIkDragKey(chains, fkJoints, frame, ids, applyRaw)`: the key entry (Map track -> key) a drag leaves at
/// `frame` for exactly `ids`. With `applyRaw` every entry is a delta key over the raw clip: chains carry baseQ, FK
/// joints carry baseQ + basePos, and a joint whose rotation matches the clip is stored translation-only. Null when
/// nothing was keyed.
pub fn bake_ik_drag_key(chains: &mut TVal, fk_joints: &mut TVal, frame: f64, ids: &[String], apply_raw: Option<&mut dyn FnMut(&mut TVal, &mut TVal, f64)>) -> TVal {
	if ids.is_empty() {
		return TVal::Null;
	}
	let rig = match &*chains {
		TVal::Map(e) => e.first().map(|(_, c)| c.get("rig").truthy()).unwrap_or(false),
		_ => false,
	};
	let base = match apply_raw {
		Some(f) if rig => Some(capture_raw_base(chains, fk_joints, ids, f, frame)),
		_ => None,
	};
	let mut scratch = ik_create_ik_state();
	let only = TVal::Arr(ids.iter().map(|s| TVal::Str(s.clone())).collect());
	let base_quats = match &base {
		Some(b) => TVal::Map(b.quats.iter().map(|(id, q)| (TVal::Str(id.clone()), TVal::Arr(q.iter().map(|x| TVal::Quat(*x)).collect()))).collect()),
		None => TVal::Null,
	};
	let fk = fk_joints.clone();
	ik_bake_keyframe(chains, &mut scratch, frame, &fk, &only, &TVal::Null, &base_quats);
	let entry = match scratch.get("keys") {
		TVal::Map(e) => e.iter().find(|(f, _)| *f == TVal::Num(frame)).map(|(_, v)| v.clone()),
		_ => None,
	};
	let (Some(mut entry), Some(base)) = (entry.clone(), base) else { return entry.unwrap_or(TVal::Null) };
	if let TVal::Map(keys) = &mut entry {
		for (id, key) in keys.iter_mut() {
			let id = id.str();
			if has(chains, id) || !has(fk_joints, id) {
				continue;
			}
			let base_q = base.quats.iter().find(|(k, _)| k == id).and_then(|(_, q)| q.first().copied());
			let base_pos = base.positions.iter().find(|(k, _)| k == id).map(|(_, p)| *p);
			let (Some(base_q), Some(base_pos)) = (base_q, base_pos) else { continue };
			if !key.get("p").truthy() {
				continue;
			}
			obj_set(key, "basePos", TVal::V3(base_pos));
			match key.get("q").at(0) {
				TVal::Quat(q) if angle_to(*q, base_q) > 1e-7 => obj_set(key, "baseQ", TVal::Arr(vec![TVal::Quat(base_q)])),
				_ => obj_set(key, "q", TVal::Null),
			}
		}
	}
	entry
}

fn quat_at(v: &TVal, i: usize) -> Option<Q> {
	match v.at(i) {
		TVal::Quat(q) => Some(*q),
		_ => None,
	}
}

/// Apply one drag's correction delta to a raw pose: the source key was captured at the drag frame, `base` belongs
/// to another raw frame.
fn apply_ik_drag_correction(chains: &mut TVal, fk_joints: &mut TVal, source_entry: &TVal, base: &RawBase) {
	let TVal::Map(entries) = source_entry else { return };
	for (id, key) in entries {
		let id = id.str();
		if let Some(chain) = map_get_mut(chains, id) {
			let raw = base.quats.iter().find(|(k, _)| k == id).map(|(_, q)| q.clone());
			if let (Some(raw), true) = (raw, key.get("q").truthy()) {
				if let Some(b) = bones_mut(chain) {
					for (i, bone) in b.iter_mut().enumerate() {
						let (Some(r), Some(q)) = (raw.get(i).copied(), quat_at(key.get("q"), i)) else { continue };
						let Some(source) = quat_at(key.get("baseQ"), i) else { continue };
						let delta = q_mul(q_invert(source), q);
						set_node_q(bone, q_mul(r, delta));
					}
				}
			}
			// chainP is an absolute translation payload: a drag correction leaves chain translations to the clip
			continue;
		}
		let Some(joint) = map_get_mut(fk_joints, id) else { continue };
		let raw_q = base.quats.iter().find(|(k, _)| k == id).and_then(|(_, q)| q.first().copied());
		if let (Some(raw_q), Some(q)) = (raw_q, quat_at(key.get("q"), 0)) {
			if let Some(source) = quat_at(key.get("baseQ"), 0) {
				let delta = q_mul(q_invert(source), q);
				if let Some(bone) = crate::m::motion_range_pin::obj_get_mut(joint, "bone") {
					set_node_q(bone, q_mul(raw_q, delta));
				}
			}
		}
		let raw_pos = base.positions.iter().find(|(k, _)| k == id).map(|(_, p)| *p);
		if let (Some(raw_pos), TVal::V3(p), TVal::V3(bp)) = (raw_pos, key.get("p"), key.get("basePos")) {
			if let Some(bone) = crate::m::motion_range_pin::obj_get_mut(joint, "bone") {
				set_node_p(bone, add(raw_pos, sub(*p, *bp)));
			}
		}
	}
}

/// `{ ...key, correctionRange: { start, end } }` for every key of an entry.
fn with_range(entry: &TVal, start: f64, end: f64) -> TVal {
	let range = TVal::Obj(vec![("start".into(), TVal::Num(start)), ("end".into(), TVal::Num(end))]);
	match entry {
		TVal::Map(e) => TVal::Map(
			e.iter()
				.map(|(id, k)| {
					let mut k = match k {
						TVal::Obj(f) | TVal::Inst(_, f) => TVal::Obj(f.clone()), // a spread copies own fields into a plain object
						_ => TVal::Obj(Vec::new()),
					};
					obj_set(&mut k, "correctionRange", range.clone());
					(id.clone(), k)
				})
				.collect(),
		),
		_ => TVal::Null,
	}
}

/// `bakeIkDragRange(chains, fkJoints, sourceEntry, startFrame, endFrame, ids, applyRaw)`: bake the captured drag
/// correction at the inclusive range boundaries (Map frame -> entry or null).
pub fn bake_ik_drag_range(chains: &mut TVal, fk_joints: &mut TVal, source_entry: &TVal, start_frame: f64, end_frame: f64, ids: &[String], apply_raw: Option<ApplyFrame>) -> TVal {
	let mut frames = vec![math::round(start_frame)];
	let end = math::round(end_frame);
	if !frames.contains(&end) {
		frames.push(end);
	}
	frames.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
	let rig = match &*chains {
		TVal::Map(e) => e.first().map(|(_, c)| c.get("rig").truthy()).unwrap_or(false),
		_ => false,
	};
	let held = (chains.clone(), fk_joints.clone());
	let (first, last) = (frames[0], *frames.last().unwrap());
	let mut result: Vec<(TVal, TVal)> = Vec::new();
	let mut apply_raw = apply_raw;
	for frame in frames {
		let entry = match apply_raw.as_mut() {
			Some(raw) if rig => {
				let mut apply_frame = |c: &mut TVal, f: &mut TVal, _: f64| raw(c, f, frame);
				let base = capture_raw_base(chains, fk_joints, ids, &mut apply_frame, f64::NAN);
				apply_frame(chains, fk_joints, frame);
				apply_ik_drag_correction(chains, fk_joints, source_entry, &base);
				let e = bake_ik_drag_key(chains, fk_joints, frame, ids, Some(&mut apply_frame));
				if e.truthy() { with_range(&e, first, last) } else { TVal::Null }
			}
			_ => {
				if source_entry.truthy() {
					with_range(source_entry, first, last)
				} else {
					TVal::Null
				}
			}
		};
		result.push((TVal::Num(frame), entry));
	}
	*chains = held.0;
	*fk_joints = held.1;
	TVal::Map(result)
}

// ---- the record as a trace value, and the adapters ----

impl DragRecord {
	/// A traced record (`{ frame, ids: Set, contact?, ...page fields }`); None for a nullish one.
	pub fn from_tval(v: &TVal) -> Option<DragRecord> {
		let TVal::Obj(fields) = v else { return None };
		let ids = match v.get("ids") {
			TVal::Set(s) => s.iter().map(|x| x.str().to_string()).collect(),
			_ => Vec::new(),
		};
		let contact = match v.get("contact") {
			TVal::Undef => Contact::Unopened,
			TVal::Null => Contact::None,
			c => Contact::Recorded(c.clone()),
		};
		let extra = fields.iter().filter(|(k, _)| !matches!(k.as_str(), "frame" | "ids" | "contact")).cloned().collect();
		Some(DragRecord { frame: v.get("frame").num(), ids, contact, extra })
	}
	/// The record as the JS holds it.
	pub fn to_tval(&self) -> TVal {
		let mut f = vec![("frame".to_string(), TVal::Num(self.frame)), ("ids".to_string(), TVal::Set(self.ids.iter().map(|s| TVal::Str(s.clone())).collect()))];
		f.extend(self.extra.iter().cloned());
		match &self.contact {
			Contact::Unopened => {}
			Contact::None => f.push(("contact".into(), TVal::Null)),
			Contact::Recorded(c) => f.push(("contact".into(), c.clone())),
			Contact::Open(c) => {
				let mut o = vec![
					("projector".to_string(), c.projector.clone()),
					("pose".to_string(), c.pose.as_ref().map(|p| TVal::Arr(p.iter().map(|q| TVal::Quat(*q)).collect())).unwrap_or(TVal::Null)),
					("probe".to_string(), TVal::Fn("probe".into())),
					("shown".to_string(), TVal::Fn("shown".into())),
					("handle".to_string(), c.handle.clone()),
					("lastGood".to_string(), TVal::V3(c.last_good)),
					("notify".to_string(), if c.notify.is_some() { TVal::Fn("notify".into()) } else { TVal::Null }),
				];
				if c.told {
					o.push(("told".into(), TVal::Bool(true)));
				}
				f.push(("contact".into(), TVal::Obj(o)));
			}
		}
		TVal::Obj(f)
	}
}

fn ids_of(v: &TVal) -> Vec<String> {
	match v {
		TVal::Set(s) | TVal::Arr(s) => s.iter().map(|x| x.str().to_string()).collect(),
		_ => Vec::new(),
	}
}

/// The page's applyRaw poses the rig from the take's raw clip: inside a trace check its effect is not in the
/// recording, so a sample that bakes over it is checked by pose-bind's session replay.
fn traced_apply_raw(_: &mut TVal, _: &mut TVal, _: f64) {
	todo!("the page's applyRaw (a take's raw pose): replayed by pose-bind's sessions")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("ikDragRecord", |c: &mut Call| -> Res<TVal> {
		let current = if c.arg(0).truthy() { DragRecord::from_tval(c.arg(0)) } else { None };
		Ok(ik_drag_record(current, trace::num(c.arg(1))).to_tval())
	}),
	("solveDragTarget", |c: &mut Call| -> Res<TVal> {
		let (kind, target) = (trace::string(c.arg(0)).to_string(), trace::v3(c.arg(2)));
		Ok(solve_drag_target(&kind, &mut c.args[1], target))
	}),
	("clampDragTarget", |c: &mut Call| -> Res<TVal> {
		let a = c.arg(0).clone();
		let mut chains = a.get("chains").clone();
		let mut record = if a.get("record").truthy() { DragRecord::from_tval(a.get("record")) } else { None };
		let mut open = || DragOpen { rigs: TVal::Undef, active_id: TVal::Undef, cast: TVal::Null, allow: TVal::Null, notify: Some(Box::new(|_: &[&'static str; 3]| {})) };
		let open_ref: Option<&mut dyn FnMut() -> DragOpen> = if a.get("open").truthy() { Some(&mut open) } else { None };
		let out = clamp_drag_target(ClampDrag {
			kind: a.get("kind").str(),
			track_id: a.get("trackId").str(),
			target_world: trace::v3(a.get("targetWorld")),
			body_contact: a.get("bodyContact").truthy(),
			chains: &mut chains,
			record: record.as_mut(),
			open: open_ref,
			bypass: a.get("bypass").truthy(),
		});
		let a0 = &mut c.args[0];
		obj_set(a0, "chains", chains);
		if let Some(r) = record {
			obj_set(a0, "record", r.to_tval());
		}
		Ok(TVal::V3(out))
	}),
	("ikDragTouch", |c: &mut Call| -> Res<TVal> {
		let id = trace::string(c.arg(2)).to_string();
		let mut record = DragRecord::from_tval(c.arg(1));
		ik_drag_touch(&mut c.args[0], record.as_mut(), &id);
		if let Some(r) = record {
			c.args[1] = r.to_tval();
		}
		Ok(TVal::Undef)
	}),
	("chainsChangedBy", |c: &mut Call| -> Res<TVal> {
		// the page's write runs applyBodyContact: its recorded answer says whether anything moved; a write that moved
		// bones needs pose-ik's port to replay
		let mut write = |_: &mut TVal| match trace::answer("motion/ik.js#applyBodyContact") {
			Some(TVal::Bool(false)) | None => {}
			Some(_) => todo!("motion/ik.js applyBodyContact moved bones (pose-ik)"),
		};
		Ok(chains_changed_by(&mut c.args[0], &mut write))
	}),
	("bakeIkDragKey", |c: &mut Call| -> Res<TVal> {
		let (frame, ids) = (trace::num(c.arg(2)), ids_of(c.arg(3)));
		let mut raw = traced_apply_raw;
		let apply: Option<&mut dyn FnMut(&mut TVal, &mut TVal, f64)> = if c.arg(4).truthy() { Some(&mut raw) } else { None };
		let (mut chains, mut fk) = (c.arg(0).clone(), c.arg(1).clone());
		let out = bake_ik_drag_key(&mut chains, &mut fk, frame, &ids, apply);
		c.args[0] = chains;
		c.args[1] = fk;
		Ok(out)
	}),
	("bakeIkDragRange", |c: &mut Call| -> Res<TVal> {
		let (start, end, ids) = (trace::num(c.arg(3)), trace::num(c.arg(4)), ids_of(c.arg(5)));
		let source = c.arg(2).clone();
		let mut raw = traced_apply_raw;
		let apply: Option<ApplyFrame> = if c.arg(6).truthy() { Some(&mut raw) } else { None };
		let (mut chains, mut fk) = (c.arg(0).clone(), c.arg(1).clone());
		let out = bake_ik_drag_range(&mut chains, &mut fk, &source, start, end, &ids, apply);
		c.args[0] = chains;
		c.args[1] = fk;
		Ok(out)
	}),
];

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn qa_parts() {
		assert_eq!(qa_part("leftUpperArm"), "uarm_l");
		assert_eq!(qa_part("rightShin"), "shin_r");
		assert_eq!(qa_part("rightPinky"), "Pinky_r");
		assert_eq!(qa_part("torso"), "torso");
	}
	#[test]
	fn record_resets_on_another_frame() {
		let r = ik_drag_record(None, 4.0);
		assert_eq!((r.frame, r.ids.len()), (4.0, 0));
		let mut r = ik_drag_record(Some(r), 4.0);
		r.ids.push("hips".into());
		assert_eq!(ik_drag_record(Some(r), 5.0).ids.len(), 0);
	}
}
