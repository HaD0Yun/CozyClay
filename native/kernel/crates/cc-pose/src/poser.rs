//! Auto Pose's own arithmetic before and after the network: port of `src/poser/encode.js` (which effector lists are
//! allowed, the floor shift, the network's inputs), `src/poser/handles.js` (the handle set, sends to effectors, the
//! sends of one drag), `src/poser/ui/handle-state.js` (each handle's state as pure data) and the 3x3 helpers of
//! `src/poser/mat3.js` they read. What the network's answer becomes on the rig is `m/poser_ui_rig_bridge.rs`. The
//! network itself (onnxruntime-web, its model download and cache) stays JS: `src/poser/ort-web.js`, `network.js`,
//! `model-source.js`, `ui/model-host.js`.
//!
//! Frames: positions and look-at points in the poser world frame (metres, Y up, the character faces +Z, its left is
//! +X); a rotation is the joint's global rotation relative to rest, as 6D (columns 0 and 1) or a flat row-major 3x3.

/// encode.js EFFECTOR.
pub const POSITION: u8 = 0;
pub const ROTATION: u8 = 1;
pub const LOOK_AT: u8 = 2;
const MAX_EFFECTORS: usize = 20;
pub const DEFAULT_TOL: f64 = 0.005;
/// Joints that take no effector at all, and joints that take turns but no place.
const NO_EFFECTOR: [i64; 12] = [5, 7, 8, 9, 11, 14, 15, 17, 20, 21, 22, 26];
const NO_POSITION: [i64; 4] = [1, 2, 10, 16];
const HEAD: i64 = 6;
/// Standing heights (metres) that decide how far to lift a body held in the air; another joint stands at 0.9.
const STAND: [(i64, f64); 14] = [(0, 0.95), (1, 1.15), (2, 1.25), (6, 1.6), (13, 0.8), (19, 0.8), (12, 1.05), (18, 1.05), (22, 0.5), (26, 0.5), (24, 0.08), (28, 0.08), (25, 0.03), (29, 0.03)];

/// An effector `{ joint, type, target?, rot6d?, aim?, tol? }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Effector {
	pub joint: f64,
	pub kind: f64,
	pub target: Option<[f64; 3]>,
	pub rot6d: Option<Vec<f64>>,
	pub aim: Option<[f64; 3]>,
	pub tol: Option<f64>,
}

fn domain_problem(joint: f64, kind: f64) -> Option<String> {
	let js = cc_doc::json::fmt_number;
	if joint.fract() != 0.0 || !joint.is_finite() || !(0.0..30.0).contains(&joint) {
		return Some(format!("joint {} is not a skeleton joint", js(joint)));
	}
	if kind != 0.0 && kind != 1.0 && kind != 2.0 {
		return Some(format!("effector type {} is unknown", js(kind)));
	}
	let j = joint as i64;
	if NO_EFFECTOR.contains(&j) {
		return Some(format!("joint {j} never takes an effector"));
	}
	if kind == POSITION as f64 && NO_POSITION.contains(&j) {
		return Some(format!("joint {j} never takes a position effector"));
	}
	if kind == LOOK_AT as f64 && j != HEAD {
		return Some("look-at is only on the head".into());
	}
	None
}

fn tol_of(e: &Effector) -> f64 {
	if e.kind == LOOK_AT as f64 {
		0.0
	} else {
		e.tol.unwrap_or(DEFAULT_TOL)
	}
}

/// buildEffectors(list): one effector per joint and kind (the tighter tolerance wins, in first-seen order), at least
/// one place, 20 at most. `Ok((effectors, positions))` or `Err((reason, detail))`.
pub fn build_effectors(list: &[Effector]) -> Result<(Vec<Effector>, usize), (&'static str, String)> {
	let mut kept: Vec<((u64, u64), Effector)> = Vec::new();
	for e in list {
		if let Some(bad) = domain_problem(e.joint, e.kind) {
			return Err(("effector-domain", bad));
		}
		let key = (e.joint.to_bits(), e.kind.to_bits());
		match kept.iter_mut().find(|(k, _)| *k == key) {
			Some((_, prior)) => {
				if tol_of(e) < tol_of(prior) {
					*prior = e.clone();
				}
			}
			None => kept.push((key, e.clone())),
		}
	}
	let effectors: Vec<Effector> = kept.into_iter().map(|(_, e)| e).collect();
	let positions = effectors.iter().filter(|e| e.kind == POSITION as f64).count();
	if positions == 0 {
		return Err(("no-position-effector", "a solve needs at least one position handle".into()));
	}
	if effectors.len() > MAX_EFFECTORS {
		return Err(("too-many-effectors", format!("{} > {MAX_EFFECTORS}", effectors.len())));
	}
	Ok((effectors, positions))
}

/// floorShift(effectors, floorHeight, { airborne }): how far targets move down before encoding (the floor height, or,
/// airborne, more when every placed joint is held over 0.5 m above where it would stand; ignored under 0.1 mm), and
/// the effectors moved by it (rotations are never moved).
pub fn floor_shift(effectors: &[Effector], floor_height: f64, airborne: bool) -> (f64, Vec<Effector>) {
	let mut shift = floor_height;
	if airborne {
		let lowest = effectors
			.iter()
			.filter(|e| e.kind == POSITION as f64)
			.map(|e| e.target.map_or(f64::NAN, |t| t[1]) - STAND.iter().find(|(j, _)| *j as f64 == e.joint).map_or(0.9, |s| s.1))
			.fold(f64::INFINITY, |a, b| if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) });
		let lift = if lowest.is_nan() { f64::NAN } else { floor_height.max(lowest - 0.5) };
		if lift.abs() >= 1e-4 {
			shift = lift;
		}
	}
	if shift == 0.0 {
		return (shift, effectors.to_vec());
	}
	let moved = effectors
		.iter()
		.map(|e| {
			if e.kind == ROTATION as f64 {
				return e.clone();
			}
			let t = e.target.unwrap_or([f64::NAN; 3]);
			Effector { target: Some([t[0], t[1] - shift, t[2]]), ..e.clone() }
		})
		.collect();
	(shift, moved)
}

/// The skeleton's length statistics the network's length code reads.
pub struct LengthStats<'a> {
	pub bone_length_mean: &'a [f64],
	pub bone_length_std: &'a [f64],
	pub length_std_floor: f64,
	pub length_z_max: f64,
}

/// encodeQuery's rows: the effectors centred, float64, for the IK.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
	pub joint: f64,
	pub kind: f64,
	pub target: Option<[f64; 3]>,
	pub aim: Option<[f64; 3]>,
	pub rot6d: Option<Vec<f64>>,
	pub tol: f64,
}

/// The network's inputs for one query (B = 1): `val` [E*7], `weights` [E], `joint_id` and `eff_type` [E], `cond` [29].
#[derive(Clone, Debug, PartialEq)]
pub struct Inputs {
	pub val: Vec<f32>,
	pub weights: Vec<f32>,
	pub joint_id: Vec<i64>,
	pub eff_type: Vec<i64>,
	pub cond: Vec<f32>,
}

/// The length code: how far each bone length is from the mean, in spreads, capped.
fn encode_cond(sk: &LengthStats, lengths: &[f64]) -> Vec<f32> {
	(0..29)
		.map(|k| {
			let std = sk.bone_length_std[k];
			let z = if std < sk.length_std_floor { 0.0 } else { (lengths[k] - sk.bone_length_mean[k]) / std };
			(-sk.length_z_max).max(sk.length_z_max.min(z)) as f32
		})
		.collect()
}

/// Centre of the query on the floor: mean of placed targets, else of look targets, else the origin.
fn centroid_of(effectors: &[Effector]) -> [f64; 3] {
	for kind in [POSITION, LOOK_AT] {
		let rows: Vec<[f64; 3]> = effectors.iter().filter(|e| e.kind == kind as f64).map(|e| e.target.unwrap_or([f64::NAN; 3])).collect();
		if rows.is_empty() {
			continue;
		}
		let (x, z) = rows.iter().fold((0.0, 0.0), |(x, z), t| (x + t[0], z + t[2]));
		return [x / rows.len() as f64, 0.0, z / rows.len() as f64];
	}
	[0.0; 3]
}

/// encodeQuery(sk, effectors, lengths): the network's inputs, the centroid and the centred rows.
pub fn encode_query(sk: &LengthStats, effectors: &[Effector], lengths: &[f64]) -> ([f64; 3], Vec<Row>, Inputs) {
	let c = centroid_of(effectors);
	let n = effectors.len();
	let mut val = vec![0f32; 7 * n];
	let mut rows = Vec::with_capacity(n);
	for (i, e) in effectors.iter().enumerate() {
		let mut row = Row { joint: e.joint, kind: e.kind, target: None, aim: None, rot6d: None, tol: 0.0 };
		let v: Vec<f64> = if e.kind == ROTATION as f64 {
			let r: Vec<f64> = e.rot6d.clone().unwrap_or_default().into_iter().take(6).collect();
			row.tol = e.tol.unwrap_or(DEFAULT_TOL);
			let v = r.iter().copied().chain([row.tol]).collect();
			row.rot6d = Some(r);
			v
		} else {
			let t = e.target.unwrap_or([f64::NAN; 3]);
			let target = [t[0] - c[0], t[1], t[2] - c[2]];
			row.target = Some(target);
			if e.kind == POSITION as f64 {
				row.tol = e.tol.unwrap_or(DEFAULT_TOL);
				vec![target[0], target[1], target[2], 0.0, 0.0, 0.0, row.tol]
			} else {
				let a = e.aim.unwrap_or([0.0, 0.0, 1.0]);
				let norm = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
				let aim = [a[0] / norm, a[1] / norm, a[2] / norm];
				row.aim = Some(aim);
				vec![target[0], target[1], target[2], aim[0], aim[1], aim[2], 0.0]
			}
		};
		for (k, x) in v.iter().enumerate().take(7) {
			val[7 * i + k] = *x as f32;
		}
		rows.push(row);
	}
	let inputs = Inputs {
		val,
		weights: vec![1.0; n],
		joint_id: effectors.iter().map(|e| e.joint as i64).collect(),
		eff_type: effectors.iter().map(|e| e.kind as i64).collect(),
		cond: encode_cond(sk, lengths),
	};
	(c, rows, inputs)
}

/// mat3.js to6d: columns 0 and 1 of a row-major 3x3 as `[R00, R10, R20, R01, R11, R21]`.
pub fn to6d(r: &[f64]) -> [f64; 6] {
	[r[0], r[3], r[6], r[1], r[4], r[7]]
}

/// mat3.js angleDeg: the geodesic angle between two row-major rotations, in degrees.
pub fn angle_deg(a: &[f64], b: &[f64]) -> f64 {
	let tr: f64 = (0..9).map(|k| a[k] * b[k]).sum();
	((tr - 1.0) / 2.0).clamp(-1.0, 1.0).acos() * 180.0 / std::f64::consts::PI
}

/// What a handle can send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Send {
	Position,
	Rotation,
	LookAt,
}

/// A handle: its id, its joint, what it can send, whether it is on when the tool opens and held by default.
pub struct Handle {
	pub id: &'static str,
	pub joint: i64,
	pub sends: &'static [Send],
	pub start: bool,
	pub held: bool,
}

const PR: &[Send] = &[Send::Position, Send::Rotation];
const R: &[Send] = &[Send::Rotation];
const fn h(id: &'static str, joint: i64, sends: &'static [Send], start: bool, held: bool) -> Handle {
	Handle { id, joint, sends, start, held }
}

/// handles.js HANDLES.
pub const HANDLES: [Handle; 20] = [
	h("body", 0, &[], false, false),
	h("hips", 0, PR, true, false),
	h("spineLow", 1, R, false, false),
	h("spineMid", 2, R, false, false),
	h("chest", 3, PR, false, false),
	h("neck", 4, PR, false, false),
	h("head", 6, PR, false, false),
	h("lookAt", 6, &[Send::LookAt, Send::Rotation], true, false),
	h("leftShoulder", 10, R, false, false),
	h("rightShoulder", 16, R, false, false),
	h("leftHand", 13, PR, true, false),
	h("rightHand", 19, PR, true, false),
	h("leftElbow", 12, PR, false, false),
	h("rightElbow", 18, PR, false, false),
	h("leftFoot", 24, PR, true, true),
	h("rightFoot", 28, PR, true, true),
	h("leftKnee", 23, PR, false, false),
	h("rightKnee", 27, PR, false, false),
	h("leftToes", 25, PR, false, true),
	h("rightToes", 29, PR, false, true),
];

pub fn handle(id: &str) -> Option<&'static Handle> {
	HANDLES.iter().find(|h| h.id == id)
}

/// One handle's send: `{ id, position?, rotation?, lookAt?, tol?, rotTol? }`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HandleSend {
	pub id: String,
	pub position: Option<[f64; 3]>,
	pub rotation: Option<Vec<f64>>,
	pub look_at: Option<[f64; 3]>,
	pub tol: Option<f64>,
	pub rot_tol: Option<f64>,
}

/// effectorsFromSends(sends): an error for an unknown handle or a send the handle cannot make.
pub fn effectors_from_sends(sends: &[HandleSend]) -> Result<Vec<Effector>, String> {
	let mut out = Vec::new();
	for send in sends {
		let handle = handle(&send.id).ok_or_else(|| format!("poser: unknown handle \"{}\"", send.id))?;
		let can = |kind: Send, word: &str| if handle.sends.contains(&kind) { Ok(()) } else { Err(format!("poser: handle \"{}\" cannot send {word}", send.id)) };
		let joint = handle.joint as f64;
		if let Some(p) = send.position {
			can(Send::Position, "position")?;
			out.push(Effector { joint, kind: POSITION as f64, target: Some(p), rot6d: None, aim: None, tol: Some(send.tol.unwrap_or(DEFAULT_TOL)) });
		}
		if let Some(p) = send.look_at {
			can(Send::LookAt, "lookAt")?;
			out.push(Effector { joint, kind: LOOK_AT as f64, target: Some(p), rot6d: None, aim: Some([0.0, 0.0, 1.0]), tol: None });
		}
		if let Some(r) = &send.rotation {
			can(Send::Rotation, "rotation")?;
			let r6 = if r.len() == 6 { r.clone() } else { to6d(r).to_vec() };
			out.push(Effector { joint, kind: ROTATION as f64, target: None, rot6d: Some(r6), aim: None, tol: Some(send.rot_tol.unwrap_or(DEFAULT_TOL)) });
		}
	}
	Ok(out)
}

/// headingOf(G): which way a rotation faces on the floor (radians about +Y), its +Z axis seen from above.
pub fn heading_of(g: &[f64]) -> f64 {
	let (fx, fz) = (g[2], g[8]);
	if fx.hypot(fz) < 1e-6 {
		0.0
	} else {
		fx.atan2(fz)
	}
}

/// handle-state.js: one handle's state.
#[derive(Clone, Debug, PartialEq)]
pub struct HandleState {
	pub enabled: bool,
	pub held: bool,
	pub tolerance: f64,
	pub rot_tolerance: f64,
	pub holds_rotation: bool,
	pub placed: bool,
	pub left: bool,
	pub turn_set: bool,
	pub place: Option<[f64; 3]>,
	pub turn: Option<Vec<f64>>,
}

/// Every handle but the whole-body mover, in HANDLES order.
pub type State = Vec<(&'static str, HandleState)>;

/// A drag: the handle, where it was dragged, how it was turned and its turn at the press.
#[derive(Clone, Debug, Default)]
pub struct Drag {
	pub id: String,
	pub target: Option<[f64; 3]>,
	pub turn: Option<Vec<f64>>,
	pub press_turn: Option<Vec<f64>>,
}

/// dragSends(state, drag): what every handle sends for one pointer move.
pub fn drag_sends(state: &State, drag: &Drag) -> Vec<HandleSend> {
	let mut sends = Vec::new();
	let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
	for handle in HANDLES.iter() {
		let Some((_, s)) = state.iter().find(|(id, _)| *id == handle.id) else { continue };
		if !s.enabled || handle.id == "body" {
			continue;
		}
		let mut send = HandleSend { id: handle.id.into(), ..HandleSend::default() };
		let held_turn = |send: &mut HandleSend| {
			if s.holds_rotation {
				if let Some(t) = &s.turn {
					send.rotation = Some(t.clone());
					send.rot_tol = Some(s.rot_tolerance);
				}
			}
		};
		if handle.id == drag.id {
			if let Some(t) = drag.target {
				if handle.id == "lookAt" {
					send.look_at = Some(t);
				} else {
					send.position = Some(t);
					send.tol = Some(s.tolerance.min(0.02));
				}
			}
			if let Some(turn) = &drag.turn {
				send.rotation = Some(turn.clone());
				send.rot_tol = Some(s.rot_tolerance.min(0.02));
			} else {
				held_turn(&mut send);
			}
		} else if handle.id == "lookAt" {
			if s.placed {
				send.look_at = s.place;
			}
			held_turn(&mut send);
		} else if s.held {
			send.position = s.place;
			send.tol = Some(s.tolerance);
			if (handle.id == "leftHand" || handle.id == "rightHand" || s.holds_rotation) && s.turn.is_some() {
				send.rotation = s.turn.clone();
				send.rot_tol = Some(s.rot_tolerance);
			}
		} else if handle.id == "hips" {
			let heading = heading_of(s.turn.as_deref().unwrap_or(&identity));
			let (c, sn) = (heading.cos(), heading.sin());
			send.position = s.place;
			send.tol = Some(s.tolerance.max(0.06));
			if s.holds_rotation && s.turn.is_some() {
				held_turn(&mut send);
			} else {
				send.rotation = Some(vec![c, 0.0, sn, 0.0, 1.0, 0.0, -sn, 0.0, c]);
				send.rot_tol = Some(0.08);
			}
		} else {
			held_turn(&mut send);
		}
		if send.position.is_some() || send.rotation.is_some() || send.look_at.is_some() {
			sends.push(send);
		}
	}
	sends
}

pub const TOLERANCE_MIN: f64 = 0.001;
pub const TOLERANCE_MAX: f64 = 0.5;
/// A turn smaller than this (degrees) counts as a click, not a turn.
const HOLD_TURN_DEG: f64 = 2.0;
/// Until the user drags it, the look target rides this many metres ahead of the face.
pub const LOOK_AHEAD: f64 = 0.45;

fn clamp_tolerance(v: f64) -> f64 {
	TOLERANCE_MAX.min(TOLERANCE_MIN.max(if v.is_finite() { v } else { DEFAULT_TOL }))
}

/// Whether the handle can be dragged to a point (it sends a position or a look-at point).
pub fn can_move(id: &str) -> bool {
	handle(id).is_some_and(|h| h.sends.iter().any(|k| *k == Send::Position || *k == Send::LookAt))
}

/// Whether the handle can be turned (it sends a rotation).
pub fn can_turn(id: &str) -> bool {
	handle(id).is_some_and(|h| h.sends.contains(&Send::Rotation))
}

/// initialHandles(): the six core handles on, feet and toes held, default tolerance, no rotation held.
pub fn initial_handles() -> State {
	HANDLES
		.iter()
		.filter(|h| h.id != "body")
		.map(|h| {
			(h.id, HandleState { enabled: h.start, held: h.held, tolerance: DEFAULT_TOL, rot_tolerance: DEFAULT_TOL, holds_rotation: false, placed: false, left: false, turn_set: false, place: None, turn: None })
		})
		.collect()
}

fn patch(state: &State, id: &str, change: impl FnOnce(&mut HandleState)) -> State {
	let mut out = state.clone();
	if let Some((_, s)) = out.iter_mut().find(|(k, _)| *k == id) {
		change(s);
	}
	out
}

fn get<'a>(state: &'a State, id: &str) -> Option<&'a HandleState> {
	state.iter().find(|(k, _)| *k == id).map(|(_, s)| s)
}

/// setEnabled(state, id, on): the new state and whether it re-solves (switching off does).
pub fn set_enabled(state: &State, id: &str, on: bool) -> (State, bool) {
	let Some(s) = get(state, id) else { return (state.clone(), false) };
	let was = s.enabled;
	if was == on {
		return (state.clone(), false);
	}
	(
		patch(state, id, |s| {
			s.enabled = on;
			s.left = false;
		}),
		was && !on,
	)
}

/// setHeld: hold a handle where it is, or let it follow the body (forgetting a place the user left).
pub fn set_held(state: &State, id: &str, on: bool) -> State {
	patch(state, id, |s| {
		s.held = on;
		if !on {
			s.left = false;
		}
	})
}

/// setTolerance: the position (or turn) tolerance, kept between 0.001 and 0.5.
pub fn set_tolerance(state: &State, id: &str, value: f64, rotation: bool) -> State {
	patch(state, id, |s| {
		if rotation {
			s.rot_tolerance = clamp_tolerance(value);
		} else {
			s.tolerance = clamp_tolerance(value);
		}
	})
}

/// setHoldsRotation: hold or release the handle's rotation.
pub fn set_holds_rotation(state: &State, id: &str, on: bool) -> State {
	patch(state, id, |s| {
		s.holds_rotation = on;
		if !on {
			s.turn_set = false;
		}
	})
}

/// resetLookAt: the look target rides ahead of the face again.
pub fn reset_look_at(state: &State) -> State {
	patch(state, "lookAt", |s| {
		s.placed = false;
		s.place = None;
		s.holds_rotation = false;
		s.turn_set = false;
	})
}

/// pressHandles(state, pose): each place is its joint's position and each turn its joint's turn, except places and
/// turns the user left; the unplaced look target sits at `look_home`.
pub fn press_handles(state: &State, joint_at: impl Fn(i64) -> [f64; 3], turn_at: impl Fn(i64) -> Vec<f64>, look_home: [f64; 3]) -> State {
	state
		.iter()
		.map(|(id, s)| {
			let joint = handle(id).map_or(0, |h| h.joint);
			let place = if *id == "lookAt" {
				if s.placed {
					s.place.unwrap_or(look_home)
				} else {
					look_home
				}
			} else {
				match (s.left, s.place) {
					(true, Some(p)) => p,
					_ => joint_at(joint),
				}
			};
			let turn = match (&s.turn, s.turn_set) {
				(Some(t), true) => t.clone(),
				_ => turn_at(joint),
			};
			(*id, HandleState { place: Some(place), turn: Some(turn), ..s.clone() })
		})
		.collect()
}

/// forgetLeft: after an outside change of the pose the places and turns left are stale.
pub fn forget_left(state: &State) -> State {
	state
		.iter()
		.map(|(id, s)| {
			let mut s = s.clone();
			if s.left || s.turn_set {
				s.left = false;
				s.turn_set = false;
			}
			(*id, s)
		})
		.collect()
}

/// afterDrag(state, drag): the dragged handle on, held where it was dropped (a look target stops riding), a real turn
/// (not a click) held.
pub fn after_drag(state: &State, drag: &Drag) -> State {
	if get(state, &drag.id).is_none() {
		return state.clone();
	}
	patch(state, &drag.id, |s| {
		s.enabled = true;
		if let Some(t) = drag.target {
			s.place = Some(t);
			if drag.id == "lookAt" {
				s.placed = true;
			} else {
				s.held = true;
				s.left = true;
			}
		}
		if let Some(turn) = &drag.turn {
			let turned = drag.press_turn.as_ref().is_none_or(|p| angle_deg(turn, p) > HOLD_TURN_DEG);
			if turned {
				s.turn = Some(turn.clone());
				s.holds_rotation = true;
				s.turn_set = true;
			}
		}
	})
}

/// heldPlace: where a handle is drawn on its own (a place the user left, or the dropped look target), else None.
pub fn held_place(state: &State, id: &str) -> Option<[f64; 3]> {
	let s = get(state, id)?;
	if id == "lookAt" {
		return if s.placed { s.place } else { None };
	}
	if s.left && s.held {
		s.place
	} else {
		None
	}
}

/// The handle table the Pose Details panel lists: `[{ id, joint, canMove, canTurn }]` (the whole-body mover left out),
/// and the tolerance bounds of its sliders.
pub fn panel_handles() -> cc_doc::json::Value {
	use cc_doc::json::Value;
	let rows = HANDLES
		.iter()
		.filter(|h| h.id != "body")
		.map(|h| Value::obj(vec![("id", Value::str(h.id)), ("joint", Value::Num(h.joint as f64)), ("canMove", Value::Bool(can_move(h.id))), ("canTurn", Value::Bool(can_turn(h.id)))]))
		.collect();
	Value::obj(vec![("handles", Value::Arr(rows)), ("toleranceMin", Value::Num(TOLERANCE_MIN)), ("toleranceMax", Value::Num(TOLERANCE_MAX))])
}

#[cfg(test)]
mod tests {
	use super::*;

	const I9: [f64; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

	fn rot_y(t: f64) -> Vec<f64> {
		let (s, c) = (t.sin(), t.cos());
		vec![c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c]
	}
	fn send(id: &str) -> HandleSend {
		HandleSend { id: id.into(), ..HandleSend::default() }
	}
	fn press(s: &State) -> State {
		press_handles(s, |j| [j as f64 / 100.0, 1.0, 0.0], |_| I9.to_vec(), [0.0, 1.6, 0.45])
	}

	#[test]
	fn sends_to_effectors() {
		let e = effectors_from_sends(&[HandleSend { position: Some([0.0, 1.0, 0.0]), ..send("spineLow") }]).unwrap_err();
		assert!(e.contains("cannot send position"));
		assert!(effectors_from_sends(&[HandleSend { position: Some([0.0, 1.0, 0.0]), ..send("tail") }]).unwrap_err().contains("unknown handle"));
		let eff = effectors_from_sends(&[
			HandleSend { rotation: Some(I9.to_vec()), rot_tol: Some(0.02), ..send("head") },
			HandleSend { look_at: Some([0.0, 1.6, 1.0]), rotation: Some(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0]), rot_tol: Some(0.01), ..send("lookAt") },
		])
		.unwrap();
		let r6: Vec<Vec<f64>> = eff.iter().filter(|e| e.kind == 1.0).map(|e| e.rot6d.clone().unwrap()).collect();
		assert_eq!(r6, vec![vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0]; 2]);
		// the tighter of two rotations on the head wins, in first-seen place
		let (kept, positions) = build_effectors(&[eff[0].clone(), eff[1].clone(), eff[2].clone(), Effector { joint: 0.0, kind: 0.0, target: Some([0.0; 3]), rot6d: None, aim: None, tol: None }]).unwrap();
		assert_eq!((kept.len(), positions, kept[0].tol), (3, 1, Some(0.01)));
		assert_eq!(build_effectors(&eff).unwrap_err().0, "no-position-effector");
		assert_eq!(build_effectors(&[Effector { joint: 5.0, kind: 0.0, target: None, rot6d: None, aim: None, tol: None }]).unwrap_err().1, "joint 5 never takes an effector");
		assert_eq!(HANDLES.len(), 20);
	}

	#[test]
	fn one_drag() {
		let state: State = HANDLES
			.iter()
			.filter(|h| h.start)
			.map(|h| (h.id, HandleState { enabled: true, held: h.held, tolerance: 0.005, rot_tolerance: DEFAULT_TOL, holds_rotation: false, placed: false, left: false, turn_set: false, place: Some([0.0, 1.0, 0.0]), turn: Some(I9.to_vec()) }))
			.collect();
		let drag = Drag { id: "leftHand".into(), target: Some([0.4, 1.2, 0.2]), ..Drag::default() };
		let sends = drag_sends(&state, &drag);
		let mut ids: Vec<&str> = sends.iter().map(|s| s.id.as_str()).collect();
		ids.sort();
		assert_eq!(ids, vec!["hips", "leftFoot", "leftHand", "rightFoot"]);
		let by = |id: &str| sends.iter().find(|s| s.id == id).unwrap().clone();
		assert_eq!((by("leftHand").tol, by("leftFoot").tol, by("hips").tol, by("hips").rot_tol), (Some(0.005), Some(0.005), Some(0.06), Some(0.08)));
		assert!((heading_of(&[0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0]) - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
		let turned = patch(&state, "hips", |s| s.turn = Some(vec![0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0]));
		let hint = drag_sends(&turned, &drag).into_iter().find(|s| s.id == "hips").unwrap().rotation.unwrap();
		for (a, b) in hint.iter().zip([0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0]) {
			assert!((a - b).abs() < 1e-12);
		}
	}

	#[test]
	fn floor_shift_and_encode() {
		let e = [Effector { joint: 0.0, kind: 0.0, target: Some([0.0, 2.0, 0.0]), rot6d: None, aim: None, tol: Some(0.005) }, Effector { joint: 6.0, kind: 1.0, target: None, rot6d: Some(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0]), aim: None, tol: None }];
		assert_eq!(floor_shift(&e, 0.1, false).1[0].target.unwrap()[1], 1.9);
		let (shift, moved) = floor_shift(&e, 0.0, true);
		assert!((shift - (2.0 - 0.95 - 0.5)).abs() < 1e-12);
		assert_eq!(moved[1], e[1]);
		let mean = [0.3; 29];
		let sd = [0.1; 29];
		let sk = LengthStats { bone_length_mean: &mean, bone_length_std: &sd, length_std_floor: 0.05, length_z_max: 3.0 };
		let mut lengths = [0.3; 29];
		lengths[0] = 0.35;
		lengths[1] = 2.0;
		let look = Effector { joint: 6.0, kind: 2.0, target: Some([1.0, 1.6, 3.0]), rot6d: None, aim: Some([0.0, 0.0, 2.0]), tol: None };
		let pos = Effector { joint: 13.0, kind: 0.0, target: Some([1.0, 1.0, 1.0]), rot6d: None, aim: None, tol: None };
		let (c, rows, inputs) = encode_query(&sk, &[pos, look, e[1].clone()], &lengths);
		assert_eq!(c, [1.0, 0.0, 1.0]);
		assert_eq!(rows[1].target, Some([0.0, 1.6, 2.0]));
		assert_eq!(rows[1].aim, Some([0.0, 0.0, 1.0]));
		assert_eq!(inputs.val[0..7], [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.005]);
		assert_eq!(inputs.val[14..21], [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.005]);
		assert_eq!((inputs.joint_id.clone(), inputs.eff_type.clone()), (vec![13, 6, 6], vec![0, 2, 1]));
		assert_eq!((inputs.cond[0], inputs.cond[1], inputs.cond[2]), (0.5, 3.0, 0.0));
	}

	#[test]
	fn handle_state() {
		let s = initial_handles();
		assert_eq!(s.len(), 19);
		let mut on: Vec<&str> = s.iter().filter(|(_, h)| h.enabled).map(|(id, _)| *id).collect();
		on.sort();
		assert_eq!(on, vec!["hips", "leftFoot", "leftHand", "lookAt", "rightFoot", "rightHand"]);
		assert!(!can_move("spineLow") && can_turn("spineLow") && can_move("lookAt"));
		let (on, resolve) = set_enabled(&s, "leftElbow", true);
		assert!(!resolve && get(&on, "leftElbow").unwrap().enabled);
		assert!(set_enabled(&on, "leftElbow", false).1);
		assert!(!set_enabled(&s, "leftElbow", false).1);
		assert_eq!(get(&set_tolerance(&s, "leftHand", 9.0, false), "leftHand").unwrap().tolerance, 0.5);
		assert_eq!(get(&set_tolerance(&s, "leftHand", 0.0, true), "leftHand").unwrap().rot_tolerance, 0.001);

		let mut s = press(&initial_handles());
		assert_eq!(get(&s, "leftHand").unwrap().place, Some([0.13, 1.0, 0.0]));
		assert_eq!(get(&s, "lookAt").unwrap().place, Some([0.0, 1.6, 0.45]));
		s = after_drag(&s, &Drag { id: "rightHand".into(), target: Some([-0.4, 1.3, 0.3]), press_turn: Some(I9.to_vec()), ..Drag::default() });
		assert_eq!(held_place(&s, "rightHand"), Some([-0.4, 1.3, 0.3]));
		assert_eq!(held_place(&s, "leftHand"), None);
		s = press(&s);
		assert_eq!(get(&s, "rightHand").unwrap().place, Some([-0.4, 1.3, 0.3]));
		s = press(&forget_left(&s));
		assert_eq!(get(&s, "rightHand").unwrap().place, Some([0.19, 1.0, 0.0]));
		s = set_held(&after_drag(&s, &Drag { id: "rightHand".into(), target: Some([0.0, 1.0, 0.0]), ..Drag::default() }), "rightHand", false);
		assert!(!get(&s, "rightHand").unwrap().left);

		let d = std::f64::consts::PI / 180.0;
		let mut s = after_drag(&press(&initial_handles()), &Drag { id: "leftKnee".into(), target: Some([0.1, 0.5, 0.2]), ..Drag::default() });
		assert!(get(&s, "leftKnee").unwrap().enabled);
		s = after_drag(&s, &Drag { id: "leftHand".into(), turn: Some(rot_y(d)), press_turn: Some(I9.to_vec()), ..Drag::default() });
		assert!(!get(&s, "leftHand").unwrap().holds_rotation);
		s = after_drag(&s, &Drag { id: "leftHand".into(), turn: Some(rot_y(3.0 * d)), press_turn: Some(I9.to_vec()), ..Drag::default() });
		assert!(get(&s, "leftHand").unwrap().holds_rotation);
		assert_eq!(get(&press(&s), "leftHand").unwrap().turn, Some(rot_y(3.0 * d)));
		assert!(!get(&set_holds_rotation(&s, "leftHand", false), "leftHand").unwrap().turn_set);
		s = after_drag(&s, &Drag { id: "lookAt".into(), target: Some([0.3, 1.5, 1.0]), ..Drag::default() });
		assert_eq!(held_place(&s, "lookAt"), Some([0.3, 1.5, 1.0]));
		assert_eq!(get(&forget_left(&s), "lookAt").unwrap().place, Some([0.3, 1.5, 1.0]));
		assert_eq!(get(&reset_look_at(&s), "lookAt").unwrap().place, None);
	}
}
